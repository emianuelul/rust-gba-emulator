//! Memory bus tests: reads/writes per region, mirroring, alignment, open-bus
//! behavior for unused/out-of-range areas, read-only/write-only regions, and the
//! per-region/per-width cycle counts (sequential vs non-sequential), including
//! the WAITCNT- and IMC-derived timings and their recompute on write.
//!
//! Expected values come from the GBA memory map in GBATEK, not from reading the
//! implementation. Where a detail is a documented hardware quirk it is called
//! out in the test comment.

#[cfg(test)]
mod bus {
    use crate::memory::GBAMemory;
    use crate::system_ctrl::registers::{IMC_ADDR, WAITCNT_ADDR};

    // Region base/size facts (GBATEK).
    const EWRAM: u32 = 0x0200_0000;
    const IWRAM: u32 = 0x0300_0000;
    const IO: u32 = 0x0400_0000;
    const PRAM: u32 = 0x0500_0000;
    const VRAM: u32 = 0x0600_0000;
    const OAM: u32 = 0x0700_0000;
    const ROM: u32 = 0x0800_0000;
    const SRAM: u32 = 0x0E00_0000;

    fn mem() -> GBAMemory {
        GBAMemory::new(vec![0u8; 0x400])
    }

    // -------- basic 8/16/32 read-write round trips per writable region --------

    // EWRAM stores and returns a byte at all three access widths.
    #[test]
    fn ewram_byte_half_word_round_trip() {
        let mut m = mem();
        m.write8(EWRAM, 0xAB);
        assert_eq!(m.peek8(EWRAM), 0xAB);
        m.write16(EWRAM + 2, 0xBEEF);
        assert_eq!(m.peek16(EWRAM + 2), 0xBEEF);
        m.write32(EWRAM + 4, 0xDEAD_BEEF);
        assert_eq!(m.peek32(EWRAM + 4), 0xDEAD_BEEF);
    }

    // IWRAM stores and returns values at all widths.
    #[test]
    fn iwram_round_trip() {
        let mut m = mem();
        m.write32(IWRAM + 0x100, 0x1234_5678);
        assert_eq!(m.peek32(IWRAM + 0x100), 0x1234_5678);
        assert_eq!(m.peek16(IWRAM + 0x100), 0x5678); // little-endian low half
        assert_eq!(m.peek8(IWRAM + 0x100), 0x78); // little-endian low byte
    }

    // Palette RAM, VRAM and OAM each round-trip a 16-bit value.
    #[test]
    fn display_regions_round_trip() {
        let mut m = mem();
        m.write16(PRAM + 0x10, 0x7FFF);
        assert_eq!(m.peek16(PRAM + 0x10), 0x7FFF);
        m.write16(VRAM + 0x20, 0x1234);
        assert_eq!(m.peek16(VRAM + 0x20), 0x1234);
        m.write16(OAM + 0x8, 0xABCD);
        assert_eq!(m.peek16(OAM + 0x8), 0xABCD);
    }

    // SRAM (cart backup) round-trips a byte.
    #[test]
    fn sram_round_trip() {
        let mut m = mem();
        m.write8(SRAM + 0x100, 0x5A);
        assert_eq!(m.peek8(SRAM + 0x100), 0x5A);
    }

    // Little-endian byte order: a 32-bit store appears as four ascending bytes.
    #[test]
    fn little_endian_byte_order() {
        let mut m = mem();
        m.write32(IWRAM, 0x0403_0201);
        assert_eq!(m.peek8(IWRAM), 0x01);
        assert_eq!(m.peek8(IWRAM + 1), 0x02);
        assert_eq!(m.peek8(IWRAM + 2), 0x03);
        assert_eq!(m.peek8(IWRAM + 3), 0x04);
    }

    // ---------------------------- mirroring ----------------------------

    // IWRAM is 32KB and mirrors through its whole 0x3000000-0x3FFFFFF region.
    #[test]
    fn iwram_mirrors_every_32kb() {
        let mut m = mem();
        m.write32(IWRAM, 0xCAFE_BABE);
        assert_eq!(m.peek32(IWRAM + 32 * 1024), 0xCAFE_BABE, "mirror at +32KB");
        assert_eq!(m.peek32(0x0300_8000), 0xCAFE_BABE);
        assert_eq!(m.peek32(0x03FF_8000), 0xCAFE_BABE, "top mirror");
    }

    // EWRAM is 256KB and mirrors every 256KB.
    #[test]
    fn ewram_mirrors_every_256kb() {
        let mut m = mem();
        m.write32(EWRAM, 0x1111_2222);
        assert_eq!(m.peek32(EWRAM + 256 * 1024), 0x1111_2222, "mirror at +256KB");
    }

    // Palette RAM is 1KB and mirrors every 1KB.
    #[test]
    fn pram_mirrors_every_1kb() {
        let mut m = mem();
        m.write16(PRAM, 0x4321);
        assert_eq!(m.peek16(PRAM + 1024), 0x4321, "PRAM mirror at +1KB");
    }

    // OAM is 1KB and mirrors every 1KB.
    #[test]
    fn oam_mirrors_every_1kb() {
        let mut m = mem();
        m.write16(OAM, 0x9876);
        assert_eq!(m.peek16(OAM + 1024), 0x9876, "OAM mirror at +1KB");
    }

