use crate::{memory::GBAMemory, ppu::Ppu, register};

pub const PPU_ADDR_START: u32 = 0x0400_0000;
pub const PPU_ADDR_END: u32 = 0x0400_003F;

pub const DISPCNT_ADDR: u32 = 0x04000000;
const DISPCNT_BG_MODE: (usize, usize) = (0, 3);
const DISPCNT_CGB_MODE: (usize, usize) = (3, 1);
const DISPCNT_FRAME_SELECT: (usize, usize) = (4, 1);
const DISPCNT_H_BLANK_INTERVAL: (usize, usize) = (5, 1);
const DISPCNT_OBJ_CHAR_VRAM_MAPPING: (usize, usize) = (6, 1);
const DISPCNT_FORCED_BLANK: (usize, usize) = (7, 1);
const DISPCNT_DISP_BG0: (usize, usize) = (8, 1);
const DISPCNT_DISP_BG1: (usize, usize) = (9, 1);
const DISPCNT_DISP_BG2: (usize, usize) = (10, 1);
const DISPCNT_DISP_BG3: (usize, usize) = (11, 1);
const DISPCNT_DISP_OBJ: (usize, usize) = (12, 1);
const DISPCNT_WINDOW0: (usize, usize) = (13, 1);
const DISPCNT_WINDOW1: (usize, usize) = (14, 1);
const DISPCNT_OBJ_WINDOW: (usize, usize) = (15, 1);
register!(
    RegDispcnt: u16 {
        bg_mode: u8 => DISPCNT_BG_MODE,
        cgb_mode: bool => DISPCNT_CGB_MODE,
        frame_select: bool => DISPCNT_FRAME_SELECT,
        h_blank_interval: bool => DISPCNT_H_BLANK_INTERVAL,
        obj_char_vram_mapping: bool => DISPCNT_OBJ_CHAR_VRAM_MAPPING,
        forced_blank: bool => DISPCNT_FORCED_BLANK,
        disp_bg0: bool => DISPCNT_DISP_BG0,
        disp_bg1: bool => DISPCNT_DISP_BG1,
        disp_bg2: bool => DISPCNT_DISP_BG2,
        disp_bg3: bool => DISPCNT_DISP_BG3,
        disp_obj: bool => DISPCNT_DISP_OBJ,
        window0: bool => DISPCNT_WINDOW0,
        window1: bool => DISPCNT_WINDOW1,
        obj_window: bool => DISPCNT_OBJ_WINDOW,
    }
);

//pub const GREENSWAP_ADDR: u32 = 0x04000002;
//const GREENSWAP_GREEN_SWAP_TOGGLE: (usize, usize) = (0, 1);
//
//register!(
//    RegGreenswap: u16 {
//         green_swap_toggle: bool => GREENSWAP_GREEN_SWAP_TOGGLE,
//    }
//);

pub const DISPSTAT_ADDR: u32 = 0x04000004;
const DISPSTAT_VBLANK_FLAG: (usize, usize) = (0, 1);
const DISPSTAT_HBLANK_FLAG: (usize, usize) = (1, 1);
const DISPSTAT_VCOUNTER_FLAG: (usize, usize) = (2, 1);
const DISPSTAT_VBLANK_IRQ_ENABLE: (usize, usize) = (3, 1);
const DISPSTAT_HBLANK_IRQ_ENABLE: (usize, usize) = (4, 1);
const DISPSTAT_VCOUNTER_IRQ_ENABLE: (usize, usize) = (5, 1);
const DISPSTAT_VCOUNT_SETTING: (usize, usize) = (8, 8);
register!(
    RegDispstat: u16 {
        vblank_flag: bool => DISPSTAT_VBLANK_FLAG,
        hblank_flag: bool => DISPSTAT_HBLANK_FLAG,
        vcounter_flag: bool => DISPSTAT_VCOUNTER_FLAG,
        vblank_irq_enable: bool => DISPSTAT_VBLANK_IRQ_ENABLE,
        hblank_irq_enable: bool => DISPSTAT_HBLANK_IRQ_ENABLE,
        vcounter_irq_enable: bool => DISPSTAT_VCOUNTER_IRQ_ENABLE,
        vcount_setting: u8 => DISPSTAT_VCOUNT_SETTING,
    }
);

