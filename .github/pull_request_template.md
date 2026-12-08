## What and why

<!-- Briefly: what changes and which roadmap milestone / task it closes. -->

## Checklist

- [ ] `cargo fmt`, `clippy -D warnings`, `cargo test` pass locally
- [ ] `python tools/audit_workspace.py .` is clean
- [ ] New public items are documented, with a doctest example
- [ ] Tests: unit / property tests for invariants, offline device
- [ ] No heap allocation added to a steady-state tick or audio block
- [ ] No `unsafe` outside crates listed in `unsafe_allowed` (`layers.toml`), every block with `// SAFETY:`
- [ ] A new dependency or exception is recorded in `DECISIONS.md`
- [ ] `CHANGELOG.md` is updated (for notable changes)
- [ ] Forked code: the slice's parity tests pass at the tolerance of `docs/fork.md`; every behaviour change is in `docs/deviations.md`
- [ ] Nothing on the real-time path allocates, locks, waits or can panic (DECISIONS #12)