    // VRAM mirrors in 128KB units, and within each unit the upper 32KB
    // (0x18000-0x1FFFF) mirror the 0x10000-0x17FFF block (GBATEK: 64K+32K+32K).
    #[test]
    fn vram_128kb_mirror_and_upper_block_quirk() {
        let mut m = mem();
        // Write into the second 32KB block (physical 0x10000).
        m.write16(VRAM + 0x1_0000, 0x0F0F);
        // The 0x18000 region maps back onto 0x10000 (the quirk).
        assert_eq!(m.peek16(VRAM + 0x1_8000), 0x0F0F, "0x18000 mirrors 0x10000");
        // Whole thing mirrors every 128KB.
        assert_eq!(m.peek16(VRAM + 0x2_0000 + 0x1_0000), 0x0F0F, "128KB mirror");
    }

    const DISPCNT: u32 = 0x0400_0000;

    fn set_bg_mode(m: &mut GBAMemory, mode: u16) {
        m.write16(DISPCNT, mode);
        assert_eq!(m.registers.dispcnt.bg_mode, mode as u8);
    }

    #[test]
    fn pram_byte_write_duplicates_into_halfword() {
        let mut m = mem();
        m.write16(PRAM + 0x20, 0x1234);
        m.write8(PRAM + 0x20, 0xAB);
        assert_eq!(m.peek16(PRAM + 0x20), 0xABAB);

        m.write16(PRAM + 0x40, 0x1234);
        m.write8(PRAM + 0x41, 0xCD);
        assert_eq!(m.peek16(PRAM + 0x40), 0xCDCD);
        assert_eq!(m.peek16(PRAM + 0x42), 0x0000);
        assert_eq!(m.peek16(PRAM + 0x3E), 0x0000);
    }

    #[test]
    fn pram_byte_write_respects_1kb_mirror() {
        let mut m = mem();
        m.write8(PRAM + 0x400 + 0x11, 0x5A);
        assert_eq!(m.peek16(PRAM + 0x10), 0x5A5A);
    }

    #[test]
    fn bg_vram_byte_write_duplicates_into_halfword() {
        for mode in [0u16, 3] {
            let mut m = mem();
            set_bg_mode(&mut m, mode);
            m.write8(VRAM + 0x100, 0x12);
            assert_eq!(m.peek16(VRAM + 0x100), 0x1212, "mode {mode} even byte");
            m.write8(VRAM + 0x203, 0x34);
            assert_eq!(m.peek16(VRAM + 0x202), 0x3434, "mode {mode} odd byte");
            assert_eq!(m.peek16(VRAM + 0x200), 0x0000, "mode {mode} neighbour");
        }
    }

    #[test]
    fn vram_obj_boundary_tile_modes() {
        for mode in 0u16..=2 {
            let mut m = mem();
            set_bg_mode(&mut m, mode);
            m.write8(VRAM + 0xFFFF, 0x77);
            assert_eq!(m.peek16(VRAM + 0xFFFE), 0x7777, "mode {mode}: last BG byte");
            m.write16(VRAM + 0x1_0000, 0x1234);
            m.write8(VRAM + 0x1_0000, 0xEE);
            m.write8(VRAM + 0x1_0001, 0xEE);
            assert_eq!(m.peek16(VRAM + 0x1_0000), 0x1234, "mode {mode}: OBJ ignored");
            m.write8(VRAM + 0x1_4000, 0xEE);
            assert_eq!(m.peek16(VRAM + 0x1_4000), 0x0000, "mode {mode}: 0x14000 is OBJ");
        }
    }

    #[test]
    fn vram_obj_boundary_bitmap_modes() {
        for mode in 3u16..=5 {
            let mut m = mem();
            set_bg_mode(&mut m, mode);
            m.write8(VRAM + 0x1_0000, 0x42);
            assert_eq!(m.peek16(VRAM + 0x1_0000), 0x4242, "mode {mode}: 0x10000 is BG");
            m.write8(VRAM + 0x1_3FFF, 0x43);
            assert_eq!(m.peek16(VRAM + 0x1_3FFE), 0x4343, "mode {mode}: last BG byte");
            m.write16(VRAM + 0x1_4000, 0x1234);
            m.write8(VRAM + 0x1_4000, 0xEE);
            m.write8(VRAM + 0x1_4001, 0xEE);
            assert_eq!(m.peek16(VRAM + 0x1_4000), 0x1234, "mode {mode}: OBJ ignored");
        }
    }

    #[test]
    fn vram_byte_write_mirrored_address() {
        let mut m = mem();
        set_bg_mode(&mut m, 0);
        m.write8(VRAM + 0x2_0101, 0x99);
        assert_eq!(m.peek16(VRAM + 0x100), 0x9999);

        m.write8(VRAM + 0x1_8000, 0x99);
        assert_eq!(m.peek16(VRAM + 0x1_0000), 0x0000);

        set_bg_mode(&mut m, 3);
        m.write8(VRAM + 0x1_8000, 0x99);
        assert_eq!(m.peek16(VRAM + 0x1_0000), 0x9999);
        m.write8(VRAM + 0x1_C000, 0x99);
        assert_eq!(m.peek16(VRAM + 0x1_4000), 0x0000);
    }

