use crate::{dma::registers::RegDmaCnt, memory::GBAMemory};

pub mod registers;

#[derive(Clone, Copy, Default)]
pub struct GBADma {
    pub ctrl: RegDmaCnt,
    pub sad: u32,
    pub dad: u32,
    pub working_count: u32,
    pub triggered: bool,
    pub was_enabled: bool,
}

impl GBADma {
    pub fn step(&mut self, memory: &mut GBAMemory) -> u32 {
        0
    }
}
