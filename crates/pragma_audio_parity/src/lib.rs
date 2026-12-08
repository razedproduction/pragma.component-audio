//! Test support for the pragma audio component.
//!
//! **Status: M0, repository foundation.** Forked from steam-audio-rust's `parity` crate in M1
//! (`docs/fork.md`): reading the golden `.npy` files produced by the Steam Audio C++ reference,
//! per-module `Tolerance`s (`EXACT`, `F32`, `peak_relative`), the `Lcg` that replays the
//! reference generators' inputs, and `assert_close` with a report of the worst sample.
//!
//! The golden data is the regression gate of the fork: every reworked module must stay within
//! the tolerance its upstream slice was verified with (DECISIONS.md #7). This crate is a dev
//! dependency only and is never published.
#![forbid(unsafe_code)]
