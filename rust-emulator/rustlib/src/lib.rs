use wasm_bindgen::prelude::wasm_bindgen;

mod cpu;
mod dma;
mod input;
mod interrupt;
mod keypad;
mod memory;
mod ppu;
mod system_ctrl;
mod timers;
mod util;

use crate::cpu::{Cpu, HaltType};
use crate::dma::registers::RegDmaCnt;
use crate::dma::GBADma;
use crate::memory::GBAMemory;
use crate::ppu::Ppu;
use crate::timers::GBATimer;
use std::sync::Once;

static INIT: Once = Once::new();

const MAX_STEPS_PER_FRAME: u32 = 1_000_000;

#[wasm_bindgen]
pub struct GBAEngine {
    memory: GBAMemory,
    cpu: Cpu,
    ppu: Ppu,
    pending_clk: u32,
    dma: [GBADma; 4],
    timers: [GBATimer; 4],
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
            dma: std::array::from_fn(GBADma::new),
            timers: std::array::from_fn(GBATimer::new),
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

        engine.init_keyinput();

        engine
    }
}

#[wasm_bindgen]
impl GBAEngine {
    pub fn step(&mut self) -> bool {
        let mut draw = false;

        if self.memory.dirty.keycnt {
            self.memory.dirty.keycnt = false;
            self.check_keypad_irq();
        }

        self.trigger_dma_imm_or_special();

        let mut chosen: Option<usize> = None;
        for dma in self.dma.iter_mut() {
            if dma.was_enabled && dma.triggered {
                chosen = Some(dma.index);
                break;
            }
        }

        let irq_pending =
            u16::from(self.memory.registers.ie) & u16::from(self.memory.registers.if_) != 0;

        let clk = if let Some(picked) = chosen {
            std::mem::take(&mut self.pending_clk) + self.dma[picked].step(&mut self.memory)
        } else if matches!(self.cpu.halt, HaltType::Halt) && !irq_pending {
            std::mem::take(&mut self.pending_clk) + self.ppu.cycles_to_next_event()
        } else {
            std::mem::take(&mut self.pending_clk) + self.cpu.step(&mut self.memory)
        };

        let mut previous: u16 = 0;
        for timer in self.timers.iter_mut() {
            previous = timer.step(&mut self.memory, clk, previous);
        }

        if self.ppu.step(&mut self.memory, clk) {
            draw = true;
        }

        self.trigger_dma_ppu_events();

        draw
    }

    pub fn step_frame(&mut self) {
        for _ in 1..MAX_STEPS_PER_FRAME {
            if self.step() {
                return;
            }
        }
    }
}

#[wasm_bindgen]
impl GBAEngine {
    pub fn get_screen_pointer(&self) -> *const u32 {
        self.ppu.display.screen.as_ptr()
    }
}

impl GBAEngine {
    fn trigger_dma_imm_or_special(&mut self) {
        for dma in self.dma.iter_mut() {
            let dma_cnt: RegDmaCnt = self.memory.registers.dma[dma.index];

            if dma_cnt.enable && !dma.was_enabled {
                dma.was_enabled = true;

                dma.ctrl = dma_cnt;
                dma.sad = self.memory.registers.dma_sad[dma.index];
                dma.dad = self.memory.registers.dma_dad[dma.index];

                dma.working_count = dma.get_working_count();

                dma.triggered = match dma_cnt.start_timing {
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
                dma.triggered = false;
                dma.was_enabled = false;
            }
        }
    }

    fn trigger_dma_ppu_events(&mut self) {
        for dma in self.dma.iter_mut() {
            if (dma.was_enabled && dma.ctrl.start_timing == 2 && self.ppu.hblank)
                || dma.was_enabled && dma.ctrl.start_timing == 1 && self.ppu.vblank
            {
                dma.triggered = true;
            }
        }
    }
}
