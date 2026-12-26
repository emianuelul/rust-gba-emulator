use crate::{
    interrupt::{raise_interrupt, registers::IfInterrupts},
    memory::GBAMemory,
    timers::registers::{RegTimerCnt, TIMERXCNT_ADDR, TIMERXCNT_COUNTER_RELOAD},
};

pub mod registers;

#[cfg(test)]
mod tests;

#[derive(Default)]
pub struct GBATimer {
    was_enabled: bool,
    counter: u16,
    cnt: RegTimerCnt,
    unused_cycles: u32,
    index: usize,
}

impl GBATimer {
    pub fn new(index: usize) -> Self {
        Self {
            index,
            ..Default::default()
        }
    }
}

impl GBATimer {
    pub fn step(&mut self, memory: &mut GBAMemory, clk: u32, previous: u16) -> u16 {
        self.cnt = memory.peek32(TIMERXCNT_ADDR + 4 * self.index as u32).into();

        if self.cnt.countup_timing && self.index == 0 {
            return 0;
        }

        if !self.cnt.enabled {
            self.was_enabled = false;

            return 0;
        }

        if !self.was_enabled {
            self.counter = memory.peek16(TIMERXCNT_COUNTER_RELOAD + 4 * self.index as u32);
            self.unused_cycles = 0;
            self.was_enabled = true;

            return 0;
        }

        let increment = if self.cnt.countup_timing {
            previous
        } else {
            1
        };

        let divider: u32 = match self.cnt.prescaler {
            0 => 1,
            1 => 64,
            2 => 256,
            3 => 1024,
            _ => {
                unreachable!()
            }
        };

        let mut left_clk = clk + self.unused_cycles;
        let mut overflows: u16 = 0;

        while left_clk >= divider {
            left_clk -= divider;
            let (result, overflowed) = self.counter.overflowing_add(increment);
            self.counter = result;

            if overflowed {
                self.counter = memory.peek16(TIMERXCNT_COUNTER_RELOAD + 4 * self.index as u32);
                overflows = overflows.wrapping_add(1);
            }
        }

        self.unused_cycles = left_clk;

        if overflows > 0 && self.cnt.irq {
            match self.index {
                0 => {
                    raise_interrupt(memory, IfInterrupts::Timer0);
                }
                1 => {
                    raise_interrupt(memory, IfInterrupts::Timer1);
                }
                2 => {
                    raise_interrupt(memory, IfInterrupts::Timer2);
                }
                3 => {
                    raise_interrupt(memory, IfInterrupts::Timer3);
                }
                _ => {
                    unreachable!()
                }
            }
        }

        overflows
    }
}
