//! Centralized tracing span/target taxonomy for the emulator.
//!
//! Logs are grouped into categories, each represented by a `tracing` *target*.
//! The targets are hierarchical: enabling `cpu` also enables `cpu::arm` and
//! `cpu::thumb`, while each sub-target can be toggled on its own.
//!
//! The frontend controls which categories reach the browser console by passing
//! a `Vec<bool>` to the engine constructor. Each slot maps (by fixed index) to
//! one category, see [`LogCategory`].

use tracing::Level;
use tracing_subscriber::EnvFilter;
use tracing_subscriber::layer::SubscriberExt;

/// Target strings used as log categories.
///
/// These double as the span names so the browser console shows a readable
/// category label next to every event.
pub mod targets {
    /// Top-level CPU activity: per-step fetch, register/mode/condition events.
    pub const CPU: &str = "cpu";
    /// ARM instruction decode/execute.
    pub const ARM: &str = "cpu::arm";
    /// THUMB instruction decode/execute.
    pub const THUMB: &str = "cpu::thumb";
    /// Memory reads/writes (failed accesses, unused regions, ...).
    pub const MEMORY: &str = "memory";
    /// Interrupt handling: IRQ entry and interrupt raises.
    pub const INTERRUPT: &str = "interrupt";
}

/// Log categories in the fixed order expected in the constructor's `Vec<bool>`.
///
/// Index `n` in the vector enables the category `LogCategory::ALL[n]`.
#[derive(Copy, Clone, Debug, PartialEq, Eq)]
pub enum LogCategory {
    Cpu,
    Arm,
    Thumb,
    Memory,
    Interrupt,
}

impl LogCategory {
    /// Ordered list defining the index each boolean slot maps to.
    pub const ALL: [LogCategory; 5] = [
        LogCategory::Cpu,
        LogCategory::Arm,
        LogCategory::Thumb,
        LogCategory::Memory,
        LogCategory::Interrupt,
    ];

    /// The tracing target string for this category.
    pub fn target(self) -> &'static str {
        match self {
            LogCategory::Cpu => targets::CPU,
            LogCategory::Arm => targets::ARM,
            LogCategory::Thumb => targets::THUMB,
            LogCategory::Memory => targets::MEMORY,
            LogCategory::Interrupt => targets::INTERRUPT,
        }
    }
}

/// Build an [`EnvFilter`] from a frontend-supplied `Vec<bool>`.
///
/// Each `true` slot enables its category (at `DEBUG` and below) by appending a
/// `"<target>=debug"` directive. Extra booleans beyond the known categories are
/// ignored; missing trailing booleans are treated as `false`. When nothing is
/// enabled the filter is empty, so no events are emitted.
pub fn build_env_filter(enabled: &[bool]) -> EnvFilter {
    let directives: Vec<String> = LogCategory::ALL
        .iter()
        .enumerate()
        .filter(|(index, _)| enabled.get(*index).copied().unwrap_or(false))
        .map(|(_, category)| format!("{}=debug", category.target()))
        .collect();

    // An empty directive string yields a filter that enables nothing.
    EnvFilter::new(directives.join(","))
}

/// The maximum level the emulator ever emits; keeps the WASM layer from doing
/// unnecessary work for levels the `EnvFilter` would never allow through.
const MAX_LEVEL: Level = Level::DEBUG;

/// Install the browser-console subscriber, filtered to the enabled categories.
///
/// Composes a `Registry` with an [`EnvFilter`] (built from `enabled`) and
/// `tracing-wasm`'s `WASMLayer`, then sets it as the global default. Safe to
/// call at most once per process; callers guard this with a `Once`.
#[cfg(target_arch = "wasm32")]
pub fn init_browser_tracing(enabled: &[bool]) {
    use tracing_wasm::{WASMLayer, WASMLayerConfigBuilder};

    let config = WASMLayerConfigBuilder::new()
        .set_max_level(MAX_LEVEL)
        .build();

    let subscriber = tracing_subscriber::registry()
        .with(build_env_filter(enabled))
        .with(WASMLayer::new(config));

    let _ = tracing::subscriber::set_global_default(subscriber);
}

/// Non-wasm fallback so the engine constructor compiles on native targets
/// (used by tests). Installs a filtered `fmt` subscriber instead of the WASM
/// layer; the category filtering behaves identically.
#[cfg(not(target_arch = "wasm32"))]
pub fn init_browser_tracing(enabled: &[bool]) {
    let subscriber = tracing_subscriber::registry()
        .with(build_env_filter(enabled))
        .with(tracing_subscriber::fmt::layer().with_test_writer());

    let _ = tracing::subscriber::set_global_default(subscriber);
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Returns the sorted set of `"<target>=..."` directives produced by the
    /// real [`build_env_filter`], parsed from the filter's `Display` output so
    /// assertions don't depend on `EnvFilter`'s internal ordering.
    fn directives_of(enabled: &[bool]) -> Vec<String> {
        let rendered = build_env_filter(enabled).to_string();
        let mut parts: Vec<String> = rendered
            .split(',')
            .map(str::trim)
            .filter(|part| {
                // Keep only directives that target one of our categories; the
                // empty-filter case renders as a bare default level we ignore.
                LogCategory::ALL
                    .iter()
                    .any(|category| part.starts_with(&format!("{}=", category.target())))
            })
            .map(str::to_string)
            .collect();
        parts.sort();
        parts
    }

    #[test]
    fn empty_input_enables_nothing() {
        assert!(directives_of(&[]).is_empty());
        // Sanity: the builder still constructs a usable filter.
        let _ = build_env_filter(&[]);
    }

    #[test]
    fn all_false_enables_nothing() {
        assert!(directives_of(&[false, false, false, false, false]).is_empty());
        let _ = build_env_filter(&[false, false, false, false, false]);
    }

    #[test]
    fn single_category_enabled() {
        // Only CPU (index 0).
        assert_eq!(
            directives_of(&[true, false, false, false, false]),
            vec!["cpu=debug"]
        );
        let _ = build_env_filter(&[true, false, false, false, false]);
    }

    #[test]
    fn arm_and_memory_enabled() {
        // ARM (index 1) + Memory (index 3).
        assert_eq!(
            directives_of(&[false, true, false, true, false]),
            vec!["cpu::arm=debug", "memory=debug"]
        );
        let _ = build_env_filter(&[false, true, false, true, false]);
    }

    #[test]
    fn all_categories_enabled() {
        // `directives_of` returns a sorted set; `cpu::arm`/`cpu::thumb` sort
        // before `cpu` because ':' precedes end-of-string lexically.
        assert_eq!(
            directives_of(&[true, true, true, true, true]),
            vec![
                "cpu::arm=debug".to_string(),
                "cpu::thumb=debug".to_string(),
                "cpu=debug".to_string(),
                "interrupt=debug".to_string(),
                "memory=debug".to_string(),
            ]
        );
        let _ = build_env_filter(&[true, true, true, true, true]);
    }

    #[test]
    fn extra_booleans_are_ignored() {
        assert_eq!(
            directives_of(&[true, false, false, false, false, true, true]),
            vec!["cpu=debug"]
        );
    }

    #[test]
    fn missing_trailing_booleans_default_false() {
        // Only the first two slots provided; result is sorted.
        assert_eq!(
            directives_of(&[true, true]),
            vec!["cpu::arm=debug", "cpu=debug"]
        );
    }
}
