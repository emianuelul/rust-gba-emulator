use std::f64::consts::{PI, TAU};

use crate::{
    cpu::{Cpu, HaltType, IntrWait},
    interrupt::registers::IME_ADDR,
    memory::GBAMemory,
    util::{
        constants::BIOS_INTERRUPT_REGISTER_ADDR,
        utility_fns::{align16, align32},
    },
};

const HALT_CLK: u32 = 4;
const INTR_WAIT_CLK: u32 = 12;
const ARCTAN_CLK: u32 = 55;

fn div_clk(number: i32, denom: i32) -> u32 {
    let loops =
        denom.unsigned_abs().leading_zeros() as i32 - number.unsigned_abs().leading_zeros() as i32;

    4 + 13 * loops.max(1) as u32 + 7
}

fn sqrt_clk(value: u32) -> u32 {
    let rounds = (32 - value.leading_zeros()).div_ceil(2);

    8 + 10 * rounds.max(1) + 6
}

fn arctan(tan: i32) -> i32 {
    ((tan as f64 / 16_384.0).atan() * 32_768.0 / PI).round() as i32
}

fn arctan2(x: i32, y: i32) -> u32 {
    let angle = (y as f64).atan2(x as f64).rem_euclid(TAU);

    ((angle * 32768.0 / PI).round() as u32) & 0xFFFF
}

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

                clk += HALT_CLK;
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

                clk += INTR_WAIT_CLK;
            }

            // Div
            0x06 => {
                let number = self.get_register_value(0) as i32;
                let denom = self.get_register_value(1) as i32;

                let r0 = if denom != 0 {
                    number.wrapping_div(denom)
                } else {
                    if number < 0 {
                        -1
                    } else {
                        1
                    }
                } as u32;

                let r1 = if denom != 0 {
                    number.wrapping_rem(denom)
                } else {
                    if number < 0 {
                        -1
                    } else {
                        1
                    }
                } as u32;

                let r3 = (r0 as i32).unsigned_abs();

                self.set_register_value(0, r0);
                self.set_register_value(1, r1);
                self.set_register_value(2, r3);

                clk += div_clk(number, denom);
            }

            // DivArm
            0x07 => {
                let number = self.get_register_value(1) as i32;
                let denom = self.get_register_value(0) as i32;

                let r0 = if denom != 0 {
                    number.wrapping_div(denom)
                } else {
                    if number < 0 {
                        -1
                    } else {
                        1
                    }
                } as u32;

                let r1 = if denom != 0 {
                    number.wrapping_rem(denom)
                } else {
                    if number < 0 {
                        -1
                    } else {
                        1
                    }
                } as u32;

                let r3 = (r0 as i32).unsigned_abs();

                self.set_register_value(0, r0);
                self.set_register_value(1, r1);
                self.set_register_value(2, r3);

                clk += div_clk(number, denom);
            }

            // SQRT
            0x08 => {
                let data = self.get_register_value(0);

                let r0 = (data as f32).sqrt() as u32;

                self.set_register_value(0, r0);

                clk += sqrt_clk(data);
            }

            //ArcTAn
            0x09 => {
                let tan = self.get_register_value(0) as i32;

                let r0 = arctan(tan);

                self.set_register_value(0, r0 as u32);

                clk += ARCTAN_CLK;
            }

            // ArcTan2
            0x0A => {
                let x = self.get_register_value(0) as i16 as i32;
                let y = self.get_register_value(1) as i16 as i32;

                let r0 = arctan2(x, y);

                self.set_register_value(0, r0);

                clk += ARCTAN_CLK;
            }

            // CPUSet
            0x0B => {
                // r0 - unaligned sad, r1 - unaligned dad, r2 - len/mode
                let len_mode = self.get_register_value(2);
                let count = len_mode & 0x1F_FFFF;
                let fill = len_mode & (1 << 24) != 0;
                let word = len_mode & (1 << 26) != 0; // 0 = 16-bit, 1 = 32-bit

                let sad = self.get_register_value(0);
                let dad = self.get_register_value(1);

                clk += mem_set(memory, sad, dad, count, fill, word);
            }

            // CPUFastSet
            0x0C => {
                // r0 - unaligned sad, r1 - unaligned dad, r2 - len/mode
                let len_mode = self.get_register_value(2);
                let count = len_mode & 0x1F_FFFF;
                let fill = len_mode & (1 << 24) != 0;

                let sad = self.get_register_value(0);
                let dad = self.get_register_value(1);

                let final_wc = match count % 8 {
                    0 => count,
                    r => count + (8 - r),
                };

                clk += mem_set(memory, sad, dad, final_wc, fill, true);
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

fn mem_set(memory: &mut GBAMemory, sad: u32, dad: u32, count: u32, fill: bool, word: bool) -> u32 {
    let mut clk = 0;

    let step: u32 = if word { 4 } else { 2 };
    let (mut sad, mut dad) = if word {
        (align32(sad), align32(dad))
    } else {
        (align16(sad), align16(dad))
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

    clk
}
