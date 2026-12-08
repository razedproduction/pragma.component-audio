# Changelog

All notable changes to this project are documented here. The format follows
[Keep a Changelog](https://keepachangelog.com/en/1.1.0/); the project follows
[SemVer](https://semver.org/) (before 1.0, a minor version may break the API).

## [Unreleased]

### Added

- Design: physical sound coupled with the physics engine (`docs/physics.md`, DECISIONS #33–#40):
  what audio needs from physics (ray queries and snapshots, acoustic materials, contacts with
  sub-step times, kinematics, media, atmosphere, structural and fluid events, geometry changes),
  the contract types and the `AcousticRayTracer` trait, contact sound synthesis, sample-accurate
  event timing, propagation delay and Doppler, ISO 9613-1 air absorption, media, the bridge crate.
- `pragma_audio_synth` (layer 3) and the facade feature `synth`.
- Design: physical sound scales with the physics (DECISIONS #41): a rigid-body base set is all
  audio requires; every phenomenon has levels 0–3 resolved from the developer's request, the
  physics' reported capabilities and the build features (`docs/physics.md` §1.1).

### Changed

- Layers: `pragma_audio_mixer` moves to 4 (it plays synthesized voices), the facade to 5, the
  bridges to 6. Roadmap: M6 is now "Physical sound"; devices, bridges, hardening and 1.0 move to
  M7–M10. DECISIONS #1 amended by #33 (synthesis is in scope).

## [0.0.1] - 2026-12-08

The repository foundation and the design (M0).

### Added

- Workspace: `pragma_audio_core`, `pragma_audio_parity` (layer 0); `pragma_audio_sofa`,
  `pragma_audio_assets`, `pragma_audio_device` (1); `pragma_audio_dsp` (2);
  `pragma_audio_acoustics`, `pragma_audio_mixer` (3); the `pragma_audio` facade with features
  `acoustics`, `sofa`, `assets`, `device` (4). Edition 2024, toolchain 1.99.0, MSRV 1.88, the
  ecosystem's lints.
- `AudioError`; `pragma_core` 1.1 re-exported.
- `deny.toml`, `layers.toml`, `tools/audit_workspace.py`; CI on Windows and Linux (fmt, clippy,
  tests, docs, each facade feature, MSRV, cargo-deny, audit).
- Documentation: README, architecture (the design), the fork plan of steam-audio-rust with its
  measured defects, deviations, roadmap, decision log #1–#32, contributing. License Apache-2.0
  with NOTICE.
