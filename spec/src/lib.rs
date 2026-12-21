//! Colmena specs: reads Spec Kit specs, links `C-XX` criteria to tests and
//! computes each criterion's traffic light from test results.
//!
//! See `docs/specs/011-spec-traffic-light/spec.md`. Each module belongs to one
//! task and shares no types with the others: they exchange plain `String` ids
//! and test names, and only the `colmena-spec check` binary (T4) combines them.

/// T1: Spec Kit reader (C-53 to C-56).
pub mod reader;

/// T2: test scanner and criterion linker (C-57 to C-60).
pub mod links;

/// T3: test results (JUnit, libtest), merging and the traffic light (C-61 to C-64).
pub mod results;

// The skeleton declares the shared dependencies up front, so the parallel tasks
// never edit `Cargo.toml` or `Cargo.lock`. Remove these lines once the modules
// use them.
use quick_xml as _;
use regex as _;
