use thiserror::Error;

pub type CoreResult<T> = Result<T, CoreError>;

#[derive(Debug, Error)]
pub enum CoreError {
    #[error("invalid YouTube URL or identifier: {0}")]
    InvalidYouTubeUrl(String),

    #[error("invalid YouTube video id: {0}")]
    InvalidVideoId(String),

    #[error("YOUTUBE_API_KEY is required for YouTube Data API search")]
    MissingApiKey,

    #[error("HTTP request failed: {0}")]
    Http(reqwest::Error),

    #[error("YouTube API returned status {status}: {message}")]
    ApiError { status: u16, message: String },

    #[error("video not found: {0}")]
    VideoNotFound(String),

    #[error("filesystem error: {0}")]
    Io(#[from] std::io::Error),

    #[error("could not resolve local data directory for thumbnail cache")]
    CacheDirUnavailable,

    #[error("yt-dlp não encontrado no PATH (instale com: sudo apt install yt-dlp)")]
    YtDlpNotFound,

    #[error("falha ao resolver stream do vídeo: {0}")]
    StreamResolutionFailed(String),

    #[error("falha na API de IA ({provider}): {message}")]
    AiError { provider: String, message: String },

    #[error("transcrição indisponível: {0}")]
    TranscriptUnavailable(String),
}

impl From<reqwest::Error> for CoreError {
    fn from(err: reqwest::Error) -> Self {
        Self::Http(err.without_url())
    }
}
