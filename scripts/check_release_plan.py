#!/usr/bin/env python3
"""Validate the exact, intentionally non-publishing bootstrap release plan."""

from __future__ import annotations

import argparse
import hashlib
import re
import sys
import subprocess
import tempfile
import tomllib
from collections import Counter
from collections.abc import Callable
from pathlib import Path

from publish_release import (
    CONTROL_REPAIR_SCRIPT_PATHS,
    CommandEffects,
    ReleaseError,
    validate_manifest,
)

RegistryLookup = Callable[[str, str], "dict | None"]

from repository_split import (
    DESTINATION_REPOSITORY,
    EXTRACTION_SHA,
    OWNERSHIP_PATH,
    RELEASE_PLAN_PATH,
    ROOT,
    cargo_metadata,
    inside_root,
    load_json,
)

REQUIRED_CHECKS = {
    "cargo metadata --format-version 1 --no-deps",
    "cargo test --workspace --all-features",
    "cargo test --workspace --no-default-features",
    "cargo doc --workspace --no-deps",
    "cargo package -p <each-public-package> --locked",
    "python3 scripts/check_repository_boundaries.py --check",
    "python3 scripts/check_release_plan.py --check docs/repository-split/release-plan.json",
    "python3 -m unittest discover -s scripts -p 'test_*.py'",
    "python3 scripts/repository_split.py --harness-audit --base-ref <reviewed-base-sha>",
}

