use wasm_bindgen::prelude::wasm_bindgen;

mod cpu;
mod dma;
mod input;
mod interrupt;
mod memory;
mod ppu;
mod system_ctrl;
mod util;

use crate::cpu::Cpu;
use crate::dma::registers::{get_dma_dad, get_dma_sad, RegDmaCnt, DMAX_ADDRS};
use crate::dma::GBADma;
use crate::input::registers::{RegKeycnt, RegKeyinput, KEYCNT_ADDR, KEYINPUT_ADDR};
use crate::memory::GBAMemory;
use crate::ppu::Ppu;
use std::sync::Once;

static INIT: Once = Once::new();

#[wasm_bindgen]
pub struct GBAEngine {
    memory: GBAMemory,
    cpu: Cpu,
    ppu: Ppu,
    pending_clk: u32,
    dma: Vec<GBADma>,
}

#[wasm_bindgen]
impl GBAEngine {
    #[wasm_bindgen(constructor)]
    pub fn new(rom_data: Vec<u8>, log_categories: Vec<u8>) -> Self {
        console_error_panic_hook::set_once();
        let mut engine = GBAEngine {
            memory: GBAMemory::new(rom_data),
            cpu: Cpu::new(),
            ppu: Ppu::new(),
            pending_clk: 0,
            dma: [GBADma::default(); 4].to_vec(),
        };

        let enabled: Vec<bool> = log_categories.iter().map(|&flag| flag != 0).collect();

        if enabled.iter().any(|&on| on) {
            INIT.call_once(|| {
                crate::util::logging::init_browser_tracing(&enabled);
                std::panic::set_hook(Box::new(|info| {
                    tracing::error!("{info}");
                }));
            });
        }

        engine.pending_clk = engine
            .cpu
            .get_refill_clk(&engine.memory, engine.cpu.registers.pc);

        init_keyinput(&mut engine.memory);

        engine
    }
}

#[wasm_bindgen]
impl GBAEngine {
    pub fn get_screen_pointer(&self) -> *const u32 {
        self.ppu.display.screen.as_ptr()
    }

    pub fn update_key(&mut self, key: u8, released: bool) {
        let mut keycnt: RegKeycnt = self.memory.read16(KEYCNT_ADDR).0.into();
        let mut keyinput: RegKeyinput = self.memory.read16(KEYINPUT_ADDR).0.into();

        match key {
            0 => {
                keycnt.a_btn = released;
                keyinput.a_btn = released;
            }
            1 => {
                keycnt.b_btn = released;
                keyinput.b_btn = released;
            }
            2 => {
                keycnt.select_btn = released;
                keyinput.select_btn = released;
            }
            3 => {
                keycnt.start_btn = released;
                keyinput.start_btn = released;
            }
            4 => {
                keycnt.right_btn = released;
                keyinput.right_btn = released;
            }
            5 => {
                keycnt.left_btn = released;
                keyinput.left_btn = released;
            }
            6 => {
                keycnt.up_btn = released;
                keyinput.up_btn = released;
            }
            7 => {
                keycnt.down_btn = released;
                keyinput.down_btn = released;
            }
            8 => {
                keycnt.r_btn = released;
                keyinput.r_btn = released;
            }
            9 => {
                keycnt.l_btn = released;
                keyinput.l_btn = released;
            }
            _ => {
                unreachable!()
            }
        }

        self.memory.write16(KEYCNT_ADDR, keycnt.into());
        self.memory.write16(KEYINPUT_ADDR, keyinput.into());
    }
}

#[wasm_bindgen]
impl GBAEngine {
    pub fn step(&mut self) -> bool {
        let mut draw = false;

        self.trigger_dma_imm_or_special();

        let mut chosen: Option<usize> = None;
        for i in 0..4 {
            if self.dma[i].was_enabled && self.dma[i].triggered {
                chosen = Some(i);
                break;
            }
        }

        let clk = if let Some(chosen) = chosen {
            std::mem::take(&mut self.pending_clk) + self.dma[chosen].step(&mut self.memory)
        } else {
            std::mem::take(&mut self.pending_clk) + self.cpu.step(&mut self.memory)
        };

        if self.ppu.step(&mut self.memory, clk) {
            draw = true;
        }

        self.trigger_dma_ppu_events();

        draw
    }

    fn trigger_dma_imm_or_special(&mut self) {
        (0..4).into_iter().for_each(|i| {
            let dma_cnt: RegDmaCnt = self.memory.peek32(DMAX_ADDRS[i]).into();

            if dma_cnt.enable && !self.dma[i].was_enabled {
                self.dma[i].was_enabled = true;

                self.dma[i].ctrl = dma_cnt;
                self.dma[i].sad = get_dma_sad(&self.memory, i as u8);
                self.dma[i].dad = get_dma_dad(&self.memory, i as u8);

                let mask = if i == 3 { 16 } else { 18 };
                let count = ((dma_cnt.word_count as u32) << mask) >> mask;

                if count == 0 {
                    if i == 3 {
                        self.dma[i].working_count = 0x10000;
                    } else {
                        self.dma[i].working_count = 0x4000;
                    }
                } else {
                    self.dma[i].working_count = count;
                }

                self.dma[i].triggered = match dma_cnt.start_timing {
                    // immediate
                    0 => true,

                    // vblank | hblank
                    1 | 2 => false,

                    // special
                    3 => false,

                    _ => {
                        unreachable!()
                    }
                };
            } else if !dma_cnt.enable {
                self.dma[i].triggered = false;
                self.dma[i].was_enabled = false;
            }
        });
    }

    fn trigger_dma_ppu_events(&mut self) {
        (0..4).into_iter().for_each(|i| {
            if (self.dma[i].was_enabled && self.dma[i].ctrl.start_timing == 2 && self.ppu.hblank)
                || self.dma[i].was_enabled && self.dma[i].ctrl.start_timing == 1 && self.ppu.vblank
            {
                self.dma[i].triggered = true;
            }
        });
    }
}

fn init_keyinput(memory: &mut GBAMemory) {
    let mut keycnt: RegKeycnt = memory.read16(KEYCNT_ADDR).0.into();
    let mut keyinput: RegKeyinput = memory.read16(KEYINPUT_ADDR).0.into();

    keycnt.a_btn = true;
    keyinput.a_btn = true;

    keycnt.b_btn = true;
    keyinput.b_btn = true;

    keycnt.select_btn = true;
    keyinput.select_btn = true;

    keycnt.start_btn = true;
    keyinput.start_btn = true;

    keycnt.right_btn = true;
    keyinput.right_btn = true;

    keycnt.left_btn = true;
    keyinput.left_btn = true;

    keycnt.up_btn = true;
    keyinput.up_btn = true;

    keycnt.down_btn = true;
    keyinput.down_btn = true;

    keycnt.r_btn = true;
    keyinput.r_btn = true;

    keycnt.l_btn = true;
    keyinput.l_btn = true;

    memory.write16(KEYCNT_ADDR, keycnt.into());
    memory.write16(KEYINPUT_ADDR, keyinput.into());
}
