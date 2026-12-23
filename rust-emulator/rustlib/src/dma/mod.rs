use crate::{
    dma::registers::{get_dma_dad, RegDmaCnt, DMAX_ADDRS},
    interrupt::{raise_interrupt, registers::IfInterrupts},
    memory::GBAMemory,
};

pub mod registers;

#[cfg(test)]
mod tests;

#[derive(Clone, Copy, Default)]
pub struct GBADma {
    pub ctrl: RegDmaCnt,
    pub sad: u32,
    pub dad: u32,
    pub working_count: u32,
    pub triggered: bool,
    pub was_enabled: bool,
    pub index: usize,
}

impl GBADma {
    pub fn new(index: usize) -> Self {
        Self {
            index,
            ..Default::default()
        }
    }
}

impl GBADma {
    pub fn step(&mut self, memory: &mut GBAMemory) -> u32 {
        let mut clk: u32 = 0;

        let mut sad_offset: i32 = match self.ctrl.sad_ctrl {
            // increment
            0 => 1,

            // decrement
            1 => -1,

            // fixed
            2 => 0,

            3.. => {
                tracing::error!("INVALID SOURCE ADDRESS OFFSET SETTING");
                0
            }
        };

        let mut dad_offset: i32 = match self.ctrl.dad_ctrl {
            0 | 3 => 1,

            1 => -1,

            2 => 0,

            _ => {
                unreachable!()
            }
        };

        match self.ctrl.transfer_type {
            // 16bit
            false => {
                let (data, read_clk) = memory.read16(self.sad);
                clk += read_clk;

                clk += memory.write16(self.dad, data);

                sad_offset *= 2;
                dad_offset *= 2;
            }

            // 32bit
            true => {
                let (data, read_clk) = memory.read32(self.sad);
                clk += read_clk;

                clk += memory.write32(self.dad, data);

                sad_offset *= 4;
                dad_offset *= 4;
            }
        }

        self.sad = self.sad.wrapping_add_signed(sad_offset);
        self.dad = self.dad.wrapping_add_signed(dad_offset);

        self.working_count -= 1;

        if self.working_count == 0 {
            self.ending_handler(memory);
        }

        clk
    }

    fn ending_handler(&mut self, memory: &mut GBAMemory) {
        if self.ctrl.irq {
            match self.index {
                0 => {
                    raise_interrupt(memory, IfInterrupts::Dma0);
                }
                1 => {
                    raise_interrupt(memory, IfInterrupts::Dma1);
                }
                2 => {
                    raise_interrupt(memory, IfInterrupts::Dma2);
                }
                3 => {
                    raise_interrupt(memory, IfInterrupts::Dma3);
                }
                _ => {
                    unreachable!()
                }
            }
        }

        if self.ctrl.repeat && self.ctrl.start_timing != 0 {
            self.working_count = self.get_working_count();
            if self.ctrl.dad_ctrl == 3 {
                self.dad = get_dma_dad(memory, self.index);
            }
            self.triggered = false;
        } else {
            self.triggered = false;
            self.was_enabled = false;

            let mut current_ctrl: RegDmaCnt = memory.peek32(DMAX_ADDRS[self.index]).into();
            current_ctrl.enable = false;

            memory.write32(DMAX_ADDRS[self.index], current_ctrl.into());
        }
    }

    pub fn get_working_count(&self) -> u32 {
        let mask = if self.index == 3 {
            16
        } else {
            18
        };
        let count = ((self.ctrl.word_count as u32) << mask) >> mask;

        if count == 0 {
            if self.index == 3 {
                0x10000
            } else {
                0x4000
            }
        } else {
            count
        }
    }
}
