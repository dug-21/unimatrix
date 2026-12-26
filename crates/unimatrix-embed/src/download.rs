use std::fs;
use std::path::{Path, PathBuf};

use crate::cache_perms::{
    create_dirs, hub_parents, install, make_private, secure_dir, secure_tree, warn_if_exposed,
};
use crate::error::{EmbedError, Result};
use crate::model::{EmbeddingModel, NliModel};

/// Ensure model files (ONNX model + tokenizer) exist in the cache directory.
///
/// Downloads from HuggingFace Hub via `hf-hub` if not already cached.
/// Returns the path to the model directory containing `model.onnx` and `tokenizer.json`.
pub fn ensure_model(model: EmbeddingModel, cache_dir: &Path) -> Result<PathBuf> {
    ensure_files(
        hf_hub::Cache::default(),
        cache_dir.join(model.cache_subdir()),
        model.model_id(),
        model.onnx_repo_path(),
        model.onnx_filename(),
    )
}

/// Ensure NLI model files (ONNX model + tokenizer.json) exist in the cache directory.
///
/// Downloads from HuggingFace Hub via `hf-hub` if not already cached.
/// Returns the path to the model directory containing `model.onnx` and `tokenizer.json`.
pub fn ensure_nli_model(model: NliModel, cache_dir: &Path) -> Result<PathBuf> {
    ensure_files(
        hf_hub::Cache::default(),
        cache_dir.join(model.cache_subdir()),
        model.model_id(),
        model.onnx_repo_path(),
        model.onnx_filename(),
    )
}

/// The model and its tokenizer come from the same repo (R-18: they must match).
/// Neither the model directory nor the `hf-hub` cache is left writable by other
/// users, whatever the umask (#1113).
fn ensure_files(
    hub: hf_hub::Cache,
    model_dir: PathBuf,
    model_id: &str,
    onnx_repo_path: &str,
    onnx_filename: &str,
) -> Result<PathBuf> {
    let onnx_path = model_dir.join(onnx_filename);
    let tokenizer_path = model_dir.join("tokenizer.json");

    let hub_dir = hub
        .path()
        .join(hf_hub::Repo::model(model_id.to_string()).folder_name());
    warn_if_exposed(&model_dir, &hub_dir);

    // Check if both files already exist and are non-empty
    if file_size(&onnx_path) > 0 && file_size(&tokenizer_path) > 0 {
        return Ok(model_dir);
    }

    // Create cache directory if needed
    create_dirs(&model_dir, 0o755)?;

    // `hf-hub` creates its files with the umask. In a 0700 directory nobody else
    // can reach them while the download runs. An existing one is tightened, and
    // so are its parents (`.cache/huggingface/hub`), where it could be replaced.
    create_dirs(&hub_dir, 0o700)?;
    hub_parents(&hub_dir).for_each(secure_dir);
    make_private(&hub_dir);
    secure_tree(&hub_dir);

    let downloaded = download(hub, model_id, onnx_repo_path);
    secure_tree(&hub_dir);
    let (downloaded_onnx, downloaded_tokenizer) = downloaded?;

    // Copy from hf-hub cache to our cache directory
    install(&downloaded_onnx, &onnx_path)?;
    install(&downloaded_tokenizer, &tokenizer_path)?;
    secure_tree(&model_dir);

    // Validate files exist and are non-empty
    for path in [onnx_path, tokenizer_path] {
        if file_size(&path) == 0 {
            return Err(EmbedError::ModelNotFound { path });
        }
    }

    Ok(model_dir)
}

/// Fetch the ONNX file and the tokenizer into the `hf-hub` cache.
fn download(
    hub: hf_hub::Cache,
    model_id: &str,
    onnx_repo_path: &str,
) -> Result<(PathBuf, PathBuf)> {
    let api = hf_hub::api::sync::ApiBuilder::from_cache(hub)
        .build()
        .map_err(|e| EmbedError::Download(format!("failed to create HF Hub API: {e}")))?;
    let repo = api.model(model_id.to_string());
    let get = |file: &str| {
        repo.get(file)
            .map_err(|e| EmbedError::Download(format!("failed to download {file}: {e}")))
    };
    Ok((get(onnx_repo_path)?, get("tokenizer.json")?))
}

