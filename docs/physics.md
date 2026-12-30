# Physics coupling

Status: **design** (M0). The sound of this component is physical: what is heard is computed
from the same world the physics engine simulates — its geometry and materials shape the
propagation, its contacts make the sounds, its motion makes Doppler, its media change the speed
and the colour of sound. This document is the contract between the audio component and the
physics engine (DECISIONS #33–#54): what audio needs, in what form, at what rate, under which
threading and determinism rules. It is written so that the physics component can be designed
against it.

**The physical sound scales with the physics** (DECISIONS #41). The physics engine's advanced
solvers — fracture, fluids, soft bodies, FEM modal analysis, atmosphere and wind — are enabled by
the developer only where a game needs them; a plain rigid-body world must already sound right.
So audio asks for a small **base set** that any rigid-body engine has, treats everything else as
optional, and models each sound phenomenon at **levels** (§1.1): the level in effect is the lowest
of what the developer asks for, what the physics currently provides, and what the build
contains — and the CPU quality ladder may lower it further at run time.

The physics component of the ecosystem does not exist yet. Its name is assumed here to be
`pragma.component-physics` (crate `pragma_physics`). Audio never depends on it directly: the
contract is a set of plain-data types and two traits in this workspace (§2), implemented by a
bridge crate `pragma_audio_physics` (layer 6, M8). Any other physics engine can implement the
same traits.

## 1. What audio needs from physics

**Base** is what any rigid-body engine has with no advanced solver enabled; audio requires only
this. **Opt.** is optional engine functionality; **Solver** comes only from an advanced solver the
developer enabled. A missing optional need never fails anything: it caps the levels that use it
(§1.1).

| # | Need | Source | Used for | Rate | Form |
|---|---|---|---|---|---|
| N1 | **Ray queries** against collision geometry, dynamic bodies included: closest hit (distance, normal, material id, body id) and any hit, in **batches** | Base | occlusion, transmission, reflections, pathing validation, probe generation | direct: every tick, ~256 emitters × 1–64 rays; reflections: ~65k rays per background job | `AcousticRayTracer` (§2.2) |
| N2 | **An immutable query snapshot** that stays valid while physics keeps stepping | Opt. (without it: the bridge's BVH mirror, §2.2) | reflections and pathing run in the background over several ticks (#26) | taken every `indirect_period` (100 ms) | `AcousticRayTracer + Send + Sync + 'static`; static geometry shared (`Arc`), dynamic bodies as copied poses |
| N3 | **An acoustic filter** on queries: which colliders take part in acoustics (no triggers, no sensors; optional acoustic-only proxies; thin shapes like fences or foliage marked as partial) | Base | correct occlusion | static | a collision group / flag on colliders |
| N4 | **Material ids** on every hit and contact (the physics engine's own material ids). The properties behind them — absorption, scattering, transmission, and density, Young's modulus, Poisson ratio, loss factor, roughness for synthesis — are audio's `AcousticMaterial` table, authored per game with class presets (DECISIONS #53) | Base | propagation (Steam Audio materials), contact synthesis | static | `MaterialId` (§2.1) |
| N5 | **Contact events**: begin / persist / end per body pair, with contact point(s), normal, normal impulse, relative normal velocity, tangential (slip) velocity, relative angular velocity, material ids, body ids, and the **time inside the step** | Base: bodies, materials, point, normal, impulse; Opt.: slip and angular velocities, time inside the step | impact, sliding, scraping, rolling sounds | every physics step (sub-steps aggregated) | `ContactEvent` (§2.1) |
| N6 | **Body kinematics**: position, orientation, linear and angular velocity of bodies that carry emitters or the listener, at the previous and the current step | Base | moving emitters, Doppler, motion sounds, interpolation between steps | every tick | `BodyState` |
| N7 | **Media volumes**: water and other fluids (and their density, temperature), and the medium at a point | Solver (fluids) | speed of sound, absorption and filtering under water; transitions between media | static + changes | `MediumVolume`, `medium_at(point)` |
| N8 | **Atmosphere**: temperature, humidity, pressure (global or per zone); wind velocity at a point | Solver (atmosphere, wind); global values may come from game settings instead | air absorption (ISO 9613-1), speed of sound, wind noise at the listener | per tick (slow) | `Atmosphere` |
| N9 | **Structural events**: fracture (pieces, energy, material), constraint break, deformation of soft bodies and cloth (energy rate) | Solver (fracture, soft bodies, cloth); constraint breaks are Base | breaking, cracking, creaking, cloth rustle | per step | `StructuralEvent` |
| N10 | **Geometry change notifications**: static geometry added, removed, destroyed (with region), with a version | Base (when geometry can change) | rebuilding the acoustic scene, invalidating baked data | on change | `GeometryChange` |
| N11 | **Joint state**: relative angular velocity and load of hinges and sliders | Base (rigid joints) | door creaks, squeaking mechanisms | per tick | in `StructuralEvent::Joint` |
| N12 | **Fluid events**: splashes (entry velocity, displaced volume), bubbles, flow speed at a point | Solver (fluids) | water sounds | per step | `FluidEvent` |
| N13 | **Modal data per shape**: vibration modes (frequency, damping, gain per surface point), precomputed by the physics asset pipeline (FEM modal analysis) | Solver (FEM / modal analysis, or an offline asset step) | physically exact impact timbre; without it audio uses an analytic model of the shape (§4.2) | static, per shape asset | `ModalModel` asset |
| N14 | **Collider shapes** of sounding bodies: shape type (sphere, box, capsule, cylinder, convex, mesh), dimensions, mass | Base | analytic modal models (contact level 2), the effective mass of impacts | on creation | `BodyShape` in `BodyState` |
| N15 | **Penetration and ricochet**: point, material, energy lost, passed or bounced | Solver (Physis S26) | hits through walls, whining ricochets | per step | `StructuralEvent` |
| N16 | **Electricity**: discharge (ends, energy), current through a body | Solver (S25) | crackle, hum | per step | `ElectricEvent` |
| N17 | **Fire**: burning power by place | Solver (S9) | roar and crackle of fire | per tick, merged by place | `FireSource` |
| N18 | **Weather**: rate and kind of precipitation, lightning (time, path, energy) | Solver (S22) or game settings | rain on the materials it falls on, thunder after its travel time | per tick (slow) | in `Atmosphere`, `LightningEvent` |
| N19 | **Surface state** of a contact: wet, ice, snow | Solver (S24) | steps in a puddle, on snow and ice | per contact | optional field of `ContactEvent` |

**A world that follows a server** (DECISIONS #62) gives N5 from contacts it finds itself, for sound and looks only, and N9 from
the breaks the server sent. **A recording** gives the events stored in it.

What audio does **not** need from physics: forces back into the world (sound pressure does not
move bodies), collision response tuned for audio, or a separate acoustic mesh pipeline — the
collision geometry *is* the acoustic geometry, with N3 to exclude what should not count — nor
acoustic constants for materials: those are audio's table (#53), so a rigid-body solver never
needs to know a Young's modulus.

### 1.1 Levels of physical sound (DECISIONS #41)

Each phenomenon has levels; 0 is always "off". A level is available when its needs are met; the
cost column is per active sound or per tick.

| Phenomenon | Level 1 — simple | Level 2 — physical | Level 3 — full | Needs (from level) | Cost |
|---|---|---|---|---|---|
| Occlusion & transmission | one ray, binary occlusion, fixed loss | raycast occlusion, transmission through the hit materials (3 bands) | volumetric occlusion, adaptive rays (#46) | N1 N3 N4 (1–3) | 1 → 64 rays per emitter per tick |
| Room acoustics | reverb zones: a parametric reverb per zone volume (no rays) | real-time reflections from the geometry and materials | + baked probes, pathing around obstacles | zone volumes from the game or physics volumes tagged as acoustic zones (1); N1 N4 and N2 or the bridge's BVH mirror (2); probes, baked or generated at load, and N10 (3) | ~0 → background job |
| Motion | positions interpolated per block, no Doppler | propagation delay line: arrival time and Doppler | — | N6 | one fractional delay per voice |
| Medium | fixed air (Steam Audio's 340 m/s and coefficients) | atmosphere: speed of sound, ISO 9613-1 absorption (global, from settings or N8) | media volumes (water), boundary losses, local atmosphere | — (1); settings or N8 (2); N7 (3) | per change, not per sound |
| Contact sounds | recorded clips per material pair, gain and choice from the impulse | analytic modal synthesis from collider shape, size and material | FEM modes from shape assets | N5 base (1); N14 and the material table (2); N13 (3) | a clip voice → 8–32 modes × 2 bodies |
| Sliding & rolling | looped clips, gain and pitch from slip speed | friction and rolling synthesis into the bodies' modes, stick-slip | — | N5 slip / angular velocity | one voice per contact pair |
| Event timing | at the tick start, constant latency (jitter up to one step) | at the event's time inside the step, sample-accurate | — | N5 time (2) | — |
| Structure | clip bursts on fracture and constraint breaks | modal impacts per piece, creaks from joint load | soft-body and cloth sounds from deformation energy | N9 base (1); N9 pieces, N11 (2); N9 deformation (3) | bounded by the contact budget |
| Fluids | splash clips from entry speed | bubble synthesis (Minnaert), flow noise | — | N12 | bounded by the contact budget |
| Wind | noise from the listener's own speed through still air | wind noise from the listener's speed relative to the global wind | from the local wind field | N6 (1); settings or N8 (2); N8 field (3) | one voice |
| Penetration | clip by material | modal impact by energy, ricochet tone from the speed | — | N15 | bounded by the contact budget |
| Electricity | clip for each discharge | synthesis from energy and length, hum from current | — | N16 | bounded by the contact budget |
| Fire | loop, gain from power | noise and crackle from power and material | — | N17 | one voice per merged source |
| Rain, thunder | loops, clip with delay | rain by the materials around the listener, thunder along the path | — | N18; N1 (2) | a few voices |

**Resolution.** `PhysicalSoundSettings` holds the requested level per phenomenon, or a preset —
`Auto` (default: the highest the physics provides), `Minimal`, `Standard`, `Full`. The bridge
reports `PhysicsCapabilities` (which optional needs are present) with every `PhysicsFrame`, so a
solver the developer switches on or off at run time is followed. The effective level is

```
effective = min(requested, supported_by(capabilities), supported_by(build features))
runtime   = quality_ladder(effective)          // may only lower it (DECISIONS #19)
```

and is re-resolved when either input changes, applied at a tick: new sounds use the new level,
running ones finish at theirs (no switch inside a sound). `AudioReport` states for each phenomenon
the requested and effective level and what capped it ("contact sounds: requested 3, effective 2:
no modal data"). Build features cap too: without `synth`, contact, structure and fluid sounds stop
at level 1 and wind at 0; without `acoustics`, occlusion stops at 0 and room acoustics at 1
(reverb zones use the DSP crate's parametric reverb, no rays).

**What a plain rigid-body world gets** (base set only, `Auto`): occlusion and transmission at 3,
room acoustics at 2 through the bridge's BVH mirror (3 with probes), motion at 2 (Doppler), medium
at 2 from settings, contact sounds at 2 (analytic modal synthesis), sliding and rolling at 1 (2
when the engine reports slip and angular velocities), timing at 1 (2 with sub-step times),
structure at 1. Physical, with no advanced solver enabled.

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
    pub capabilities: PhysicsCapabilities, // which optional needs this frame carries (§1.1)
    pub discontinuous: bool,              // load, teleport, time jump (§5)
}

bitflags! {                               // sketch; the real type is a plain struct of bools
    pub struct PhysicsCapabilities: u32 {
        const SNAPSHOTS = …; const SUBSTEP_TIMES = …; const SLIP_VELOCITY = …;
        const ANGULAR_VELOCITY = …; const MODAL_MODELS = …; const FRACTURE = …; const SOFT_BODIES = …; const MEDIA = …;
        const ATMOSPHERE = …; const WIND_FIELD = …; const FLUID_EVENTS = …; const JOINT_LOAD = …;
    }
}

pub struct ContactEvent {
    pub phase: ContactPhase,              // Begin | Persist | End
    pub bodies: [BodyId; 2],
    pub materials: [MaterialId; 2],
    pub point: Vec3, pub normal: Vec3,    // world space; normal from body 0 to body 1
    pub normal_impulse: f32,              // N·s over the step (Begin: the impact impulse)
    pub normal_velocity: f32,             // m/s, approaching speed
    pub slip_velocity: Option<Vec3>,      // m/s, relative tangential velocity (SLIP_VELOCITY)
    pub relative_angular_velocity: Option<Vec3>, // rad/s, rolling (ANGULAR_VELOCITY)
    pub time: Option<f32>,                // seconds after `step_time` (SUBSTEP_TIMES)
    pub points: u8,                       // manifold size (area proxy)
}

pub struct BodyState {
    pub body: BodyId,
    pub pose: [Transform; 2],             // previous and current step
    pub velocity: [Vec3; 2], pub angular_velocity: [Vec3; 2],
    pub mass: f32, pub shape: BodyShape,  // N14: shape type and dimensions
}

pub struct AcousticMaterial {             // audio's table, keyed by the physics material id (#53)
    pub class: MaterialClass,             // preset family: Metal, Wood, Stone, Glass, …
    pub absorption: [f32; 3], pub scattering: f32, pub transmission: [f32; 3],   // propagation
    pub density: f32, pub youngs_modulus: f32, pub poisson_ratio: f32,          // synthesis
    pub loss_factor: f32, pub roughness: f32,
    pub impact_clips: Option<ClipSetId>,  // recorded layer (§4.4); level 1 uses it alone
}
```

All of it validated at the door like `AudioCommands` (#11): non-finite values, unknown ids,
negative impulses are rejected per event and counted. A field that is `None` (or a section that
is empty) is never an error: it is exactly what `capabilities` says, and caps the levels (§1.1).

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
 physics.step ─► physics.events ─► audio.physics ─► audio.apply ─► audio.direct ─► audio.indirect ─► audio.publish
 (writes world)  (PhysicsFrame)    contacts → voices, (commands,    live rays on     every period:      params,
                                   bodies → emitters, async results) the physics     take a snapshot    commands
                                   media, atmosphere,                world           (N2 or mirror),    → mixer (RT)
                                   geometry version                                  spawn the job
```

- The ordering is declared through resources (pragma.core #22): audio reads `PhysicsWorld` and
  `PhysicsFrame` only after `physics.events`; a missing order fails at `build()`.
- The physics step runs at its fixed rate (e.g. 60 Hz with sub-steps); events carry their time
  inside the step (N5), so audio places them on the sample clock regardless of the tick rate (§4.1).
- Audio never writes physics resources.
- A contact creates its transient emitters in `audio.physics`; `audio.direct` simulates them in
  the same tick and `audio.publish` starts the voice, so a contact's first block is already
  occluded correctly. The scheduling latency (#42) covers this path.

## 4. What audio does with it

### 4.1 Time: from physics steps to samples (M6, DECISIONS #35)

An event at physics time `t` starts at sample `now + (t − tick_start_time) / time_scale × rate +
event_latency` on the sample clock of DECISIONS #42, with `event_latency` a fixed delay (one tick
by default) and `time_scale` the game's slow-motion factor (1 normally; while paused, physics
events do not arrive). A constant delay keeps the *relative*
timing of events exact — a burst of collisions keeps its rhythm, a bouncing ball its accelerando —
which is what the ear notices; jitter would be audible, a constant 16 ms is not. Kinematics are
interpolated between the previous and current `BodyState` per block.

Each subsection below describes the highest level of its phenomenon; the lower levels of §1.1 are
the same pipeline with stages left out (a clip instead of the modal bank, the tick start instead
of the event time, a zone reverb instead of rays).

### 4.2 Contact sound synthesis (`pragma_audio_synth`, M6, DECISIONS #34)

```
ContactEvent ─► audio.physics: classify, cull, merge ─► one voice per contact pair
   Begin, or Persist with an impulse spike     → Impact: one-shot
   Persist with slip_velocity > v_slide        → Sliding: continuous, parameters per tick
   Persist with rolling, slip ≈ 0               → Rolling: continuous, parameters per tick
   End                                          → release (fade, ring-out of the modes)

voice = excitation ─► modal resonator banks of BOTH bodies ─► each from its own radiator: a transient
                                                              emitter attached to the body (#48)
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
- **Budget**: at most `max_contact_voices` (32) contact voices with up to two radiators each, from
  their own preallocated slots and a pool of `max_transient_emitters` (64) (#48), ranked by energy at the listener
  (energy × distance attenuation × occlusion from the emitters' last direct results); per body pair
  a minimum retrigger interval (20 ms) and a merge of events within one tick; modes per body
  capped (`max_modes`, 32), and lowered on the quality ladder (32 → 16 → 8 → recorded layer only).
- **Determinism**: noise generators seeded from `(seed, body pair, contact begin tick)`.

### 4.3 Structural, fluid, joint sounds (M6; levels in §1.1)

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
  farther sources clamp it and keep the Doppler from velocities). Steam Audio has neither. The
  taps per path, the undelayed convolution send and the memory tiers are DECISIONS #43.
- **Speed of sound and air absorption from the atmosphere** (N8): `c = 331.3 · √(1 + T/273.15)`
  in air; air absorption per band from ISO 9613-1 (temperature, humidity, pressure) instead of
  Steam Audio's fixed coefficients; recomputed when the atmosphere changes.
- **Media** (N7): the listener's medium sets the global speed of sound and an absorption filter
  (under water: c ≈ 1480 m/s, strong high-frequency loss); a source in another medium than the
  listener is heard through the boundary with a transmission loss from the impedance mismatch of
  the two media; a medium boundary is an acoustic surface for rays.
- **Wind** (N8): wind noise at the listener from the relative air velocity (listener velocity
  minus wind), a synth generator on the non-spatial bus; wind does not bend propagation (a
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
| A solver is switched off at run time (capabilities shrink) | levels re-resolved at the next tick; running sounds finish at their level; reported, never an error |
| The engine reports a capability but sends invalid or empty data for it | the events are rejected and counted; after 60 ticks without valid data the capability is treated as absent until it recovers |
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
- **Levels**: a stub physics with the base set only renders every phenomenon at its expected
  levels; each optional capability toggled on and off at run time, at random ticks, never
  produces an error, a click or a stuck voice; every preset × every capability set resolves to the
  levels of the §1.1 table (an exhaustive table test).

## 7. 2D physics (DECISIONS #54)

A 2D physics engine implements the same contract through its bridge; audio's core stays 3D.

| Contract item | 2D |
|---|---|
| Positions, normals, velocities (N5, N6) | lifted to the plane by the bridge (`Plane2D::lift`: side view `(x, y) → (x, y, 0)`, top-down `(x, y) → (x, 0, −y)`), scaled by `units_per_meter`; angular velocity is the scalar about the plane normal |
| Ray queries (N1) | the bridge casts 2D rays in the plane against segments and polygons (occlusion), or hands the extruded scene to the forked BVH (`GeometryDesc::extrude_2d`, used for reflections in a slab between floor and ceiling) |
| Collider shapes (N14) | circle → disc, box and convex polygon → plate (thickness `shape_thickness`, default a tenth of the smaller side), edge or chain → bar, capsule → bar with round ends |
| Contacts, fracture, fluids (N5, N9, N12) | as in 3D, lifted; a 2D contact has one or two points |
| Media and zones (N7, room acoustics level 1) | 2D volumes extruded like the geometry |

The levels of §1.1 apply unchanged; a 2D rigid-body engine provides the same base set.
