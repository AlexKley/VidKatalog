use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};
use std::time::Duration;

use url::Url;

use crate::error::{CoreError, CoreResult};
use crate::youtube_url::{is_allowed_thumbnail_host, is_valid_video_id, validate_thumbnail_url};

const CACHE_SUBDIR_APP: &str = "vidkatalog";
const CACHE_SUBDIR_THUMBS: &str = "thumbnails";
const SUPPORTED_EXTENSIONS: [&str; 3] = ["jpg", "webp", "png"];
const MAX_THUMBNAIL_BYTES: usize = 5 * 1024 * 1024;
static TMP_FILE_SEQ: AtomicU64 = AtomicU64::new(0);

#[derive(Debug, Clone)]
pub struct ThumbnailCache {
    cache_dir: PathBuf,
    http: reqwest::Client,
    #[cfg(test)]
    allow_insecure_loopback: bool,
}

impl ThumbnailCache {
    pub fn new(cache_dir: impl Into<PathBuf>) -> Self {
        let redirect_policy = reqwest::redirect::Policy::custom(|attempt| {
            if attempt.previous().len() >= 5 {
                return attempt.error("too many redirects");
            }
            let url = attempt.url();
            let valid_redirect = url.scheme() == "https"
                && url.username().is_empty()
                && url.password().is_none()
                && url.host_str().is_some_and(is_allowed_thumbnail_host);
            if valid_redirect {
                attempt.follow()
            } else {
                attempt.error("blocked redirect to untrusted thumbnail host")
            }
        });

        let http = reqwest::Client::builder()
            .timeout(Duration::from_secs(15))
            .redirect(redirect_policy)
            .build()
            .unwrap_or_else(|_| reqwest::Client::new());

        Self {
            cache_dir: cache_dir.into(),
            http,
            #[cfg(test)]
            allow_insecure_loopback: false,
        }
    }

    #[cfg(test)]
    fn new_allow_loopback_for_tests(cache_dir: impl Into<PathBuf>) -> Self {
        let http = reqwest::Client::builder()
            .timeout(Duration::from_secs(15))
            .redirect(reqwest::redirect::Policy::none())
            .build()
            .unwrap_or_else(|_| reqwest::Client::new());
        Self {
            cache_dir: cache_dir.into(),
            http,
            allow_insecure_loopback: true,
        }
    }

    pub fn default_local() -> CoreResult<Self> {
        let base = dirs::data_local_dir().ok_or(CoreError::CacheDirUnavailable)?;
        Ok(Self::new(
            base.join(CACHE_SUBDIR_APP).join(CACHE_SUBDIR_THUMBS),
        ))
    }

    pub fn cache_dir(&self) -> &Path {
        &self.cache_dir
    }

    pub async fn get_cached_path(&self, video_id: &str) -> CoreResult<Option<PathBuf>> {
        let validated = validate_video_id(video_id)?;

        for ext in SUPPORTED_EXTENSIONS {
            let candidate = self.cache_dir.join(format!("{validated}.{ext}"));
            if let Ok(meta) = tokio::fs::metadata(&candidate).await {
                if meta.is_file() && meta.len() > 0 {
                    return Ok(Some(candidate));
                }
            }
        }

        Ok(None)
    }

    pub async fn get_or_download(
        &self,
        video_id: &str,
        thumbnail_url: &str,
    ) -> CoreResult<PathBuf> {
        let validated = validate_video_id(video_id)?;

        if let Some(existing) = self.get_cached_path(validated).await? {
            return Ok(existing);
        }

        let validated_url = self.validate_fetch_url(thumbnail_url)?;

        tokio::fs::create_dir_all(&self.cache_dir).await?;
        #[cfg(unix)]
        if let Some(app_dir) = self.cache_dir.parent() {
            if app_dir.file_name().and_then(|n| n.to_str()) == Some(CACHE_SUBDIR_APP) {
                use std::os::unix::fs::PermissionsExt;
                let _ = std::fs::set_permissions(app_dir, std::fs::Permissions::from_mode(0o700));
            }
        }

        let mut response = self.http.get(validated_url).send().await?;
        let status = response.status();
        if !status.is_success() {
            return Err(CoreError::ApiError {
                status: status.as_u16(),
                message: "failed to download thumbnail".to_string(),
            });
        }

        if response
            .content_length()
            .is_some_and(|len| len > MAX_THUMBNAIL_BYTES as u64)
        {
            return Err(CoreError::ApiError {
                status: 413,
                message: "thumbnail exceeds maximum allowed size".to_string(),
            });
        }

        let mut bytes = Vec::new();
        while let Some(chunk) = response.chunk().await? {
            if bytes.len().saturating_add(chunk.len()) > MAX_THUMBNAIL_BYTES {
                return Err(CoreError::ApiError {
                    status: 413,
                    message: "thumbnail exceeds maximum allowed size".to_string(),
                });
            }
            bytes.extend_from_slice(&chunk);
        }

        let ext = detect_image_extension(&bytes).ok_or_else(|| CoreError::ApiError {
            status: 415,
            message: "thumbnail payload is not a supported image format".to_string(),
        })?;

        let final_path = self.cache_dir.join(format!("{validated}.{ext}"));
        let seq = TMP_FILE_SEQ.fetch_add(1, Ordering::Relaxed);
        let temp_path = self.cache_dir.join(format!(
            "{validated}.{ext}.{}.{seq}.tmp",
            std::process::id()
        ));

        tokio::fs::write(&temp_path, &bytes).await?;
        if let Err(err) = tokio::fs::rename(&temp_path, &final_path).await {
            let _ = tokio::fs::remove_file(&temp_path).await;
            return Err(err.into());
        }

        Ok(final_path)
    }

