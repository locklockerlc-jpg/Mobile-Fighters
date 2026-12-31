//! Falcon Bench: a benchmark for the Falcon client, as one of its WebAssembly mods. It flies the same
//! way over the same places as Starling Bench, so that the two can be put side by side.

// The mod is only there for WebAssembly: elsewhere the tests alone use the rest.
#![cfg_attr(not(target_arch = "wasm32"), allow(dead_code))]

mod game;
#[path = "../../src/plan.rs"]
#[allow(dead_code)]
mod plan;
mod report;
mod run;
#[path = "../../src/stats.rs"]
#[allow(dead_code)]
mod stats;

pub const VERSION: &str = env!("CARGO_PKG_VERSION");

#[cfg(target_arch = "wasm32")]
mod bench;

#[cfg(test)]
mod tests {
    #[test]
    fn the_manifest_has_the_version() {
        let manifest = include_str!("../falcon.mod.json");
        assert!(manifest.contains(&format!("\"version\":\"{}\"", super::VERSION)));
    }
}
