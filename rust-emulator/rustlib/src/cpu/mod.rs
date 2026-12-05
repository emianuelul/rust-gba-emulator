use crate::interrupt_registers::{RegIme, IE_ADDR, IF_ADDR};
use crate::logging::targets;
use crate::memory_area::GBAMemory;
use crate::{constants::*, interrupt_registers::IME_ADDR};
use bitmatch::bitmatch;
use std::collections::HashMap;
use tracing::{debug_span, error, warn};

mod arm_opcode_tests;
mod arm_ops;
mod arm_timing_tests;
mod thumb_opcode_tests;
mod thumb_ops;
mod thumb_timing_tests;

#[derive(Hash, Eq, PartialEq, Debug)]
pub enum CPUMode {
    UserSys,
    User,
    Sys,
    Fiq,
    Supervisor,
    Abort,
    Irq,
    Undefined,
}

pub enum CPUState {
    Arm,
    Thumb,
}

// pointers: r13, r14 (SP, LR)
pub struct CPURegisters {
    pub common: Vec<u32>, // r0-r12
    pub fiq: Vec<u32>,    // r8-r12
    pub pointers: HashMap<CPUMode, (u32, u32)>,
    pub pc: u32,
}

impl CPURegisters {
    fn new() -> Self {
        CPURegisters {
            common: [0; 13].to_vec(),
            fiq: [0; 5].to_vec(),
            pointers: HashMap::from([
                (CPUMode::UserSys, (0x03007F00, 0)),
                (CPUMode::Fiq, (0, 0)),
                (CPUMode::Supervisor, (0x03007FE0, 0)),
                (CPUMode::Abort, (0, 0)),
                (CPUMode::Irq, (0x03007FA0, 0)),
                (CPUMode::Undefined, (0, 0)),
            ]),
            pc: 0x08000000,
        }
    }
}

pub struct Cpu {
    pub registers: CPURegisters,
    pub cpsr: u32,
    pub spsr: HashMap<CPUMode, u32>,
}

// init
impl Cpu {
    pub fn new() -> Self {
        Cpu {
            registers: CPURegisters::new(),
            cpsr: 0x0000_00D3,
            spsr: HashMap::from([
                (CPUMode::Fiq, 0),
                (CPUMode::Supervisor, 0),
                (CPUMode::Abort, 0),
                (CPUMode::Irq, 0),
                (CPUMode::Undefined, 0),
            ]),
        }
    }
}

impl Default for Cpu {
    fn default() -> Self {
        Cpu::new()
    }
}

impl Cpu {
    #[must_use]
    pub fn get_refill_clk(&mut self, mem: &GBAMemory, addr: u32) -> u32 {
        let cpu_state = self.get_cpu_state();

        let addr = match cpu_state {
            CPUState::Arm => addr & !3,
            CPUState::Thumb => addr & !1,
        };
        self.set_register_value(PC, addr);

        match cpu_state {
            CPUState::Arm => mem.set_last_access(addr.wrapping_add(4), 4),
            CPUState::Thumb => mem.set_last_access(addr.wrapping_add(2), 2),
        }

        match cpu_state {
            CPUState::Arm => mem
                .get_access_clk(addr, 4, false)
                .wrapping_add(mem.get_access_clk(addr.wrapping_add(4), 4, true)),
            CPUState::Thumb => mem
                .get_access_clk(addr, 2, false)
                .wrapping_add(mem.get_access_clk(addr.wrapping_add(2), 2, true)),
        }
    }
}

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

// CPU Fetch, Decode, Execute
impl Cpu {
    fn cpu_fetch(&mut self, memory: &mut GBAMemory) -> (u32, u32) {
        let pc = self.get_register_value(PC);

        match self.get_cpu_state() {
            CPUState::Arm => {
                let instruction = memory.peek32(pc);
                let (next, clk) = memory.read32(pc.wrapping_add(8));
                memory.set_fetched_opcode(next);
                self.registers.pc = pc.wrapping_add(4);
                (instruction, clk)
            }
            CPUState::Thumb => {
                let instruction = memory.peek16(pc) as u32;
                let (next, clk) = memory.read16(pc.wrapping_add(4));
                let h = next as u32;
                memory.set_fetched_opcode(h | (h << 16));
                self.registers.pc = pc.wrapping_add(2);
                (instruction, clk)
            }
        }
    }

    #[bitmatch]
    fn cpu_decode_execute(&mut self, memory: &mut GBAMemory, instruction: u32) -> u32 {
        match self.get_cpu_state() {
            CPUState::Arm => self.arm_decode_execute(memory, instruction),
            CPUState::Thumb => self.thumb_decode_execute(memory, instruction),
        }
    }
}

// Step Logic
impl Cpu {
    #[bitmatch]
    pub fn step(&mut self, memory: &mut GBAMemory) -> u32 {
        let pc = self.registers.pc;
        let state = match self.get_cpu_state() {
            CPUState::Arm => "ARM",
            CPUState::Thumb => "THUMB",
        };
        let _cpu_span =
            debug_span!(target: targets::CPU, "cpu", pc = %format_args!("{pc:#010X}"), state)
                .entered();

        if self.check_interrupt_pending(memory) {
            let _irq_span =
                debug_span!(target: targets::INTERRUPT, "irq_entry", pc = %format_args!("{pc:#010X}"))
                    .entered();
            tracing::debug!(target: targets::INTERRUPT, "IRQ pending -> entering IRQ mode");

            self.enter_irq_mode(memory);

            return self.get_refill_clk(memory, 0x18);
        }

        let (instruction, mut clk) = self.cpu_fetch(memory);
        clk += self.cpu_decode_execute(memory, instruction);

        clk
    }

    fn check_interrupt_pending(&self, memory: &GBAMemory) -> bool {
        let ime: RegIme = memory.read32(IME_ADDR).0.into();
        let ie: u16 = memory.read16(IE_ADDR).0;
        let if_: u16 = memory.read16(IF_ADDR).0;

        ime.enable && (ie & if_) != 0 && self.get_cpsr_bit(IRQ_FLAG) == 0
    }

    fn enter_irq_mode(&mut self, memory: &GBAMemory) {
        let saved_cpsr = self.cpsr;
        let return_addr = self.registers.pc.wrapping_add(4);
        self.set_cpu_mode(CPUMode::Irq);

        tracing::error!(
            "IRQ ENTER: from_cpsr={:08X} new_mode={:?} I-bit={} SP_irq={:08X} IF={:04X} IE={:04X}",
            saved_cpsr,
            self.get_cpu_mode(),
            self.get_cpsr_bit(IRQ_FLAG),
            self.get_register_value(13),
            memory.peek16(IF_ADDR),
            memory.peek16(IE_ADDR),
        );

        self.set_register_value(14, return_addr);
        self.spsr.insert(CPUMode::Irq, saved_cpsr);
        self.set_cpsr_bit(IRQ_FLAG, 1);
        self.set_cpu_state(CPUState::Arm);
        self.registers.pc = 0x18;
    }
}