    #[test]
    fn oam_byte_write_ignored() {
        let mut m = mem();
        m.write16(OAM + 0x10, 0xBEEF);
        m.write8(OAM + 0x10, 0x11);
        m.write8(OAM + 0x11, 0x22);
        m.write8(OAM + 0x400 + 0x10, 0x33);
        assert_eq!(m.peek16(OAM + 0x10), 0xBEEF);
    }

    #[test]
    fn wide_display_writes_not_duplicated() {
        let mut m = mem();
        m.write16(PRAM + 0x2, 0x1234);
        m.write32(PRAM + 0x8, 0xDEAD_BEEF);
        assert_eq!(m.peek16(PRAM + 0x2), 0x1234);
        assert_eq!(m.peek32(PRAM + 0x8), 0xDEAD_BEEF);

        m.write16(VRAM + 0x2, 0x1234);
        m.write32(VRAM + 0x1_0000, 0xCAFE_BABE);
        assert_eq!(m.peek16(VRAM + 0x2), 0x1234);
        assert_eq!(m.peek32(VRAM + 0x1_0000), 0xCAFE_BABE);

        m.write16(OAM + 0x2, 0x1234);
        m.write32(OAM + 0x8, 0x0102_0304);
        assert_eq!(m.peek16(OAM + 0x2), 0x1234);
        assert_eq!(m.peek32(OAM + 0x8), 0x0102_0304);
    }

    #[test]
    fn display_byte_write_timing_unchanged() {
        let mut m = mem();
        assert_eq!(m.write8(PRAM + 0x10, 0x1), 1);
        assert_eq!(m.write8(VRAM + 0x10, 0x1), 1);
        assert_eq!(m.write8(VRAM + 0x1_0000, 0x1), 1);
        assert_eq!(m.write8(OAM + 0x10, 0x1), 1);
    }

    // ---------------------------- alignment ----------------------------

    // read16 force-aligns to a halfword boundary (drops bit 0).
    #[test]
    fn read16_force_aligns() {
        let mut m = mem();
        m.write16(IWRAM + 4, 0xABCD);
        let (data, _) = m.read16(IWRAM + 5); // misaligned by 1
        assert_eq!(data, 0xABCD, "read16 ignores bit 0 of the address");
    }

    // read32 force-aligns to a word boundary (drops bits 0-1).
    #[test]
    fn read32_force_aligns() {
        let mut m = mem();
        m.write32(IWRAM + 8, 0x1122_3344);
        let (data, _) = m.read32(IWRAM + 10); // misaligned
        assert_eq!(data, 0x1122_3344, "read32 ignores bits 0-1 of the address");
    }

    // write16/write32 also force-align, so a misaligned store lands on the base.
    #[test]
    fn write_force_aligns() {
        let mut m = mem();
        m.write32(IWRAM + 3, 0xAAAA_BBBB); // aligns down to IWRAM
        assert_eq!(m.peek32(IWRAM), 0xAAAA_BBBB);
    }

    // ---------------------- read-only / write-only ----------------------

    // ROM is read-only: a write is ignored (GamePak ROM cannot be written).
    #[test]
    fn rom_is_read_only() {
        let mut m = GBAMemory::new(vec![0x11u8; 0x100]);
        let before = m.peek32(ROM);
        m.write32(ROM, 0xDEAD_BEEF);
        assert_eq!(m.peek32(ROM), before, "ROM write must be ignored");
    }

    // A ROM read inside the loaded image returns the ROM bytes.
    #[test]
    fn rom_read_returns_loaded_bytes() {
        let m = GBAMemory::new(vec![0x12, 0x34, 0x56, 0x78]);
        assert_eq!(m.peek32(ROM), 0x7856_3412, "little-endian ROM word");
    }

    // ROM read past the end of the cart returns the open-bus pattern GBATEK
    // describes: each 16-bit unit reads back its own halfword address (addr/2).
    #[test]
    fn rom_out_of_bounds_open_bus() {
        let m = GBAMemory::new(vec![0u8; 4]); // tiny ROM
        // At an even halfword past the image, the low 16 bits = (addr>>1)&0xFFFF.
        let addr = ROM + 0x100;
        let expected = ((addr >> 1) & 0xFFFF) as u16;
        assert_eq!(m.peek16(addr), expected, "ROM open-bus halfword");
    }

    // ------------------------- unused ranges -------------------------

    // Reads from an unused internal area return the last fetched opcode (open
    // bus), selected by the low address bits. GBATEK: unused memory reads return
    // recent prefetched values.
    #[test]
    fn unused_internal_area_returns_fetched_opcode() {
        let m = mem();
        m.set_fetched_opcode(0xAABB_CCDD);
        // 0x00004000-0x01FFFFFF is an unused internal gap.
        assert_eq!(m.peek8(0x0000_4000), 0xDD, "byte 0 of fetched opcode");
        assert_eq!(m.peek8(0x0000_4001), 0xCC, "byte 1 of fetched opcode");
        assert_eq!(m.peek16(0x0100_0000), 0xCCDD, "low half of fetched opcode");
    }

    // Writing to an unused area is a no-op that must not panic.
    #[test]
    fn unused_area_write_is_noop() {
        let mut m = mem();
        m.write32(0x0100_0000, 0x1234_5678); // unused gap
        // Nothing to assert except that it didn't panic and reads stay open-bus.
        m.set_fetched_opcode(0);
        assert_eq!(m.peek32(0x0100_0000), 0);
    }