FOUNDATION_WAVE_1 = [
    ("moenarch-runtime-core", "0.2.1"),
    ("moenarch-runtime-onnx", "0.1.1"),
    ("moenarch-jobs-core", "0.1.2"),
    ("moenarch-math-geometry-2d", "0.1.1"),
    ("moenarch-numbers-core", "0.1.1"),
    ("moenarch-tensor-data", "0.1.1"),
    ("moenarch-vector-analysis-core", "0.1.1"),
    ("moenarch-data-inversion-core", "0.1.1"),
    ("moenarch-model-runtime", "0.1.1"),
    ("moenarch-math-linear", "0.1.1"),
    ("moenarch-math-signal-core", "0.1.1"),
    ("moenarch-vector-analysis-index", "0.1.1"),
    ("moenarch-math-sparse-data", "0.1.1"),
]
FOUNDATION_WAVE_1_PATH = "releases/foundation-wave-1.toml"
FOUNDATION_WAVE_1_VERSIONS = dict(FOUNDATION_WAVE_1)
FOUNDATION_WAVE_1_CONSUMER_CHECKS = [
    "bash scripts/check_foundation_wave_1_candidate_consumer.sh",
    *[
        f"cargo package -p {name} --locked --list"
        for name, _version in FOUNDATION_WAVE_1
    ],
]
FOUNDATION_WAVE_2 = [
    ("moenarch-graph-analysis-core", "0.1.0"),
    ("moenarch-math-statistics", "0.1.0"),
    ("moenarch-dense-data", "0.1.0"),
]
FOUNDATION_WAVE_2_PATH = "releases/foundation-wave-2.toml"
FOUNDATION_WAVE_2_VERSIONS = dict(FOUNDATION_WAVE_2)
FOUNDATION_AUDIO_CONTRACTS = [("moenarch-audio-contracts", "0.1.0")]
FOUNDATION_AUDIO_CONTRACTS_PATH = "releases/foundation-audio-contracts.toml"
FOUNDATION_AUDIO_CONTRACTS_VERSIONS = dict(FOUNDATION_AUDIO_CONTRACTS)
# Issue #143: the breaking media-core 0.2.0 DetectError change (new
# ModelRequired variant, #[non_exhaustive]) plus every published crate whose
# public API exposes media-core's DetectError/Result through its exact pin.
MEDIA_CORE_0_2_ISSUE = 143
MEDIA_CORE_0_2 = [
    ("moenarch-media-core", "0.2.0"),
    ("moenarch-audio-contracts", "0.2.0"),
    ("moenarch-data-inversion-core", "0.2.0"),
    ("moenarch-graph-analysis-core", "0.2.0"),
    ("moenarch-math-geometry-2d", "0.2.0"),
    ("moenarch-numbers-core", "0.2.0"),
    ("moenarch-tensor-data", "0.2.0"),
    ("moenarch-vector-analysis-core", "0.2.0"),
    ("moenarch-math-signal-core", "0.2.0"),
    ("moenarch-math-linear", "0.2.0"),
    ("moenarch-vector-analysis-index", "0.2.0"),
    ("moenarch-math-sparse-data", "0.2.0"),
    ("moenarch-math-statistics", "0.2.0"),
    ("moenarch-dense-data", "0.2.0"),
]
MEDIA_CORE_0_2_PATH = "releases/media-core-model-required.toml"
MEDIA_CORE_0_2_VERSIONS = dict(MEDIA_CORE_0_2)
MEDIA_CORE_0_2_CONSUMER_CHECKS = [
    "bash scripts/check_media_core_0_2_candidate_consumer.sh",
    *[f"cargo package -p {name} --locked --list" for name, _version in MEDIA_CORE_0_2],
]
# Issue #149: the runtime-onnx 0.1.2 patch release carrying #139 (ort
# 2.0.0-rc.15; typed RuntimeUnavailable/RuntimeTooOld instead of a hang). No
# workspace crate depends on runtime-onnx, so it is released alone.
RUNTIME_ONNX_0_1_2_ISSUE = 149
RUNTIME_ONNX_0_1_2 = [("moenarch-runtime-onnx", "0.1.2")]
RUNTIME_ONNX_0_1_2_PATH = "releases/runtime-onnx-0.1.2.toml"
RUNTIME_ONNX_0_1_2_VERSIONS = dict(RUNTIME_ONNX_0_1_2)
RUNTIME_ONNX_0_1_2_CONSUMER_CHECKS = [
    "bash scripts/check_runtime_onnx_0_1_2_candidate_consumer.sh",
    *[
        f"cargo package -p {name} --locked --list"
        for name, _version in RUNTIME_ONNX_0_1_2
    ],
]
# native-whisperx#438: registry-mode release. runtime-core 0.2.2 adds
# CancellationToken; every crate in the audio-analysis graph that pins it
# exactly is republished with the new pin. model-runtime 0.2.0 drops `jobs`.
NWX_438_REGISTRY = [
    ("moenarch-runtime-core", "0.2.2"),
    ("moenarch-numbers-core", "0.2.1"),
    ("moenarch-tensor-data", "0.2.1"),
    ("moenarch-math-signal-core", "0.2.1"),
    ("moenarch-data-inversion-core", "0.2.1"),
    ("moenarch-jobs-core", "0.1.3"),
    ("moenarch-model-runtime", "0.2.0"),
]
NWX_438_REGISTRY_VERSIONS = dict(NWX_438_REGISTRY)
# Issue #160: vector-analysis-index 0.2.1 carries the optional additive `hnsw`
# feature (#158) for nlp-stack. vector-analysis-core 0.2.1 only carries the
# runtime-core 0.2.2 / numbers-core 0.2.1 pins: published core 0.2.0 pins
# runtime-core =0.2.1, which cannot resolve beside the index's =0.2.2 pin.
VECTOR_INDEX_HNSW_ISSUE = 160
VECTOR_INDEX_HNSW = [
    ("moenarch-vector-analysis-core", "0.2.1"),
    ("moenarch-vector-analysis-index", "0.2.1"),
]
VECTOR_INDEX_HNSW_PATH = "releases/vector-analysis-index-hnsw.toml"
VECTOR_INDEX_HNSW_VERSIONS = dict(VECTOR_INDEX_HNSW)
VECTOR_INDEX_HNSW_CONSUMER_CHECKS = [
    "bash scripts/check_vector_index_hnsw_candidate_consumer.sh",
    *[
        f"cargo package -p {name} --locked --list"
        for name, _version in VECTOR_INDEX_HNSW
    ],
]
# Issue #171: jobs-core 0.2.0 replaces chrono (RUSTSEC-2026-0543, unmaintained)
# with jiff::Timestamp in its public job/log/event structs, a breaking change.
# It is the first release under caret ^major.minor in-repo requirements, so it
# ships `moenarch-runtime-core = "0.2"`. No published crate depends on it.
JOBS_CORE_0_2_ISSUE = 171
JOBS_CORE_0_2 = [("moenarch-jobs-core", "0.2.0")]
JOBS_CORE_0_2_PATH = "releases/jobs-core-0.2.0.toml"
JOBS_CORE_0_2_VERSIONS = dict(JOBS_CORE_0_2)
JOBS_CORE_0_2_CONSUMER_CHECKS = [
    "bash scripts/check_jobs_core_0_2_candidate_consumer.sh",
    *[f"cargo package -p {name} --locked --list" for name, _version in JOBS_CORE_0_2],
]
# Issue #173: republish the four crates whose published 0.2.0 pins
# runtime-core =0.2.1 at 0.2.1 with caret in-repo requirements, so consumers
# can combine them with the =0.2.2 group (model-runtime 0.2.0 etc.).
# Supersedes the unpublished issue #160 contract for vector core/index.
CARET_REPUBLISH_ISSUE = 173
CARET_REPUBLISH = [
    ("moenarch-vector-analysis-core", "0.2.1"),
    ("moenarch-math-linear", "0.2.1"),
    ("moenarch-math-sparse-data", "0.2.1"),
    ("moenarch-vector-analysis-index", "0.2.1"),
]
CARET_REPUBLISH_PATH = "releases/foundation-caret-republish.toml"
CARET_REPUBLISH_VERSIONS = dict(CARET_REPUBLISH)
CARET_REPUBLISH_CONSUMER_CHECKS = [
    "bash scripts/check_caret_republish_candidate_consumer.sh",
    *[f"cargo package -p {name} --locked --list" for name, _version in CARET_REPUBLISH],
]
AUTHORIZED_WAVE_VERSIONS = (
    FOUNDATION_WAVE_1_VERSIONS,
    FOUNDATION_WAVE_2_VERSIONS,
    FOUNDATION_AUDIO_CONTRACTS_VERSIONS,
    MEDIA_CORE_0_2_VERSIONS,
    RUNTIME_ONNX_0_1_2_VERSIONS,
    NWX_438_REGISTRY_VERSIONS,
    VECTOR_INDEX_HNSW_VERSIONS,
    JOBS_CORE_0_2_VERSIONS,
    CARET_REPUBLISH_VERSIONS,
)


