# Agent instructions

Domain-neutral Rust packages for the Moenarch repositories. Read `CONTEXT.md` first. Before you change a package boundary or release metadata, also read `docs/PROVENANCE.md`, ADR 0012, the ownership map and the release plan in `docs/repository-split/`.

## Start

- Fresh machine, or a changed toolchain or environment contract: `bash scripts/codex-environment.sh setup`. Existing environment with changed dependencies: the same script with `maintenance`.
- Before implementation: `bash scripts/check-agent-readiness.sh`. [docs/CLEAN_CHECKOUT.md](docs/CLEAN_CHECKOUT.md#agent-environment) explains its disk floor and the cache paths.

## Boundaries

- Foundation depends on no capability, product or application repository. `rust-kernels` is the only upstream. Manifests contain no path that leaves this checkout and no Git dependency on a moving branch.
- CLI, server and WASM adapters stay thin and stay with the library they wrap. Removing one needs its own usage and semver decision.
- No Bun or npm surfaces here.
- A helper that several capability repositories copy belongs here once the copies agree. Differences in behaviour or error type are a decision for the owner, not something to smooth over.

## Code

- `lib.rs` of a library holds the module list and the public re-exports. Code lives in a module named after what it owns, and the re-export at the crate root is the public path.
- `surface.rs` is the JSON adapter: it parses requests, calls the library and shapes responses. Algorithms do not go into that file.
- These crates are published. A public path, trait impl, feature, serde name, error text or wasm32 availability changes only with a deliberate semver decision. Moving numerical code must not change evaluation order.
- Only `runtime-onnx/src/environment.rs` reads the ONNX Runtime environment variables. The crate README lists them.

## Source development and releases

- Ordinary work is source-first: consumers can validate an exact source revision before a release exists, and that evidence does not need registry verification. [docs/SOURCE_DEVELOPMENT.md](docs/SOURCE_DEVELOPMENT.md) has the setup. Do not add secrets, personal access tokens or an authenticated Git fallback so that hosted CI can reproduce a private workspace.
- Never publish, tag, release, bump a version or delete source from `rust-packages` to unblock a consumer. Version bumps belong to a dedicated release change.
- Publishing, tagging, releasing or removing that source needs all of this: an open issue **in this repository** with the label `release:approved`, and one checked manifest bound to the exact source head and the exact control head. An issue in another repository is a dependency record and authorizes nothing. Owning a package authorizes nothing either. Follow [docs/AGENT_DRIVEN_RELEASES.md](docs/AGENT_DRIVEN_RELEASES.md) and [docs/RELEASE_CHECKLIST.md](docs/RELEASE_CHECKLIST.md).

## Checks

Run the narrowest relevant package test while you work. Always run:

```bash
python3 scripts/check_repository_boundaries.py --check
python3 scripts/check_release_plan.py --check docs/repository-split/release-plan.json
python3 -m unittest discover -s scripts -p 'test_*.py'
```

Before handing over a pull request, run `bash scripts/check-fast.sh`. It is not merge or release evidence: the commands in `release-gate.toml` and the workspace CI are. For release work, also package every public crate with `cargo package -p <name> --locked`. Never weaken a check or report one you did not run as passing.

The `.harness/` profile is a draft. Its runs are optional and prove nothing until the maintainers activate it.

## Shared conventions

`conventions.json` selects modules from [`coding-agent-conventions`](https://github.com/moritzbrantner/coding-agent-conventions). No copy is kept here: read the rules that cover your change at the source, or list them with `coding-tooling conventions resolve`. This file wins where they conflict.
