use iced::widget::text_editor;
use yt_core::{
    AiApiKey, AiProvider, Channel, ChatMessage, DownloadQuality, DownloadedVideo, Folder,
    LocaleOption, Video, VideoFilter, VideoTranscript,
};
use yt_db::Database;

use crate::state::{
    AiKeyOption, FolderOption, SearchLanguage, SearchMode, SidePanelTab, ViewMode,
    YouTubeSearchItem,
};

#[derive(Debug, Clone)]
pub enum Message {
    WindowResized(f32),
    SplashTick,
    SplashMinDurationElapsed,
    DismissSplash,
    DatabaseReady(Result<DatabaseLoaded, String>),
    LibraryReloaded(Result<LibrarySnapshot, String>),

    // Navigation & hybrid search controls
    SelectFilter(VideoFilter),
    SelectChannelFilter(Option<String>),
    SelectTagFilter(Option<String>),
    SetSearchMode(SearchMode),
    SelectSearchLanguage(SearchLanguage),
    SearchChanged(String),
    SubmitSearch,
    ClearSearch,
    SetViewMode(ViewMode),
    YouTubeSearchFinished(Result<Vec<YouTubeSearchItem>, String>),
    SelectYouTubeSaveCatalog(FolderOption),
    SaveYouTubeResult(YouTubeSearchItem),
    PreviewYouTubeResult(YouTubeSearchItem),
    SavePreviewVideoToLibrary,
    YouTubeResultSaved {
        video_id: String,
        result: Result<Video, String>,
    },
    SaveAllYouTubeResults,
    AllYouTubeResultsSaved(Result<Vec<Video>, String>),

    // Modals (Add URL & Edit Notes)
    OpenAddUrlModal,
    ModalUrlChanged(String),
    ModalCatalogSelected(FolderOption),
    ModalTagsChanged(String),
    ModalNotesAction(text_editor::Action),
    SubmitAddUrlModal,
    OpenNotesModal(String),
    NotesModalAction(text_editor::Action),
    SaveNotesModal,
    OpenAiKeysModal,
    StartEditAiKey(i64),
    CancelEditAiKey,
    AiKeyFormNameChanged(String),
    AiKeyFormProviderSelected(AiProvider),
    AiKeyFormSecretChanged(String),
    AiKeyFormModelChanged(String),
    AiKeyFormTranscriptionModelChanged(String),
    AiKeyFormBaseUrlChanged(String),
    SubmitNewAiKey,
    AiKeySaved(Result<AiApiKey, String>),
    AiKeyUpdated(Result<AiApiKey, String>),
    SetDefaultAiKey(i64),
    AiKeyDefaultUpdated(Result<AiApiKey, String>),
    DeleteAiKey(i64),
    AiKeyDeleted(Result<i64, String>),

    // Video local download modal
    OpenDownloadModal(String),
    DownloadQualitySelected(DownloadQuality),
    DownloadDirChanged(String),
    StartVideoDownload,
    VideoDownloadFinished(Result<DownloadedVideo, String>),
    OpenLocalPath(String),

    // JSON library export
    ExportLibraryJson,
    LibraryJsonExported(Result<JsonExportSummary, String>),

    // Header Settings popup & Help screen
    ToggleSettingsMenu,
    CloseSettingsMenu,
    OpenLanguageModal,
    SelectAppLocale(LocaleOption),
    ReloadLocales,
    OpenLocalesFolder,
    OpenYouTubeApiKeyModal,
    YouTubeApiKeyInputChanged(String),
    SaveYouTubeApiKey,
    ClearYouTubeApiKey,
    OpenHelpModal,

    CloseModal,

    // Catalog (Folder) CRUD
    ToggleNewFolderForm {
        parent_id: Option<i64>,
    },
    SelectNewFolderParent(FolderOption),
    NewFolderNameChanged(String),
    SubmitNewFolder,
    CancelNewFolder,
    FolderCreated(Result<Folder, String>),
    DeleteFolder(i64),
    FolderDeleted(Result<i64, String>),

    // Subscribed Channels CRUD
    ToggleNewChannelForm,
    NewChannelNameChanged(String),
    SubmitNewChannel,
    CancelNewChannel,
    ToggleSubscribeChannel(String),
    ChannelSubscribed(Result<Channel, String>),
    UnsubscribeChannel(i64),
    ChannelUnsubscribed(Result<i64, String>),

    // Video actions & embedded player
    PlayVideo(String),
    StreamResolved {
        video_id: String,
        result: Result<String, String>,
    },
    PlayerTick,
    PlayerTogglePlayPause,
    PlayerSeek(f64),
    PlayerSeekRelative(f64),
    PlayerVolumeChanged(f64),
    PlayerToggleMute,
    PlayerToggleSubtitles,
    PlayerToggleFullscreen,
    PlayerToggleNotesPanel,
    PlayerNotesAction(text_editor::Action),
    InsertTimestampNote,
    SaveVideoNotes,
    VideoNotesSaved(Result<Video, String>),
    VideoContextLoaded {
        video_id: String,
        transcript: Option<VideoTranscript>,
        chat_history: Vec<ChatMessage>,
    },
    SelectSidePanelTab(SidePanelTab),
    FetchTranscript {
        force_ai: bool,
    },
    TranscriptReady {
        video_id: String,
        result: Result<VideoTranscript, String>,
    },
    SelectActiveAiKey(AiKeyOption),
    ChatInputChanged(String),
    SendChatPrompt,
    ChatReplyReceived {
        video_id: String,
        result: Result<ChatMessage, String>,
    },
    ClearVideoChat,
    VideoChatCleared {
        video_id: String,
        result: Result<u64, String>,
    },
    ClosePlayer,
    ToggleFavorite(String),
    FavoriteToggled(Result<Video, String>),
    MoveVideoToFolder(String, FolderOption),
    VideoMoved(Result<Video, String>),
    OpenTagEditor(String),
    TagInputChanged(String),
    SubmitTags(String),
    CancelTagEditor,
    RemoveTag(String, String),
    VideoTagsUpdated(Result<Video, String>),
    CopyVideoUrl(String),
    OpenInBrowser(String),
    ExternalOpenFinished(Result<(), String>),
    DeleteVideo(String),
    VideoDeleted(Result<String, String>),
    ToggleSelectionMode,
    ToggleVideoSelection(String),
    SelectAllVisibleVideos,
    ClearVideoSelection,
    DeleteSelectedVideos,
    BulkVideosDeleted(Result<usize, String>),

    // Quick URL ingest bar
    QuickUrlChanged(String),
    SubmitQuickUrl,
    VideoIngested(Result<Video, String>),

    // Shortcuts & notifications
    FocusSearch,
    EscapePressed,
    DismissBanner,
}

#[derive(Debug, Clone)]
pub struct DatabaseLoaded {
    pub db: Database,
    pub snapshot: LibrarySnapshot,
    pub migrated_legacy: bool,
}

#[derive(Debug, Clone)]
pub struct LibrarySnapshot {
    pub folders: Vec<Folder>,
    pub videos: Vec<Video>,
    pub channels: Vec<Channel>,
    pub ai_keys: Vec<AiApiKey>,
}

#[derive(Debug, Clone)]
pub struct JsonExportSummary {
    pub path: String,
    pub videos: usize,
    pub catalogs: usize,
    pub channels: usize,
    pub transcripts: usize,
}
