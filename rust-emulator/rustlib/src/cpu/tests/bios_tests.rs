//! HLE BIOS / SWI tests. Expected behavior comes from GBATEK's BIOS Function
//! descriptions (CpuSet, CpuFastSet, Halt, IntrWait, VBlankIntrWait), not from
//! the implementation. SWIs are driven directly via `Cpu::execute_swi`.

#[cfg(test)]
mod tests {
    use crate::cpu::{Cpu, HaltType};
    use crate::interrupt::registers::IME_ADDR;
    use crate::memory::GBAMemory;
    use crate::util::constants::BIOS_INTERRUPT_REGISTER_ADDR;

    const SRC: u32 = 0x0300_0100;
    const DST: u32 = 0x0300_0400;

    fn setup() -> (Cpu, GBAMemory) {
        (Cpu::new(), GBAMemory::new(vec![0u8; 0x200]))
    }

    // --- CpuSet (SWI 0x0B) ---

    // 16-bit copy: count halfwords are moved from src to dst (bit26=0, bit24=0).
    #[test]
    fn cpuset_16bit_copy() {
        let (mut cpu, mut mem) = setup();
        for i in 0..4u32 {
            mem.write16(SRC + i * 2, 0x1000 + i as u16);
        }
        cpu.set_register_value(0, SRC);
        cpu.set_register_value(1, DST);
        cpu.set_register_value(2, 4); // count=4, 16-bit, copy

        cpu.execute_swi(&mut mem, 0x0B);

        for i in 0..4u32 {
            assert_eq!(mem.peek16(DST + i * 2), 0x1000 + i as u16, "halfword {i}");
        }
    }

    // 32-bit copy: bit26 set selects word units.
    #[test]
    fn cpuset_32bit_copy() {
        let (mut cpu, mut mem) = setup();
        for i in 0..3u32 {
            mem.write32(SRC + i * 4, 0x1000_0000 + i);
        }
        cpu.set_register_value(0, SRC);
        cpu.set_register_value(1, DST);
        cpu.set_register_value(2, 3 | (1 << 26)); // count=3, 32-bit, copy

        cpu.execute_swi(&mut mem, 0x0B);

        for i in 0..3u32 {
            assert_eq!(mem.peek32(DST + i * 4), 0x1000_0000 + i, "word {i}");
        }
    }

    // 16-bit fill (bit24=1): the single source halfword is written to every slot.
    #[test]
    fn cpuset_16bit_fill() {
        let (mut cpu, mut mem) = setup();
        mem.write16(SRC, 0xABCD);
        cpu.set_register_value(0, SRC);
        cpu.set_register_value(1, DST);
        cpu.set_register_value(2, 5 | (1 << 24)); // count=5, 16-bit, fill

        cpu.execute_swi(&mut mem, 0x0B);

        for i in 0..5u32 {
            assert_eq!(mem.peek16(DST + i * 2), 0xABCD, "fill slot {i}");
        }
    }

    // 32-bit fill: one source word broadcast to every destination word.
    #[test]
    fn cpuset_32bit_fill() {
        let (mut cpu, mut mem) = setup();
        mem.write32(SRC, 0xDEAD_BEEF);
        cpu.set_register_value(0, SRC);
        cpu.set_register_value(1, DST);
        cpu.set_register_value(2, 3 | (1 << 24) | (1 << 26)); // count=3, 32-bit fill

        cpu.execute_swi(&mut mem, 0x0B);

        for i in 0..3u32 {
            assert_eq!(mem.peek32(DST + i * 4), 0xDEAD_BEEF, "fill word {i}");
        }
    }

    // Count 0 copies nothing and leaves the destination untouched.
    #[test]
    fn cpuset_count_zero_is_noop() {
        let (mut cpu, mut mem) = setup();
        mem.write16(SRC, 0x1111);
        mem.write16(DST, 0x2222);
        cpu.set_register_value(0, SRC);
        cpu.set_register_value(1, DST);
        cpu.set_register_value(2, 0);

        cpu.execute_swi(&mut mem, 0x0B);

        assert_eq!(mem.peek16(DST), 0x2222, "count 0 leaves dst unchanged");
    }

