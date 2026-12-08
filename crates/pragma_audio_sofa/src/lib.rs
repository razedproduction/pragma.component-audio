//! A hardened pure-Rust reader for SOFA (AES69) HRTF files.
//!
//! **Status: M0, repository foundation.** Forked from steam-audio-rust's `sofa` crate in M2
//! (`docs/fork.md`): the HDF5 subset, the `SimpleFreeFieldHRIR` loader and check, coordinate
//! conversions, the k-d tree lookup and neighbourhoods — the part of libmysofa that Steam Audio
//! uses. Its Speex resampler moves to `pragma_audio_core`, where the output stage uses it too
//! (DECISIONS.md #20).
//!
//! A SOFA file is untrusted input. The reworked reader never panics, aborts or loops on it:
//! every size is bounded by `SofaLimits` before it is allocated, every integer conversion is
//! checked, and the parser is fuzzed in CI (DECISIONS.md #16).
//!
//! ```
//! // Built on the audio core, whose version it shares (lockstep, DECISIONS.md #4).
//! use pragma_audio_sofa::pragma_audio_core::AudioError;
//! # let _ = std::marker::PhantomData::<AudioError>;
//! ```
#![forbid(unsafe_code)]

/// The audio core this crate is built on.
pub use pragma_audio_core;
