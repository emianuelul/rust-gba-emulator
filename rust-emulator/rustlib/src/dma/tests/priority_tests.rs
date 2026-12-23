//! Channel-priority behaviour (lower channel number wins).

use super::common::*;

// Enable channels 0 and 2 together: channel 0 finishes before channel 2 moves
// any data, because the engine always picks the lowest triggered channel.
#[test]
fn lower_channel_finishes_before_higher_starts() {
    let mut e = engine();

    // Channel 0 source area.
    for i in 0..4u32 {
        e.memory.write16(SRC + i * 2, (0xA000 + i) as u16);
    }
    // Channel 2 source area, disjoint destination.
    let src2 = SRC + 0x40;
    let dst2 = DST + 0x80;
    for i in 0..4u32 {
        e.memory.write16(src2 + i * 2, (0xB000 + i) as u16);
    }

    program_dma(&mut e, 0, SRC, DST, Cnt { count: 4, ..Default::default() });
    program_dma(&mut e, 2, src2, dst2, Cnt { count: 4, ..Default::default() });

    // Step until channel 0 is done, checking channel 2 hasn't moved anything yet.
    for _ in 0..MAX_STEPS {
        if !enable_bit(&e, 0) {
            break;
        }
        // While channel 0 runs, channel 2's first destination word stays untouched.
        assert_eq!(
            e.memory.peek16(dst2),
            0,
            "channel 2 must not move data while channel 0 is still running"
        );
        e.step();
    }

    assert!(!enable_bit(&e, 0), "channel 0 should have finished");

    run_until(&mut e, disabled(2));
    for i in 0..4u32 {
        assert_eq!(e.memory.peek16(DST + i * 2), (0xA000 + i) as u16, "ch0 slot {i}");
        assert_eq!(e.memory.peek16(dst2 + i * 2), (0xB000 + i) as u16, "ch2 slot {i}");
    }
}

// A lower channel's partial progress is preserved when a higher channel is
// enabled mid-transfer: the higher channel waits, and the lower one completes.
#[test]
fn lower_channel_progress_preserved_when_higher_enabled_midway() {
    let mut e = engine();

    // Channel 2: a longer fixed-source transfer so it is still mid-flight when
    // we enable channel 3.
    e.memory.write16(SRC, 0xC0DE);
    program_dma(
        &mut e,
        2,
        SRC,
        DST,
        Cnt { count: 64, sad_ctrl: SAD_FIXED, ..Default::default() },
    );

    // Advance a few units of channel 2.
    for _ in 0..8 {
        e.step();
    }
    assert!(enable_bit(&e, 2), "channel 2 should still be mid-transfer");
    let ch2_count_after_some = e.dma[2].working_count;
    assert!(ch2_count_after_some < 64, "channel 2 made progress");

    // Now enable channel 3 (higher number => lower priority).
    let src3 = SRC + 0x100;
    let dst3 = DST + 0x100;
    for i in 0..4u32 {
        e.memory.write16(src3 + i * 2, (0xD000 + i) as u16);
    }
    program_dma(&mut e, 3, src3, dst3, Cnt { count: 4, ..Default::default() });

    // Channel 2 must keep running to completion before channel 3 moves data.
    for _ in 0..MAX_STEPS {
        if !enable_bit(&e, 2) {
            break;
        }
        assert_eq!(
            e.memory.peek16(dst3),
            0,
            "channel 3 must wait while higher-priority channel 2 runs"
        );
        e.step();
    }
    assert!(!enable_bit(&e, 2), "channel 2 should finish");

    // Then channel 3 runs.
    run_until(&mut e, disabled(3));
    for i in 0..4u32 {
        assert_eq!(e.memory.peek16(dst3 + i * 2), (0xD000 + i) as u16, "ch3 slot {i}");
    }
}
