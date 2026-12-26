//! Tests for the timer module (`GBATimer`) and its integration in `GBAEngine`.
//!
//! Register addresses and control bit positions are written directly from
//! GBATEK (rather than imported from `super::registers`) so the tests also
//! verify the register layout independently.

use super::GBATimer;
use crate::GBAEngine;
use crate::memory::GBAMemory;

// GBATEK timer I/O addresses for timer i (0-3).
const TIMER_RELOAD_BASE: u32 = 0x0400_0100;
const TIMER_CNT_BASE: u32 = 0x0400_0102;

// GBATEK control halfword bits (at 0x0400_0102 + 4*i).
const CNT_PRESCALER_1: u16 = 0;
const CNT_PRESCALER_64: u16 = 1;
const CNT_PRESCALER_256: u16 = 2;
const CNT_PRESCALER_1024: u16 = 3;
const CNT_ENABLE: u16 = 1 << 7;

fn memory() -> GBAMemory {
    GBAMemory::new(vec![0u8; 0x200])
}

fn engine() -> GBAEngine {
    GBAEngine::new(vec![0u8; 0x200], vec![])
}

fn reload_addr(idx: usize) -> u32 {
    TIMER_RELOAD_BASE + 4 * idx as u32
}

fn cnt_addr(idx: usize) -> u32 {
    TIMER_CNT_BASE + 4 * idx as u32
}

fn program_timer(mem: &mut GBAMemory, idx: usize, reload: u16, cnt: u16) {
    mem.write16(reload_addr(idx), reload);
    mem.write16(cnt_addr(idx), cnt);
}

// 1. Disabled: counter unchanged, returns 0.
#[test]
fn disabled_leaves_counter_unchanged_and_returns_zero() {
    let mut mem = memory();
    let mut timer = GBATimer::new(0);

    program_timer(&mut mem, 0, 0x1234, CNT_PRESCALER_1);
    assert_eq!(timer.step(&mut mem, 100), 0);
    assert_eq!(timer.counter, 0);

    // Also verify disabling a running timer preserves its counter.
    mem.write16(cnt_addr(0), CNT_ENABLE | CNT_PRESCALER_1);
    assert_eq!(timer.step(&mut mem, 0), 0);
    assert_eq!(timer.step(&mut mem, 5), 0);
    assert_eq!(timer.counter, 0x1239);

    mem.write16(cnt_addr(0), CNT_PRESCALER_1);
    assert_eq!(timer.step(&mut mem, 50), 0);
    assert_eq!(timer.counter, 0x1239);
}

// 2. Enable call: counter equals reload, returns 0, does not count its cycles.
#[test]
fn enable_call_loads_reload_returns_zero_and_discards_cycles() {
    let mut mem = memory();
    let mut timer = GBATimer::new(0);

    program_timer(&mut mem, 0, 0x1234, CNT_ENABLE | CNT_PRESCALER_1);
    assert_eq!(timer.step(&mut mem, 500), 0);
    assert_eq!(timer.counter, 0x1234);

    // Confirm the 500 cycles passed on the enable call were not carried over.
    assert_eq!(timer.step(&mut mem, 1), 0);
    assert_eq!(timer.counter, 0x1235);
}

// 3. Prescaler 1, reload 0: 10 cycles give counter 10.
#[test]
fn prescaler_1_reload_0_counts_10_cycles() {
    let mut mem = memory();
    let mut timer = GBATimer::new(0);

    program_timer(&mut mem, 0, 0, CNT_ENABLE | CNT_PRESCALER_1);
    assert_eq!(timer.step(&mut mem, 0), 0);

    assert_eq!(timer.step(&mut mem, 10), 0);
    assert_eq!(timer.counter, 10);
}

// 4. Reload 0xFFFE: 2 cycles give 1 overflow, counter 0xFFFE.
#[test]
fn reload_fffe_2_cycles_overflows_once() {
    let mut mem = memory();
    let mut timer = GBATimer::new(0);

    program_timer(&mut mem, 0, 0xFFFE, CNT_ENABLE | CNT_PRESCALER_1);
    assert_eq!(timer.step(&mut mem, 0), 0);

    assert_eq!(timer.step(&mut mem, 2), 1);
    assert_eq!(timer.counter, 0xFFFE);
}