    fn validate_fetch_url(&self, thumbnail_url: &str) -> CoreResult<Url> {
        #[cfg(test)]
        if self.allow_insecure_loopback {
            let parsed = Url::parse(thumbnail_url.trim())
                .map_err(|_| CoreError::InvalidYouTubeUrl(thumbnail_url.to_string()))?;
            if parsed.host_str() == Some("127.0.0.1") {
                return Ok(parsed);
            }
        }
        validate_thumbnail_url(thumbnail_url)
    }

    pub async fn evict(&self, video_id: &str) -> CoreResult<bool> {
        let validated = validate_video_id(video_id)?;
        let mut removed = false;

        for ext in SUPPORTED_EXTENSIONS {
            let candidate = self.cache_dir.join(format!("{validated}.{ext}"));
            match tokio::fs::remove_file(&candidate).await {
                Ok(()) => removed = true,
                Err(err) if err.kind() == std::io::ErrorKind::NotFound => {}
                Err(err) => return Err(err.into()),
            }
        }

        Ok(removed)
    }

    pub async fn clear(&self) -> CoreResult<usize> {
        let mut entries = match tokio::fs::read_dir(&self.cache_dir).await {
            Ok(entries) => entries,
            Err(err) if err.kind() == std::io::ErrorKind::NotFound => return Ok(0),
            Err(err) => return Err(err.into()),
        };

        let mut removed = 0;
        while let Some(entry) = entries.next_entry().await? {
            if entry.file_type().await?.is_file() {
                tokio::fs::remove_file(entry.path()).await?;
                removed += 1;
            }
        }

        Ok(removed)
    }
}

fn validate_video_id(video_id: &str) -> CoreResult<&str> {
    let trimmed = video_id.trim();
    if !is_valid_video_id(trimmed) {
        return Err(CoreError::InvalidVideoId(video_id.to_string()));
    }
    Ok(trimmed)
}

fn detect_image_extension(bytes: &[u8]) -> Option<&'static str> {
    if bytes.len() >= 3 && bytes[0] == 0xFF && bytes[1] == 0xD8 && bytes[2] == 0xFF {
        return Some("jpg");
    }
    if bytes.starts_with(b"\x89PNG\r\n\x1a\n") {
        return Some("png");
    }
    if bytes.len() >= 12 && &bytes[0..4] == b"RIFF" && &bytes[8..12] == b"WEBP" {
        return Some("webp");
    }
    None
}

#[cfg(test)]
mod tests {
    use std::sync::atomic::{AtomicUsize, Ordering};
    use std::sync::Arc;
    use std::time::{SystemTime, UNIX_EPOCH};

    use tokio::io::{AsyncReadExt, AsyncWriteExt};
    use tokio::net::TcpListener;

    use super::*;

    fn unique_temp_dir(label: &str) -> PathBuf {
        let nanos = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap()
            .as_nanos();
        std::env::temp_dir().join(format!(
            "vidkatalog_test_{label}_{}_{nanos}",
            std::process::id()
        ))
    }

    async fn spawn_image_server(
        body: &'static [u8],
        content_type: &'static str,
    ) -> (String, Arc<AtomicUsize>) {
        let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
        let addr = listener.local_addr().unwrap();
        let hits = Arc::new(AtomicUsize::new(0));
        let hits_clone = Arc::clone(&hits);

        tokio::spawn(async move {
            loop {
                let Ok((mut socket, _)) = listener.accept().await else {
                    break;
                };
                hits_clone.fetch_add(1, Ordering::SeqCst);
                let mut buf = [0u8; 1024];
                let _ = socket.read(&mut buf).await;
                let header = format!(
                    "HTTP/1.1 200 OK\r\nContent-Type: {content_type}\r\nContent-Length: {}\r\nConnection: close\r\n\r\n",
                    body.len()
                );
                let _ = socket.write_all(header.as_bytes()).await;
                let _ = socket.write_all(body).await;
            }
        });

        (format!("http://{addr}/thumb.jpg"), hits)
    }

