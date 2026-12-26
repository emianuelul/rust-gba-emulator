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
const CNT_COUNTUP: u16 = 1 << 2;
const CNT_IRQ: u16 = 1 << 6;
const CNT_ENABLE: u16 = 1 << 7;

const IF_ADDR: u32 = 0x0400_0202;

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
    assert_eq!(timer.step(&mut mem, 100, 0), 0);
    assert_eq!(timer.counter, 0);

    // Also verify disabling a running timer preserves its counter.
    mem.write16(cnt_addr(0), CNT_ENABLE | CNT_PRESCALER_1);
    assert_eq!(timer.step(&mut mem, 0, 0), 0);
    assert_eq!(timer.step(&mut mem, 5, 0), 0);
    assert_eq!(timer.counter, 0x1239);

    mem.write16(cnt_addr(0), CNT_PRESCALER_1);
    assert_eq!(timer.step(&mut mem, 50, 0), 0);
    assert_eq!(timer.counter, 0x1239);
}

// 2. Enable call: counter equals reload, returns 0, does not count its cycles.
#[test]
fn enable_call_loads_reload_returns_zero_and_discards_cycles() {
    let mut mem = memory();
    let mut timer = GBATimer::new(0);

    program_timer(&mut mem, 0, 0x1234, CNT_ENABLE | CNT_PRESCALER_1);
    assert_eq!(timer.step(&mut mem, 500, 0), 0);
    assert_eq!(timer.counter, 0x1234);

    // Confirm the 500 cycles passed on the enable call were not carried over.
    assert_eq!(timer.step(&mut mem, 1, 0), 0);
    assert_eq!(timer.counter, 0x1235);
}

// 3. Prescaler 1, reload 0: 10 cycles give counter 10.
#[test]
fn prescaler_1_reload_0_counts_10_cycles() {
    let mut mem = memory();
    let mut timer = GBATimer::new(0);

    program_timer(&mut mem, 0, 0, CNT_ENABLE | CNT_PRESCALER_1);
    assert_eq!(timer.step(&mut mem, 0, 0), 0);

    assert_eq!(timer.step(&mut mem, 10, 0), 0);
    assert_eq!(timer.counter, 10);
}

// 4. Reload 0xFFFE: 2 cycles give 1 overflow, counter 0xFFFE.
#[test]
fn reload_fffe_2_cycles_overflows_once() {
    let mut mem = memory();
    let mut timer = GBATimer::new(0);

    program_timer(&mut mem, 0, 0xFFFE, CNT_ENABLE | CNT_PRESCALER_1);
    assert_eq!(timer.step(&mut mem, 0, 0), 0);

    assert_eq!(timer.step(&mut mem, 2, 0), 1);
    assert_eq!(timer.counter, 0xFFFE);
}

// 5. Reload 0xFFFE: 7 cycles give 3 overflows, counter 0xFFFF.
#[test]
fn reload_fffe_7_cycles_overflows_three_times() {
    let mut mem = memory();
    let mut timer = GBATimer::new(0);

    program_timer(&mut mem, 0, 0xFFFE, CNT_ENABLE | CNT_PRESCALER_1);
    assert_eq!(timer.step(&mut mem, 0, 0), 0);

    assert_eq!(timer.step(&mut mem, 7, 0), 3);
    assert_eq!(timer.counter, 0xFFFF);
}