    // Unaligned src/dst are force-aligned: a 16-bit copy with +1 offsets behaves
    // as if the low bit were cleared (GBATEK: addresses are aligned).
    #[test]
    fn cpuset_16bit_aligns_addresses() {
        let (mut cpu, mut mem) = setup();
        mem.write16(SRC, 0x7777);
        cpu.set_register_value(0, SRC + 1); // misaligned source
        cpu.set_register_value(1, DST + 1); // misaligned destination
        cpu.set_register_value(2, 1); // 1 halfword copy

        cpu.execute_swi(&mut mem, 0x0B);

        assert_eq!(mem.peek16(DST), 0x7777, "copy landed on aligned dst");
    }

    // Only the low 21 bits of r2 are the count; higher bits (above bit20, below
    // the mode bits) must not inflate the transfer. We set bit21 and expect it
    // ignored, so a count of 2 stays a count of 2.
    #[test]
    fn cpuset_count_is_21_bits() {
        let (mut cpu, mut mem) = setup();
        for i in 0..2u32 {
            mem.write16(SRC + i * 2, 0x3000 + i as u16);
        }
        // Mark the slot after the intended 2 so we can detect an overrun.
        mem.write16(DST + 4, 0xFFFF);
        cpu.set_register_value(0, SRC);
        cpu.set_register_value(1, DST);
        cpu.set_register_value(2, 2 | (1 << 21)); // bit21 outside the 21-bit count

        cpu.execute_swi(&mut mem, 0x0B);

        assert_eq!(mem.peek16(DST), 0x3000);
        assert_eq!(mem.peek16(DST + 2), 0x3001);
        assert_eq!(mem.peek16(DST + 4), 0xFFFF, "bit21 did not extend the count");
    }

    // --- CpuFastSet (SWI 0x0C) ---

    // CpuFastSet always transfers 32-bit words and rounds the count UP to the
    // next multiple of 8. A requested count of 5 copies 8 words.
    #[test]
    fn cpufastset_rounds_up_to_eight() {
        let (mut cpu, mut mem) = setup();
        for i in 0..8u32 {
            mem.write32(SRC + i * 4, 0x2000_0000 + i);
        }
        cpu.set_register_value(0, SRC);
        cpu.set_register_value(1, DST);
        cpu.set_register_value(2, 5); // rounds up to 8

        cpu.execute_swi(&mut mem, 0x0C);

        for i in 0..8u32 {
            assert_eq!(mem.peek32(DST + i * 4), 0x2000_0000 + i, "word {i}");
        }
    }

    // A count already a multiple of 8 is unchanged.
    #[test]
    fn cpufastset_exact_multiple() {
        let (mut cpu, mut mem) = setup();
        for i in 0..8u32 {
            mem.write32(SRC + i * 4, 0x3000_0000 + i);
        }
        mem.write32(DST + 8 * 4, 0xDEAD_DEAD); // guard slot
        cpu.set_register_value(0, SRC);
        cpu.set_register_value(1, DST);
        cpu.set_register_value(2, 8);

        cpu.execute_swi(&mut mem, 0x0C);

        assert_eq!(mem.peek32(DST + 7 * 4), 0x3000_0007);
        assert_eq!(mem.peek32(DST + 8 * 4), 0xDEAD_DEAD, "no overrun past 8");
    }

    // CpuFastSet fill mode (bit24): the first source word fills every slot.
    #[test]
    fn cpufastset_fill() {
        let (mut cpu, mut mem) = setup();
        mem.write32(SRC, 0xCAFE_F00D);
        cpu.set_register_value(0, SRC);
        cpu.set_register_value(1, DST);
        cpu.set_register_value(2, 8 | (1 << 24));

        cpu.execute_swi(&mut mem, 0x0C);

        for i in 0..8u32 {
            assert_eq!(mem.peek32(DST + i * 4), 0xCAFE_F00D, "fill word {i}");
        }
    }

