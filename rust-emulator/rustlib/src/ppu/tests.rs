//! PPU tests: DISPSTAT/VCOUNT progression, HBlank/VBlank flags and their IRQs,
//! VCOUNT-match IRQ, scanline wrap, multi-scanline steps, frame_ready, and the
//! background drawing modes (0, 3, 4, 5 and the affine path for 1/2).
//!
//! Timing facts come from GBATEK's LCD timing (240+68 = 308 dots per line is not
//! modeled here; this core uses 1232 cycles/line, 960 for HDraw, 160 visible +
//! 68 vblank = 228 lines). Colour expectations come from the BGR555->RGBA
//! conversion defined by the GBA's 15-bit colour format.

#[cfg(test)]
mod ppu_tests {
    use crate::interrupt::registers::IF_ADDR;
    use crate::memory::GBAMemory;
    use crate::ppu::registers::{DISPCNT_ADDR, DISPSTAT_ADDR, VCOUNT_ADDR};
    use crate::ppu::Ppu;
    use crate::util::constants::{PRAM_START, SCANLINE_CYCLES, VRAM_START};

    const HDRAW: u32 = 960;
    const LINE: u32 = SCANLINE_CYCLES; // 1232

    fn setup() -> (Ppu, GBAMemory) {
        (Ppu::new(), GBAMemory::new(vec![0u8; 0x200]))
    }

    fn vcount(mem: &GBAMemory) -> u8 {
        (mem.peek16(VCOUNT_ADDR) & 0xFF) as u8
    }

    fn if_bits(mem: &GBAMemory) -> u16 {
        mem.peek16(IF_ADDR)
    }

    // The expected RGBA for a BGR555 value, matching the core's conversion:
    // each 5-bit channel expands to 8 bits as (c<<3)|(c>>2), output is
    // 0xFF_BB_GG_RR (alpha high, red low).
    fn bgr555_to_rgba(bgr: u16) -> u32 {
        let r = (bgr & 0x1F) as u32;
        let g = ((bgr >> 5) & 0x1F) as u32;
        let b = ((bgr >> 10) & 0x1F) as u32;
        let r8 = (r << 3) | (r >> 2);
        let g8 = (g << 3) | (g >> 2);
        let b8 = (b << 3) | (b >> 2);
        (0xFF << 24) | (b8 << 16) | (g8 << 8) | r8
    }

    // ------------------------- colour conversion -------------------------

    // White (all channels max) maps to opaque white; black maps to opaque black;
    // pure red lands in the low byte.
    #[test]
    fn bgr555_conversion_reference_values() {
        assert_eq!(bgr555_to_rgba(0x7FFF), 0xFFFF_FFFF, "white");
        assert_eq!(bgr555_to_rgba(0x0000), 0xFF00_0000, "black opaque");
        assert_eq!(bgr555_to_rgba(0x001F), 0xFF00_00FF, "red in low byte");
        assert_eq!(bgr555_to_rgba(0x03E0), 0xFF00_FF00, "green in mid byte");
        assert_eq!(bgr555_to_rgba(0x7C00), 0xFFFF_0000, "blue in high byte");
    }

    // ------------------------- flags & timing -------------------------

    // After HDraw cycles the HBlank flag is set and the PPU reports hblank, but
    // the scanline has not advanced yet.
    #[test]
    fn hblank_flag_set_after_hdraw() {
        let (mut ppu, mut mem) = setup();
        ppu.step(&mut mem, HDRAW);
        let dispstat = mem.peek16(DISPSTAT_ADDR);
        assert_eq!(dispstat & 0b10, 0b10, "HBlank flag set");
        assert!(ppu.hblank, "PPU reports hblank");
        assert_eq!(vcount(&mem), 0, "scanline not advanced during hblank");
    }

    // A full line (1232 cycles) advances VCOUNT by one and clears HBlank.
    #[test]
    fn full_line_advances_vcount() {
        let (mut ppu, mut mem) = setup();
        ppu.step(&mut mem, LINE);
        assert_eq!(vcount(&mem), 1, "one line stepped");
        assert_eq!(mem.peek16(DISPSTAT_ADDR) & 0b10, 0, "HBlank cleared at line end");
    }

