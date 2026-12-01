use serde::{Deserialize, Serialize};

pub const DEFAULT_FOLDER_ICON: &str = "folder";

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Folder {
    pub id: i64,
    pub name: String,
    pub parent_id: Option<i64>,
    pub icon: String,
    pub position: i64,
    pub created_at: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct NewFolder {
    pub name: String,
    pub parent_id: Option<i64>,
    pub icon: Option<String>,
    pub position: Option<i64>,
}

impl NewFolder {
    pub fn new(name: impl Into<String>) -> Self {
        Self {
            name: name.into(),
            parent_id: None,
            icon: None,
            position: None,
        }
    }

    pub fn with_parent(mut self, parent_id: i64) -> Self {
        self.parent_id = Some(parent_id);
        self
    }

    pub fn with_icon(mut self, icon: impl Into<String>) -> Self {
        self.icon = Some(icon.into());
        self
    }

    pub fn with_position(mut self, position: i64) -> Self {
        self.position = Some(position);
        self
    }
}

#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct UpdateFolder {
    pub name: Option<String>,
    pub parent_id: Option<Option<i64>>,
    pub icon: Option<String>,
    pub position: Option<i64>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Video {
    pub id: String,
    pub url: String,
    pub title: String,
    pub channel_title: String,
    pub thumbnail_url: Option<String>,
    pub local_thumb_path: Option<String>,
    pub duration: Option<String>,
    pub is_favorite: bool,
    pub folder_id: Option<i64>,
    pub notes: Option<String>,
    #[serde(default)]
    pub tags: Vec<String>,
    pub created_at: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct NewVideo {
    pub id: String,
    pub url: String,
    pub title: String,
    pub channel_title: String,
    pub thumbnail_url: Option<String>,
    pub local_thumb_path: Option<String>,
    pub duration: Option<String>,
    pub is_favorite: bool,
    pub folder_id: Option<i64>,
    pub notes: Option<String>,
    #[serde(default)]
    pub tags: Vec<String>,
}

impl NewVideo {
    pub fn new(
        id: impl Into<String>,
        url: impl Into<String>,
        title: impl Into<String>,
        channel_title: impl Into<String>,
    ) -> Self {
        Self {
            id: id.into(),
            url: url.into(),
            title: title.into(),
            channel_title: channel_title.into(),
            thumbnail_url: None,
            local_thumb_path: None,
            duration: None,
            is_favorite: false,
            folder_id: None,
            notes: None,
            tags: Vec::new(),
        }
    }
}

pub fn normalize_tag(raw: &str) -> Option<String> {
    let stripped = raw.trim().trim_start_matches('#').trim();
    if stripped.is_empty() {
        return None;
    }

    let mut normalized = String::with_capacity(stripped.len());
    let mut last_was_dash = false;
    for ch in stripped.chars() {
        if ch.is_whitespace() {
            if !last_was_dash && !normalized.is_empty() {
                normalized.push('-');
                last_was_dash = true;
            }
        } else {
            for lower in ch.to_lowercase() {
                normalized.push(lower);
            }
            last_was_dash = ch == '-';
        }
    }

    let trimmed = normalized.trim_matches('-').to_string();
    if trimmed.is_empty() {
        None
    } else {
        Some(trimmed)
    }
}

pub fn parse_tags_input(raw: &str) -> Vec<String> {
    let mut tags = Vec::new();
    for piece in raw.split([',', ';']) {
        if let Some(tag) = normalize_tag(piece) {
            if !tags.contains(&tag) {
                tags.push(tag);
            }
        }
    }
    tags
}

#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct UpdateVideo {
    pub title: Option<String>,
    pub channel_title: Option<String>,
    pub thumbnail_url: Option<Option<String>>,
    pub local_thumb_path: Option<Option<String>>,
    pub duration: Option<Option<String>>,
    pub is_favorite: Option<bool>,
    pub folder_id: Option<Option<i64>>,
    pub notes: Option<Option<String>>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Channel {
    pub id: i64,
    pub name: String,
    pub url: Option<String>,
    pub created_at: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct NewChannel {
    pub name: String,
    pub url: Option<String>,
}

impl NewChannel {
    pub fn new(name: impl Into<String>) -> Self {
        Self {
            name: name.into(),
            url: None,
        }
    }

    pub fn with_url(mut self, url: impl Into<String>) -> Self {
        self.url = Some(url.into());
        self
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum VideoFilter {
    All,
    Favorites,
    Unfiled,
    Folder(i64),
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct YouTubeVideoMetadata {
    pub id: String,
    pub url: String,
    pub title: String,
    pub channel_title: String,
    pub thumbnail_url: Option<String>,
    pub duration: Option<String>,
}

impl YouTubeVideoMetadata {
    pub fn into_new_video(
        self,
        folder_id: Option<i64>,
        local_thumb_path: Option<String>,
    ) -> NewVideo {
        NewVideo {
            id: self.id,
            url: self.url,
            title: self.title,
            channel_title: self.channel_title,
            thumbnail_url: self.thumbnail_url,
            local_thumb_path,
            duration: self.duration,
            is_favorite: false,
            folder_id,
            notes: None,
            tags: Vec::new(),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn new_folder_builder_defaults_and_chaining() {
        let minimal = NewFolder::new("Rust");
        assert_eq!(minimal.name, "Rust");
        assert_eq!(minimal.parent_id, None);
        assert_eq!(minimal.icon, None);
        assert_eq!(minimal.position, None);
        assert_eq!(DEFAULT_FOLDER_ICON, "folder");

        let customized = NewFolder::new("Async")
            .with_parent(42)
            .with_icon("bolt")
            .with_position(3);
        assert_eq!(customized.name, "Async");
        assert_eq!(customized.parent_id, Some(42));
        assert_eq!(customized.icon.as_deref(), Some("bolt"));
        assert_eq!(customized.position, Some(3));
    }

    #[test]
    fn new_video_initializes_safe_defaults() {
        let video = NewVideo::new(
            "dQw4w9WgXcQ",
            "https://www.youtube.com/watch?v=dQw4w9WgXcQ",
            "Sample Video",
            "Sample Channel",
        );

        assert_eq!(video.id, "dQw4w9WgXcQ");
        assert_eq!(video.url, "https://www.youtube.com/watch?v=dQw4w9WgXcQ");
        assert_eq!(video.title, "Sample Video");
        assert_eq!(video.channel_title, "Sample Channel");
        assert_eq!(video.thumbnail_url, None);
        assert_eq!(video.local_thumb_path, None);
        assert_eq!(video.duration, None);
        assert!(!video.is_favorite);
        assert_eq!(video.folder_id, None);
        assert_eq!(video.notes, None);
    }

    #[test]
    fn update_payloads_default_to_no_op() {
        let folder_patch = UpdateFolder::default();
        assert_eq!(folder_patch.name, None);
        assert_eq!(folder_patch.parent_id, None);
        assert_eq!(folder_patch.icon, None);
        assert_eq!(folder_patch.position, None);

        let video_patch = UpdateVideo::default();
        assert_eq!(video_patch.title, None);
        assert_eq!(video_patch.channel_title, None);
        assert_eq!(video_patch.thumbnail_url, None);
        assert_eq!(video_patch.local_thumb_path, None);
        assert_eq!(video_patch.duration, None);
        assert_eq!(video_patch.is_favorite, None);
        assert_eq!(video_patch.folder_id, None);
        assert_eq!(video_patch.notes, None);
    }

    #[test]
    fn domain_models_roundtrip_json() {
        let folder = Folder {
            id: 7,
            name: "Architecture".to_string(),
            parent_id: Some(1),
            icon: "layers".to_string(),
            position: 2,
            created_at: "2026-11-27 12:00:00".to_string(),
        };
        let folder_json = serde_json::to_string(&folder).unwrap();
        let decoded_folder: Folder = serde_json::from_str(&folder_json).unwrap();
        assert_eq!(decoded_folder, folder);

        let video = Video {
            id: "abc12345678".to_string(),
            url: "https://youtu.be/abc12345678".to_string(),
            title: "Rust Iced Deep Dive".to_string(),
            channel_title: "Rust Lab".to_string(),
            thumbnail_url: Some("https://i.ytimg.com/vi/abc12345678/hqdefault.jpg".to_string()),
            local_thumb_path: Some("/cache/abc12345678.jpg".to_string()),
            duration: Some("18:45".to_string()),
            is_favorite: true,
            folder_id: Some(7),
            notes: Some("Watch architecture section".to_string()),
            tags: vec!["rust".to_string(), "iced".to_string()],
            created_at: "2026-11-27 12:05:00".to_string(),
        };
        let video_json = serde_json::to_string(&video).unwrap();
        let decoded_video: Video = serde_json::from_str(&video_json).unwrap();
        assert_eq!(decoded_video, video);

        for filter in [
            VideoFilter::All,
            VideoFilter::Favorites,
            VideoFilter::Unfiled,
            VideoFilter::Folder(99),
        ] {
            let json = serde_json::to_string(&filter).unwrap();
            let decoded: VideoFilter = serde_json::from_str(&json).unwrap();
            assert_eq!(decoded, filter);
        }
    }

    #[test]
    fn normalizes_and_parses_tags() {
        assert_eq!(
            normalize_tag("  #Design Systems  ").as_deref(),
            Some("design-systems")
        );
        assert_eq!(normalize_tag("RUST").as_deref(), Some("rust"));
        assert_eq!(normalize_tag("   ###  "), None);

        assert_eq!(
            parse_tags_input("#Rust, Design Systems; rust, #iced"),
            vec!["rust", "design-systems", "iced"]
        );
    }
}
