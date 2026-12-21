#!/usr/bin/env bash
set -euo pipefail

root="$(git rev-parse --show-toplevel)"
cd "$root"

artifact_dir="$root/.artifacts/performance-smoke"
target_dir="$root/target/performance-smoke"
candidate_target_dir="$target_dir/candidate-$(git rev-parse HEAD)"
measurement_dir="$target_dir/measurements"
mkdir -p "$artifact_dir" "$target_dir"

# The Iai-Callgrind runner must exactly match the library version a revision
# locks, so baseline and candidate may need different runners.
iai_runner_version() {
  awk '/^name = "iai-callgrind-runner"$/ { getline; gsub(/version = |"/, ""); print; found = 1; exit }
       END { exit !found }' Cargo.lock 2>/dev/null
}

use_locked_iai_runner() {
  local version install_root
  version="$(iai_runner_version)" || return 0
  install_root="${IAI_RUNNER_CACHE:-$HOME/.cache/iai-callgrind-runner}/$version"
  if [[ ! -x "$install_root/bin/iai-callgrind-runner" ]]; then
    cargo install iai-callgrind-runner --version "$version" --locked --root "$install_root" >&2
  fi
  export IAI_CALLGRIND_RUNNER="$install_root/bin/iai-callgrind-runner"
}

{
  printf 'repository=%s\n' "$(git remote get-url origin 2>/dev/null || printf unknown)"
  printf 'candidate=%s\n' "$(git rev-parse HEAD)"
  printf 'baseline=%s\n' "${PERF_BASE_SHA:-none}"
  printf 'rustflags=%s\n' "${RUSTFLAGS:-}"
  printf 'cargo_target_dir=%s\n' "$target_dir"
  printf 'candidate_target_dir=%s\n' "$candidate_target_dir"
  printf 'iai_callgrind_home=%s\n' "$measurement_dir"
  printf 'cargo_lock_sha256=%s\n' "$(sha256sum Cargo.lock | cut -d' ' -f1)"
  printf 'profile=bench (Cargo optimized benchmark profile)\n'
  rustc -vV
  cargo -V
  valgrind --version
  printf 'iai-callgrind-runner=%s\n' "$(iai_runner_version || printf none)"
  uname -srm
} > "$artifact_dir/fingerprint.txt"

# Each suite has independent Callgrind groups and evidence logs.
packages=(moenarch-vector-analysis-core moenarch-numbers-core moenarch-math-geometry-3d)
bench_paths=(
  crates/vector/vector-analysis-core/benches/performance_smoke.rs
  crates/data/numbers-core/benches/performance_smoke.rs
  crates/math/math-geometry-3d/benches/performance_smoke.rs
)
base_sha="${PERF_BASE_SHA:-}"
baseline_dir=""
if [[ -n "$base_sha" ]]; then
  base_sha="$(git rev-parse --verify "$base_sha^{commit}")"
  baseline_target_dir="$target_dir/baseline-$base_sha"
  printf 'baseline_target_dir=%s\n' "$baseline_target_dir" >> "$artifact_dir/fingerprint.txt"
  worktree_parent="$(mktemp -d)"
  baseline_dir="$worktree_parent/base"
  cleanup() {
    git worktree remove --force "$baseline_dir"
    rmdir "$worktree_parent"
  }
  git worktree add --detach "$baseline_dir" "$base_sha" >/dev/null
  trap cleanup EXIT
  if ! cmp -s rust-toolchain.toml "$baseline_dir/rust-toolchain.toml"; then
    # Callgrind counts from different compilers are not comparable. A toolchain change is an
    # automatic baseline transition: measure the candidate alone and record the transition.
    printf '%s\n' "::warning::Benchmark toolchain transition: rust-toolchain.toml differs from baseline $base_sha; measuring the candidate only."
    printf 'baseline_transition=toolchain\n' >> "$artifact_dir/fingerprint.txt"
    base_sha=""
  else
    sha256sum "$baseline_dir/Cargo.lock" > "$artifact_dir/baseline-lock.sha256"
  fi
fi

for index in "${!packages[@]}"; do
  package="${packages[$index]}"
  bench_path="${bench_paths[$index]}"
  suite_artifacts="$artifact_dir/$package"
  mkdir -p "$suite_artifacts"
  sha256sum "$bench_path" > "$suite_artifacts/workload.sha256"
  if [[ -n "$base_sha" ]] && git cat-file -e "$base_sha:$bench_path" 2>/dev/null; then
    # Changed workloads cannot be compared as if they were equivalent.
    git show "$base_sha:$bench_path" > "$suite_artifacts/baseline-workload.rs"
    if ! cmp -s "$bench_path" "$suite_artifacts/baseline-workload.rs"; then
      printf 'Incompatible workload for %s; review an explicit baseline transition.\n' "$package" >&2
      exit 1
    fi
    (
      cd "$baseline_dir"
      use_locked_iai_runner
      # Cargo artifacts must never cross source worktrees: checkout timestamps
      # can otherwise make a candidate reuse compiled baseline dependencies.
      CARGO_TARGET_DIR="$baseline_target_dir" IAI_CALLGRIND_HOME="$measurement_dir" \
        cargo bench --locked -p "$package" --bench performance_smoke -- --save-baseline=pr_base
    ) 2>&1 | tee "$suite_artifacts/baseline.log"
    baseline_args=(--baseline=pr_base)
  else
    printf '%s\n' 'No historical workload exists; seed its first instruction-count baseline.' \
      | tee "$suite_artifacts/baseline.log"
    baseline_args=(--save-baseline=seed)
  fi
  use_locked_iai_runner
  CARGO_TARGET_DIR="$candidate_target_dir" IAI_CALLGRIND_HOME="$measurement_dir" \
    cargo bench --locked -p "$package" --bench performance_smoke -- "${baseline_args[@]}" \
    2>&1 | tee "$suite_artifacts/candidate.log"
done