    // Count 0 (rounds to 0) is a no-op.
    #[test]
    fn cpufastset_count_zero_is_noop() {
        let (mut cpu, mut mem) = setup();
        mem.write32(DST, 0x1234_5678);
        cpu.set_register_value(0, SRC);
        cpu.set_register_value(1, DST);
        cpu.set_register_value(2, 0);

        cpu.execute_swi(&mut mem, 0x0C);

        assert_eq!(mem.peek32(DST), 0x1234_5678, "count 0 leaves dst unchanged");
    }

    // --- Halt (SWI 0x02) ---

    // Halt puts the CPU into the Halt state.
    #[test]
    fn halt_sets_halt_state() {
        let (mut cpu, mut mem) = setup();
        assert!(matches!(cpu.halt, HaltType::Normal));
        cpu.execute_swi(&mut mem, 0x02);
        assert!(matches!(cpu.halt, HaltType::Halt), "SWI 0x02 halts the CPU");
    }

    // --- IntrWait / VBlankIntrWait (SWI 0x04 / 0x05) ---

    // IntrWait with r0!=0 enables IME and enters the Halt state waiting for the
    // requested interrupt flag(s) in the BIOS interrupt register.
    #[test]
    fn intrwait_enables_ime_and_halts() {
        let (mut cpu, mut mem) = setup();
        // Ensure the awaited flag is not already set.
        mem.write16(BIOS_INTERRUPT_REGISTER_ADDR, 0);
        cpu.set_register_value(0, 1); // wait for new interrupt
        cpu.set_register_value(1, 1); // mask = VBlank bit

        cpu.execute_swi(&mut mem, 0x04);

        assert_eq!(mem.peek16(IME_ADDR) & 1, 1, "IntrWait forces IME on");
        assert!(matches!(cpu.halt, HaltType::Halt), "IntrWait halts to wait");
        assert!(cpu.intr_wait.is_some(), "an IntrWait request is recorded");
    }

    // VBlankIntrWait (0x05) forces r0=1/r1=1 (VBlank mask) regardless of the
    // register contents, so it always waits on the VBlank flag.
    #[test]
    fn vblankintrwait_waits_on_vblank() {
        let (mut cpu, mut mem) = setup();
        mem.write16(BIOS_INTERRUPT_REGISTER_ADDR, 0);
        // Deliberately set bogus r0/r1; 0x05 should override them.
        cpu.set_register_value(0, 0);
        cpu.set_register_value(1, 0);

        cpu.execute_swi(&mut mem, 0x05);

        assert_eq!(mem.peek16(IME_ADDR) & 1, 1);
        assert!(matches!(cpu.halt, HaltType::Halt), "VBlankIntrWait halts");
        assert!(cpu.intr_wait.is_some());
    }

    // IntrWait clears the awaited bit in the BIOS interrupt register so a stale
    // flag from a previous frame is not mistaken for a fresh one.
    #[test]
    fn intrwait_clears_awaited_flag() {
        let (mut cpu, mut mem) = setup();
        // VBlank flag already set from before; r0!=0 means "discard old, wait new".
        mem.write16(BIOS_INTERRUPT_REGISTER_ADDR, 0x0001);
        cpu.set_register_value(0, 1);
        cpu.set_register_value(1, 0x0001);

        cpu.execute_swi(&mut mem, 0x04);

        assert_eq!(
            mem.peek16(BIOS_INTERRUPT_REGISTER_ADDR) & 0x0001,
            0,
            "awaited flag cleared before waiting"
        );
    }

    // --- Unimplemented / unknown SWI ---

    // An unimplemented SWI number is a no-op: it must not panic or alter the halt
    // state (the implementation only logs a warning).
    #[test]
    fn unknown_swi_is_noop() {
        let (mut cpu, mut mem) = setup();
        let clk = cpu.execute_swi(&mut mem, 0xFF);
        assert_eq!(clk, 0);
        assert!(matches!(cpu.halt, HaltType::Normal), "unknown SWI changes nothing");
    }

