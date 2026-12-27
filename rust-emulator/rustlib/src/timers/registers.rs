use crate::{memory::GBAMemory, register};

// addr + x * 4 where x is the timer index

pub const TIMERXCNT_COUNTER_RELOAD_ADDRS: [u32; 4] =
    [0x0400_0100, 0x0400_0104, 0x0400_0108, 0x0400_010C];

pub const TIMERCNT_ADDR_START: u32 = 0x0400_0100;
pub const TIMERCNT_ADDR_END: u32 = 0x0400_010F;

const TIMERXCNT_COUNTER: (usize, usize) = (0, 16);
const TIMERXCNT_PRESCALER: (usize, usize) = (16, 2);
const TIMERXCNT_COUNTUP_TIMING: (usize, usize) = (18, 1);
const TIMERXCNT_IRQ: (usize, usize) = (22, 1);
const TIMERXCNT_ENABLE: (usize, usize) = (23, 1);

register!(
    RegTimerCnt: u32 {
        counter_reload: u16 => TIMERXCNT_COUNTER,
        prescaler: u8 => TIMERXCNT_PRESCALER,
        countup_timing: bool => TIMERXCNT_COUNTUP_TIMING,
        irq: bool => TIMERXCNT_IRQ,
        enabled: bool => TIMERXCNT_ENABLE
    }
);

impl GBAMemory {
    pub fn sync_timer_registers(&mut self, addr: u32) {
        let which = ((addr - TIMERXCNT_COUNTER_RELOAD_ADDRS[0]) / 4) as usize;

        self.registers.timer[which] = self.peek_io32(TIMERXCNT_COUNTER_RELOAD_ADDRS[which]).into();
    }
}