    // A fully out-of-range address (past 0x0FFFFFFF) returns 0 from peek and
    // must not panic.
    #[test]
    fn out_of_range_peek_is_zero() {
        let m = mem();
        assert_eq!(m.peek32(0x1000_0000), 0);
        assert_eq!(m.peek16(0x1000_0000), 0);
        assert_eq!(m.peek8(0x1000_0000), 0);
    }

    // ------------------- IF write-1-to-clear semantics -------------------

    // The IF register (0x4000202) is acknowledge-by-writing-1: writing a bit
    // clears it rather than setting it (GBATEK).
    #[test]
    fn if_register_write_one_clears() {
        let mut m = mem();
        // Raise some IF bits directly, then ack two of them.
        m.raise_if_interrupt(0b1111);
        assert_eq!(m.peek16(0x0400_0202) & 0xF, 0b1111);
        m.write16(0x0400_0202, 0b0101); // ack bits 0 and 2
        assert_eq!(m.peek16(0x0400_0202) & 0xF, 0b1010, "written 1s are cleared");
    }

    // A normal I/O register (not IF) is written straight through.
    #[test]
    fn normal_io_register_write_through() {
        let mut m = mem();
        m.write16(0x0400_0208, 0x0001); // IME
        assert_eq!(m.peek16(0x0400_0208), 0x0001);
    }

    // --------------------------- cycle timing ---------------------------
    // All timing expectations derive from GBATEK "Memory Timings". The engine's
    // non-sequential path is forced by setting last_access to a far address.

    fn nonseq(m: &GBAMemory, addr: u32, bytes: u32) -> u32 {
        m.set_last_access(0xFFFF_FFF0, 4); // guarantees non-sequential
        m.get_access_clk(addr, bytes, m.is_sequential(addr))
    }

    // BIOS, IWRAM, I/O and OAM are 1-cycle at every width.
    #[test]
    fn fast_regions_are_one_cycle() {
        let m = mem();
        for &base in &[0x0000_0000u32, IWRAM, IO, OAM] {
            assert_eq!(nonseq(&m, base, 1), 1, "{base:#X} 8-bit");
            assert_eq!(nonseq(&m, base, 2), 1, "{base:#X} 16-bit");
            assert_eq!(nonseq(&m, base, 4), 1, "{base:#X} 32-bit");
        }
    }

    // PRAM and VRAM take 1 cycle for 8/16-bit but 2 cycles for 32-bit (16-bit
    // bus accessed twice).
    #[test]
    fn pram_vram_32bit_costs_two() {
        let m = mem();
        for &base in &[PRAM, VRAM] {
            assert_eq!(nonseq(&m, base, 1), 1);
            assert_eq!(nonseq(&m, base, 2), 1);
            assert_eq!(nonseq(&m, base, 4), 2, "{base:#X} 32-bit is two cycles");
        }
    }

    // EWRAM when disabled (the on-chip-WRAM fallback) is 1 cycle.
    #[test]
    fn ewram_disabled_is_one_cycle() {
        let mut m = mem();
        m.cache.use_ewram = false;
        assert_eq!(m.get_access_clk(EWRAM, 4, false), 1);
    }

    // EWRAM when enabled uses its wait cache: 16-bit = ewram_wait, 32-bit = 2x.
    // After reset the default IMC (0x0D000020) gives wait code 13 ->
    // ewram_wait = (15-13)+1 = 3.
    #[test]
    fn ewram_enabled_uses_wait_cache() {
        let m = mem(); // new() programs IMC = 0x0D000020 -> enable, wait code 13
        assert!(m.cache.use_ewram, "default IMC enables EWRAM");
        assert_eq!(m.cache.ewram_wait, 3);
        assert_eq!(m.get_access_clk(EWRAM, 2, false), 3, "16-bit = ewram_wait");
        assert_eq!(m.get_access_clk(EWRAM, 4, false), 6, "32-bit = 2x ewram_wait");
    }

    // ROM non-sequential 16-bit cost is the WS0 N cycle from WAITCNT. With the
    // reset WAITCNT (0x4317: ws0_first=1 -> N=3, stored N+1=4) a non-seq 16-bit
    // ROM access costs 4.
    #[test]
    fn rom_nonsequential_uses_ws0_n() {
        let m = mem();
        // WAITCNT reset value sets WS0 N code 1 (=3 cycles, stored 4).
        assert_eq!(m.cache.ns0_wait.0, 4, "WS0 N stored value");
        assert_eq!(nonseq(&m, ROM, 2), 4, "non-seq 16-bit ROM = WS0 N");
    }

    // ROM sequential 16-bit cost is the WS0 S cycle. A sequential access is one
    // whose address directly follows the previous access.
    #[test]
    fn rom_sequential_uses_ws0_s() {
        let m = mem();
        let s = m.cache.ns0_wait.1;
        // Prime last_access so ROM+2 is sequential after ROM.
        m.set_last_access(ROM, 2);
        assert!(m.is_sequential(ROM + 2));
        assert_eq!(m.get_access_clk(ROM + 2, 2, true), s, "seq 16-bit ROM = WS0 S");
    }

