use super::GBAMemory;
use crate::dma::registers::{DMA_ADDR_END, DMA_ADDR_START};
use crate::input::registers::{INPUT_ADDR_END, INPUT_ADDR_START};
use crate::interrupt::registers::IF_ADDR;
use crate::interrupt::registers::{INTERRUPT_ADDR_END, INTERRUPT_ADDR_START};
use crate::memory::io_masks::io_write_mask;
use crate::ppu::registers::{PPU_ADDR_END, PPU_ADDR_START};
use crate::system_ctrl::registers::{WAITCNT_ADDR_END, WAITCNT_ADDR_START};
use crate::timers::registers::{
    TIMERCNT_ADDR_END, TIMERCNT_ADDR_START, TIMERXCNT_COUNTER_RELOAD_ADDRS,
};
use crate::util::logging::targets;
use crate::util::utility_fns::{align16, align32, is_imc};
use tracing::{error, warn};

// INTERNAL MEMORY WRITES
impl GBAMemory {
    fn write8_internal(&mut self, addr: u32, data: u8) {
        match addr {
            // EDGECASE
            0x00000000..=0x00003FFF => {
                let index = addr as usize;
                self.internal.bios[index] = data;
            }

            0x02000000..=0x02FFFFFF => {
                if self.cache.use_ewram {
                    let index =
                        ((addr - 0x02000000) % self.internal.wram_on_board.len() as u32) as usize;

                    self.internal.wram_on_board[index] = data;
                } else {
                    let index =
                        ((addr - 0x02000000) % self.internal.wram_on_chip.len() as u32) as usize;

                    self.internal.wram_on_chip[index] = data;
                }
            }

            0x03000000..=0x03FFFFFF => {
                let index =
                    ((addr - 0x03000000) % self.internal.wram_on_chip.len() as u32) as usize;
                self.internal.wram_on_chip[index] = data;
            }

            // EDGECASE
            0x04000000..=0x040003FF => {
                let index = (addr - 0x04000000) as usize;

                if (TIMERCNT_ADDR_START..=TIMERCNT_ADDR_END).contains(&addr) {
                    for (i, &base) in TIMERXCNT_COUNTER_RELOAD_ADDRS.iter().enumerate() {
                        if addr == base {
                            let mut bytes = self.reload[i].to_le_bytes();
                            bytes[0] = data;
                            self.reload[i] = u16::from_le_bytes(bytes);
                            return;
                        }
                        if addr == base + 1 {
                            let mut bytes = self.reload[i].to_le_bytes();
                            bytes[1] = data;
                            self.reload[i] = u16::from_le_bytes(bytes);
                            return;
                        }
                    }
                }

                let mask = io_write_mask(index);
                if matches!(addr, 0x0400_0202 | 0x0400_0203) {
                    self.internal.io_registers[index] &= !(data & mask);
                } else {
                    self.internal.io_registers[index] =
                        (self.internal.io_registers[index] & !mask) | (data & mask);
                }
            }

            // write to imc
            x if is_imc(x) => {
                let index = (addr & 0x3) as usize;
                self.internal.imc[index] = data;
            }

            // Unused Mem Areas
            0x00004000..=0x01FFFFFF | 0x04000400..=0x04FFFFFF => {
                warn!(target: targets::MEMORY, "Accessing unused memory addr: {:#x?}", addr);
            }

            _ => {
                error!(target: targets::MEMORY, "Couldn't write to addr {:#x?} in internal memory", addr)
            }
        }
    }

    fn write16_internal(&mut self, addr: u32, data: u16) {
        if (0x040000B0..=0x040000DF).contains(&addr) {
            tracing::warn!("DMA reg write: addr={:08X} data={:08X}", addr, data);
        }

        if let Some(i) = TIMERXCNT_COUNTER_RELOAD_ADDRS
            .iter()
            .position(|&base| base == addr)
        {
            self.reload[i] = data;
            return;
        }

        let bytes = data.to_le_bytes();
        self.write8_internal(addr, bytes[0]);
        self.write8_internal(addr + 1, bytes[1]);
    }