// 5. Reload 0xFFFE: 7 cycles give 3 overflows, counter 0xFFFF.
#[test]
fn reload_fffe_7_cycles_overflows_three_times() {
    let mut mem = memory();
    let mut timer = GBATimer::new(0);

    program_timer(&mut mem, 0, 0xFFFE, CNT_ENABLE | CNT_PRESCALER_1);
    assert_eq!(timer.step(&mut mem, 0), 0);

    assert_eq!(timer.step(&mut mem, 7), 3);
    assert_eq!(timer.counter, 0xFFFF);
}

// 6. Prescaler 64: 50 cycles don't tick, 30 more tick once, and the leftover carries on.
#[test]
fn prescaler_64_carries_leftover_cycles() {
    let mut mem = memory();
    let mut timer = GBATimer::new(0);

    program_timer(&mut mem, 0, 0, CNT_ENABLE | CNT_PRESCALER_64);
    assert_eq!(timer.step(&mut mem, 0), 0);

    assert_eq!(timer.step(&mut mem, 50), 0);
    assert_eq!(timer.counter, 0);

    // 50 + 30 = 80 cycles -> 1 tick (64), 16 leftover cycles.
    assert_eq!(timer.step(&mut mem, 30), 0);
    assert_eq!(timer.counter, 1);

    // 16 + 47 = 63 cycles -> still not enough for the second tick.
    assert_eq!(timer.step(&mut mem, 47), 0);
    assert_eq!(timer.counter, 1);

    // 63 + 1 = 64 cycles -> second tick.
    assert_eq!(timer.step(&mut mem, 1), 0);
    assert_eq!(timer.counter, 2);
}

// 7. Prescalers 64, 256, 1024: tick exactly at the divider, not one cycle earlier.
#[test]
fn prescalers_tick_at_exact_divider() {
    let cases = [
        (CNT_PRESCALER_64, 64u32),
        (CNT_PRESCALER_256, 256u32),
        (CNT_PRESCALER_1024, 1024u32),
    ];

    for (prescaler, divider) in cases {
        let mut mem = memory();
        let mut timer = GBATimer::new(0);

        program_timer(&mut mem, 0, 0, CNT_ENABLE | prescaler);
        assert_eq!(timer.step(&mut mem, 0), 0);

        assert_eq!(
            timer.step(&mut mem, divider - 1),
            0,
            "prescaler divider {divider} must not tick at {}",
            divider - 1
        );
        assert_eq!(
            timer.counter,
            0,
            "prescaler divider {divider} counter must stay 0 at {}",
            divider - 1
        );

        assert_eq!(timer.step(&mut mem, 1), 0);
        assert_eq!(
            timer.counter, 1,
            "prescaler divider {divider} must tick at exactly {divider}"
        );
    }
}

// 8. Disable then re-enable: restarts from reload, old leftover cycles discarded.
#[test]
fn disable_then_reenable_restarts_from_reload_and_discards_leftover() {
    let mut mem = memory();
    let mut timer = GBATimer::new(0);

    program_timer(&mut mem, 0, 0x0100, CNT_ENABLE | CNT_PRESCALER_64);
    assert_eq!(timer.step(&mut mem, 0), 0);

    // Advance by 1 tick plus 60 leftover cycles.
    assert_eq!(timer.step(&mut mem, 64 + 60), 0);
    assert_eq!(timer.counter, 0x0101);

    // Disable.
    mem.write16(cnt_addr(0), CNT_PRESCALER_64);
    assert_eq!(timer.step(&mut mem, 0), 0);

    // Re-enable with a new reload value.
    program_timer(&mut mem, 0, 0x0200, CNT_ENABLE | CNT_PRESCALER_64);
    assert_eq!(timer.step(&mut mem, 0), 0);
    assert_eq!(timer.counter, 0x0200);

    // If the 60 leftover cycles survived, 60 + 63 = 123 >= 64 would tick.
    assert_eq!(timer.step(&mut mem, 63), 0);
    assert_eq!(timer.counter, 0x0200);

    assert_eq!(timer.step(&mut mem, 1), 0);
    assert_eq!(timer.counter, 0x0201);
}

