use tracing::debug;

use crate::{interrupt::registers::IfInterrupts, memory::GBAMemory};

pub mod registers;

pub fn raise_interrupt(memory: &mut GBAMemory, interrupt: IfInterrupts) {
    let name = match interrupt {
        IfInterrupts::Vblank => "VBLANK",
        IfInterrupts::Hblank => "HBLANK",
        IfInterrupts::Vcountermatch => "VCOUNTER_MATCH",
        IfInterrupts::Timer0 => "TIMER0",
        IfInterrupts::Timer => "TIMER1",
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
        IfInterrupts::Timer => memory.raise_if_interrupt(1 << 4),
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