def manifest_hashes(root: Path, ownership: dict) -> dict[str, str]:
    paths = [root / "Cargo.toml"] + [
        root / record["manifest_path"] for record in ownership.get("packages", [])
    ]
    return {
        path.relative_to(root).as_posix(): hashlib.sha256(path.read_bytes()).hexdigest()
        for path in paths
    }


def exact_external_git_patches(
    ownership: dict, root: Path = ROOT
) -> dict[str, tuple[str, str]]:
    """Return immutable external Git dependencies needed to verify packaged crates."""

    owned = {
        record["current_package_name"] for record in ownership.get("packages", [])
    }
    patches: dict[str, tuple[str, str]] = {}

    def inspect_dependencies(dependencies: object, manifest_path: str) -> None:
        if not isinstance(dependencies, dict):
            return
        for alias, specification in dependencies.items():
            if not isinstance(specification, dict) or "git" not in specification:
                continue
            name = specification.get("package", alias)
            if name in owned:
                continue
            git = specification.get("git")
            rev = specification.get("rev")
            if not isinstance(git, str) or not git:
                raise ValueError(f"{manifest_path}: {name} has an invalid Git source")
            if not isinstance(rev, str) or re.fullmatch(r"[0-9a-f]{40}", rev) is None:
                raise ValueError(
                    f"{manifest_path}: {name} Git dependency must use an exact 40-character rev"
                )
            source = (git, rev)
            previous = patches.get(name)
            if previous is not None and previous != source:
                raise ValueError(
                    f"{name} resolves to conflicting exact Git sources during packaging"
                )
            patches[name] = source

    for record in ownership.get("packages", []):
        manifest_path = record["manifest_path"]
        manifest = tomllib.loads((root / manifest_path).read_text(encoding="utf-8"))
        for table in ("dependencies", "dev-dependencies", "build-dependencies"):
            inspect_dependencies(manifest.get(table), manifest_path)
        targets = manifest.get("target", {})
        if isinstance(targets, dict):
            for target in targets.values():
                if not isinstance(target, dict):
                    continue
                for table in ("dependencies", "dev-dependencies", "build-dependencies"):
                    inspect_dependencies(target.get(table), manifest_path)
    workspace_manifest = root / "Cargo.toml"
    if workspace_manifest.is_file():
        workspace = tomllib.loads(workspace_manifest.read_text(encoding="utf-8"))
        # Registry-safe member dependencies may be source-overridden at the
        # workspace root; packaging must verify against that same exact source.
        inspect_dependencies(workspace.get("patch", {}).get("crates-io"), "Cargo.toml")
    return patches


