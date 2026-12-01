use iced::widget::text_editor;
use yt_core::{Channel, Folder, Video, VideoFilter};
use yt_db::Database;

use crate::state::{FolderOption, ViewMode};

#[derive(Debug, Clone)]
pub enum Message {
    DatabaseReady(Result<DatabaseLoaded, String>),
    LibraryReloaded(Result<LibrarySnapshot, String>),

    // Navigation & view controls
    SelectFilter(VideoFilter),
    SelectChannelFilter(Option<String>),
    SelectTagFilter(Option<String>),
    SearchChanged(String),
    ClearSearch,
    SetViewMode(ViewMode),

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
    PlayerToggleFullscreen,
    PlayerToggleNotesPanel,
    PlayerNotesAction(text_editor::Action),
    InsertTimestampNote,
    SaveVideoNotes,
    VideoNotesSaved(Result<Video, String>),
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
    DeleteVideo(String),
    VideoDeleted(Result<String, String>),

    // Quick URL ingest bar
    FocusQuickIngest,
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
    pub db_display_path: String,
    pub snapshot: LibrarySnapshot,
}

#[derive(Debug, Clone)]
pub struct LibrarySnapshot {
    pub folders: Vec<Folder>,
    pub videos: Vec<Video>,
    pub channels: Vec<Channel>,
}
