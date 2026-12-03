pub mod ai_client;
pub mod error;
pub mod models;
pub mod stream_resolver;
pub mod thumbnail_cache;
pub mod transcript_extractor;
pub mod video_downloader;
pub mod youtube_client;
pub mod youtube_url;

pub use ai_client::AiClient;
pub use error::{CoreError, CoreResult};
pub use models::{
    normalize_tag, parse_tags_input, AiApiKey, AiProvider, Channel, ChatMessage, ChatRole, Folder,
    LibraryExport, NewAiApiKey, NewChannel, NewChatMessage, NewFolder, NewVideo, TranscriptSource,
    UpdateAiApiKey, UpdateFolder, UpdateVideo, Video, VideoFilter, VideoTranscript,
    YouTubeVideoMetadata,
};
pub use stream_resolver::resolve_stream_url;
pub use thumbnail_cache::ThumbnailCache;
pub use transcript_extractor::{
    active_subtitle_at, download_audio_for_transcription, extract_youtube_subtitles,
    parse_transcript_cues, parse_vtt_to_transcript, ExtractedSubtitles, SubtitleCue,
};
pub use video_downloader::{
    default_downloads_dir, download_video_locally, DownloadQuality, DownloadedVideo,
};
pub use youtube_client::YouTubeClient;
pub use youtube_url::{
    canonical_video_url, extract_video_id, format_iso8601_duration, is_valid_video_id,
};