def package_all(plan: dict, ownership: dict, root: Path = ROOT) -> list[str]:
    """Package every crate without publishing or mutating tracked manifests."""

    before = manifest_hashes(root, ownership)
    patch_lines = ["[patch.crates-io]"]
    records = {
        record["current_package_name"]: record
        for record in ownership.get("packages", [])
    }
    for name in sorted(records):
        crate = (root / records[name]["manifest_path"]).parent.resolve()
        patch_lines.append(f'"{name}" = {{ path = "{crate}" }}')
    try:
        external_git = exact_external_git_patches(ownership, root)
    except (OSError, UnicodeError, tomllib.TOMLDecodeError, ValueError) as error:
        return [f"cannot construct deterministic packaging sources: {error}"]
    for name, (git, rev) in sorted(external_git.items()):
        patch_lines.append(f'"{name}" = {{ git = "{git}", rev = "{rev}" }}')
    failures: list[str] = []
    with tempfile.NamedTemporaryFile(mode="w", suffix=".toml") as config:
        config.write("\n".join(patch_lines) + "\n")
        config.flush()
        for name in plan.get("dependency_order", []):
            completed = subprocess.run(
                [
                    "cargo",
                    "package",
                    "-p",
                    name,
                    "--locked",
                    "--config",
                    config.name,
                ],
                cwd=root,
                check=False,
            )
            if completed.returncode:
                failures.append(name)
            else:
                print(f"PACKAGED {name}")
    after = manifest_hashes(root, ownership)
    if before != after:
        failures.append("tracked Cargo manifests changed during packaging")
    return failures


def package_release(manifest: dict, metadata: dict, root: Path = ROOT) -> list[str]:
    """Package only one manifest's selected crates with its candidate closure patched."""

    packages = manifest.get("packages", [])
    metadata_packages = {
        package["name"]: package for package in metadata.get("packages", [])
    }
    patch_names = {package["name"] for package in packages}
    patch_names.update(
        dependency
        for package in packages
        for dependency in package.get("dependencies", [])
    )
    patch_lines = ["[patch.crates-io]"]
    for name in sorted(patch_names):
        crate = Path(metadata_packages[name]["manifest_path"]).parent.resolve()
        patch_lines.append(f'"{name}" = {{ path = "{crate}" }}')
    failures: list[str] = []
    with tempfile.NamedTemporaryFile(mode="w", suffix=".toml") as config:
        config.write("\n".join(patch_lines) + "\n")
        config.flush()
        for package in packages:
            name = package["name"]
            completed = subprocess.run(
                [
                    "cargo",
                    "package",
                    "-p",
                    name,
                    "--locked",
                    "--registry",
                    "crates-io",
                    "--config",
                    config.name,
                ],
                cwd=root,
                check=False,
            )
            if completed.returncode:
                failures.append(name)
            else:
                print(f"PACKAGED {name}")
    return failures


def validate(plan: dict, ownership: dict, metadata: dict, root: Path = ROOT) -> list[str]:
    errors: list[str] = []
    if plan.get("schema_version") != 1:
        errors.append("schema_version must be 1")
    if plan.get("repository") != DESTINATION_REPOSITORY:
        errors.append("wrong repository")
    if plan.get("active_release_owner") != DESTINATION_REPOSITORY:
        errors.append("wrong active release owner")
    if plan.get("historical_source_role") != "compatibility-provenance-only":
        errors.append("historical source role must be compatibility-provenance-only")
    if plan.get("source_sha") != EXTRACTION_SHA:
        errors.append("source_sha must match extraction SHA")
    if plan.get("publication_authorized") is not False:
        errors.append("bootstrap plan must explicitly deny publication")
    records = ownership.get("packages", [])
    owned = {record.get("current_package_name"): record for record in records}
    packages = plan.get("packages")
    if not isinstance(packages, list):
        return errors + ["packages must be a list"]
    names = [package.get("name") for package in packages]
    duplicates = sorted(name for name, count in Counter(names).items() if count > 1)
    if duplicates:
        errors.append("duplicate package names: " + ", ".join(duplicates))
    if len(packages) != 65 or set(names) != set(owned):
        errors.append("release plan must name all and only the 65 owned packages")
    metadata_packages = {
        package["name"]: package for package in metadata.get("packages", [])
    }
    metadata_names = set(metadata_packages)
    if set(names) != metadata_names:
        errors.append("release plan does not match Cargo metadata")
    for package in packages:
        name = package.get("name")
        record = owned.get(name, {})
        if package.get("intended_next_release_owner") != DESTINATION_REPOSITORY:
            errors.append(f"{name}: wrong intended next release owner")
        if package.get("publish") is not False:
            errors.append(f"{name}: publication is not authorized")
        if package.get("new_version") != package.get("old_version"):
            errors.append(f"{name}: nonpublishing plan must retain version")
        actual_version = metadata_packages.get(name, {}).get("version")
        source_version = record.get("source_version")
        if (
            package.get("old_version") != source_version
            or package.get("new_version") != source_version
        ):
            errors.append(
                f"{name}: ownership source_version does not match the bootstrap plan"
            )
        authorized_workspace_versions = {source_version} | {
            wave[name] for wave in AUTHORIZED_WAVE_VERSIONS if name in wave
        }
        if actual_version not in authorized_workspace_versions:
            errors.append(
                f"{name}: workspace version is not an authorized source or wave version "
                f"{actual_version!r}"
            )
        if package.get("expected_tag") is not None:
            errors.append(f"{name}: nonpublishing plan must not declare a tag")
        if package.get("manifest_path") != record.get("manifest_path"):
            errors.append(f"{name}: manifest_path differs from ownership")
        manifest = inside_root(root, str(package.get("manifest_path")))
        if manifest is None:
            errors.append(f"{name}: manifest_path escapes repository")
        elif not manifest.is_file():
            errors.append(f"{name}: manifest_path does not exist")
        actual_dependencies = {
            dependency["name"]
            for dependency in metadata_packages.get(name, {}).get("dependencies", [])
            if dependency.get("name") in metadata_names
            and dependency.get("kind") != "dev"
        }
        planned_dependencies = package.get("release_dependencies")
        if not isinstance(planned_dependencies, list):
            errors.append(f"{name}: release_dependencies must be a list")
        elif set(planned_dependencies) != actual_dependencies:
            errors.append(
                f"{name}: release_dependencies do not match workspace metadata"
            )
    order = plan.get("dependency_order")
    if not isinstance(order, list) or len(order) != len(set(order)) or set(order) != set(names):
        errors.append("dependency_order must contain each package exactly once")
    positions = {name: index for index, name in enumerate(order or [])}
    for package in packages:
        for dependency in package.get("release_dependencies", []):
            if dependency not in positions or positions[dependency] >= positions.get(package.get("name"), -1):
                errors.append(f"wrong dependency order: {dependency} must precede {package.get('name')}")
    if plan.get("expected_tags") != []:
        errors.append("nonpublishing plan must have no expected tags")
    if plan.get("release_issue") is not None:
        errors.append("nonpublishing plan must not claim a release issue")
    required_checks = plan.get("required_checks")
    if not isinstance(required_checks, list) or set(required_checks) != REQUIRED_CHECKS:
        errors.append("required_checks must match the complete bootstrap gate set")
    return errors


