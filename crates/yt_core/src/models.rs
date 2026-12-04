use std::fmt;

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

/// Decodes common named (`&amp;`, `&quot;`, `&apos;`, `&lt;`, `&gt;`, `&nbsp;`) and
/// numeric (`&#39;`, `&#x27;`, etc.) HTML entities in a single pass without double-decoding.
pub fn decode_html_entities(input: &str) -> String {
    if !input.contains('&') {
        return input.to_string();
    }

    let mut out = String::with_capacity(input.len());
    let mut rest = input;

    while let Some(amp_idx) = rest.find('&') {
        out.push_str(&rest[..amp_idx]);
        let after_amp = &rest[amp_idx + 1..];

        // Entity token must end with ';' within a short bounded window (max 12 bytes)
        let decoded = after_amp
            .find(';')
            .filter(|&semi| semi > 0 && semi <= 12)
            .and_then(|semi| {
                let entity = &after_amp[..semi];
                decode_single_entity(entity).map(|ch| (ch, semi))
            });

        if let Some((ch, semi)) = decoded {
            out.push(ch);
            rest = &after_amp[semi + 1..];
        } else {
            out.push('&');
            rest = after_amp;
        }
    }

    out.push_str(rest);
    out
}

fn decode_single_entity(entity: &str) -> Option<char> {
    if let Some(num) = entity.strip_prefix('#') {
        let code = if let Some(hex) = num.strip_prefix('x').or_else(|| num.strip_prefix('X')) {
            if hex.is_empty() || !hex.bytes().all(|b| b.is_ascii_hexdigit()) {
                return None;
            }
            u32::from_str_radix(hex, 16).ok()?
        } else {
            if num.is_empty() || !num.bytes().all(|b| b.is_ascii_digit()) {
                return None;
            }
            num.parse::<u32>().ok()?
        };
        if code == 0 {
            return None;
        }
        return char::from_u32(code);
    }

    match entity {
        "amp" => Some('&'),
        "quot" => Some('"'),
        "apos" => Some('\''),
        "lt" => Some('<'),
        "gt" => Some('>'),
        "nbsp" => Some(' '),
        _ => None,
    }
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

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum AiProvider {
    Gemini,
    OpenAiCompatible,
}

impl AiProvider {
    pub const ALL: [Self; 2] = [Self::Gemini, Self::OpenAiCompatible];

    pub fn as_str(self) -> &'static str {
        match self {
            Self::Gemini => "gemini",
            Self::OpenAiCompatible => "openai_compatible",
        }
    }

    pub fn parse(raw: &str) -> Self {
        match raw.trim().to_ascii_lowercase().as_str() {
            "gemini" | "google" => Self::Gemini,
            _ => Self::OpenAiCompatible,
        }
    }

    pub fn default_chat_model(self) -> &'static str {
        match self {
            Self::Gemini => "gemini-2.5-flash",
            Self::OpenAiCompatible => "gpt-4o-mini",
        }
    }

    pub fn default_transcription_model(self) -> &'static str {
        match self {
            Self::Gemini => "gemini-2.5-flash",
            Self::OpenAiCompatible => "whisper-1",
        }
    }

    pub fn default_base_url(self) -> &'static str {
        match self {
            Self::Gemini => "https://generativelanguage.googleapis.com/v1beta",
            Self::OpenAiCompatible => "https://api.openai.com/v1",
        }
    }
}

impl fmt::Display for AiProvider {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let label = match self {
            Self::Gemini => "Gemini (Google AI)",
            Self::OpenAiCompatible => "OpenAI / Compatível (Groq, Ollama...)",
        };
        f.write_str(label)
    }
}

#[derive(Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct AiApiKey {
    pub id: i64,
    pub name: String,
    pub provider: AiProvider,
    pub api_key: String,
    pub model: String,
    pub transcription_model: Option<String>,
    pub base_url: Option<String>,
    pub is_default: bool,
    pub created_at: String,
}

impl fmt::Debug for AiApiKey {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("AiApiKey")
            .field("id", &self.id)
            .field("name", &self.name)
            .field("provider", &self.provider)
            .field("api_key", &"[REDACTED]")
            .field("model", &self.model)
            .field("transcription_model", &self.transcription_model)
            .field("base_url", &self.base_url)
            .field("is_default", &self.is_default)
            .field("created_at", &self.created_at)
            .finish()
    }
}

