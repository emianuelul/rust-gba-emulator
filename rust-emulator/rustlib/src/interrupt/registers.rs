use crate::{memory::GBAMemory, register};
use tracing::debug;

pub const IME_ADDR: u32 = 0x0400_0208;
const IME_DISABLE: (usize, usize) = (0, 1); // 0 disable all
register!(
    RegIme: u32 {
        enable: bool => IME_DISABLE,
    }
);

pub const IE_ADDR: u32 = 0x0400_0200;
// 0 disable; 1 enable
const IE_VBLANK: (usize, usize) = (0, 1);
const IE_HBLANK: (usize, usize) = (1, 1);
const IE_VCOUNTER_MATCH: (usize, usize) = (2, 1);
const IE_TIMER0: (usize, usize) = (3, 1);
const IE_TIMER1: (usize, usize) = (4, 1);
const IE_TIMER2: (usize, usize) = (5, 1);
const IE_TIMER3: (usize, usize) = (6, 1);
const IE_SERIAL_COMMUNICATION: (usize, usize) = (7, 1);
const IE_DMA0: (usize, usize) = (8, 1);
const IE_DMA1: (usize, usize) = (9, 1);
const IE_DMA2: (usize, usize) = (10, 1);
const IE_DMA3: (usize, usize) = (11, 1);
const IE_KEYPAD: (usize, usize) = (12, 1);
const IE_GAMEPAK: (usize, usize) = (13, 1);
register!(
    RegIe: u16 {
        vblank: bool => IE_VBLANK,
        hblank: bool => IE_HBLANK,
        vcounter_match: bool => IE_VCOUNTER_MATCH,
        timer0: bool => IE_TIMER0,
        timer1: bool => IE_TIMER1,
        timer2: bool => IE_TIMER2,
        timer3: bool => IE_TIMER3,
        serial_communication: bool => IE_SERIAL_COMMUNICATION,
        dma0: bool => IE_DMA0,
        dma1: bool => IE_DMA1,
        dma2: bool => IE_DMA2,
        dma3: bool => IE_DMA3,
        keypad: bool => IE_KEYPAD,
        gamepak: bool => IE_GAMEPAK
    }
);

#[derive(PartialEq, PartialOrd)]
pub enum IfInterrupts {
    Vblank,
    Hblank,
    Vcountermatch,
    Timer0,
    Timer,
    Timer2,
    Timer3,
    Serialcommunication,
    Dma0,
    Dma1,
    Dma2,
    Dma3,
    Keypad,
    Gamepak,
}

pub const IF_ADDR: u32 = 0x0400_0202;
register!(
    RegIf: u16 {
        vblank: bool => IE_VBLANK,
        hblank: bool => IE_HBLANK,
        vcounter_match: bool => IE_VCOUNTER_MATCH,
        timer0: bool => IE_TIMER0,
        timer1: bool => IE_TIMER1,
        timer2: bool => IE_TIMER2,
        timer3: bool => IE_TIMER3,
        serial_communication: bool => IE_SERIAL_COMMUNICATION,
        dma0: bool => IE_DMA0,
        dma1: bool => IE_DMA1,
        dma2: bool => IE_DMA2,
        dma3: bool => IE_DMA3,
        keypad: bool => IE_KEYPAD,
        gamepak: bool => IE_GAMEPAK
    }
);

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

pub fn get_pending_interrupts(if_reg: RegIf) -> Vec<IfInterrupts> {
    let mut result: Vec<IfInterrupts> = Vec::new();

    if if_reg.vblank {
        result.push(IfInterrupts::Vblank);
    }

    if if_reg.hblank {
        result.push(IfInterrupts::Hblank);
    }

    if if_reg.timer0 {
        result.push(IfInterrupts::Timer0);
    }

    if if_reg.timer1 {
        result.push(IfInterrupts::Timer);
    }

    if if_reg.timer2 {
        result.push(IfInterrupts::Timer2);
    }

    if if_reg.timer3 {
        result.push(IfInterrupts::Timer3);
    }

    if if_reg.dma0 {
        result.push(IfInterrupts::Dma0);
    }

    if if_reg.dma1 {
        result.push(IfInterrupts::Dma1);
    }

    if if_reg.dma2 {
        result.push(IfInterrupts::Dma2);
    }

    if if_reg.dma3 {
        result.push(IfInterrupts::Dma3);
    }

    if if_reg.keypad {
        result.push(IfInterrupts::Keypad);
    }

    if if_reg.gamepak {
        result.push(IfInterrupts::Gamepak);
    }

    if if_reg.vcounter_match {
        result.push(IfInterrupts::Vcountermatch);
    }

    if if_reg.serial_communication {
        result.push(IfInterrupts::Serialcommunication);
    }

    result
}