    fn write32_internal(&mut self, addr: u32, data: u32) {
        if (0x040000B0..=0x040000DF).contains(&addr) {
            tracing::warn!("DMA reg write: addr={:08X} data={:08X}", addr, data);
        }

        if let Some(i) = TIMERXCNT_COUNTER_RELOAD_ADDRS
            .iter()
            .position(|&base| base == addr)
        {
            self.reload[i] = data as u16;
            self.write16_internal(addr + 2, (data >> 16) as u16);
            return;
        }

        let bytes = data.to_le_bytes();
        self.write8_internal(addr, bytes[0]);
        self.write8_internal(addr + 1, bytes[1]);
        self.write8_internal(addr + 2, bytes[2]);
        self.write8_internal(addr + 3, bytes[3]);
    }

    pub fn raise_if_interrupt(&mut self, register_data: u16) {
        let bytes = register_data.to_le_bytes();
        let index = (IF_ADDR - 0x04000000) as usize;

        self.internal.io_registers[index] |= bytes[0];
        self.internal.io_registers[index + 1] |= bytes[1];
        self.registers.if_ = self.peek_io16(IF_ADDR).into();
    }

    fn sync_io_registers(&mut self, addr: u32, bytes: u32) {
        if is_imc(addr) {
            self.sync_imc_register();
            return;
        }

        if !(0x04000000..=0x040003FF).contains(&addr) {
            return;
        }

        let end = addr + bytes;
        let mut current = align16(addr);

        while current < end {
            self.sync_io_register(current);
            current += 2;
        }
    }

    fn sync_io_register(&mut self, addr: u32) {
        match addr {
            PPU_ADDR_START..=PPU_ADDR_END => self.sync_ppu_registers(addr),

            DMA_ADDR_START..=DMA_ADDR_END => self.sync_dma_registers(addr),

            TIMERCNT_ADDR_START..=TIMERCNT_ADDR_END => self.sync_timer_registers(addr),

            INPUT_ADDR_START..=INPUT_ADDR_END => self.sync_input_registers(addr),

            WAITCNT_ADDR_START..=WAITCNT_ADDR_END => self.sync_waitcnt_register(),

            INTERRUPT_ADDR_START..=INTERRUPT_ADDR_END => self.sync_interrupt_registers(addr),

            _ => {}
        }
    }
}

// TODO: revisit after ppu (+1 clk if during scanline render)
// DISPLAY MEMORY WRITES
impl GBAMemory {
    fn vram_index(addr: u32) -> usize {
        let mirrored = (addr - 0x06000000) % (128 * 1024);
        if mirrored >= 96 * 1024 {
            (mirrored - 32 * 1024) as usize
        } else {
            mirrored as usize
        }
    }

    fn store8_display(&mut self, addr: u32, data: u8) {
        match addr {
            0x05000000..=0x05FFFFFF => {
                let index = ((addr - 0x05000000) % self.display.palette_ram.len() as u32) as usize;
                self.display.palette_ram[index] = data;
            }

            0x06000000..=0x06FFFFFF => {
                let index = Self::vram_index(addr);
                self.display.vram[index] = data;
            }

            0x07000000..=0x07FFFFFF => {
                let index = ((addr - 0x07000000) % self.display.oam.len() as u32) as usize;
                self.display.oam[index] = data;
                self.oam_dirty = true;
            }

            _ => {
                error!(target: targets::MEMORY, "Couldn't write addr {:#x?} in display memory", addr)
            }
        }
    }

    fn write8_display(&mut self, addr: u32, data: u8) {
        match addr {
            0x05000000..=0x05FFFFFF => {
                let len = self.display.palette_ram.len() as u32;
                let index = (((addr - 0x05000000) % len) & !1) as usize;
                self.display.palette_ram[index] = data;
                self.display.palette_ram[index + 1] = data;
            }

            0x06000000..=0x06FFFFFF => {
                let obj_start = if self.registers.dispcnt.bg_mode >= 3 {
                    0x14000
                } else {
                    0x10000
                };

                let index = Self::vram_index(addr) & !1;
                if index >= obj_start {
                    return;
                }

                self.display.vram[index] = data;
                self.display.vram[index + 1] = data;
            }

            0x07000000..=0x07FFFFFF => {}

            _ => {
                error!(target: targets::MEMORY, "Couldn't write addr {:#x?} in display memory", addr)
            }
        }
    }

    fn write16_display(&mut self, addr: u32, data: u16) {
        let bytes = data.to_le_bytes();
        self.store8_display(addr, bytes[0]);
        self.store8_display(addr + 1, bytes[1]);
    }

    fn write32_display(&mut self, addr: u32, data: u32) {
        let bytes = data.to_le_bytes();
        self.store8_display(addr, bytes[0]);
        self.store8_display(addr + 1, bytes[1]);
        self.store8_display(addr + 2, bytes[2]);
        self.store8_display(addr + 3, bytes[3]);
    }
}