    // ROM 32-bit non-sequential = N + S (one non-seq halfword then one seq).
    #[test]
    fn rom_32bit_nonseq_is_n_plus_s() {
        let m = mem();
        let (n, s) = m.cache.ns0_wait;
        assert_eq!(nonseq(&m, ROM, 4), n + s);
    }

    // A ROM access that lands exactly on a 128KB boundary is always treated as
    // non-sequential (GBATEK: ROM address wrapping forces a non-seq access).
    #[test]
    fn rom_128kb_boundary_forces_nonsequential() {
        let m = mem();
        let (n, _s) = m.cache.ns0_wait;
        m.set_last_access(ROM + 0x2_0000 - 2, 2); // previous access just before boundary
        // Even though sequential by address, the 128KB-aligned address uses N.
        assert_eq!(m.get_access_clk(ROM + 0x2_0000, 2, true), n, "boundary = non-seq");
    }

    // SRAM uses its own single wait value (sram_wait) regardless of width.
    #[test]
    fn sram_uses_sram_wait() {
        let m = mem();
        let w = m.cache.sram_wait;
        assert_eq!(m.get_access_clk(SRAM, 1, false), w);
        assert_eq!(m.get_access_clk(SRAM, 4, false), w);
    }

    // --------------------- WAITCNT / IMC recompute on write ---------------------

    // Writing WAITCNT recomputes the wait caches. Changing WS0 from reset to
    // N code 0 (=4, stored 5) must be visible immediately.
    #[test]
    fn writing_waitcnt_recomputes_cache() {
        let mut m = mem();
        assert_eq!(m.cache.ns0_wait.0, 4, "reset WS0 N stored value");
        m.write16(WAITCNT_ADDR, 0x0000); // all wait codes 0 -> WS0 N=4 stored 5
        assert_eq!(m.cache.ns0_wait.0, 5, "WAITCNT write recomputed WS0 N");
    }

    // A byte write that merely touches WAITCNT still triggers the recompute.
    #[test]
    fn byte_write_touching_waitcnt_recomputes() {
        let mut m = mem();
        m.write8(WAITCNT_ADDR, 0x00);
        // Low byte 0 => SRAM code 0 (=4, stored 5) and WS0 fields 0.
        assert_eq!(m.cache.sram_wait, 5);
    }

    // Writing IMC recomputes the EWRAM cache (enable flag and wait value).
    #[test]
    fn writing_imc_recomputes_cache() {
        let mut m = mem();
        // Disable EWRAM via IMC (clear enable bit 5), keep a valid wait code.
        m.write32(IMC_ADDR, 0x0D00_0000);
        assert!(!m.cache.use_ewram, "IMC write cleared EWRAM enable");
    }

    // is_sequential reports true only when the address directly follows the
    // previous access (addr == last_addr + last_size).
    #[test]
    fn is_sequential_tracks_previous_access() {
        let m = mem();
        m.set_last_access(IWRAM, 4);
        assert!(m.is_sequential(IWRAM + 4));
        assert!(!m.is_sequential(IWRAM + 8));
        assert!(!m.is_sequential(IWRAM));
    }

    // read8/read16/read32 update last_access so a following adjacent read is
    // sequential.
    #[test]
    fn reads_update_last_access() {
        let m = mem();
        let _ = m.read32(IWRAM);
        assert!(m.is_sequential(IWRAM + 4), "read32 set last_access to (IWRAM,4)");
    }

    #[test]
    fn pokes_write_without_updating_last_access() {
        let mut m = mem();
        m.set_last_access(IWRAM, 4);

        m.poke8(IWRAM + 0x10, 0xAB);
        assert_eq!(m.peek8(IWRAM + 0x10), 0xAB);
        assert!(m.is_sequential(IWRAM + 4), "poke8 must not update last_access");

        m.poke16(IWRAM + 0x21, 0xBEEF);
        assert_eq!(m.peek16(IWRAM + 0x20), 0xBEEF);
        assert!(m.is_sequential(IWRAM + 4), "poke16 must not update last_access");

        m.poke32(IWRAM + 0x33, 0xDEAD_C0DE);
        assert_eq!(m.peek32(IWRAM + 0x30), 0xDEAD_C0DE);
        assert!(m.is_sequential(IWRAM + 4), "poke32 must not update last_access");
    }

    const TIMER_BASES: [u32; 4] = [0x0400_0100, 0x0400_0104, 0x0400_0108, 0x0400_010C];

    fn seed_io16(m: &mut GBAMemory, addr: u32, value: u16) {
        let idx = (addr - IO) as usize;
        let bytes = value.to_le_bytes();
        m.internal.io_registers[idx] = bytes[0];
        m.internal.io_registers[idx + 1] = bytes[1];
    }

    // write16 to each TMxCNT_L updates reload[i] without overwriting counter bytes in io_registers.
    #[test]
    fn timer_write16_updates_reload_without_clobbering_io() {
        let mut m = mem();
        for (i, &base) in TIMER_BASES.iter().enumerate() {
            let counter = 0xAA00 + i as u16;
            let reload = 0x1200 + i as u16;
            seed_io16(&mut m, base, counter);

            m.write16(base, reload);

            assert_eq!(m.get_timer_reload(i), reload, "timer {i} reload latch");
            assert_eq!(m.peek16(base), counter, "timer {i} counter bytes preserved");
        }
    }

