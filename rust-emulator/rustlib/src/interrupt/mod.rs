use tracing::debug;

use crate::{interrupt::registers::IfInterrupts, memory::GBAMemory};

pub mod registers;

pub fn raise_interrupt(memory: &mut GBAMemory, interrupt: IfInterrupts) {
    let name = match interrupt {
        IfInterrupts::Vblank => "VBLANK",
        IfInterrupts::Hblank => "HBLANK",
        IfInterrupts::Vcountermatch => "VCOUNTER_MATCH",
        IfInterrupts::Timer0 => "TIMER0",
        IfInterrupts::Timer1 => "TIMER1",
        IfInterrupts::Timer2 => "TIMER2",
        IfInterrupts::Timer3 => "TIMER3",
        IfInterrupts::Serialcommunication => "SERIAL",
        IfInterrupts::Dma0 => "DMA0",
        IfInterrupts::Dma1 => "DMA1",
        IfInterrupts::Dma2 => "DMA2",
        IfInterrupts::Dma3 => "DMA3",
        IfInterrupts::Keypad => "KEYPAD",
        IfInterrupts::Gamepak => "GAMEPAK",
    };
    debug!(target: crate::util::logging::targets::INTERRUPT, "raising interrupt: {name}");

    match interrupt {
        IfInterrupts::Vblank => memory.raise_if_interrupt(1 << 0),
        IfInterrupts::Hblank => memory.raise_if_interrupt(1 << 1),
        IfInterrupts::Vcountermatch => memory.raise_if_interrupt(1 << 2),
        IfInterrupts::Timer0 => memory.raise_if_interrupt(1 << 3),
        IfInterrupts::Timer1 => memory.raise_if_interrupt(1 << 4),
        IfInterrupts::Timer2 => memory.raise_if_interrupt(1 << 5),
        IfInterrupts::Timer3 => memory.raise_if_interrupt(1 << 6),
        IfInterrupts::Serialcommunication => memory.raise_if_interrupt(1 << 7),
        IfInterrupts::Dma0 => memory.raise_if_interrupt(1 << 8),
        IfInterrupts::Dma1 => memory.raise_if_interrupt(1 << 9),
        IfInterrupts::Dma2 => memory.raise_if_interrupt(1 << 10),
        IfInterrupts::Dma3 => memory.raise_if_interrupt(1 << 11),
        IfInterrupts::Keypad => memory.raise_if_interrupt(1 << 12),
        IfInterrupts::Gamepak => memory.raise_if_interrupt(1 << 13),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::cpu::{CPUMode, Cpu};
    use crate::interrupt::registers::{IfInterrupts, IE_ADDR, IF_ADDR, IME_ADDR};

    // raise_interrupt sets exactly the IF bit GBATEK assigns to each source.
    #[test]
    fn raise_interrupt_sets_correct_if_bit() {
        let cases = [
            (IfInterrupts::Vblank, 0u16),
            (IfInterrupts::Hblank, 1),
            (IfInterrupts::Vcountermatch, 2),
            (IfInterrupts::Timer0, 3),
            (IfInterrupts::Timer1, 4),
            (IfInterrupts::Timer2, 5),
            (IfInterrupts::Timer3, 6),
            (IfInterrupts::Serialcommunication, 7),
            (IfInterrupts::Dma0, 8),
            (IfInterrupts::Dma1, 9),
            (IfInterrupts::Dma2, 10),
            (IfInterrupts::Dma3, 11),
            (IfInterrupts::Keypad, 12),
            (IfInterrupts::Gamepak, 13),
        ];
        for (irq, bit) in cases {
            let mut mem = GBAMemory::new(vec![0u8; 0x200]);
            raise_interrupt(&mut mem, irq);
            assert_eq!(mem.peek16(IF_ADDR), 1 << bit, "IF bit {bit}");
        }
    }

    // Raising two interrupts ORs both bits into IF (they accumulate).
    #[test]
    fn raise_interrupt_accumulates_bits() {
        let mut mem = GBAMemory::new(vec![0u8; 0x200]);
        raise_interrupt(&mut mem, IfInterrupts::Vblank);
        raise_interrupt(&mut mem, IfInterrupts::Dma3);
        assert_eq!(mem.peek16(IF_ADDR), (1 << 0) | (1 << 11));
    }

    // Harness: a CPU whose next instruction is `B .` (branch to self) at IWRAM,
    // so stepping is harmless whether or not the IRQ gate fires.
    fn cpu_at_branch_self() -> (Cpu, GBAMemory) {
        let mut mem = GBAMemory::new(vec![0u8; 0x200]);
        let pc = 0x0300_0000;
        mem.write32(pc, 0xEAFF_FFFE); // B .
        let mut cpu = Cpu::new();
        cpu.registers.pc = pc;
        let _ = cpu.get_refill_clk(&mem, pc);
        cpu.registers.pc = pc;
        (cpu, mem)
    }

    // IRQ entry requires IME enabled, (IE & IF) != 0, and the CPSR I-bit clear.
    // With all three satisfied, step enters IRQ mode and vectors to 0x18.
    #[test]
    fn irq_fires_when_ime_ie_if_and_ibit_allow() {
        let (mut cpu, mut mem) = cpu_at_branch_self();
        cpu.set_cpsr_bit(crate::util::constants::IRQ_FLAG, 0); // I-bit clear
        mem.write32(IME_ADDR, 1);
        mem.write16(IE_ADDR, 1 << 0); // enable VBlank
        raise_interrupt(&mut mem, IfInterrupts::Vblank);

        cpu.step(&mut mem);

        assert_eq!(cpu.get_cpu_mode(), CPUMode::Irq, "entered IRQ mode");
        assert_eq!(cpu.registers.pc, 0x18, "vectored to the IRQ handler");
    }

    // IME disabled blocks the IRQ even with IE & IF set.
    #[test]
    fn irq_blocked_when_ime_disabled() {
        let (mut cpu, mut mem) = cpu_at_branch_self();
        cpu.set_cpsr_bit(crate::util::constants::IRQ_FLAG, 0); // isolate IME as the cause
        mem.write32(IME_ADDR, 0); // IME off
        mem.write16(IE_ADDR, 1 << 0);
        raise_interrupt(&mut mem, IfInterrupts::Vblank);

        let mode_before = cpu.get_cpu_mode();
        cpu.step(&mut mem);
        assert_eq!(cpu.get_cpu_mode(), mode_before, "no IRQ entry with IME off");
    }

    // An interrupt raised in IF but not enabled in IE is ignored.
    #[test]
    fn irq_blocked_when_not_enabled_in_ie() {
        let (mut cpu, mut mem) = cpu_at_branch_self();
        cpu.set_cpsr_bit(crate::util::constants::IRQ_FLAG, 0); // isolate IE as the cause
        mem.write32(IME_ADDR, 1);
        mem.write16(IE_ADDR, 1 << 1); // only HBlank enabled
        raise_interrupt(&mut mem, IfInterrupts::Vblank); // VBlank raised

        cpu.step(&mut mem);
        assert_ne!(cpu.get_cpu_mode(), CPUMode::Irq, "masked by IE");
    }

    // The CPSR I-bit (IRQ disable) blocks entry even when IME/IE/IF all allow it.
    #[test]
    fn irq_blocked_when_ibit_set() {
        let (mut cpu, mut mem) = cpu_at_branch_self();
        cpu.set_cpsr_bit(crate::util::constants::IRQ_FLAG, 1); // I-bit set = disabled
        mem.write32(IME_ADDR, 1);
        mem.write16(IE_ADDR, 1 << 0);
        raise_interrupt(&mut mem, IfInterrupts::Vblank);

        cpu.step(&mut mem);
        assert_ne!(cpu.get_cpu_mode(), CPUMode::Irq, "masked by CPSR I-bit");
    }
}
