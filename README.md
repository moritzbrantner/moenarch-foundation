# moenarch-foundation

`moenarch-foundation` is the domain-neutral Rust foundation for Moenarch projects. It contains reusable runtime, jobs, media/time, audio contract, data, math, tensor, graph, geometry, signal, and vector packages plus their focused Rust CLI, server, and WASM adapters.

This repository was bootstrapped as a clean copy from `moritzbrantner/rust-packages`; see [docs/PROVENANCE.md](docs/PROVENANCE.md). For the Rust packages assigned to `moenarch-foundation`, this repository is now the canonical source, test, issue, version, and release authority. Historical copies in `rust-packages` are compatibility/provenance material, not a competing implementation or release source.

## Source development

Normal implementation work may be validated by downstream repositories against an exact foundation source revision before a crates.io release exists. Consumers keep registry coordinates in their manifests and use the managed source-development configuration provided by `coding-tooling`; publishing remains a separate release task.

See [docs/SOURCE_DEVELOPMENT.md](docs/SOURCE_DEVELOPMENT.md).

## Purpose and boundary

The machine-readable purpose, owned capabilities, explicit exclusions,
consumers, bootstrap and Pages status live in [`.repository.toml`](.repository.toml).
Capability and product repositories consume Foundation; the boundary check
rejects any dependency from Foundation into them. Pages is not applicable: this
repository has no site. See [docs/CLEAN_CHECKOUT.md](docs/CLEAN_CHECKOUT.md).

## Clean-checkout verification

A fresh clone verifies without any sibling repository or source-development
mode:

```bash
cargo fetch --locked
bash scripts/check-clean-checkout.sh
```

## Local verification

```bash
bash scripts/check-fast.sh
```

This is the inner loop. The full gate that CI and releases use is the command
list in [`release-gate.toml`](release-gate.toml).

Ownership does not itself authorize publication. Publishing, tagging, or removing historical source still requires the destination-local release manifest/gates and the exact task authority described in [docs/AGENT_DRIVEN_RELEASES.md](docs/AGENT_DRIVEN_RELEASES.md).
