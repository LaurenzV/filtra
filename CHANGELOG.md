# Changelog

All notable changes to the crates of filtra are documented in this file. The crates are released
together and share one version.

## [0.1.1] - 2026-12-06

### Added

- `filtra::Plan`, which plans a filter without applying it and reports how many buffers for
  intermediate images it needs and how large the largest one is.

### Fixed

- `feConvolveMatrix` with `preserveAlpha` no longer scales `bias` by alpha twice.

## [0.1.0] - 2026-11-22

The first release of `filtra`, `filtra_types`, `filtra_kernels` and `filtra_core`, implementing the
filter effects of [Filter Effects Module Level 1](https://drafts.fxtf.org/filter-effects-1/) on the
CPU, with SIMD kernels for NEON, AVX2 and WebAssembly.

[0.1.1]: https://github.com/LaurenzV/filtra/compare/v0.1.0...v0.1.1
[0.1.0]: https://github.com/LaurenzV/filtra/releases/tag/v0.1.0
