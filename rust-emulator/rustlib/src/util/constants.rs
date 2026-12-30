pub const SP: usize = 13;
pub const LR: usize = 14;
pub const PC: usize = 15;

pub const N_FLAG: usize = 31;
pub const Z_FLAG: usize = 30;
pub const C_FLAG: usize = 29;
pub const V_FLAG: usize = 28;

pub const IRQ_FLAG: usize = 7;
pub const FIQ_FLAG: usize = 6;
pub const T_FLAG: usize = 5;

pub const SCANLINE_CYCLES: u32 = 1232;
pub const HDRAW_PIXELS: u8 = 240;
pub const HDRAW_CYCLES: u32 = 960;
pub const SCANLINES_PER_FRAME: u8 = 160;
pub const VDRAW_LINES: u8 = 160;
pub const VBLANK_LINES: u8 = 68;

pub const VRAM_START: u32 = 0x0600_0000;
pub const PRAM_START: u32 = 0x0500_0000;

pub const KB: u32 = 1024;
pub const BIOS_INTERRUPT_REGISTER_ADDR: u32 = 0x03007FF8;

pub const OAM_OBJS: u32 = 128;
pub const OAM_SPRITES_ADDR: u32 = 0x0601_0000;
pub const OAM_PRAM_START: u32 = 0x0500_0200;

#[cfg(test)]
mod tests {
    use super::*;

    // ARM register index conventions: SP=r13, LR=r14, PC=r15.
    #[test]
    fn register_index_constants() {
        assert_eq!(SP, 13);
        assert_eq!(LR, 14);
        assert_eq!(PC, 15);
    }

    // CPSR condition-flag bit positions (N=31, Z=30, C=29, V=28).
    #[test]
    fn cpsr_flag_bit_positions() {
        assert_eq!(N_FLAG, 31);
        assert_eq!(Z_FLAG, 30);
        assert_eq!(C_FLAG, 29);
        assert_eq!(V_FLAG, 28);
    }

    // CPSR control-bit positions: IRQ disable=7, FIQ disable=6, Thumb=5.
    #[test]
    fn cpsr_control_bit_positions() {
        assert_eq!(IRQ_FLAG, 7);
        assert_eq!(FIQ_FLAG, 6);
        assert_eq!(T_FLAG, 5);
    }

    // GBA display timing (GBATEK): a scanline is 1232 cycles, HDraw is the first
    // 960 (= 240 pixels * 4 cycles), 160 visible lines + 68 vblank lines = 228.
    #[test]
    fn display_timing_constants() {
        assert_eq!(SCANLINE_CYCLES, 1232);
        assert_eq!(HDRAW_CYCLES, 960);
        assert_eq!(HDRAW_PIXELS, 240);
        assert_eq!(VDRAW_LINES, 160);
        assert_eq!(VBLANK_LINES, 68);
        assert_eq!(VDRAW_LINES as u16 + VBLANK_LINES as u16, 228);
        assert_eq!(HDRAW_PIXELS as u32 * 4, HDRAW_CYCLES);
    }

    // Memory region base addresses (GBATEK): PRAM 0x05000000, VRAM 0x06000000.
    #[test]
    fn memory_region_bases() {
        assert_eq!(PRAM_START, 0x0500_0000);
        assert_eq!(VRAM_START, 0x0600_0000);
        assert_eq!(KB, 1024);
    }
}
