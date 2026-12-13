//! Tests of Graphite's whole window, run through [`crate::app::workbench_harness::Workbench`].
//!
//! Each module covers one concern across every part of the workbench, so a change in one
//! component that breaks another shows up here. See `docs/en/contributing/workbench-tests.md`.

mod accessibility;
mod commands;
mod fuzz;
mod i18n;
mod keybindings;
mod layout;
mod performance;
mod regressions;
mod snapshots;
mod themes;