    // write8 to base and base + 1 splices little-endian bytes into reload[i] without touching io_registers.
    #[test]
    fn timer_write8_splices_le_bytes_into_reload() {
        let mut m = mem();
        for (i, &base) in TIMER_BASES.iter().enumerate() {
            let counter = 0xBB00 + i as u16;
            seed_io16(&mut m, base, counter);
            m.write16(base, 0x1122);

            m.write8(base, 0x78 + i as u8);
            assert_eq!(m.get_timer_reload(i), 0x1178 + i as u16, "timer {i} low byte");
            assert_eq!(m.peek16(base), counter, "timer {i} counter unchanged after low byte write");

            m.write8(base + 1, 0x56 + i as u8);
            assert_eq!(
                m.get_timer_reload(i),
                ((0x56 + i as u16) << 8) | (0x78 + i as u16),
                "timer {i} high byte"
            );
            assert_eq!(m.peek16(base), counter, "timer {i} counter unchanged after high byte write");
        }
    }

    // write32 to base stores low 16 bits in reload[i] and forwards high 16 bits to TMxCNT_H.
    #[test]
    fn timer_write32_splits_reload_and_control() {
        let mut m = mem();
        for (i, &base) in TIMER_BASES.iter().enumerate() {
            let counter = 0xCC00 + i as u16;
            let reload = 0x3400 + i as u16;
            let ctrl = 0x00C0 + i as u16;
            seed_io16(&mut m, base, counter);

            m.write32(base, ((ctrl as u32) << 16) | reload as u32);

            assert_eq!(m.get_timer_reload(i), reload, "timer {i} low half -> reload");
            assert_eq!(m.peek16(base + 2), ctrl, "timer {i} high half -> TMxCNT_H");
            assert_eq!(m.peek16(base), counter, "timer {i} counter bytes preserved");
        }
    }

    // 8/16/32-bit reads and peeks of timer registers return the counter bytes, not the reload latch.
    #[test]
    fn timer_reads_return_counter_not_reload() {
        let mut m = mem();
        let base = TIMER_BASES[1];
        seed_io16(&mut m, base, 0x1357);
        m.write16(base, 0xDEAD);
        m.write16(base + 2, 0x00C2);

        assert_eq!(m.peek8(base), 0x57);
        assert_eq!(m.peek8(base + 1), 0x13);
        assert_eq!(m.read8(base).0, 0x57);
        assert_eq!(m.read8(base + 1).0, 0x13);
        assert_eq!(m.peek16(base), 0x1357);
        assert_eq!(m.read16(base).0, 0x1357);
        assert_eq!(m.peek32(base), 0x00C2_1357);
        assert_eq!(m.read32(base).0, 0x00C2_1357);
    }

    // Writing TMxCNT_H (base + 2 / base + 3) leaves reload[i] untouched.
    #[test]
    fn timer_control_write_does_not_affect_reload() {
        let mut m = mem();
        for (i, &base) in TIMER_BASES.iter().enumerate() {
            m.write16(base, 0x4321 + i as u16);
            m.write16(base + 2, 0x00C7);
            assert_eq!(m.get_timer_reload(i), 0x4321 + i as u16);
            assert_eq!(m.peek16(base + 2), 0x00C7);

            m.write8(base + 2, 0x81);
            m.write8(base + 3, 0x00);
            assert_eq!(m.get_timer_reload(i), 0x4321 + i as u16);
            assert_eq!(m.peek16(base + 2), 0x0081);
        }
    }

    // publish_timer_counter writes io_registers directly without clobbering reload[i] or last_access.
    #[test]
    fn publish_timer_counter_bypasses_reload_and_last_access() {
        let mut m = mem();
        for (i, &base) in TIMER_BASES.iter().enumerate() {
            let reload = 0x4000 + i as u16;
            let published = 0xBEE0 + i as u16;
            m.write16(base, reload);
            m.set_last_access(IWRAM, 4);

            m.publish_timer_counter(i, published);

            assert_eq!(m.peek16(base), published, "timer {i} counter must be readable on the bus");
            assert_eq!(m.get_timer_reload(i), reload, "timer {i} reload latch must not be overwritten");
            assert!(m.is_sequential(IWRAM + 4), "timer {i} publish must not update last_access");
        }
    }

    // Unaligned write16/write32 to timer registers force-align down to the halfword/word boundary.
    #[test]
    fn timer_unaligned_write16_and_write32_align_down() {
        let mut m = mem();
        let base = TIMER_BASES[0];
        seed_io16(&mut m, base, 0x55AA);

        m.write16(base + 1, 0x2468);
        assert_eq!(m.get_timer_reload(0), 0x2468);
        assert_eq!(m.peek16(base), 0x55AA);

        m.write16(base + 3, 0x00C1);
        assert_eq!(m.peek16(base + 2), 0x00C1);
        assert_eq!(m.get_timer_reload(0), 0x2468);

        m.write32(base + 2, 0x0083_9ABC);
        assert_eq!(m.get_timer_reload(0), 0x9ABC);
        assert_eq!(m.peek16(base + 2), 0x0083);
        assert_eq!(m.peek16(base), 0x55AA);
    }

