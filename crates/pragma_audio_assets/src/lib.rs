//! Sound assets for the pragma audio component.
//!
//! **Status: M0, repository foundation.** Planned (roadmap M3 clips and WAV, M7 streaming and
//! compressed codecs; `docs/architecture.md` §8):
//!
//! - **Clips**: decoded PCM shared between voices, loaded on the engine's executor; a clip that
//!   fails to load plays as silence and is reported, never as an error in the tick.
//! - **Streaming**: long sounds (music, ambience) decoded ahead into a ring of preallocated
//!   blocks by background jobs; a late block is a local gap in one voice, not a device underrun.
//! - **Codecs**: WAV, FLAC, Ogg Vorbis, in pure Rust (DECISIONS.md #21), behind hard limits on
//!   sizes so a hostile file is an error, not an abort.
//! - **HRTFs**: the built-in one and SOFA files, loaded and validated off the frame.
//!
//! ```
//! // Built on the audio core, whose version it shares (lockstep, DECISIONS.md #4).
//! use pragma_audio_assets::pragma_audio_core::AudioError;
//! # let _ = std::marker::PhantomData::<AudioError>;
//! ```
#![forbid(unsafe_code)]

/// The audio core this crate is built on.
pub use pragma_audio_core;
