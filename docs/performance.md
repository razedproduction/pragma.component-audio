# Performance

Status: **design** (M0). The catalogue of every planned optimization, the memory and CPU
budgets, and how they are measured. Gains marked *est.* are estimates from the algorithms' costs;
each is measured in its milestone and the number replaces the estimate here. An optimization is
kept only if a benchmark shows it, and every shortcut has a condition that resets it, so it can
never leave the sound wrong.

## 1. Principles

1. **Work follows what is heard.** Inaudible sounds cost a cursor update; quiet and distant ones
   take cheap paths; only the loudest get the full chain (HDR window #44, virtual voices #25,
   Ambisonic bus #45, the quality ladder #19).
2. **Nothing on the output thread that can be done earlier.** Effects, FFT plans, IR partitions,
   modal coefficients, HRTF spectra and resampled clips are prepared on the pool or at load.
3. **Amortize what changes slowly.** Occlusion, reflections and paths are coherent in time;
   recompute them at the rate they change (#46), never less often than a reset condition demands.
4. **Scale by the developer's levels first, the CPU's ladder second** (#41, #19).
5. **Measure.** Benchmarks per effect and per stage, per-voice cost accounting in `AudioReport`,
   a bench gate on PRs from M10.

## 2. Catalogue

### 2.1 Output thread (mixer)

| # | Optimization | Gain | Notes | Decision | Milestone |
|---|---|---|---|---|---|
| O1 | **Delay as a read offset** for clip voices: the propagation delay and Doppler are a fractional read position in the clip, no history buffer | 192 KB and one copy per clip voice | streams and synthesized voices use tiered buffers (O2) | #43 | M6 |
| O2 | **Tiered delay buffers** (0.1 / 0.35 / 1 s) chosen by distance when a voice becomes real | ~25 MB → ~3 MB for the default voice counts (*est.*) | clamped beyond its tier | #43 | M6 |
| O3 | **HDR window culling**: voices below the window's floor become virtual | the largest saving in dense scenes: typically most voices (*est.*) | attack/release prevent flapping | #44 | M3 |
| O4 | **Shared Ambisonic bus** (order 2) for low-priority voices: 9 gains per voice, one binaural decode | per voice ~2 FFT convolutions → ~9 multiply-adds per sample (*est.* 20–50×) | still directional; a ladder step | #45 | M3 |
| O5 | **Voice coalescing and instance limits** | bounded cost of rain, gunfire, debris | merged gains sum | #47 | M3 |
| O6 | **Silence skipping**: a voice whose gain is zero for the whole block and whose effect tails have decayed is not processed; an effect with silent input and a decayed state returns at once | proportional to silent voices | tails tracked per effect (`TailState`) | #12 | M2–M3 |
| O7 | **Hybrid reverb by default**: convolution of the first 0.15 s, parametric tail | convolution ~7× shorter than a 1 s IR (*est.*); IR memory ~27 MB → ~4 MB | Steam Audio's own hybrid effect | #27 | M5 |
| O8 | **Reflections in the Ambisonic domain** with the overlap-save convolution mixer: per-source spectral multiply-add, shared inverse FFTs and one decode | per source: no FFT of its own | upstream design | #27 | M5 |
| O9 | **HRTF re-lookup only on change**: skip the lookup and crossfade when the direction moved less than 1° since the last block | most voices of a still listener | interpolation state kept | #12 | M3 |
| O10 | **Shared FFT plans and twiddles** per size (`Arc`), HRTF stored as spectra | memory and setup time | upstream precomputes spectra | #12 | M2 |
| O11 | **Block-rate parameter ramps** (linear per block), no per-sample transcendental functions | — | gains, EQ, sends | #12 | M3 |
| O12 | **SoA voice parameters, voices grouped by chain type** (binaural, Ambisonic-bus, panning, synthesized) so the same code runs back to back | cache and branch locality | order inside a group stays voice-id (determinism) | #22 | M3 |
| O13 | **Modal banks vectorized across modes**: complex one-pole resonators (2 complex multiply-adds per mode per sample) in SoA, auto-vectorized; modes above Nyquist or below the HDR floor dropped; the voice ends when its total mode energy falls below the floor | 32 modes × 2 bodies ≈ 30 k multiply-adds per block (*est.*) | the ladder lowers modes 32 → 16 → 8 | #34 | M6 |
| O14 | **Precomputed excitation tables**: Hertz pulse shapes and roughness spectra per material class, scaled at run time | no per-event synthesis of the pulse | | #34 | M6 |
| O15 | **Mixing rate matched to the device** (44.1 or 48 kHz) so no output resampling; block size dividing the device period so the FIFO adds no latency | removes the resampler and a period of latency | chosen at `open_output` | #20 | M3, M7 |
| O16 | **Block size 512 in heavy presets** | halves per-block overheads and FFT cost per sample (*est.* 20–35 %) | +5 ms latency | #20 | M3 |
| O17 | **24 kHz mixing in the `Low` preset** (a rate of the built-in HRTF) | about half of all DSP (*est.*) | no content above 12 kHz; output resampled | #20 | M3 |
| O18 | **Denormal flush** of filter and reverb states per block | avoids up to 100× slowdowns on fade-outs | no FTZ register (#12) | #12 | M2 |

### 2.2 Game-side tick

| # | Optimization | Gain | Notes | Decision | Milestone |
|---|---|---|---|---|---|
| O19 | **Contact culling in O(n)**: `select_nth_unstable` by energy to `max_contact_events`, then merge per pair in a fixed-capacity open-addressed table | a contact storm costs a linear pass | no allocation | #48 | M6 |
| O20 | **Cheap audibility**: clip loudness (RMS, peak) measured once at load; distance law analytic; last occlusion reused | ranking thousands of voices in microseconds (*est.*) | | #25 | M3 |
| O21 | **Dirty-only parameter frames**: only changed voices are written | proportional to changes | | #12 | M3 |
| O22 | **Commands coalesced per target** (the last parameter value wins) | bounded inbox | | #49 | M1 |

### 2.3 Simulation (pool)

| # | Optimization | Gain | Notes | Decision | Milestone |
|---|---|---|---|---|---|
| O23 | **Importance-based update rates** for direct simulation (every 1–8 ticks, phase from the emitter id) | *est.* 3–5× fewer occlusion queries in open scenes | deterministic schedule | #46 | M4 |
| O24 | **Temporal coherence skip**: listener-relative pose moved < ε and geometry version unchanged → reuse | static scenes cost almost nothing | reset on any version change | #46 | M4 |
| O25 | **Adaptive ray counts** (volumetric 64 → 8 → 1 by importance) | rays follow audibility | | #46 | M4 |
| O26 | **Coherent ray batches** (≤ 64, SoA, per emitter or direction family); any-hit with early exit for occlusion | better BVH traversal locality | both tracer implementations | physics.md §2.2 | M4 |
| O27 | **Physics' BVH reused** through the bridge: no second acoustic scene | no duplicate memory or rebuilds | the mirror only without snapshots | #33 | M8 |
| O28 | **Progressive reflections**: fewer rays per job, energy fields averaged across jobs while the listener moves little | *est.* 4× fewer rays for the same quality | reset on large moves and geometry changes | #46 | M5 |
| O29 | **Job skipping and adaptive period**: no reflections job when nothing moved; shorter period when the listener moves fast | idle scenes cost nothing | | #46 | M5 |
| O30 | **Listener IR sharing** for sources near the listener | fewer per-source IRs | | #46 | M5 |
| O31 | **Baked data first** (reflections, paths); real time only where nothing is baked or it is stale | baked lookups are table reads | | #39, #46 | M5 |
| O32 | **Path cache** per (source probe, listener probe) pair | pathing per tick is a lookup | invalidated by version | #46 | M5 |
| O33 | **Parallel BVH build** (binned SAH on the pool) and transform-only updates for instanced meshes | scene loads in parallel; moving doors cost nothing to rebuild | | #31 | M4 |
| O34 | **IR partitioning on the job**, not on the output thread | the swap is a pointer exchange | | #27 | M5 |

### 2.4 GPU and 2D

| # | Optimization | Gain | Notes | Decision | Milestone |
|---|---|---|---|---|---|
| O40 | **GPU baking** of reflections, path visibility and probes | *est.* 10–50× faster bakes than the CPU pool | `docs/gpu.md` W1 | #55 | M9 |
| O41 | **GPU real-time reflections and IR reconstruction** | more sources and rays, or a shorter period, at no CPU cost | integer accumulation keeps one GPU deterministic | #55, #57 | M9 |
| O42 | **GPU long-tail convolution** behind the CPU hybrid head | full convolution reverb at the CPU cost of hybrid | standby parametric tail on late blocks | #55 | M9 |
| O43 | **GPU occlusion at scale** (one tick of latency) | thousands of emitters per tick | | #55 | M9 |
| O44 | **2D occlusion in the plane**: segment casts instead of triangles | *est.* an order of magnitude fewer intersection tests | the extruded BVH only for reflections | #54 | M4 |
| O45 | **2D reflections in a slab**: rays bounded by floor and ceiling | fewer bounces wasted escaping | | #54 | M5 |

### 2.5 Assets and memory

| # | Optimization | Gain | Notes | Decision | Milestone |
|---|---|---|---|---|---|
| O35 | **Decode and resample once at load**; mono stays mono | no work at play time | | #21 | M3 |
| O36 | **`compact_clips`**: 16-bit PCM storage converted at read | half the clip memory | conversion is one multiply per sample | #50 | M3 |
| O37 | **Streaming above `stream_threshold`** (10 s) | long sounds cost a 2 s ring | | #50 | M7 |
| O38 | **One HRTF per mixing rate in use** | built-in file holds three rates; only one is expanded | | #50 | M2 |
| O39 | **Prewarm on the executor**: voice slots, FFT plans, HRTF built before the first sound | no first-play hitch | `AudioEngine::new` | #51 | M3 |

## 3. Memory budget (default settings, *est.*, measured in M3/M5)

| Pool | Size | Estimate |
|---|---|---|
| HRTF, one rate (built-in CIPIC, spectra) | 1250 directions × 2 ears | 5–12 MB |
| Voice slots with effects (64 real) | binaural, direct, path, EQ states | ~4 MB |
| Contact voices (32 × 2 radiators) with modal banks and short delay buffers | | ~2 MB |
| Delay buffers for streams (tiers) | | ~1.5 MB |
| IR buffers, hybrid 0.15 s, order 1, 18 buffers, with partitions | | ~4 MB |
| Stream rings (8 × 2 s stereo) | | ~6 MB |
| Exchange kit (3 parameter frames, queues, graveyard) | | < 1 MB |
| Acoustic scene without physics | ~64 B per triangle | game-dependent |
| Clips | game-dependent | halved with `compact_clips` |
| **Total without clips and scene** | | **~25–30 MB** |
| GPU (feature `gpu`, video memory): scene residency, energy fields, IR partitions, tail frequency-domain delay lines | | scene-dependent + ~20–40 MB |

Every pool is capped by `AudioLimits` and its usage is in `AudioReport` (#50).

## 4. CPU budgets

| Stage | Target (default settings) | Checked |
|---|---|---|
| Output thread | 64 real voices (HRTF) + 32 contact voices + reflection mix within 30 % of a 256-frame block at 48 kHz on one core of the ecosystem's reference machine | M3, M6, gate in M10 |
| `audio.physics` | 1 024 contact events per tick within 0.2 ms | M6 |
| `audio.direct` | 256 emitters within 1 ms on the pool | M4 |
| `audio.publish` | 4 096 voices ranked and published within 0.3 ms | M3 |
| `audio.gpu` (feature `gpu`) | GPU time within `GpuBudget` (1 ms per frame by default); CPU time of the pump within 0.1 ms | M9 |
| Reflections job | 8 sources, 4 096 rays × 16 bounces (progressive), within one `indirect_period` on half the pool | M5 |

The governor (#19) keeps the output thread inside its budget whatever the load; the targets are
what the default settings must achieve *without* the ladder stepping down.

## 5. Measuring

- `criterion` benches: every DSP effect per block and channel count (M2), the mixer with N voices
  per chain type (M3), the direct simulator per emitter (M4), the reflection job (M5), modal banks
  per mode count and contact classification per event count (M6).
- Counters per stage and per voice chain type in `AudioReport`, the output thread's block-timing
  ring, `tracing`/`puffin` scopes on every task and job.
- Replay-based benchmarks (M10): a recorded session rendered offline, timed per stage, compared
  between builds by the bench gate.

## 6. Considered and not done (now)

| Idea | Why not |
|---|---|
| Real-time worker threads for the mixer | the component owns one thread (#9); the Ambisonic bus and HDR culling remove most per-voice cost instead. Revisited with measurements after M10 |
| Mixing ahead on the pool (render-ahead) | pool tasks are not real-time: a long frame task would become a dropout, and the extra blocks of buffering add latency |
| Runtime SIMD dispatch, hand-written intrinsics | deferred, no longer ruled out: the owner now allows narrowly scoped `unsafe` for measured optimizations (coordinator workspace `AGENTS.md`, "Component unsafe budgets"). Candidates are the partitioned convolution and HRTF filtering hot loops once M2 benches exist. Conditions: auto-vectorized SoA measured first as the safe reference; a decision amending #18 and #32 with the results, exact sites and per-file counts; `std::arch` paths in a dedicated crate behind the safe DSP API; the same arithmetic order as the scalar path so the parity goldens (#7, #30) still pass; Miri on the scalar fallback and equivalence tests against it |
| Fixed-point or `f16` processing | precision loss in feedback filters and reverbs; parity with the goldens would break |
| Lower internal sample rate for distant voices only | resampling per voice costs more than it saves at these voice counts; 24 kHz is offered globally for the `Low` preset instead (O17) |