    // Stepping 160 lines enters VBlank: the flag sets, the PPU reports vblank,
    // and frame_ready is returned exactly on the transition.
    #[test]
    fn vblank_begins_at_line_160() {
        let (mut ppu, mut mem) = setup();
        let mut frame_ready = false;
        for _ in 0..160 {
            if ppu.step(&mut mem, LINE) {
                frame_ready = true;
            }
        }
        assert_eq!(vcount(&mem), 160, "at scanline 160");
        assert_eq!(mem.peek16(DISPSTAT_ADDR) & 0b1, 0b1, "VBlank flag set");
        assert!(frame_ready, "frame_ready signalled at VBlank start");
    }

    // The scanline counter wraps from 227 back to 0 after a full frame of 228
    // lines, and VBlank clears on the wrap.
    #[test]
    fn scanline_wraps_after_228_lines() {
        let (mut ppu, mut mem) = setup();
        for _ in 0..228 {
            ppu.step(&mut mem, LINE);
        }
        assert_eq!(vcount(&mem), 0, "wrapped back to line 0");
        assert_eq!(mem.peek16(DISPSTAT_ADDR) & 0b1, 0, "VBlank cleared on wrap");
    }

    // A single step that spans several lines at once is handled by the internal
    // loop: 3.5 lines of cycles land us on line 3 with HBlank set.
    #[test]
    fn single_step_crossing_many_lines() {
        let (mut ppu, mut mem) = setup();
        ppu.step(&mut mem, LINE * 3 + HDRAW);
        assert_eq!(vcount(&mem), 3, "advanced three whole lines");
        assert_eq!(mem.peek16(DISPSTAT_ADDR) & 0b10, 0b10, "HBlank set mid-line 3");
    }

    // ------------------------- IRQs -------------------------

    // With the HBlank IRQ enabled in DISPSTAT, reaching HBlank raises the HBlank
    // bit (bit 1) in IF.
    #[test]
    fn hblank_irq_raised_when_enabled() {
        let (mut ppu, mut mem) = setup();
        mem.write16(DISPSTAT_ADDR, 1 << 4); // hblank_irq_enable
        ppu.step(&mut mem, HDRAW);
        assert_eq!(if_bits(&mem) & (1 << 1), 1 << 1, "HBlank IRQ in IF");
    }

    // HBlank IRQ is not raised when its enable bit is clear.
    #[test]
    fn hblank_irq_not_raised_when_disabled() {
        let (mut ppu, mut mem) = setup();
        mem.write16(DISPSTAT_ADDR, 0);
        ppu.step(&mut mem, HDRAW);
        assert_eq!(if_bits(&mem) & (1 << 1), 0, "no HBlank IRQ when disabled");
    }

    // With the VBlank IRQ enabled, the VBlank transition raises IF bit 0.
    #[test]
    fn vblank_irq_raised_when_enabled() {
        let (mut ppu, mut mem) = setup();
        mem.write16(DISPSTAT_ADDR, 1 << 3); // vblank_irq_enable
        for _ in 0..160 {
            ppu.step(&mut mem, LINE);
        }
        assert_eq!(if_bits(&mem) & (1 << 0), 1 << 0, "VBlank IRQ in IF");
    }

    // VCOUNT-match IRQ: with vcount_setting=5 and the match IRQ enabled, reaching
    // line 5 raises IF bit 2.
    #[test]
    fn vcount_match_irq_raised() {
        let (mut ppu, mut mem) = setup();
        // vcount_setting = 5 (bits 8-15), vcounter_irq_enable (bit 5).
        mem.write16(DISPSTAT_ADDR, (5 << 8) | (1 << 5));
        for _ in 0..5 {
            ppu.step(&mut mem, LINE);
        }
        assert_eq!(vcount(&mem), 5);
        assert_eq!(if_bits(&mem) & (1 << 2), 1 << 2, "VCount-match IRQ in IF");
    }

    // The VCOUNT-match IRQ fires only on the rising edge of the match, not on
    // every step while the match holds.
    #[test]
    fn vcount_match_irq_is_edge_triggered() {
        let (mut ppu, mut mem) = setup();
        mem.write16(DISPSTAT_ADDR, (2 << 8) | (1 << 5));
        for _ in 0..2 {
            ppu.step(&mut mem, LINE);
        }
        assert_eq!(if_bits(&mem) & (1 << 2), 1 << 2, "match IRQ raised once");
        // Acknowledge, then step within the same line: no new match IRQ.
        mem.write16(IF_ADDR, 1 << 2); // write-1-to-clear
        ppu.step(&mut mem, HDRAW);
        assert_eq!(if_bits(&mem) & (1 << 2), 0, "no re-raise while still matched");
    }

