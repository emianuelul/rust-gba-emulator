use crate::{
    cpu::{Cpu, HaltType, IntrWait},
    interrupt::registers::IME_ADDR,
    memory::GBAMemory,
    util::{
        constants::BIOS_INTERRUPT_REGISTER_ADDR,
        utility_fns::{align16, align32},
    },
};

// SWI Logic
impl Cpu {
    pub fn execute_swi(&mut self, memory: &mut GBAMemory, comment: u32) -> u32 {
        let mut clk: u32 = 0;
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
            0x0B => {
                // r0 - unaligned sad, r1 - unaligned dad, r2 - len/mode
                let len_mode = self.get_register_value(2);
                let count = len_mode & 0x1F_FFFF;
                let fill = len_mode & (1 << 24) != 0;
                let word = len_mode & (1 << 26) != 0; // 0 = 16-bit, 1 = 32-bit

                let step: u32 = if word { 4 } else { 2 };
                let mut sad = if word {
                    align32(self.get_register_value(0))
                } else {
                    align16(self.get_register_value(0))
                };
                let mut dad = if word {
                    align32(self.get_register_value(1))
                } else {
                    align16(self.get_register_value(1))
                };

                let mut value = 0;
                if fill {
                    let (data, read_clk) = read_unit(memory, sad, word);
                    value = data;
                    clk += read_clk;
                }

                for _ in 0..count {
                    if !fill {
                        let (data, read_clk) = read_unit(memory, sad, word);
                        value = data;
                        clk += read_clk;
                        sad = sad.wrapping_add(step);
                    }
                    clk += write_unit(memory, dad, value, word);
                    dad = dad.wrapping_add(step);
                }
            }

            // CPUFastSet
            0x0C => {
                let len_mode = self.get_register_value(2);
                let count = len_mode & 0x1F_FFFF;
                let fill = len_mode & (1 << 24) != 0;

                let mut sad = align32(self.get_register_value(0));
                let mut dad = align32(self.get_register_value(1));

                let final_wc = match count % 8 {
                    0 => count,
                    r => count + (8 - r),
                };

                let mut value = 0;
                if fill {
                    let (data, read_clk) = memory.read32(sad);
                    value = data;
                    clk += read_clk;
                }

                for _ in 0..final_wc {
                    if !fill {
                        let (data, read_clk) = memory.read32(sad);
                        value = data;
                        clk += read_clk;
                        sad = sad.wrapping_add(4);
                    }
                    clk += memory.write32(dad, value);
                    dad = dad.wrapping_add(4);
                }
            }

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

        clk
    }
}

fn read_unit(memory: &mut GBAMemory, addr: u32, word: bool) -> (u32, u32) {
    if word {
        memory.read32(addr)
    } else {
        let (data, clk) = memory.read16(addr);
        (data as u32, clk)
    }
}

fn write_unit(memory: &mut GBAMemory, addr: u32, value: u32, word: bool) -> u32 {
    if word {
        memory.write32(addr, value)
    } else {
        memory.write16(addr, value as u16)
    }
}
