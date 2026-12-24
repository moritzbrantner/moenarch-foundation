# Release checklist

This checklist authorizes nothing by itself. Without an assigned release task,
do not create a release manifest or change package versions. Without the
complete authorization of steps 1 to 3, do not publish, tag, or release.

For a release:

1. Use a separate open release issue in this destination repository. Review
   its exact `releases/*.toml` manifest and only then apply `release:approved`.
2. Confirm repository, issue, immutable head, package names, versions, owners,
   manifest paths, dependency order, tags, optional GitHub Releases, required
   checks, and consumer evidence.
3. Commit the exact package source first, then add only its release manifest in
   the control commit. Put the exact control commit as
   `Release control head SHA: <sha>` and the manifest's digest as
   `Release manifest SHA-256: <digest>` in the issue body. If merging before
   publication, preserve both commits and authorize the exact post-merge head;
   do not squash or rebase away the `source_sha` ancestry and manifest-only diff.
4. Require a clean exact commit and run the ordered repository-wide
   `release-gate.toml` verification. A reduced gate recorded in the manifest of an
   earlier release does not replace it. The structural package gate and
   publisher use reviewed local patches for the exact candidate closure before
   publication; the publisher never passes those patches to `cargo publish`.
5. Run every manifest-declared candidate consumer check before publication.
   An explicitly empty list means no consumer result is required or claimed.
6. Publish only through
   `python3 scripts/publish_release.py --issue <N> --head <SHA>` from a clean
   checkout of the exact verified head; do not call Cargo publication by hand.
7. Confirm the hook pins Cargo to `crates-io`, publishes topologically, verifies
   each packaged checksum against the immutable registry version, creates each
   manifest-declared tag explicitly at `source_sha`, verifies that exact remote
   target, and only then creates the tag's manifest-declared GitHub Release.
   The exact control head remains the checkout and issue-authorization binding;
   it is never the package tag or Release target.
8. On failure, preserve published versions and resume from the first absent
   registry version. Never overwrite, delete, republish, or automatically yank.
9. Run isolated registry-only consumer checks and retain historical
   `rust-packages` compatibility/provenance source until every separately
   authorized destination, compatibility, rollback, and consumer gate passes.
   Its continued presence does not retain release authority there.
