//! Optional GPU acceleration for the pragma audio component.
//!
//! **Status: M0, repository foundation.** Planned (roadmap M9, `docs/gpu.md`, DECISIONS.md
//! #55–#59):
//!
//! - **Workloads**: baking (reflections at probes, path visibility, probe generation), real-time
//!   reflections with energy-field accumulation, IR reconstruction and partitioning (M9a);
//!   long-tail convolution and occlusion at scale (M9b) — on `pragma_rhi` compute, with hardware
//!   ray queries where the adapter and the RHI support them.
//! - **Never on the critical path**: the output thread never touches or waits for the GPU;
//!   results arrive as background results or as blocks scheduled ahead of their sample time,
//!   with a CPU standby when late. Every workload keeps its CPU implementation as the oracle and
//!   the fallback.
//! - **A polite tenant**: time-sliced dispatches under the engine's per-frame `GpuBudget`, an own
//!   compute-only device by default, recovery from device loss.
//! - **Deterministic on one GPU**: fixed-point integer accumulation with ordered reductions and
//!   counter-based random numbers.
//!
//! ```
//! // Built on the acoustics crate and pragma_rhi (DECISIONS.md #2, #55).
//! use pragma_audio_gpu::pragma_rhi::RhiError;
//! use pragma_audio_gpu::pragma_audio_acoustics::pragma_audio_dsp::pragma_audio_core::AudioError;
//! # let _ = (std::marker::PhantomData::<RhiError>, std::marker::PhantomData::<AudioError>);
//! ```
#![forbid(unsafe_code)]

/// The acoustics crate whose workloads this crate accelerates (its CPU paths are the oracle).
pub use pragma_audio_acoustics;
/// The hardware interface the GPU work runs on.
pub use pragma_rhi;
