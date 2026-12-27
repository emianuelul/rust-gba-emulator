use crate::{memory::GBAMemory, register};

pub const INTERRUPT_ADDR_START: u32 = 0x0400_0200;
pub const INTERRUPT_ADDR_END: u32 = 0x0400_020B;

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
    Timer1,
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

impl GBAMemory {
    pub fn sync_interrupt_registers(&mut self, addr: u32) {
        match addr {
            IE_ADDR => self.registers.ie = self.peek_io16(IE_ADDR).into(),

            IF_ADDR => self.registers.if_ = self.peek_io16(IF_ADDR).into(),

            0x0400_0208..=0x0400_020B => self.registers.ime = self.peek_io32(IME_ADDR).into(),

            _ => {}
        }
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
        result.push(IfInterrupts::Timer1);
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

#[cfg(test)]
mod tests {
    use super::*;

    // Register addresses per GBATEK: IE=0x4000200, IF=0x4000202, IME=0x4000208.
    #[test]
    fn interrupt_register_addresses() {
        assert_eq!(IE_ADDR, 0x0400_0200);
        assert_eq!(IF_ADDR, 0x0400_0202);
        assert_eq!(IME_ADDR, 0x0400_0208);
    }

    // RegIe bit layout (GBATEK): vblank=0, hblank=1, vcount=2, timers 3-6,
    // serial=7, dma 8-11, keypad=12, gamepak=13. Each single-bit value must round
    // trip to itself, proving every bit maps to a distinct field at that position.
    #[test]
    fn regie_bit_positions() {
        for bit in 0u16..14 {
            let r: RegIe = (1u16 << bit).into();
            let raw: u16 = r.into();
            assert_eq!(raw, 1u16 << bit, "RegIe bit {bit} maps to one field");
        }
        // Spot-check the named fields at a few positions.
        let r: RegIe = ((1 << 0) | (1 << 2) | (1 << 8) | (1 << 13)).into();
        assert!(r.vblank && r.vcounter_match && r.dma0 && r.gamepak);
    }

    // RegIme enable is bit 0 only (bits 1-31 reserved).
    #[test]
    fn regime_enable_is_bit0() {
        let on: RegIme = 1u32.into();
        assert!(on.enable);
        let off: RegIme = 0u32.into();
        assert!(!off.enable);
        // Only bit 0 matters for enable.
        let high: RegIme = 0xFFFF_FFFEu32.into();
        assert!(!high.enable);
    }

    // RegIf uses the same bit layout as RegIe and round-trips a full mask.
    #[test]
    fn regif_round_trip_full_mask() {
        let raw: u16 = 0x3FFF; // all 14 interrupt bits set
        let r: RegIf = raw.into();
        let back: u16 = r.into();
        assert_eq!(back, raw);
    }

    // get_pending_interrupts lists exactly the set bits. Note: the enum variant
    // for timer1 is named `Timer` (no digit) in the source.
    #[test]
    fn pending_interrupts_from_flags() {
        let r: RegIf = ((1 << 0) | (1 << 1) | (1 << 13)).into();
        let pending = get_pending_interrupts(r);
        assert!(pending.contains(&IfInterrupts::Vblank));
        assert!(pending.contains(&IfInterrupts::Hblank));
        assert!(pending.contains(&IfInterrupts::Gamepak));
        assert_eq!(pending.len(), 3);
    }

    // No bits set yields no pending interrupts.
    #[test]
    fn pending_interrupts_empty() {
        let r: RegIf = 0u16.into();
        assert!(get_pending_interrupts(r).is_empty());
    }
}
