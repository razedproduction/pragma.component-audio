//! Physically based sound synthesis for the pragma audio component.
//!
//! **Status: M0, repository foundation.** Planned (roadmap M6, `docs/physics.md` §4,
//! DECISIONS.md #34):
//!
//! - **Modal models**: a body's vibration modes (frequency, damping, gain per surface point),
//!   from a shape asset computed by the physics pipeline, or from an analytic model of the
//!   collider's shape family (bar, plate, shell, box), size and material (density, Young's
//!   modulus, Poisson ratio, loss factor).
//! - **Excitations**: impact (a Hertz contact force pulse: harder and faster is shorter and
//!   brighter), sliding and scraping (noise shaped by surface roughness and slip speed, with
//!   stick-slip), rolling, fracture, joint creaks, bubbles (Minnaert resonance), wind.
//! - **Contact voices**: one per contact pair, radiating each body's modes from that body's
//!   emitter; loudness from the physical impact energy.
//!
//! Synthesis is levels 2–3 of the contact, structure and fluid phenomena: it runs only where the
//! developer asks for it and the physics provides its data (material mechanics, collider
//! shapes, modal assets); below that, the same events play recorded clips without this crate
//! (`docs/physics.md` §1.1, DECISIONS.md #41).
//!
//! Generators follow the DSP crate's effect contract: created with `try_new` (allocating
//! everything), processing a block afterwards never allocates, locks or fails; noise is seeded
//! from the contact, so a session renders the same on any number of workers (DECISIONS.md #22).
//!
//! ```
//! // Built on the DSP crate and the audio core, whose versions it shares (DECISIONS.md #4).
//! use pragma_audio_synth::pragma_audio_dsp::pragma_audio_core::AudioError;
//! # let _ = std::marker::PhantomData::<AudioError>;
//! ```
#![forbid(unsafe_code)]

/// The DSP crate this crate is built on.
pub use pragma_audio_dsp;