def _relative_plan_path(path: Path, root: Path) -> str:
    candidate = path if path.is_absolute() else root / path
    try:
        return candidate.resolve().relative_to(root.resolve()).as_posix()
    except ValueError:
        return path.as_posix()


def validate_release_manifest(
    manifest: dict,
    ownership: dict,
    metadata: dict,
    path: Path,
    root: Path = ROOT,
    registry_version: RegistryLookup | None = None,
) -> list[str]:
    """Validate checked publisher-schema TOML without performing release effects.

    With ``registry_version``, patched external prerequisites must also exist
    on crates.io at their exact version.
    """

    errors: list[str] = []
    relative_path = _relative_plan_path(path, root)
    if manifest.get("repository") != DESTINATION_REPOSITORY:
        errors.append("wrong repository")
    if relative_path == FOUNDATION_WAVE_1_PATH:
        expected_order = [name for name, _ in FOUNDATION_WAVE_1]
        expected_versions = FOUNDATION_WAVE_1_VERSIONS
        if manifest.get("issue") != 8:
            errors.append("foundation wave 1 must bind destination issue 8")
        if manifest.get("dependency_order") != expected_order:
            errors.append("foundation wave 1 package order does not match its release contract")
        actual_versions = {
            package.get("name"): package.get("version")
            for package in manifest.get("packages", [])
            if isinstance(package, dict)
        }
        if actual_versions != expected_versions:
            errors.append("foundation wave 1 package versions do not match its release contract")
        if manifest.get("required_consumer_checks") != FOUNDATION_WAVE_1_CONSUMER_CHECKS:
            errors.append(
                "foundation wave 1 consumer checks do not match its release contract"
            )
    elif relative_path == FOUNDATION_WAVE_2_PATH:
        expected_order = [name for name, _ in FOUNDATION_WAVE_2]
        if manifest.get("issue") != 13:
            errors.append("foundation wave 2 must bind destination issue 13")
        if manifest.get("dependency_order") != expected_order:
            errors.append("foundation wave 2 package order does not match its release contract")
        actual_versions = {
            package.get("name"): package.get("version")
            for package in manifest.get("packages", [])
            if isinstance(package, dict)
        }
        if actual_versions != FOUNDATION_WAVE_2_VERSIONS:
            errors.append("foundation wave 2 package versions do not match its release contract")
        if manifest.get("required_consumer_checks") != []:
            errors.append("foundation wave 2 must not require consumer checks")
    elif relative_path == FOUNDATION_AUDIO_CONTRACTS_PATH:
        expected_order = [name for name, _ in FOUNDATION_AUDIO_CONTRACTS]
        if manifest.get("issue") != 17:
            errors.append("foundation audio-contracts must bind destination issue 17")
        if manifest.get("dependency_order") != expected_order:
            errors.append(
                "foundation audio-contracts package order does not match its release contract"
            )
        actual_versions = {
            package.get("name"): package.get("version")
            for package in manifest.get("packages", [])
            if isinstance(package, dict)
        }
        if actual_versions != FOUNDATION_AUDIO_CONTRACTS_VERSIONS:
            errors.append(
                "foundation audio-contracts package version does not match its release contract"
            )
        if manifest.get("required_consumer_checks") != []:
            errors.append("foundation audio-contracts must not require consumer checks")
    elif relative_path == MEDIA_CORE_0_2_PATH:
        expected_order = [name for name, _ in MEDIA_CORE_0_2]
        if manifest.get("issue") != MEDIA_CORE_0_2_ISSUE:
            errors.append(
                f"media-core 0.2 wave must bind destination issue {MEDIA_CORE_0_2_ISSUE}"
            )
        if manifest.get("dependency_order") != expected_order:
            errors.append("media-core 0.2 wave package order does not match its release contract")
        actual_versions = {
            package.get("name"): package.get("version")
            for package in manifest.get("packages", [])
            if isinstance(package, dict)
        }
        if actual_versions != MEDIA_CORE_0_2_VERSIONS:
            errors.append("media-core 0.2 wave package versions do not match its release contract")
        if manifest.get("required_consumer_checks") != MEDIA_CORE_0_2_CONSUMER_CHECKS:
            errors.append(
                "media-core 0.2 wave consumer checks do not match its release contract"
            )
    elif relative_path == RUNTIME_ONNX_0_1_2_PATH:
        expected_order = [name for name, _ in RUNTIME_ONNX_0_1_2]
        if manifest.get("issue") != RUNTIME_ONNX_0_1_2_ISSUE:
            errors.append(
                "runtime-onnx 0.1.2 release must bind destination issue "
                f"{RUNTIME_ONNX_0_1_2_ISSUE}"
            )
        if manifest.get("dependency_order") != expected_order:
            errors.append(
                "runtime-onnx 0.1.2 release package order does not match its release contract"
            )
        actual_versions = {
            package.get("name"): package.get("version")
            for package in manifest.get("packages", [])
            if isinstance(package, dict)
        }
        if actual_versions != RUNTIME_ONNX_0_1_2_VERSIONS:
            errors.append(
                "runtime-onnx 0.1.2 release package versions do not match its release contract"
            )
        if manifest.get("required_consumer_checks") != RUNTIME_ONNX_0_1_2_CONSUMER_CHECKS:
            errors.append(
                "runtime-onnx 0.1.2 release consumer checks do not match its release contract"
            )
    elif relative_path == VECTOR_INDEX_HNSW_PATH:
        expected_order = [name for name, _ in VECTOR_INDEX_HNSW]
        if manifest.get("issue") != VECTOR_INDEX_HNSW_ISSUE:
            errors.append(
                "vector-analysis-index hnsw release must bind destination issue "
                f"{VECTOR_INDEX_HNSW_ISSUE}"
            )
        if manifest.get("dependency_order") != expected_order:
            errors.append(
                "vector-analysis-index hnsw release package order does not match its release contract"
            )
        actual_versions = {
            package.get("name"): package.get("version")
            for package in manifest.get("packages", [])
            if isinstance(package, dict)
        }
        if actual_versions != VECTOR_INDEX_HNSW_VERSIONS:
            errors.append(
                "vector-analysis-index hnsw release package versions do not match its release contract"
            )
        if manifest.get("required_consumer_checks") != VECTOR_INDEX_HNSW_CONSUMER_CHECKS:
            errors.append(
                "vector-analysis-index hnsw release consumer checks do not match its release contract"
            )
    elif relative_path == JOBS_CORE_0_2_PATH:
        expected_order = [name for name, _ in JOBS_CORE_0_2]
        if manifest.get("issue") != JOBS_CORE_0_2_ISSUE:
            errors.append(
                f"jobs-core 0.2 release must bind destination issue {JOBS_CORE_0_2_ISSUE}"
            )
        if manifest.get("dependency_order") != expected_order:
            errors.append("jobs-core 0.2 release package order does not match its release contract")
        actual_versions = {
            package.get("name"): package.get("version")
            for package in manifest.get("packages", [])
            if isinstance(package, dict)
        }
        if actual_versions != JOBS_CORE_0_2_VERSIONS:
            errors.append(
                "jobs-core 0.2 release package versions do not match its release contract"
            )
        if manifest.get("required_consumer_checks") != JOBS_CORE_0_2_CONSUMER_CHECKS:
            errors.append(
                "jobs-core 0.2 release consumer checks do not match its release contract"
            )
    elif relative_path == CARET_REPUBLISH_PATH:
        expected_order = [name for name, _ in CARET_REPUBLISH]
        if manifest.get("issue") != CARET_REPUBLISH_ISSUE:
            errors.append(
                f"caret republish must bind destination issue {CARET_REPUBLISH_ISSUE}"
            )
        if manifest.get("dependency_order") != expected_order:
            errors.append("caret republish package order does not match its release contract")
        actual_versions = {
            package.get("name"): package.get("version")
            for package in manifest.get("packages", [])
            if isinstance(package, dict)
        }
        if actual_versions != CARET_REPUBLISH_VERSIONS:
            errors.append("caret republish package versions do not match its release contract")
        if manifest.get("required_consumer_checks") != CARET_REPUBLISH_CONSUMER_CHECKS:
            errors.append("caret republish consumer checks do not match its release contract")
    try:
        _packages, _releases, prerequisites = validate_manifest(
            root, manifest, metadata, ownership
        )
    except ReleaseError as error:
        errors.append(str(error))
        return errors
    if registry_version is not None:
        errors.extend(external_prerequisite_errors(prerequisites, registry_version))
    return errors


