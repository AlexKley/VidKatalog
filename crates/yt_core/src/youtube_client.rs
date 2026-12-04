use std::collections::{HashMap, HashSet};
use std::fmt;
use std::io::Write;
use std::path::PathBuf;
use std::time::Duration;

use reqwest::StatusCode;
use serde::Deserialize;
use serde_json::Value;
use tokio::process::Command;

use crate::error::{CoreError, CoreResult};
use crate::models::{decode_html_entities, YouTubeVideoMetadata};
use crate::stream_resolver::resolve_yt_dlp_binary;
use crate::youtube_url::{
    canonical_video_url, extract_video_id, format_iso8601_duration, is_valid_video_id,
    validate_thumbnail_url,
};

pub const DEFAULT_YOUTUBE_API_BASE_URL: &str = "https://www.googleapis.com/youtube/v3";
pub const DEFAULT_YOUTUBE_OEMBED_URL: &str = "https://www.youtube.com/oembed";
const APP_DATA_DIR: &str = "vidkatalog";
const YOUTUBE_KEY_FILE: &str = "youtube_api_key.txt";

pub fn default_youtube_api_key_path() -> PathBuf {
    dirs::data_local_dir()
        .unwrap_or_else(|| PathBuf::from("."))
        .join(APP_DATA_DIR)
        .join(YOUTUBE_KEY_FILE)
}

pub fn load_saved_youtube_api_key() -> Option<String> {
    let path = default_youtube_api_key_path();
    let raw = std::fs::read_to_string(path).ok()?;
    let trimmed = raw.trim();
    if trimmed.is_empty() {
        None
    } else {
        Some(trimmed.to_string())
    }
}

pub fn save_youtube_api_key(key: Option<&str>) -> CoreResult<()> {
    let path = default_youtube_api_key_path();
    let normalized = key.map(str::trim).filter(|value| !value.is_empty());

    match normalized {
        Some(value) => {
            if let Some(parent) = path.parent() {
                std::fs::create_dir_all(parent)?;
                #[cfg(unix)]
                {
                    use std::os::unix::fs::PermissionsExt;
                    let _ =
                        std::fs::set_permissions(parent, std::fs::Permissions::from_mode(0o700));
                }
            }
            let mut options = std::fs::OpenOptions::new();
            options.write(true).create(true).truncate(true);
            #[cfg(unix)]
            {
                use std::os::unix::fs::OpenOptionsExt;
                options.mode(0o600);
            }
            let mut file = options.open(&path)?;
            file.write_all(value.as_bytes())?;
            file.sync_all()?;
            #[cfg(unix)]
            {
                use std::os::unix::fs::PermissionsExt;
                let _ = std::fs::set_permissions(&path, std::fs::Permissions::from_mode(0o600));
            }
        }
        None => {
            if path.is_file() {
                std::fs::remove_file(&path)?;
            }
        }
    }

    Ok(())
}

#[derive(Clone)]
pub struct YouTubeClient {
    http: reqwest::Client,
    api_key: Option<String>,
    api_base_url: String,
    oembed_url: String,
}

impl fmt::Debug for YouTubeClient {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("YouTubeClient")
            .field("api_key", &self.api_key.as_ref().map(|_| "[REDACTED]"))
            .field("api_base_url", &self.api_base_url)
            .field("oembed_url", &self.oembed_url)
            .finish()
    }
}

impl YouTubeClient {
    pub fn new(api_key: Option<String>) -> Self {
        Self::with_base_urls(
            api_key,
            DEFAULT_YOUTUBE_API_BASE_URL.to_string(),
            DEFAULT_YOUTUBE_OEMBED_URL.to_string(),
        )
    }

    pub fn from_env() -> Self {
        if let Some(saved) = load_saved_youtube_api_key() {
            return Self::new(Some(saved));
        }

        #[cfg(debug_assertions)]
        let _ = dotenvy::dotenv();

        if std::env::var("YOUTUBE_API_KEY").is_err() {
            if let Some(data_dir) = dirs::data_local_dir() {
                let app_env = data_dir.join(APP_DATA_DIR).join(".env");
                if app_env.is_file() {
                    let _ = dotenvy::from_path(app_env);
                }
            }
        }

        let api_key = std::env::var("YOUTUBE_API_KEY")
            .ok()
            .map(|value| value.trim().to_string())
            .filter(|value| !value.is_empty());
        Self::new(api_key)
    }