// 6. Prescaler 64: 50 cycles don't tick, 30 more tick once, and the leftover carries on.
#[test]
fn prescaler_64_carries_leftover_cycles() {
    let mut mem = memory();
    let mut timer = GBATimer::new(0);

    program_timer(&mut mem, 0, 0, CNT_ENABLE | CNT_PRESCALER_64);
    assert_eq!(timer.step(&mut mem, 0, 0), 0);

    assert_eq!(timer.step(&mut mem, 50, 0), 0);
    assert_eq!(timer.counter, 0);

    // 50 + 30 = 80 cycles -> 1 tick (64), 16 leftover cycles.
    assert_eq!(timer.step(&mut mem, 30, 0), 0);
    assert_eq!(timer.counter, 1);

    // 16 + 47 = 63 cycles -> still not enough for the second tick.
    assert_eq!(timer.step(&mut mem, 47, 0), 0);
    assert_eq!(timer.counter, 1);

    // 63 + 1 = 64 cycles -> second tick.
    assert_eq!(timer.step(&mut mem, 1, 0), 0);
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
        assert_eq!(timer.step(&mut mem, 0, 0), 0);

        assert_eq!(
            timer.step(&mut mem, divider - 1, 0),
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

        assert_eq!(timer.step(&mut mem, 1, 0), 0);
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
    assert_eq!(timer.step(&mut mem, 0, 0), 0);

    // Advance by 1 tick plus 60 leftover cycles.
    assert_eq!(timer.step(&mut mem, 64 + 60, 0), 0);
    assert_eq!(timer.counter, 0x0101);

    // Disable.
    mem.write16(cnt_addr(0), CNT_PRESCALER_64);
    assert_eq!(timer.step(&mut mem, 0, 0), 0);

    // Re-enable with a new reload value.
    program_timer(&mut mem, 0, 0x0200, CNT_ENABLE | CNT_PRESCALER_64);
    assert_eq!(timer.step(&mut mem, 0, 0), 0);
    assert_eq!(timer.counter, 0x0200);

    // If the 60 leftover cycles survived, 60 + 63 = 123 >= 64 would tick.
    assert_eq!(timer.step(&mut mem, 63, 0), 0);
    assert_eq!(timer.counter, 0x0200);

    assert_eq!(timer.step(&mut mem, 1, 0), 0);
    assert_eq!(timer.counter, 0x0201);
}

// 9. Reload changed while running: applies only at the next overflow.
#[test]
fn reload_change_while_running_applies_at_next_overflow() {
    let mut mem = memory();
    let mut timer = GBATimer::new(0);

    program_timer(&mut mem, 0, 0xFFFE, CNT_ENABLE | CNT_PRESCALER_1);
    assert_eq!(timer.step(&mut mem, 0, 0), 0);
    assert_eq!(timer.counter, 0xFFFE);

    // Change reload while running.
    mem.write16(reload_addr(0), 0x1000);

    // First cycle advances from the live counter instead of adopting 0x1000.
    assert_eq!(timer.step(&mut mem, 1, 0), 0);
    assert_eq!(timer.counter, 0xFFFF);

    // Second cycle overflows and loads the new reload value.
    assert_eq!(timer.step(&mut mem, 1, 0), 1);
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
        assert_eq!(timer.step(&mut mem, 0, 0), 0);
        assert_eq!(timer.counter, 0x1000 + i as u16, "timer {i} reload");
        assert_eq!(timer.step(&mut mem, 3, 0), 0);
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
        assert_eq!(timer.step(&mut mem, 10, 0), 0);
        assert_eq!(timer.counter, 0, "timer {i} must stay disabled");
    }
}

