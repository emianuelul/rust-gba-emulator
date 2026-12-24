//! Shared helpers for the DMA tests: building an engine, writing DMA registers
//! and stepping the engine until a condition is met (with a hard iteration cap).

use crate::GBAEngine;

// I/O register addresses for a DMA channel i (0-3).
pub const DMA_SAD: u32 = 0x0400_00B0;
pub const DMA_DAD: u32 = 0x0400_00B4;
pub const DMA_CNT: u32 = 0x0400_00B8; // low 16 = count, high 16 = control
pub const IF_ADDR: u32 = 0x0400_0202;

// Two IWRAM scratch areas used as source/destination for the copies.
pub const SRC: u32 = 0x0300_0000;
pub const DST: u32 = 0x0300_1000;

// Control-register bit layout (within the 32-bit DMAxCNT register).
pub const DAD_INC: u32 = 0;
pub const DAD_DEC: u32 = 1;
pub const DAD_FIXED: u32 = 2;
pub const DAD_INC_RELOAD: u32 = 3;
pub const SAD_INC: u32 = 0;
pub const SAD_DEC: u32 = 1;
pub const SAD_FIXED: u32 = 2;

pub const TIMING_IMMEDIATE: u32 = 0;
pub const TIMING_VBLANK: u32 = 1;
pub const TIMING_HBLANK: u32 = 2;
pub const TIMING_SPECIAL: u32 = 3;

/// Hard cap on engine steps so a bug can never hang a test. The largest
/// legitimate transfer here is count 0 on channel 0 (0x4000 units); this leaves
/// generous headroom while still failing fast if nothing ever happens.
pub const MAX_STEPS: usize = 200_000;

/// How a channel's control word should be assembled.
#[derive(Clone, Copy)]
pub struct Cnt {
    pub count: u16,
    pub dad_ctrl: u32,
    pub sad_ctrl: u32,
    pub repeat: bool,
    pub word32: bool,
    pub timing: u32,
    pub irq: bool,
    pub enable: bool,
}

impl Default for Cnt {
    fn default() -> Self {
        Cnt {
            count: 0,
            dad_ctrl: DAD_INC,
            sad_ctrl: SAD_INC,
            repeat: false,
            word32: false,
            timing: TIMING_IMMEDIATE,
            irq: false,
            enable: true,
        }
    }
}

impl Cnt {
    /// Assemble the 32-bit DMAxCNT register value (count in low 16 bits,
    /// control in the high 16 bits), matching the documented bit layout.
    pub fn to_reg(self) -> u32 {
        let mut v: u32 = self.count as u32;
        v |= self.dad_ctrl << 21;
        v |= self.sad_ctrl << 23;
        v |= (self.repeat as u32) << 25;
        v |= (self.word32 as u32) << 26;
        v |= self.timing << 28;
        v |= (self.irq as u32) << 30;
        v |= (self.enable as u32) << 31;
        v
    }
}

/// A fresh engine with no ROM. The all-zero "program" means the CPU just
/// advances its PC through IWRAM/BIOS, which is enough to observe whether the
/// CPU is running.
pub fn engine() -> GBAEngine {
    GBAEngine::new(vec![0u8; 0x200], vec![])
}

pub fn cnt_addr(ch: usize) -> u32 {
    DMA_CNT + 12 * ch as u32
}

/// Write SAD, DAD and the control/count register for a channel. Writing the
/// control register last is what the engine latches on the 0->1 enable edge.
pub fn program_dma(engine: &mut GBAEngine, ch: usize, sad: u32, dad: u32, cnt: Cnt) {
    engine.memory.write32(DMA_SAD + 12 * ch as u32, sad);
    engine.memory.write32(DMA_DAD + 12 * ch as u32, dad);
    engine.memory.write32(DMA_CNT + 12 * ch as u32, cnt.to_reg());
}

/// Fill a run of 16-bit values starting at `addr` with `0x1000 + i`.
pub fn fill_src16(engine: &mut GBAEngine, addr: u32, n: u32) {
    for i in 0..n {
        engine.memory.write16(addr + i * 2, (0x1000 + i) as u16);
    }
}

/// Fill a run of 32-bit values starting at `addr` with `0x1000_0000 + i`.
pub fn fill_src32(engine: &mut GBAEngine, addr: u32, n: u32) {
    for i in 0..n {
        engine.memory.write32(addr + i * 4, 0x1000_0000 + i);
    }
}

/// Step the engine until `cond` returns true or the cap is hit. Returns the
/// number of steps taken; panics if the cap is reached.
pub fn run_until<F: Fn(&GBAEngine) -> bool>(engine: &mut GBAEngine, cond: F) -> usize {
    for n in 0..MAX_STEPS {
        if cond(engine) {
            return n;
        }
        engine.step();
    }
    panic!("run_until hit the {MAX_STEPS}-step cap without the condition becoming true");
}

/// Read the enable bit of a channel's control register straight from memory.
pub fn enable_bit(engine: &GBAEngine, ch: usize) -> bool {
    (engine.memory.peek32(cnt_addr(ch)) >> 31) & 1 == 1
}

/// True when the channel has finished (its enable bit has been cleared).
pub fn disabled(ch: usize) -> impl Fn(&GBAEngine) -> bool {
    move |e: &GBAEngine| !enable_bit(e, ch)
}

// Root-cause probe: a DMAxCNT value with the enable bit (31) set must parse as
// enable == true. This isolates the register bit-layout bug that blocks every
// engine-level DMA test (see the report).
#[test]
fn regdmacnt_parses_enable_and_fields() {
    use crate::dma::registers::RegDmaCnt;

    // enable=1 (bit31), irq=1 (bit30), timing=HBlank=2 (bits28-29),
    // 32-bit (bit26), repeat=1 (bit25), sad fixed=2 (bits23-24),
    // dad reload=3 (bits21-22), count=4 (bits0-15).
    let raw: u32 = (1 << 31) | (1 << 30) | (2 << 28) | (1 << 26) | (1 << 25)
        | (2 << 23) | (3 << 21) | 4;
    let c: RegDmaCnt = raw.into();

    assert!(c.enable, "bit 31 should parse as enable");
    assert!(c.irq, "bit 30 should parse as irq");
    assert_eq!(c.start_timing, 2, "bits 28-29 should parse as start timing");
    assert!(c.transfer_type, "bit 26 should parse as 32-bit transfer");
    assert!(c.repeat, "bit 25 should parse as repeat");
    assert_eq!(c.sad_ctrl, 2, "bits 23-24 should parse as source adjust");
    assert_eq!(c.dad_ctrl, 3, "bits 21-22 should parse as dest adjust");
    assert_eq!(c.word_count, 4, "bits 0-15 should parse as count");
}
