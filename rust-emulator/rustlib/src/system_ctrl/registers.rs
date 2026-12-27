use crate::memory::GBAMemory;
use crate::register;

pub const WAITCNT_ADDR_START: u32 = 0x0400_0204;
pub const WAITCNT_ADDR_END: u32 = 0x0400_0207;

pub const WAITCNT_ADDR: u32 = 0x04000204;
const WAITCNT_SRAM_WAIT: (usize, usize) = (0, 2);
const WAITCNT_WS0_FIRST: (usize, usize) = (2, 2);
const WAITCNT_WS0_SECOND: (usize, usize) = (4, 1);
const WAITCNT_WS1_FIRST: (usize, usize) = (5, 2);
const WAITCNT_WS1_SECOND: (usize, usize) = (7, 1);
const WAITCNT_WS2_FIRST: (usize, usize) = (8, 2);
const WAITCNT_WS2_SECOND: (usize, usize) = (10, 1);
const WAITCNT_PHI: (usize, usize) = (11, 2);
const WAITCNT_PREFETCH: (usize, usize) = (14, 1);
const WAITCNT_GAMEPAK_TYPE: (usize, usize) = (15, 1);
register!(
    RegWaitcnt: u32 {
        sram_wait: u8 => WAITCNT_SRAM_WAIT,
        ws0_first: u8 => WAITCNT_WS0_FIRST,
        ws0_second: bool => WAITCNT_WS0_SECOND,
        ws1_first: u8 => WAITCNT_WS1_FIRST,
        ws1_second: bool => WAITCNT_WS1_SECOND,
        ws2_first: u8 => WAITCNT_WS2_FIRST,
        ws2_second: bool => WAITCNT_WS2_SECOND,
        phi: u8 => WAITCNT_PHI,
        prefetch: bool => WAITCNT_PREFETCH,
        gamepak_type: bool => WAITCNT_GAMEPAK_TYPE,
    }
);

pub const IMC_ADDR: u32 = 0x04000800;
const IMC_DISABLE_IE_WRAM: (usize, usize) = (0, 1);
const IMC_DISABLE_CGB_BOOTROM: (usize, usize) = (3, 1);
const IMC_ENABLE_WRAM: (usize, usize) = (5, 1);
const IMC_WAITCNT_EWRAM: (usize, usize) = (24, 4);
register! {
    RegImc: u32 {
        disable_ie_wram: bool => IMC_DISABLE_IE_WRAM,
        disable_cgb_bootrom: bool => IMC_DISABLE_CGB_BOOTROM,
        enable_ewram: bool => IMC_ENABLE_WRAM,
        waitcnt_ewram: u8 => IMC_WAITCNT_EWRAM,
    }
}

const N_WAIT_TIMES: [u32; 4] = [4, 3, 2, 8];

impl GBAMemory {
    pub fn sync_waitcnt_register(&mut self) {
        self.registers.waitcnt = self.peek_io32(WAITCNT_ADDR).into();
        self.update_waitcnt_cache();
    }

    pub fn sync_imc_register(&mut self) {
        self.registers.imc = self.peek32(IMC_ADDR).into();
        self.update_imc_cache();
    }

    pub fn update_imc_cache(&mut self) {
        let imc = self.registers.imc;

        if imc.waitcnt_ewram == 15 {
            tracing::error!("EWRAM Wait = LOCKUP");
            return;
        }

        let ewram_wait = (15 - imc.waitcnt_ewram) + 1;
        let use_ewram = imc.enable_ewram;
        self.cache.ewram_wait = ewram_wait as u32;
        self.cache.use_ewram = use_ewram;
    }

