# Repository guidelines

Read [the Rust standard](docs/RUST.md) before editing Rust and follow
[the local checks](docs/development.md). Keep changes within this workspace.
The [crate map](docs/architecture.md) describes each public interface.

## Boundaries

- Give a new subsystem a focused crate. Keep command parsing, output and exit
  codes in `ncmdump-cli`. Keep the API clients, conversion library and C ABI
  usable independently. Preserve the binary name and invocation aliases.
- Keep login user-confirmed. Never print credentials, read other apps' private
  stores or pass secrets on the command line. Preserve the last verified session
  on cancellation or failure. Do not use a real account in tests.
- Keep stdout machine-readable in JSON mode. Send diagnostics to stderr.
  Stage downloads, verify completeness, reject previews and preserve existing
  outputs. Only remove a source after explicit user opt-in and successful conversion.
- Keep platform bridges behind their target gates. Document unsafe invariants
  at the FFI boundary, preserve symbol names and keep panics out of C calls.

## Core tests

Extend a representative Rust test for a command contract, session replacement,
local conversion, file integrity, FFI ownership or an API exchange with a fake
peer. Keep the suite offline. Avoid help-text and terminal-layout snapshots.

## Verification and publication

- Enumerate the exact changed Rust files. Use the pinned `rustfmt` with
  `skip_children=true` on those files only. Never format the workspace.
- Run locked tests for callers, first-party `clippy --no-deps` with warnings
  denied and the documentation check. On the shared Mac use the
  [huacnlee/cargo](https://github.com/huacnlee/cargo) on PATH, with the
  pinned rustc and no target directory overrides. Check disk and compilers
  before each build, serialize with StaticFlow and keep 30 GB free.
- Review the diff here. Commit this repository first. Push, tag, release and
  updating the StaticFlow gitlink each require the appropriate authorization.
  Verify the published default branch and CI before advancing a parent gitlink.