    pub fn with_base_urls(
        api_key: Option<String>,
        api_base_url: impl Into<String>,
        oembed_url: impl Into<String>,
    ) -> Self {
        let normalized_key = api_key
            .map(|value| value.trim().to_string())
            .filter(|value| !value.is_empty());

        let http = reqwest::Client::builder()
            .timeout(Duration::from_secs(15))
            .redirect(reqwest::redirect::Policy::none())
            .build()
            .unwrap_or_else(|_| reqwest::Client::new());

        Self {
            http,
            api_key: normalized_key,
            api_base_url: api_base_url.into().trim_end_matches('/').to_string(),
            oembed_url: oembed_url.into().trim_end_matches('/').to_string(),
        }
    }

    pub fn has_api_key(&self) -> bool {
        self.api_key.is_some()
    }

    pub async fn search_videos(
        &self,
        query: &str,
        max_results: u8,
    ) -> CoreResult<Vec<YouTubeVideoMetadata>> {
        self.search_videos_with_language(query, max_results, None)
            .await
    }

    /// Searches YouTube using the official YouTube Data API v3 when an API key is configured,
    /// automatically falling back to keyless `yt-dlp ytsearch` when no key is set or the API fails.
    pub async fn search_videos_with_fallback(
        &self,
        query: &str,
        max_results: u8,
        relevance_language: Option<&str>,
    ) -> CoreResult<Vec<YouTubeVideoMetadata>> {
        let trimmed = query.trim();
        if trimmed.is_empty() {
            return Ok(Vec::new());
        }

        if self.api_key.is_some() {
            match self
                .search_videos_with_language(trimmed, max_results, relevance_language)
                .await
            {
                Ok(results) => return Ok(results),
                Err(_) => {
                    // Fall back to yt-dlp search when API key quota/auth fails.
                }
            }
        }

        search_via_yt_dlp(trimmed, max_results).await
    }

    pub async fn search_videos_with_language(
        &self,
        query: &str,
        max_results: u8,
        relevance_language: Option<&str>,
    ) -> CoreResult<Vec<YouTubeVideoMetadata>> {
        let trimmed = query.trim();
        if trimmed.is_empty() {
            return Ok(Vec::new());
        }

        let api_key = self.api_key.as_deref().ok_or(CoreError::MissingApiKey)?;
        let limit = max_results.clamp(1, 50).to_string();

        let mut query_params: Vec<(&str, &str)> = vec![
            ("part", "snippet"),
            ("type", "video"),
            ("q", trimmed),
            ("maxResults", limit.as_str()),
        ];

        if let Some(lang) = relevance_language
            .map(str::trim)
            .filter(|lang| !lang.is_empty())
        {
            query_params.push(("relevanceLanguage", lang));
        }

        let response = self
            .http
            .get(format!("{}/search", self.api_base_url))
            .header("x-goog-api-key", api_key)
            .query(&query_params)
            .send()
            .await?;

        let status = response.status();
        if !status.is_success() {
            let body = response.text().await.unwrap_or_default();
            return Err(CoreError::ApiError {
                status: status.as_u16(),
                message: body,
            });
        }

        let payload: SearchListResponse = response.json().await?;
        let mut results: Vec<YouTubeVideoMetadata> = payload
            .items
            .into_iter()
            .filter_map(|item| {
                let id = item.id.video_id?;
                let url = canonical_video_url(&id).ok()?;
                let thumbnail_url = item
                    .snippet
                    .thumbnails
                    .and_then(Thumbnails::best_url)
                    .filter(|u| validate_thumbnail_url(u).is_ok());
                Some(YouTubeVideoMetadata {
                    id,
                    url,
                    title: decode_html_entities(&item.snippet.title),
                    channel_title: decode_html_entities(&item.snippet.channel_title),
                    thumbnail_url,
                    duration: None,
                })
            })
            .collect();

        if !results.is_empty() {
            let ids: Vec<&str> = results.iter().map(|video| video.id.as_str()).collect();
            if let Ok(durations) = self.fetch_durations_batch(&ids, api_key).await {
                for video in &mut results {
                    if let Some(duration) = durations.get(&video.id) {
                        video.duration = Some(duration.clone());
                    }
                }
            }
        }

        Ok(results)
    }