    pub fn update_waitcnt_cache(&mut self) {
        let waitcnt = self.registers.waitcnt;

        let n0 = N_WAIT_TIMES[waitcnt.ws0_first as usize];
        let s0 = if waitcnt.ws0_second {
            1
        } else {
            2
        };

        let n1 = N_WAIT_TIMES[waitcnt.ws1_first as usize];
        let s1 = if waitcnt.ws1_second {
            1
        } else {
            4
        };

        let n2 = N_WAIT_TIMES[waitcnt.ws2_first as usize];
        let s2 = if waitcnt.ws2_second {
            1
        } else {
            8
        };

        let sram_wait = N_WAIT_TIMES[waitcnt.sram_wait as usize];

        self.cache.ns0_wait = (n0 + 1, s0 + 1);
        self.cache.ns1_wait = (n1 + 1, s1 + 1);
        self.cache.ns2_wait = (n2 + 1, s2 + 1);
        self.cache.sram_wait = sram_wait + 1;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    // Register addresses per GBATEK: WAITCNT=0x4000204, IMC=0x4000800.
    #[test]
    fn syscontrol_register_addresses() {
        assert_eq!(WAITCNT_ADDR, 0x0400_0204);
        assert_eq!(IMC_ADDR, 0x0400_0800);
    }

    // WAITCNT field layout (GBATEK): SRAM=0-1, WS0 N=2-3/S=4, WS1 N=5-6/S=7,
    // WS2 N=8-9/S=10, PHI=11-12, prefetch=14, gamepak type=15.
    #[test]
    fn waitcnt_field_layout() {
        let raw: u32 = 0b11       // sram_wait = 3
            | (0b10 << 2)         // ws0_first = 2
            | (1 << 4)            // ws0_second
            | (0b01 << 5)         // ws1_first = 1
            | (1 << 7)            // ws1_second
            | (0b11 << 8)         // ws2_first = 3
            | (1 << 10)           // ws2_second
            | (0b10 << 11)        // phi = 2
            | (1 << 14)           // prefetch
            | (1 << 15); // gamepak_type
        let w: RegWaitcnt = raw.into();
        assert_eq!(w.sram_wait, 3);
        assert_eq!(w.ws0_first, 2);
        assert!(w.ws0_second);
        assert_eq!(w.ws1_first, 1);
        assert!(w.ws1_second);
        assert_eq!(w.ws2_first, 3);
        assert!(w.ws2_second);
        assert_eq!(w.phi, 2);
        assert!(w.prefetch);
        assert!(w.gamepak_type);

        let back: u32 = w.into();
        assert_eq!(back, raw, "WAITCNT round-trips");
    }

    // IMC field layout: disable IE/WRAM=0, disable CGB bootrom=3, enable WRAM=5,
    // EWRAM wait-state=24-27.
    #[test]
    fn imc_field_layout() {
        let raw: u32 = 1 | (1 << 3) | (1 << 5) | (0xD << 24);
        let imc: RegImc = raw.into();
        assert!(imc.disable_ie_wram);
        assert!(imc.disable_cgb_bootrom);
        assert!(imc.enable_ewram);
        assert_eq!(imc.waitcnt_ewram, 0xD);
        let back: u32 = imc.into();
        assert_eq!(back, raw, "IMC round-trips");
    }

    // update_waitcnt_cache maps WS0 N code 0 -> 4 cycles, stored as N+1=5, and
    // WS0 S (second=0) -> 2 cycles stored as S+1=3. Non-sequential first access.
    #[test]
    fn waitcnt_cache_ws0_defaults() {
        let mut mem = GBAMemory::new(vec![0u8; 0x200]);
        // WS0 first=0 (N=4), second=0 (S=2); everything else 0.
        mem.write32(WAITCNT_ADDR, 0);
        mem.update_waitcnt_cache();
        assert_eq!(mem.cache.ns0_wait, (5, 3), "N=4+1, S=2+1");
    }

    // WS0 first=3 selects N=8 cycles (stored 9); second=1 selects S=1 (stored 2).
    #[test]
    fn waitcnt_cache_ws0_max_n_min_s() {
        let mut mem = GBAMemory::new(vec![0u8; 0x200]);
        let raw: u32 = (0b11 << 2) | (1 << 4);
        mem.write32(WAITCNT_ADDR, raw);
        mem.update_waitcnt_cache();
        assert_eq!(mem.cache.ns0_wait, (9, 2), "N=8+1, S=1+1");
    }

    // WS1 sequential default is 4 cycles (stored 5); WS2 sequential default is 8
    // (stored 9). These differ from WS0 per GBATEK.
    #[test]
    fn waitcnt_cache_ws1_ws2_sequential_defaults() {
        let mut mem = GBAMemory::new(vec![0u8; 0x200]);
        mem.write32(WAITCNT_ADDR, 0);
        mem.update_waitcnt_cache();
        assert_eq!(mem.cache.ns1_wait.1, 5, "WS1 S default 4 -> stored 5");
        assert_eq!(mem.cache.ns2_wait.1, 9, "WS2 S default 8 -> stored 9");
    }

    // SRAM wait code 0 maps to 4 cycles (stored 5).
    #[test]
    fn waitcnt_cache_sram() {
        let mut mem = GBAMemory::new(vec![0u8; 0x200]);
        mem.write32(WAITCNT_ADDR, 0);
        mem.update_waitcnt_cache();
        assert_eq!(mem.cache.sram_wait, 5);
    }

    // update_imc_cache: EWRAM wait = (15 - code) + 1; enable_ewram toggles the
    // use_ewram cache flag. Code 13 -> wait 3.
    #[test]
    fn imc_cache_ewram_wait_and_enable() {
        let mut mem = GBAMemory::new(vec![0u8; 0x200]);
        let raw: u32 = (1 << 5) | (13 << 24); // enable_ewram, waitcnt_ewram=13
        mem.write32(IMC_ADDR, raw);
        mem.update_imc_cache();
        assert_eq!(mem.cache.ewram_wait, 3, "(15-13)+1");
        assert!(mem.cache.use_ewram);
    }

    // EWRAM wait code 15 is the documented lockup value; the cache is left
    // unchanged (the function returns early).
    #[test]
    fn imc_cache_lockup_code_is_ignored() {
        let mut mem = GBAMemory::new(vec![0u8; 0x200]);
        mem.cache.ewram_wait = 2;
        let raw: u32 = (1 << 5) | (15 << 24);
        mem.write32(IMC_ADDR, raw);
        mem.update_imc_cache();
        assert_eq!(mem.cache.ewram_wait, 2, "lockup code leaves cache untouched");
    }
}
