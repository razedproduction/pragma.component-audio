//! Audio output devices for the pragma audio component.
//!
//! **Status: M0, repository foundation.** Planned (roadmap M2 null and offline devices, M6
//! operating-system backends; `docs/architecture.md` §9):
//!
//! - **The `AudioDevice` trait**: opens an output stream and calls the mixer's pull function
//!   from the device's real-time thread.
//! - **Backends**: WASAPI (shared mode, event-driven) on Windows, ALSA loaded at run time on Linux
//!   (no build-time system packages), the null device and the offline device (renders as fast as
//!   possible into memory, for tests and replays).
//! - **Recovery**: device loss, a changed default device or format, and a backend that fails to
//!   load are handled here: the stream is reopened with backoff and the game keeps running,
//!   falling back to the null device (DECISIONS.md #15, #17).
//!
//! The real-time output thread is the one thread the component owns (DECISIONS.md #9). This is
//! the only crate where `unsafe` will be allowed, for the operating-system interfaces, from M6
//! (DECISIONS.md #18); until then it is forbidden here as everywhere.
//!
//! ```
//! // Built on the audio core, whose version it shares (lockstep, DECISIONS.md #4).
//! use pragma_audio_device::pragma_audio_core::AudioError;
//! # let _ = std::marker::PhantomData::<AudioError>;
//! ```
#![forbid(unsafe_code)]

/// The audio core this crate is built on.
pub use pragma_audio_core;