pub const VCOUNT_ADDR: u32 = 0x04000006;
const VCOUNT_CURRENT_SCANLINE: (usize, usize) = (0, 8);
register!(
    RegVcount: u16 {
         current_scanline: u8 => VCOUNT_CURRENT_SCANLINE,
    }
);

pub const BGXCNT_ADDR: u32 = 0x04000008;
const BGXCNT_BG_PRIORITY: (usize, usize) = (0, 2);
const BGXCNT_CHAR_BASE_BLOCK: (usize, usize) = (2, 2);
const BGXCNT_MOSAIC: (usize, usize) = (6, 1);
const BGXCNT_COLORS_PALETTES: (usize, usize) = (7, 1);
const BGXCNT_SCREEN_BASE_BLOCK: (usize, usize) = (8, 5);
const BGXCNT_DISPLAY_AREA_OVERFLOW: (usize, usize) = (13, 1);
const BGXCNT_SCREEN_SIZE: (usize, usize) = (14, 2);
register!(
     RegBgxcnt: u16 {
         bg_priority: u8 => BGXCNT_BG_PRIORITY,
         char_base_block: u8 => BGXCNT_CHAR_BASE_BLOCK,
         mosaic: bool => BGXCNT_MOSAIC,
         colors_palettes: bool => BGXCNT_COLORS_PALETTES,
         screen_base_block: u8 => BGXCNT_SCREEN_BASE_BLOCK,
         display_area_overflow: bool => BGXCNT_DISPLAY_AREA_OVERFLOW,
         screen_size: u8 => BGXCNT_SCREEN_SIZE,
    }
);

pub const BGXHOFS_ADDR: u32 = 0x04000010;
pub const BGXVOFS_ADDR: u32 = 0x04000012;
const BGXOFS_OFFSET: (usize, usize) = (0, 9);
register!(
    RegBgxofs: u16 {
        offset: u16 => BGXOFS_OFFSET,
    }
);

const BGMAP_TILEDATA_TILENUMBER: (usize, usize) = (0, 10);
const BGMAP_TILEDATA_HFLIP: (usize, usize) = (10, 1);
const BGMAP_TILEDATA_VLIP: (usize, usize) = (11, 1);
const BGMAP_TILEDATA_PALETTE_NUMBER: (usize, usize) = (12, 4);
register!(
    RegTileData: u16 {
        tile_number: u16 => BGMAP_TILEDATA_TILENUMBER,
        hflip: bool => BGMAP_TILEDATA_HFLIP,
        vflip: bool => BGMAP_TILEDATA_VLIP,
        palette_number: u16 => BGMAP_TILEDATA_PALETTE_NUMBER,
    }
);

pub const BG2X_ADDR: u32 = 0x0400_0028;
pub const BG2Y_ADDR: u32 = 0x0400_002C;

pub const BG3X_ADDR: u32 = 0x0400_0038;
pub const BG3Y_ADDR: u32 = 0x0400_003C;

pub const BG2PX_ADDR: u32 = 0x0400_0020;
pub const BG3PX_ADDR: u32 = 0x0400_0030;

pub const OBJX_ATR0_ADDR: u32 = 0x0700_0000;
const OBJX_ATR0_Y_COORD: (usize, usize) = (0, 8);
const OBJX_ATR0_ROT_SCALE: (usize, usize) = (8, 1);
const OBJX_ATR0_DOUBLE_SIZE: (usize, usize) = (9, 1);
const OBJX_ATR0_OBJ_DISABLE: (usize, usize) = (9, 1);
const OBJX_ATR0_OBJ_MODE: (usize, usize) = (10, 2);
const OBJX_ATR0_OBJ_MOSAIC: (usize, usize) = (12, 1);
const OBJX_ATR0_COLORS_PALETTES: (usize, usize) = (13, 1);
const OBJX_ATR0_OBJ_SHAPE: (usize, usize) = (14, 2);
register!(
    ObjAtr0: u16 {
        y_coord: u8 => OBJX_ATR0_Y_COORD,
        rot_scale: bool => OBJX_ATR0_ROT_SCALE,
        double_size: bool => OBJX_ATR0_DOUBLE_SIZE,
        obj_disable: bool => OBJX_ATR0_OBJ_DISABLE,
        obj_mode: u8 => OBJX_ATR0_OBJ_MODE,
        obj_mosaic: bool => OBJX_ATR0_OBJ_MOSAIC,
        colors_palettes: bool => OBJX_ATR0_COLORS_PALETTES,
        obj_shape: u8 => OBJX_ATR0_OBJ_SHAPE,
    }
);

