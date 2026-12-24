# Agent-driven releases

This guide applies only to explicitly assigned release or distribution work. Ordinary implementation is source-first: a missing registry version is not an implementation blocker when a consumer can validate an exact foundation source revision. Do not invoke this procedure merely to unblock feature work or turn a consumer change into a publication wave.

Version bumps, registry publication, tags, and registry-only consumer proof begin in a dedicated release task after the source graph has been validated. Source-mode evidence does not weaken any release authorization, packaging, provenance, or registry-only gate below.

`moritzbrantner/moenarch-foundation` is the canonical source and release
authority for its checked package inventory. Historical copies in
`rust-packages` are compatibility/provenance-only and must not be published as
competing package source. This ownership statement grants no publication
authority; the destination-local gates below remain mandatory.

`docs/repository-split/release-plan.json` is a non-publishing inventory of the
extraction: `publish` is false for every package, tags are absent, and
`release_issue` is null. Neither it nor any issue about it authorizes a release.

## Destination-local authorization

A future release starts with a separate open issue in
`moritzbrantner/moenarch-foundation`. The issue must carry `release:approved`
and its checked TOML manifest must bind this repository, the issue number, and
an exact 40-character source commit. The issue body must contain
`Release control head SHA: <sha>` for the exact publication/control commit and
`Release manifest SHA-256: <digest>` for the checked manifest's exact bytes.
Both lines are revalidated before every release effect. An issue in
`rust-packages` or another repository cannot authorize this publisher.

Publication first verifies the exact head using the ordered commands in
`release-gate.toml` (CI runs the same gate). Once CI is green, the owner or the
coding agent runs `python3 scripts/publish_release.py --issue <N> --head <SHA>`
from a clean checkout of that exact head. Calling the publisher without the
issue and head bindings fails before external access.

## Exact manifest

Release manifests are checked as `releases/*.toml`. The manifests already there
are records of finished releases. A manifest uses schema v1:

```toml
schema_version = 1
repository = "moritzbrantner/moenarch-foundation"
issue = 123
source_sha = "0123456789abcdef0123456789abcdef01234567"
registry = "crates.io"
dependency_order = ["example-core"]
expected_tags = ["example-core-v1.2.3"]
required_checks = ["cargo metadata --format-version 1 --no-deps"]
required_consumer_checks = ["scripts/check_example_consumer.sh"]

[[packages]]
name = "example-core"
version = "1.2.3"
owner = "moritzbrantner/moenarch-foundation"
manifest_path = "crates/example/example-core/Cargo.toml"
dependencies = []
tag = "example-core-v1.2.3"

[[github_releases]]
tag = "example-core-v1.2.3"
title = "Release example-core 1.2.3"
notes = "Reviewed release notes."
```

`dependency_order`, the `packages` array, and package dependencies must agree
with Cargo metadata. `expected_tags` must exactly match package tags, and tags
use `<package>-v<version>`. `github_releases` is optional; every declared
release must refer to a unique declared tag. New manifests bind the exact
`release-gate.toml` gate. Issue-specific historical manifests retain the gate
reviewed for that issue even after the recurring repository gate changes.
`required_consumer_checks` may be empty when the destination release issue
explicitly removes consumer verification. Declared consumer commands run again
before publication. Unknown fields fail closed.

## Source commit and control commit

The source and manifest use two commits to avoid a self-referential commit
hash: first commit the exact release source, then add only the release manifest
in a second commit. `source_sha` names the first commit. Publication runs from
the second commit's exact verified head, and the hook requires the only path
changed between those commits to be the selected manifest. It therefore proves
the package source is exactly `source_sha` while the manifest is itself checked
at the exact publication head. Identical manifest bytes on another control
commit are not authorized: that commit needs its own exact control-head line in
the still-open destination issue.

The control head is publication authority, not a release artifact target.
Every manifest-declared annotated tag explicitly targets `source_sha`, and its
GitHub Release identifies that same source through the already-pushed tag. A
local or remote tag at the control head is therefore an immutable conflict,
even though that head is the required clean checkout for publication.

When a release PR must merge before publication, preserve the two release
commits with a merge strategy that leaves `source_sha` as an ancestor of the
final control head and leaves only the selected manifest changed between them.
Authorize the exact post-merge control head and manifest digest. Do not squash
or rebase the two commits after writing the manifest: rewriting can remove the
recorded source ancestor or combine source and manifest. If either SHA changes,
stop and prepare a new source commit followed by a manifest-only control commit,
then update the issue authorization and rerun verification before any effect.

## In-repo dependency requirements

Since issue #171 (owner decision 2026-12-01), published packages require their
in-repo siblings with caret `^major.minor` ranges (for example
`moenarch-runtime-core = "0.2"`), not exact `=X.Y.Z` pins, so Cargo can unify
one version of each sibling across consumers; `Cargo.lock` still pins the exact
build. The publisher rejects any other requirement on an in-repo path
dependency. Dependencies hidden behind a workspace `[patch]` keep their exact
`=version` rule so publication can prove the registry has that version.
Historical release contracts (issue #17 and earlier waves) describe the exact
pins that were in force when they published.

## Publisher guarantees

Before its first publishing effect, the hook validates the clean checkout,
repository, exact head, open issue and label, exactly one matching checked
manifest, repository ownership, Cargo package/version/manifest identity,
crates.io eligibility, dependency order, registry state and package checksum,
tags, and existing GitHub Releases. It packages every candidate for the
explicit `crates-io` Cargo registry before publication. A temporary local
`[patch.crates-io]` covering the reviewed wave lets downstream archives verify
before their dependencies exist on the registry; it never changes tracked
manifests and is not passed to `cargo publish`.

Immediately before every publish, tag creation, tag push, and GitHub Release
creation, the hook freshly revalidates the exact checkout and re-fetches the
destination-local issue, including its open state, `release:approved` label,
and exact manifest digest. Revocation stops before the next effect.

Registry-present versions are skipped only after their exact non-yanked record
is verified. Present versions must form a dependency-ordered prefix. The hook
publishes from the first absent version, stops at the first failure, and waits
for each immutable crates.io version before continuing. It refreshes and
validates the entire dependency-ordered registry prefix before each publish.
Only after every package is freshly registry-verified does it create or resume
manifest-declared tags. Registry, local and remote tag state are refreshed
before tag effects. Each tag is created explicitly at `source_sha`, its local
target is verified, destination-local control-head authority is refreshed, and
only then is the tag pushed and its remote source target verified. Before a
GitHub Release effect, the hook again refreshes the registry and verifies the
remote tag still targets `source_sha`; it then refreshes control-head authority,
creates the Release with the existing tag, and verifies both the remote source
target and Release metadata. Exact concurrent desired state reconciles
idempotently, while yanked/checksum/tag-target/release-metadata conflicts stop
without retrying publication, tag push, or release creation. Existing tags and
releases must exactly agree, so reruns can resume but can never overwrite,
delete, republish, infer, or automatically yank anything. Cargo credentials
remain in Cargo's normal credential mechanism and must never be printed or
copied into repository files.

Removal of historical compatibility/provenance source from `rust-packages`
remains a later gate after registry-only consumer evidence. Its continued
presence does not retain or restore release authority there.
