//! Spatial audio DSP for the pragma audio component.
//!
//! **Status: M0, repository foundation.** Forked from steam-audio-rust in M2 (`docs/fork.md`,
//! `docs/architecture.md` §6):
//!
//! - **Buffers and primitives**: planar audio buffers, bands, IIR filters, delays, windows.
//! - **Models**: distance attenuation, air absorption, directivity and the deviation model as
//!   closed enums with sampled custom curves instead of `Arc<dyn Fn>` callbacks (DECISIONS.md #13).
//! - **HRTF**: the built-in CIPIC HRTF (committed data, no build script), Steam Audio's `.hrtf`
//!   and, with the `sofa` feature, SOFA files; nearest and bilinear interpolation.
//! - **Effects**: binaural, panning, virtual surround, Ambisonics encode / rotate / decode /
//!   binaural, overlap-add and overlap-save convolution, direct, path, gain, EQ, parametric and
//!   hybrid reverb.
//!
//! The contract of every effect: created with `try_new` from validated settings (sizes,
//! sampling rate, channel counts are checked once, there); processing a block afterwards
//! never allocates, never locks and cannot fail (DECISIONS.md #12, #15).
//!
//! ```
//! // Built on the audio core, whose version it shares (lockstep, DECISIONS.md #4).
//! use pragma_audio_dsp::pragma_audio_core::AudioError;
//! # let _ = std::marker::PhantomData::<AudioError>;
//! ```
#![forbid(unsafe_code)]

/// The audio core this crate is built on.
pub use pragma_audio_core;