    // ------------------------- mode 3 (16bpp bitmap) -------------------------

    // Mode 3 reads 15-bit colour straight from VRAM for each pixel. A red pixel
    // written to VRAM shows up as red RGBA in the screen buffer.
    #[test]
    fn mode3_draws_direct_color() {
        let (mut ppu, mut mem) = setup();
        mem.write16(DISPCNT_ADDR, 3); // bg_mode 3
        mem.write16(VRAM_START, 0x001F); // pixel (0,0) = red
        mem.write16(VRAM_START + 2, 0x7FFF); // pixel (1,0) = white
        ppu.step(&mut mem, HDRAW); // draw scanline 0
        assert_eq!(ppu.display.screen[0], bgr555_to_rgba(0x001F));
        assert_eq!(ppu.display.screen[1], bgr555_to_rgba(0x7FFF));
    }

    // Mode 3 pixel on a later scanline uses the correct VRAM offset
    // (y*240 + x) * 2.
    #[test]
    fn mode3_second_scanline_offset() {
        let (mut ppu, mut mem) = setup();
        mem.write16(DISPCNT_ADDR, 3);
        // pixel (0, line 1).
        mem.write16(VRAM_START + 240 * 2, 0x03E0); // green
        ppu.step(&mut mem, LINE); // finish line 0
        ppu.step(&mut mem, HDRAW); // draw line 1
        assert_eq!(ppu.display.screen[240], bgr555_to_rgba(0x03E0));
    }

    // ------------------------- mode 4 (8bpp paletted bitmap) -------------------------

    // Mode 4 uses a palette index per byte into BG palette RAM. Index 1 -> the
    // colour stored at PRAM entry 1.
    #[test]
    fn mode4_palette_lookup() {
        let (mut ppu, mut mem) = setup();
        mem.write16(DISPCNT_ADDR, 4); // bg_mode 4, frame 0
        mem.write16(PRAM_START + 2, 0x7FFF); // palette entry 1 = white
        mem.write8(VRAM_START, 1); // pixel (0,0) = index 1
        ppu.step(&mut mem, HDRAW);
        assert_eq!(ppu.display.screen[0], bgr555_to_rgba(0x7FFF));
    }

    // Mode 4 frame 1 is selected by DISPCNT bit 4 and lives at VRAM + 0xA000.
    #[test]
    fn mode4_frame_select() {
        let (mut ppu, mut mem) = setup();
        mem.write16(DISPCNT_ADDR, 4 | (1 << 4)); // mode 4, frame 1
        mem.write16(PRAM_START + 2 * 2, 0x001F); // palette entry 2 = red
        mem.write8(VRAM_START + 0xA000, 2); // frame-1 pixel (0,0)
        ppu.step(&mut mem, HDRAW);
        assert_eq!(ppu.display.screen[0], bgr555_to_rgba(0x001F));
    }

    // ------------------------- mode 5 (16bpp 160x128 bitmap) -------------------------

    // Mode 5 is a 160x128 direct-colour bitmap; pixels inside that area come from
    // VRAM, pixels outside fall back to the backdrop (PRAM entry 0).
    #[test]
    fn mode5_in_and_out_of_bounds() {
        let (mut ppu, mut mem) = setup();
        mem.write16(DISPCNT_ADDR, 5);
        mem.write16(PRAM_START, 0x03E0); // backdrop = green
        mem.write16(VRAM_START, 0x001F); // pixel (0,0) = red
        ppu.step(&mut mem, HDRAW);
        assert_eq!(ppu.display.screen[0], bgr555_to_rgba(0x001F), "in-bounds pixel");
        // x=200 is outside the 160-wide mode-5 image -> backdrop.
        assert_eq!(ppu.display.screen[200], bgr555_to_rgba(0x03E0), "out-of-bounds backdrop");
    }

    // ------------------------- mode 0 (text tile) -------------------------

