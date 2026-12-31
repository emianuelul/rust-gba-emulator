use wasm_bindgen::prelude::wasm_bindgen;

mod tests;

use crate::{
    input::registers::{RegKeycnt, RegKeyinput, KEYCNT_ADDR},
    interrupt::{raise_interrupt, registers::IfInterrupts},
    GBAEngine,
};

#[wasm_bindgen]
impl GBAEngine {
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

        self.check_keypad_irq();
    }
}

impl GBAEngine {
    pub fn check_keypad_irq(&mut self) {
        let keycnt = self.memory.registers.keycnt;
        if keycnt.irq_enable {
            let keyinput_raw: u16 = self.memory.registers.keyinput.into();

            let held = !keyinput_raw & std::convert::Into::<u16>::into(keycnt) & 0x3FF;

            if keycnt.irq_condition {
                // all keys need to be pressed
                if held == std::convert::Into::<u16>::into(keycnt) & 0x3FF {
                    raise_interrupt(&mut self.memory, IfInterrupts::Keypad);
                }
            } else {
                // at least one key is pressed
                if held != 0 {
                    raise_interrupt(&mut self.memory, IfInterrupts::Keypad);
                }
            }
        }
    }

    pub fn init_keyinput(&mut self) {
        let mut keycnt: RegKeycnt = self.memory.registers.keycnt;
        let mut keyinput: RegKeyinput = self.memory.registers.keyinput;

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

        self.memory.write16(KEYCNT_ADDR, keycnt.into());
        self.memory.publish_keyinput(keyinput);
    }
}