    pub async fn fetch_video_by_url(&self, input: &str) -> CoreResult<YouTubeVideoMetadata> {
        let video_id = extract_video_id(input)?;
        self.fetch_video_by_id(&video_id).await
    }

    pub async fn fetch_video_by_id(&self, video_id: &str) -> CoreResult<YouTubeVideoMetadata> {
        let trimmed = video_id.trim();
        if !is_valid_video_id(trimmed) {
            return Err(CoreError::InvalidVideoId(video_id.to_string()));
        }

        if let Some(api_key) = self.api_key.as_deref() {
            match self.fetch_via_data_api(trimmed, api_key).await {
                Ok(metadata) => return Ok(metadata),
                Err(CoreError::VideoNotFound(_)) => {
                    return Err(CoreError::VideoNotFound(trimmed.to_string()));
                }
                Err(_) => {
                    // Fall back to oEmbed when YouTube Data API fails (e.g. quota/auth/5xx).
                }
            }
        }

        self.fetch_via_oembed(trimmed).await
    }

    pub async fn fetch_via_oembed(&self, video_id: &str) -> CoreResult<YouTubeVideoMetadata> {
        let trimmed = video_id.trim();
        let url = canonical_video_url(trimmed)?;

        let response = self
            .http
            .get(&self.oembed_url)
            .query(&[("url", url.as_str()), ("format", "json")])
            .send()
            .await?;

        let status = response.status();
        if status == StatusCode::NOT_FOUND || status == StatusCode::UNAUTHORIZED {
            return Err(CoreError::VideoNotFound(trimmed.to_string()));
        }
        if !status.is_success() {
            let body = response.text().await.unwrap_or_default();
            return Err(CoreError::ApiError {
                status: status.as_u16(),
                message: body,
            });
        }

        let payload: OEmbedResponse = response.json().await?;
        let thumbnail_url = payload
            .thumbnail_url
            .filter(|u| validate_thumbnail_url(u).is_ok());
        Ok(YouTubeVideoMetadata {
            id: trimmed.to_string(),
            url,
            title: decode_html_entities(&payload.title),
            channel_title: decode_html_entities(&payload.author_name),
            thumbnail_url,
            duration: None,
        })
    }

    async fn fetch_via_data_api(
        &self,
        video_id: &str,
        api_key: &str,
    ) -> CoreResult<YouTubeVideoMetadata> {
        let response = self
            .http
            .get(format!("{}/videos", self.api_base_url))
            .header("x-goog-api-key", api_key)
            .query(&[("part", "snippet,contentDetails"), ("id", video_id)])
            .send()
            .await?;

        let status = response.status();
        if !status.is_success() {
            let body = response.text().await.unwrap_or_default();
            return Err(CoreError::ApiError {
                status: status.as_u16(),
                message: body,
            });
        }

        let payload: VideoListResponse = response.json().await?;
        let item = payload
            .items
            .into_iter()
            .next()
            .ok_or_else(|| CoreError::VideoNotFound(video_id.to_string()))?;

        let url = canonical_video_url(&item.id)?;
        let duration = item
            .content_details
            .and_then(|details| details.duration)
            .and_then(|iso| format_iso8601_duration(&iso));
        let thumbnail_url = item
            .snippet
            .thumbnails
            .and_then(Thumbnails::best_url)
            .filter(|u| validate_thumbnail_url(u).is_ok());

        Ok(YouTubeVideoMetadata {
            id: item.id,
            url,
            title: decode_html_entities(&item.snippet.title),
            channel_title: decode_html_entities(&item.snippet.channel_title),
            thumbnail_url,
            duration,
        })
    }

