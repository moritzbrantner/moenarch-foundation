#!/usr/bin/env bash
# Candidate consumer gate for the issue #173 caret republish (0.2.1).
#
# Builds and runs a registry-shaped consumer of the four candidates beside
# moenarch-model-runtime 0.2.0. The candidates and their published siblings are
# patched to their exact source so the candidates' caret requirements resolve
# against it; search-kernels resolves from crates.io. The graph must resolve one
# moenarch-runtime-core, which the published 0.2.0 versions (runtime-core
# =0.2.1) could not do beside model-runtime 0.2.0 (runtime-core =0.2.2).
set -euo pipefail

repository_root=$(git rev-parse --show-toplevel)
consumer_manifest="$repository_root/scripts/fixtures/caret_republish_consumer/Cargo.toml"
scratch_root=${TMPDIR:-/tmp}
patch_config=$(mktemp "$scratch_root/moenarch-caret-republish-patches.XXXXXX.toml")

cleanup() {
  case "$patch_config" in
    "$scratch_root"/moenarch-caret-republish-patches.*.toml)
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
    moenarch-media-core "$repository_root" crates/media/media-core \
    moenarch-numbers-core "$repository_root" crates/data/numbers-core \
    moenarch-runtime-core "$repository_root" crates/runtime/runtime-core \
    moenarch-tensor-data "$repository_root" crates/data/tensor-data \
    moenarch-model-runtime "$repository_root" crates/runtime/model-runtime \
    moenarch-vector-analysis-core "$repository_root" crates/vector/vector-analysis-core \
    moenarch-math-linear "$repository_root" crates/math/math-linear \
    moenarch-math-sparse-data "$repository_root" crates/math/math-sparse-data \
    moenarch-vector-analysis-index "$repository_root" crates/vector/vector-analysis-index
} >"$patch_config"

if [[ "${1:-}" == "--generate-lockfile" ]]; then
  cargo generate-lockfile --manifest-path "$consumer_manifest" --config "$patch_config"
  exit 0
fi

export CARGO_TARGET_DIR=${CARGO_TARGET_DIR:-"$repository_root/target"}
cargo run \
  --locked \
  --quiet \
  --manifest-path "$consumer_manifest" \
  --config "$patch_config"

echo "caret republish candidate consumer passed"
