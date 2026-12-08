//! A fast, fault-tolerant, physically based audio engine for game engines and frameworks built
//! on [`pragma_core`](https://docs.rs/pragma_core). Sound is computed from the physics world:
//! contacts synthesize sounds, colliders and materials shape propagation, motion makes Doppler
//! (`docs/physics.md`). HRTF rendering, occlusion, transmission, reflections and pathing come
//! from a reworked fork of
//! [steam-audio-rust](https://github.com/razedproduction/steam-audio-rust), the pure-Rust port of
//! Valve's Steam Audio.
//!
//! **Status: M0, repository foundation.** This crate will hold `AudioEngine`, the game-side
//! half that runs as tasks of the engine's frame graph, and re-exports the component's crates
//! behind features; `docs/architecture.md` in the repository describes the design and
//! `docs/roadmap.md` the order it lands in.
//!
//! | Feature | Default | Crate | Module |
//! |---|---|---|---|
//! | — | always | `pragma_audio_core`: math, ids, commands, errors, real-time exchange | [`core`] |
//! | — | always | `pragma_audio_dsp`: HRTF, effects, models | [`dsp`] |
//! | — | always | `pragma_audio_mixer`: voices, buses, the quality ladder | [`mixer`] |
//! | `acoustics` | ✅ | `pragma_audio_acoustics`: occlusion, reflections, pathing, baking | `acoustics` |
//! | `synth` | ✅ | `pragma_audio_synth`: physical sounds from contacts, fractures, fluids | `synth` |
//! | `gpu` | — | `pragma_audio_gpu`: baking, reflections, tail convolution on `pragma_rhi` | `gpu` |
//! | `sofa` | ✅ | `pragma_audio_sofa` through the DSP crate: SOFA HRTF files | — |
//! | `assets` | ✅ | `pragma_audio_assets`: clips, streaming, codecs | `assets` |
//! | `device` | ✅ | `pragma_audio_device`: WASAPI, ALSA, null and offline devices | `device` |
//!
//! ```
//! use pragma_audio::AudioError;
//!
//! let error = AudioError::OutOfMemory { what: "voice table" };
//! assert!(error.is_out_of_memory());
//! ```
#![forbid(unsafe_code)]

pub use pragma_audio_core as core;
pub use pragma_audio_core::{AudioError, pragma_core};
pub use pragma_audio_dsp as dsp;
pub use pragma_audio_mixer as mixer;

/// Sound propagation: geometry, occlusion, transmission, reflections, pathing, baking
/// (`pragma_audio_acoustics`).
#[cfg(feature = "acoustics")]
pub use pragma_audio_acoustics as acoustics;

/// Physically based synthesis: modal resonators, contact, structural and fluid sounds
/// (`pragma_audio_synth`).
#[cfg(feature = "synth")]
pub use pragma_audio_synth as synth;

/// GPU acceleration on `pragma_rhi` (`pragma_audio_gpu`).
#[cfg(feature = "gpu")]
pub use pragma_audio_gpu as gpu;

/// Sound assets: clips, streaming, codecs (`pragma_audio_assets`).
#[cfg(feature = "assets")]
pub use pragma_audio_assets as assets;

/// Output devices: WASAPI, ALSA, null and offline (`pragma_audio_device`).
#[cfg(feature = "device")]
pub use pragma_audio_device as device;
