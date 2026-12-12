# Development and CI

Use Rustup in the workspace root. [rust-toolchain.toml](../rust-toolchain.toml)
pins stable Rust, Clippy and rustfmt. The minimum supported compiler is declared
separately in [Cargo.toml](../Cargo.toml). Keep the workspace on its declared
edition. Use Python 3.11+ to exercise CI selection.

## Local verification

On the StaticFlow host, set `CARGO_TARGET_DIR` to
`$HOME/static-flow-data/cargo-target/ncmdump-rs` on macOS or
`/mnt/wsl/data4tb/static-flow-data/cargo-target/ncmdump-rs` on WSL. Check
the volume with `df -h` and check `pgrep -af 'cargo|rustc|trunk|ld|lld|mold'`
before each build. Inspect `ps -axo pid,comm` on macOS. Wait for other Rust
builds to finish. Standalone installations can use their normal Cargo target.

List edits with `git status --short`. For each changed Rust file run
`rustfmt --edition 2024 --config skip_children=true path/to/file.rs`, then
repeat with `--check`. Use the actual file path and avoid workspace formatters.

```bash
python3 -B scripts/ci_affected.py self-test
cargo clippy --locked --workspace --no-deps --all-targets --all-features --jobs 4 -- -D warnings
cargo test --locked --workspace --all-features --jobs 4
RUSTDOCFLAGS="-D warnings" cargo doc --locked --workspace --all-features --no-deps --jobs 4
```

Tests must use temporary output and synthetic inputs. Keep live sign-in, music
downloads and the operator's saved login outside CI.

## What runs

[Syntax Check](../.github/workflows/syntax-check.yml) compares the checked-out
commit to the event base. It checks formatting on edited files and selects
directly affected packages for Clippy. Tests and Linux rustdoc include all
workspace callers. Shared inputs, unknown files and unavailable revisions
select every package. Documentation-only changes still exercise the selector.
Pushes to `main` and pull requests run on Linux, macOS and Windows when code
changes. Only the default branch saves Rust caches. New commits cancel stale
pull request runs.

To inspect selection without compiling, run
`BASE_SHA=HEAD^ HEAD_SHA=HEAD CI_AFFECTED_DRY_RUN=1 python3 -B scripts/ci_affected.py detect`.
A manual run with no comparison SHA checks the entire workspace. The separate
[release workflow](../.github/workflows/release.yml) builds locked CLI and FFI
packages only for a version tag or an explicit release dispatch.