    // Helper to set up a minimal mode-0 BG0: char base 0, screen base block 1,
    // 4bpp, map entry 0 -> tile 0. Writes one tile's top-left pixel and one
    // palette colour, then draws scanline 0 and returns the screen buffer.
    fn mode0_single_pixel(colors_256: bool) -> (Ppu, GBAMemory) {
        let (ppu, mut mem) = setup();
        // DISPCNT: mode 0, enable BG0 (bit 8).
        mem.write16(DISPCNT_ADDR, 1 << 8);
        // BG0CNT at 0x4000008: char_base_block=0, screen_base_block=1 (bits 8-12),
        // colors_palettes = colors_256 (bit 7).
        let bg0cnt: u16 = (1 << 8) | if colors_256 { 1 << 7 } else { 0 };
        mem.write16(0x0400_0008, bg0cnt);

        // Screen base block 1 = VRAM + 1 * 2KB. Map entry (0,0) = tile 0, no flip,
        // palette 0.
        let sc_addr = VRAM_START + 2 * 1024;
        mem.write16(sc_addr, 0);

        (ppu, mem)
    }

    // Mode 0, 4bpp: tile 0 pixel (0,0) uses palette index from the low nibble of
    // the first tile byte; index 1 maps to PRAM entry 1.
    #[test]
    fn mode0_4bpp_pixel() {
        let (mut ppu, mut mem) = mode0_single_pixel(false);
        // char base 0 -> tile pixel data at VRAM. 4bpp: nibble per pixel.
        // Set pixel (0,0) of tile 0 to colour index 1 (low nibble).
        mem.write8(VRAM_START, 0x01);
        // Palette: entry 1 (palette 0, colour 1) = white.
        mem.write16(PRAM_START + 2, 0x7FFF);
        ppu.step(&mut mem, HDRAW);
        assert_eq!(ppu.display.screen[0], bgr555_to_rgba(0x7FFF));
    }

    // Mode 0, 4bpp: a zero palette index is transparent, so the backdrop (PRAM
    // entry 0) shows through.
    #[test]
    fn mode0_4bpp_index0_is_backdrop() {
        let (mut ppu, mut mem) = mode0_single_pixel(false);
        mem.write16(PRAM_START, 0x001F); // backdrop = red
        // tile pixel (0,0) index 0 (byte already 0).
        ppu.step(&mut mem, HDRAW);
        assert_eq!(ppu.display.screen[0], bgr555_to_rgba(0x001F), "index 0 = backdrop");
    }

    // Mode 0, 8bpp: one byte per pixel directly indexes the 256-colour palette.
    #[test]
    fn mode0_8bpp_pixel() {
        let (mut ppu, mut mem) = mode0_single_pixel(true);
        mem.write8(VRAM_START, 5); // pixel (0,0) = palette index 5
        mem.write16(PRAM_START + 5 * 2, 0x7C00); // entry 5 = blue
        ppu.step(&mut mem, HDRAW);
        assert_eq!(ppu.display.screen[0], bgr555_to_rgba(0x7C00));
    }

    // Mode 0 horizontal flip: with hflip set on the tile map entry, tile pixel 0
    // is sourced from column 7. Writing colour at tile column 7 shows at screen x0.
    #[test]
    fn mode0_hflip() {
        let (mut ppu, mut mem) = mode0_single_pixel(false);
        // Set hflip (bit 10) on map entry (0,0).
        let sc_addr = VRAM_START + 2 * 1024;
        mem.write16(sc_addr, 1 << 10);
        // 4bpp tile row 0: column 7 is the high nibble of byte 3.
        mem.write8(VRAM_START + 3, 0x20); // high nibble = 2
        mem.write16(PRAM_START + 2 * 2, 0x7FFF); // palette 0 colour 2 = white
        ppu.step(&mut mem, HDRAW);
        assert_eq!(ppu.display.screen[0], bgr555_to_rgba(0x7FFF), "hflip reads column 7");
    }

