# The Steam Audio fork

Status: **plan** (M0). This document is the source of truth for bringing steam-audio-rust into
this workspace (DECISIONS #5–#8, #29–#30): what is taken, what is wrong with it for a real-time
game runtime, the rule each defect is fixed by, where each module lands, and the order of the
slices. Update the status column in §5 as each slice lands.

## 1. Source

| | |
|---|---|
| Repository | <https://github.com/razedproduction/steam-audio-rust> |
| Commit | `6677ffbc1d05253d544debfa517252df8a0ac375` (2026-11-10, after stage 8d) |
| License | Apache-2.0 (a derivative of Valve's Steam Audio, Apache-2.0); the SOFA reader also BSD-3-Clause (libmysofa) |
| State | Every stage of its porting plan up to the C API is ported and verified against golden data from the C++ reference: math, FFT, SH, DSP, HRTF and SOFA, convolution, panning, binaural, Ambisonics, direct sound, scene and BVH, direct simulator, energy fields, IRs, reconstructor, reverbs, reflection simulator, serialization, probes, baking, pathing |

**Taken:** `crates/steam-audio/src` (~20.2k lines without tests), `crates/sofa/src` (~3.5k),
`crates/parity`, the tests of both crates, `testdata/golden/*` except the `capi*` directories
(~13 MB), the generated built-in HRTF (DECISIONS #14).

**Not taken:** `crates/phonon-capi` (the C API, 805 `unsafe`), `core/` (the upstream C++ tree,
64 MB), `tools/golden` (the MSVC golden generators), `docs/PORTING_PLAN.md` (its tolerances and
risks are summarized per slice in §5; its deviations are inherited in `docs/deviations.md`).

**Test assets.** Some parity tests read upstream data that is too large to commit: the SOFA files
of `core/data/hrtf` (32 MB) and the meshes of `core/data/meshes` (25 MB). `tools/fetch_test_data.py`
(M1) downloads exactly the files the tests use from the pinned commit, checks their SHA-256 and
caches them; CI runs it before the tests. A test whose data is missing fails — it never skips.

## 2. What has to change, measured

Counted at the commit above in non-test code of `steam-audio` + `sofa`:

| # | Defect | Measured | Why it matters in a game runtime | Rule in the fork |
|---|---|---|---|---|
| F1 | `unsafe` | 805 in `phonon-capi`; 0 in `steam-audio` and `sofa` | The ecosystem forbids it outside a few platform crates | `phonon-capi` not forked (#29); `#![forbid(unsafe_code)]` in every forked crate |
| F2 | Panics as policy ("panics instead of UB", upstream DEVIATIONS) | 174 `assert!`, 10 `panic!`/`unreachable!`, 49 `expect`, 64 documented `# Panics`; ~1 230 indexing expressions | A shape mismatch or a bad setting kills the game, on the audio thread at worst | Preconditions become checks in `try_new` (typed errors); sizes are fixed at construction so processing is infallible; indexing becomes iterators, `chunks_exact`, `zip`, `get`; the ecosystem lints (`indexing_slicing`, `unwrap_used`, `expect_used`, `panic` = deny) apply to every forked file (#15) |
| F3 | Own threads | `ThreadPool::process` spawns `num_threads` scoped OS threads + an `mpsc` channel **on every call**; used by the simulation manager, the reflection simulator, baking and pathing | Tens of µs per spawn on every simulation; oversubscribes the cores of the engine's pool; violates "own no threads" | `JobExecutor` trait (`pragma_audio_core`) with the same contract (jobs in order, thread index, cancellation flag); implemented over `pragma_core` `scope`/`parallel_for`; a sequential executor for tests (#9) |
| F4 | Shared mutable sources | `SharedSimulationData = Arc<Mutex<SimulationData>>`; a simulation locks every committed source until it returns; poisoning ignored (`into_inner`) in 11 places; `TripleBuffer` built on `Mutex` | Any reader (the game, the mixer) can block behind a whole reflection simulation; a poisoned source silently continues with half-written state | SoA emitter table owned by the simulation, inputs by tick, outputs as snapshots; no `Mutex` on any path the output thread can reach (#10, #12) |
| F5 | `Arc<dyn Fn>` models | Distance attenuation, air absorption, directivity, deviation, ray visualization | Arbitrary code inside the simulation and the mixer: can allocate, lock, panic; indirect call + refcount per source per block | Closed enums with sampled curves (#13); ray visualization becomes recorded debug data (`AudioDebug`, M5) |
| F6 | HRTF database mutated during lookup | `HrtfDatabase::nearest_index(&mut self)`, `BinauralParams { hrtf: &mut HrtfDatabase }`; a different HRIR length "rebuilds the convolution (allocating)" inside `apply` | One 5 MB database per voice or serialized voices; an allocation on the audio thread when the HRTF is swapped | Lookup scratch moves into the effect; `HrtfDatabase` becomes immutable and shared (`Arc`) by all voices; an HRTF swap creates the new effects off the real-time thread and hands them over (#12) |
| F7 | Unbounded allocation | ~200 allocation sites (`vec!`, `Vec::new`, `collect`, `to_vec`) without `try_reserve`; the BVH traversal stack "spills to the heap"; sizes from files trusted | A big scene or a hostile file aborts the process; heap traffic on the per-tick path | `try_reserve` / `AudioLimits` at construction (#31); the BVH builder bounds depth, traversal uses a fixed stack; zero allocations per tick and per block, checked by a counting allocator (M3) |
| F8 | Build script | `build.rs` reads `../../core/src/core/cipic_124.inl` (in the 64 MB C++ tree), panics on failure | The fork does not carry `core/`; a build script is arbitrary code at every build | The generated `cipic_124.hrtf` is committed with its SHA-256, behind the `builtin-hrtf` feature (#14) |
| F9 | Unchecked integer casts | 150 `as` integer casts in `steam-audio`, 167 in `sofa` (118 in the HDF5 parser) | Silent truncation of sizes read from files | `try_from` in every parser and every size computation; `clippy::cast_possible_truncation` denied in `sofa` and the serialization readers (#16) |
| F10 | Untrusted input coverage | SOFA has limits and a fuzz target; the FlatBuffers readers (scenes, probes, baked data) and `.hrtf` do not | Baked data and HRTFs ship with games and mods | Limits + fuzz targets for every reader (#16) |
| F11 | Non-finite values | Positions, directions and gains are not checked; a NaN reaches BVH traversal and HRTF lookups | A NaN from game code turns into silence for everything, or a panic on an index computed from it | Checked once at the door (`AudioCommands` validation, #11); the mixer guards each voice's output (§ architecture 5.5) |
| F12 | Lints and docs | `clippy::all` as warnings, `unsafe_code` deny, no `missing_docs` | The ecosystem's quality bar | The workspace lints apply to every forked crate; public items documented as they are reworked |
| F13 | Per-call allocation in effects | Some effects allocate when a parameter changes shape (F6; the IR size in convolution) | Allocation on the audio thread | Shapes are fixed at `try_new`; a change of shape is a new effect created off the real-time thread (#12) |
| F14 | Denormals | IIR and reverb feedback states decay into subnormals | Up to 100× slower DSP on x86 when a sound fades out | Explicit flush of states below 1e-15 once per block (#12) |

What is **not** a defect and stays: the parity artefacts (`msvc_sort`, `CRand`, truncated `PI`,
the AVX arithmetic order, #30), the explicit `seed` of the reflection simulator (already free of
the clock), the per-module structure that mirrors upstream (it is what makes the goldens map 1:1).

## 3. Where each module lands

| steam-audio-rust | Crate | Notes |
|---|---|---|
| `math/*`, `geometry/{aabb,ray,sphere}`, `fft`, `array_math`, `sh/*` (with `google`), `sampling`, `random` | `pragma_audio_core` | `num_complex::Complex` replaced by an own `Complex32` (as the Horizon vendoring did); `geometry` here are math primitives only |
| `job_graph`, `thread_pool` | `pragma_audio_core::jobs` | Replaced by `JobExecutor` (F3) |
| `triple_buffer` | `pragma_audio_core::rt` | Replaced by the exchange kit (F4, #12) |
| `error` | per crate | Split into the typed errors of each crate, all converting into `AudioError` |
| `sofa/src/speex.rs`, `sofa/src/resample.rs` | `pragma_audio_core::resample` | Also the output-rate converter of the device crate (#20) |
| `sofa/src/*` (rest) | `pragma_audio_sofa` | F9, F10 |
| `audio_buffer`, `bands`, `iir`, `delay`, `window`, `speaker_layout` | `pragma_audio_dsp` | |
| `air_absorption`, `distance_attenuation`, `directivity`, `deviation`, `propagation_medium` | `pragma_audio_dsp::models` | F5; the fixed speed of sound and air coefficients stay as defaults, the atmosphere and media of `docs/physics.md` §4.5 compute them (M6) |
| `hrtf/*` | `pragma_audio_dsp::hrtf` | F6, F8 |
| `effects/*` | `pragma_audio_dsp::effects` | F2, F6, F13, F14 |
| `scene/*` (BVH, meshes, instanced meshes, `msvc_sort`) | `pragma_audio_acoustics::scene` | F7 (bounded depth); the `RayTracer` trait becomes `AcousticRayTracer`, implemented by the BVH and by the physics bridge (`docs/physics.md` §2.2) |
| `simulation/*` (direct, reflection, energy field, IR, reconstructor, estimators, baked reflection, manager, data) | `pragma_audio_acoustics::simulation` | F3, F4: `SimulationManager` is rebuilt around the emitter table |
| `probes/*`, `pathing/*`, `baking/*` | `pragma_audio_acoustics::{probes, pathing, baking}` | F3 |
| `serialization` | `pragma_audio_acoustics::serialization` | F9, F10 |
| `crates/parity` | `pragma_audio_parity` | Unchanged API |

## 4. How a slice is done

1. Copy the upstream files of the slice and their tests and goldens; add a header line
   `// Forked from steam-audio-rust 6677ffb: crates/steam-audio/src/<path>`.
2. Make the tests pass unchanged against the copied code (proves the copy).
3. Rework to the rules of §2 — errors, no indexing, ownership, no threads, no locks, no
   callbacks, limits — keeping upstream's arithmetic order.
4. The slice's parity tests must pass at the tolerance in §5. Measure bit-exactness (switch the
   tolerances to `EXACT` temporarily) and record the result; a lost bit-exactness needs a reason.
5. Add what the fork adds: tests for every new error path, property tests for the invariants a
   removed `assert!` used to guard, a fuzz target for a parser, an allocation test for a
   processing path, a benchmark for a hot path, rustdoc with an example for public items.
6. Record behaviour changes in `docs/deviations.md`; tick the slice in §5.

A slice is one PR. The forked code must pass every workspace check from its first commit on
`main`; step 2 lives only inside the PR.

## 5. Slices and status

| # | Slice | Upstream modules | Target crate | Parity tolerance (as upstream) | Milestone | Status |
|---|---|---|---|---|---|---|
| S1 | Parity support | `crates/parity` | `pragma_audio_parity` | — | M1 | ☐ |
| S2 | Math, geometry primitives | `math/*`, `geometry/*` | core | `F32`, bit-exact on Windows | M1 | ☐ |
| S3 | Array math, FFT, complex | `array_math`, `fft`; `Complex32` new (replaces `num-complex`) | core | `F32`; FFT `peak_relative(1e-5)` | M1 | ☐ |
| S4 | SH and rotations, sampling, random | `sh/*`, `sampling`, `random` | core | `F32`, bit-exact on Windows | M1 | ☐ |
| S5 | Job executor, exchange kit, resampler | `job_graph`, `thread_pool`, `triple_buffer`, `sofa::speex`, `sofa::resample` | core | resampler `F32`; the rest: new tests + loom | M1 | ☐ |
| S6 | Buffers and DSP primitives | `audio_buffer`, `bands`, `iir`, `delay`, `window`, `speaker_layout` | dsp | `F32`; filtering `peak_relative(1e-5)`; delay `EXACT` | M2 | ☐ |
| S7 | Models | `distance_attenuation`, `air_absorption`, `directivity`, `deviation`, `propagation_medium` | dsp | `F32` | M2 | ☐ |
| S8 | SOFA reader | `crates/sofa` | sofa | `EXACT` blobs, `F32` coordinates | M2 | ☐ |
| S9 | HRTF | `hrtf/*`, built-in data | dsp | `EXACT`/`F32`; bilinear weights abs `2e-5`, SOFA weights abs `1e-4` | M2 | ☐ |
| S10 | Convolution | `effects/overlap_add`, `effects/overlap_save` | dsp | `peak_relative(1e-5)` | M2 | ☐ |
| S11 | Spatialization effects | `panning`, `binaural`, `virtual_surround`, `ambisonics_*` | dsp | `F32` / `peak_relative(1e-5)` | M2 | ☐ |
| S12 | Direct, gain, EQ, path effects | `direct`, `gain`, `eq`, `path_effect` | dsp | `F32` / `peak_relative(1e-5)` | M2 | ☐ |
| S13 | Reverbs | `reverb`, `hybrid_reverb`, `delay_effect` | dsp | `peak_relative(1e-5)` | M2 | ☐ |
| S14 | Scene and BVH | `scene/*` | acoustics | `EXACT` structure, `F32` distances | M4 | ☐ |
| S15 | Direct simulator | `simulation/direct` | acoustics | `F32` | M4 | ☐ |
| S16 | Energy fields, IRs, reconstructor, estimators | `simulation/{energy_field, impulse_response, reconstructor, reverb_estimator, hybrid_reverb_estimator}` | acoustics | `peak_relative(1e-5)` | M5 | ☐ |
| S17 | Reflection simulator | `simulation/reflection` | acoustics | `peak_relative(1e-5)`, one worker, reseeded | M5 | ☐ |
| S18 | Serialization | `serialization` | acoustics | `EXACT` bytes | M5 | ☐ |
| S19 | Probes, baked reflections, baker | `probes/*`, `simulation/baked_reflection`, `baking/*` | acoustics | bytes on Windows, layers elsewhere | M5 | ☐ |
| S20 | Pathing | `pathing/*`, the pathing parts of `simulation/*` | acoustics | `EXACT` graphs, `F32` outputs | M5 | ☐ |
| S21 | Simulation manager | `simulation/{manager, data}` | acoustics | `F32` outputs, rebuilt around the emitter table (F4) | M5 | ☐ |
