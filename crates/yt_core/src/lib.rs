pub mod error;
pub mod models;
pub mod stream_resolver;
pub mod thumbnail_cache;
pub mod youtube_client;
pub mod youtube_url;

pub use error::{CoreError, CoreResult};
pub use models::{
    normalize_tag, parse_tags_input, Channel, Folder, NewChannel, NewFolder, NewVideo,
    UpdateFolder, UpdateVideo, Video, VideoFilter, YouTubeVideoMetadata,
};
pub use stream_resolver::resolve_stream_url;
pub use thumbnail_cache::ThumbnailCache;
pub use youtube_client::YouTubeClient;
pub use youtube_url::{
    canonical_video_url, extract_video_id, format_iso8601_duration, is_valid_video_id,
};
