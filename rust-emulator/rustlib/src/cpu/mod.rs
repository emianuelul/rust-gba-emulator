use crate::display_registers::VCOUNT_ADDR;
use crate::interrupt_registers::{IE_ADDR, IF_ADDR, RegIme};
use crate::logging::targets;
use crate::memory_area::GBAMemory;
use crate::{constants::*, interrupt_registers::IME_ADDR};
use bitmatch::bitmatch;
use std::collections::HashMap;
use tracing::debug_span;

mod arm_opcode_tests;
mod arm_ops;
mod arm_timing_tests;
mod irq_tests;
mod registers;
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

pub enum HaltType {
    Halt,
    Stop,
    Normal,
}

#[derive(Clone, Copy)]
pub struct IntrWait {
    mask: u16,
    return_addr: Option<u32>,
}

pub struct Cpu {
    pub halt: HaltType,
    pub intr_wait: Option<IntrWait>,
    pub registers: CPURegisters,
    pub cpsr: u32,
    pub spsr: HashMap<CPUMode, u32>,
}

// init
impl Cpu {
    pub fn new() -> Self {
        Cpu {
            halt: HaltType::Normal,
            intr_wait: None,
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
        if matches!(self.get_cpu_mode(), CPUMode::Irq | CPUMode::UserSys) {
            tracing::debug!(target: targets::INTERRUPT, "step: mode={:?} pc={:#010X} vcount={} ibit={}",
        self.get_cpu_mode(), self.registers.pc, memory.read16(VCOUNT_ADDR).0, self.get_cpsr_bit(IRQ_FLAG));
        }

        let pc = self.registers.pc;
        let state = match self.get_cpu_state() {
            CPUState::Arm => "ARM",
            CPUState::Thumb => "THUMB",
        };
        let _cpu_span =
            debug_span!(target: targets::CPU, "cpu", pc = %format_args!("{pc:#010X}"), state)
                .entered();

        if matches!(self.halt, HaltType::Halt) {
            if memory.read16(IE_ADDR).0 & memory.read16(IF_ADDR).0 == 0 {
                return 1;
            }
            self.halt = HaltType::Normal;
        }

        if let Some(wait) = self.intr_wait
            && wait.return_addr == Some(self.registers.pc)
        {
            let flags = memory.read16(BIOS_INTERRUPT_REGISTER_ADDR).0;
            if flags & wait.mask != 0 {
                memory.write16(BIOS_INTERRUPT_REGISTER_ADDR, flags & !wait.mask);
                self.intr_wait = None;
            } else {
                self.intr_wait = Some(IntrWait {
                    return_addr: None,
                    ..wait
                });
                self.halt = HaltType::Halt;
                return 1;
            }
        }

        if self.check_interrupt_pending(memory) {
            let interrupted_pc = self.registers.pc;
            if let Some(wait) = &mut self.intr_wait {
                wait.return_addr.get_or_insert(interrupted_pc);
            }

            self.enter_irq_mode();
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

    fn enter_irq_mode(&mut self) {
        let saved_cpsr = self.cpsr;
        let return_addr = self.registers.pc.wrapping_add(4);
        self.set_cpu_mode(CPUMode::Irq);
        self.set_register_value(14, return_addr);
        self.spsr.insert(CPUMode::Irq, saved_cpsr);
        self.set_cpsr_bit(IRQ_FLAG, 1);
        self.set_cpu_state(CPUState::Arm);
        self.registers.pc = 0x18;
    }
}
