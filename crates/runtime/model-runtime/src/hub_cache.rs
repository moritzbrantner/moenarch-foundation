use std::env::var_os;
use std::ffi::OsString;
use std::path::{Path, PathBuf};

/// The Hugging Face hub cache: `HF_HOME/hub`, else
/// `$HOME/.cache/huggingface/hub`. `None` when neither variable is set.
///
/// This only names the directory. It may not exist.
pub fn hugging_face_hub_cache() -> Option<PathBuf> {
    hub_cache_from(var_os("HF_HOME"), var_os("HOME"))
}

fn hub_cache_from(hf_home: Option<OsString>, home: Option<OsString>) -> Option<PathBuf> {
    hf_home
        .map(PathBuf::from)
        .or_else(|| home.map(|home| PathBuf::from(home).join(".cache/huggingface")))
        .map(|hf_home| hf_home.join("hub"))
}

/// Directories under `root` that may hold `model_id`, best match first.
///
/// The first entry is always `root` itself, for a directory that holds exactly
/// one model. Then come the `org--name` layout, the snapshot `refs/main` names,
/// and every other cached snapshot. Nothing is downloaded, and the entries are
/// not checked for the files a model needs.
pub fn hugging_face_model_dirs(root: &Path, model_id: &str) -> Vec<PathBuf> {
    let flat_id = model_id.replace('/', "--");
    let repo = root.join(format!("models--{flat_id}"));
    let snapshots = repo.join("snapshots");
    let mut dirs = vec![root.to_path_buf(), root.join(&flat_id)];
    if let Ok(snapshot) = std::fs::read_to_string(repo.join("refs/main")) {
        dirs.push(snapshots.join(snapshot.trim()));
    }
    if let Ok(entries) = std::fs::read_dir(&snapshots) {
        dirs.extend(entries.flatten().map(|entry| entry.path()));
    }
    dirs
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn hf_home_wins_over_home() {
        let var = |value: &str| Some(OsString::from(value));
        assert_eq!(
            hub_cache_from(var("/hf"), var("/home/me")),
            Some(PathBuf::from("/hf/hub"))
        );
        assert_eq!(
            hub_cache_from(None, var("/home/me")),
            Some(PathBuf::from("/home/me/.cache/huggingface/hub"))
        );
        assert_eq!(hub_cache_from(None, None), None);
    }

    #[test]
    fn the_snapshot_named_by_refs_main_comes_first() {
        let root = tempfile::tempdir().unwrap();
        let repo = root.path().join("models--org--name");
        for snapshot in ["aaa", "bbb"] {
            std::fs::create_dir_all(repo.join("snapshots").join(snapshot)).unwrap();
        }
        std::fs::create_dir_all(repo.join("refs")).unwrap();
        std::fs::write(repo.join("refs/main"), "bbb\n").unwrap();

        let dirs = hugging_face_model_dirs(root.path(), "org/name");

        assert_eq!(
            dirs[..3],
            [
                root.path().to_path_buf(),
                root.path().join("org--name"),
                repo.join("snapshots/bbb"),
            ]
        );
        assert!(dirs[3..].contains(&repo.join("snapshots/aaa")));
    }
}