// 11. Reload 0xFFFF: every tick overflows.
#[test]
fn reload_ffff_overflows_every_tick() {
    let mut mem = memory();
    let mut timer = GBATimer::new(0);

    program_timer(&mut mem, 0, 0xFFFF, CNT_ENABLE | CNT_PRESCALER_1);
    assert_eq!(timer.step(&mut mem, 0, 0), 0);
    assert_eq!(timer.counter, 0xFFFF);

    assert_eq!(timer.step(&mut mem, 1, 0), 1);
    assert_eq!(timer.counter, 0xFFFF);

    assert_eq!(timer.step(&mut mem, 5, 0), 5);
    assert_eq!(timer.counter, 0xFFFF);

    // With prescaler 64, only full 64-cycle ticks overflow.
    mem.write16(cnt_addr(0), CNT_ENABLE | CNT_PRESCALER_64);
    assert_eq!(timer.step(&mut mem, 63, 0), 0);
    assert_eq!(timer.counter, 0xFFFF);
    assert_eq!(timer.step(&mut mem, 1, 0), 1);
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

// 0 -> 1 enable transition loads reload[i] into counter and publishes it immediately on the bus.
#[test]
fn enable_publishes_reload_immediately_to_bus() {
    let mut mem = memory();
    let mut timer = GBATimer::new(2);

    program_timer(&mut mem, 2, 0x3456, CNT_ENABLE | CNT_PRESCALER_1);
    assert_eq!(timer.step(&mut mem, 0, 0), 0);
    assert_eq!(mem.peek16(reload_addr(2)), 0x3456);
    assert_eq!(mem.get_timer_reload(2), 0x3456);
}

// Disabling a running timer leaves its reload[i] latch intact for later re-enable.
#[test]
fn disable_preserves_reload_latch() {
    let mut mem = memory();
    let mut timer = GBATimer::new(0);

    program_timer(&mut mem, 0, 0x2222, CNT_ENABLE | CNT_PRESCALER_1);
    assert_eq!(timer.step(&mut mem, 0, 0), 0);
    assert_eq!(timer.step(&mut mem, 5, 0), 0);

    mem.write16(cnt_addr(0), CNT_PRESCALER_1);
    assert_eq!(timer.step(&mut mem, 0, 0), 0);
    assert_eq!(mem.get_timer_reload(0), 0x2222);

    mem.write16(cnt_addr(0), CNT_ENABLE | CNT_PRESCALER_1);
    assert_eq!(timer.step(&mut mem, 0, 0), 0);
    assert_eq!(timer.counter, 0x2222);
    assert_eq!(mem.peek16(reload_addr(0)), 0x2222);
}

// Each timer raises its own IF bit (bits 3..=6) on overflow when IRQ enable is set.
#[test]
fn overflow_raises_correct_if_bit_when_irq_enabled() {
    for i in 0..4usize {
        let mut mem = memory();
        let mut timer = GBATimer::new(i);

        program_timer(&mut mem, i, 0xFFFF, CNT_ENABLE | CNT_IRQ | CNT_PRESCALER_1);
        assert_eq!(timer.step(&mut mem, 0, 0), 0);
        assert_eq!(timer.step(&mut mem, 1, 0), 1);
        assert_eq!(
            mem.peek16(IF_ADDR),
            1 << (3 + i),
            "timer {i} overflow should raise IF bit {}",
            3 + i
        );
    }
}

// Overflow with IRQ enable cleared leaves IF untouched.
#[test]
fn overflow_does_not_raise_if_bit_when_irq_disabled() {
    let mut mem = memory();
    let mut timer = GBATimer::new(1);

    program_timer(&mut mem, 1, 0xFFFF, CNT_ENABLE | CNT_PRESCALER_1);
    assert_eq!(timer.step(&mut mem, 0, 0), 0);
    assert_eq!(timer.step(&mut mem, 3, 0), 3);
    assert_eq!(mem.peek16(IF_ADDR), 0);
}

// Enabled timer with IRQ set does not raise IF when no overflow occurs.
#[test]
fn enabled_with_irq_without_overflow_leaves_if_clear() {
    let mut mem = memory();
    let mut timer = GBATimer::new(0);

    program_timer(&mut mem, 0, 0x1000, CNT_ENABLE | CNT_IRQ | CNT_PRESCALER_1);
    assert_eq!(timer.step(&mut mem, 0, 0), 0);
    assert_eq!(timer.step(&mut mem, 10, 0), 0);
    assert_eq!(mem.peek16(IF_ADDR), 0);
}

// Assumption (GBATEK): Timer 0 ignores count-up bit 2 and still ticks on its prescaler.
#[test]
fn timer0_countup_timing_ignored_and_ticks_on_prescaler() {
    let mut mem = memory();
    let mut timer = GBATimer::new(0);

    program_timer(&mut mem, 0, 0x0100, CNT_ENABLE | CNT_COUNTUP | CNT_PRESCALER_1);
    assert_eq!(timer.step(&mut mem, 0, 0), 0);
    assert_eq!(timer.step(&mut mem, 4, 0), 0);
    assert_eq!(timer.counter, 0x0104);
}

// GBATEK: count-up timing ignores prescaler and increments once per previous-timer overflow.
#[test]
fn countup_ignores_prescaler_and_cpu_cycles() {
    // High prescaler (1024) must not suppress count-up increments when clk < 1024.
    let mut mem = memory();
    let mut timer = GBATimer::new(1);
    program_timer(&mut mem, 1, 0x0010, CNT_ENABLE | CNT_COUNTUP | CNT_PRESCALER_1024);
    assert_eq!(timer.step(&mut mem, 0, 0), 0);
    assert_eq!(timer.step(&mut mem, 1, 1), 0);
    assert_eq!(timer.counter, 0x0011, "count-up must ignore prescaler 1024");

    // Multiple CPU cycles with prescaler 1 must not multiply `previous`.
    let mut mem = memory();
    let mut timer = GBATimer::new(1);
    program_timer(&mut mem, 1, 0x0010, CNT_ENABLE | CNT_COUNTUP | CNT_PRESCALER_1);
    assert_eq!(timer.step(&mut mem, 0, 0), 0);
    assert_eq!(timer.step(&mut mem, 5, 1), 0);
    assert_eq!(timer.counter, 0x0011, "count-up must apply `previous` once, not clk times");
}

// Multi-overflow count-up reloads on each wrap and publishes the final counter without clobbering reload.
#[test]
fn countup_multi_overflow_reloads_and_publishes_final_counter() {
    let mut mem = memory();
    let mut timer = GBATimer::new(1);

    program_timer(&mut mem, 1, 0xFFFC, CNT_ENABLE | CNT_COUNTUP | CNT_PRESCALER_1);
    assert_eq!(timer.step(&mut mem, 0, 0), 0);

    // 4 ticks per wrap from 0xFFFC: previous=10 -> 2 wraps (8 ticks) + remainder 2 -> 0xFFFE.
    assert_eq!(timer.step(&mut mem, 1, 10), 2);
    assert_eq!(timer.counter, 0xFFFE);
    assert_eq!(mem.peek16(reload_addr(1)), 0xFFFE);
    assert_eq!(mem.get_timer_reload(1), 0xFFFC);
}

// Chaining Timer 0 overflows into Timer 1 count-up advances and publishes Timer 1 accurately.
#[test]
fn countup_timer0_overflows_feed_timer1() {
    let mut mem = memory();
    let mut t0 = GBATimer::new(0);
    let mut t1 = GBATimer::new(1);

    program_timer(&mut mem, 0, 0xFFFE, CNT_ENABLE | CNT_PRESCALER_1);
    program_timer(&mut mem, 1, 0x0200, CNT_ENABLE | CNT_COUNTUP | CNT_PRESCALER_1);
    assert_eq!(t0.step(&mut mem, 0, 0), 0);
    assert_eq!(t1.step(&mut mem, 0, 0), 0);

    let ovf0 = t0.step(&mut mem, 4, 0);
    assert_eq!(ovf0, 2);
    assert_eq!(t1.step(&mut mem, 1, ovf0), 0);
    assert_eq!(t1.counter, 0x0202);
    assert_eq!(mem.peek16(reload_addr(1)), 0x0202);
}

// Count-up with previous == 0 leaves counter, bus value, and IF untouched even with IRQ enabled.
#[test]
fn countup_previous_zero_leaves_counter_unchanged() {
    let mut mem = memory();
    let mut timer = GBATimer::new(1);

    program_timer(&mut mem, 1, 0x1234, CNT_ENABLE | CNT_COUNTUP | CNT_IRQ | CNT_PRESCALER_1);
    assert_eq!(timer.step(&mut mem, 0, 0), 0);

    assert_eq!(timer.step(&mut mem, 100, 0), 0);
    assert_eq!(timer.counter, 0x1234);
    assert_eq!(mem.peek16(reload_addr(1)), 0x1234);
    assert_eq!(mem.peek16(IF_ADDR), 0);
}

// Count-up wrapping from 0xFFFF with previous == 4 reloads the new latch and adds the remaining 3 ticks.
#[test]
fn countup_wraps_from_ffff_with_previous_four() {
    let mut mem = memory();
    let mut timer = GBATimer::new(1);

    program_timer(&mut mem, 1, 0xFFFF, CNT_ENABLE | CNT_COUNTUP | CNT_PRESCALER_1);
    assert_eq!(timer.step(&mut mem, 0, 0), 0);
    assert_eq!(timer.counter, 0xFFFF);

    mem.write16(reload_addr(1), 0xFF00);

    assert_eq!(timer.step(&mut mem, 1, 4), 1);
    assert_eq!(timer.counter, 0xFF03);
    assert_eq!(mem.peek16(reload_addr(1)), 0xFF03);
    assert_eq!(mem.get_timer_reload(1), 0xFF00);
}

// Count-up with reload == 0xFFFF and non-zero previous (including u16::MAX) terminates with exact overflow count.
#[test]
fn countup_reload_ffff_with_nonzero_previous_terminates() {
    let mut mem = memory();
    let mut timer = GBATimer::new(1);

    program_timer(&mut mem, 1, 0xFFFF, CNT_ENABLE | CNT_COUNTUP | CNT_PRESCALER_1);
    assert_eq!(timer.step(&mut mem, 0, 0), 0);

    assert_eq!(timer.step(&mut mem, 0, 5), 5);
    assert_eq!(timer.counter, 0xFFFF);
    assert_eq!(mem.peek16(reload_addr(1)), 0xFFFF);

    assert_eq!(timer.step(&mut mem, 0, u16::MAX), u16::MAX);
    assert_eq!(timer.counter, 0xFFFF);
    assert_eq!(mem.peek16(reload_addr(1)), 0xFFFF);
}

// Out-of-range timer index panics on register lookup before reaching the IRQ match unreachable!() arm.
#[test]
#[should_panic]
fn out_of_range_timer_index_panics() {
    let mut mem = memory();
    let mut timer = GBATimer::new(4);
    timer.step(&mut mem, 0, 0);
}

// Four-timer cascade (t0 -> t1 -> t2 -> t3) propagates exact overflows, published counters, and Timer3 IRQ.
#[test]
fn four_timer_cascade_propagates_overflows_and_irq() {
    let mut mem = memory();
    let mut timers: [GBATimer; 4] = std::array::from_fn(GBATimer::new);

    program_timer(&mut mem, 0, 0xFFFE, CNT_ENABLE | CNT_PRESCALER_1);
    program_timer(&mut mem, 1, 0xFFFE, CNT_ENABLE | CNT_COUNTUP | CNT_PRESCALER_1);
    program_timer(&mut mem, 2, 0xFFFE, CNT_ENABLE | CNT_COUNTUP | CNT_PRESCALER_1);
    program_timer(&mut mem, 3, 0xFFFE, CNT_ENABLE | CNT_COUNTUP | CNT_IRQ | CNT_PRESCALER_1);

    let mut prev = 0u16;
    for t in &mut timers {
        prev = t.step(&mut mem, 0, prev);
    }
    assert_eq!(prev, 0);

    // clk=19: t0 wraps 9x (->0xFFFF), t1 wraps 4x (->0xFFFF), t2 wraps 2x (->0xFFFE), t3 wraps 1x (->0xFFFE).
    let mut prev = 0u16;
    for t in &mut timers {
        prev = t.step(&mut mem, 19, prev);
    }
    assert_eq!(prev, 1);
    assert_eq!(timers[0].counter, 0xFFFF);
    assert_eq!(timers[1].counter, 0xFFFF);
    assert_eq!(timers[2].counter, 0xFFFE);
    assert_eq!(timers[3].counter, 0xFFFE);
    for (i, t) in timers.iter().enumerate() {
        assert_eq!(mem.peek16(reload_addr(i)), t.counter, "timer {i} bus counter mismatch");
        assert_eq!(mem.get_timer_reload(i), 0xFFFE, "timer {i} reload latch clobbered");
    }
    assert_eq!(mem.peek16(IF_ADDR), 1 << 6, "Timer3 IF bit should be raised");

    // One more cycle wraps t0 and t1 once each without wrapping t2, so t3 stays at 0xFFFE.
    let mut prev = 0u16;
    for t in &mut timers {
        prev = t.step(&mut mem, 1, prev);
    }
    assert_eq!(prev, 0);
    assert_eq!(timers[0].counter, 0xFFFE);
    assert_eq!(timers[1].counter, 0xFFFE);
    assert_eq!(timers[2].counter, 0xFFFF);
    assert_eq!(timers[3].counter, 0xFFFE);
}

// Disabled middle timer in a 3-timer cascade breaks overflow propagation to Timer 2.
#[test]
fn three_timer_cascade_broken_when_middle_disabled() {
    let mut mem = memory();
    let mut t0 = GBATimer::new(0);
    let mut t1 = GBATimer::new(1);
    let mut t2 = GBATimer::new(2);

    program_timer(&mut mem, 0, 0xFFFE, CNT_ENABLE | CNT_PRESCALER_1);
    program_timer(&mut mem, 1, 0xFFFE, CNT_COUNTUP | CNT_PRESCALER_1);
    program_timer(&mut mem, 2, 0x0300, CNT_ENABLE | CNT_COUNTUP | CNT_PRESCALER_1);

    let ovf0 = t0.step(&mut mem, 0, 0);
    let ovf1 = t1.step(&mut mem, 0, ovf0);
    let _ = t2.step(&mut mem, 0, ovf1);

    let ovf0 = t0.step(&mut mem, 10, 0);
    assert_eq!(ovf0, 5);
    let ovf1 = t1.step(&mut mem, 10, ovf0);
    assert_eq!(ovf1, 0);
    let ovf2 = t2.step(&mut mem, 10, ovf1);
    assert_eq!(ovf2, 0);
    assert_eq!(t2.counter, 0x0300);
    assert_eq!(mem.peek16(reload_addr(2)), 0x0300);
}

// Four-timer cascade driven through GBAEngine::step() advances Timer 3 and publishes it on the bus.
#[test]
fn engine_step_drives_four_timer_cascade() {
    const MAX_STEPS: usize = 1_000;
    let mut e = engine();

    program_timer(&mut e.memory, 0, 0xFFFE, CNT_ENABLE | CNT_PRESCALER_1);
    program_timer(&mut e.memory, 1, 0xFFFE, CNT_ENABLE | CNT_COUNTUP | CNT_PRESCALER_1);
    program_timer(&mut e.memory, 2, 0xFFFE, CNT_ENABLE | CNT_COUNTUP | CNT_PRESCALER_1);
    program_timer(&mut e.memory, 3, 0x0000, CNT_ENABLE | CNT_COUNTUP | CNT_PRESCALER_1);

    // First step transitions all 4 timers 0 -> 1 and publishes their reloads.
    e.step();
    assert_eq!(e.timers[3].counter, 0x0000);

    let mut advanced = false;
    for _ in 0..MAX_STEPS {
        e.step();
        if e.timers[3].counter > 0 {
            advanced = true;
            break;
        }
    }
    assert!(advanced, "timer 3 did not advance within {MAX_STEPS} engine steps");
    assert_eq!(e.memory.peek16(reload_addr(3)), e.timers[3].counter);
}
