# Changelog

All notable changes to this project are documented here. The format follows
[Keep a Changelog](https://keepachangelog.com/en/1.1.0/); the project follows
[SemVer](https://semver.org/) (before 1.0, a minor version may break the API).

## [Unreleased]

### Added

- Design: values from the material passport, sounds of new phenomena and in networked games, ways to trace rays, a ladder ruled by the developer (DECISIONS #61 to #64).
- Design of sound graphs, sounds built from DSP nodes with parameters (DECISIONS #60, milestone M6b).

## [0.0.1] - 2026-12-08

The repository foundation and the design (M0).

### Added

- Workspace: `pragma_audio_core`, `pragma_audio_parity` (layer 0); `pragma_audio_sofa`,
  `pragma_audio_assets`, `pragma_audio_device` (1); `pragma_audio_dsp` (2);
  `pragma_audio_acoustics`, `pragma_audio_synth` (3); `pragma_audio_mixer`, `pragma_audio_gpu`
  (4); the `pragma_audio` facade with features `acoustics`, `synth`, `sofa`, `assets`, `device`,
  `gpu` (5).
  Edition 2024, toolchain 1.99.0, MSRV 1.88, the ecosystem's lints.
- `AudioError`; `pragma_core` 1.1 re-exported.
- `deny.toml`, `layers.toml`, `tools/audit_workspace.py`; CI on Windows and Linux (fmt, clippy,
  tests, docs, each facade feature, MSRV, cargo-deny, audit).
- Design documentation:
  - architecture: domains and threads, the real-time exchange kit, clocks and scheduling,
    lifecycle, determinism, the mixer, DSP, acoustics, assets, devices, failure model;
  - the fork of steam-audio-rust: its measured defects, the rule fixing each, the slices;
    deviations from Steam Audio;
  - the coupling with the physics engine: a rigid-body base set, optional solver data,
    levels of physical sound, contact synthesis, timing, Doppler, media;
  - 2D games: the plane mapping, the offset listener, extruded geometry, 2D physics;
  - GPU acceleration on `pragma_rhi`: workloads, data flow, determinism, budget, failures, the
    RHI additions it needs;
  - performance: the optimization catalogue (O1–O45), memory and CPU budgets;
  - roadmap M0–M11, decision log #1–#59 (consolidated before implementation), contributing.
- License Apache-2.0 with NOTICE (Valve, libmysofa, Google SH, CIPIC).
