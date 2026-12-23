//! Triggered-mode DMA (HBlank / VBlank / special), which needs the PPU to run.

use super::common::*;
use crate::ppu::registers::VCOUNT_ADDR;
use crate::util::constants::SCANLINE_CYCLES;

fn vcount(e: &crate::GBAEngine) -> u8 {
    (e.memory.peek16(VCOUNT_ADDR) & 0xFF) as u8
}

// HBlank, non-repeat: nothing moves until the first visible-line HBlank, then
// the whole transfer runs in one burst, then the enable bit clears.
#[test]
fn hblank_non_repeat_runs_once_then_clears() {
    let mut e = engine();
    fill_src16(&mut e, SRC, 4);
    program_dma(
        &mut e,
        0,
        SRC,
        DST,
        Cnt { count: 4, timing: TIMING_HBLANK, ..Default::default() },
    );

    // Latch the channel and confirm nothing has moved yet.
    e.step();
    assert_eq!(e.memory.peek16(DST), 0, "no data before the first HBlank");

    run_until(&mut e, disabled(0));

    for i in 0..4u32 {
        assert_eq!(e.memory.peek16(DST + i * 2), (0x1000 + i) as u16, "slot {i}");
    }
    assert!(!enable_bit(&e, 0), "non-repeat HBlank DMA clears enable when done");
}

// HBlank, repeat, count 2, dest mode 3 (reload): each HBlank burst of 2 units
// writes back to the original destination; the channel stays enabled between bursts.
#[test]
fn hblank_repeat_dest_reload() {
    let mut e = engine();
    fill_src16(&mut e, SRC, 8);
    program_dma(
        &mut e,
        0,
        SRC,
        DST,
        Cnt {
            count: 2,
            timing: TIMING_HBLANK,
            repeat: true,
            dad_ctrl: DAD_INC_RELOAD,
            ..Default::default()
        },
    );
    e.step();

    // Wait for the first burst to complete (2 units moved).
    run_until(&mut e, |e| e.memory.peek16(DST + 2) == 0x1001);
    assert_eq!(e.memory.peek16(DST), 0x1000, "first burst unit 0");
    assert_eq!(e.memory.peek16(DST + 2), 0x1001, "first burst unit 1");
    assert!(enable_bit(&e, 0), "repeat channel stays enabled between bursts");
    assert!(!e.dma[0].triggered, "channel waits for the next HBlank after a burst");

    // The source keeps advancing, but with dest mode 3 the destination reloads,
    // so the second burst overwrites the same two destination words. Wait for the
    // second unit of the second burst (two sequential writes within one burst).
    run_until(&mut e, |e| e.memory.peek16(DST + 2) == 0x1003);
    assert_eq!(e.memory.peek16(DST), 0x1002, "second burst reloads dest, unit 0");
    assert_eq!(e.memory.peek16(DST + 2), 0x1003, "second burst reloads dest, unit 1");
}

// HBlank, repeat, count 2, dest mode 0 (increment): the destination keeps
// advancing across bursts instead of reloading.
#[test]
fn hblank_repeat_dest_advances() {
    let mut e = engine();
    fill_src16(&mut e, SRC, 8);
    program_dma(
        &mut e,
        0,
        SRC,
        DST,
        Cnt {
            count: 2,
            timing: TIMING_HBLANK,
            repeat: true,
            dad_ctrl: DAD_INC,
            ..Default::default()
        },
    );
    e.step();

    // After two bursts the destination should hold four consecutive units.
    run_until(&mut e, |e| e.memory.peek16(DST + 6) == 0x1003);
    for i in 0..4u32 {
        assert_eq!(
            e.memory.peek16(DST + i * 2),
            (0x1000 + i) as u16,
            "dest keeps advancing across bursts, slot {i}"
        );
    }
}

// HBlank DMA does not fire during VBlank lines (160-227).
#[test]
fn hblank_does_not_fire_in_vblank() {
    let mut e = engine();
    fill_src16(&mut e, SRC, 4);
    // Enable with repeat so it would keep firing on every HBlank if it fired at all.
    program_dma(
        &mut e,
        0,
        SRC,
        DST,
        Cnt {
            count: 4,
            timing: TIMING_HBLANK,
            repeat: true,
            ..Default::default()
        },
    );
    e.step();

    // Advance to a VBlank line.
    run_until(&mut e, |e| vcount(e) >= 161 && vcount(e) <= 226);
    let dst_snapshot: Vec<u16> = (0..4).map(|i| e.memory.peek16(DST + i * 2)).collect();

    // Step through several VBlank lines; the destination must not change.
    let start = vcount(&e);
    for _ in 0..MAX_STEPS {
        let v = vcount(&e);
        if v < start || v >= 227 {
            break;
        }
        for i in 0..4u32 {
            assert_eq!(
                e.memory.peek16(DST + i * 2),
                dst_snapshot[i as usize],
                "HBlank DMA must not fire during VBlank line {v}"
            );
        }
        e.step();
    }
}

// VBlank timing triggers when line 160 starts, and once per frame in repeat mode.
#[test]
fn vblank_triggers_once_per_frame() {
    let mut e = engine();
    e.memory.write16(SRC, 0x7777);
    // Fixed source, incrementing dest, repeat: one unit written per frame, each
    // frame landing in a new destination word so we can count the bursts.
    program_dma(
        &mut e,
        0,
        SRC,
        DST,
        Cnt {
            count: 1,
            timing: TIMING_VBLANK,
            repeat: true,
            sad_ctrl: SAD_FIXED,
            dad_ctrl: DAD_INC,
            ..Default::default()
        },
    );
    e.step();

    // Nothing until the first VBlank (line 160).
    run_until(&mut e, |e| e.memory.peek16(DST) == 0x7777);
    assert!(vcount(&e) >= 160, "first VBlank DMA happens at or after line 160");

    // Second unit should only appear on the next frame's VBlank.
    run_until(&mut e, |e| e.memory.peek16(DST + 2) == 0x7777);
    assert_eq!(e.memory.peek16(DST), 0x7777, "first frame's unit still present");
    assert_eq!(e.memory.peek16(DST + 2), 0x7777, "second frame wrote the next unit");
    // The third word must not have been written yet (only two frames elapsed).
    assert_eq!(e.memory.peek16(DST + 4), 0, "only one VBlank burst per frame");
}

// Special timing (3) never triggers (known gap, documented expected behaviour).
#[test]
fn special_timing_never_triggers() {
    let mut e = engine();
    fill_src16(&mut e, SRC, 4);
    program_dma(
        &mut e,
        0,
        SRC,
        DST,
        Cnt { count: 4, timing: TIMING_SPECIAL, ..Default::default() },
    );

    // Run across more than a full frame; special-timing DMA must never move data.
    for _ in 0..(SCANLINE_CYCLES as usize * 230) {
        e.step();
        if !enable_bit(&e, 0) {
            panic!("special-timing DMA unexpectedly completed/cleared");
        }
    }
    for i in 0..4u32 {
        assert_eq!(e.memory.peek16(DST + i * 2), 0, "special timing moved no data at slot {i}");
    }
    assert!(enable_bit(&e, 0), "special-timing DMA stays enabled and idle");
}
