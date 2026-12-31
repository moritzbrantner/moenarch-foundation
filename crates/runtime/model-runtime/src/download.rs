use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

use crate::{ModelRuntimeError, Result};
use hf_hub::api::sync::ApiBuilder;
use hf_hub::{Repo, RepoType};
use runtime_core::CancellationToken;

use crate::{HuggingFaceModelSpec, ModelFileRequest};

#[derive(Debug, Clone)]
/// Data type for downloaded model.
pub struct DownloadedModel {
    /// The spec value.
    pub spec: HuggingFaceModelSpec,
    /// The files value.
    pub files: BTreeMap<String, PathBuf>,
}

impl DownloadedModel {
    /// Returns model dir.
    pub fn model_dir(&self) -> Option<&Path> {
        self.files.values().next().and_then(|path| path.parent())
    }
}

#[derive(Debug, Clone)]
/// Data type for hugging face downloader.
pub struct HuggingFaceDownloader {
    cache_dir: Option<PathBuf>,
    token: Option<String>,
    progress: bool,
    max_retries: usize,
}

impl Default for HuggingFaceDownloader {
    fn default() -> Self {
        Self {
            cache_dir: None,
            token: None,
            progress: true,
            max_retries: 0,
        }
    }
}

impl HuggingFaceDownloader {
    /// Creates a new value.
    pub fn new() -> Self {
        Self::default()
    }

    /// Returns cache dir.
    pub fn cache_dir(mut self, path: impl Into<PathBuf>) -> Self {
        self.cache_dir = Some(path.into());
        self
    }

    /// Sets the Hugging Face token to authenticate with.
    ///
    /// Without it the downloader uses the login stored on this machine, if
    /// there is one: the `token` file that `huggingface-cli login` writes to
    /// `HF_HOME` (`~/.cache/huggingface` by default). That token is then sent
    /// with every download, including downloads of public models.
    pub fn token(mut self, value: impl Into<String>) -> Self {
        self.token = Some(value.into());
        self
    }

    /// Returns progress.
    pub fn progress(mut self, value: bool) -> Self {
        self.progress = value;
        self
    }

    /// Returns max retries.
    pub fn max_retries(mut self, value: usize) -> Self {
        self.max_retries = value;
        self
    }

    /// Applies this downloader's options to a builder that already holds what
    /// the environment provides, the stored login among them.
    fn configure(&self, builder: ApiBuilder) -> ApiBuilder {
        let mut builder = builder
            .with_progress(self.progress)
            .with_retries(self.max_retries)
            .with_user_agent("video-analysis", env!("CARGO_PKG_VERSION"));
        if let Some(cache_dir) = &self.cache_dir {
            builder = builder.with_cache_dir(cache_dir.clone());
        }
        match &self.token {
            Some(token) => builder.with_token(Some(token.clone())),
            None => builder,
        }
    }

    /// Returns download.
    pub fn download(&self, spec: &HuggingFaceModelSpec) -> Result<DownloadedModel> {
        self.download_cancellable(spec, None)
    }

    /// Downloads the requested files, observing `cancellation` before every
    /// file request. A single in-flight file transfer is not interrupted.
    pub fn download_cancellable(
        &self,
        spec: &HuggingFaceModelSpec,
        cancellation: Option<&CancellationToken>,
    ) -> Result<DownloadedModel> {
        if spec.files.is_empty() {
            return Err(ModelRuntimeError::InvalidArgument(
                "at least one model file must be requested".to_string(),
            ));
        }

        let api = self
            .configure(ApiBuilder::from_env())
            .build()
            .map_err(|err| ModelRuntimeError::Source(format!("huggingface api error: {err}")))?;
        let repo = api.repo(Repo::with_revision(
            spec.repo_id.clone(),
            RepoType::Model,
            spec.revision.clone(),
        ));

        let mut files = BTreeMap::new();
        for request in &spec.files {
            check_cancelled(cancellation)?;
            match request {
                ModelFileRequest::Required(path) => {
                    let local = repo.get(path).map_err(|err| {
                        ModelRuntimeError::Source(format!(
                            "failed to download `{path}` from `{}`: {err}",
                            spec.repo_id
                        ))
                    })?;
                    files.insert(path.clone(), local);
                }
                ModelFileRequest::Optional(path) => {
                    if let Ok(local) = repo.get(path) {
                        files.insert(path.clone(), local);
                    }
                }
                ModelFileRequest::FirstAvailable(paths) => {
                    let mut last_error = None;
                    let mut found = None;
                    for path in paths {
                        check_cancelled(cancellation)?;
                        match repo.get(path) {
                            Ok(local) => {
                                found = Some((path.clone(), local));
                                break;
                            }
                            Err(err) => last_error = Some(err.to_string()),
                        }
                    }
                    if let Some((path, local)) = found {
                        files.insert(path, local);
                    } else {
                        return Err(ModelRuntimeError::Source(format!(
                            "none of the alternative files [{}] could be downloaded from `{}`{}",
                            paths.join(", "),
                            spec.repo_id,
                            last_error
                                .map(|err| format!("; last error: {err}"))
                                .unwrap_or_default()
                        )));
                    }
                }
            }
        }

        check_cancelled(cancellation)?;
        Ok(DownloadedModel {
            spec: spec.clone(),
            files,
        })
    }
}

