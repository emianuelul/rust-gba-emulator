use crate::util::constants::C_FLAG;
use crate::util::constants::N_FLAG;
use crate::util::constants::PC;
use crate::util::constants::T_FLAG;
use crate::util::constants::V_FLAG;
use crate::util::constants::Z_FLAG;
use tracing::error;
use tracing::warn;

use crate::{
    cpu::{CPUMode, CPUState, Cpu},
    util::logging::targets,
};

// Registers I/O
impl Cpu {
    pub fn set_register_value(&mut self, index: usize, data: u32) {
        let curr_mode = self.get_effective_cpu_mode();

        match index {
            0..8 => self.registers.common[index] = data,
            8..=12 => {
                if curr_mode == CPUMode::Fiq {
                    self.registers.fiq[index - 8] = data;
                } else {
                    self.registers.common[index] = data;
                }
            }
            13..=14 => {
                let value = self.registers.pointers.get(&curr_mode).unwrap();

                if index == 13 {
                    self.registers.pointers.insert(curr_mode, (data, value.1));
                } else {
                    self.registers.pointers.insert(curr_mode, (value.0, data));
                }
            }
            PC => self.registers.pc = data,

            _ => {
                error!(target: targets::CPU, "CPU register write index out of bounds: {}", index);
            }
        }
    }

    pub fn set_user_register_value(&mut self, index: usize, data: u32) {
        match index {
            0..8 => self.registers.common[index] = data,
            8..=12 => {
                self.registers.common[index] = data;
            }
            13..=14 => {
                let value = self.registers.pointers.get(&CPUMode::UserSys).unwrap();

                if index == 13 {
                    self.registers
                        .pointers
                        .insert(CPUMode::UserSys, (data, value.1));
                } else {
                    self.registers
                        .pointers
                        .insert(CPUMode::UserSys, (value.0, data));
                }
            }
            PC => self.registers.pc = data,

            _ => {
                error!(target: targets::CPU, "CPU register write index out of bounds: {}", index);
            }
        }
    }

    pub fn get_register_value(&self, index: usize) -> u32 {
        let curr_mode = self.get_effective_cpu_mode();
        match index {
            0..8 => self.registers.common[index],
            8..=12 => {
                if curr_mode == CPUMode::Fiq {
                    self.registers.fiq[index - 8]
                } else {
                    self.registers.common[index]
                }
            }
            13..=14 => {
                let value = self.registers.pointers.get(&curr_mode).unwrap();

                if index == 13 {
                    value.0
                } else {
                    value.1
                }
            }
            PC => self.registers.pc,

            _ => {
                error!(target: targets::CPU, "CPU register read index out of bounds: {}", index);
                0
            }
        }
    }

    pub fn get_user_register_value(&self, index: usize) -> u32 {
        match index {
            0..8 => self.registers.common[index],
            8..=12 => self.registers.common[index],
            13..=14 => {
                let value = self.registers.pointers.get(&CPUMode::UserSys).unwrap();

                if index == 13 {
                    value.0
                } else {
                    value.1
                }
            }
            PC => self.registers.pc,

            _ => {
                error!(target: targets::CPU, "CPU register read index out of bounds: {}", index);
                0
            }
        }
    }
}

// CPSR Ops
impl Cpu {
    pub fn get_cpsr_bit(&self, index: usize) -> u8 {
        ((self.cpsr >> index) & 1) as u8
    }

    pub fn set_cpsr_bit(&mut self, index: usize, value: u8) {
        if value == 1 {
            self.cpsr |= 1 << index
        } else {
            self.cpsr &= !(1 << index)
        }
    }

    pub fn get_cpu_state(&self) -> CPUState {
        if self.get_cpsr_bit(T_FLAG) == 0 {
            CPUState::Arm
        } else {
            CPUState::Thumb
        }
    }

    pub fn set_cpu_state(&mut self, into_state: CPUState) {
        match into_state {
            CPUState::Arm => self.set_cpsr_bit(T_FLAG, 0),
            CPUState::Thumb => self.set_cpsr_bit(T_FLAG, 1),
        }
    }

    pub fn get_cpu_mode(&self) -> CPUMode {
        let m40: u8 = (self.get_cpsr_bit(4) << 4)
            | (self.get_cpsr_bit(3) << 3)
            | (self.get_cpsr_bit(2) << 2)
            | (self.get_cpsr_bit(1) << 1)
            | (self.get_cpsr_bit(0));

        match m40 {
            0b10000 => CPUMode::User,
            0b10001 => CPUMode::Fiq,
            0b10010 => CPUMode::Irq,
            0b10011 => CPUMode::Supervisor,
            0b10111 => CPUMode::Abort,
            0b11011 => CPUMode::Undefined,
            0b11111 => CPUMode::Sys,
            _ => {
                error!(target: targets::CPU, "Mode bits are set in invalid formation: {:x?}", m40);
                CPUMode::Undefined
            }
        }
    }

    pub fn set_cpu_mode(&mut self, into_mode: CPUMode) {
        let (m4, m3, m2, m1, m0): (u8, u8, u8, u8, u8) = match into_mode {
            CPUMode::User => (1, 0, 0, 0, 0),
            CPUMode::Fiq => (1, 0, 0, 0, 1),
            CPUMode::Irq => (1, 0, 0, 1, 0),
            CPUMode::Supervisor => (1, 0, 0, 1, 1),
            CPUMode::Abort => (1, 0, 1, 1, 1),
            CPUMode::Undefined => (1, 1, 0, 1, 1),
            CPUMode::Sys => (1, 1, 1, 1, 1),
            _ => {
                unreachable!();
            }
        };

        self.set_cpsr_bit(4, m4);
        self.set_cpsr_bit(3, m3);
        self.set_cpsr_bit(2, m2);
        self.set_cpsr_bit(1, m1);
        self.set_cpsr_bit(0, m0);
    }

    pub fn get_effective_cpu_mode(&self) -> CPUMode {
        if [CPUMode::User, CPUMode::Sys].contains(&self.get_cpu_mode()) {
            CPUMode::UserSys
        } else {
            self.get_cpu_mode()
        }
    }

    pub fn check_condition(&self, cond_bits: u8) -> bool {
        let n = self.get_cpsr_bit(N_FLAG);
        let z = self.get_cpsr_bit(Z_FLAG);
        let c = self.get_cpsr_bit(C_FLAG);
        let v = self.get_cpsr_bit(V_FLAG);

        match cond_bits {
            // EQ
            0x0 => z == 1,

            // NE
            0x1 => z == 0,

            // CS/HS
            0x2 => c == 1,

            // CC/LO
            0x3 => c == 0,

            // MI
            0x4 => n == 1,

            // PL
            0x5 => n == 0,

            // VS
            0x6 => v == 1,

            // VC
            0x7 => v == 0,

            // HI
            0x8 => c == 1 && z == 0,

            // LS
            0x9 => c == 0 || z == 1,

            // GE
            0xA => n == v,

            // LT
            0xB => n != v,

            // GT
            0xC => z == 0 && n == v,

            // LE
            0xD => z == 1 || n != v,

            // AL
            0xE => true,

            // NV
            _ => {
                warn!(target: targets::CPU, "Never condition code found");
                false
            }
        }
    }
}