def external_prerequisites(
    manifest: dict, ownership: dict, metadata: dict, root: Path = ROOT
) -> list[dict]:
    """Registry dependencies the workspace root hides behind ``[patch.crates-io]``."""

    _packages, _releases, prerequisites = validate_manifest(
        root, manifest, metadata, ownership
    )
    return [prerequisite for prerequisite in prerequisites if prerequisite.get("external")]


def external_prerequisite_errors(
    prerequisites: list[dict], registry_version: RegistryLookup
) -> list[str]:
    """Reject patched external dependencies whose exact version crates.io lacks."""

    errors: list[str] = []
    for prerequisite in prerequisites:
        if not prerequisite.get("external"):
            continue
        name, version = prerequisite["name"], prerequisite["version"]
        try:
            record = registry_version(name, version)
        except ReleaseError as error:
            errors.append(f"{name} {version}: {error}")
            continue
        if record is None:
            errors.append(
                f"{name} {version} is patched at the workspace root but absent from "
                "crates.io; publish it before this release"
            )
        elif record.get("yanked") is not False or record.get("num") != version:
            errors.append(f"{name} {version} is not a usable crates.io version")
    return errors


def validate_control_binding(
    manifest: dict,
    path: Path,
    head: str,
    source_is_ancestor: bool,
    changed_paths: list[str],
    root: Path = ROOT,
    *,
    repair_is_ancestor: bool | None = None,
    repair_changed_paths: list[str] | None = None,
) -> list[str]:
    """Validate the destination's source/control two-commit binding."""

    errors: list[str] = []
    source_sha = manifest.get("source_sha")
    if not isinstance(source_sha, str) or re.fullmatch(r"[0-9a-f]{40}", source_sha) is None:
        return ["release manifest source_sha must be a full lowercase commit SHA"]
    if not re.fullmatch(r"[0-9a-f]{40}", head):
        errors.append("release control head must be a full lowercase commit SHA")
    manifest_path = _relative_plan_path(path, root)
    repair_source_sha = manifest.get("repair_source_sha")
    if repair_source_sha is None:
        if source_sha == head or not source_is_ancestor:
            errors.append("source_sha must be an ancestor of the release control head")
        if changed_paths != [manifest_path]:
            errors.append(
                "release control head must differ from source_sha only by its manifest"
            )
        return errors

    if (
        not isinstance(repair_source_sha, str)
        or re.fullmatch(r"[0-9a-f]{40}", repair_source_sha) is None
        or repair_source_sha in {source_sha, head}
        or not source_is_ancestor
        or repair_is_ancestor is not True
    ):
        errors.append(
            "release manifest control repair must be bound between source_sha and control head"
        )
    expected_repair_paths = CONTROL_REPAIR_SCRIPT_PATHS | {manifest_path}
    if set(changed_paths) != expected_repair_paths:
        errors.append("release manifest control repair changed outside its fixed surface")
    if repair_changed_paths != [manifest_path]:
        errors.append(
            "release control head must differ from repair_source_sha only by its manifest"
        )
    return errors


