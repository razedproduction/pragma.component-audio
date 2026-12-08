//! The foundation of the pragma audio component.
//!
//! **Status: M0, repository foundation.** This crate holds the component's error type; the
//! design of everything below is in `docs/architecture.md` and lands milestone by milestone
//! (`docs/roadmap.md`).
//!
//! What this crate will own (roadmap M1; the forked parts come from steam-audio-rust, reworked as
//! `docs/fork.md` describes):
//!
//! - **Math** (forked): vectors, matrices, quaternions, coordinate spaces, the FFT, array math,
//!   spherical harmonics and their rotations, sphere sampling, Steam Audio's random number
//!   generators — infallible on the hot path, validated at construction.
//! - **Ids and commands**: `EmitterId`, `VoiceId`, `BusId`, reserved when a command is recorded,
//!   and `AudioCommands`, the plain-data, `Send` list through which a game changes the sound
//!   world (DECISIONS.md #11).
//! - **The real-time exchange kit**: bounded lock-free queues of preallocated blocks between the
//!   game side and the mixer, deferred drop, parameter snapshots — the only way data crosses into
//!   the real-time thread, so that it never allocates, locks or waits (DECISIONS.md #12).
//! - **Settings, the clock and reports**: `AudioSettings`, the sample clock, `AudioReport` and
//!   the mixer's counters (underruns, budget overruns, quarantines, peak levels).
//! - **The physics contract** (`physics`): `PhysicsFrame`, `PhysicsCapabilities`,
//!   `ContactEvent`, `BodyState`, `AcousticMaterial`, media and atmosphere — the plain data
//!   through which a physics engine drives the sound — and `PhysicalSoundSettings`, the levels
//!   of each sound phenomenon resolved against what the physics provides; only a rigid-body
//!   base set is required (`docs/physics.md`, DECISIONS.md #33, #41).
//! - **The pull interface and clips**: `RenderSource`, the trait a device pulls blocks from
//!   (implemented by the mixer, so devices do not depend on it), and `Clip` / `ClipData`, decoded
//!   PCM the mixer plays whether or not the assets crate loaded it.
//! - **Spatial modes**: `SpatialMode` (3D, or 2D side view / top-down with an offset listener)
//!   and `Plane2D`, which lifts 2D positions into the audio space (DECISIONS.md #54).
//! - **The job executor**: `JobExecutor`, the interface through which the acoustics run their
//!   parallel work on the engine's `pragma_core` pool instead of threads of their own
//!   (DECISIONS.md #9).
//!
//! The crate re-exports the [`pragma_core`] it is built with.
#![forbid(unsafe_code)]

mod error;

pub use error::AudioError;

/// The `pragma_core` this crate is built with. Naming it through this re-export keeps the
/// versions equal across the workspace.
///
/// ```
/// use pragma_audio_core::pragma_core::base::Tick;
///
/// let tick = Tick::ZERO;
/// assert_eq!(tick, Tick::default());
/// ```
pub use pragma_core;
