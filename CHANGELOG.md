# Changelog

## Unreleased

- Pin the workspace toolchain and check affected packages on Linux, macOS and Windows. See [development](docs/development.md) for local verification.

- Add interactive NetEase sign-in with a macOS WebKit window or a terminal QR code. Validate account changes before saving them.
- Accept multiple search terms, pages, official NetEase resource links and short command aliases. Add album and artist lookups.
- Add JSON results, shell completions, separate lyric files and `fetch` for a complete song directory. Preserve existing outputs and report incomplete downloads and conversion errors.
- Keep the original CLI names, including `login --check`. Migrate scripts that parse human-readable output to `--json`.

## v0.1.0

Initial release.

- Core library (`ncmdump`): NCM file parsing, AES/RC4 decryption, metadata extraction, cover art embedding
- CLI (`ncmdump-cli`): batch conversion with directory traversal, output directory, and source removal options
- C FFI (`ncmdump-ffi`): `CreateNeteaseCrypt`, `Dump`, `FixMetadata`, `DestroyNeteaseCrypt` — shared and static library builds
- CI/CD: GitHub Actions for syntax check and cross-platform release (Linux musl, macOS, Windows)
