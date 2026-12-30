# pragma.component-audio roadmap

The component is built in milestones; each ends with a minor release (`0.x.0`) and everything
checked in CI. The forked Steam Audio code arrives in slices (`docs/fork.md` §5) inside the
milestones that need it, so the first sound plays before the propagation is forked.

| Milestone | Version | What |
|---|---|---|
| M0 | 0.0.1 | Foundation and design ✅ |
| M1 | 0.1.0 | Core: forked math, FFT, SH; exchange kit; `JobExecutor`; resampler |
| M2 | 0.2.0 | DSP: forked buffers, filters, models, SOFA, HRTF, every effect |
| M3 | 0.3.0 | First sound: mixer, voices, buses, `AudioEngine`, clips, null and offline devices |
| M4 | 0.4.0 | Geometry: scene, BVH, occlusion and transmission every tick; the 2D mode |
| M5 | 0.5.0 | Reflections, reverb, pathing, probes, baking |
| M6 | 0.6.0 | Physical sound: contact synthesis, propagation delay and Doppler, atmosphere, media |
| M6b | 0.6.x | Sound graphs: sounds built from DSP nodes with parameters |
| M7 | 0.7.0 | OS devices and recovery; streaming; FLAC and Vorbis |
| M8 | 0.8.0 | Bridges: pragma physics, pragma_ecs |
| M9 | 0.9.0 | GPU acceleration on `pragma_rhi`: baking, reflections, tail convolution |
| M10 | 0.10.0 | Hardening: soak, fuzzing, determinism suite, benches, semver |
| M11 | 1.0.0 | API review, publication |

## M0 — Foundation and design ✅

- [x] Workspace: eleven crates in six layers (`layers.toml`), facade features `acoustics`, `synth`,
      `sofa`, `assets`, `device`, `gpu`; edition 2024, toolchain 1.99.0, MSRV 1.88, the ecosystem's lints
- [x] `AudioError`; `pragma_core` 1.1 re-exported
- [x] Checks: `deny.toml`, `tools/audit_workspace.py`, CI on Windows and Linux (fmt, clippy, tests,
      docs, each facade feature, MSRV, cargo-deny, audit)
- [x] Design: architecture, the fork plan with the measured defects of steam-audio-rust, the
      decision log #1–#59 (consolidated before implementation), 2D games (#54), GPU acceleration
      (`docs/gpu.md`), this roadmap, the performance
      catalogue and budgets (`docs/performance.md`); Apache-2.0 + NOTICE
- [x] The physics coupling contract (`docs/physics.md`): what audio needs from the physics engine,
      the data and traits, the frame-graph order, synthesis, timing, media, failures

## M1 — Core (0.1.0)

- [ ] S1: `pragma_audio_parity`; `tools/fetch_test_data.py` with pinned SHA-256s
- [ ] S2–S4: math, geometry primitives, array math, FFT (`realfft`/`rustfft`), own `Complex32`,
      SH and rotations, sampling, RNGs — parity at upstream tolerances, no indexing, no panics
- [ ] S5: `JobExecutor` with the pragma_core implementation and a sequential one; the exchange kit
      (`CommandQueue`, `ParamExchange`, `IrExchange`, `Graveyard`, counters) on `crossbeam-queue`,
      `loom` models; the Speex resampler moved from the SOFA reader
