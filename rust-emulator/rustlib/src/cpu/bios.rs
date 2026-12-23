use crate::{
    cpu::{Cpu, HaltType, IntrWait},
    interrupt::registers::IME_ADDR,
    memory::GBAMemory,
    util::constants::BIOS_INTERRUPT_REGISTER_ADDR,
};

// SWI Logic
impl Cpu {
    pub fn execute_swi(&mut self, memory: &mut GBAMemory, comment: u32) {
        match comment {
            // Soft Reset
            0x00 => {}

            // Register Ram Reset
            0x01 => {}

            // Halt
            0x02 => {
                self.halt = HaltType::Halt;
            }

            // Stop
            0x03 => {}

            // IntrWait | VBlankIntrWait
            0x04 | 0x05 => {
                memory.write16(IME_ADDR, 1);

                let (r0, r1) = if comment == 0x05 {
                    (1, 1)
                } else {
                    (self.get_register_value(0), self.get_register_value(1))
                };
                let mask = r1 as u16;

                let flags = memory.read16(BIOS_INTERRUPT_REGISTER_ADDR).0;
                memory.write16(BIOS_INTERRUPT_REGISTER_ADDR, flags & !mask);

                if r0 != 0 || flags & mask == 0 {
                    self.intr_wait = Some(IntrWait {
                        mask,
                        return_addr: None,
                    });
                    self.halt = HaltType::Halt;
                }
            }
            // Div
            0x06 => {}

            // DivArm
            0x07 => {}

            // SQRT
            0x08 => {}

            //ArcTAn
            0x09 => {}

            // ArcTan2
            0x0A => {}

            // CPUSet
            0x0B => {}

            // CPUFastSet
            0x0C => {}

            // GetBiosCheckSum
            0x0D => {}

            // BgAffineSet
            0x0E => {}

            // ObjAffineSet
            0x0F => {}

            // BitUnpack
            0x10 => {}

            // LZ77UnCompReadNormalWrite8bit
            0x11 => {}

            // LZ77UnCompReadNormalWrite16bit
            0x12 => {}

            // HuffUncompReadNormal
            0x13 => {}

            // RLUnCompReadNormalWrite8bit
            0x14 => {}

            // RLUnCompReadNormalWrite16bit
            0x15 => {}

            // Diff8bitUnFilterWrite8bit
            0x16 => {}

            // Diff8bitUnFilterWrite16bit
            0x17 => {}

            // Diff16bitUnFilter
            0x18 => {}

            // SoundBias
            0x19 => {}

            // SoundDriverInit
            0x1A => {}

            // SoundDriverMode
            0x1B => {}

            // SoundDriverMain
            0x1C => {}

            // SoundDriverVSync
            0x1D => {}

            // SoundChannelClear
            0x1E => {}

            // MidiKey2Freq
            0x1F => {}

            // HardReset
            0x26 => {}

            // Customhalt
            0x27 => {}

            // SoundDriverVSyncOff
            0x28 => {}

            // SoundGetJumpList
            0x2A => {}

            _ => {
                tracing::warn!("Unimplemented SWI Function: {}", comment)
            }
        }
    }
}