    // The arithmetic/no-op SWIs that are declared but empty (e.g. Div 0x06,
    // Sqrt 0x08) return 0 clk and do not panic.
    #[test]
    fn declared_empty_swis_do_not_panic() {
        let (mut cpu, mut mem) = setup();
        for comment in [0x00, 0x01, 0x03, 0x0D] {
            assert_eq!(cpu.execute_swi(&mut mem, comment), 0, "SWI {comment:#X}");
        }
    }

    // Div cost = 4 + 13 * loops + 7, where loops is how far the denominator's
    // top bit is from the numerator's (at least 1), using absolute values.
    #[test]
    fn div_clk_scales_with_operand_bit_lengths() {
        let (mut cpu, mut mem) = setup();

        // 100 / 3: 7 bits vs 2 bits -> 5 loops.
        cpu.set_register_value(0, 100);
        cpu.set_register_value(1, 3);
        assert_eq!(cpu.execute_swi(&mut mem, 0x06), 4 + 13 * 5 + 7);

        // -100 / 3 costs the same as 100 / 3.
        cpu.set_register_value(0, (-100i32) as u32);
        cpu.set_register_value(1, 3);
        assert_eq!(cpu.execute_swi(&mut mem, 0x06), 4 + 13 * 5 + 7);

        // 3 / 100: denominator longer than numerator -> still 1 loop.
        cpu.set_register_value(0, 3);
        cpu.set_register_value(1, 100);
        assert_eq!(cpu.execute_swi(&mut mem, 0x06), 4 + 13 + 7);

        // DivArm swaps the inputs (r0 = denom, r1 = number), so 100 / 3 is 5 loops.
        cpu.set_register_value(0, 3);
        cpu.set_register_value(1, 100);
        assert_eq!(cpu.execute_swi(&mut mem, 0x07), 4 + 13 * 5 + 7);
    }

    #[test]
    fn arctan_matches_f64_atan() {
        let (mut cpu, mut mem) = setup();
        let mut worst = 0i32;

        for tan in (-0x4000i32..=0x4000).step_by(7) {
            cpu.set_register_value(0, tan as u32);
            cpu.execute_swi(&mut mem, 0x09);
            let got = cpu.get_register_value(0) as i32;

            let want = ((tan as f64 / 16384.0).atan() * 32768.0 / std::f64::consts::PI).round() as i32;
            worst = worst.max((got - want).abs());
        }

        assert!(worst <= 1, "worst error {worst}");
    }

    #[test]
    fn arctan2_matches_f64_atan2() {
        let (mut cpu, mut mem) = setup();
        let mut worst = 0i32;

        for step in 0..1024 {
            let angle = step as f64 / 1024.0 * std::f64::consts::TAU;
            let x = (angle.cos() * 0x3000 as f64).round() as i32;
            let y = (angle.sin() * 0x3000 as f64).round() as i32;

            cpu.set_register_value(0, x as u32);
            cpu.set_register_value(1, y as u32);
            cpu.execute_swi(&mut mem, 0x0A);
            let got = cpu.get_register_value(0) as i32;

            let want = ((y as f64).atan2(x as f64).rem_euclid(std::f64::consts::TAU) * 32768.0
                / std::f64::consts::PI)
                .round() as i32;
            let diff = (got - want).rem_euclid(0x10000);
            worst = worst.max(diff.min(0x10000 - diff));
        }

        assert!(worst <= 1, "worst error {worst}");
    }

    #[test]
    fn arctan2_axes() {
        let (mut cpu, mut mem) = setup();
        for (x, y, want) in [(1, 0, 0x0000), (0, 1, 0x4000), (-1, 0, 0x8000), (0, -1, 0xC000)] {
            cpu.set_register_value(0, x as u32);
            cpu.set_register_value(1, y as u32);
            cpu.execute_swi(&mut mem, 0x0A);
            assert_eq!(cpu.get_register_value(0), want, "x={x} y={y}");
        }
    }
}
