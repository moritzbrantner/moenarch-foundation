# model-runtime

Generic model infrastructure for the workspace.

This crate owns model identity, sources, bundle materialization, downloads,
model-specific artifact metadata, and runtime access helpers. Generic artifact storage and
validation live in `moritzbrantner-jobs-core`; model bundles and Hugging Face download logic
stay here. Domain crates should hide this layer behind operations such as object
detection, transcription, OCR, segmentation, embeddings, and classification.

## Runtime Surface

- `model.executionPlan` validates a `ModelAccessRequest` and returns a pure
  access plan with runtime execution metadata.
- `model.bundlePlan` plans bundle manifest layout and artifact references
  without downloading or materializing files.
- `model.presets` lists preset ids and model spec summaries.
- `model.spec` validates a model spec and returns safe names, task, source,
  requested files, and revision.

Default surface operations are deterministic and planning-only. They do not
download models, spawn background jobs, run native inference, execute external
commands, write files, or access the network.

## Bundle Files

`ModelBundle::file_path` finds one file by its remote path, and
`ModelBundle::files_with_extension` lists all files of one kind in remote-path
order. Use them instead of filtering the manifest in a capability crate.

## Local Hugging Face Cache

`hugging_face_hub_cache` returns the hub cache this process shares with other
tools, and `hugging_face_model_dirs` lists where a model may lie under a cache
root, best match first. Both only read; use them for cache-only runs instead of
rebuilding the cache layout in a capability crate.

## Hugging Face Login

`HuggingFaceDownloader` authenticates with the token given to it
(`HuggingFaceDownloader::token`, `ModelBundleResolveOptions::hf_token`). Without
one it uses the login stored by `huggingface-cli login`, the `token` file in
`HF_HOME` (`~/.cache/huggingface` by default), so gated models work on a machine
that is logged in. The stored token is then sent with every download, including
downloads of public models, and a stored token that has expired or been revoked
makes those fail too: log in again or delete the file.

## Local ONNX Defaults

`moritzbrantner-model-runtime` owns materialization for the server-only local
model workflows used by text QA, image classification, and image captioning.
The current ONNX-first presets are:

- `roberta-base-squad2-onnx`:
  `onnx-community/roberta-base-squad2-ONNX`.
- `vit-base-patch16-224-onnx`: `Xenova/vit-base-patch16-224`.
- `vit-gpt2-image-captioning-onnx`:
  `Xenova/vit-gpt2-image-captioning`.

Use `resolve_or_download_bundle` when a workflow should load an existing
bundle first and auto-download missing files into `.model-runtime` on native
server/CLI runtimes. WASM callers should keep using validation/import paths.
