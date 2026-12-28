use wasm_bindgen::prelude::wasm_bindgen;

mod cpu;
mod dma;
mod input;
mod interrupt;
mod memory;
mod ppu;
mod system_ctrl;
mod timers;
mod util;

use crate::cpu::{Cpu, HaltType};
use crate::dma::registers::RegDmaCnt;
use crate::dma::GBADma;
use crate::input::registers::{RegKeycnt, RegKeyinput, KEYCNT_ADDR};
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

        init_keyinput(&mut engine.memory);

        engine
    }
}

#[wasm_bindgen]
impl GBAEngine {
    pub fn step(&mut self) -> bool {
        let mut draw = false;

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

    pub fn update_key(&mut self, key: u8, released: bool) {
        let mut keyinput: RegKeyinput = self.memory.registers.keyinput;

        match key {
            0 => {
                keyinput.a_btn = released;
            }
            1 => {
                keyinput.b_btn = released;
            }
            2 => {
                keyinput.select_btn = released;
            }
            3 => {
                keyinput.start_btn = released;
            }
            4 => {
                keyinput.right_btn = released;
            }
            5 => {
                keyinput.left_btn = released;
            }
            6 => {
                keyinput.up_btn = released;
            }
            7 => {
                keyinput.down_btn = released;
            }
            8 => {
                keyinput.r_btn = released;
            }
            9 => {
                keyinput.l_btn = released;
            }
            _ => {
                unreachable!()
            }
        }

        self.memory.publish_keyinput(keyinput);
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
fn init_keyinput(memory: &mut GBAMemory) {
    let mut keycnt: RegKeycnt = memory.registers.keycnt;
    let mut keyinput: RegKeyinput = memory.registers.keyinput;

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
    memory.publish_keyinput(keyinput);
}

#[cfg(test)]
mod input_tests {
    use super::*;
    use crate::input::registers::KEYINPUT_ADDR;

    fn engine() -> GBAEngine {
        GBAEngine::new(vec![0u8; 0x200], vec![])
    }

    // After construction every key is released, so KEYINPUT's low 10 bits are all
    // set (active-low: 1 = not pressed).
    #[test]
    fn keyinput_initialised_all_released() {
        let e = engine();
        assert_eq!(
            e.memory.peek16(KEYINPUT_ADDR) & 0x03FF,
            0x03FF,
            "all keys released at start"
        );
    }

    // Pressing a key (released=false) clears its KEYINPUT bit; releasing sets it
    // again. Covers every valid key index 0-9 and the GBATEK bit assignment.
    #[test]
    fn update_key_toggles_each_valid_key() {
        for key in 0u8..10 {
            let mut e = engine();
            let bit = 1u16 << key;

            e.update_key(key, false); // press
            assert_eq!(
                e.memory.peek16(KEYINPUT_ADDR) & bit,
                0,
                "key {key} pressed clears its bit"
            );

            e.update_key(key, true); // release
            assert_eq!(
                e.memory.peek16(KEYINPUT_ADDR) & bit,
                bit,
                "key {key} released sets its bit"
            );
        }
    }

    // KEYCNT is written by the game (keypad IRQ config), so key presses must not touch it.
    #[test]
    fn update_key_leaves_keycnt_untouched() {
        let mut e = engine();
        let before = e.memory.peek16(KEYCNT_ADDR);
        e.update_key(0, false); // press A
        assert_eq!(
            e.memory.peek16(KEYCNT_ADDR),
            before,
            "KEYCNT unchanged on press"
        );
        e.update_key(0, true); // release A
        assert_eq!(
            e.memory.peek16(KEYCNT_ADDR),
            before,
            "KEYCNT unchanged on release"
        );
    }

    // Pressing one key leaves the others untouched.
    #[test]
    fn update_key_is_independent_per_key() {
        let mut e = engine();
        e.update_key(4, false); // press Right (bit 4)
        let v = e.memory.peek16(KEYINPUT_ADDR) & 0x03FF;
        assert_eq!(v, 0x03FF & !(1 << 4), "only Right cleared");
    }

    // FINDING: an out-of-range key index reaches an `unreachable!()` in
    // update_key, so a host key event with code >= 10 panics instead of being
    // logged/ignored. This test pins that behavior (see the report).
    #[test]
    #[should_panic]
    fn update_key_out_of_range_panics() {
        let mut e = engine();
        e.update_key(10, false);
    }
}
