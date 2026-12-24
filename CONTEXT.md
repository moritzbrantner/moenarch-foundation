# Repository context

This is the domain-neutral foundation layer of the Moenarch Rust ecosystem. It must not depend on NLP, audio-analysis implementation, visual-analysis, spatial-analysis, application, prototype, Bun/npm, or compatibility-facade repositories. That boundary is declared in
`.repository.toml` and enforced by `scripts/check_repository_boundaries.py`
(see `docs/CLEAN_CHECKOUT.md`).

The workspace owns the packages recorded in
`docs/repository-split/package-ownership.json` (the 60 extraction packages and
`moenarch-math-geometry-3d`) and in
`docs/repository-split/post-extraction-package-ownership.json`. Public crate
names are retained from the extraction commit. Core libraries should stay
composable and adapters should remain thin wrappers around their named library.

Canonical ownership has cut over for every package in the foundation ownership
inventory. This repository is the sole authority for source changes, tests,
issues, version selection, release manifests, and future publication of those
packages. Historical copies may remain in `moritzbrantner/rust-packages` for
compatibility and provenance, but physical presence there does not confer
source or release authority.

Ownership is not publication authorization. Every release still requires the
destination-local issue, exact manifest, immutable-head binding, packaging,
registry, and consumer gates documented in `docs/AGENT_DRIVEN_RELEASES.md`.