impl AiApiKey {
    pub fn masked_key(&self) -> String {
        let chars: Vec<char> = self.api_key.chars().collect();
        if chars.len() <= 8 {
            return "••••".to_string();
        }
        let prefix: String = chars[..4].iter().collect();
        let suffix: String = chars[chars.len() - 4..].iter().collect();
        format!("{prefix}••••{suffix}")
    }

    pub fn effective_base_url(&self) -> &str {
        self.base_url
            .as_deref()
            .map(str::trim)
            .filter(|url| !url.is_empty())
            .unwrap_or_else(|| self.provider.default_base_url())
    }

    pub fn effective_transcription_model(&self) -> &str {
        self.transcription_model
            .as_deref()
            .map(str::trim)
            .filter(|model| !model.is_empty())
            .unwrap_or_else(|| match self.provider {
                AiProvider::Gemini => self.model.as_str(),
                AiProvider::OpenAiCompatible => self.provider.default_transcription_model(),
            })
    }
}

#[derive(Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct NewAiApiKey {
    pub name: String,
    pub provider: AiProvider,
    pub api_key: String,
    pub model: Option<String>,
    pub transcription_model: Option<String>,
    pub base_url: Option<String>,
    pub is_default: bool,
}

impl fmt::Debug for NewAiApiKey {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("NewAiApiKey")
            .field("name", &self.name)
            .field("provider", &self.provider)
            .field("api_key", &"[REDACTED]")
            .field("model", &self.model)
            .field("transcription_model", &self.transcription_model)
            .field("base_url", &self.base_url)
            .field("is_default", &self.is_default)
            .finish()
    }
}

impl NewAiApiKey {
    pub fn new(name: impl Into<String>, provider: AiProvider, api_key: impl Into<String>) -> Self {
        Self {
            name: name.into(),
            provider,
            api_key: api_key.into(),
            model: None,
            transcription_model: None,
            base_url: None,
            is_default: false,
        }
    }
}

#[derive(Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct UpdateAiApiKey {
    pub name: String,
    pub provider: AiProvider,
    /// When `None` or empty, keeps the existing stored API key unchanged.
    pub api_key: Option<String>,
    pub model: Option<String>,
    pub transcription_model: Option<String>,
    pub base_url: Option<String>,
}

