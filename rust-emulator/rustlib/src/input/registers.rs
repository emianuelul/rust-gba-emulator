use crate::{memory::GBAMemory, register};

// 0 - pressed
// 1 - released

pub const INPUT_ADDR_START: u32 = 0x0400_0130;
pub const INPUT_ADDR_END: u32 = 0x0400_0133;

pub const KEYINPUT_ADDR: u32 = 0x0400_0130;
register!(
    RegKeyinput: u16 {
        a_btn: bool => (0, 1),
        b_btn: bool => (1, 1),
        select_btn: bool => (2, 1),
        start_btn: bool => (3, 1),
        right_btn: bool => (4, 1),
        left_btn: bool => (5, 1),
        up_btn: bool => (6, 1),
        down_btn: bool => (7, 1),
        r_btn: bool => (8, 1),
        l_btn: bool => (9, 1)
    }
);

pub const KEYCNT_ADDR: u32 = 0x0400_0132;
register!(
    RegKeycnt: u16 {
        a_btn: bool => (0, 1),
        b_btn: bool => (1, 1),
        select_btn: bool => (2, 1),
        start_btn: bool => (3, 1),
        right_btn: bool => (4, 1),
        left_btn: bool => (5, 1),
        up_btn: bool => (6, 1),
        down_btn: bool => (7, 1),
        r_btn: bool => (8, 1),
        l_btn: bool => (9, 1),
        irq_enable: bool => (14, 1),
        irq_condition: bool => (15, 1)
    }
);

impl GBAMemory {
    pub fn sync_input_registers(&mut self, addr: u32) {
        match addr {
            KEYINPUT_ADDR => self.registers.keyinput = self.peek_io16(KEYINPUT_ADDR).into(),

            KEYCNT_ADDR => {
                self.registers.keycnt = self.peek_io16(KEYCNT_ADDR).into();
                self.dirty.keycnt = true;
            }

            _ => {}
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    // Register addresses per GBATEK: KEYINPUT=0x4000130, KEYCNT=0x4000132.
    #[test]
    fn key_register_addresses() {
        assert_eq!(KEYINPUT_ADDR, 0x0400_0130);
        assert_eq!(KEYCNT_ADDR, 0x0400_0132);
    }

    // KEYINPUT bit order (GBATEK): A=0, B=1, Select=2, Start=3, Right=4, Left=5,
    // Up=6, Down=7, R=8, L=9. Each single-bit value round-trips to itself.
    #[test]
    fn keyinput_bit_positions() {
        for bit in 0u16..10 {
            let r: RegKeyinput = (1u16 << bit).into();
            let raw: u16 = r.into();
            assert_eq!(raw, 1u16 << bit, "KEYINPUT bit {bit} maps to one field");
        }
        // Spot-check named fields.
        let r: RegKeyinput = ((1 << 0) | (1 << 4) | (1 << 9)).into();
        assert!(r.a_btn && r.right_btn && r.l_btn);
    }

    // Active-low semantics (the source comments 0=pressed, 1=released): a freshly
    // released/idle pad is all ones across the 10 button bits.
    #[test]
    fn keyinput_idle_is_all_ones() {
        let r = RegKeyinput {
            a_btn: true,
            b_btn: true,
            select_btn: true,
            start_btn: true,
            right_btn: true,
            left_btn: true,
            up_btn: true,
            down_btn: true,
            r_btn: true,
            l_btn: true,
        };
        let raw: u16 = r.into();
        assert_eq!(raw, 0x03FF, "all 10 keys released => low 10 bits set");
    }

    // KEYCNT adds IRQ-enable (bit 14) and IRQ-condition (bit 15) above the keys.
    #[test]
    fn keycnt_irq_bits() {
        let en: RegKeycnt = (1u16 << 14).into();
        assert!(en.irq_enable);
        let cond: RegKeycnt = (1u16 << 15).into();
        assert!(cond.irq_condition);
        // Key bits share the same positions as KEYINPUT.
        let a: RegKeycnt = 1u16.into();
        assert!(a.a_btn);
    }
}
