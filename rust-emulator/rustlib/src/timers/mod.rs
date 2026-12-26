use crate::{
    interrupt::{raise_interrupt, registers::IfInterrupts},
    memory::GBAMemory,
    timers::registers::{RegTimerCnt, TIMERXCNT_COUNTER_RELOAD_ADDRS},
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
        self.cnt = memory
            .peek32(TIMERXCNT_COUNTER_RELOAD_ADDRS[self.index])
            .into();

        if !self.cnt.enabled {
            self.was_enabled = false;

            return 0;
        }

        let reload = memory.get_timer_reload(self.index);

        if !self.was_enabled {
            self.counter = reload;
            self.unused_cycles = 0;
            self.was_enabled = true;
            memory.publish_timer_counter(self.index, self.counter);

            return 0;
        }

        let mut overflows: u16 = 0;

        if self.cnt.countup_timing && self.index != 0 {
            let mut remaining = previous as u32;
            while remaining > 0 {
                let until_wrap = 0x1_0000u32 - self.counter as u32;
                if remaining >= until_wrap {
                    remaining -= until_wrap;
                    self.counter = reload;
                    overflows = overflows.wrapping_add(1);
                } else {
                    self.counter = (self.counter as u32 + remaining) as u16;
                    remaining = 0;
                }
            }
        } else {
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

            while left_clk >= divider {
                left_clk -= divider;
                let (result, overflowed) = self.counter.overflowing_add(1);
                if overflowed {
                    self.counter = reload;
                    overflows = overflows.wrapping_add(1);
                } else {
                    self.counter = result;
                }
            }

            self.unused_cycles = left_clk;
        }

        memory.publish_timer_counter(self.index, self.counter);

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