- [ ] Ids (`EmitterId`, `VoiceId`, `BusId`, …), `CommandRecorder` with lock-free id reservation and
      a bounded, coalescing inbox (#49), `AudioSettings` with quality presets, `AudioLimits` with
      the memory pools (#50), the sample clock and `AudioClock` types (#42)
- [ ] The physics contract types (`PhysicsFrame`, `PhysicsCapabilities`, `ContactEvent`,
      `BodyState`, `AcousticMaterial`, `Atmosphere`, media, structural and fluid events) with
      validation; optional fields and sections as the capabilities say
- [ ] `PhysicalSoundSettings` and the level resolution (`docs/physics.md` §1.1) with the
      exhaustive table test over presets × capability sets

**Done when** the forked core passes its parity at upstream tolerances and the exchange kit
passes `loom`.

## M2 — DSP (0.2.0)

- [ ] S6–S7: buffers typed by shape, bands, IIR (denormal flush), delays, windows, speaker
      layouts; models as enums with sampled curves
- [ ] S8: SOFA reader with `SofaLimits`, checked casts, fuzz target in `fuzz/`
- [ ] S9: HRTF: immutable shared database, scratch in the effects, the committed built-in data
      with its SHA-256, `.hrtf` and SOFA loading, `.hrtf` fuzz target
- [ ] S10–S13: convolution, panning, binaural, virtual surround, Ambisonics, direct, gain, EQ,
      path effect, parametric and hybrid reverb; `try_new` + infallible `process`
- [ ] Benches of every effect per block

**Done when** every forked effect passes parity, allocates nothing in `process` (allocation test)
and has a bench.

## M3 — First sound (0.3.0)

- [ ] Mixer: block loop, voices (real / virtual, priorities, stealing, fades, sample-accurate
      start), the voice chain with direct effect and binaural / panning, buses with ducking,
      limiter, the per-voice guard and quarantine, `catch_unwind` second line
- [ ] One closed voice source interface for clips, streams and synthesized sounds, with room for sound
      graphs (#60)
- [ ] The governor and the quality ladder (voice steps)
- [ ] `AudioEngine`: the five frame-graph tasks (`audio.physics` with game-fed events until M6),
      authoritative state, mixer rebuild and swap, lifecycle and shutdown order (#51), `AudioReport`
      with memory per pool and the loudest events (#52), counters
- [ ] Scheduling on the sample clock with a fixed latency; target times in parameter frames;
      pause, per-bus pause, time scale (#42)
- [ ] HDR window (#44), instance limits and coalescing (#47), the shared Ambisonic bus (#45),
      silence skipping, dirty-only parameter frames, audibility from clip loudness
      (`docs/performance.md` O3–O6, O9–O12, O20–O21)
- [ ] Assets: `Clip` (`f32` or `compact_clips`), WAV (fuzzed), loading and resampling on the
      executor, loudness measured at load; prewarm of voice slots, FFT plans and HRTF (O39)
- [ ] Devices: the trait, the output-thread loop with FIFO and resampler, null and offline devices,
      the pull API; mixing rate and block size matched to the device (O15); presets incl. `Low` at
      24 kHz / 512 frames (O16–O17)
- [ ] Counting-allocator tests for `render` and the tasks; offline PCM hash on 1 and N workers;
      fault injection (NaN voices, full queues, slow pool)
- [ ] Example `examples/audio_sim`: headless engine loop, moving emitters, offline render to WAV

**Done when** a game can play HRTF-spatialized sounds with distance, air absorption and
directivity, deterministically offline, with zero allocations per tick and per block.

## M4 — Geometry (0.4.0)

- [ ] `AcousticRayTracer` (the forked `RayTracer`, batched, typed batches, deterministic ties);
      a scripted test implementation standing in for physics
- [ ] S14: scene, static and instanced meshes, materials, BVH with bounded depth and fixed
      traversal stacks, built on the executor and swapped at a fixed tick
- [ ] Geometry versions and changes (#39); dynamic bodies as instanced meshes from body states
- [ ] 2D (#54): `SpatialMode::TwoD` (side and top-down), the offset listener, in-plane distance,
      extrusion of 2D geometry, 2D occlusion in the plane (O44); tests: no panning jumps across the
      screen, extruded vs 3D-modelled scenes
- [ ] S15: direct simulator (raycast and volumetric occlusion, transmission) in `audio.direct`,
      ranked by audibility, `parallel_for`; amortized: importance-based rates, coherence skip,
      adaptive rays, coherent ray batches (#46, O23–O26); parallel BVH build (O33)
- [ ] Occlusion and transmission in the voice chain; `AudioDebug` occlusion rays

**Done when** a sound behind a wall is muffled through the wall's material, within the
per-tick budget, deterministic on 1 and N workers.

## M5 — Reflections, reverb, pathing, baking (0.5.0)

- [ ] S16–S17: energy fields, IRs, reconstructor, estimators, reflection simulator on
      `JobExecutor` with per-job RNG streams
- [ ] S21: the simulation rebuilt around the emitter table and snapshots (no `Arc<Mutex>`)
- [ ] The background job: scheduling, timeout and cancellation, quarantine, deterministic apply
- [ ] Mixer: the Ambisonic reflection mix (convolution mixer, decode), hybrid reverb by default
      (0.15 s convolution, #27), IR swap with crossfade, the reverb ladder
- [ ] Progressive reflections, job skipping and adaptive period, listener IR sharing, path cache,
      baked data first (#46, O28–O32)
- [ ] S18–S20: serialization (fuzzed readers), probes, baked reflections, baker, pathing, the path
      effect in the chain; `AudioBaker`
- [ ] `AudioDebug`: paths, probes, reflection rays

**Done when** rooms sound like their geometry and materials, hidden sources are heard around
corners, and a failing or late job is never audible as a glitch.

## M6 — Physical sound (0.6.0)

- [ ] Every phenomenon at every level of `docs/physics.md` §1.1, re-resolved when capabilities
      change at run time; contact level 1 (clips) works without the `synth` feature
- [ ] `audio.physics` task: `PhysicsFrame` in, validation, culling by energy, merging per pair,
      classification (impact / sliding / rolling), emitters on bodies, interpolated kinematics
- [ ] Sample-accurate event scheduling with a fixed latency (#35); discontinuity handling
- [ ] `pragma_audio_synth`: modal banks (analytic shape families; FEM modes from assets), Hertz
      impact pulses, friction and rolling excitation, recorded layers; fracture, joints, bubbles
- [ ] Contact voices in the mixer: own slots, up to two radiators on pooled transient emitters
      (#48), ladder steps (modes 32 → 16 → 8 → clip); vectorized modal banks, excitation tables
      (O13–O14); O(n) contact culling and pair merging (O19)
- [ ] The acoustic material table with class presets (#53); mechanical values from the passport where there is one (#61)
- [ ] N15 to N19: penetration, electricity, fire, rain and thunder, wet and icy steps (#62)
- [ ] The ladder with limits set by the developer, each step reported (#64)
- [ ] 2D physics through the contract (`docs/physics.md` §7): lifting, 2D shapes to modal families,
      reflections in a slab (O45)
- [ ] Propagation delay and Doppler for every spatial voice: taps per path, undelayed
      convolution send, read offsets for clips, tiered buffers (#36, #43, O1–O2); time scale (#42)
- [ ] Atmosphere: speed of sound, ISO 9613-1 air absorption (#37); media volumes, underwater
      listener, boundary losses (#38); wind noise
- [ ] Tests: analytic mode frequencies, energy scaling, onset timing ± 1 sample at any tick rate,
      Doppler within 0.5 %, 10 000 contacts per tick for 60 s with bounded task time

**Done when** a scripted physics scene (a box dropped on a metal plate, sliding down a wooden
ramp, rolling into water) sounds right with the base set alone and better with each optional
capability switched on at run time, and at full capabilities sounds as it moves — different for every mass, speed, material and
shape — with no recorded clip, deterministic on 1 and N workers.

## M6b — Sound graphs (0.6.x)

Design: architecture §5.6, DECISIONS #60. Needs the mixer (M3) and the synthesis of M6. M7 does not
wait for it.

- [ ] `SoundGraphDesc`: nodes, links, named parameters; checks with typed errors; limits in
      `AudioLimits`; a versioned data format, fuzzed
- [ ] The compiler into a flat list of steps with a fixed state size and an estimated cost
- [ ] The base nodes: oscillators, noise, clip player, envelopes, filters, gain and mix, math, seeded
      random choice, triggers, delay, and the excitations and modal banks of M6
- [ ] Graph voices in the mixer: own slots, ramped parameters, sample-accurate triggers, virtual
      voices, ladder steps, the guard
- [ ] Tests: no allocation in a block, equal output on 1 and N workers and in replay, each node
      against a plain reference, hostile graphs, cost against the estimate
- [ ] Examples: an engine that follows its speed, and a weapon whose shots differ

**Done when** an engine sound follows its speed without steps or clicks, 32 graph voices stay within a
budget fixed by measurement, and a broken or too costly graph is an error at load, never a glitch.

## M7 — Devices, streaming, codecs (0.7.0)

- [ ] WASAPI backend (shared, event-driven, device-change notifications, MMCSS); ALSA loaded at
      run time; `pragma_audio_device` joins `unsafe_allowed` with a budget (#18)
- [ ] Recovery: null pacing, reopen with backoff, rate and layout changes; fault-injection tests
      with a scripted backend
- [ ] Streams: decode-ahead rings, seek, pre-roll, underflow handling
- [ ] FLAC (`claxon`), Ogg Vorbis (`lewton`), behind limits, fuzzed

**Done when** unplugging headphones, switching the default device or killing the sound server
never stops or crashes the game and the sound comes back by itself.

## M8 — Bridges (0.8.0)

- [ ] `pragma_audio_physics` (layer 6): the contract implemented for the pragma physics
      component — `AcousticRayTracer` over its colliders (live and snapshots, or the BVH mirror),
      `PhysicsFrame` from its events, the shared material table; the contract tests of
      `docs/physics.md` §6. Depends on the physics component existing (risk R9)
- [ ] Sound in a world that follows a server, and from recordings (#62). Test: a house falls on the server, the follower hears it
- [ ] `pragma_audio_ecs` (layer 6): `AudioEmitter`, `AudioListener`, `AudioGeometry` components,
      change-detected systems producing `AudioCommands`

## M9 — GPU acceleration (0.9.0)

Needs the `pragma_rhi` additions of `docs/gpu.md` §8 (A1–A8), each landed upstream first (#59).

- [ ] M9a: `pragma_audio_gpu`, the `audio.gpu` task and its own compute-only device; residency of
      the acoustic scene; compute BVH traversal and hardware ray queries; integer energy
      accumulation with ordered reductions; reconstruction and FFT partitioning; GPU baking (W1–W3)
- [ ] M9b: long-tail convolution with the tail rings and the standby parametric tail (W4);
      occlusion at scale (W5); the shared-device mode
- [ ] `GpuBudget` with timestamps, sliced dispatches, the GPU ladder, device-loss recovery (#58)
- [ ] The way to trace rays as a setting (DECISIONS #63): CPU, compute, hardware, `Auto`; rays, bounces and period open. Time and
      result of all three compared on the same scenes; hardware on a card with ray tracing cores
- [ ] Tests on lavapipe against the CPU oracle; stalled-GPU and device-loss injection;
      benches (rays per second, bake time, tail cost)

**Done when** a level bakes an order of magnitude faster, reflections update for more sources at
the same CPU cost, and pulling the GPU away mid-session (device loss, a stall) is not audible.

## M10 — Hardening (0.10.0)

- [ ] Soak test (10 min, 1 000 voices, contact storms, destruction, scene swaps, device flaps):
      zero underruns at target load
- [ ] Fuzzing of every parser and of command streams in CI (nightly job)
- [ ] Recording and replay; replay-based benchmarks
- [ ] Bench gate on PRs, `cargo semver-checks`, performance targets of architecture §12 fixed
- [ ] Profiling with `puffin`; block-timing ring

## M11 — 1.0 (1.0.0)

- [ ] API review, every public item documented with an example, MSRV and versioning policy
- [ ] Publication to crates.io (`publish = true`)

## After 1.0

Multiple listeners, GPU impact render-ahead, Opus/MP3, an event layer as a separate
component, hand-written SIMD after profiling (architecture §16).

## Out of scope

Authoring tools (an editor for sound graphs too) and sound banks, scripting of audio events, music sequencing, voice chat and
capture, plugin hosting (VST/CLAP), the C API of Steam Audio, Steam Audio's GPU backends
(DECISIONS #1, #29).

## Risks

| Risk | Mitigation |
|---|---|
| R1: the rework breaks numerical parity unnoticed | the goldens come with every slice (#7); bit-exactness measured and recorded per slice; a looser tolerance needs a deviation row |
| R2: forked code keeps hidden panics (indexing, arithmetic) | the ecosystem's deny lints on every forked file from its first commit; property tests and fuzzing; `catch_unwind` second line in unwind builds |
| R3: real-time violations creep in (an allocation, a lock) | counting-allocator tests armed inside `render`; no `Mutex` in crates the mixer depends on (audit check, M3); review checklist |
| R4: background reflections too slow on weak CPUs, competing with frame tasks on the shared pool | Background priority and pragma_core's background limit; budgets as settings; baked reflections; the reverb ladder |
| R5: device backends behave differently on real hardware than in CI | scripted fake backend for recovery logic; a manual test matrix (USB headset unplug, Bluetooth, HDMI) per release; null fallback always |
| R6: divergence from steam-audio-rust makes upstream fixes hard to take | upstream module structure kept (`docs/fork.md` §3), fork header per file, numerical fixes go upstream first (#6) |
| R7: the 5.3 MB built-in HRTF and ~13 MB of goldens inflate the repository | goldens per slice only, `.gitattributes` binary; the HRTF behind a feature; LFS if the repository passes 100 MB |
| R8: scope creep ("the audio engine could also do events/music/voice chat") | "Out of scope" + DECISIONS #1 |
| R9: the pragma physics component does not exist yet, or cannot provide query snapshots or sub-step contact times | the contract is audio-side traits and data (#40); everything up to M7 works with the forked BVH and game-fed events; the bridge's BVH mirror covers missing snapshots; `docs/physics.md` is written to be designed against |
| R10: synthesized sounds sound "synthetic" | recorded layers per material pair (#34); FEM modes from the physics pipeline; listening tests against recordings of the M6 scene |
| R11: the sound changes audibly when a solver is toggled during play | levels switch only for new sounds; the table test and the toggle fuzz of `docs/physics.md` §6; `AudioReport` says why |
| R12: an optimization leaves the sound wrong (a cached occlusion, a merged voice, a culled event) | every shortcut has a reset condition (`docs/performance.md`); A/B tests render the same session with all optimizations off and compare loudness per band and onset times within tolerance |
| R13: preallocation for the worst case costs too much memory on small devices | pools sized by `AudioLimits` per preset, reported per pool (#50); the budget in `docs/performance.md` §3 measured in M3/M5 |
| R14: audio GPU work hurts the renderer's frame or trips driver timeouts | own device, sliced dispatches under 1 ms, `GpuBudget` halved when GPU-bound, timestamps (#58); off by default |
| R15: the `pragma_rhi` additions (ray queries are an optional stage of its roadmap) arrive late | compute traversal needs only A2–A3 and A5–A6; hardware ray queries are optional (A1); the CPU path is complete without any of it |
