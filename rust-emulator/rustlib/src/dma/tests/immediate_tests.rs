//! Immediate-mode (start timing 0) DMA transfers.

use super::common::*;

// 16-bit copy, count 4, both addresses incrementing: dest matches source,
// the enable bit reads back 0, and no further transfer happens after it ends.
#[test]
fn imm_16bit_incrementing_copy() {
    let mut e = engine();
    fill_src16(&mut e, SRC, 4);
    program_dma(&mut e, 0, SRC, DST, Cnt { count: 4, ..Default::default() });

    run_until(&mut e, disabled(0));

    for i in 0..4u32 {
        assert_eq!(
            e.memory.peek16(DST + i * 2),
            (0x1000 + i) as u16,
            "unit {i} should have been copied"
        );
    }
    assert!(!enable_bit(&e, 0), "enable bit should read back 0 after finishing");

    // The word just past the transfer must stay untouched, now and after more steps.
    let past = e.memory.peek16(DST + 8);
    for _ in 0..100 {
        e.step();
    }
    assert_eq!(e.memory.peek16(DST + 8), past, "transfer must not run again");
    assert_eq!(e.memory.peek16(DST), 0x1000, "first unit unchanged after extra steps");
}

// 32-bit copy: the destination advances by 4 bytes per unit.
#[test]
fn imm_32bit_copy_advances_by_4() {
    let mut e = engine();
    fill_src32(&mut e, SRC, 4);
    program_dma(
        &mut e,
        0,
        SRC,
        DST,
        Cnt { count: 4, word32: true, ..Default::default() },
    );

    run_until(&mut e, disabled(0));

    for i in 0..4u32 {
        assert_eq!(
            e.memory.peek32(DST + i * 4),
            0x1000_0000 + i,
            "32-bit unit {i} should land 4 bytes apart"
        );
    }
}

// Source fixed: every destination unit holds the same source value.
#[test]
fn imm_source_fixed() {
    let mut e = engine();
    e.memory.write16(SRC, 0xABCD);
    program_dma(
        &mut e,
        0,
        SRC,
        DST,
        Cnt { count: 4, sad_ctrl: SAD_FIXED, ..Default::default() },
    );

    run_until(&mut e, disabled(0));

    for i in 0..4u32 {
        assert_eq!(e.memory.peek16(DST + i * 2), 0xABCD, "unit {i} reads the fixed source");
    }
}

// Source and destination both decrementing: check the landing addresses and contents.
#[test]
fn imm_source_and_dest_decrementing() {
    let mut e = engine();
    // Source values 0x1000..0x1003 laid out ascending; DMA walks them downward.
    fill_src16(&mut e, SRC, 4);
    let src_top = SRC + 6; // highest of the four 16-bit source words
    let dst_top = DST + 6;
    program_dma(
        &mut e,
        0,
        src_top,
        dst_top,
        Cnt {
            count: 4,
            sad_ctrl: SAD_DEC,
            dad_ctrl: DAD_DEC,
            ..Default::default()
        },
    );

    run_until(&mut e, disabled(0));

    // Walking both pointers down copies each word to the same relative slot.
    for i in 0..4u32 {
        assert_eq!(
            e.memory.peek16(DST + i * 2),
            (0x1000 + i) as u16,
            "decrementing copy preserves order at slot {i}"
        );
    }
}

// Count 0 means the maximum (0x4000 for channels 0-2). Use the cheap channel-0 case.
#[test]
fn imm_count_zero_is_max() {
    let mut e = engine();
    e.memory.write16(SRC, 0x55AA);
    program_dma(
        &mut e,
        0,
        SRC,
        DST,
        // count 0 -> 0x4000 units; source fixed so we don't walk off into other regions.
        Cnt { count: 0, sad_ctrl: SAD_FIXED, ..Default::default() },
    );

    let steps = run_until(&mut e, disabled(0));

    // The transfer took at least 0x4000 steps, proving count 0 expanded to the max.
    assert!(steps >= 0x4000, "count 0 should move 0x4000 units, took {steps} steps");
    // Destination is 0x4000 units wide; spot-check the far end.
    assert_eq!(e.memory.peek16(DST + (0x4000 - 1) * 2), 0x55AA, "last unit written");
}

// Address masking: SAD/DAD with top bits set behave like the masked address.
// For channel 0 both SAD and DAD are masked to 27 bits (top 5 bits dropped).
#[test]
fn imm_address_masking() {
    let mut e = engine();
    fill_src16(&mut e, SRC, 4);
    // Set the top 5 bits on both addresses; the engine should mask them off.
    let sad = SRC | 0xF800_0000;
    let dad = DST | 0xF800_0000;
    program_dma(&mut e, 0, sad, dad, Cnt { count: 4, ..Default::default() });

    run_until(&mut e, disabled(0));

    for i in 0..4u32 {
        assert_eq!(
            e.memory.peek16(DST + i * 2),
            (0x1000 + i) as u16,
            "masked address should resolve to the real region at slot {i}"
        );
    }
}