pub const OBJX_ATR1_ADDR: u32 = 0x0700_0002;
const OBJX_ATR1_X_COORD: (usize, usize) = (0, 9);
const OBJX_ATR1_ROT_SCALE_PARAM: (usize, usize) = (9, 5);
const OBJX_ATR1_HFLIP: (usize, usize) = (12, 1);
const OBJX_ATR1_VFLIP: (usize, usize) = (13, 1);
const OBJX_ATR1_OBJ_SIZE: (usize, usize) = (14, 2);
register!(
    ObjAtr1: u16 {
        x_coord: u16 => OBJX_ATR1_X_COORD,
        rot_scale_param: u8 => OBJX_ATR1_ROT_SCALE_PARAM,
        hflip: bool => OBJX_ATR1_HFLIP,
        vflip: bool => OBJX_ATR1_VFLIP,
        obj_size: u8 => OBJX_ATR1_OBJ_SIZE,
    }
);

pub const OBJX_ATR2_ADDR: u32 = 0x0700_0004;
const OBJX_ATR2_TILE_NUMBER: (usize, usize) = (0, 10);
const OBJX_ATR2_PRIORITY: (usize, usize) = (10, 2);
const OBJX_ATR2_PALETTE_NUMBER: (usize, usize) = (12, 4);
register!(
    ObjAtr2: u16 {
        tile_number: u16 => OBJX_ATR2_TILE_NUMBER,
        priority: u8 => OBJX_ATR2_PRIORITY,
        palette_number: u16 => OBJX_ATR2_PALETTE_NUMBER,
    }
);

#[derive(Clone, Copy, Default)]
pub struct OAMObj {
    pub atr0: ObjAtr0,
    pub atr1: ObjAtr1,
    pub atr2: ObjAtr2,
    pub width: u32,
    pub height: u32,
    pub disabled: bool,
    pub affine_param: i32,
}

impl OAMObj {
    pub fn new(memory: &GBAMemory, index: u32) -> Self {
        let offset = 0x8 * index;

        let atr0: ObjAtr0 = memory.peek16_display(OBJX_ATR0_ADDR + offset).into();
        let atr1: ObjAtr1 = memory.peek16_display(OBJX_ATR1_ADDR + offset).into();
        let atr2: ObjAtr2 = memory.peek16_display(OBJX_ATR2_ADDR + offset).into();
        let affine_param: i32 = memory.peek16_display(OBJX_ATR2_ADDR + offset + 0x2) as i16 as i32;

        let (width, height) = get_obj_sizes(atr0.obj_shape, atr1.obj_size);

        let disabled = !atr0.rot_scale && atr0.obj_disable;

        let scale = if atr0.rot_scale && atr0.double_size {
            2
        } else {
            1
        };

        Self {
            atr0,
            atr1,
            atr2,
            width: (width as u32) * scale,
            height: (height as u32) * scale,
            disabled,
            affine_param,
        }
    }
}

impl Ppu {
    pub fn get_affine_params(&self, index: u32) -> [i32; 4] {
        // set 0 > 0 1 2 3
        // set 1 > 4 5 6 7

        let offset = 4 * index as usize;
        let pa = self.objs[offset].affine_param;
        let pb = self.objs[offset + 1].affine_param;
        let pc = self.objs[offset + 2].affine_param;
        let pd = self.objs[offset + 3].affine_param;

        [pa, pb, pc, pd]
    }
}

const OBJ_SIZES: [[(u8, u8); 4]; 4] = [
    [(8, 8), (16, 16), (32, 32), (64, 64)],
    [(16, 8), (32, 8), (32, 16), (64, 32)],
    [(8, 16), (8, 32), (16, 32), (32, 64)],
    [(8, 8), (8, 8), (8, 8), (8, 8)],
];

// (width, height)
pub fn get_obj_sizes(obj_shape: u8, obj_size: u8) -> (u8, u8) {
    OBJ_SIZES[(obj_shape & 3) as usize][(obj_size & 3) as usize]
}

pub fn should_draw_obj(obj: OAMObj, screen_y: u8) -> bool {
    let row = screen_y.wrapping_sub(obj.atr0.y_coord);
    (row as u32) < obj.height
}

