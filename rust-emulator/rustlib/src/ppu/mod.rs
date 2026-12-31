mod bgmodes_draw;
pub mod registers;
#[cfg(test)]
mod tests;

use crate::interrupt::raise_interrupt;
use crate::{
    ppu::bgmodes_draw::BGLayer,
    util::constants::{
        HDRAW_CYCLES, HDRAW_PIXELS, KB, OAM_OBJS, SCANLINE_CYCLES, VBLANK_LINES, VDRAW_LINES,
        VRAM_START,
    },
};

use crate::ppu::registers::{OAMObj, RegDispcnt, RegDispstat, RegVcount, should_draw_obj};

use crate::interrupt::registers::IfInterrupts::{Hblank, Vblank, Vcountermatch};
use crate::memory::GBAMemory;

pub struct Ppu {
    pub display: GBADisplay,
    cycles: usize,
    pub hblank: bool,
    pub vblank: bool,
    objs: [OAMObj; 128],
}

pub struct GBADisplay {
    pub screen: [u32; HDRAW_PIXELS as usize * VDRAW_LINES as usize],
}

impl GBADisplay {
    pub fn new() -> Self {
        GBADisplay {
            screen: [0; HDRAW_PIXELS as usize * VDRAW_LINES as usize],
        }
    }
}

impl Default for GBADisplay {
    fn default() -> GBADisplay {
        GBADisplay::new()
    }
}

// init
impl Ppu {
    pub fn new() -> Self {
        Ppu {
            display: GBADisplay::new(),
            cycles: 0,
            hblank: false,
            vblank: false,
            objs: [OAMObj::default(); 128],
        }
    }
}

impl Default for Ppu {
    fn default() -> Ppu {
        Ppu::new()
    }
}

fn init_active_layers(dispcnt: RegDispcnt) -> Vec<u8> {
    let mut result: Vec<u8> = Vec::new();

    if dispcnt.disp_bg0 {
        result.push(0);
    }
    if dispcnt.disp_bg1 {
        result.push(1);
    }
    if dispcnt.disp_bg2 {
        result.push(2);
    }
    if dispcnt.disp_bg3 {
        result.push(3);
    }

    result
}

impl Ppu {
    fn parse_oam(&mut self, memory: &GBAMemory) {
        self.objs = std::array::from_fn(|i| OAMObj::new(memory, i as u32));
    }

    fn draw_scanline(&mut self, memory: &mut GBAMemory, screen_y: u8) {
        let dispcnt: RegDispcnt = memory.registers.dispcnt;

        if memory.dirty.oam {
            self.parse_oam(memory);
            memory.dirty.oam = false;
        }

        let mut obj_scanline: [Option<(u8, u32)>; HDRAW_PIXELS as usize] =
            [None; HDRAW_PIXELS as usize];

        if dispcnt.disp_obj {
            for i in 0..(OAM_OBJS as usize) {
                if self.objs[i].disabled || !should_draw_obj(self.objs[i], screen_y) {
                    continue;
                }

                self.obj_draw_scanline(
                    memory,
                    screen_y,
                    &self.objs[i],
                    &mut obj_scanline,
                    dispcnt.obj_char_vram_mapping,
                    matches!(dispcnt.bg_mode, 3..=5),
                );
            }
        }
        let scanline: [u32; HDRAW_PIXELS as usize] = match dispcnt.bg_mode {
            // tile modes
            0..=2 => {
                let active_layers = init_active_layers(dispcnt);
                let mut layers = init_layers(memory, active_layers, dispcnt.bg_mode);

                match dispcnt.bg_mode {
                    0 => {
                        // 0 - text
                        // 1 - text
                        // 2 - text
                        // 3 - text
                        self.bgm0_draw_scanline(memory, screen_y, &mut layers, &obj_scanline)
                    }

                    1 => {
                        // 0 - text
                        // 1 - text
                        // 2 - affine
                        self.bgm1_draw_scanline(memory, screen_y, &mut layers, &obj_scanline)
                    }

                    2 => {
                        // 2 - affine
                        // 3 - affine
                        self.bgm2_draw_scanline(memory, screen_y, &mut layers, &obj_scanline)
                    }

                    _ => {
                        unreachable!();
                    }
                }
            }

            // bitmap modes
            3..=5 => {
                let selected_frame_addr = if dispcnt.frame_select as u8 == 0 {
                    // frame 0
                    VRAM_START
                } else {
                    // frame 1
                    VRAM_START + 0xA000
                };

                match dispcnt.bg_mode {
                    3 => self.bgm3_draw_scanline(memory, screen_y, &obj_scanline),

                    4 => self.bgm4_draw_scanline(
                        memory,
                        screen_y,
                        selected_frame_addr,
                        &obj_scanline,
                    ),

                    5 => self.bgm5_draw_scanline(
                        memory,
                        screen_y,
                        selected_frame_addr,
                        &obj_scanline,
                    ),

                    _ => {
                        unreachable!()
                    }
                }
            }

            _ => {
                tracing::error!("Invalid background mode: {}", dispcnt.bg_mode);
                [0; HDRAW_PIXELS as usize]
            }
        };

        let start = (screen_y as u32 * HDRAW_PIXELS as u32) as usize;
        self.display.screen[start..start + HDRAW_PIXELS as usize].copy_from_slice(&scanline);
    }

