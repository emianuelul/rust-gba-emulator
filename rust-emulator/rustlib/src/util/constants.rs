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
