use crate::{memory::GBAMemory, register};

// 0 - 15 >> DMA_L
const DMACNT_WORD_COUNT: (usize, usize) = (0, 16);
// 16 - 31 >> DMA_H
const DMACNT_DAD_CTRL: (usize, usize) = (21, 2);
const DMACNT_SAD_CTRL: (usize, usize) = (23, 2);
const DMACNT_REPEAT: (usize, usize) = (25, 1);
const DMACNT_TRANSFER_TYPE: (usize, usize) = (26, 1);
const DMACNT_GP_DRQ: (usize, usize) = (27, 1);
const DMACNT_START_TIMING: (usize, usize) = (28, 2);
const DMACNT_IRQ: (usize, usize) = (30, 1);
const DMACNT_ENABLE: (usize, usize) = (31, 1);

pub const DMAX_SAD: u32 = 0x0400_00B0;
pub const DMAX_DAD: u32 = 0x0400_00B4;

pub const DMAX_ADDRS: [u32; 4] = [
    0x0400_00B8u32,
    0x0400_00C4u32,
    0x0400_00D0u32,
    0x0400_00DCu32,
];

register!(
    RegDmaCnt: u32 {
        word_count: u16 => DMACNT_WORD_COUNT,
        dad_ctrl: u8 => DMACNT_DAD_CTRL,
        sad_ctrl: u8 => DMACNT_SAD_CTRL,
        repeat: bool => DMACNT_REPEAT,
        transfer_type: bool => DMACNT_TRANSFER_TYPE,
        gp_drq: bool => DMACNT_GP_DRQ,
        start_timing: u8 => DMACNT_START_TIMING,
        irq: bool => DMACNT_IRQ,
        enable: bool => DMACNT_ENABLE,
    }
);

pub fn get_dma_sad(memory: &GBAMemory, which: usize) -> u32 {
    let data = memory.peek32(DMAX_SAD + 12 * which as u32);
    let mask = if which == 0 { 5 } else { 4 };

    (data << mask) >> mask
}

pub fn get_dma_dad(memory: &GBAMemory, which: usize) -> u32 {
    let data = memory.peek32(DMAX_DAD + 12 * which as u32);
    let mask = if which == 3 { 4 } else { 5 };

    (data << mask) >> mask
}