    pub fn cycles_to_next_event(&self) -> u32 {
        let c = self.cycles as u32;
        if c < HDRAW_CYCLES {
            HDRAW_CYCLES - c
        } else {
            SCANLINE_CYCLES - c
        }
    }
}

impl Ppu {
    pub fn step(&mut self, memory: &mut GBAMemory, clk: u32) -> bool {
        let mut frame_ready = false;
        self.cycles += clk as usize;

        self.hblank = false;
        self.vblank = false;

        let mut dispstat: RegDispstat = memory.registers.dispstat;
        let mut vcount: RegVcount = memory.registers.vcount;

        while (self.cycles >= HDRAW_CYCLES as usize && !dispstat.hblank_flag)
            || self.cycles >= SCANLINE_CYCLES as usize
        {
            if self.cycles >= HDRAW_CYCLES as usize && !dispstat.hblank_flag {
                if vcount.current_scanline < VDRAW_LINES {
                    self.hblank = true;
                    self.draw_scanline(memory, vcount.current_scanline);
                }
                dispstat.hblank_flag = true;
                if dispstat.hblank_irq_enable {
                    raise_interrupt(memory, Hblank);
                }
            }

            if self.cycles >= SCANLINE_CYCLES as usize {
                self.cycles -= SCANLINE_CYCLES as usize;
                dispstat.hblank_flag = false;

                let next = vcount.current_scanline + 1;
                if next >= VBLANK_LINES + VDRAW_LINES {
                    vcount.current_scanline = 0;
                    dispstat.vblank_flag = false;
                } else {
                    vcount.current_scanline = next;
                    if next == VDRAW_LINES {
                        dispstat.vblank_flag = true;
                        self.vblank = true;
                        frame_ready = true;
                        if dispstat.vblank_irq_enable {
                            raise_interrupt(memory, Vblank);
                        }
                    }
                }

                let matched = vcount.current_scanline == dispstat.vcount_setting;
                if matched && !dispstat.vcounter_flag && dispstat.vcounter_irq_enable {
                    raise_interrupt(memory, Vcountermatch);
                }
                dispstat.vcounter_flag = matched;

                memory.publish_vcount(vcount);
            }
        }

        memory.publish_dispstat(dispstat);
        frame_ready
    }
}

fn init_layers(memory: &GBAMemory, active_layers: Vec<u8>, bg_mode: u8) -> Vec<BGLayer> {
    let mut result: Vec<BGLayer> = Vec::new();

    for active_layer in active_layers {
        let cnt = memory.registers.bgcnt[active_layer as usize];
        let xy = (
            memory.registers.bghofs[active_layer as usize].offset,
            memory.registers.bgvofs[active_layer as usize].offset,
        );
        let sc_addr = VRAM_START + cnt.screen_base_block as u32 * 2 * KB;
        let (width, height) = match cnt.screen_size {
            0 => (256, 256),
            1 => (512, 256),
            2 => (256, 512),
            3 => (512, 512),
            _ => {
                unreachable!()
            }
        };

        let kind = matches!((bg_mode, active_layer), (1, 2) | (2, 2) | (2, 3));

        result.push(BGLayer {
            bg_index: active_layer as usize,
            cnt,
            xy,
            sc_addr,
            width,
            height,
            scanline: [None; HDRAW_PIXELS as usize],
            kind,
        });
    }

    result
}