    // Mode 0 priority: BG0 (priority 1) and BG1 (priority 0) both opaque at x0;
    // the lower priority number wins, so BG1's colour shows.
    #[test]
    fn mode0_priority_lower_number_wins() {
        let (mut ppu, mut mem) = setup();
        // Enable BG0 (bit 8) and BG1 (bit 9), mode 0.
        mem.write16(DISPCNT_ADDR, (1 << 8) | (1 << 9));
        // BG0CNT: priority 1, screen base 1, char base 0.
        mem.write16(0x0400_0008, 1 | (1 << 8));
        // BG1CNT (0x400000A): priority 0, screen base 2, char base 0.
        mem.write16(0x0400_000A, 2 << 8);

        // BG0 map/tile -> colour index 1 (red at PRAM 1).
        mem.write16(VRAM_START + 2 * 1024, 0); // BG0 map entry
        mem.write8(VRAM_START, 0x01); // tile 0 pixel 0 index 1
        mem.write16(PRAM_START + 2, 0x001F); // red

        // BG1 map (screen base 2) -> tile 1 -> colour index 2 (white).
        mem.write16(VRAM_START + 2 * 2 * 1024, 1); // BG1 map entry -> tile 1
        mem.write8(VRAM_START + 32, 0x02); // tile 1 (offset 32 bytes in 4bpp) pixel 0 index 2
        mem.write16(PRAM_START + 2 * 2, 0x7FFF); // white

        ppu.step(&mut mem, HDRAW);
        assert_eq!(
            ppu.display.screen[0],
            bgr555_to_rgba(0x7FFF),
            "BG1 (priority 0) wins over BG0 (priority 1)"
        );
    }

    // Mode 0 horizontal scroll: a hofs of 8 shifts the map one tile left, so the
    // pixel at screen x0 comes from map tile (1,0).
    #[test]
    fn mode0_horizontal_scroll() {
        let (mut ppu, mut mem) = mode0_single_pixel(false);
        let sc_addr = VRAM_START + 2 * 1024;
        // Map entry for tile column 1 -> tile 1.
        mem.write16(sc_addr + 2, 1);
        // Tile 1 (4bpp, 32 bytes each) pixel (0,0) index 3.
        mem.write8(VRAM_START + 32, 0x03);
        mem.write16(PRAM_START + 3 * 2, 0x7FFF); // white
        // BG0HOFS at 0x4000010 = 8.
        mem.write16(0x0400_0010, 8);
        ppu.step(&mut mem, HDRAW);
        assert_eq!(ppu.display.screen[0], bgr555_to_rgba(0x7FFF), "hofs=8 shows tile column 1");
    }

    // ------------------------- affine (mode 2) -------------------------

    // Mode 2 affine BG2: with identity transform (PA=PD=256 in 8.8, PB=PC=0,
    // reference 0,0), texel (0,0) maps to screen (0,0). A tile-0 pixel with
    // palette index 1 draws the PRAM-1 colour.
    #[test]
    fn mode2_affine_identity() {
        let (mut ppu, mut mem) = setup();
        mem.write16(DISPCNT_ADDR, 2 | (1 << 10)); // mode 2, enable BG2 (bit 10)
        // BG2CNT (0x400000C): screen base 1, char base 0, screen size 0.
        mem.write16(0x0400_000C, 1 << 8);
        // Affine params: PA (0x4000020)=0x100, PD (0x4000026)=0x100, others 0.
        mem.write16(0x0400_0020, 0x0100); // PA = 1.0
        mem.write16(0x0400_0026, 0x0100); // PD = 1.0
        // Reference point BG2X (0x4000028)=0, BG2Y (0x400002C)=0.
        mem.write32(0x0400_0028, 0);
        mem.write32(0x0400_002C, 0);
        // Screen base block 1: map entry 0 -> tile 0.
        mem.write8(VRAM_START + 2 * 1024, 0);
        // Affine tiles are 8bpp (64 bytes): tile 0 pixel (0,0) = index 1.
        mem.write8(VRAM_START, 1);
        mem.write16(PRAM_START + 2, 0x7FFF); // white
        ppu.step(&mut mem, HDRAW);
        assert_eq!(ppu.display.screen[0], bgr555_to_rgba(0x7FFF), "affine identity maps (0,0)");
    }

    // Forced blank or an unknown bg_mode must not panic; here we just confirm an
    // out-of-range mode produces a black (zero-filled) scanline without crashing.
    #[test]
    fn invalid_bg_mode_does_not_panic() {
        let (mut ppu, mut mem) = setup();
        mem.write16(DISPCNT_ADDR, 6); // modes 6-7 are invalid
        ppu.step(&mut mem, HDRAW);
        assert_eq!(ppu.display.screen[0], 0, "invalid mode -> zeroed pixel, no panic");
    }
}