    #[test]
    fn io_unused_bits_are_masked_on_write() {
        let mut m = mem();

        m.write16(0x0400_0000, 0xFFFF);
        assert_eq!(m.peek16(0x0400_0000), 0xFFF7);

        m.write16(0x0400_0004, 0xFFFF);
        assert_eq!(m.peek16(0x0400_0004), 0xFFF8);

        m.write16(0x0400_0006, 0xFFFF);
        assert_eq!(m.peek16(0x0400_0006), 0x0000);

        m.write16(0x0400_0008, 0xFFFF);
        assert_eq!(m.peek16(0x0400_0008), 0xDFFF);
        m.write16(0x0400_000A, 0xFFFF);
        assert_eq!(m.peek16(0x0400_000A), 0xDFFF);
        m.write16(0x0400_000C, 0xFFFF);
        assert_eq!(m.peek16(0x0400_000C), 0xFFFF);
        m.write16(0x0400_000E, 0xFFFF);
        assert_eq!(m.peek16(0x0400_000E), 0xFFFF);

        for offset in (0x010u32..=0x01E).step_by(2) {
            m.write16(IO + offset, 0xFFFF);
            assert_eq!(m.peek_io16(IO + offset), 0x01FF);
        }

        for &addr in &[0x0400_0028u32, 0x0400_002C, 0x0400_0038, 0x0400_003C] {
            m.write32(addr, 0xFFFF_FFFF);
            assert_eq!(m.peek_io32(addr), 0x0FFF_FFFF);
        }

        for &addr in &[0x0400_00B0u32, 0x0400_00B4, 0x0400_00C0, 0x0400_00CC] {
            m.write32(addr, 0xFFFF_FFFF);
            assert_eq!(m.peek_io32(addr), 0x07FF_FFFF);
        }
        for &addr in &[0x0400_00BCu32, 0x0400_00C8, 0x0400_00D4, 0x0400_00D8] {
            m.write32(addr, 0xFFFF_FFFF);
            assert_eq!(m.peek_io32(addr), 0x0FFF_FFFF);
        }

        for &addr in &[0x0400_00B8u32, 0x0400_00C4, 0x0400_00D0] {
            m.write16(addr, 0xFFFF);
            assert_eq!(m.peek_io16(addr), 0x3FFF);
        }
        m.write16(0x0400_00DC, 0xFFFF);
        assert_eq!(m.peek_io16(0x0400_00DC), 0xFFFF);

        for &addr in &[0x0400_00BAu32, 0x0400_00C6, 0x0400_00D2] {
            m.write16(addr, 0xFFFF);
            assert_eq!(m.peek16(addr), 0xF7E0);
        }
        m.write16(0x0400_00DE, 0xFFFF);
        assert_eq!(m.peek16(0x0400_00DE), 0xFFE0);

        for &addr in &[0x0400_0102u32, 0x0400_0106, 0x0400_010A, 0x0400_010E] {
            m.write16(addr, 0xFFFF);
            assert_eq!(m.peek16(addr), 0x00C7);
        }

        m.write16(0x0400_0130, 0xFFFF);
        assert_eq!(m.peek16(0x0400_0130), 0x0000);
        m.write16(0x0400_0132, 0xFFFF);
        assert_eq!(m.peek16(0x0400_0132), 0xC3FF);

        m.write16(0x0400_0200, 0xFFFF);
        assert_eq!(m.peek16(0x0400_0200), 0x3FFF);
        m.raise_if_interrupt(0x3FFF);
        m.write16(0x0400_0202, 0xFFFF);
        assert_eq!(m.peek16(0x0400_0202), 0x0000);
        m.write16(0x0400_0204, 0xFFFF);
        assert_eq!(m.peek16(0x0400_0204), 0x5FFF);
        m.write16(0x0400_0206, 0xFFFF);
        assert_eq!(m.peek16(0x0400_0206), 0x0000);
        m.write32(0x0400_0208, 0xFFFF_FFFF);
        assert_eq!(m.peek32(0x0400_0208), 0x0000_0001);
    }

    #[test]
    fn write_only_io_reads_open_bus() {
        let mut m = mem();
        m.set_fetched_opcode(0xDEAD_DEAD);

        for offset in (0x010u32..=0x03E).step_by(2) {
            m.write16(IO + offset, 0xFFFF);
            assert_eq!(m.peek16(IO + offset), 0xDEAD);
        }

        for base in [0x0400_00B0u32, 0x0400_00BC, 0x0400_00C8, 0x0400_00D4] {
            m.write32(base, 0xFFFF_FFFF);
            m.write32(base + 4, 0xFFFF_FFFF);
            m.write16(base + 8, 0xFFFF);
            assert_eq!(m.peek32(base), 0xDEAD_DEAD);
            assert_eq!(m.peek32(base + 4), 0xDEAD_DEAD);
            assert_eq!(m.peek16(base + 8), 0x0000);
            assert_ne!(m.peek_io32(base), 0xDEAD_DEAD);
        }

        assert_eq!(m.peek16(0x0400_0206), 0xDEAD);
        assert_eq!(m.peek16(0x0400_020A), 0xDEAD);
    }

