# Contributing

## Before a PR

```bash
cargo fmt --all
cargo clippy --workspace --all-targets --all-features -- -D warnings
cargo test --workspace --all-features
cargo doc --workspace --no-deps --all-features
python tools/audit_workspace.py .
cargo deny check
```

CI also runs, and you may want to locally when touching features or dependencies:

```bash
cargo hack clippy --workspace --each-feature --no-dev-deps -- -D warnings
cargo +1.88 test --workspace --all-features --all-targets   # MSRV
```

The parity suite needs upstream test data that is not committed; fetch it once (M1):

```bash
python tools/fetch_test_data.py
```

Fuzzing (`fuzz/`, nightly), benchmarks with the bench gate and semver checks (M10) join this list
in their milestones, with the same tools as pragma.core.

## Module contract

A new crate, module or effect is considered done when it has:

1. **A place in a layer**: an entry in `layers.toml`, dependencies only on lower layers.
2. **A typed error** for what its caller must decide: a `#[non_exhaustive]` enum via `thiserror`,
   converting into `AudioError`; no `unwrap`/`expect`/`panic!`/indexing. A failure during play is a
   reported degradation (DECISIONS #15), not an error.
3. **Tests**: unit tests, property tests for invariants against a naive oracle, the offline device
   for anything that sounds; for forked code, its parity tests at the slice's tolerance.
4. **Documentation**: `//!` in `lib.rs` and an example on every public type; `missing_docs` is clean.
5. **A benchmark** (`criterion`), if it is on the per-tick or per-block path; an optimization
   lands with the benchmark that shows it and the reset condition that keeps it correct
   (`docs/performance.md`).
6. **No allocation per steady-state tick or block**, if it runs every tick or block.

## Forked code

Follow `docs/fork.md` §4 for every slice of steam-audio-rust:

- Keep upstream's arithmetic order and module structure; add the fork header line to each file.
- Preconditions become checks in `try_new`; processing must not be able to fail.
- No `Mutex`, no `Arc<dyn Fn>`, no threads, no unbounded allocation (`docs/fork.md` §2).
- The slice's parity tests pass at its tolerance; a behaviour change is a row in
  `docs/deviations.md`; a numerical bug that changes the goldens is fixed in steam-audio-rust first
  (DECISIONS #6).

## GPU work

- Every GPU workload has a CPU implementation; the CPU one is the oracle its tests compare
  against, on WARP and lavapipe (`docs/gpu.md` §9).
- Something missing in `pragma_rhi` is added there first, as a minor release with its own
  decision record and tests (DECISIONS #59); no wgpu type is reached around the RHI.
- No floating-point atomics; accumulate in fixed point with ordered reductions (DECISIONS #57).

## The real-time path

Code reachable from `Mixer::render` (the mixer, the DSP effects' `process`, the synthesizer's
generators, the delay taps, the device loop) must
not allocate, free, lock, wait or call into the OS beyond the device and `Instant::now`
(DECISIONS #12). Data reaches it only through `pragma_audio_core::rt`. Anything it lets go of goes
to the graveyard. The allocation tests arm a counting allocator inside `render`; a failure there
is a bug, not a flake.

## `unsafe`

Forbidden everywhere (`#![forbid(unsafe_code)]`, DECISIONS #18). From M7 it is allowed only in
`pragma_audio_device`, for the operating-system interfaces. Allowing it anywhere else needs a
decision record first; then the crate goes into `unsafe_allowed` in `layers.toml`, every file
gets a budget in `[unsafe_budget]`, every block a `// SAFETY:` comment.

## Dependencies

- Pure Rust only (`deny.toml`). Before adding one, run `cargo tree -e build -i cc` and the audit.
- The version goes only into `[workspace.dependencies]`; in the crate, `{ workspace = true }`.
- Reach `pragma_core` through the workspace dependency (re-exported from `pragma_audio_core`), at the version the workspace pins (DECISIONS #2).
- A new dependency or an exception to the rules means a row in `DECISIONS.md`.

## Commits

[Conventional Commits](https://www.conventionalcommits.org/): `feat(mixer): ...`, `fix(dsp): ...`,
`docs: ...`, `ci: ...`, `refactor(acoustics): ...`. A breaking change is `feat(mixer)!: ...` plus
an entry in `CHANGELOG.md`.

Notable changes go under `## [Unreleased]` in `CHANGELOG.md` in the same PR.