    #[tokio::test]
    async fn downloads_caches_reuses_and_evicts_thumbnail() {
        let dir = unique_temp_dir("download_reuse");
        let cache = ThumbnailCache::new_allow_loopback_for_tests(&dir);
        let payload = b"\xff\xd8\xff\xe0fake-jpeg-bytes";
        let (url, hits) = spawn_image_server(payload, "image/jpeg").await;

        assert_eq!(cache.get_cached_path("dQw4w9WgXcQ").await.unwrap(), None);

        let first_path = cache.get_or_download("dQw4w9WgXcQ", &url).await.unwrap();
        assert_eq!(first_path.extension().and_then(|e| e.to_str()), Some("jpg"));
        assert_eq!(tokio::fs::read(&first_path).await.unwrap(), payload);
        assert_eq!(hits.load(Ordering::SeqCst), 1);

        // Second request must hit local disk cache without making another HTTP call.
        let second_path = cache.get_or_download("dQw4w9WgXcQ", &url).await.unwrap();
        assert_eq!(second_path, first_path);
        assert_eq!(hits.load(Ordering::SeqCst), 1);

        assert!(cache.evict("dQw4w9WgXcQ").await.unwrap());
        assert!(!cache.evict("dQw4w9WgXcQ").await.unwrap());
        assert_eq!(cache.get_cached_path("dQw4w9WgXcQ").await.unwrap(), None);

        let _ = tokio::fs::remove_dir_all(&dir).await;
    }

    #[tokio::test]
    async fn detects_webp_content_type_and_clears_cache() {
        let dir = unique_temp_dir("webp_clear");
        let cache = ThumbnailCache::new_allow_loopback_for_tests(&dir);
        let payload = b"RIFF\x12\x00\x00\x00WEBPfake-webp";
        let (url, _) = spawn_image_server(payload, "image/webp").await;

        let path = cache.get_or_download("abc12345678", &url).await.unwrap();
        assert_eq!(path.extension().and_then(|e| e.to_str()), Some("webp"));

        let removed = cache.clear().await.unwrap();
        assert_eq!(removed, 1);
        assert_eq!(cache.clear().await.unwrap(), 0);

        let _ = tokio::fs::remove_dir_all(&dir).await;
    }

    #[tokio::test]
    async fn rejects_invalid_video_id_to_prevent_path_traversal() {
        let dir = unique_temp_dir("traversal");
        let cache = ThumbnailCache::new(&dir);

        let err = cache
            .get_or_download("../evil_id!", "http://127.0.0.1:1/x.jpg")
            .await
            .unwrap_err();
        assert!(matches!(err, CoreError::InvalidVideoId(_)));
    }

    #[tokio::test]
    async fn rejects_non_image_magic_bytes_and_handles_concurrent_downloads() {
        let dir = unique_temp_dir("magic_concurrent");
        let cache = ThumbnailCache::new_allow_loopback_for_tests(&dir);

        let (html_url, _) = spawn_image_server(b"<html>not an image</html>", "image/jpeg").await;
        let err = cache
            .get_or_download("dQw4w9WgXcQ", &html_url)
            .await
            .unwrap_err();
        assert!(matches!(err, CoreError::ApiError { status: 415, .. }));
        assert_eq!(cache.get_cached_path("dQw4w9WgXcQ").await.unwrap(), None);

        let (empty_url, _) = spawn_image_server(b"", "image/png").await;
        let empty_err = cache
            .get_or_download("dQw4w9WgXcQ", &empty_url)
            .await
            .unwrap_err();
        assert!(matches!(empty_err, CoreError::ApiError { status: 415, .. }));

        let jpeg_payload = b"\xff\xd8\xff\xe0valid-concurrent-jpeg";
        let (jpeg_url, _) = spawn_image_server(jpeg_payload, "image/jpeg").await;
        let mut join_set = tokio::task::JoinSet::new();
        for _ in 0..6 {
            let cache_clone = cache.clone();
            let url_clone = jpeg_url.clone();
            join_set
                .spawn(async move { cache_clone.get_or_download("abc12345678", &url_clone).await });
        }

        while let Some(res) = join_set.join_next().await {
            let path = res.unwrap().unwrap();
            assert_eq!(tokio::fs::read(&path).await.unwrap(), jpeg_payload);
        }

        let _ = tokio::fs::remove_dir_all(&dir).await;
    }
}