    #[test]
    fn hardware_publishers_bypass_write_masks() {
        use crate::input::registers::{RegKeyinput, KEYINPUT_ADDR};
        use crate::ppu::registers::{RegDispstat, RegVcount, DISPSTAT_ADDR, VCOUNT_ADDR};

        let mut m = mem();

        m.publish_dispstat(RegDispstat {
            vblank_flag: true,
            hblank_flag: true,
            ..Default::default()
        });
        assert_eq!(m.peek16(DISPSTAT_ADDR) & 0b11, 0b11);
        assert!(m.registers.dispstat.vblank_flag);

        m.publish_vcount(RegVcount { current_scanline: 150 });
        assert_eq!(m.peek16(VCOUNT_ADDR), 150);
        assert_eq!(m.registers.vcount.current_scanline, 150);

        m.publish_keyinput(RegKeyinput {
            a_btn: true,
            ..Default::default()
        });
        assert_eq!(m.peek16(KEYINPUT_ADDR), 1);
        assert!(m.registers.keyinput.a_btn);
    }
}

#[cfg(test)]
mod register_cache {
    use crate::dma::registers::DMAX_ADDRS;
    use crate::input::registers::KEYCNT_ADDR;
    use crate::interrupt::registers::{IE_ADDR, IF_ADDR, IME_ADDR};
    use crate::memory::GBAMemory;
    use crate::ppu::registers::{BGXCNT_ADDR, DISPCNT_ADDR, DISPSTAT_ADDR};
    use crate::system_ctrl::registers::{IMC_ADDR, WAITCNT_ADDR};
    use crate::timers::registers::TIMERXCNT_COUNTER_RELOAD_ADDRS;

    fn mem() -> GBAMemory {
        GBAMemory::new(vec![0u8; 0x400])
    }

    #[test]
    fn byte_write_updates_whole_register() {
        let mut m = mem();
        m.write8(DISPCNT_ADDR, 0x03);
        m.write8(DISPCNT_ADDR + 1, 0x04);
        assert_eq!(m.registers.dispcnt.bg_mode, 3);
        assert!(m.registers.dispcnt.disp_bg2);

        m.write8(0x0400_00DF, 0x80);
        assert!(m.registers.dma[3].enable);

        m.write8(0x0400_010F, 0x00);
        m.write8(0x0400_010E, 0x80);
        assert!(m.registers.timer[3].enabled);
    }

    #[test]
    fn word_write_updates_both_halves() {
        let mut m = mem();
        m.write32(BGXCNT_ADDR, 0x0002_0001);
        assert_eq!(m.registers.bgcnt[0].bg_priority, 1);
        assert_eq!(m.registers.bgcnt[1].bg_priority, 2);

        m.raise_if_interrupt(0b11);
        m.write32(IE_ADDR, 0x0001_0003);
        assert_eq!(u16::from(m.registers.ie), 0b11);
        assert_eq!(u16::from(m.registers.if_), 0b10);
    }

    #[test]
    fn if_cache_tracks_raise_and_ack() {
        let mut m = mem();
        m.raise_if_interrupt(1 << 3);
        assert!(m.registers.if_.timer0);
        m.write16(IF_ADDR, 1 << 3);
        assert!(!m.registers.if_.timer0);
    }

    #[test]
    fn ime_cache_tracks_writes() {
        let mut m = mem();
        m.write16(IME_ADDR, 1);
        assert!(m.registers.ime.enable);
        m.write32(IME_ADDR, 0);
        assert!(!m.registers.ime.enable);
    }

    #[test]
    fn timer_reload_write_does_not_touch_cached_counter() {
        let mut m = mem();
        m.publish_timer_counter(1, 0x1234);
        assert_eq!(m.registers.timer[1].counter_reload, 0x1234);

        m.write32(TIMERXCNT_COUNTER_RELOAD_ADDRS[1], 0x00C0_FFFF);
        assert_eq!(m.get_timer_reload(1), 0xFFFF);
        assert_eq!(m.registers.timer[1].counter_reload, 0x1234);
        assert!(m.registers.timer[1].enabled);
        assert!(m.registers.timer[1].irq);
    }

    #[test]
    fn write_masks_apply_before_caching() {
        let mut m = mem();
        m.write16(DISPSTAT_ADDR, 0xFFFF);
        assert_eq!(u16::from(m.registers.dispstat), m.peek16(DISPSTAT_ADDR) & 0xFF3F);

        m.write32(DMAX_ADDRS[0], 0xFFFF_FFFF);
        assert!(!m.registers.dma[0].gp_drq);
        assert_eq!(m.registers.dma[0].word_count, 0x3FFF);
    }

    #[test]
    fn dma_addresses_are_cached_masked() {
        let mut m = mem();
        m.write32(0x0400_00B0, 0xFFFF_FFFF);
        m.write32(0x0400_00D8, 0xFFFF_FFFF);
        assert_eq!(m.registers.dma_sad[0], 0x07FF_FFFF);
        assert_eq!(m.registers.dma_dad[3], 0x0FFF_FFFF);
    }

    #[test]
    fn input_and_sysctrl_cached() {
        let mut m = mem();
        m.write16(KEYCNT_ADDR, 0x0001);
        assert!(m.registers.keycnt.a_btn);
        assert_eq!(u32::from(m.registers.waitcnt), m.peek32(WAITCNT_ADDR) & 0xDFFF);
        assert_eq!(u32::from(m.registers.imc), m.peek32(IMC_ADDR) & 0x0F00_0029);
    }
}