impl GBAMemory {
    pub fn sync_ppu_registers(&mut self, addr: u32) {
        match addr {
            DISPCNT_ADDR => self.registers.dispcnt = self.peek_io16(DISPCNT_ADDR).into(),

            DISPSTAT_ADDR => self.registers.dispstat = self.peek_io16(DISPSTAT_ADDR).into(),

            VCOUNT_ADDR => self.registers.vcount = self.peek_io16(VCOUNT_ADDR).into(),

            0x0400_0008..=0x0400_000F => {
                let which = ((addr - BGXCNT_ADDR) / 2) as usize;
                self.registers.bgcnt[which] = self.peek_io16(addr).into();
            }

            0x0400_0010..=0x0400_001F => {
                let which = ((addr - BGXHOFS_ADDR) / 4) as usize;
                if addr == BGXVOFS_ADDR + 4 * which as u32 {
                    self.registers.bgvofs[which] = self.peek_io16(addr).into();
                } else {
                    self.registers.bghofs[which] = self.peek_io16(addr).into();
                }
            }

            0x0400_0020..=0x0400_0027 => {
                let which = ((addr - BG2PX_ADDR) / 2) as usize;
                self.registers.bgp[0][which] = self.peek_io16(addr) as i16;
            }

            0x0400_0030..=0x0400_0037 => {
                let which = ((addr - BG3PX_ADDR) / 2) as usize;
                self.registers.bgp[1][which] = self.peek_io16(addr) as i16;
            }

            0x0400_0028..=0x0400_002B => {
                self.registers.bgx[0] = ((self.peek_io32(BG2X_ADDR) as i32) << 4) >> 4
            }

            0x0400_002C..=0x0400_002F => {
                self.registers.bgy[0] = ((self.peek_io32(BG2Y_ADDR) as i32) << 4) >> 4
            }

            0x0400_0038..=0x0400_003B => {
                self.registers.bgx[1] = ((self.peek_io32(BG3X_ADDR) as i32) << 4) >> 4
            }

            0x0400_003C..=0x0400_003F => {
                self.registers.bgy[1] = ((self.peek_io32(BG3Y_ADDR) as i32) << 4) >> 4
            }

            _ => {}
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    // PPU register addresses per GBATEK.
    #[test]
    fn ppu_register_addresses() {
        assert_eq!(DISPCNT_ADDR, 0x0400_0000);
        assert_eq!(DISPSTAT_ADDR, 0x0400_0004);
        assert_eq!(VCOUNT_ADDR, 0x0400_0006);
        assert_eq!(BGXCNT_ADDR, 0x0400_0008);
        assert_eq!(BGXHOFS_ADDR, 0x0400_0010);
        assert_eq!(BGXVOFS_ADDR, 0x0400_0012);
    }

    // DISPCNT layout (GBATEK): bg_mode=0-2, cgb=3, frame_select=4, hblank_free=5,
    // obj mapping=6, forced_blank=7, bg0-3 enable=8-11, obj=12, windows 13-15.
    #[test]
    fn dispcnt_field_layout() {
        let raw: u16 = 0b101        // bg_mode = 5
            | (1 << 4)              // frame_select
            | (1 << 7)              // forced_blank
            | (1 << 8)              // disp_bg0
            | (1 << 11)             // disp_bg3
            | (1 << 12); // disp_obj
        let d: RegDispcnt = raw.into();
        assert_eq!(d.bg_mode, 5);
        assert!(d.frame_select);
        assert!(d.forced_blank);
        assert!(d.disp_bg0);
        assert!(!d.disp_bg1);
        assert!(d.disp_bg3);
        assert!(d.disp_obj);
        let back: u16 = d.into();
        assert_eq!(back, raw);
    }

    // DISPSTAT layout: vblank=0, hblank=1, vcount=2, their IRQ enables 3-5,
    // vcount_setting=8-15.
    #[test]
    fn dispstat_field_layout() {
        let raw: u16 =
            (1 << 0) | (1 << 1) | (1 << 2) | (1 << 3) | (1 << 4) | (1 << 5) | (0x9C << 8); // vcount_setting = 156
        let s: RegDispstat = raw.into();
        assert!(s.vblank_flag);
        assert!(s.hblank_flag);
        assert!(s.vcounter_flag);
        assert!(s.vblank_irq_enable);
        assert!(s.hblank_irq_enable);
        assert!(s.vcounter_irq_enable);
        assert_eq!(s.vcount_setting, 0x9C);
        let back: u16 = s.into();
        assert_eq!(back, raw);
    }

    // VCOUNT holds the current scanline in bits 0-7.
    #[test]
    fn vcount_field_layout() {
        let v: RegVcount = 227u16.into();
        assert_eq!(v.current_scanline, 227);
        let back: u16 = v.into();
        assert_eq!(back, 227);
    }

    // BGxCNT layout: priority=0-1, char base=2-3, mosaic=6, 256-color=7,
    // screen base=8-12, overflow=13, screen size=14-15.
    #[test]
    fn bgxcnt_field_layout() {
        let raw: u16 = 0b10            // bg_priority = 2
            | (0b01 << 2)             // char_base_block = 1
            | (1 << 6)                // mosaic
            | (1 << 7)                // colors_palettes (256-color)
            | (0x1F << 8)             // screen_base_block = 31
            | (1 << 13)               // display_area_overflow
            | (0b11 << 14); // screen_size = 3
        let c: RegBgxcnt = raw.into();
        assert_eq!(c.bg_priority, 2);
        assert_eq!(c.char_base_block, 1);
        assert!(c.mosaic);
        assert!(c.colors_palettes);
        assert_eq!(c.screen_base_block, 31);
        assert!(c.display_area_overflow);
        assert_eq!(c.screen_size, 3);
        let back: u16 = c.into();
        assert_eq!(back, raw);
    }

    // Tile map entry layout: tile number=0-9, hflip=10, vflip=11, palette=12-15.
    #[test]
    fn tiledata_field_layout() {
        let raw: u16 = 0x155            // tile_number = 341 (9 bits)
            | (1 << 10)                 // hflip
            | (1 << 11)                 // vflip
            | (0xA << 12); // palette_number = 10
        let t: RegTileData = raw.into();
        assert_eq!(t.tile_number, 0x155);
        assert!(t.hflip);
        assert!(t.vflip);
        assert_eq!(t.palette_number, 0xA);
    }

    // BGxHOFS/VOFS offsets are 9-bit (0-511); the top 7 bits are ignored.
    #[test]
    fn bgxofs_is_9_bits() {
        let r: RegBgxofs = 0xFFFFu16.into();
        assert_eq!(r.offset, 0x1FF, "only low 9 bits are the scroll offset");
    }

    #[test]
    fn bgcnt_cache_reads_correct_address() {
        let mut mem = GBAMemory::new(vec![0u8; 0x200]);
        mem.write16(BGXCNT_ADDR + 4, 0x1204);
        let back: u16 = mem.registers.bgcnt[2].into();
        assert_eq!(back, 0x1204);
    }

    #[test]
    fn bgofs_cache_reads_correct_address() {
        let mut mem = GBAMemory::new(vec![0u8; 0x200]);
        mem.write16(BGXHOFS_ADDR + 4, 0x0123);
        mem.write16(BGXVOFS_ADDR + 12, 0x0045);
        assert_eq!(mem.registers.bghofs[1].offset, 0x0123);
        assert_eq!(mem.registers.bgvofs[3].offset, 0x0045);
    }

    #[test]
    fn bgx_cache_sign_extends_28_bits() {
        let mut mem = GBAMemory::new(vec![0u8; 0x200]);
        mem.write32(BG2X_ADDR, 0x0800_0000);
        let x = mem.registers.bgx[0];
        assert_eq!(x, (0x0800_0000u32 as i32) << 4 >> 4);
        assert!(x < 0);

        mem.write32(BG2X_ADDR, 0x0000_1234);
        assert_eq!(mem.registers.bgx[0], 0x1234);

        mem.write16(BG3Y_ADDR + 2, 0x0800);
        assert!(mem.registers.bgy[1] < 0);
    }

    #[test]
    fn bgp_cache_reads_signed_params() {
        let mut mem = GBAMemory::new(vec![0u8; 0x200]);
        mem.write16(BG2PX_ADDR, 0xFF00);
        mem.write16(BG3PX_ADDR + 6, 0x0100);
        assert_eq!(mem.registers.bgp[0][0], -256i16);
        assert_eq!(mem.registers.bgp[1][3], 0x0100);
    }
}
