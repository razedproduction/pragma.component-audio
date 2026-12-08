# pragma.component-audio

[![CI](https://github.com/razedproduction/pragma.component-audio/actions/workflows/ci.yml/badge.svg)](https://github.com/razedproduction/pragma.component-audio/actions/workflows/ci.yml)
![MSRV](https://img.shields.io/badge/MSRV-1.88-orange)
![License](https://img.shields.io/badge/license-Apache--2.0-blue)

**pragma.component-audio** is a pure-Rust, physically based audio engine for game engines and
frameworks built on [pragma.core](https://github.com/razedproduction/pragma.core). Its sound is
computed from the physics world: contacts synthesize impacts, scrapes and rolling from mass,
speed, material and shape; colliders and materials shape the propagation; motion makes Doppler;
air and water set the speed and colour of sound. HRTF rendering, occlusion, transmission,
reflections, reverb and sound paths around walls come from a reworked fork of
[steam-audio-rust](https://github.com/razedproduction/steam-audio-rust), the pure-Rust port of
Valve's [Steam Audio](https://github.com/ValveSoftware/steam-audio).

It is built to be **fast and fault-tolerant**: the audio thread never allocates, locks or waits;
an overloaded CPU, a broken file, a failing simulation or an unplugged headset degrade the sound,
never the game.

## The pragma ecosystem

pragma.component-audio is a component of the **pragma** ecosystem. Every pragma component is
built on top of pragma.core and runs its work as tasks of the core's pool and frame graph, so one
engine has one scheduler. The single exception here is the real-time output thread (DECISIONS #9).

| Component | Crate | What it is |
|---|---|---|
| [pragma.core](https://github.com/razedproduction/pragma.core) | [`pragma_core`](https://crates.io/crates/pragma_core) | Threads, jobs, the frame graph, async tasks |
| [pragma.component-ecs](https://github.com/razedproduction/pragma.component-ecs) | [`pragma_ecs`](https://crates.io/crates/pragma_ecs) | Entity Component System: systems run as frame-graph tasks |
| [pragma.component-rhi](https://github.com/razedproduction/pragma.component-rhi) | [`pragma_rhi`](https://crates.io/crates/pragma_rhi) | Render Hardware Interface (Vulkan, D3D12 via wgpu) |
| [pragma.component-renderer](https://github.com/razedproduction/pragma.component-renderer) | `pragma_renderer` | 3D and 2D renderer |
| **pragma.component-audio** (this repository) | `pragma_audio` | Spatial audio: mixer, HRTF, occlusion, reflections, pathing |

## Status

**0.0.1 — M0, foundation and design.** The workspace, crates, CI and the full design are in
place; implementation starts with M1 (the forked core). See the [roadmap](docs/roadmap.md), the
[architecture](docs/architecture.md) and the [fork plan](docs/fork.md).

## Why a fork, not a dependency

steam-audio-rust is a faithful port verified against Valve's C++ — and it is a port, not a game
runtime. Measured at the forked commit ([docs/fork.md §2](docs/fork.md#2-what-has-to-change-measured)):
its thread pool spawns OS threads on every simulation call; sources are `Arc<Mutex<_>>` locked
for a whole simulation with poisoning ignored; ~230 assertions and `expect`s with "panics instead
of UB" as policy; model callbacks as `Arc<dyn Fn>`; an HRTF database mutated during lookups;
unbounded allocations; a build script reading the 64 MB C++ tree; and a C API with 805 `unsafe`.
The fork keeps its numerics — proven by its golden data from the C++ reference — and reworks
everything else to the ecosystem's rules, slice by slice.

## Design at a glance

- **Real-time safe.** The output thread runs only the mixer: no allocation, no lock, no wait,
  bounded work. Everything crosses into it through bounded lock-free queues of preallocated
  blocks; everything it releases is dropped on the game side.
- **Fault-tolerant.** Typed errors where the caller decides, degradations everywhere else: a voice
  producing NaN is reset, then quarantined; a failed or late simulation keeps the last good
  acoustics; a lost device falls back to null pacing and reopens with backoff; a hostile file is an
  error, never a panic. The output never carries NaN or a full-scale click.
- **Degrades before it drops out.** A CPU-budget governor lowers the quality of the least audible
  voices first — bilinear HRTF → nearest → no path effect → panning → virtual; convolution reverb →
  hybrid → parametric — with hysteresis.
- **Fast.** Cost follows audibility ([docs/performance.md](docs/performance.md)): an HDR window
  makes inaudible sounds virtual, distant voices share one Ambisonic bus instead of their own HRTF
  convolution, identical sounds merge, simulation runs per emitter at a rate set by importance and
  skips what did not move, reflections refine progressively and use hybrid reverb, clips need no
  delay buffer for Doppler; everything is preallocated within a known memory budget.
- **Physical sound that scales with the physics** ([docs/physics.md](docs/physics.md)). A plain
  rigid-body world already sounds physical; each advanced solver the developer enables (fracture,
  fluids, FEM modes, atmosphere, sub-step contacts) upgrades the matching sound, and nothing breaks
  when it is off — every phenomenon has levels, resolved from what the physics provides. Coupled
  with the physics engine through a data contract: its colliders are the acoustic geometry (no second scene), its contact
  events drive modal synthesis (analytic or FEM modes, Hertz impact pulses, friction and rolling
  excitation), events land sample-accurately from their time inside the physics step, a
  propagation delay line gives arrival time and Doppler, the atmosphere gives the speed of sound
  and ISO 9613-1 air absorption, water volumes change the medium.
- **2D and 3D.** 2D games run the same engine in a plane (side view or top-down): an offset
  listener for smooth panning, extruded 2D geometry for occlusion and room acoustics, 2D physics
  through the same contract — or just clips, panning and buses for a pixel-art game.
- **Optional GPU acceleration** ([docs/gpu.md](docs/gpu.md)) on
  [pragma_rhi](https://github.com/razedproduction/pragma.component-rhi): baking, real-time
  reflections, long-tail convolution. Never on the audio thread's critical path; the CPU path
  stays complete and is the fallback.
- **Steam Audio's acoustics.** HRTF (built-in CIPIC, `.hrtf`, SOFA), panning and surround,
  Ambisonics, distance, air absorption, directivity, occlusion and transmission through materials,
  real-time and baked reflections, parametric / hybrid / convolution reverb, pathing with probes,
  baking.
- **Deterministic and replayable.** Offline rendering gives the same PCM on 1 and N workers;
  sessions are recorded and replayed.
- **ECS-neutral.** Plain `AudioCommands`; an optional bridge to
  [pragma_ecs](https://github.com/razedproduction/pragma.component-ecs).

## Crates

| Layer | Crate | What it is | Facade feature |
|---|---|---|---|
| 0 | `pragma_audio_core` | Forked math, FFT, SH; ids, commands, errors, real-time exchange, `JobExecutor` | always |
| 0 | `pragma_audio_parity` | Golden data and tolerances (tests only) | — |
| 1 | `pragma_audio_sofa` | Forked SOFA reader, hardened | `sofa` |
| 1 | `pragma_audio_assets` | Clips, streaming, WAV / FLAC / Vorbis | `assets` |
| 1 | `pragma_audio_device` | WASAPI, ALSA, null and offline devices; the output thread | `device` |
| 2 | `pragma_audio_dsp` | Forked buffers, filters, models, HRTF, effects | always |
| 3 | `pragma_audio_acoustics` | Forked geometry, BVH, simulation, probes, pathing, baking | `acoustics` |
| 3 | `pragma_audio_synth` | Modal resonators; contact, structural and fluid sounds | `synth` |
| 4 | `pragma_audio_gpu` | Optional GPU workloads on `pragma_rhi` (M9) | `gpu` |
| 4 | `pragma_audio_mixer` | Voices, propagation delay, buses, the voice chain, limiter, quality ladder | always |
| 5 | `pragma_audio` | `AudioEngine` (frame-graph tasks) and facade | — |
| 6 | `pragma_audio_physics` | Bridge to the pragma physics component (M8) | — |
| 6 | `pragma_audio_ecs` | Optional `pragma_ecs` bridge (M8) | — |

## Building

```bash
cargo test --workspace --all-features
```

The toolchain is pinned in `rust-toolchain.toml` (1.99.0); the minimum supported Rust version is
1.88, the same as the rest of the ecosystem. See [CONTRIBUTING.md](CONTRIBUTING.md) for the full
check list.

## Reliability

The same rules as pragma.core, checked in CI on every PR:

- **Pure Rust.** No C/C++ compiled into the dependency tree (`cargo deny`, `tools/audit_workspace.py`).
- **No panics in the library.** `unwrap`/`expect`/`panic!`/unchecked indexing are denied by lints,
  in the forked code too; failures are typed `#[non_exhaustive]` errors or reported degradations.
- **No `unsafe`.** `#![forbid(unsafe_code)]` in every crate; from M7 only the device crate may use
  it, for the operating-system audio interfaces, under a budget ([DECISIONS #18](DECISIONS.md)).
- **Layered.** Crates depend only on lower layers (`layers.toml`).
- **Parity.** Forked modules pass the golden data of Steam Audio's C++ at their slice's tolerance.

## Platforms

Windows (WASAPI) and Linux (ALSA, loaded at run time; PipeWire and PulseAudio through their ALSA
plugins), x86_64; the null and offline devices everywhere, so CI needs no sound card. GPU workloads run on
Vulkan and D3D12 through `pragma_rhi` and are tested on software adapters (WARP, lavapipe).

## Documentation

- [Architecture](docs/architecture.md)
- [Physics coupling](docs/physics.md)
- [Performance](docs/performance.md)
- [GPU acceleration](docs/gpu.md)
- [The Steam Audio fork](docs/fork.md) and its [deviations](docs/deviations.md)
- [Roadmap](docs/roadmap.md)
- [Decision log](DECISIONS.md)
- [Changelog](CHANGELOG.md)
- [Contributing](CONTRIBUTING.md)

## License

[Apache-2.0](LICENSE) © 2026 razed. Contains a reworked fork of steam-audio-rust, a derivative of
Valve's Steam Audio (Apache-2.0); see [NOTICE](NOTICE). Not affiliated with or endorsed by Valve
Corporation.