// TODO: handle FLASH vs ROM memory writes
// EXTERNAL MEMORY WRITES
impl GBAMemory {
    fn write8_external(&mut self, addr: u32, data: u8) {
        match addr {
            0x08000000..=0x0DFFFFFF => {
                warn!(target: targets::MEMORY, "Tried to write to ROM memory");
            }

            0x0E000000..=0x0FFFFFFF => {
                let index = ((addr - 0x0E000000) % self.external.sram.len() as u32) as usize;
                self.external.sram[index] = data;
            }

            _ => {
                error!(target: targets::MEMORY, "Couldn't write addr {:#x?} in external memory", addr)
            }
        }
    }

    fn write16_external(&mut self, addr: u32, data: u16) {
        if (0x08000000u32..=0x0DFFFFFFu32).contains(&addr) {
            warn!(target: targets::MEMORY, "Tried to write 16bit to ROM memory");
            return;
        }

        let bytes = data.to_le_bytes();
        self.write8_external(addr, bytes[0]);
        self.write8_external(addr + 1, bytes[1]);
    }

    fn write32_external(&mut self, addr: u32, data: u32) {
        if (0x08000000u32..=0x0DFFFFFFu32).contains(&addr) {
            warn!(target: targets::MEMORY, "Tried to write 32bit to ROM memory");
            return;
        }

        let bytes = data.to_le_bytes();
        self.write8_external(addr, bytes[0]);
        self.write8_external(addr + 1, bytes[1]);
        self.write8_external(addr + 2, bytes[2]);
        self.write8_external(addr + 3, bytes[3]);
    }
}

impl GBAMemory {
    pub fn write8(&mut self, addr: u32, data: u8) -> u32 {
        let clk: u32 = self.get_access_clk(addr, 1, self.is_sequential(addr));
        self.poke8(addr, data);
        self.last_access.set((addr, 1));
        clk
    }

    pub fn poke8(&mut self, addr: u32, data: u8) {
        match addr {
            0x00000000..=0x04FFFFFF => {
                self.write8_internal(addr, data);
                self.sync_io_registers(addr, 1);
            }

            0x05000000..=0x07FFFFFF => {
                self.write8_display(addr, data);
            }

            0x08000000..=0x0FFFFFFF => {
                self.write8_external(addr, data);
            }

            _ => error!(
                target: targets::MEMORY,
                "Couldn't write 8bit value to addr {:#x?} anywhere in memory",
                addr
            ),
        }
    }

    pub fn write16(&mut self, addr: u32, data: u16) -> u32 {
        let addr = align16(addr);
        let clk: u32 = self.get_access_clk(addr, 2, self.is_sequential(addr));
        self.poke16(addr, data);
        self.last_access.set((addr, 2));
        clk
    }

    pub fn poke16(&mut self, addr: u32, data: u16) {
        let addr = align16(addr);

        match addr {
            0x00000000..=0x04FFFFFF => {
                self.write16_internal(addr, data);
                self.sync_io_registers(addr, 2);
            }

            0x05000000..=0x07FFFFFF => {
                self.write16_display(addr, data);
            }

            0x08000000..=0x0FFFFFFF => {
                self.write16_external(addr, data);
            }

            _ => error!(
                target: targets::MEMORY,
                "Couldn't write 16bit value to addr {:#x?} anywhere in memory",
                addr
            ),
        }
    }

    pub fn write32(&mut self, addr: u32, data: u32) -> u32 {
        let addr = align32(addr);
        let clk: u32 = self.get_access_clk(addr, 4, self.is_sequential(addr));
        self.poke32(addr, data);
        self.last_access.set((addr, 4));
        clk
    }

    pub fn poke32(&mut self, addr: u32, data: u32) {
        let addr = align32(addr);

        match addr {
            0x00000000..=0x04FFFFFF => {
                self.write32_internal(addr, data);
                self.sync_io_registers(addr, 4);
            }

            0x05000000..=0x07FFFFFF => {
                self.write32_display(addr, data);
            }

            0x08000000..=0x0FFFFFFF => {
                self.write32_external(addr, data);
            }

            _ => error!(
                target: targets::MEMORY,
                "Couldn't write 32bit value to addr {:#x?} anywhere in memory",
                addr
            ),
        }
    }
}