// 9. Reload changed while running: applies only at the next overflow.
#[test]
fn reload_change_while_running_applies_at_next_overflow() {
    let mut mem = memory();
    let mut timer = GBATimer::new(0);

    program_timer(&mut mem, 0, 0xFFFE, CNT_ENABLE | CNT_PRESCALER_1);
    assert_eq!(timer.step(&mut mem, 0), 0);
    assert_eq!(timer.counter, 0xFFFE);

    // Change reload while running.
    mem.write16(reload_addr(0), 0x1000);

    // First cycle advances from the live counter instead of adopting 0x1000.
    assert_eq!(timer.step(&mut mem, 1), 0);
    assert_eq!(timer.counter, 0xFFFF);

    // Second cycle overflows and loads the new reload value.
    assert_eq!(timer.step(&mut mem, 1), 1);
    assert_eq!(timer.counter, 0x1000);
}

// 10. Each of the 4 timers reads only its own registers.
#[test]
fn each_timer_reads_only_its_own_registers() {
    for i in 0..4usize {
        // Only timer i enabled; all other timers disabled with different reloads/prescalers.
        let mut mem = memory();
        for j in 0..4usize {
            if j == i {
                program_timer(
                    &mut mem,
                    j,
                    0x1000 + j as u16,
                    CNT_ENABLE | CNT_PRESCALER_1,
                );
            } else {
                program_timer(&mut mem, j, 0x9000 + j as u16, CNT_PRESCALER_1024);
            }
        }
        let mut timer = GBATimer::new(i);
        assert_eq!(timer.step(&mut mem, 0), 0);
        assert_eq!(timer.counter, 0x1000 + i as u16, "timer {i} reload");
        assert_eq!(timer.step(&mut mem, 3), 0);
        assert_eq!(timer.counter, 0x1003 + i as u16, "timer {i} prescaler");

        // Inverse: timer i disabled while all other timers are enabled.
        let mut mem = memory();
        for j in 0..4usize {
            if j == i {
                program_timer(&mut mem, j, 0x2000 + j as u16, CNT_PRESCALER_1);
            } else {
                program_timer(
                    &mut mem,
                    j,
                    0x8000 + j as u16,
                    CNT_ENABLE | CNT_PRESCALER_1,
                );
            }
        }
        let mut timer = GBATimer::new(i);
        assert_eq!(timer.step(&mut mem, 10), 0);
        assert_eq!(timer.counter, 0, "timer {i} must stay disabled");
    }
}

// 11. Reload 0xFFFF: every tick overflows.
#[test]
fn reload_ffff_overflows_every_tick() {
    let mut mem = memory();
    let mut timer = GBATimer::new(0);

    program_timer(&mut mem, 0, 0xFFFF, CNT_ENABLE | CNT_PRESCALER_1);
    assert_eq!(timer.step(&mut mem, 0), 0);
    assert_eq!(timer.counter, 0xFFFF);

    assert_eq!(timer.step(&mut mem, 1), 1);
    assert_eq!(timer.counter, 0xFFFF);

    assert_eq!(timer.step(&mut mem, 5), 5);
    assert_eq!(timer.counter, 0xFFFF);

    // With prescaler 64, only full 64-cycle ticks overflow.
    mem.write16(cnt_addr(0), CNT_ENABLE | CNT_PRESCALER_64);
    assert_eq!(timer.step(&mut mem, 63), 0);
    assert_eq!(timer.counter, 0xFFFF);
    assert_eq!(timer.step(&mut mem, 1), 1);
    assert_eq!(timer.counter, 0xFFFF);
}

// Engine integration test: enable a timer, run several engine.step() calls,
// and check the counter advanced.
#[test]
fn engine_step_advances_enabled_timer() {
    let mut e = engine();
    program_timer(&mut e.memory, 0, 0x0100, CNT_ENABLE | CNT_PRESCALER_1);

    // First step sees enable transition and loads the reload value without counting cycles.
    e.step();
    assert_eq!(e.timers[0].counter, 0x0100);

    // Subsequent steps advance the counter using the cycles produced by the engine.
    for _ in 0..10 {
        e.step();
    }
    assert!(
        e.timers[0].counter > 0x0100,
        "expected timer 0 counter to advance past 0x0100, got {:#06x}",
        e.timers[0].counter
    );
}
