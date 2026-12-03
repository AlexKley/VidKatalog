use std::path::{Path, PathBuf};
use std::time::Duration;

use reqwest::header::CONTENT_TYPE;
use url::Url;

use crate::error::{CoreError, CoreResult};
use crate::youtube_url::is_valid_video_id;

const CACHE_SUBDIR_APP: &str = "beyond-youtube";
const CACHE_SUBDIR_THUMBS: &str = "thumbnails";
const SUPPORTED_EXTENSIONS: [&str; 3] = ["jpg", "webp", "png"];

#[derive(Debug, Clone)]
pub struct ThumbnailCache {
    cache_dir: PathBuf,
    http: reqwest::Client,
}

impl ThumbnailCache {
    pub fn new(cache_dir: impl Into<PathBuf>) -> Self {
        let http = reqwest::Client::builder()
            .timeout(Duration::from_secs(15))
            .build()
            .unwrap_or_else(|_| reqwest::Client::new());

        Self {
            cache_dir: cache_dir.into(),
            http,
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

        tokio::fs::create_dir_all(&self.cache_dir).await?;

        let response = self.http.get(thumbnail_url).send().await?;
        let status = response.status();
        if !status.is_success() {
            return Err(CoreError::ApiError {
                status: status.as_u16(),
                message: format!("failed to download thumbnail from {thumbnail_url}"),
            });
        }

        let content_type = response
            .headers()
            .get(CONTENT_TYPE)
            .and_then(|value| value.to_str().ok())
            .map(str::to_string);

        let ext = resolve_extension(content_type.as_deref(), thumbnail_url);
        let bytes = response.bytes().await?;

        let final_path = self.cache_dir.join(format!("{validated}.{ext}"));
        let temp_path = self.cache_dir.join(format!("{validated}.{ext}.tmp"));

        tokio::fs::write(&temp_path, &bytes).await?;
        tokio::fs::rename(&temp_path, &final_path).await?;

        Ok(final_path)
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

fn resolve_extension(content_type: Option<&str>, thumbnail_url: &str) -> &'static str {
    if let Some(mime) = content_type {
        let lower = mime.to_ascii_lowercase();
        if lower.contains("webp") {
            return "webp";
        }
        if lower.contains("png") {
            return "png";
        }
        if lower.contains("jpeg") || lower.contains("jpg") {
            return "jpg";
        }
    }

    if let Ok(parsed) = Url::parse(thumbnail_url) {
        let path = parsed.path().to_ascii_lowercase();
        if path.ends_with(".webp") {
            return "webp";
        }
        if path.ends_with(".png") {
            return "png";
        }
    }

    "jpg"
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
            "beyond_youtube_test_{label}_{}_{nanos}",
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
        let cache = ThumbnailCache::new(&dir);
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
        let cache = ThumbnailCache::new(&dir);
        let payload = b"RIFFfake-webp";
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
}