    async fn fetch_durations_batch(
        &self,
        video_ids: &[&str],
        api_key: &str,
    ) -> CoreResult<HashMap<String, String>> {
        let joined = video_ids.join(",");
        let response = self
            .http
            .get(format!("{}/videos", self.api_base_url))
            .header("x-goog-api-key", api_key)
            .query(&[("part", "contentDetails"), ("id", joined.as_str())])
            .send()
            .await?;

        if !response.status().is_success() {
            return Ok(HashMap::new());
        }

        let payload: VideoDurationListResponse = response.json().await?;
        let mut map = HashMap::new();
        for item in payload.items {
            if let Some(duration) = item
                .content_details
                .and_then(|details| details.duration)
                .and_then(|iso| format_iso8601_duration(&iso))
            {
                map.insert(item.id, duration);
            }
        }
        Ok(map)
    }
}

async fn search_via_yt_dlp(query: &str, max_results: u8) -> CoreResult<Vec<YouTubeVideoMetadata>> {
    let limit = max_results.clamp(1, 50);
    let search_target = format!("ytsearch{limit}:{query}");
    let binary = resolve_yt_dlp_binary();

    let mut cmd = Command::new(&binary);
    cmd.kill_on_drop(true).args([
        "--flat-playlist",
        "--dump-single-json",
        "--no-warnings",
        "--no-playlist",
        "--",
        &search_target,
    ]);

    let output = tokio::time::timeout(Duration::from_secs(45), cmd.output())
        .await
        .map_err(|_| {
            CoreError::StreamResolutionFailed(
                "tempo esgotado na busca do YouTube via yt-dlp".to_string(),
            )
        })?
        .map_err(|err| {
            if err.kind() == std::io::ErrorKind::NotFound {
                CoreError::YtDlpNotFound
            } else {
                CoreError::Io(err)
            }
        })?;

    if !output.status.success() {
        let stderr = String::from_utf8_lossy(&output.stderr).trim().to_string();
        return Err(CoreError::StreamResolutionFailed(if stderr.is_empty() {
            format!("yt-dlp falhou na busca do YouTube ({})", output.status)
        } else {
            stderr
        }));
    }

    let stdout = String::from_utf8_lossy(&output.stdout);
    parse_yt_dlp_search_json(&stdout)
}

fn parse_yt_dlp_search_json(raw_json: &str) -> CoreResult<Vec<YouTubeVideoMetadata>> {
    let payload: Value = serde_json::from_str(raw_json).map_err(|err| {
        CoreError::StreamResolutionFailed(format!(
            "resposta JSON inválida do yt-dlp na busca: {err}"
        ))
    })?;

    let entries = payload
        .get("entries")
        .and_then(Value::as_array)
        .cloned()
        .unwrap_or_default();

    let mut results = Vec::new();
    let mut seen = HashSet::new();

    for entry in entries {
        let Some(id) = entry.get("id").and_then(Value::as_str).map(str::trim) else {
            continue;
        };
        if !is_valid_video_id(id) || !seen.insert(id.to_string()) {
            continue;
        }
        let Ok(url) = canonical_video_url(id) else {
            continue;
        };
        let title = entry
            .get("title")
            .and_then(Value::as_str)
            .map(str::trim)
            .filter(|t| !t.is_empty())
            .map(decode_html_entities)
            .unwrap_or_else(|| "Vídeo sem título".to_string());
        let channel_title = entry
            .get("channel")
            .or_else(|| entry.get("uploader"))
            .and_then(Value::as_str)
            .map(str::trim)
            .filter(|c| !c.is_empty())
            .map(decode_html_entities)
            .unwrap_or_else(|| "Canal desconhecido".to_string());
        let thumbnail_url = entry
            .get("thumbnails")
            .and_then(Value::as_array)
            .and_then(|arr| arr.last())
            .and_then(|item| item.get("url"))
            .and_then(Value::as_str)
            .map(str::to_string)
            .filter(|u| validate_thumbnail_url(u).is_ok())
            .or_else(|| {
                entry
                    .get("thumbnail")
                    .and_then(Value::as_str)
                    .map(str::to_string)
                    .filter(|u| validate_thumbnail_url(u).is_ok())
            })
            .or_else(|| Some(format!("https://i.ytimg.com/vi/{id}/hqdefault.jpg")));
        let duration = entry
            .get("duration_string")
            .and_then(Value::as_str)
            .map(str::to_string)
            .or_else(|| {
                entry
                    .get("duration")
                    .and_then(Value::as_f64)
                    .map(format_seconds_to_clock)
            });

        results.push(YouTubeVideoMetadata {
            id: id.to_string(),
            url,
            title,
            channel_title,
            thumbnail_url,
            duration,
        });
    }

    Ok(results)
}