def _load_toml(path: Path) -> dict:
    try:
        document = tomllib.loads(path.read_text(encoding="utf-8"))
    except (OSError, UnicodeError, tomllib.TOMLDecodeError) as error:
        raise ValueError(f"cannot load TOML release manifest: {error}") from error
    if not isinstance(document, dict):
        raise ValueError("TOML release manifest must be a table")
    return document


def _git_control_binding(manifest: dict, path: Path, root: Path) -> list[str]:
    source_sha = manifest.get("source_sha")
    if not isinstance(source_sha, str) or re.fullmatch(r"[0-9a-f]{40}", source_sha) is None:
        return ["release manifest source_sha must be a full lowercase commit SHA"]
    head = subprocess.run(
        ["git", "rev-parse", "HEAD"],
        cwd=root,
        check=True,
        text=True,
        stdout=subprocess.PIPE,
    ).stdout.strip()
    repair_source_sha = manifest.get("repair_source_sha")
    control_source_sha = (
        repair_source_sha if isinstance(repair_source_sha, str) else source_sha
    )
    source_target = control_source_sha if repair_source_sha is not None else head
    ancestor = subprocess.run(
        ["git", "merge-base", "--is-ancestor", source_sha, source_target],
        cwd=root,
        check=False,
    ).returncode == 0
    changed_result = subprocess.run(
        ["git", "diff", "--name-only", source_sha, source_target],
        cwd=root,
        check=False,
        text=True,
        stdout=subprocess.PIPE,
        stderr=subprocess.DEVNULL,
    )
    changed = changed_result.stdout.splitlines() if changed_result.returncode == 0 else []
    if repair_source_sha is None:
        return validate_control_binding(manifest, path, head, ancestor, changed, root)
    repair_ancestor = subprocess.run(
        ["git", "merge-base", "--is-ancestor", control_source_sha, head],
        cwd=root,
        check=False,
    ).returncode == 0
    repair_changed_result = subprocess.run(
        ["git", "diff", "--name-only", control_source_sha, head],
        cwd=root,
        check=False,
        text=True,
        stdout=subprocess.PIPE,
        stderr=subprocess.DEVNULL,
    )
    repair_changed = (
        repair_changed_result.stdout.splitlines()
        if repair_changed_result.returncode == 0
        else []
    )
    return validate_control_binding(
        manifest,
        path,
        head,
        ancestor,
        changed,
        root,
        repair_is_ancestor=repair_ancestor,
        repair_changed_paths=repair_changed,
    )


