# GPU acceleration

Status: **design** (M0). What the audio component runs on the GPU, how the results reach the
sound without ever making the output thread wait, how it stays deterministic and fault-tolerant,
and what `pragma_rhi` has to gain for it (DECISIONS #55–#59). Implemented in M9 by the crate
`pragma_audio_gpu` (layer 4) behind the facade feature `gpu` (off by default).

## 1. Principles

1. **Optional and additive.** Every GPU workload has a CPU implementation — the forked,
   parity-verified one — and the CPU path is always present and always correct. The GPU only
   makes work faster or bigger; a game without a GPU, a headless server, or a lost device sounds
   the same, at lower budgets.
2. **Never on the output thread's critical path.** The output thread never touches the GPU and
   never waits for it. GPU results arrive like background-job results (DECISIONS #26): as
   snapshots or as blocks scheduled ahead of their sample time, with a CPU fallback for when they
   are late.
3. **Second to the renderer.** Audio GPU work is time-sliced into small dispatches under a
   per-frame GPU budget that the engine sets; it yields first when the frame is GPU-bound.
4. **The CPU is the oracle.** Each kernel is verified against the CPU implementation, which is
   verified against Steam Audio's C++ goldens (DECISIONS #7).
5. **Deterministic by construction where possible**, and outside the deterministic mode where not
   (§5).

## 2. Workloads

| # | Workload | Why the GPU | Latency need | Fallback | Stage |
|---|---|---|---|---|---|
| W1 | **Baking**: reflections at probes, path visibility between probes, probe generation | millions of rays per level; the largest absolute win (*est.* 10–50× over the CPU pool) | none (editor, build tools, background at load) | the CPU baker | M9a |
| W2 | **Real-time reflections**: ray tracing, energy-field accumulation | 4 096 rays × 16 bounces per source per job → many more sources and rays, or a shorter `indirect_period` | one job per `indirect_period` (100 ms) | the CPU job; the last good result | M9a |
| W3 | **IR reconstruction and partitioning**: energy fields → IRs (noise shaping), FFT partitions for the convolution mixer | FFT-heavy per source, embarrassingly parallel | with W2 | the CPU reconstructor | M9a |
| W4 | **Long-tail convolution**: the part of the reflection IR after `gpu_tail_start` (0.15 s, the hybrid head) up to 2 s, in large partitions | full convolution reverb at the CPU cost of hybrid; the tail is needed only after its delay, so GPU latency is hidden | ≤ `gpu_tail_start` − one tick | the hybrid's parametric tail, kept running muted as a standby and crossfaded in when a block is late | M9b |
| W5 | **Occlusion at scale**: direct-path rays for thousands of emitters | above ~1 000 emitters per tick the CPU budget is exceeded | one tick (results apply the next tick) | the CPU direct simulator, fewer emitters | M9b |
| W6 | **Impact render-ahead**: a modal impact's ring-out is fully determined at its onset, so its tail after the first `cpu_onset` (20 ms) can be rendered on the GPU and spliced in | debris storms with hundreds of simultaneous impacts | the onset is CPU; the tail ≥ 20 ms later | the CPU modal bank at fewer modes (ladder) | after 1.0 |

A workload runs either on the GPU or on the CPU, never both: while W2 runs on the GPU, the CPU
reflections job is not launched (still one producer in flight, DECISIONS #26); on a GPU failure
the next CPU job is launched at once.

What never goes to the GPU: the mixer, per-voice HRTF and effects, the first part of any sound —
everything whose deadline is the next block.

## 3. Data flow

```
 game side, task audio.gpu (after audio.indirect; owns the GPU device)        GPU (own pragma_rhi device)
 ────────────────────────────────────────────────────────────────────         ─────────────────────────
 poll fences and readbacks of earlier submissions ◄──────────────────────────  results in readback buffers
   finished reflection IRs → IrExchange buffers (as the CPU job's would)
   finished tail blocks    → the tail return ring (sample-stamped)
 if the GPU budget of this frame allows:
   upload deltas: listener, sources, instance transforms, geometry version
   take tail input blocks from the tail send ring (written by the output thread)
   record slices: trace (≤ 1 ms each) → accumulate → reconstruct → FFT partition ──►  dispatches
   submit; arm readbacks
```

- **Residency.** The acoustic scene (BVH or acceleration structures, materials) is uploaded when
  it is built or swapped (DECISIONS #39); per job only small deltas are uploaded. Rebuilds and
  refits run as their own sliced submissions.
- **The tail rings** (W4) are part of the exchange kit (architecture §3.1): the output thread
  writes the reflection mix's Ambisonic sends into a send ring of preallocated blocks and reads
  sample-stamped tail blocks from a return ring; it never waits — a block that is not there at
  its sample time is replaced by the muted standby parametric tail with a short crossfade.
- **Device ownership.** By default `pragma_audio_gpu` creates its own compute-only `pragma_rhi`
  device on the adapter the engine chooses, driven by the `audio.gpu` task (pragma_rhi's devices
  have one owner at a time). Its loss, hang or overload is isolated from the renderer's device.
  An engine may instead lend the renderer's device: audio's slices are then recorded as tasks of
  the renderer's `CommandGraph` in the frame (shared geometry memory, no second context), at the
  price of sharing its fate.

## 4. Kernels

- **Ray traversal**: a compute BVH traversal over the forked BVH's layout (bounded depth, a fixed
  stack per invocation, DECISIONS #31) works on every adapter, software ones included; hardware ray
  queries over acceleration structures are used when the adapter and `pragma_rhi` support them
  (RHI addition A1), with the same results up to tie-breaking (§5). The developer chooses among CPU, compute and hardware, or
  leaves it to `Auto`, which takes compute only where it is measured to be faster (DECISIONS #63).
- **Energy fields**: rays write per-workgroup partial sums; an ordered reduction pass combines them
  (§5). Shapes and bins as the CPU's (time bins × 3 bands × SH channels).
- **Reconstruction**: Steam Audio's reconstructor per source and channel with noise generated from
  counter-based RNG streams `(seed, job, source, channel)`; FFT in compute (radix-2/4 Stockham,
  sizes the convolution mixer needs).
- **Tail convolution**: uniformly partitioned in large blocks (8 192 frames), frequency-domain
  delay line on the GPU; the CPU convolution covers the head as today (non-uniform partitioning
  split across devices).
- **Shaders**: Slang, compiled through `pragma_rhi`'s pipeline cache on the executor at startup
  (prewarm, DECISIONS #51).

## 5. Determinism

- **Integer accumulation.** Energy is accumulated in fixed point (`i32`, scaled per bin with a
  bounded per-workgroup count, so no overflow) and reduced in a fixed order; integer sums do not
  depend on scheduling, so the same GPU gives bit-identical energy fields every run. No floating
  point atomics anywhere.
- **Fixed work decomposition**: workgroups by ray index ranges independent of the adapter's size;
  RNG by counter, never by invocation order.
- **Across GPUs and drivers** results differ in the last bits (transcendentals, FMA), and between
  hardware ray queries and compute traversal in ties. So with `deterministic = true` (DECISIONS
  #22) the CPU path is used, unless `gpu_in_replay` is set: then GPU outputs are recorded as
  measured inputs and a replay uses the record.

## 6. Budget and scheduling (DECISIONS #58)

- The developer sets the share of audio, the engine hands it over as `GpuBudget` per frame (default 1 ms of GPU time, DECISIONS #64), measured with timestamp
  queries (RHI addition A2); slices are sized so a dispatch stays under 1 ms (far below driver
  timeouts) and the frame's slices under the budget. When the renderer reports itself GPU-bound,
  audio's budget halves; at zero only W4's standby path plays.
- Work is prioritized W4 (deadline) > W2/W3 (period) > W5 > W1 (background).
- A GPU ladder mirrors the CPU's (#19): rays per job, sources, tail length, then off.

## 7. Failure model

| Failure | Reaction |
|---|---|
| No adapter, feature missing, init fails | GPU off for the session; CPU paths; reported |
| Device lost (driver reset, TDR) | every pending result dropped; CPU paths at once; a new device with backoff (1 s doubling to 1 min); geometry re-uploaded; after 3 losses in 10 minutes the GPU stays off for the session |
| A result late beyond its deadline | W2/W3: last good result kept (as a late CPU job); W4: the standby tail; W5: CPU results of the previous tick |
| A kernel produces non-finite or implausible values (energy beyond the emitted) | the result is discarded and counted; 3 in a row → that workload falls back to the CPU and is re-validated against it once |
| GPU memory exhausted | the workload's budget shrinks (fewer sources, shorter tail); allocation failures are errors of the upload, never of a tick |
| Pipeline compilation fails | that workload stays on the CPU; reported with the shader's diagnostic |

## 8. What `pragma_rhi` gains (planned upstream work, DECISIONS #59)

Each lands in `pragma_rhi` first, as a minor release with its own decision record, validation and
tests (as the renderer's RHI additions do):

The last column is of the time of wgpu, which `pragma_rhi` 2.0 no longer has; A2, A3 and A5 to A8 are to be checked against 2.0 before M9.

| # | Addition | Why | wgpu basis (history) |
|---|---|---|---|
| A1 | Acceleration structures (BLAS per mesh, TLAS with instances, build and refit) and ray queries in compute shaders | hardware ray tracing for W1, W2, W5 | `EXPERIMENTAL_RAY_QUERY` |
| A2 | Timestamp queries inside passes, resolved and read back without blocking | the GPU budget (§6) | `TIMESTAMP_QUERY`, `TIMESTAMP_QUERY_INSIDE_PASSES` |
| A3 | `dispatch_workgroups_indirect` with validation | ray counts decided on the GPU (bounces terminating early) | core |
| A4 | Subgroup operations (optional) | faster reductions and FFT | `SUBGROUP` |
| A5 | Readback polling that never blocks and reports completion per submission | the `audio.gpu` pump | exists as asynchronous readback; a `try_` form if missing |
| A6 | Compute-only devices without a surface, several per adapter, each with its own loss reporting | isolation of the audio device | core |
| A7 | Recording into another component's `CommandGraph` frame (lending a device) | the shared-device mode (§3) | `pragma_rhi`'s existing graph recording |
| A8 | The null backend validates these commands (it does not execute compute) | headless tests of the recording logic | — |

GPU kernels are tested on real software adapters in CI — lavapipe,
as `pragma_rhi`'s golden images are — against the CPU oracle.

## 9. Verification

- Parity: each kernel against the CPU implementation on lavapipe (energy fields
  `peak_relative(1e-4)`, IRs `peak_relative(1e-4)`, occlusion exact except documented ties).
- Determinism: the same GPU gives bit-identical energy fields across runs and thread counts.
- Deadlines: a stalled or slowed GPU (a fake device that delays readbacks) never produces a click or
  a gap — W4 crossfades to the standby tail.
- Fault injection: device loss at every stage of the pump, compilation failure, non-finite output.
- Budget: with a busy renderer frame, audio's GPU time stays within `GpuBudget` (timestamps).
- Benchmarks: rays per second (compute and hardware), bake time of the reference level, tail
  convolution cost per second of audio.
