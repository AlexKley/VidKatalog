use std::collections::HashMap;
use std::time::Duration;

use reqwest::StatusCode;
use serde::Deserialize;

use crate::error::{CoreError, CoreResult};
use crate::models::YouTubeVideoMetadata;
use crate::youtube_url::{
    canonical_video_url, extract_video_id, format_iso8601_duration, is_valid_video_id,
};

pub const DEFAULT_YOUTUBE_API_BASE_URL: &str = "https://www.googleapis.com/youtube/v3";
pub const DEFAULT_YOUTUBE_OEMBED_URL: &str = "https://www.youtube.com/oembed";

#[derive(Debug, Clone)]
pub struct YouTubeClient {
    http: reqwest::Client,
    api_key: Option<String>,
    api_base_url: String,
    oembed_url: String,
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
        let _ = dotenvy::dotenv();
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
            ("key", api_key),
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
                Some(YouTubeVideoMetadata {
                    id,
                    url,
                    title: item.snippet.title,
                    channel_title: item.snippet.channel_title,
                    thumbnail_url: item.snippet.thumbnails.and_then(Thumbnails::best_url),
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
        Ok(YouTubeVideoMetadata {
            id: trimmed.to_string(),
            url,
            title: payload.title,
            channel_title: payload.author_name,
            thumbnail_url: payload.thumbnail_url,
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
            .query(&[
                ("part", "snippet,contentDetails"),
                ("id", video_id),
                ("key", api_key),
            ])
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

        Ok(YouTubeVideoMetadata {
            id: item.id,
            url,
            title: item.snippet.title,
            channel_title: item.snippet.channel_title,
            thumbnail_url: item.snippet.thumbnails.and_then(Thumbnails::best_url),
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
            .query(&[
                ("part", "contentDetails"),
                ("id", joined.as_str()),
                ("key", api_key),
            ])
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
}
