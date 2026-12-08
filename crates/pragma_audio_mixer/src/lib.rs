//! The real-time mixer of the pragma audio component.
//!
//! **Status: M0, repository foundation.** Planned (roadmap M3, `docs/architecture.md` §5):
//!
//! - **The mixer**: `Mixer::render(&mut self, out)`, a pure function of the commands it has
//!   received and the block index, run on the real-time thread. It never allocates, locks, waits
//!   or lets a panic escape (DECISIONS.md #12, #15).
//! - **Voices**: real and virtual voices, priorities, stealing, sample-accurate start and stop,
//!   fades on every discontinuity, NaN and runaway-level guards per voice. Sources are clips,
//!   streams and, with the `synth` feature, synthesized physical sounds (`pragma_audio_synth`).
//! - **The per-voice chain** on the DSP crate: the propagation delay line (arrival time and
//!   Doppler from motion, DECISIONS.md #36), the direct effect, HRTF binaural or panning, the
//!   path effect, sends into the Ambisonic reflection mix.
//! - **Buses**: a fixed bus graph validated at creation, gain, EQ, ducking, reverb returns, a
//!   true-peak limiter on the master.
//! - **The quality ladder**: a CPU-budget governor that lowers the quality of the least audible
//!   voices first, with hysteresis, instead of letting the device underrun (DECISIONS.md #19).
//!
//! ```
//! // Built on the DSP crate and the audio core, whose versions it shares (DECISIONS.md #4).
//! use pragma_audio_mixer::pragma_audio_dsp::pragma_audio_core::AudioError;
//! # let _ = std::marker::PhantomData::<AudioError>;
//! ```
#![forbid(unsafe_code)]

/// The DSP crate this crate is built on.
pub use pragma_audio_dsp;
