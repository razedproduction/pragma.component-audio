//! Sound propagation for the pragma audio component.
//!
//! **Status: M0, repository foundation.** Forked from steam-audio-rust in M4–M5
//! (`docs/fork.md`, `docs/architecture.md` §7):
//!
//! - **Geometry**: `AcousticRayTracer`, the trait every propagation query goes through, with
//!   two implementations — the physics world's colliders through a bridge (`docs/physics.md`
//!   §2.2, DECISIONS.md #33) and the forked BVH (bounded depth, fixed traversal stacks) over
//!   static and instanced meshes handed in by the game, built off the frame and swapped in at a
//!   tick fixed in advance.
//! - **2D**: extrusion of 2D geometry into prisms with floor and ceiling materials, and occlusion
//!   cast in the plane (DECISIONS.md #54).
//! - **The medium**: speed of sound and ISO 9613-1 air absorption from the atmosphere, media
//!   volumes such as water (DECISIONS.md #37, #38).
//! - **Direct simulation**: occlusion (raycast and volumetric) and transmission, every tick, for
//!   the audible emitters, as a `parallel_for` on the engine's pool.
//! - **Reflections and pathing**: the reflection simulator, energy fields, impulse responses,
//!   the reconstructor, parametric and hybrid reverb estimation, probes, path finding and the
//!   path simulator, as budgeted background jobs; results reach the mixer as snapshots.
//! - **Baking**: probe generation, baked reflections and paths, saved in Steam Audio's
//!   FlatBuffers format, with readers hardened against hostile files.
//!
//! Every parallel job runs through `JobExecutor` on the engine's `pragma_core` pool: the
//! component owns no simulation threads (DECISIONS.md #9). Emitters are rows of a table owned
//! by the simulation, not `Arc<Mutex<_>>`s shared with the game (DECISIONS.md #10).
//!
//! ```
//! // Built on the DSP crate and the audio core, whose versions it shares (DECISIONS.md #4).
//! use pragma_audio_acoustics::pragma_audio_dsp::pragma_audio_core::AudioError;
//! # let _ = std::marker::PhantomData::<AudioError>;
//! ```
#![forbid(unsafe_code)]

/// The DSP crate this crate is built on (its effects estimate and reconstruct reverbs).
pub use pragma_audio_dsp;
