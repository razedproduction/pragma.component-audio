# Physics coupling

Status: **design** (M0). The sound of this component is physical: what is heard is computed
from the same world the physics engine simulates — its geometry and materials shape the
propagation, its contacts make the sounds, its motion makes Doppler, its media change the speed
and the colour of sound. This document is the contract between the audio component and the
physics engine (DECISIONS #33–#40): what audio needs, in what form, at what rate, under which
threading and determinism rules. It is written so that the physics component can be designed
against it.

The physics component of the ecosystem does not exist yet. Its name is assumed here to be
`pragma.component-physics` (crate `pragma_physics`). Audio never depends on it directly: the
contract is a set of plain-data types and two traits in this workspace (§2), implemented by a
bridge crate `pragma_audio_physics` (layer 6, M8). Any other physics engine can implement the
same traits.

## 1. What audio needs from physics

Priority **P0** is needed for the physical sound to exist at all, **P1** for it to be complete,
**P2** improves it.

| # | Need | Prio | Used for | Rate | Form |
|---|---|---|---|---|---|
| N1 | **Ray queries** against collision geometry: closest hit (distance, normal, material id, body id) and any hit, in **batches** | P0 | occlusion, transmission, reflections, pathing validation, probe generation | direct: every tick, ~256 emitters × 1–64 rays; reflections: ~65k rays per background job | `AcousticRayTracer` (§2.2) |
| N2 | **An immutable query snapshot** that stays valid while physics keeps stepping | P0 | reflections and pathing run in the background over several ticks (#26) | taken every `indirect_period` (100 ms) | `AcousticRayTracer + Send + Sync + 'static`; static geometry shared (`Arc`), dynamic bodies as copied poses |
| N3 | **An acoustic filter** on queries: which colliders take part in acoustics (no triggers, no sensors; optional acoustic-only proxies; thin shapes like fences or foliage marked as partial) | P0 | correct occlusion | static | a collision group / flag on colliders |
| N4 | **Materials** with an acoustic section: absorption (3 bands), scattering, transmission (3 bands) for propagation; density, Young's modulus, Poisson ratio, loss factor, surface roughness for synthesis | P0 | propagation (Steam Audio materials), contact synthesis | static, by material id | `AcousticMaterial` table (§2.1) |
| N5 | **Contact events**: begin / persist / end per body pair, with contact point(s), normal, normal impulse, relative normal velocity, tangential (slip) velocity, relative angular velocity, material ids, body ids, and the **time inside the step** | P0 | impact, sliding, scraping, rolling sounds | every physics step (sub-steps aggregated) | `ContactEvent` (§2.1) |
| N6 | **Body kinematics**: position, orientation, linear and angular velocity of bodies that carry emitters or the listener, at the previous and the current step | P0 | moving emitters, Doppler, motion sounds, interpolation between steps | every tick | `BodyState` |
| N7 | **Media volumes**: water and other fluids (and their density, temperature), and the medium at a point | P1 | speed of sound, absorption and filtering under water; transitions between media | static + changes | `MediumVolume`, `medium_at(point)` |
| N8 | **Atmosphere**: temperature, humidity, pressure (global or per zone); wind velocity at a point | P1 | air absorption (ISO 9613-1), speed of sound, wind noise at the listener | per tick (slow) | `Atmosphere` |
| N9 | **Structural events**: fracture (pieces, energy, material), constraint break, deformation of soft bodies and cloth (energy rate) | P1 | breaking, cracking, creaking, cloth rustle | per step | `StructuralEvent` |
| N10 | **Geometry change notifications**: static geometry added, removed, destroyed (with region), with a version | P1 | rebuilding the acoustic scene, invalidating baked data | on change | `GeometryChange` |
| N11 | **Joint state**: relative angular velocity and load of hinges and sliders | P2 | door creaks, squeaking mechanisms | per tick | in `StructuralEvent::Joint` |
| N12 | **Fluid events**: splashes (entry velocity, displaced volume), bubbles, flow speed at a point | P2 | water sounds | per step | `FluidEvent` |
| N13 | **Modal data per shape**: vibration modes (frequency, damping, gain per surface point), precomputed by the physics asset pipeline (FEM modal analysis) | P2 | physically exact impact timbre; without it audio uses an analytic model of the shape (§4.2) | static, per shape asset | `ModalModel` asset |

What audio does **not** need from physics: forces back into the world (sound pressure does not
move bodies), collision response tuned for audio, or a separate acoustic mesh pipeline — the
collision geometry *is* the acoustic geometry, with N3 to exclude what should not count.

## 2. The contract in code (`pragma_audio_core::physics`, `pragma_audio_acoustics`)

### 2.1 Plain data (layer 0, M1)

```rust
// Sketch.
pub struct PhysicsFrame<'a> {             // filled by the bridge once per tick, after the physics step
    pub tick: Tick,
    pub step_time: f64,                   // seconds at the start of this tick's steps
    pub step_duration: f32,               // the tick's simulated duration
    pub bodies: &'a [BodyState],          // only bodies with emitters or the listener
    pub contacts: &'a [ContactEvent],
    pub structural: &'a [StructuralEvent],
    pub fluids: &'a [FluidEvent],
    pub atmosphere: Atmosphere,
    pub geometry_version: u64,            // bumps on N10 changes
}

pub struct ContactEvent {
    pub phase: ContactPhase,              // Begin | Persist | End
    pub bodies: [BodyId; 2],
    pub materials: [MaterialId; 2],
    pub point: Vec3, pub normal: Vec3,    // world space; normal from body 0 to body 1
    pub normal_impulse: f32,              // N·s over the step (Begin: the impact impulse)
    pub normal_velocity: f32,             // m/s, approaching speed
    pub slip_velocity: Vec3,              // m/s, relative tangential velocity at the point
    pub relative_angular_velocity: Vec3,  // rad/s (rolling)
    pub time: f32,                        // seconds after `step_time`: sub-step accuracy
    pub points: u8,                       // manifold size (area proxy)
}

pub struct AcousticMaterial {             // one table, indexed by the physics material id
    pub absorption: [f32; 3], pub scattering: f32, pub transmission: [f32; 3],   // propagation
    pub density: f32, pub youngs_modulus: f32, pub poisson_ratio: f32,          // synthesis
    pub loss_factor: f32, pub roughness: f32,
    pub impact_clips: ClipSetId,          // optional recorded layer (§4.4)
}
```

All of it validated at the door like `AudioCommands` (#11): non-finite values, unknown ids,
negative impulses are rejected per event and counted.

### 2.2 Ray queries (layer 3, M4)

Steam Audio's `RayTracer` trait (forked, `docs/fork.md` S14) becomes `AcousticRayTracer`, reworked:

```rust
// Sketch.
pub trait AcousticRayTracer: Send + Sync {
    /// Closest hits of a batch. Batches are coherent (same origin or direction family), at most
    /// `RAY_BATCH` (64) rays; lengths are equal by type (`RayBatch`), so there is nothing to panic on.
    fn closest_hits(&self, batch: &RayBatch, hits: &mut HitBatch);
    fn any_hits(&self, batch: &RayBatch, occluded: &mut OcclusionBatch);
    fn version(&self) -> u64;             // geometry version the answers come from
}
```

- **Two implementations**: the forked BVH of `pragma_audio_acoustics` (geometry handed in by the
  game; for games without physics, for tools and for baking) and the physics bridge (geometry =
  the physics world's colliders filtered by N3).
- **Requirements on an implementation** (the bridge's tests check them): no allocation per call,
  no locks shared with the physics step, deterministic answers (ties broken by body id, then
  triangle index), `Hit.material` an index into the `AcousticMaterial` table, safe to call from
  any pool worker concurrently.
- **Live vs snapshot**: `audio.direct` (in the tick, after the physics step) queries the live world
  through `&dyn AcousticRayTracer` borrowed from the physics resource. The background job gets an
  owned snapshot (N2). If the physics engine cannot provide snapshots, the bridge keeps a
  forked-BVH mirror of the static colliders (rebuilt on N10, off the frame) plus the dynamic
  bodies' poses as instanced meshes: slower to update, always correct.

## 3. In the frame graph

```
 physics.step ──► physics.events ──► audio.physics ──► audio.apply ──► audio.direct ──► audio.publish
 (writes world)   (writes PhysicsFrame)  (reads PhysicsFrame,           (reads world:      │
                                          writes AudioWorld:             live rays)        ▼
                                          contacts → synth voices,                     mixer (RT)
                                          bodies → emitters, media,
                                          geometry changes)
```

- The ordering is declared through resources (pragma.core #22): audio reads `PhysicsWorld` and
  `PhysicsFrame` only after `physics.events`; a missing order fails at `build()`.
- The physics step runs at its fixed rate (e.g. 60 Hz with sub-steps); events carry their time
  inside the step (N5), so audio places them on the sample clock regardless of the tick rate (§4.1).
- Audio never writes physics resources.

## 4. What audio does with it

### 4.1 Time: from physics steps to samples (M6, DECISIONS #35)

An event at physics time `t` starts at sample `(t − tick_start_time) × rate + event_latency`,
with `event_latency` a fixed delay (one tick by default). A constant delay keeps the *relative*
timing of events exact — a burst of collisions keeps its rhythm, a bouncing ball its accelerando —
which is what the ear notices; jitter would be audible, a constant 16 ms is not. Kinematics are
interpolated between the previous and current `BodyState` per block.

### 4.2 Contact sound synthesis (`pragma_audio_synth`, M6, DECISIONS #34)

```
ContactEvent ─► audio.physics: classify, cull, merge ─► one voice per contact pair
   Begin, or Persist with an impulse spike     → Impact: one-shot
   Persist with slip_velocity > v_slide        → Sliding: continuous, parameters per tick
   Persist with rolling, slip ≈ 0               → Rolling: continuous, parameters per tick
   End                                          → release (fade, ring-out of the modes)

voice = excitation ─► modal resonator banks of BOTH bodies ─► each from its own emitter (body)
          impact:  Hertz contact force pulse (duration from stiffness and impact speed:
                   hard and fast = short and bright, soft = dull)
          sliding: noise shaped by the surface roughness and slip speed, stick-slip bursts
          rolling: low-passed roughness noise at the rolling speed
```

- **Modal model** of a body: the modes of its shape asset (N13) if present; otherwise an analytic
  model from the collider's shape and size (bar, plate, shell, box: frequency ratios of the
  shape family scaled by size, material stiffness and density) — physical, cheap, no asset work.
  Damping from the material's loss factor; gains from the contact point.
- **Energy and loudness**: the excitation energy is the impact's kinetic energy
  (`½ · m_eff · v²` from the impulse and velocity), so loudness follows physics, not a hand-tuned
  curve; a global `contact_gain` calibrates the absolute level.
- **Budget**: at most `max_contact_voices` (32) contact voices, ranked by energy at the listener
  (energy × distance attenuation × occlusion from the emitters' last direct results); per body pair
  a minimum retrigger interval (20 ms) and a merge of events within one tick; modes per body
  capped (`max_modes`, 32), and lowered on the quality ladder (32 → 16 → 8 → recorded layer only).
- **Determinism**: noise generators seeded from `(seed, body pair, contact begin tick)`.

### 4.3 Structural, fluid, joint sounds (M6, P1–P2)

Fracture: a burst of impacts on the new pieces' modal models plus a broadband crack whose energy
is the fracture energy. Constraint break: a single impact on both bodies. Joints: stick-slip
excitation from relative angular velocity and load into the bodies' modes (creaks). Splashes:
a bubble-resonance model (Minnaert frequency from bubble radius) driven by entry velocity and
volume. All go through the same voice budget.

### 4.4 Recorded layers

Synthesis is the base; a material pair may add recorded clips (`impact_clips`), picked by energy
and varied per event, mixed over the modal sound. A game can choose clips only (cheapest), modal
only (fully physical) or both, per material.

### 4.5 Propagation from physics (M4–M6, DECISIONS #36–#38)

- **Geometry**: the physics colliders through `AcousticRayTracer` (§2.2); materials from the
  `AcousticMaterial` table; dynamic bodies (doors, vehicles, debris) occlude by their current pose.
- **Propagation delay and Doppler**: each voice runs through a fractional delay line of
  `distance / c`, smoothly varying, so arrival time and Doppler shift follow motion physically
  (no separate pitch-shift hack). The delay is capped (`max_propagation_delay`, 1 s ≈ 343 m;
  farther sources clamp it and keep the Doppler from velocities). Steam Audio has neither.
- **Speed of sound and air absorption from the atmosphere** (N8): `c = 331.3 · √(1 + T/273.15)`
  in air; air absorption per band from ISO 9613-1 (temperature, humidity, pressure) instead of
  Steam Audio's fixed coefficients; recomputed when the atmosphere changes.
- **Media** (N7): the listener's medium sets the global speed of sound and an absorption filter
  (under water: c ≈ 1480 m/s, strong high-frequency loss); a source in another medium than the
  listener is heard through the boundary with a transmission loss from the impedance mismatch of
  the two media; a medium boundary is an acoustic surface for rays.
- **Wind** (N8): wind noise at the listener from the relative air velocity (listener velocity
  minus wind), a synth generator on the non-spatial bus; wind does not bend propagation (P2: a
  later extension may add it to the delay of each path).

### 4.6 Geometry changes (M4, DECISIONS #39)

A `GeometryChange` bumps the version. Direct queries see the change at once (live world).
The background reflections of the old version are kept until a job over the new version finishes
(no gap in reverb). Baked reflections and paths inside a destroyed region are marked stale and
replaced by real-time simulation there until rebaked.

## 5. Failure model of the coupling

| Failure | Reaction |
|---|---|
| A contact event flood (an avalanche of debris: thousands per tick) | culled to `max_contact_events` (1024) by energy *before* classification; merged per pair; counted (`culled_contacts`) — cost stays bounded |
| Invalid physics data (NaN, unknown ids) | the event or body state is rejected and counted; the emitter keeps its last valid pose |
| The physics engine provides no snapshot (N2) | the bridge's BVH mirror (§2.2) |
| A query implementation panics | the task or job fails as any other: last results kept, quarantine after 3 (architecture §10) |
| Physics paused or running slower than real time | audio keeps playing; contact voices ring out; Doppler from interpolated velocities only |
| Physics time jumps (load, teleport) | `PhysicsFrame` flagged discontinuous: delay lines and Doppler reset without sweeps, contact voices released |

## 6. Verification

- **Contract tests** in the bridge: determinism of queries, no allocation per call, thread safety
  under `parallel_for`, snapshot stays valid while the world steps.
- **Synthesis**: modal frequencies of analytic shapes against closed-form values; energy scaling
  (twice the impact energy → +3 dB); identical PCM for identical event streams on 1 and N workers.
- **Timing**: a scripted bouncing-ball event stream renders onsets at the expected samples
  (± 1 sample) at any tick rate.
- **Doppler**: a source passing at 30 m/s produces the analytic frequency shift within 0.5 %.
- **Stress**: 10 000 contacts per tick for 60 s: bounded audio-task time, zero underruns.