pub(crate) fn check_cancelled(cancellation: Option<&CancellationToken>) -> Result<()> {
    if cancellation.is_some_and(CancellationToken::is_cancelled) {
        return Err(ModelRuntimeError::Cancelled);
    }
    Ok(())
}

/// Minimal downloader seam for bundle resolution tests and alternate materializers.
pub trait ModelDownloader {
    /// Downloads or otherwise stages the requested model files.
    fn download_model(&self, spec: &HuggingFaceModelSpec) -> Result<DownloadedModel>;

    /// Downloads or stages the requested files while observing `cancellation`.
    ///
    /// The default implementation only checks before and after
    /// [`ModelDownloader::download_model`]; implementations should override it
    /// to observe cancellation between individual file transfers.
    fn download_model_cancellable(
        &self,
        spec: &HuggingFaceModelSpec,
        cancellation: Option<&CancellationToken>,
    ) -> Result<DownloadedModel> {
        check_cancelled(cancellation)?;
        let downloaded = self.download_model(spec)?;
        check_cancelled(cancellation)?;
        Ok(downloaded)
    }
}

impl ModelDownloader for HuggingFaceDownloader {
    fn download_model(&self, spec: &HuggingFaceModelSpec) -> Result<DownloadedModel> {
        self.download(spec)
    }

    fn download_model_cancellable(
        &self,
        spec: &HuggingFaceModelSpec,
        cancellation: Option<&CancellationToken>,
    ) -> Result<DownloadedModel> {
        self.download_cancellable(spec, cancellation)
    }
}

#[cfg(test)]
mod tests {
    use std::io::{Read, Write};
    use std::net::TcpListener;
    use std::thread;
    use std::time::{Duration, Instant};

    use hf_hub::Cache;

    use super::*;

    /// Runs one download against a local server and returns the
    /// `Authorization` header the server received.
    ///
    /// `stored_login` is written where `huggingface-cli login` stores its
    /// token: the `token` file next to the `hub` cache directory, which is
    /// what `ApiBuilder::from_env` reads from `HF_HOME`.
    fn authorization_sent(
        downloader: HuggingFaceDownloader,
        stored_login: Option<&str>,
    ) -> Option<String> {
        let home = tempfile::tempdir().expect("temporary Hugging Face home");
        if let Some(token) = stored_login {
            std::fs::write(home.path().join("token"), token).expect("stored token");
        }

        let listener = TcpListener::bind("127.0.0.1:0").expect("local server");
        let endpoint = format!("http://{}", listener.local_addr().expect("server address"));
        listener.set_nonblocking(true).expect("non-blocking server");
        let server = thread::spawn(move || {
            let deadline = Instant::now() + Duration::from_secs(30);
            let mut stream = loop {
                match listener.accept() {
                    Ok((stream, _)) => break stream,
                    Err(_) if Instant::now() < deadline => thread::sleep(Duration::from_millis(5)),
                    Err(error) => panic!("no request reached the local server: {error}"),
                }
            };
            stream.set_nonblocking(false).expect("blocking stream");
            stream
                .set_read_timeout(Some(Duration::from_secs(30)))
                .expect("read timeout");
            let mut request = Vec::new();
            let mut chunk = [0_u8; 1024];
            while !request.windows(4).any(|window| window == b"\r\n\r\n") {
                let read = stream.read(&mut chunk).expect("request");
                if read == 0 {
                    break;
                }
                request.extend_from_slice(&chunk[..read]);
            }
            stream
                .write_all(
                    b"HTTP/1.1 404 Not Found\r\nContent-Length: 0\r\nConnection: close\r\n\r\n",
                )
                .expect("response");
            String::from_utf8(request).expect("request is text")
        });

        let builder =
            ApiBuilder::from_cache(Cache::new(home.path().join("hub"))).with_endpoint(endpoint);
        let api = downloader
            .progress(false)
            .configure(builder)
            .build()
            .expect("api");
        api.model("owner/model".to_string())
            .get("config.json")
            .expect_err("the local server answers 404");

        let request = server.join().expect("server thread");
        request.lines().find_map(|line| {
            let (name, value) = line.split_once(':')?;
            name.eq_ignore_ascii_case("authorization")
                .then(|| value.trim().to_string())
        })
    }

    #[test]
    fn stored_login_is_sent_when_no_token_is_given() {
        assert_eq!(
            authorization_sent(HuggingFaceDownloader::new(), Some("stored-login\n")),
            Some("Bearer stored-login".to_string())
        );
    }

    #[test]
    fn explicit_token_wins_over_stored_login() {
        assert_eq!(
            authorization_sent(
                HuggingFaceDownloader::new().token("explicit"),
                Some("stored-login\n")
            ),
            Some("Bearer explicit".to_string())
        );
    }

    #[test]
    fn no_credentials_are_sent_without_token_or_stored_login() {
        assert_eq!(authorization_sent(HuggingFaceDownloader::new(), None), None);
    }
}
