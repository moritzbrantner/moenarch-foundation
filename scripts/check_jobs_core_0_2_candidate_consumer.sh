#!/usr/bin/env bash
# Candidate consumer gate for the issue #171 jobs-core 0.2.0 release.
#
# Builds and runs a registry-shaped consumer of the exact candidate source. It
# uses the jiff::Timestamp API, checks that new timestamps serialize as RFC 3339
# UTC strings, and that chrono-era 0.1 strings still deserialize. Only
# jobs-core is patched; its workspace path dependency runtime-core follows the
# exact source at its already published version, and everything else resolves
# from crates.io. The publisher separately verifies the packaged archive.
set -euo pipefail

repository_root=$(git rev-parse --show-toplevel)
consumer_manifest="$repository_root/scripts/fixtures/jobs_core_0_2_consumer/Cargo.toml"
scratch_root=${TMPDIR:-/tmp}
patch_config=$(mktemp "$scratch_root/moenarch-jobs-core-0-2-patches.XXXXXX.toml")

cleanup() {
  case "$patch_config" in
    "$scratch_root"/moenarch-jobs-core-0-2-patches.*.toml)
      unlink -- "$patch_config"
      ;;
    *)
      echo "refusing to remove unexpected patch config: $patch_config" >&2
      ;;
  esac
}
trap cleanup EXIT

{
  echo '[patch.crates-io]'
  printf '"%s" = { path = "%s/%s" }\n' \
    moenarch-jobs-core "$repository_root" crates/jobs/jobs-core
} >"$patch_config"

export CARGO_TARGET_DIR=${CARGO_TARGET_DIR:-"$repository_root/target"}
cargo run \
  --locked \
  --quiet \
  --manifest-path "$consumer_manifest" \
  --config "$patch_config"

echo "jobs-core 0.2.0 candidate consumer passed"
