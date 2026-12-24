# Architecture

Status: **design** (M0). Nothing below is implemented yet except the crate layout and
`AudioError`; each section names the milestone that implements it (`docs/roadmap.md`). The
reasons are in `DECISIONS.md`; the plan for the forked Steam Audio code is in `docs/fork.md`;
the contract with the physics engine is in `docs/physics.md`; GPU acceleration is in
`docs/gpu.md`; optimizations and budgets are in `docs/performance.md`.
API sketches are illustrative: names and signatures are settled in the milestone that implements
them and recorded there.

The goals, in order of priority when they conflict:

1. **Fault tolerance.** A missing sound, a hostile file, a failing simulation, an overloaded CPU,
   an unplugged headset degrade the sound; they never panic, abort, hang or silence the game.
   The output never carries a NaN, an infinity or a full-scale click.
2. **Real time.** The output thread never allocates, locks or waits (DECISIONS #12); work per
   block is bounded and degrades before it overruns (#19).
3. **Speed.** Steady-state ticks and blocks allocate nothing; simulation runs in parallel on the
   engine's pool; cost scales with what is audible, not with what exists (virtual voices,
   audibility-ranked simulation).
4. **Physical fidelity, scaled.** Sound is computed from the physics world (#33): contacts
   synthesize it, colliders and materials propagate it, motion delays and shifts it, media colour
   it — at the level of each phenomenon that the developer asks for and the enabled physics
   solvers support (#41, `docs/physics.md` §1.1). The
   acoustics and DSP compute what Steam Audio computes, proven by its C++ goldens (#7).
5. **The ecosystem's rules.** Pure Rust, no `unsafe` outside the device crate, no panics, typed
   errors, layered crates, determinism, every property checked in CI.

## 1. Place in the stack

```
engine / game              game loop, transforms, gameplay sounds, asset files
pragma_audio_physics       bridge: physics world → AcousticRayTracer + PhysicsFrame         (M8)
pragma_audio_ecs           optional bridge: ECS components → AudioCommands                 (M8)
pragma_audio               AudioEngine (frame-graph tasks) + facade                       <- this repository
  ├─ pragma_audio_mixer    voices, propagation delay, per-voice chain, buses, limiter, ladder
  ├─ pragma_audio_gpu      optional: baking, reflections, tail convolution on pragma_rhi     (M9)
  ├─ pragma_audio_synth    modal resonators; contact, structural, fluid sounds
  ├─ pragma_audio_acoustics AcousticRayTracer, BVH, direct / reflection / path simulation, media
  ├─ pragma_audio_dsp      buffers, filters, models, HRTF, effects                     (forked)
  ├─ pragma_audio_sofa     SOFA reader                                                 (forked)
  ├─ pragma_audio_assets   clips, streaming, codecs
  ├─ pragma_audio_device   WASAPI, ALSA, null, offline; the output thread
  └─ pragma_audio_core     math, FFT, SH (forked); ids, commands, RT exchange kit, JobExecutor
pragma_rhi (1.x)           GPU interface, used only by pragma_audio_gpu
pragma_core (1.x)          thread pool, frame graph, async tasks
                           (physics engine: a sibling component, reached only through the bridge, #40)
```

## 2. Crates and layers

| Layer | Crate | Contents |
|---|---|---|
| 0 | `pragma_audio_core` | forked math (vectors, quaternions, coordinate spaces, FFT, array math, SH, sampling, RNGs), the Speex resampler, `AudioError`, ids, `AudioCommands`, `AudioSettings`, `AudioLimits`, the sample clock, reports, the real-time exchange kit (`rt`: queues, graveyard, stream rings), `JobExecutor`, `RenderSource` (the pull interface between a device and the mixer), `Clip` / `ClipData` (so the mixer plays PCM without the assets crate), the physics contract data (`physics`) |
| 0 | `pragma_audio_parity` | golden data and tolerances; dev dependency only |
| 1 | `pragma_audio_sofa` | SOFA/HDF5 reader with limits |
| 1 | `pragma_audio_assets` | loading clips and streams into the core's `ClipData` and stream rings: WAV / FLAC / Vorbis decoding, resampling, loudness measurement, on the executor |
| 1 | `pragma_audio_device` | `AudioDevice`, backends, the output thread pulling a `RenderSource`, recovery, rate and period adaptation |
| 2 | `pragma_audio_dsp` | audio buffers, bands, IIR, delays, windows, speaker layouts, models, HRTF, every effect |
| 3 | `pragma_audio_acoustics` | `AcousticRayTracer`, acoustic scene, BVH, materials, simulators, probes, pathing, baking, serialization, medium and atmosphere |
| 3 | `pragma_audio_synth` | modal models and resonator banks, impact / friction / rolling / fracture / joint / bubble / wind excitations; sound graphs (M6b, #60) |
| 4 | `pragma_audio_gpu` | optional GPU workloads on `pragma_rhi`: baking, real-time reflections, IR reconstruction, tail convolution, occlusion at scale (`docs/gpu.md`) |
| 4 | `pragma_audio_mixer` | `Mixer`, voices (clip, stream, synthesized), the propagation delay line, the voice chain, buses, the reflection mix, limiter, governor |
| 5 | `pragma_audio` | `AudioEngine`, its frame-graph tasks, the glue between physics, acoustics, synthesis and mixer, facade |
| 6 | `pragma_audio_physics` | the bridge to the pragma physics component (M8, #40) |
| 6 | `pragma_audio_ecs` | the `pragma_ecs` bridge (M8) |

The mixer and the acoustics do not know each other: the engine (layer 5) turns simulation
results and physics events into voices and voice parameters. A game that brings its own
propagation (or none) uses the mixer without the acoustics crate; a game without physics feeds
geometry and contact events through `AudioCommands` (#40).

## 3. Threads, domains and data flow

Three domains, each with one owner and one kind of time:

```
 GAME SIDE (frame graph tasks, Tick)        POOL (Background jobs)             OUTPUT THREAD (samples)
 ─────────────────────────────────────      ──────────────────────────         ─────────────────────────
 physics.step → PhysicsFrame ──► audio.physics: contacts → synth voices,
                   bodies → emitters, media, atmosphere, geometry version
 AudioCommands ──► audio.apply                                                 device period
                   validate, apply to                                            │
                   emitter / voice tables                                        ▼
                   poll async results ◄──── reflections + pathing job          Mixer::render(block)
                       │                    (snapshot in, IRs out,              ├ take newest ParamFrame
                       ▼                     JobExecutor → pool.scope)          ├ apply queued commands
                   audio.direct (rays: physics|BVH)   ▲                         ├ voices: chain → buses
                   occlusion/transmission             │ launch every            ├ reflection mix, decode
                   parallel_for over emitters         │ indirect_period         ├ master, limiter, guard
                       │                              │                         └ counters (atomics)
                       ▼                              │                              │
                   audio.publish ─────────────────────┘                              │
                   voice params → ParamFrame ═══ rt queues (no locks, no alloc) ═══►│
                   commands → mixer queue    ═══════════════════════════════════════►│
                   drop graveyard, read counters ◄═══════════════════════════════════│
                   AudioReport                                                   asset decode,
                                                                                 streaming:
                                                                                 Executor (blocking)
```

- **Game side.** `AudioEngine` is driven by the engine's frame graph (§4): `&mut self`, one
  owner, `Send`. It holds the authoritative state: emitters, voices, buses, the acoustic scene,
  settings. Everything the mixer has is a replica of it, so the mixer can be rebuilt from it at
  any time (after a fault, a device rate change, a settings change).
- **Pool.** Direct simulation runs inside the `audio.direct` task as `parallel_for` (Frame
  priority, part of the tick). Reflections and pathing run as one Background job at a time on a
  snapshot of their inputs (#26); asset decoding, scene building and baking run on the
  `Executor`. Every parallel loop of the forked code goes through `JobExecutor` (#9).
- **Output thread.** Owned by `pragma_audio_device` (#9), or by the game's own device layer
  through the pull API, or by the offline device in tests. It runs `Mixer::render` and nothing
  else. Real-time contract: DECISIONS #12.

### 3.1 The real-time exchange kit (`pragma_audio_core::rt`, M1)

Everything that crosses into the output thread, and back:

| Channel | Direction | Carries | Mechanism |
|---|---|---|---|
| `CommandQueue` | game → mixer | start / stop / seek voice, bus changes, effect hand-overs, prebuilt voice states | `ArrayQueue<MixerCommand>` (bounded; the game side keeps a preallocated overflow list of the same bound and retries next tick; never blocks; beyond the bound, low-priority starts are dropped and counted, #49) |
| `ParamExchange` | game → mixer | a `ParamFrame` with its target sample time: per-real-voice spatial parameters (direction, distance, gains, EQ bands, occlusion, transmission, path SH, sends) | two `ArrayQueue<Box<ParamFrame>>` (full / free), 3 frames preallocated; the mixer takes the newest, returns older ones; a frame is written in place, never allocated. A recycled frame records the tick it was last written; the game side writes into it every voice changed since that tick (not only since the last tick), so a frame the mixer skipped never loses a change |
| `IrExchange` | pool → mixer | partitioned impulse responses, reverb parameters | preallocated IR buffers of `max_ir_len` from a pool of `2 × max_reflection_sources + 2`; swapped with a one-block crossfade (#27) |
| `Graveyard` | mixer → game | anything the mixer releases: finished voice states, replaced effects, old IRs, `Arc` clones of clips and HRTFs | `ArrayQueue<Garbage>`; dropped by `audio.publish`. The game side keeps one clone of every `Arc` it hands over until it comes back, so the output thread never drops a last reference |
| `TailRings` (feature `gpu`) | mixer ↔ game | the reflection mix's Ambisonic sends out; sample-stamped GPU tail blocks back (`docs/gpu.md` W4) | two pairs of `ArrayQueue`s of preallocated blocks; a block missing at its sample time is replaced by the muted standby parametric tail, crossfaded in |
| `MixerCounters` | mixer → game | block index, load, underruns, budget overruns, ladder steps, voice resets, quarantines, peak and RMS levels | `AtomicU64`/`AtomicU32` fields; read once per tick |

No `Mutex`, no `RwLock`, no channel that allocates. Verified with `loom` (M1) and the counting
allocator (M3).

### 3.2 Clocks and scheduling (M3, DECISIONS #42)

```
 sample clock   block index × block size, published by the output thread (atomic) after each block
 now (game)     estimate = last published sample + samples elapsed since (wall clock) + device latency
 schedule       every command, physics event and ParamFrame targets  now + schedule_latency
                (2 blocks + device period by default): jitter of the tick becomes a constant delay
 time scale     physics time → wall time by / time_scale; `time_scale_pitch` decides whether slow
                motion also lowers pitch; pause stops event arrival, per-bus pause stops voices
 AudioClock     sample-accurate audio time and the device's reported output latency, for music
                sync and A/V sync in the game
```

A `ParamFrame` carries its target sample time; the mixer ramps every parameter to arrive there,
so frames arriving early, late or twice in one block never step a value.

With the offline device the sample clock is not measured but derived: tick `n` is sample
`n × samples_per_tick` exactly, so scheduling is part of the deterministic inputs (#22).

### 3.3 Lifecycle (M3, DECISIONS #51)

`AudioEngine::new` validates the settings and prewarms on the executor (voice slots with their
effects, FFT plans, HRTF spectra) without touching a device; `open_output` starts the output
thread; `pause` / per-bus pause; shutdown: stop the output thread (its last block completes), drain
the graveyard, cancel background jobs through the `JobExecutor` flag and wait for them, drop the
engine, then the pool — pragma.core's embedding checklist, item 7.

### 3.4 Determinism contract (M3, DECISIONS #22)

- **Inputs**: commands with their apply tick (and optional sample time), `PhysicsFrame`s, the
  `AudioSettings` and `PhysicalSoundSettings` and the tick they took effect, clip data, scene
  geometry, the seed.
- **Measured decisions are recorded**: governor steps, background results' arrival ticks,
  device events (reopen, rate change), stream underflows. Live they come from measurements; in a
  replay they come from the record.
- **Parallelism never changes results**: fixed grains, ordered merges, per-job RNG streams
  derived from the seed and the job index (never the worker index), mixing in voice-id order.
- **Checked**: the same session rendered offline on 1 and N workers gives the same PCM hash;
  `deterministic = true` waits for late background results at their fixed tick (pragma.core #26).

## 4. The game-side API (`pragma_audio`, M3)

```rust
// Sketch.
let mut audio = AudioEngine::new(&pool, &exec, AudioSettings::default())?;     // validates, preallocates
let device = audio.open_output(OutputConfig::default());                         // never fails: falls back to null

// Anywhere, any thread: plain data, ids reserved at once.
let mut cmds = audio.recorder();                     // Clone + Send; ids reserved lock-free (#49)
let door = cmds.spawn_emitter(EmitterDesc { transform, directivity: Directivity::Omni, flags: SimFlags::ALL });
let creak = cmds.play(PlayDesc::on_emitter(door, clip).bus(sfx).priority(Priority::High));
cmds.set_listener(listener_transform);
cmds.set_geometry(level_scene);                                                  // built on the executor
audio.submit(cmds);

// Once at startup: the tasks join the engine's frame graph.
audio.register_tasks(&mut graph_builder);   // audio.physics → audio.apply → audio.direct → audio.indirect
                                            // → (audio.gpu) → audio.publish
// Each tick the graph runs them; afterwards:
let report: &AudioReport = audio.report();  // degradations, counters, timings, memory per pool,
                                            // levels, the loudest events (#52); never an error
```

Tasks registered in the engine's `FrameGraph` (resources declared, so ordering mistakes fail at
`build()`):

| Task | Reads | Writes | Work |
|---|---|---|---|
| `audio.physics` | `PhysicsFrame` (after `physics.events`) | `AudioWorld` | resolve the levels of physical sound against `PhysicsCapabilities` (#41); validate events, cull contacts by energy, merge per pair, classify, start / update / release synthesized contact voices with sample-accurate times (#35); body states → emitters; media, atmosphere, geometry version (`docs/physics.md` §3–4) |
| `audio.apply` | `AudioInbox` | `AudioWorld` | validate and apply commands; poll executor handles (clips, scene builds, bakes); collect background results; swap scenes at their fixed tick |
| `audio.direct` | `AudioWorld` (listener), the `AcousticRayTracer` (physics world or BVH) | `DirectResults` | rank emitters by audibility, `parallel_for` the direct simulator over the top `max_simulated_emitters` |
| `audio.indirect` | `AudioWorld`, `DirectResults` | `IndirectState` | if no job is in flight and `indirect_period` has passed: snapshot, spawn the Background job |
| `audio.gpu` (feature `gpu`) | `IndirectState`, tail send ring | `IndirectState`, tail return ring | poll GPU fences and readbacks, hand finished results over like a CPU job's, submit the next slices within `GpuBudget` (`docs/gpu.md` §3) |
| `audio.publish` | `AudioWorld`, `DirectResults`, `IndirectState` | `MixerLink` | audibility ranking, HDR window (#44), instance limits and coalescing (#47), real / virtual / Ambisonic-bus choice, dirty parameters into a `ParamFrame` with its target sample time (#42), commands into the queue, drain the graveyard, read counters, build `AudioReport` |

Validation at the door (`audio.apply`, #11): non-finite transforms, gains and directions, unknown
or stale ids, out-of-range settings are rejected *per command* and counted
(`AudioReport::rejected_commands` with the first reason) — never applied, never fatal.

## 5. The mixer (`pragma_audio_mixer`, M3)

### 5.1 The block

```
Mixer::render(&mut self, out: &mut OutputBlock)          one block = 256 frames @ 48 kHz (#20)
  1. take the newest ParamFrame (if any); apply queued commands up to this block's sample time
  2. for each real voice, in voice-id order:
       source  : clip cursor / stream ring / synthesizer (modal banks excited by the contact)
                 → mono or stereo block (fades on start, stop, seek)
       delay   : taps into the source history (#43): direct d/c, path length/c, tail d/c;
                 the convolution send is taken undelayed (Steam Audio IRs start at emission);
                 clips read at an offset (no buffer); c from medium and atmosphere (#37, #38)
       chain   : direct tap → direct effect (distance, air absorption, directivity, occlusion,
                 transmission EQ) → spatializer per ladder step: binaural HRTF | shared Ambisonic
                 bus (#45) | panning | pass-through
                 path tap → path effect (if pathing); sends: per-source IR (undelayed), tail (d/c)
       guard   : finite and bounded? else reset the voice (§5.5)
       → its bus
  3. reflection mix: overlap-save convolution mixer over the Ambisonic sends (+ GPU tail blocks
     at their sample time, `docs/gpu.md` W4) → one decode (#27)
  4. the shared Ambisonic bus decoded once (binaural or speakers)
  5. buses in topological order: gain, EQ, ducking, returns → master
  6. master: HDR window mapping (#44), true-peak limiter, final guard (NaN → 0, clamp ±1)
  7. governor: block time vs period → ladder step (#19); counters
```

Parameters change smoothly: gains ramp across the block, Steam Audio's effects interpolate their
own state (binaural crossfades between HRTF directions, convolution crossfades IRs), so a
`ParamFrame` arriving late or early never clicks.

### 5.2 Voices

Sources: clips, streams, and synthesized physical sounds (contact, structural, fluid, wind,
`pragma_audio_synth`, `docs/physics.md` §4). Synthesized voices have their own preallocated slots
(`max_contact_voices`, each with up to two radiators on transient emitters, #48) and ladder steps
(modes 32 → 16 → 8 → recorded layer only), and rank by the physical energy that reaches the
listener, like every other voice. Per sound and per category instance limits apply, and identical
sounds started together at one place merge into one voice (#47).

One closed interface serves every kind of source: fill a block from preallocated state, report the
end, seek or skip while virtual, take a ladder step. **Sound graphs** (M6b, §5.6) are one more kind.

- **States**: `Pending` (waiting for its sample time or its stream's pre-roll) → `Playing` ↔
  `Virtual` → `Stopping` (fade) → released to the graveyard.
- **Real or virtual** is decided on the game side each tick (#25): audibility = estimated
  loudness after distance and occlusion × priority weight; the top `max_real_voices` are real.
  A voice going real starts its chain from a prepared state (created by the game side, handed
  over through the command queue) and fades in; one going virtual fades out and keeps its cursor.
- **Voice slots** are preallocated at `max_real_voices` with their effects for the maximum
  configuration (HRTF + direct + path + sends), so a voice becoming real allocates nothing.
- **Stealing**: when every slot is taken by a more audible voice, a new voice starts virtual; a
  `Priority::Critical` voice (dialogue, UI) is never virtualized.
- **Silenced by the governor**: under overload the output thread may fade a voice to zero itself
  (the last ladder step); it keeps its cursor and the game side virtualizes it at the next tick
  (#19) — the output thread never creates or releases voice states.
- **Below the HDR floor** a voice is virtual (#44): no DSP until it rises into the window.

### 5.3 Buses

A fixed DAG declared at creation (`BusGraph`, validated like a frame graph: no cycles, one
master), default `master ← {sfx, music, dialogue, ui, ambience}`. Per bus: gain (ramped), mute,
3-band EQ, a ducking side-chain from another bus (e.g. dialogue ducks music), reverb send level,
and whether it is spatial. Changing the graph's shape is a settings change (§11): a new mixer is
built off the output thread and swapped in with a crossfade.

### 5.4 Output layouts

Headphones (binaural HRTF, default), stereo speakers (panning), quad, 5.1, 7.1 (panning; Ambisonic
decoding for the reflection mix). The layout follows the device (§9) unless the game forces one.
HRTFs: built-in CIPIC 124, a Steam Audio `.hrtf`, or a SOFA file; switching loads off the frame
and swaps all voices' binaural effects at one block with a crossfade.

### 5.5 Faults inside the mixer

| Fault | Detection | Reaction |
|---|---|---|
| A voice outputs NaN / Inf, or more than +24 dBFS | per-voice guard after the chain | reset its effect states, fade it in again; `voice_resets` += 1; 3 resets within 1 s → quarantine (stop, graveyard, `quarantined_voices` += 1) |
| A panic inside a voice's chain (should be impossible, #15) | `catch_unwind` around the chain (`panic = "unwind"` builds) | the voice is quarantined; its state goes to the graveyard; the block continues |
| A panic outside the voice loop | `catch_unwind` around `render` in the device crate | the block is silence; `mixer_faults` += 1; the game side rebuilds the mixer from its authoritative state and swaps it in |
| Overload | governor (#19) | ladder steps down, least audible first |
| A stream block is not ready | the stream ring is empty | that voice plays silence with a short fade, `stream_underflows` += 1; others are unaffected |
| The command or param queue is full | `push` fails on the game side | kept in the game side's overflow list for the next tick; `queue_backpressure` reported |
| Denormals | — | filter and reverb states flushed below 1e-15 once per block (#12) |

### 5.6 Sound graphs (`pragma_audio_synth::graph`, M6b, DECISIONS #60)

For sounds that physics does not give: engines, electricity, weapons with variation, interfaces.

```
SoundGraphDesc (data: nodes, links, parameters, outputs)
  → check  : known nodes, types of links, no cycles, limits; a typed error names the node
  → compile: a flat list of steps in topological order, buffers assigned, state size and cost known
  → voice  : preallocated state; per block: ramp the parameters, run the steps, guard (§5.5)
```

- **Nodes** form a closed set, versioned with the crate. Excitations and modal banks (M6) are nodes
  too, so that a graph can filter or layer a physical sound.
- **Parameters** are named, typed and have a range; names are resolved to indices at load.
- **Feedback** needs a delay node of at least one block; any other cycle is an error.
- **Randomness** comes from the seed of the session and the voice, so replays repeat (#22).
- **Virtual voices**: a graph says whether it restarts, goes on from its triggers or skips time.
- **Cost** is estimated at load from the measured cost of each node and counted by the governor.
  A graph may have a cheaper variant for a lower ladder step.
- **Editing** is not part of this component. A graph is plain data that a graph editor can write.

## 6. DSP (`pragma_audio_dsp`, M2, forked)

The forked effects, reworked (`docs/fork.md` S6–S13). Contract of every effect:

```rust
// Sketch.
let fx = BinauralEffect::try_new(&audio_settings, &hrtf)?;   // validates sizes, rates; allocates everything
fx.process(&params, &input, &mut output);                     // infallible, no allocation, no locks
fx.reset();                                                    // clears state (fade-in afterwards)
fx.tail(&mut output) -> TailState;                             // drains the tail when the source stops
```

- `AudioSettings { sampling_rate, frame_size }` and channel counts are checked in `try_new`;
  buffers are typed by their shape (`MonoBlock`, `StereoBlock`, `AmbisonicBlock<ORDER>`) so a
  mismatched call does not compile instead of panicking.
- `HrtfDatabase` is immutable and shared (`Arc`) by every voice; per-voice lookup and
  interpolation scratch lives in the effect (`docs/fork.md` F6).
- Models are enums with sampled curves (#13).

## 7. Acoustics (`pragma_audio_acoustics`, M4–M5, forked)

### 7.1 The acoustic scene

Every propagation query goes through `AcousticRayTracer` (`docs/physics.md` §2.2): with physics,
the physics world's colliders *are* the acoustic geometry — live in the tick, as an immutable
snapshot for background jobs — and dynamic bodies occlude by their current pose. Without physics,
the forked BVH below serves the same trait:

- `GeometryDesc`: static meshes (triangles, material indices), instanced meshes (a sub-scene +
  transform, cheap to move: doors, vehicles), materials (3-band absorption, scattering, 3-band
  transmission; Steam Audio's presets available).
- Built by `AudioEngine::set_geometry` on the executor (BVH build is input-sized and bounded by
  `AudioLimits`, #31), swapped in at a tick fixed in advance; until then the old scene stays.
  Instanced mesh transforms are per-tick commands (no rebuild).
- Scenes can be serialized and loaded in Steam Audio's FlatBuffers format (hardened, #16).

### 7.2 Direct simulation (every tick, M4)

For each of the top `max_simulated_emitters` emitters, in `parallel_for` with a fixed grain:
distance attenuation, air absorption, directivity, occlusion (raycast or volumetric with
`occlusion_samples` rays), transmission through the occluding surfaces' materials. Results:
`DirectResults` rows, used by `audio.publish`. Emitters outside the budget keep their previous
result with distance-only updates. Amortized (#46): update rate and ray count by importance, with
a deterministic phase per emitter; an emitter whose listener-relative pose moved less than ε
under an unchanged geometry version reuses its result.

### 7.3 Reflections and pathing (background, M5)

```
audio.indirect (tick T, every indirect_period):
  snapshot = { listener, top-N emitters, scene Arc, settings }     no locks: the scene is immutable
  spawn Background job:
     reflection simulator: rays × bounces, JobExecutor → pool.scope, per-job RNG from (seed, T, job)
     energy fields → reconstructor → IRs (convolution / hybrid) or reverb estimate (parametric)
     pathing: probe neighbourhoods, path simulator → SH coefficients + EQ per emitter
     partition IRs into the preallocated IR buffers
  → AsyncHandle polled by audio.apply at T+1, T+2, …; applied at once (live) or at
    T + indirect_latency_ticks (deterministic)
```

- **Budget**: rays (4096), bounces (16), IR duration (1 s), hybrid convolution length (0.15 s,
  #27), Ambisonic order (1), sources with their own IR (`max_reflection_sources`, 8), pathing
  sources (16); all settings, all bounded.
- **Amortized** (#46): progressive rays with energy fields averaged across jobs while the
  listener moves little, no job when nothing moved, a shorter period when the listener moves
  fast, the listener's IR shared by sources near it, cached paths per probe pair.
- **Failure**: a job that panics or exceeds `indirect_timeout` (cancelled through the
  `JobExecutor` flag) keeps the last good result; three failures in a row disable reflections
  for 10 s, then retry (quarantine, reported).
- **Baked data**: probe batches with baked reflections and paths are loaded as assets; a
  listener inside baked probes uses baked lookups (cheap) instead of real-time rays; pathing
  needs probes (generated at load or baked).

### 7.4 Medium and atmosphere (M6, DECISIONS #37, #38)

Speed of sound and per-band air absorption (ISO 9613-1) from the atmosphere instead of Steam
Audio's fixed 340 m/s and coefficients; media volumes from physics (water) set the listener's
medium and the boundary losses of sources in another medium (`docs/physics.md` §4.5).

### 7.5 Baking (M5)

`AudioBaker` runs probe generation, reflection baking and path baking as Background jobs with
progress and cancellation, writing Steam Audio's format. Intended for editors and build tools;
in a game it is the same API on the executor.

## 8. Assets (`pragma_audio_assets`, M3 clips and WAV, M7 streaming and codecs)

- **Clips**: `Clip = Arc<ClipData>` (planar `f32` at the mixing rate, or 16-bit with
  `compact_clips`, #50; 1 or 2 channels; loudness measured at load for audibility), decoded and
  resampled on the executor's blocking pool; the handle is usable at once — a voice on a clip
  that is still loading waits (`Pending`) up to `max_load_wait`, then starts late or is dropped
  as the `PlayDesc` says. A failed load plays silence and is reported (`missing_clips`).
- **Streams**: for sounds longer than `stream_threshold` (10 s); a background job decodes ahead into a ring of preallocated
  blocks (2 s default); seek is a command; pre-roll before `Pending → Playing`.
- **Codecs** (#21): WAV, FLAC, Ogg Vorbis, all behind `AudioLimits` (duration, channels,
  sample rate) and fuzzed (#16).

## 9. Devices (`pragma_audio_device`, M3 null and offline, M7 OS backends)

```
 output thread "pragma-audio-out" (the one thread the component owns, #9)
   loop {
     backend.wait_for_space()?            WASAPI event / ALSA avail / null timer / offline: never
     while fifo has < period: fifo.push(source.render())   period ≠ block: FIFO of blocks (#20)
     resample if device rate ≠ mixing rate (Speex, quality 4)
     backend.write(period)?
   }
   on Err(e): switch to null pacing at once, report, reopen with backoff 50 ms → 2 s (#17)
```

- **Recovery**: device lost / unplugged / default device changed / format changed → reopen on
  the new default; the mixer keeps running on null pacing meanwhile, so voices keep their time.
  A new device rate only changes the output resampler; a new channel layout tells the game side
  to rebuild the mixer for it (crossfaded swap).
- **Latency**: WASAPI shared event mode at the engine's period (typically 10 ms); ALSA with 2–3
  periods of 256–512 frames. `OutputConfig::latency` chooses between low latency and safety.
- **`RenderSource`** (core): the trait the output thread pulls (`render(&mut self, block)`); the
  mixer implements it, so the device crate (layer 1) never depends on the mixer (layer 4).
- **Pull API**: a game with its own device layer calls `MixerHandle::render(&mut [f32])` from its
  callback; the same contract applies (no allocation, bounded time).
- **Offline device**: renders N blocks as fast as possible into a buffer or a WAV file; used by
  tests, replays and golden PCM hashes.

## 10. Failure model (DECISIONS #15)

| Failure | Reaction | Reported as |
|---|---|---|
| Invalid settings at creation | `Err(AudioError::InvalidConfig)` | error |
| Out of memory / limit at creation, load or build | `Err(OutOfMemory / LimitExceeded)` for explicit calls; the old scene / silence for background ones | error / degradation |
| Invalid command (NaN, stale id, out of range) | the command is skipped | `rejected_commands` |
| Clip or stream fails to load or decode | silence for its voices | `missing_clips`, first error kept |
| Hostile file (SOFA, `.hrtf`, baked data, audio) | load fails with a typed error; nothing else changes | error of the load |
| Scene build fails | the previous scene stays | degradation |
| Direct simulation task fails (job panic) | previous results kept for that tick | degradation |
| Background reflection / pathing job fails or times out | last good results kept; quarantine after 3 | degradation |
| Voice output non-finite / runaway | reset, then quarantine | `voice_resets`, `quarantined_voices` |
| Overload | quality ladder | `ladder_steps`, `budget_overruns` |
| Device lost / changed / backend missing | null pacing, reopen with backoff | `device_events` |
| Mixer panic | silence for that block, mixer rebuilt | `mixer_faults` |
| Contact event flood, invalid physics data, missing snapshots, time jumps | culled by energy, rejected per event, BVH mirror, delay lines reset (`docs/physics.md` §5) | `culled_contacts`, `rejected_events` |
| GPU missing, lost, late, overloaded, producing invalid results | CPU paths at once, last good results, the standby tail; recovery with backoff (`docs/gpu.md` §7) | `gpu_events` |
| Panic hook with `panic = "abort"` | nothing can be caught: panic-freedom by construction (lints, fuzzing, property tests) is the guarantee | — |

## 11. Settings, reports, profiling, replay, debugging

- **Physical sound levels** (M3 structure, M6 all phenomena; DECISIONS #41):
  `PhysicalSoundSettings` (preset or a level per phenomenon) resolved against the reported
  `PhysicsCapabilities` and the build features in `audio.physics`; three layers of quality, each
  only able to lower the one before: the developer's request → what physics provides → the CPU
  quality ladder.
- **Settings** (M3): `AudioSettings` (mixing rate, block size, voices, emitters, layout, HRTF,
  simulation budgets and rates, quality preset, seed, determinism) and `AudioLimits`. The quality
  preset (`Low/Medium/High/Ultra`) sets *budgets* — voices, rays, block size, mixing rate (`Low`:
  24 kHz, 512 frames) — while `PhysicalSoundSettings` sets *which phenomena* are modelled; they
  are independent. Changing them at run time: values that fit the preallocated shapes apply at a
  tick; others rebuild the mixer off the output thread and swap it with a crossfade.
- **Reports**: `AudioReport` per tick (counters from §5.5 and §10, timings of the tasks, real /
  virtual voice counts, simulation stats, the requested and effective level of each physical
  phenomenon with what capped it, GPU time and memory per workload); `MixerCounters` read from atomics.
- **Profiling** (M3, M10): `tracing` spans and the `puffin` feature of pragma_core for the tasks
  and jobs; the output thread records block timings into a fixed ring read by the game side.
- **Replay** (M10): `AudioRecorder` writes commands, settings, recorded decisions and device events;
  `AudioReplay` renders the session offline and checks per-block hashes.
- **Debugging** (M5): `AudioDebug` returns plain data for the game's debug drawing: occlusion rays,
  paths and probes, reflection ray samples, voice states and ladder steps (replaces upstream's
  visualization callback, `docs/fork.md` F5).

## 12. Performance rules

The catalogue of optimizations (O1–O45), the memory budget (~25–30 MB without clips and scene),
the CPU budgets per stage and the ideas rejected so far are in `docs/performance.md`. The rules:

- Nothing allocates per steady-state tick or block; tests fail on it (counting allocator, M3).
- Every pool is bounded by `AudioLimits` and reported (#50).
- Cost follows audibility: virtual voices cost a cursor update; simulation budgets cap rays.
- Effects are created at voice-slot allocation, never on the output thread.
- Background jobs never overlap themselves; only one reflections job in flight (#26).
- Parallel loops use fixed grains (determinism) sized by benchmark, not by worker count.
- Targets per stage: `docs/performance.md` §4.

## 13. Verification

| What | How | From |
|---|---|---|
| Forked DSP and acoustics compute what Steam Audio computes | parity suite on the C++ goldens, per-slice tolerances (#7) | M1 |
| The exchange kit is correct under all interleavings | `loom` models of the queues and the graveyard | M1 |
| No allocation on the real-time path and per tick | counting global allocator in tests, armed inside `render` and the tasks | M3 |
| No panics on any input | lints; property tests for the invariants removed asserts guarded; fuzz targets for every parser and for command streams | M2–M10 |
| Faults degrade as §10 says | fault injection: failing / panicking jobs, slow pool, NaN-producing voices, full queues, device that disconnects every N periods, missing ALSA | M3, M7 |
| Determinism | offline PCM hash on 1 and N workers; replay round-trip | M3, M10 |
| Real-time behaviour under load | soak test: 10 min, 1 000 voices, moving emitters, scene swaps, device flaps; zero underruns at the target load, bounded latency | M10 |
| Scheduling | commands and events land at their target sample (± 1) at any tick rate, time scale and device period; frames arriving early, late or twice never step a parameter | M3, M6 |
| Culling and limits | HDR window, instance limits, coalescing, the Ambisonic bus: the loudest sounds are never the ones culled (property test against a naive full mix) | M3 |
| Memory | every pool at its cap: creation or load fails with `LimitExceeded`, play degrades, nothing aborts | M3 |
| Physical sound | analytic modal frequencies, energy scaling, onset timing ± 1 sample, Doppler within 0.5 %, contact storms (`docs/physics.md` §6) | M6 |
| Physics contract | bridge contract tests: deterministic, allocation-free, thread-safe queries; snapshots valid while the world steps | M8 |
| 2D | panning without jumps across the whole screen, in-plane distance laws, extruded scenes against the same scene modelled in 3D, determinism | M4, M6 |
| GPU | kernels against the CPU oracle on WARP and lavapipe, deadlines with a stalled GPU, device loss at every stage, budget held (`docs/gpu.md` §9) | M9 |
| Speed | `criterion` benches, bench gate on PRs (as pragma.core) | M10 |
| API stability | `cargo semver-checks` | M10 |

## 14. 2D games (DECISIONS #54; M4, M6)

The same engine runs 2D games through `SpatialMode::TwoD`:

```
 side view    world (x, y) → audio (x, y, 0)          top-down    world (x, y) → audio (x, 0, −y)
 listener     simulation: its in-plane position        spatialization: moved `listener_offset`
              (occlusion, reflections, paths,          off the plane, like a viewer before the
              contacts, Doppler, media)                screen — no jump when a sound passes it
 distance     in-plane, in metres (`units_per_meter`)
 spatializer  panning by default; binaural allowed (front hemisphere; natural for top-down)
 geometry     2D colliders extruded into prisms of `extrusion_height` with floor and ceiling
              materials → the forked BVH and reflections unchanged; a 2D physics bridge may
              answer occlusion rays with its own 2D casts through `AcousticRayTracer`
 physics      2D contacts and shapes lifted to the plane by the bridge; circle → disc,
              box / polygon → plate with a thickness, edge → bar (`docs/physics.md` §7)
```

Typical setups: a pixel-art game with `Minimal` levels and neither `acoustics` nor `synth` — clips,
panning, buses, HDR, voice limits; a physics-driven 2D game with contact synthesis, occlusion
through walls and room acoustics from extruded caves, at a fraction of the 3D cost (fewer
triangles, rays in a slab).

## 15. GPU acceleration (DECISIONS #55–#59; M9)

Optional (`gpu` feature): baking, real-time reflections with IR reconstruction, long-tail
convolution and occlusion at scale on `pragma_rhi`, through the `audio.gpu` task and an own
compute-only device by default. The output thread never touches or waits for the GPU; every
workload keeps its CPU path as the oracle and the fallback; deterministic on one GPU through
integer accumulation; a per-frame `GpuBudget` keeps audio second to the renderer; the RHI gains
ray queries, timestamps and the rest of `docs/gpu.md` §8 first. The design is `docs/gpu.md`.

## 16. Growth paths

- Wind and temperature gradients bending propagation (per-path delay and refraction).
- Structure-borne sound: vibration travelling through connected bodies (from physics' joint
  graph) to radiate from a body far from the contact.
- More listeners (#28), per-view engines mixed by the game, then native support.
- GPU impact render-ahead (`docs/gpu.md` W6); physics-side GPU acceleration structures shared
  with audio's GPU workloads.
- Opus and MP3 decoding when pure-Rust decoders mature (#21).
- An event/parameter layer (FMOD/Wwise-like) as a separate component on top of `AudioCommands`.
- Hand-written SIMD paths after profiling (#32).