// SAD, DAD and count registers keep their original values after the transfer.
#[test]
fn imm_registers_unchanged() {
    let mut e = engine();
    fill_src16(&mut e, SRC, 4);
    let cnt = Cnt { count: 4, ..Default::default() };
    program_dma(&mut e, 0, SRC, DST, cnt);

    let sad_before = e.memory.peek32(DMA_SAD);
    let dad_before = e.memory.peek32(DMA_DAD);
    let count_before = e.memory.peek32(cnt_addr(0)) & 0xFFFF;

    run_until(&mut e, disabled(0));

    assert_eq!(e.memory.peek32(DMA_SAD), sad_before, "SAD register unchanged");
    assert_eq!(e.memory.peek32(DMA_DAD), dad_before, "DAD register unchanged");
    assert_eq!(
        e.memory.peek32(cnt_addr(0)) & 0xFFFF,
        count_before,
        "count field unchanged"
    );
}

// CPU does not execute during a transfer (PC frozen) while the PPU keeps
// advancing (VCOUNT moves on, which only happens when ppu.step runs).
#[test]
fn imm_cpu_frozen_ppu_advances() {
    use crate::ppu::registers::VCOUNT_ADDR;

    let mut e = engine();
    e.memory.write16(SRC, 0x1234);
    // Large fixed-source transfer so it spans more than one scanline of cycles.
    program_dma(
        &mut e,
        0,
        SRC,
        DST,
        Cnt { count: 0, sad_ctrl: SAD_FIXED, dad_ctrl: DAD_FIXED, ..Default::default() },
    );

    // Kick off the transfer with one step so the channel is latched and running.
    e.step();
    let pc_during = e.cpu.registers.pc;
    let vcount_start = e.memory.peek16(VCOUNT_ADDR);

    // Step several times while still mid-transfer.
    for _ in 0..2000 {
        if !enable_bit(&e, 0) {
            break;
        }
        e.step();
    }

    assert!(enable_bit(&e, 0), "sanity: transfer still running after 2000 steps");
    assert_eq!(e.cpu.registers.pc, pc_during, "CPU PC must not advance during DMA");

    // Run far enough that the PPU crosses at least one scanline (1232 cycles).
    run_until(&mut e, |e| e.memory.peek16(VCOUNT_ADDR) != vcount_start);
    assert_ne!(
        e.memory.peek16(VCOUNT_ADDR),
        vcount_start,
        "PPU should keep advancing (VCOUNT) during DMA"
    );
}

// IRQ flag set: the channel's IF bit (8 + i) is raised on completion.
#[test]
fn imm_irq_raises_if_bit() {
    let mut e = engine();
    fill_src16(&mut e, SRC, 4);
    program_dma(
        &mut e,
        2,
        SRC,
        DST,
        Cnt { count: 4, irq: true, ..Default::default() },
    );

    run_until(&mut e, disabled(2));

    let if_reg = e.memory.peek16(IF_ADDR);
    assert_eq!(if_reg & (1 << (8 + 2)), 1 << (8 + 2), "DMA2 IF bit should be set");
}

// IRQ flag off: no IF bit is raised on completion.
#[test]
fn imm_no_irq_leaves_if_clear() {
    let mut e = engine();
    fill_src16(&mut e, SRC, 4);
    program_dma(
        &mut e,
        2,
        SRC,
        DST,
        Cnt { count: 4, irq: false, ..Default::default() },
    );

    run_until(&mut e, disabled(2));

    let if_reg = e.memory.peek16(IF_ADDR);
    assert_eq!(if_reg & (1 << (8 + 2)), 0, "no DMA IF bit should be set without IRQ");
}

// Re-enabling the channel afterwards starts a fresh transfer with new register values.
#[test]
fn imm_reenable_starts_fresh() {
    let mut e = engine();
    fill_src16(&mut e, SRC, 4);
    program_dma(&mut e, 0, SRC, DST, Cnt { count: 4, ..Default::default() });
    run_until(&mut e, disabled(0));

    // New source values and a new destination for the second run.
    let src2 = SRC + 0x40;
    let dst2 = DST + 0x80;
    for i in 0..3u32 {
        e.memory.write16(src2 + i * 2, (0x2000 + i) as u16);
    }
    program_dma(&mut e, 0, src2, dst2, Cnt { count: 3, ..Default::default() });

    run_until(&mut e, disabled(0));

    for i in 0..3u32 {
        assert_eq!(
            e.memory.peek16(dst2 + i * 2),
            (0x2000 + i) as u16,
            "re-enabled transfer uses the new registers at slot {i}"
        );
    }
}