def main() -> int:
    parser = argparse.ArgumentParser()
    parser.add_argument("--check", action="store_true")
    parser.add_argument("--package-all", action="store_true")
    parser.add_argument("--package-release", action="store_true")
    parser.add_argument("plan", nargs="?", type=Path, default=RELEASE_PLAN_PATH)
    args = parser.parse_args()
    ownership = load_json(OWNERSHIP_PATH)
    metadata = cargo_metadata()
    if args.plan.suffix == ".toml":
        try:
            plan = _load_toml(args.plan)
        except ValueError as error:
            print(f"error: {error}", file=sys.stderr)
            return 1
        errors = validate_release_manifest(
            plan,
            ownership,
            metadata,
            args.plan,
            registry_version=CommandEffects(ROOT).registry_version,
        )
        if not errors:
            errors.extend(_git_control_binding(plan, args.plan, ROOT))
    elif args.plan.suffix == ".json":
        plan = load_json(args.plan)
        errors = validate(plan, ownership, metadata)
    else:
        print("error: release plan must be JSON or TOML", file=sys.stderr)
        return 1
    if errors:
        for error in errors:
            print(f"error: {error}", file=sys.stderr)
        return 1
    if args.package_all and args.package_release:
        print("error: choose only one packaging mode", file=sys.stderr)
        return 1
    if args.package_all:
        if args.plan.suffix != ".json":
            print("error: --package-all requires the bootstrap JSON inventory", file=sys.stderr)
            return 1
        failures = package_all(plan, ownership)
        if failures:
            print("error: packaging failed: " + ", ".join(failures), file=sys.stderr)
            return 1
        print("package verification passes: 63 packages; tracked manifest hashes unchanged")
    elif args.package_release:
        if args.plan.suffix != ".toml":
            print("error: --package-release requires a TOML manifest", file=sys.stderr)
            return 1
        failures = package_release(plan, metadata)
        if failures:
            print(
                "error: release packaging failed: " + ", ".join(failures),
                file=sys.stderr,
            )
            return 1
        print(f"release package verification passes: {len(plan['packages'])} packages")
    elif args.plan.suffix == ".toml":
        print(
            f"checked release manifest passes: {len(plan['packages'])} packages; "
            "source/control binding verified"
        )
    else:
        print("release plan passes: 65 packages retained at source versions; publication is not authorized")
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