fn file_size(path: &Path) -> u64 {
    fs::metadata(path).map(|m| m.len()).unwrap_or(0)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_file_size_nonexistent() {
        assert_eq!(file_size(Path::new("/nonexistent/path/file.txt")), 0);
    }

    #[test]
    fn test_ensure_model_creates_directory() {
        let temp = std::env::temp_dir().join("unimatrix-embed-test-download");
        let _ = fs::remove_dir_all(&temp);

        let model = EmbeddingModel::AllMiniLmL6V2;
        let result = ensure_model(model, &temp);

        // This test requires network access; if download fails, verify error type
        match result {
            Ok(model_dir) => {
                assert!(model_dir.join("model.onnx").exists());
                assert!(model_dir.join("tokenizer.json").exists());
            }
            Err(EmbedError::Download(_)) => {
                // Network not available -- acceptable in CI
            }
            Err(e) => {
                let _ = fs::remove_dir_all(&temp);
                panic!("unexpected error type: {e}");
            }
        }

        // Clean up
        let _ = fs::remove_dir_all(&temp);
    }

    /// Fill `cache` with a model's files, so that nothing is downloaded.
    #[cfg(unix)]
    fn cached(cache: &Path, subdir: &str, onnx: &str, mode: u32) {
        use std::os::unix::fs::PermissionsExt;
        let dir = cache.join(subdir);
        fs::create_dir(&dir).unwrap();
        for file in [onnx, "tokenizer.json"] {
            fs::write(dir.join(file), "x").unwrap();
            fs::set_permissions(dir.join(file), fs::Permissions::from_mode(0o644)).unwrap();
        }
        fs::set_permissions(dir.join(onnx), fs::Permissions::from_mode(mode)).unwrap();
        fs::set_permissions(&dir, fs::Permissions::from_mode(0o755)).unwrap();
    }

    #[test]
    #[cfg(unix)]
    #[tracing_test::traced_test]
    fn test_cached_writable_models_warn_and_are_still_used() {
        use std::os::unix::fs::PermissionsExt;
        let temp = tempfile::tempdir().unwrap();
        let (embed, nli) = (EmbeddingModel::AllMiniLmL6V2, NliModel::NliMiniLM2L6H768Q8);
        cached(
            temp.path(),
            &embed.cache_subdir(),
            embed.onnx_filename(),
            0o666,
        );
        cached(temp.path(), nli.cache_subdir(), nli.onnx_filename(), 0o664);

        let embed_dir = ensure_model(embed, temp.path()).unwrap();
        let nli_dir = ensure_nli_model(nli, temp.path()).unwrap();

        let paths = [
            embed_dir.join(embed.onnx_filename()),
            nli_dir.join(nli.onnx_filename()),
        ];
        for (path, mode) in paths.iter().zip([0o666, 0o664]) {
            assert!(logs_contain(&format!("path={}", path.display())));
            let now = fs::metadata(path).unwrap().permissions().mode() & 0o777;
            assert_eq!(now, mode, "warn only");
        }
        assert!(logs_contain("WARN"));
        assert!(logs_contain("delete"));
        assert!(logs_contain("changing the permissions is not enough"));
    }

    /// A download reuses files that are already in the hub cache. When that cache
    /// was writable, the WARN must come before it is tightened, or never comes.
    #[test]
    #[cfg(unix)]
    #[tracing_test::traced_test]
    fn test_download_from_writable_hub_copy_warns_before_tightening() {
        use std::os::unix::fs::PermissionsExt;
        let temp = tempfile::tempdir().unwrap();
        let hub = temp.path().join(".cache/huggingface/hub");
        let repo = hub.join("models--org--name");
        let snapshot = repo.join("snapshots/c0ffee");
        create_dirs(&snapshot, 0o755).unwrap();
        create_dirs(&repo.join("refs"), 0o755).unwrap();
        fs::write(repo.join("refs/main"), "c0ffee").unwrap();
        fs::write(snapshot.join("m.onnx"), "onnx").unwrap();
        fs::write(snapshot.join("tokenizer.json"), "{}").unwrap();
        secure_tree(&temp.path().join(".cache"));
        let loose = snapshot.join("m.onnx");
        fs::set_permissions(&loose, fs::Permissions::from_mode(0o666)).unwrap();

        let model_dir = temp.path().join("models/m");
        let cache = hf_hub::Cache::new(hub);
        ensure_files(cache, model_dir.clone(), "org/name", "m.onnx", "m.onnx").unwrap();

        assert!(logs_contain(&format!("path={}", loose.display())));
        let delete_both = format!("delete {} and {}", model_dir.display(), repo.display());
        assert!(logs_contain(&delete_both));
        let mode = |path: &Path| fs::metadata(path).unwrap().permissions().mode() & 0o777;
        assert_eq!(mode(&loose), 0o644);
        assert_eq!(mode(&repo), 0o700);
        assert_eq!(mode(&model_dir.join("m.onnx")) & 0o022, 0);
    }

    #[test]
    fn test_ensure_model_sanitized_subdir() {
        let temp = std::env::temp_dir().join("unimatrix-embed-test-subdir");
        let _ = fs::remove_dir_all(&temp);

        let model = EmbeddingModel::AllMiniLmL6V2;
        let result = ensure_model(model, &temp);

        if let Ok(model_dir) = &result {
            assert_eq!(
                model_dir.file_name().unwrap().to_str().unwrap(),
                "sentence-transformers_all-MiniLM-L6-v2"
            );
        }

        // Clean up
        let _ = fs::remove_dir_all(&temp);
    }
}
