//! Tests for the DMA implementation. Grouped by topic in the submodules below.
//!
//! The harness drives a real `GBAEngine` through its public `step()` so the
//! DMA, CPU and PPU interactions are exercised exactly as in normal operation.
//! DMA control/address registers are written straight into the I/O area and we
//! observe the result through memory and the engine's own fields.
//!
//! FIXED IMPLEMENTATION BUGS (both in `src/dma/registers.rs`):
//!
//! 1. The DMAxCNT control-field tuples were written as `(len, start)`, e.g.
//!    `DMACNT_ENABLE = (1, 31)`. The `register!` macro passes each tuple into
//!    `get_field_bits(raw, (start, len))` and shifts by the first element, i.e.
//!    it treats the tuple as `(start, len)` like every other register. They are
//!    now `(start, len)`: `ENABLE (31, 1)`, `IRQ (30, 1)`, `START_TIMING (28, 2)`,
//!    `TRANSFER_TYPE (26, 1)`, `GP_DRQ (27, 1)`, `REPEAT (25, 1)`,
//!    `SAD_CTRL (23, 2)`, `DAD_CTRL (21, 2)`. Before this, `RegDmaCnt` read the
//!    enable bit (and the others) from the wrong position, so the engine never
//!    saw the enable bit go 0->1 and no channel ever ran.
//!
//! 2. `DMAX_DAD` was `0x0400_00BC`, but channel i's DAD register is at
//!    `0x0400_00B4 + 12*i` (SAD 0xB0, DAD 0xB4, CNT 0xB8). `0xBC` is 12 bytes
//!    past SAD instead of 4, so `get_dma_dad` read the wrong word and the
//!    destination latched to a bogus address (0 in these tests). It is now
//!    `0x0400_00B4`.

#[cfg(test)]
mod common;

#[cfg(test)]
mod immediate_tests;

#[cfg(test)]
mod priority_tests;

#[cfg(test)]
mod triggered_tests;