impl fmt::Debug for UpdateAiApiKey {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("UpdateAiApiKey")
            .field("name", &self.name)
            .field("provider", &self.provider)
            .field("api_key", &self.api_key.as_ref().map(|_| "[REDACTED]"))
            .field("model", &self.model)
            .field("transcription_model", &self.transcription_model)
            .field("base_url", &self.base_url)
            .finish()
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum TranscriptSource {
    YouTubeSubtitles,
    AiTranscription,
    Manual,
}

impl TranscriptSource {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::YouTubeSubtitles => "youtube_subtitles",
            Self::AiTranscription => "ai_transcription",
            Self::Manual => "manual",
        }
    }

    pub fn parse(raw: &str) -> Self {
        match raw.trim().to_ascii_lowercase().as_str() {
            "youtube_subtitles" => Self::YouTubeSubtitles,
            "ai_transcription" => Self::AiTranscription,
            _ => Self::Manual,
        }
    }

    pub fn label(self) -> &'static str {
        match self {
            Self::YouTubeSubtitles => "Legenda do YouTube",
            Self::AiTranscription => "Transcrito por IA",
            Self::Manual => "Manual",
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct VideoTranscript {
    pub video_id: String,
    pub content: String,
    pub source: TranscriptSource,
    pub language: Option<String>,
    pub updated_at: String,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum ChatRole {
    User,
    Assistant,
}

impl ChatRole {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::User => "user",
            Self::Assistant => "assistant",
        }
    }

    pub fn parse(raw: &str) -> Self {
        match raw.trim().to_ascii_lowercase().as_str() {
            "assistant" | "model" => Self::Assistant,
            _ => Self::User,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ChatMessage {
    pub id: i64,
    pub video_id: String,
    pub role: ChatRole,
    pub content: String,
    pub provider_name: Option<String>,
    pub created_at: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct NewChatMessage {
    pub video_id: String,
    pub role: ChatRole,
    pub content: String,
    pub provider_name: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct LibraryExport {
    pub app: String,
    pub schema_version: u32,
    pub exported_at_unix: u64,
    pub catalogs: Vec<Folder>,
    pub subscribed_channels: Vec<Channel>,
    pub videos: Vec<Video>,
    pub transcripts: Vec<VideoTranscript>,
    pub chat_messages: Vec<ChatMessage>,
}

impl LibraryExport {
    pub fn to_pretty_json(&self) -> Result<String, serde_json::Error> {
        serde_json::to_string_pretty(self)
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

    #[test]
    fn ai_key_masking_defaults_and_enum_parsers() {
        let short_key = AiApiKey {
            id: 1,
            name: "Short".to_string(),
            provider: AiProvider::Gemini,
            api_key: "12345678".to_string(),
            model: "gemini-2.5-pro".to_string(),
            transcription_model: None,
            base_url: Some("   ".to_string()),
            is_default: true,
            created_at: String::new(),
        };
        assert_eq!(short_key.masked_key(), "••••");
        assert_eq!(
            short_key.effective_base_url(),
            AiProvider::Gemini.default_base_url()
        );
        assert_eq!(short_key.effective_transcription_model(), "gemini-2.5-pro");

        let openai_key = AiApiKey {
            id: 2,
            name: "Groq".to_string(),
            provider: AiProvider::OpenAiCompatible,
            api_key: "gsk_abcd1234wxyz".to_string(),
            model: "llama-3.3-70b".to_string(),
            transcription_model: Some("  ".to_string()),
            base_url: Some("https://api.groq.com/openai/v1".to_string()),
            is_default: false,
            created_at: String::new(),
        };
        assert_eq!(openai_key.masked_key(), "gsk_••••wxyz");
        assert_eq!(
            openai_key.effective_base_url(),
            "https://api.groq.com/openai/v1"
        );
        assert_eq!(openai_key.effective_transcription_model(), "whisper-1");

        assert_eq!(AiProvider::parse("google"), AiProvider::Gemini);
        assert_eq!(AiProvider::parse("GEMINI"), AiProvider::Gemini);
        assert_eq!(AiProvider::parse("other"), AiProvider::OpenAiCompatible);

        assert_eq!(
            TranscriptSource::parse("youtube_subtitles"),
            TranscriptSource::YouTubeSubtitles
        );
        assert_eq!(
            TranscriptSource::parse("ai_transcription"),
            TranscriptSource::AiTranscription
        );
        assert_eq!(TranscriptSource::parse("unknown"), TranscriptSource::Manual);

        assert_eq!(ChatRole::parse("assistant"), ChatRole::Assistant);
        assert_eq!(ChatRole::parse("user"), ChatRole::User);
        assert_eq!(ChatRole::parse("anything"), ChatRole::User);

        let meta = YouTubeVideoMetadata {
            id: "dQw4w9WgXcQ".to_string(),
            url: "https://www.youtube.com/watch?v=dQw4w9WgXcQ".to_string(),
            title: "Demo".to_string(),
            channel_title: "Chan".to_string(),
            thumbnail_url: Some("https://img.example/hq.jpg".to_string()),
            duration: Some("4:20".to_string()),
        };
        let new_video = meta.into_new_video(Some(5), Some("/cache/thumb.jpg".to_string()));
        assert_eq!(new_video.folder_id, Some(5));
        assert_eq!(
            new_video.local_thumb_path.as_deref(),
            Some("/cache/thumb.jpg")
        );
        assert!(!new_video.is_favorite);
        assert!(new_video.tags.is_empty());
    }

    #[test]
    fn decodes_named_and_numeric_html_entities_without_double_decoding() {
        assert_eq!(
            decode_html_entities("Why React js isn&#39;t Talked about Anymore"),
            "Why React js isn't Talked about Anymore"
        );
        assert_eq!(
            decode_html_entities("Why &quot;React Native Is Slow&quot; Is Completely Outdated"),
            "Why \"React Native Is Slow\" Is Completely Outdated"
        );
        assert_eq!(
            decode_html_entities("Rust &amp; Iced &lt;0.14&gt; &#x27;OK&#X27;&nbsp;—&#8212;"),
            "Rust & Iced <0.14> 'OK' ——"
        );
        // Must not double-decode `&amp;quot;` into `"`
        assert_eq!(decode_html_entities("&amp;quot;"), "&quot;");
        // Malformed / unknown entities pass through intact
        assert_eq!(
            decode_html_entities("A & B &unknown; &#; &#xZZ; &#0;"),
            "A & B &unknown; &#; &#xZZ; &#0;"
        );
    }
}