fn format_seconds_to_clock(total_secs: f64) -> String {
    let secs = total_secs.max(0.0).round() as u64;
    let hours = secs / 3600;
    let minutes = (secs % 3600) / 60;
    let seconds = secs % 60;
    if hours > 0 {
        format!("{hours}:{minutes:02}:{seconds:02}")
    } else {
        format!("{minutes}:{seconds:02}")
    }
}

#[derive(Debug, Deserialize)]
struct SearchListResponse {
    #[serde(default)]
    items: Vec<SearchItem>,
}

#[derive(Debug, Deserialize)]
struct SearchItem {
    id: SearchItemId,
    snippet: VideoSnippet,
}

#[derive(Debug, Deserialize)]
struct SearchItemId {
    #[serde(rename = "videoId")]
    video_id: Option<String>,
}

#[derive(Debug, Deserialize)]
struct VideoListResponse {
    #[serde(default)]
    items: Vec<VideoItem>,
}

#[derive(Debug, Deserialize)]
struct VideoItem {
    id: String,
    snippet: VideoSnippet,
    #[serde(rename = "contentDetails")]
    content_details: Option<ContentDetails>,
}

#[derive(Debug, Deserialize)]
struct VideoDurationListResponse {
    #[serde(default)]
    items: Vec<VideoDurationItem>,
}

#[derive(Debug, Deserialize)]
struct VideoDurationItem {
    id: String,
    #[serde(rename = "contentDetails")]
    content_details: Option<ContentDetails>,
}

#[derive(Debug, Deserialize)]
struct VideoSnippet {
    title: String,
    #[serde(rename = "channelTitle")]
    channel_title: String,
    thumbnails: Option<Thumbnails>,
}

#[derive(Debug, Deserialize)]
struct ContentDetails {
    duration: Option<String>,
}

#[derive(Debug, Deserialize)]
struct Thumbnails {
    high: Option<ThumbnailAsset>,
    medium: Option<ThumbnailAsset>,
    default: Option<ThumbnailAsset>,
}

impl Thumbnails {
    fn best_url(self) -> Option<String> {
        self.high
            .or(self.medium)
            .or(self.default)
            .map(|asset| asset.url)
    }
}

#[derive(Debug, Deserialize)]
struct ThumbnailAsset {
    url: String,
}

#[derive(Debug, Deserialize)]
struct OEmbedResponse {
    title: String,
    author_name: String,
    thumbnail_url: Option<String>,
}

#[cfg(test)]
mod tests {
    use tokio::io::{AsyncReadExt, AsyncWriteExt};
    use tokio::net::TcpListener;

    use super::*;

    async fn spawn_mock_server<F>(handler: F) -> String
    where
        F: Fn(&str) -> (u16, String) + Send + Sync + 'static,
    {
        let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
        let addr = listener.local_addr().unwrap();

        tokio::spawn(async move {
            loop {
                let Ok((mut socket, _)) = listener.accept().await else {
                    break;
                };
                let mut buf = [0u8; 4096];
                let Ok(read) = socket.read(&mut buf).await else {
                    continue;
                };
                let request = String::from_utf8_lossy(&buf[..read]);
                let target = request
                    .lines()
                    .next()
                    .and_then(|line| line.split_whitespace().nth(1))
                    .unwrap_or("/");

                let (status, body) = handler(target);
                let reason = match status {
                    200 => "OK",
                    403 => "Forbidden",
                    404 => "Not Found",
                    _ => "Error",
                };
                let response = format!(
                    "HTTP/1.1 {status} {reason}\r\nContent-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{body}",
                    body.len()
                );
                let _ = socket.write_all(response.as_bytes()).await;
            }
        });

        format!("http://{addr}")
    }

