use crate::register;

pub const IME_ADDR: u32 = 0x0400_0208;
const IME_DISABLE: (usize, usize) = (0, 1); // 0 disable all
register!(
    RegIme: u32 {
        disable: bool => IME_DISABLE,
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