    #[tokio::test]
    async fn search_videos_returns_results_with_durations() {
        let base_url = spawn_mock_server(|path| {
            if path.starts_with("/search?") {
                (
                    200,
                    r#"{
                        "items": [
                            {
                                "id": { "videoId": "dQw4w9WgXcQ" },
                                "snippet": {
                                    "title": "Rust Iced Tutorial",
                                    "channelTitle": "Rust Channel",
                                    "thumbnails": {
                                        "high": { "url": "https://i.ytimg.com/vi/dQw4w9WgXcQ/hqdefault.jpg" }
                                    }
                                }
                            }
                        ]
                    }"#
                    .to_string(),
                )
            } else if path.starts_with("/videos?") {
                (
                    200,
                    r#"{
                        "items": [
                            {
                                "id": "dQw4w9WgXcQ",
                                "contentDetails": { "duration": "PT15M42S" }
                            }
                        ]
                    }"#
                    .to_string(),
                )
            } else {
                (404, "{}".to_string())
            }
        })
        .await;

        let client = YouTubeClient::with_base_urls(
            Some("test-key".to_string()),
            &base_url,
            format!("{base_url}/oembed"),
        );

        let results = client.search_videos("rust iced", 10).await.unwrap();
        assert_eq!(results.len(), 1);
        assert_eq!(results[0].id, "dQw4w9WgXcQ");
        assert_eq!(results[0].title, "Rust Iced Tutorial");
        assert_eq!(results[0].channel_title, "Rust Channel");
        assert_eq!(results[0].duration.as_deref(), Some("15:42"));
        assert_eq!(
            results[0].thumbnail_url.as_deref(),
            Some("https://i.ytimg.com/vi/dQw4w9WgXcQ/hqdefault.jpg")
        );
    }

    #[tokio::test]
    async fn search_videos_requires_api_key() {
        let client = YouTubeClient::new(None);
        let err = client.search_videos("rust", 5).await.unwrap_err();
        assert!(matches!(err, CoreError::MissingApiKey));
        assert!(client.search_videos("   ", 5).await.unwrap().is_empty());
    }

    #[tokio::test]
    async fn fetch_by_url_uses_data_api_when_available() {
        let base_url = spawn_mock_server(|path| {
            if path.starts_with("/videos?") {
                (
                    200,
                    r#"{
                        "items": [
                            {
                                "id": "dQw4w9WgXcQ",
                                "snippet": {
                                    "title": "API Video",
                                    "channelTitle": "API Channel",
                                    "thumbnails": {
                                        "medium": { "url": "https://i.ytimg.com/vi/dQw4w9WgXcQ/mqdefault.jpg" }
                                    }
                                },
                                "contentDetails": { "duration": "PT1H02M03S" }
                            }
                        ]
                    }"#
                    .to_string(),
                )
            } else {
                (404, "{}".to_string())
            }
        })
        .await;

        let client = YouTubeClient::with_base_urls(
            Some("valid-key".to_string()),
            &base_url,
            format!("{base_url}/oembed"),
        );

        let metadata = client
            .fetch_video_by_url("https://youtu.be/dQw4w9WgXcQ?t=10")
            .await
            .unwrap();
        assert_eq!(metadata.id, "dQw4w9WgXcQ");
        assert_eq!(metadata.title, "API Video");
        assert_eq!(metadata.channel_title, "API Channel");
        assert_eq!(metadata.duration.as_deref(), Some("1:02:03"));
    }

    #[tokio::test]
    async fn fetch_by_url_falls_back_to_oembed_when_api_quota_fails_or_key_missing() {
        let base_url = spawn_mock_server(|path| {
            if path.starts_with("/videos?") {
                (403, r#"{"error":{"message":"quotaExceeded"}}"#.to_string())
            } else if path.starts_with("/oembed?") {
                (
                    200,
                    r#"{
                        "title": "Fallback OEmbed Video",
                        "author_name": "Fallback Channel",
                        "thumbnail_url": "https://i.ytimg.com/vi/dQw4w9WgXcQ/hqdefault.jpg"
                    }"#
                    .to_string(),
                )
            } else {
                (404, "{}".to_string())
            }
        })
        .await;

        let client_with_quota_error = YouTubeClient::with_base_urls(
            Some("quota-key".to_string()),
            &base_url,
            format!("{base_url}/oembed"),
        );
        let from_fallback = client_with_quota_error
            .fetch_video_by_url("https://www.youtube.com/watch?v=dQw4w9WgXcQ")
            .await
            .unwrap();
        assert_eq!(from_fallback.title, "Fallback OEmbed Video");
        assert_eq!(from_fallback.channel_title, "Fallback Channel");
        assert_eq!(from_fallback.duration, None);

        let client_without_key =
            YouTubeClient::with_base_urls(None, &base_url, format!("{base_url}/oembed"));
        let from_oembed = client_without_key
            .fetch_video_by_id("dQw4w9WgXcQ")
            .await
            .unwrap();
        assert_eq!(from_oembed.title, "Fallback OEmbed Video");
    }

    #[tokio::test]
    async fn fetch_returns_not_found_when_video_does_not_exist() {
        let base_url = spawn_mock_server(|path| {
            if path.starts_with("/videos?") {
                (200, r#"{"items": []}"#.to_string())
            } else {
                (404, "Not Found".to_string())
            }
        })
        .await;

        let client = YouTubeClient::with_base_urls(
            Some("key".to_string()),
            &base_url,
            format!("{base_url}/oembed"),
        );
        let err = client.fetch_video_by_id("dQw4w9WgXcQ").await.unwrap_err();
        assert!(matches!(err, CoreError::VideoNotFound(_)));
    }

    #[tokio::test]
    async fn search_videos_with_language_appends_relevance_language_query_param() {
        let base_url = spawn_mock_server(|path| {
            if path.starts_with("/search?") && path.contains("relevanceLanguage=en") {
                (
                    200,
                    r#"{
                        "items": [
                            {
                                "id": { "videoId": "dQw4w9WgXcQ" },
                                "snippet": {
                                    "title": "English Rust Talk",
                                    "channelTitle": "RustConf"
                                }
                            }
                        ]
                    }"#
                    .to_string(),
                )
            } else if path.starts_with("/videos?") {
                (200, r#"{"items": []}"#.to_string())
            } else {
                (400, "missing relevanceLanguage".to_string())
            }
        })
        .await;

        let client = YouTubeClient::with_base_urls(
            Some("test-key".to_string()),
            &base_url,
            format!("{base_url}/oembed"),
        );

        let results = client
            .search_videos_with_language("rust", 20, Some("en"))
            .await
            .unwrap();
        assert_eq!(results.len(), 1);
        assert_eq!(results[0].title, "English Rust Talk");
    }

    #[test]
    fn parses_yt_dlp_flat_search_results() {
        let sample = r#"{
            "entries": [
                {
                    "id": "dQw4w9WgXcQ",
                    "title": "Rust Async Deep Dive",
                    "channel": "Rust Lab",
                    "duration": 185.0,
                    "thumbnails": [{"url": "https://i.ytimg.com/vi/dQw4w9WgXcQ/hqdefault.jpg"}]
                },
                {
                    "id": "invalid",
                    "title": "Should Skip"
                }
            ]
        }"#;

        let parsed = parse_yt_dlp_search_json(sample).unwrap();
        assert_eq!(parsed.len(), 1);
        assert_eq!(parsed[0].id, "dQw4w9WgXcQ");
        assert_eq!(parsed[0].title, "Rust Async Deep Dive");
        assert_eq!(parsed[0].channel_title, "Rust Lab");
        assert_eq!(parsed[0].duration.as_deref(), Some("3:05"));
        assert_eq!(
            parsed[0].thumbnail_url.as_deref(),
            Some("https://i.ytimg.com/vi/dQw4w9WgXcQ/hqdefault.jpg")
        );
    }

    #[test]
    fn parse_yt_dlp_search_json_deduplicates_and_applies_fallbacks() {
        let sample = r#"{
            "entries": [
                {
                    "id": "abc12345678",
                    "title": "   ",
                    "uploader": "Uploader Fallback",
                    "duration": 3665.0
                },
                {
                    "id": "abc12345678",
                    "title": "Duplicate Should Be Ignored",
                    "channel": "Other"
                },
                {
                    "id": "xyz98765432",
                    "title": "With Duration String",
                    "duration_string": "12:34",
                    "thumbnail": "https://img.example/untrusted.jpg"
                }
            ]
        }"#;

        let parsed = parse_yt_dlp_search_json(sample).unwrap();
        assert_eq!(parsed.len(), 2);

        assert_eq!(parsed[0].id, "abc12345678");
        assert_eq!(parsed[0].title, "Vídeo sem título");
        assert_eq!(parsed[0].channel_title, "Uploader Fallback");
        assert_eq!(parsed[0].duration.as_deref(), Some("1:01:05"));
        assert_eq!(
            parsed[0].thumbnail_url.as_deref(),
            Some("https://i.ytimg.com/vi/abc12345678/hqdefault.jpg")
        );

        assert_eq!(parsed[1].id, "xyz98765432");
        assert_eq!(parsed[1].channel_title, "Canal desconhecido");
        assert_eq!(parsed[1].duration.as_deref(), Some("12:34"));
        // Untrusted thumbnail host must safely fall back to canonical YouTube CDN URL.
        assert_eq!(
            parsed[1].thumbnail_url.as_deref(),
            Some("https://i.ytimg.com/vi/xyz98765432/hqdefault.jpg")
        );

        assert!(matches!(
            parse_yt_dlp_search_json("{ broken json"),
            Err(CoreError::StreamResolutionFailed(_))
        ));
    }

    #[tokio::test]
    async fn search_fallback_handles_empty_query_whitespace_key_and_api_success() {
        let whitespace_key_client = YouTubeClient::new(Some("   ".to_string()));
        assert!(!whitespace_key_client.has_api_key());
        assert!(whitespace_key_client
            .search_videos_with_fallback("   ", 10, Some("pt"))
            .await
            .unwrap()
            .is_empty());

        let base_url = spawn_mock_server(|path| {
            if path.starts_with("/search?") && path.contains("relevanceLanguage=pt") {
                (
                    200,
                    r#"{
                        "items": [
                            {
                                "id": { "videoId": "dQw4w9WgXcQ" },
                                "snippet": {
                                    "title": "Rust em Português",
                                    "channelTitle": "Canal Rust BR"
                                }
                            }
                        ]
                    }"#
                    .to_string(),
                )
            } else if path.starts_with("/videos?") {
                // Simulate duration batch failure; search must still succeed with duration = None.
                (500, "Internal Server Error".to_string())
            } else if path.starts_with("/oembed?") {
                (500, "Upstream error".to_string())
            } else {
                (404, "{}".to_string())
            }
        })
        .await;

        let client = YouTubeClient::with_base_urls(
            Some("valid-key".to_string()),
            &base_url,
            format!("{base_url}/oembed"),
        );
        assert!(client.has_api_key());

        let results = client
            .search_videos_with_fallback("rust", 21, Some("pt"))
            .await
            .unwrap();
        assert_eq!(results.len(), 1);
        assert_eq!(results[0].title, "Rust em Português");
        assert_eq!(results[0].duration, None);

        // oEmbed 500 maps to ApiError (not VideoNotFound)
        let oembed_err = client.fetch_via_oembed("dQw4w9WgXcQ").await.unwrap_err();
        assert!(matches!(
            oembed_err,
            CoreError::ApiError { status: 500, .. }
        ));
    }

    #[test]
    fn vidkatalog_default_storage_paths_are_consistent() {
        assert!(default_youtube_api_key_path()
            .ends_with(std::path::Path::new("vidkatalog").join("youtube_api_key.txt")));
        assert!(crate::default_downloads_dir().ends_with("VidKatalog"));
        if let Ok(cache) = crate::ThumbnailCache::default_local() {
            assert!(cache
                .cache_dir()
                .ends_with(std::path::Path::new("vidkatalog").join("thumbnails")));
        }
    }
}
