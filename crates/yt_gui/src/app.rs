use std::collections::HashSet;
use std::path::PathBuf;
use std::sync::Arc;
use std::time::{Duration, Instant};

use iced::widget::{column, container, image, operation, row, text_editor, Id};
use iced::{clipboard, keyboard, time, window, Element, Length, Subscription, Task, Theme};
use yt_core::{
    active_subtitle_at, canonical_video_url, decode_html_entities, default_downloads_dir,
    download_audio_for_transcription, download_video_locally,
    ensure_user_locales_dir_with_template, extract_video_id, extract_youtube_subtitles,
    load_saved_youtube_api_key, parse_tags_input, parse_transcript_cues, resolve_stream_url,
    save_youtube_api_key, user_locales_dir, AiApiKey, AiClient, AiProvider, Channel, ChatMessage,
    ChatRole, DownloadQuality, Folder, I18n, NewAiApiKey, NewChannel, NewChatMessage, NewFolder,
    SubtitleCue, ThumbnailCache, TranscriptSource, UpdateAiApiKey, Video, VideoFilter,
    VideoTranscript, YouTubeClient,
};
use yt_db::Database;

use crate::components::{header, modals, player_view, sidebar, splash, workspace, youtube_search};
use crate::message::{DatabaseLoaded, JsonExportSummary, LibrarySnapshot, Message};
use crate::player::{format_timestamp, VideoPlayer};
use crate::state::{
    active_section_title, build_channel_list, build_folder_tree, collect_tag_counts,
    folder_breadcrumb, folder_options, is_channel_subscribed, parent_folder_options,
    responsive_grid_columns, visible_videos, AiKeyOption, FolderOption, SearchLanguage, SearchMode,
    SidePanelTab, StatusBanner, ViewMode, YouTubeSearchItem,
};
use crate::theme;

const APP_DATA_DIR: &str = "vidkatalog";
const LEGACY_APP_DATA_DIR: &str = "beyond-youtube";
const DB_FILE_NAME: &str = "library.db";
const PLAYER_TICK_MS: u64 = 33;
const SPLASH_DURATION_MS: u64 = 1400;
const SPLASH_TICK_MS: u64 = 33;
const DEFAULT_WINDOW_WIDTH: f32 = 1280.0;
const YOUTUBE_SEARCH_LIMIT: u8 = 21;

pub fn search_input_id() -> Id {
    Id::new("search-input")
}

pub fn new_folder_input_id() -> Id {
    Id::new("new-folder-input")
}

pub fn new_channel_input_id() -> Id {
    Id::new("new-channel-input")
}

pub fn quick_url_input_id() -> Id {
    Id::new("quick-url-input")
}

pub fn tag_editor_input_id() -> Id {
    Id::new("tag-editor-input")
}

pub fn modal_url_input_id() -> Id {
    Id::new("modal-url-input")
}

pub fn ai_key_name_input_id() -> Id {
    Id::new("ai-key-name-input")
}

pub fn chat_input_id() -> Id {
    Id::new("chat-input")
}

struct ActivePlayback {
    video_id: String,
    preview_item: Option<YouTubeSearchItem>,
    preview_video: Option<Video>,
    player: Option<VideoPlayer>,
    frame: Option<image::Handle>,
    is_loading: bool,
    is_fullscreen: bool,
    show_notes_panel: bool,
    side_panel_tab: SidePanelTab,
    notes_content: text_editor::Content,
    notes_dirty: bool,
    transcript: Option<VideoTranscript>,
    subtitle_cues: Vec<SubtitleCue>,
    show_subtitles: bool,
    is_transcribing: bool,
    transcript_error: Option<String>,
    chat_history: Vec<ChatMessage>,
    chat_input: String,
    is_chat_loading: bool,
    chat_error: Option<String>,
    error: Option<String>,
}

enum ActiveModal {
    AddUrl {
        url_input: String,
        target_catalog_id: Option<i64>,
        tags_input: String,
        notes_content: text_editor::Content,
    },
    EditNotes {
        video_id: String,
        notes_content: text_editor::Content,
    },
    AiKeys {
        editing_key_id: Option<i64>,
        name_input: String,
        provider: AiProvider,
        secret_input: String,
        model_input: String,
        transcription_model_input: String,
        base_url_input: String,
    },
    DownloadVideo {
        video_id: String,
        quality: DownloadQuality,
        output_dir: String,
        is_downloading: bool,
        completed_path: Option<String>,
        completed_size_bytes: Option<u64>,
        error: Option<String>,
    },
    YouTubeApiKey {
        key_input: String,
    },
    Language,
    Help,
}

pub struct App {
    db: Option<Database>,
    i18n: I18n,
    has_youtube_api_key: bool,
    last_download_dir: String,
    is_exporting_json: bool,
    settings_menu_open: bool,
    folders: Vec<Folder>,
    channels: Vec<Channel>,
    ai_keys: Vec<AiApiKey>,
    selected_ai_key_id: Option<i64>,
    videos: Vec<Video>,
    active_filter: VideoFilter,
    active_channel: Option<String>,
    active_tag: Option<String>,
    search_mode: SearchMode,
    search_language: SearchLanguage,
    search_query: String,
    youtube_searching: bool,
    youtube_saving_all: bool,
    youtube_results: Vec<YouTubeSearchItem>,
    youtube_save_catalog_id: Option<i64>,
    saving_youtube_ids: HashSet<String>,
    view_mode: ViewMode,
    selection_mode: bool,
    selected_video_ids: HashSet<String>,
    show_new_folder_form: bool,
    new_folder_parent_id: Option<i64>,
    new_folder_name: String,
    show_new_channel_form: bool,
    new_channel_name: String,
    editing_tags_video_id: Option<String>,
    tag_input: String,
    quick_url_input: String,
    is_ingesting: bool,
    active_playback: Option<ActivePlayback>,
    active_modal: Option<ActiveModal>,
    banner: Option<StatusBanner>,
    window_width: f32,
    show_splash: bool,
    splash_started_at: Instant,
    splash_progress: f32,
    splash_timer_done: bool,
    db_initialized: bool,
}

impl App {
    pub fn boot() -> (Self, Task<Message>) {
        let has_youtube_api_key = YouTubeClient::from_env().has_api_key();
        let i18n = I18n::load();
        let last_download_dir = default_downloads_dir().to_string_lossy().into_owned();
        let app = Self {
            db: None,
            i18n,
            has_youtube_api_key,
            last_download_dir,
            is_exporting_json: false,
            settings_menu_open: false,
            folders: Vec::new(),
            channels: Vec::new(),
            ai_keys: Vec::new(),
            selected_ai_key_id: None,
            videos: Vec::new(),
            active_filter: VideoFilter::All,
            active_channel: None,
            active_tag: None,
            search_mode: SearchMode::Local,
            search_language: SearchLanguage::All,
            search_query: String::new(),
            youtube_searching: false,
            youtube_saving_all: false,
            youtube_results: Vec::new(),
            youtube_save_catalog_id: None,
            saving_youtube_ids: HashSet::new(),
            view_mode: ViewMode::Grid,
            selection_mode: false,
            selected_video_ids: HashSet::new(),
            show_new_folder_form: false,
            new_folder_parent_id: None,
            new_folder_name: String::new(),
            show_new_channel_form: false,
            new_channel_name: String::new(),
            editing_tags_video_id: None,
            tag_input: String::new(),
            quick_url_input: String::new(),
            is_ingesting: false,
            active_playback: None,
            active_modal: None,
            banner: None,
            window_width: DEFAULT_WINDOW_WIDTH,
            show_splash: true,
            splash_started_at: Instant::now(),
            splash_progress: 0.08,
            splash_timer_done: false,
            db_initialized: false,
        };

        (
            app,
            Task::batch([
                Task::perform(initialize_database(), Message::DatabaseReady),
                Task::perform(
                    async {
                        tokio::time::sleep(Duration::from_millis(SPLASH_DURATION_MS)).await;
                    },
                    |_| Message::SplashMinDurationElapsed,
                ),
            ]),
        )
    }

    pub fn title(&self) -> String {
        if let Some(playback) = &self.active_playback {
            if let Some(video) = self
                .videos
                .iter()
                .find(|v| v.id == playback.video_id)
                .or(playback.preview_video.as_ref())
            {
                return format!("VidKatalog — ▶ {}", decode_html_entities(&video.title));
            }
        }
        if self.search_mode == SearchMode::YouTube {
            return format!("VidKatalog — {}", self.i18n.t("search.title"));
        }
        let section = active_section_title(
            &self.folders,
            self.active_filter,
            self.active_channel.as_deref(),
        );
        format!("VidKatalog — {section}")
    }

    pub fn theme(&self) -> Theme {
        theme::app_theme()
    }

    pub fn subscription(&self) -> Subscription<Message> {
        let keys = keyboard::listen().filter_map(|event| match event {
            keyboard::Event::KeyPressed {
                key: keyboard::Key::Character(ref ch),
                modifiers,
                ..
            } if modifiers.command() => match ch.as_str() {
                "f" | "F" => Some(Message::FocusSearch),
                "n" | "N" => Some(Message::OpenAddUrlModal),
                _ => None,
            },
            keyboard::Event::KeyPressed {
                key: keyboard::Key::Named(keyboard::key::Named::Escape),
                ..
            } => Some(Message::EscapePressed),
            _ => None,
        });

        let has_active_player = self
            .active_playback
            .as_ref()
            .and_then(|playback| playback.player.as_ref())
            .is_some();

        let resize = window::resize_events().map(|(_id, size)| Message::WindowResized(size.width));

        let mut subs = vec![keys, resize];
        if self.show_splash {
            subs.push(
                time::every(Duration::from_millis(SPLASH_TICK_MS)).map(|_| Message::SplashTick),
            );
        }
        if has_active_player {
            subs.push(
                time::every(Duration::from_millis(PLAYER_TICK_MS)).map(|_| Message::PlayerTick),
            );
        }
        Subscription::batch(subs)
    }

    pub fn update(&mut self, message: Message) -> Task<Message> {
        match message {
            Message::WindowResized(width) => {
                if width.is_finite() && width > 0.0 {
                    self.window_width = width;
                }
                Task::none()
            }
            Message::SplashTick => {
                if self.show_splash {
                    let elapsed = self.splash_started_at.elapsed().as_secs_f32()
                        / (SPLASH_DURATION_MS as f32 / 1000.0);
                    self.splash_progress = elapsed.clamp(0.08, 1.0);
                }
                Task::none()
            }
            Message::SplashMinDurationElapsed => {
                self.splash_timer_done = true;
                self.splash_progress = 1.0;
                if self.db_initialized {
                    self.show_splash = false;
                }
                Task::none()
            }
            Message::DismissSplash => {
                if self.db_initialized {
                    self.show_splash = false;
                }
                Task::none()
            }
            Message::DatabaseReady(Ok(loaded)) => {
                self.db = Some(loaded.db);
                self.db_initialized = true;
                self.folders = loaded.snapshot.folders;
                self.videos = loaded.snapshot.videos;
                self.channels = loaded.snapshot.channels;
                self.ai_keys = loaded.snapshot.ai_keys;
                if loaded.migrated_legacy {
                    self.has_youtube_api_key = YouTubeClient::from_env().has_api_key();
                    self.i18n = I18n::load();
                }
                self.sync_selected_ai_key();
                if self.splash_timer_done {
                    self.show_splash = false;
                }
                Task::none()
            }
            Message::DatabaseReady(Err(err)) => {
                self.db_initialized = true;
                self.set_error(format!("Falha ao inicializar SQLite: {err}"));
                if self.splash_timer_done {
                    self.show_splash = false;
                }
                Task::none()
            }
            Message::LibraryReloaded(Ok(snapshot)) => {
                self.folders = snapshot.folders;
                self.videos = snapshot.videos;
                self.selected_video_ids
                    .retain(|id| self.videos.iter().any(|v| &v.id == id));
                self.channels = snapshot.channels;
                self.ai_keys = snapshot.ai_keys;
                self.sync_selected_ai_key();
                if let VideoFilter::Folder(id) = self.active_filter {
                    if !self.folders.iter().any(|folder| folder.id == id) {
                        self.active_filter = VideoFilter::All;
                    }
                }
                if let Some(save_id) = self.youtube_save_catalog_id {
                    if !self.folders.iter().any(|folder| folder.id == save_id) {
                        self.youtube_save_catalog_id = None;
                    }
                }
                if let Some(active_tag) = self.active_tag.as_deref() {
                    if !self
                        .videos
                        .iter()
                        .any(|video| video.tags.iter().any(|tag| tag == active_tag))
                    {
                        self.active_tag = None;
                    }
                }
                Task::none()
            }
            Message::LibraryReloaded(Err(err)) => {
                self.set_error(format!("Falha ao recarregar biblioteca: {err}"));
                Task::none()
            }

            // Navigation & Hybrid Search
            Message::SelectFilter(filter) => {
                let exit_fs = self.close_playback_and_exit_fullscreen();
                self.search_mode = SearchMode::Local;
                self.active_filter = filter;
                self.active_channel = None;
                if let VideoFilter::Folder(id) = filter {
                    self.youtube_save_catalog_id = Some(id);
                }
                exit_fs
            }
            Message::SelectChannelFilter(channel) => {
                let exit_fs = self.close_playback_and_exit_fullscreen();
                self.search_mode = SearchMode::Local;
                self.active_channel = channel;
                exit_fs
            }
            Message::SelectTagFilter(tag) => {
                let exit_fs = self.close_playback_and_exit_fullscreen();
                self.search_mode = SearchMode::Local;
                self.active_tag = tag;
                exit_fs
            }
            Message::SetSearchMode(mode) => {
                let exit_fs = self.close_playback_and_exit_fullscreen();
                self.search_mode = mode;
                if mode == SearchMode::YouTube {
                    if let VideoFilter::Folder(id) = self.active_filter {
                        self.youtube_save_catalog_id = Some(id);
                    }
                    return Task::batch([exit_fs, operation::focus(search_input_id())]);
                }
                exit_fs
            }
            Message::SelectSearchLanguage(language) => {
                self.search_language = language;
                if self.search_mode == SearchMode::YouTube
                    && !self.youtube_searching
                    && !self.search_query.trim().is_empty()
                {
                    let query = self.search_query.trim().to_string();
                    self.youtube_searching = true;
                    self.banner = None;
                    return Task::perform(
                        search_youtube_with_thumbs(query, self.search_language),
                        Message::YouTubeSearchFinished,
                    );
                }
                Task::none()
            }
            Message::SearchChanged(query) => {
                self.search_query = query;
                Task::none()
            }
            Message::SubmitSearch => {
                if self.search_mode != SearchMode::YouTube || self.youtube_searching {
                    return Task::none();
                }
                let query = self.search_query.trim().to_string();
                if query.is_empty() {
                    return Task::none();
                }
                self.youtube_searching = true;
                self.banner = None;
                Task::perform(
                    search_youtube_with_thumbs(query, self.search_language),
                    Message::YouTubeSearchFinished,
                )
            }
            Message::YouTubeSearchFinished(Ok(items)) => {
                self.youtube_searching = false;
                self.youtube_results = items;
                Task::none()
            }
            Message::YouTubeSearchFinished(Err(err)) => {
                self.youtube_searching = false;
                self.set_error(format!("Erro na busca do YouTube: {err}"));
                Task::none()
            }
            Message::SelectYouTubeSaveCatalog(option) => {
                self.youtube_save_catalog_id = option.id;
                Task::none()
            }
            Message::SaveYouTubeResult(item) => {
                let Some(db) = self.db.clone() else {
                    self.set_error("Banco de dados ainda não conectado.");
                    return Task::none();
                };
                let video_id = item.metadata.id.clone();
                if self.saving_youtube_ids.contains(&video_id) {
                    return Task::none();
                }
                self.saving_youtube_ids.insert(video_id.clone());
                let target_catalog = self.youtube_save_catalog_id;

                Task::perform(
                    async move {
                        let result = save_search_result(db, item, target_catalog).await;
                        (video_id, result)
                    },
                    |(video_id, result)| Message::YouTubeResultSaved { video_id, result },
                )
            }
            Message::PreviewYouTubeResult(item) => {
                let video_id = item.metadata.id.clone();
                if self.videos.iter().any(|v| v.id == video_id) {
                    return self.update(Message::PlayVideo(video_id));
                }

                let url = item.metadata.url.clone();
                let preview_video = Video {
                    id: video_id.clone(),
                    url: url.clone(),
                    title: item.metadata.title.clone(),
                    channel_title: item.metadata.channel_title.clone(),
                    thumbnail_url: item.metadata.thumbnail_url.clone(),
                    local_thumb_path: item.cached_thumb_path.clone(),
                    duration: item.metadata.duration.clone(),
                    is_favorite: false,
                    folder_id: None,
                    notes: None,
                    tags: Vec::new(),
                    created_at: String::new(),
                };

                self.editing_tags_video_id = None;
                self.tag_input.clear();
                self.active_playback = Some(ActivePlayback {
                    video_id: video_id.clone(),
                    preview_item: Some(item),
                    preview_video: Some(preview_video),
                    player: None,
                    frame: None,
                    is_loading: true,
                    is_fullscreen: false,
                    show_notes_panel: false,
                    side_panel_tab: SidePanelTab::Notes,
                    notes_content: text_editor::Content::new(),
                    notes_dirty: false,
                    transcript: None,
                    subtitle_cues: Vec::new(),
                    show_subtitles: false,
                    is_transcribing: false,
                    transcript_error: None,
                    chat_history: Vec::new(),
                    chat_input: String::new(),
                    is_chat_loading: false,
                    chat_error: None,
                    error: None,
                });

                Task::perform(
                    async move {
                        let result = resolve_stream_url(&url)
                            .await
                            .map_err(|err| err.to_string());
                        (video_id, result)
                    },
                    |(video_id, result)| Message::StreamResolved { video_id, result },
                )
            }
            Message::SavePreviewVideoToLibrary => {
                let Some(item) = self
                    .active_playback
                    .as_ref()
                    .and_then(|playback| playback.preview_item.clone())
                else {
                    return Task::none();
                };
                self.update(Message::SaveYouTubeResult(item))
            }
            Message::YouTubeResultSaved { video_id, result } => {
                self.saving_youtube_ids.remove(&video_id);
                match result {
                    Ok(video) => {
                        let title = video.title.clone();
                        if let Some(playback) = self.active_playback.as_mut() {
                            if playback.video_id == video.id {
                                playback.preview_item = None;
                                playback.preview_video = None;
                            }
                        }
                        self.videos.insert(0, video);
                        self.set_info(format!("Vídeo \"{title}\" salvo no catálogo."));
                    }
                    Err(err) => {
                        self.set_error(format!("Falha ao salvar vídeo: {err}"));
                    }
                }
                Task::none()
            }
            Message::SaveAllYouTubeResults => {
                if self.youtube_saving_all {
                    return Task::none();
                }
                let Some(db) = self.db.clone() else {
                    self.set_error("Banco de dados ainda não conectado.");
                    return Task::none();
                };

                let existing_ids: HashSet<&str> =
                    self.videos.iter().map(|video| video.id.as_str()).collect();
                let to_save: Vec<YouTubeSearchItem> = self
                    .youtube_results
                    .iter()
                    .filter(|item| !existing_ids.contains(item.metadata.id.as_str()))
                    .cloned()
                    .collect();

                if to_save.is_empty() {
                    self.set_info("Todos os vídeos desta busca já estão salvos.");
                    return Task::none();
                }

                self.youtube_saving_all = true;
                self.banner = None;
                let target_catalog = self.youtube_save_catalog_id;

                Task::perform(
                    save_all_search_results(db, to_save, target_catalog),
                    Message::AllYouTubeResultsSaved,
                )
            }
            Message::AllYouTubeResultsSaved(Ok(saved_videos)) => {
                self.youtube_saving_all = false;
                let count = saved_videos.len();
                for video in saved_videos.into_iter().rev() {
                    if !self.videos.iter().any(|existing| existing.id == video.id) {
                        self.videos.insert(0, video);
                    }
                }
                let target_name = self
                    .youtube_save_catalog_id
                    .and_then(|id| self.folders.iter().find(|f| f.id == id))
                    .map(|f| f.name.as_str())
                    .unwrap_or("Sem Catálogo");
                self.set_info(format!(
                    "{count} {} salvos em \"{target_name}\".",
                    if count == 1 { "vídeo" } else { "vídeos" }
                ));
                Task::none()
            }
            Message::AllYouTubeResultsSaved(Err(err)) => {
                self.youtube_saving_all = false;
                self.set_error(format!("Erro ao salvar busca no catálogo: {err}"));
                self.reload_library_task()
            }
            Message::ClearSearch => {
                self.search_query.clear();
                if self.search_mode == SearchMode::YouTube {
                    self.youtube_results.clear();
                }
                Task::none()
            }
            Message::SetViewMode(mode) => {
                self.view_mode = mode;
                Task::none()
            }

            // Modals (Add URL, Edit Notes, AI Keys)
            Message::OpenAddUrlModal => {
                let default_catalog = match (self.active_channel.as_ref(), self.active_filter) {
                    (None, VideoFilter::Folder(id)) => Some(id),
                    _ => self.youtube_save_catalog_id,
                };
                self.active_modal = Some(ActiveModal::AddUrl {
                    url_input: String::new(),
                    target_catalog_id: default_catalog,
                    tags_input: String::new(),
                    notes_content: text_editor::Content::new(),
                });
                operation::focus(modal_url_input_id())
            }
            Message::ModalUrlChanged(url) => {
                if let Some(ActiveModal::AddUrl { url_input, .. }) = &mut self.active_modal {
                    *url_input = url;
                }
                Task::none()
            }
            Message::ModalCatalogSelected(option) => {
                if let Some(ActiveModal::AddUrl {
                    target_catalog_id, ..
                }) = &mut self.active_modal
                {
                    *target_catalog_id = option.id;
                }
                Task::none()
            }
            Message::ModalTagsChanged(tags) => {
                if let Some(ActiveModal::AddUrl { tags_input, .. }) = &mut self.active_modal {
                    *tags_input = tags;
                }
                Task::none()
            }
            Message::ModalNotesAction(action) => {
                if let Some(ActiveModal::AddUrl { notes_content, .. }) = &mut self.active_modal {
                    notes_content.perform(action);
                }
                Task::none()
            }
            Message::SubmitAddUrlModal => {
                if self.is_ingesting {
                    return Task::none();
                }
                let Some(db) = self.db.clone() else {
                    self.set_error("Banco de dados ainda não conectado.");
                    return Task::none();
                };

                let Some(ActiveModal::AddUrl {
                    url_input,
                    target_catalog_id,
                    tags_input,
                    notes_content,
                }) = self.active_modal.take()
                else {
                    return Task::none();
                };

                let raw_url = url_input.trim().to_string();
                if raw_url.is_empty() {
                    self.active_modal = Some(ActiveModal::AddUrl {
                        url_input,
                        target_catalog_id,
                        tags_input,
                        notes_content,
                    });
                    return Task::none();
                }

                let tags = parse_tags_input(&tags_input);
                let raw_notes = notes_content.text();
                let notes = if raw_notes.trim().is_empty() {
                    None
                } else {
                    Some(raw_notes)
                };

                self.is_ingesting = true;
                self.banner = None;

                Task::perform(
                    ingest_video_url(db, raw_url, target_catalog_id, tags, notes),
                    Message::VideoIngested,
                )
            }
            Message::OpenNotesModal(video_id) => {
                if let Some(video) = self.videos.iter().find(|v| v.id == video_id) {
                    let initial = video.notes.as_deref().unwrap_or_default();
                    self.active_modal = Some(ActiveModal::EditNotes {
                        video_id,
                        notes_content: text_editor::Content::with_text(initial),
                    });
                }
                Task::none()
            }
            Message::NotesModalAction(action) => {
                if let Some(ActiveModal::EditNotes { notes_content, .. }) = &mut self.active_modal {
                    notes_content.perform(action);
                }
                Task::none()
            }
            Message::SaveNotesModal => {
                let Some(ActiveModal::EditNotes {
                    video_id,
                    notes_content,
                }) = self.active_modal.take()
                else {
                    return Task::none();
                };

                let raw = notes_content.text();
                let normalized = if raw.trim().is_empty() {
                    None
                } else {
                    Some(raw)
                };

                if let Some(video) = self.videos.iter_mut().find(|v| v.id == video_id) {
                    video.notes = normalized.clone();
                }
                if let Some(playback) = self.active_playback.as_mut() {
                    if playback.video_id == video_id {
                        playback.notes_content =
                            text_editor::Content::with_text(normalized.as_deref().unwrap_or(""));
                        playback.notes_dirty = false;
                    }
                }

                let Some(db) = self.db.clone() else {
                    return Task::none();
                };
                self.set_info("Anotações salvas na base pelo ID do vídeo.");
                Task::perform(
                    async move {
                        db.videos()
                            .update_notes(&video_id, normalized)
                            .await
                            .map_err(|e| e.to_string())
                    },
                    Message::VideoNotesSaved,
                )
            }
            Message::OpenAiKeysModal => {
                self.settings_menu_open = false;
                self.active_modal = Some(ActiveModal::AiKeys {
                    editing_key_id: None,
                    name_input: String::new(),
                    provider: AiProvider::Gemini,
                    secret_input: String::new(),
                    model_input: AiProvider::Gemini.default_chat_model().to_string(),
                    transcription_model_input: AiProvider::Gemini
                        .default_transcription_model()
                        .to_string(),
                    base_url_input: String::new(),
                });
                operation::focus(ai_key_name_input_id())
            }
            Message::StartEditAiKey(id) => {
                let Some(key) = self.ai_keys.iter().find(|k| k.id == id).cloned() else {
                    return Task::none();
                };
                self.active_modal = Some(ActiveModal::AiKeys {
                    editing_key_id: Some(key.id),
                    name_input: key.name,
                    provider: key.provider,
                    secret_input: String::new(),
                    model_input: key.model,
                    transcription_model_input: key.transcription_model.unwrap_or_default(),
                    base_url_input: key.base_url.unwrap_or_default(),
                });
                operation::focus(ai_key_name_input_id())
            }
            Message::CancelEditAiKey => {
                self.active_modal = Some(ActiveModal::AiKeys {
                    editing_key_id: None,
                    name_input: String::new(),
                    provider: AiProvider::Gemini,
                    secret_input: String::new(),
                    model_input: AiProvider::Gemini.default_chat_model().to_string(),
                    transcription_model_input: AiProvider::Gemini
                        .default_transcription_model()
                        .to_string(),
                    base_url_input: String::new(),
                });
                Task::none()
            }
            Message::AiKeyFormNameChanged(value) => {
                if let Some(ActiveModal::AiKeys { name_input, .. }) = &mut self.active_modal {
                    *name_input = value;
                }
                Task::none()
            }
            Message::AiKeyFormProviderSelected(new_provider) => {
                if let Some(ActiveModal::AiKeys {
                    provider,
                    model_input,
                    transcription_model_input,
                    ..
                }) = &mut self.active_modal
                {
                    *provider = new_provider;
                    *model_input = new_provider.default_chat_model().to_string();
                    *transcription_model_input =
                        new_provider.default_transcription_model().to_string();
                }
                Task::none()
            }
            Message::AiKeyFormSecretChanged(value) => {
                if let Some(ActiveModal::AiKeys { secret_input, .. }) = &mut self.active_modal {
                    *secret_input = value;
                }
                Task::none()
            }
            Message::AiKeyFormModelChanged(value) => {
                if let Some(ActiveModal::AiKeys { model_input, .. }) = &mut self.active_modal {
                    *model_input = value;
                }
                Task::none()
            }
            Message::AiKeyFormTranscriptionModelChanged(value) => {
                if let Some(ActiveModal::AiKeys {
                    transcription_model_input,
                    ..
                }) = &mut self.active_modal
                {
                    *transcription_model_input = value;
                }
                Task::none()
            }
            Message::AiKeyFormBaseUrlChanged(value) => {
                if let Some(ActiveModal::AiKeys { base_url_input, .. }) = &mut self.active_modal {
                    *base_url_input = value;
                }
                Task::none()
            }
            Message::SubmitNewAiKey => {
                let Some(db) = self.db.clone() else {
                    self.set_error("Banco de dados ainda não conectado.");
                    return Task::none();
                };

                let Some(ActiveModal::AiKeys {
                    editing_key_id,
                    name_input,
                    provider,
                    secret_input,
                    model_input,
                    transcription_model_input,
                    base_url_input,
                }) = &mut self.active_modal
                else {
                    return Task::none();
                };

                let name = name_input.trim().to_string();
                let secret = secret_input.trim().to_string();
                let current_provider = *provider;
                let model = Some(model_input.trim().to_string()).filter(|v| !v.is_empty());
                let transcription_model =
                    Some(transcription_model_input.trim().to_string()).filter(|v| !v.is_empty());
                let base_url = Some(base_url_input.trim().to_string()).filter(|v| !v.is_empty());

                if let Some(edit_id) = *editing_key_id {
                    if name.is_empty() {
                        return Task::none();
                    }

                    let payload = UpdateAiApiKey {
                        name,
                        provider: current_provider,
                        api_key: if secret.is_empty() {
                            None
                        } else {
                            Some(secret)
                        },
                        model,
                        transcription_model,
                        base_url,
                    };

                    *editing_key_id = None;
                    name_input.clear();
                    *provider = AiProvider::Gemini;
                    secret_input.clear();
                    *model_input = AiProvider::Gemini.default_chat_model().to_string();
                    *transcription_model_input =
                        AiProvider::Gemini.default_transcription_model().to_string();
                    base_url_input.clear();

                    return Task::perform(
                        async move {
                            db.ai_keys()
                                .update(edit_id, payload)
                                .await
                                .map_err(|e| e.to_string())
                        },
                        Message::AiKeyUpdated,
                    );
                }

                if name.is_empty() || secret.is_empty() {
                    return Task::none();
                }

                let mut input = NewAiApiKey::new(name, current_provider, secret);
                input.model = model;
                input.transcription_model = transcription_model;
                input.base_url = base_url;

                name_input.clear();
                secret_input.clear();
                base_url_input.clear();

                Task::perform(
                    async move { db.ai_keys().create(input).await.map_err(|e| e.to_string()) },
                    Message::AiKeySaved,
                )
            }
            Message::AiKeySaved(Ok(saved)) => {
                let name = saved.name.clone();
                if saved.is_default || self.selected_ai_key_id.is_none() {
                    self.selected_ai_key_id = Some(saved.id);
                }
                self.ai_keys.push(saved);
                self.set_info(format!("Chave de IA \"{name}\" registrada com sucesso."));
                self.reload_library_task()
            }
            Message::AiKeySaved(Err(err)) => {
                self.set_error(format!("Erro ao salvar chave de IA: {err}"));
                Task::none()
            }
            Message::AiKeyUpdated(Ok(updated)) => {
                let name = updated.name.clone();
                if let Some(existing) = self.ai_keys.iter_mut().find(|k| k.id == updated.id) {
                    *existing = updated;
                }
                self.set_info(format!("Chave de IA \"{name}\" atualizada com sucesso."));
                self.reload_library_task()
            }
            Message::AiKeyUpdated(Err(err)) => {
                self.set_error(format!("Erro ao atualizar chave de IA: {err}"));
                Task::none()
            }
            Message::SetDefaultAiKey(id) => {
                let Some(db) = self.db.clone() else {
                    return Task::none();
                };
                self.selected_ai_key_id = Some(id);
                Task::perform(
                    async move {
                        db.ai_keys()
                            .set_default(id)
                            .await
                            .map_err(|e| e.to_string())
                    },
                    Message::AiKeyDefaultUpdated,
                )
            }
            Message::AiKeyDefaultUpdated(Ok(updated)) => {
                self.selected_ai_key_id = Some(updated.id);
                self.set_info(format!("Chave padrão definida: \"{}\".", updated.name));
                self.reload_library_task()
            }
            Message::AiKeyDefaultUpdated(Err(err)) => {
                self.set_error(format!("Erro ao alterar chave padrão: {err}"));
                Task::none()
            }
            Message::DeleteAiKey(id) => {
                let Some(db) = self.db.clone() else {
                    return Task::none();
                };
                if let Some(ActiveModal::AiKeys { editing_key_id, .. }) = &mut self.active_modal {
                    if *editing_key_id == Some(id) {
                        *editing_key_id = None;
                    }
                }
                self.ai_keys.retain(|key| key.id != id);
                self.sync_selected_ai_key();
                Task::perform(
                    async move {
                        db.ai_keys()
                            .delete(id)
                            .await
                            .map(|_| id)
                            .map_err(|e| e.to_string())
                    },
                    Message::AiKeyDeleted,
                )
            }
            Message::AiKeyDeleted(Ok(_)) => {
                self.set_info("Chave de IA removida.");
                self.reload_library_task()
            }
            Message::AiKeyDeleted(Err(err)) => {
                self.set_error(format!("Erro ao remover chave de IA: {err}"));
                self.reload_library_task()
            }
            Message::OpenDownloadModal(video_id) => {
                if self.videos.iter().any(|v| v.id == video_id) {
                    self.active_modal = Some(ActiveModal::DownloadVideo {
                        video_id,
                        quality: DownloadQuality::Medium,
                        output_dir: self.last_download_dir.clone(),
                        is_downloading: false,
                        completed_path: None,
                        completed_size_bytes: None,
                        error: None,
                    });
                }
                Task::none()
            }
            Message::DownloadQualitySelected(selected) => {
                if let Some(ActiveModal::DownloadVideo { quality, .. }) = &mut self.active_modal {
                    *quality = selected;
                }
                Task::none()
            }
            Message::DownloadDirChanged(dir) => {
                self.last_download_dir = dir.clone();
                if let Some(ActiveModal::DownloadVideo { output_dir, .. }) = &mut self.active_modal
                {
                    *output_dir = dir;
                }
                Task::none()
            }
            Message::StartVideoDownload => {
                let Some(ActiveModal::DownloadVideo {
                    video_id,
                    quality,
                    output_dir,
                    is_downloading,
                    completed_path,
                    completed_size_bytes,
                    error,
                }) = &mut self.active_modal
                else {
                    return Task::none();
                };
                if *is_downloading {
                    return Task::none();
                }

                let target_id = video_id.clone();
                let target_quality = *quality;
                let target_dir = PathBuf::from(output_dir.trim());
                let Some(video) = self.videos.iter().find(|v| v.id == target_id) else {
                    return Task::none();
                };
                let video_url = video.url.clone();

                *is_downloading = true;
                *completed_path = None;
                *completed_size_bytes = None;
                *error = None;

                Task::perform(
                    async move {
                        download_video_locally(&video_url, &target_id, target_quality, &target_dir)
                            .await
                            .map_err(|e| e.to_string())
                    },
                    Message::VideoDownloadFinished,
                )
            }
            Message::VideoDownloadFinished(Ok(downloaded)) => {
                let path_str = downloaded.path.to_string_lossy().into_owned();
                let quality_label = downloaded.quality.label();
                if let Some(ActiveModal::DownloadVideo {
                    video_id,
                    is_downloading,
                    completed_path,
                    completed_size_bytes,
                    error,
                    ..
                }) = &mut self.active_modal
                {
                    if *video_id == downloaded.video_id {
                        *is_downloading = false;
                        *completed_path = Some(path_str.clone());
                        *completed_size_bytes = Some(downloaded.size_bytes);
                        *error = None;
                    }
                }
                self.set_info(format!("Vídeo baixado ({quality_label}) em: {path_str}"));
                Task::none()
            }
            Message::VideoDownloadFinished(Err(err)) => {
                if let Some(ActiveModal::DownloadVideo {
                    is_downloading,
                    error,
                    ..
                }) = &mut self.active_modal
                {
                    *is_downloading = false;
                    *error = Some(err.clone());
                }
                self.set_error(format!("Erro no download do vídeo: {err}"));
                Task::none()
            }
            Message::OpenLocalPath(path) => match validate_local_open_path(&path) {
                Ok(safe_path) => Task::perform(
                    async move {
                        tokio::task::spawn_blocking(move || open::that_detached(&safe_path))
                            .await
                            .map_err(|err| err.to_string())?
                            .map_err(|err| err.to_string())
                    },
                    Message::ExternalOpenFinished,
                ),
                Err(err) => {
                    self.set_error(format!("Caminho local bloqueado por segurança: {err}"));
                    Task::none()
                }
            },
            Message::ExportLibraryJson => {
                self.settings_menu_open = false;
                if self.is_exporting_json {
                    return Task::none();
                }
                let Some(db) = self.db.clone() else {
                    self.set_error("Banco de dados ainda não conectado.");
                    return Task::none();
                };
                self.is_exporting_json = true;
                Task::perform(
                    export_library_to_json_file(db),
                    Message::LibraryJsonExported,
                )
            }
            Message::LibraryJsonExported(Ok(summary)) => {
                self.is_exporting_json = false;
                self.set_info(format!(
                    "JSON exportado em {} ({} vídeos, {} catálogos, {} canais, {} transcrições).",
                    summary.path,
                    summary.videos,
                    summary.catalogs,
                    summary.channels,
                    summary.transcripts
                ));
                Task::none()
            }
            Message::LibraryJsonExported(Err(err)) => {
                self.is_exporting_json = false;
                self.set_error(format!("Falha ao exportar JSON: {err}"));
                Task::none()
            }
            Message::ToggleSettingsMenu => {
                self.settings_menu_open = !self.settings_menu_open;
                Task::none()
            }
            Message::CloseSettingsMenu => {
                self.settings_menu_open = false;
                Task::none()
            }
            Message::OpenLanguageModal => {
                self.settings_menu_open = false;
                self.active_modal = Some(ActiveModal::Language);
                Task::none()
            }
            Message::SelectAppLocale(option) => {
                if self.i18n.set_locale(&option.code) {
                    self.set_info(format!("Idioma alterado para {}.", option.label));
                }
                Task::none()
            }
            Message::ReloadLocales => {
                let current = self.i18n.active_code().to_string();
                self.i18n = I18n::load();
                let _ = self.i18n.set_locale(&current);
                let count = self.i18n.available_locales().len();
                self.set_info(format!("{count} idiomas carregados."));
                Task::none()
            }
            Message::OpenLocalesFolder => {
                let dir_result = ensure_user_locales_dir_with_template();
                match dir_result {
                    Ok(dir) => {
                        let path_str = dir.to_string_lossy().into_owned();
                        self.update(Message::OpenLocalPath(path_str))
                    }
                    Err(err) => {
                        self.set_error(format!("Erro ao criar pasta de idiomas: {err}"));
                        Task::none()
                    }
                }
            }
            Message::OpenYouTubeApiKeyModal => {
                self.settings_menu_open = false;
                self.active_modal = Some(ActiveModal::YouTubeApiKey {
                    key_input: load_saved_youtube_api_key().unwrap_or_default(),
                });
                Task::none()
            }
            Message::YouTubeApiKeyInputChanged(value) => {
                if let Some(ActiveModal::YouTubeApiKey { key_input }) = &mut self.active_modal {
                    *key_input = value;
                }
                Task::none()
            }
            Message::SaveYouTubeApiKey => {
                let Some(ActiveModal::YouTubeApiKey { key_input }) = self.active_modal.take()
                else {
                    return Task::none();
                };
                match save_youtube_api_key(Some(&key_input)) {
                    Ok(()) => {
                        self.has_youtube_api_key = YouTubeClient::from_env().has_api_key();
                        self.set_info("Chave API do YouTube salva com sucesso.");
                    }
                    Err(err) => {
                        self.set_error(format!("Erro ao salvar chave API do YouTube: {err}"));
                    }
                }
                Task::none()
            }
            Message::ClearYouTubeApiKey => {
                self.active_modal = None;
                match save_youtube_api_key(None) {
                    Ok(()) => {
                        self.has_youtube_api_key = YouTubeClient::from_env().has_api_key();
                        self.set_info(
                            "Chave API do YouTube removida (busca continuará via yt-dlp).",
                        );
                    }
                    Err(err) => {
                        self.set_error(format!("Erro ao remover chave API do YouTube: {err}"));
                    }
                }
                Task::none()
            }
            Message::OpenHelpModal => {
                self.settings_menu_open = false;
                self.active_modal = Some(ActiveModal::Help);
                Task::none()
            }
            Message::CloseModal => {
                self.active_modal = None;
                Task::none()
            }

            // Catalog (Folder) CRUD
            Message::ToggleNewFolderForm { parent_id } => {
                let opening_same =
                    self.show_new_folder_form && self.new_folder_parent_id == parent_id;
                if opening_same {
                    self.show_new_folder_form = false;
                    self.new_folder_name.clear();
                    Task::none()
                } else {
                    self.show_new_folder_form = true;
                    self.new_folder_parent_id = parent_id;
                    self.new_folder_name.clear();
                    operation::focus(new_folder_input_id())
                }
            }
            Message::SelectNewFolderParent(option) => {
                self.new_folder_parent_id = option.id;
                Task::none()
            }
            Message::NewFolderNameChanged(name) => {
                self.new_folder_name = name;
                Task::none()
            }
            Message::CancelNewFolder => {
                self.show_new_folder_form = false;
                self.new_folder_parent_id = None;
                self.new_folder_name.clear();
                Task::none()
            }
            Message::SubmitNewFolder => {
                let name = self.new_folder_name.trim().to_string();
                if name.is_empty() {
                    return Task::none();
                }
                let Some(db) = self.db.clone() else {
                    self.set_error("Banco de dados ainda não conectado.");
                    return Task::none();
                };

                let mut input = NewFolder::new(name);
                input.parent_id = self.new_folder_parent_id;
                self.show_new_folder_form = false;
                self.new_folder_parent_id = None;
                self.new_folder_name.clear();

                Task::perform(
                    async move { db.folders().create(input).await.map_err(|e| e.to_string()) },
                    Message::FolderCreated,
                )
            }
            Message::FolderCreated(Ok(folder)) => {
                let name = folder.name.clone();
                let is_sub = folder.parent_id.is_some();
                let exit_fs = self.close_playback_and_exit_fullscreen();
                self.search_mode = SearchMode::Local;
                self.active_channel = None;
                self.active_filter = VideoFilter::Folder(folder.id);
                self.youtube_save_catalog_id = Some(folder.id);
                self.folders.push(folder);
                self.set_info(if is_sub {
                    format!("Subcatálogo \"{name}\" criado.")
                } else {
                    format!("Catálogo \"{name}\" criado.")
                });
                Task::batch([exit_fs, self.reload_library_task()])
            }
            Message::FolderCreated(Err(err)) => {
                self.set_error(format!("Não foi possível criar o catálogo: {err}"));
                Task::none()
            }
            Message::DeleteFolder(folder_id) => {
                let Some(db) = self.db.clone() else {
                    return Task::none();
                };
                if self.active_filter == VideoFilter::Folder(folder_id) {
                    self.active_filter = VideoFilter::All;
                }
                Task::perform(
                    async move {
                        db.folders()
                            .delete(folder_id)
                            .await
                            .map(|_| folder_id)
                            .map_err(|e| e.to_string())
                    },
                    Message::FolderDeleted,
                )
            }
            Message::FolderDeleted(Ok(_)) => {
                self.set_info("Catálogo removido (vídeos movidos para Sem Catálogo).");
                self.reload_library_task()
            }
            Message::FolderDeleted(Err(err)) => {
                self.set_error(format!("Erro ao remover catálogo: {err}"));
                Task::none()
            }

            // Subscribed Channels CRUD
            Message::ToggleNewChannelForm => {
                if self.show_new_channel_form {
                    self.show_new_channel_form = false;
                    self.new_channel_name.clear();
                    Task::none()
                } else {
                    self.show_new_channel_form = true;
                    self.new_channel_name.clear();
                    operation::focus(new_channel_input_id())
                }
            }
            Message::NewChannelNameChanged(name) => {
                self.new_channel_name = name;
                Task::none()
            }
            Message::CancelNewChannel => {
                self.show_new_channel_form = false;
                self.new_channel_name.clear();
                Task::none()
            }
            Message::SubmitNewChannel => {
                let name = self.new_channel_name.trim().to_string();
                if name.is_empty() {
                    return Task::none();
                }
                let Some(db) = self.db.clone() else {
                    self.set_error("Banco de dados ainda não conectado.");
                    return Task::none();
                };

                self.show_new_channel_form = false;
                self.new_channel_name.clear();

                Task::perform(
                    async move {
                        db.channels()
                            .subscribe(NewChannel::new(name))
                            .await
                            .map_err(|e| e.to_string())
                    },
                    Message::ChannelSubscribed,
                )
            }
            Message::ToggleSubscribeChannel(channel_name) => {
                let Some(db) = self.db.clone() else {
                    return Task::none();
                };
                if let Some(existing) = self
                    .channels
                    .iter()
                    .find(|ch| ch.name.eq_ignore_ascii_case(&channel_name))
                {
                    let id = existing.id;
                    self.channels.retain(|ch| ch.id != id);
                    if self
                        .active_channel
                        .as_deref()
                        .is_some_and(|ch| ch.eq_ignore_ascii_case(&channel_name))
                    {
                        self.active_channel = None;
                    }
                    Task::perform(
                        async move {
                            db.channels()
                                .unsubscribe(id)
                                .await
                                .map(|_| id)
                                .map_err(|e| e.to_string())
                        },
                        Message::ChannelUnsubscribed,
                    )
                } else {
                    Task::perform(
                        async move {
                            db.channels()
                                .subscribe(NewChannel::new(channel_name))
                                .await
                                .map_err(|e| e.to_string())
                        },
                        Message::ChannelSubscribed,
                    )
                }
            }
            Message::ChannelSubscribed(Ok(channel)) => {
                let name = channel.name.clone();
                if !self.channels.iter().any(|ch| ch.id == channel.id) {
                    self.channels.push(channel);
                }
                self.set_info(format!("Inscrito no canal \"{name}\"."));
                self.reload_library_task()
            }
            Message::ChannelSubscribed(Err(err)) => {
                self.set_error(format!("Não foi possível inscrever no canal: {err}"));
                Task::none()
            }
            Message::UnsubscribeChannel(channel_id) => {
                if let Some(ch) = self.channels.iter().find(|ch| ch.id == channel_id) {
                    if self
                        .active_channel
                        .as_deref()
                        .is_some_and(|active| active.eq_ignore_ascii_case(&ch.name))
                    {
                        self.active_channel = None;
                    }
                }
                self.channels.retain(|ch| ch.id != channel_id);
                let Some(db) = self.db.clone() else {
                    return Task::none();
                };
                Task::perform(
                    async move {
                        db.channels()
                            .unsubscribe(channel_id)
                            .await
                            .map(|_| channel_id)
                            .map_err(|e| e.to_string())
                    },
                    Message::ChannelUnsubscribed,
                )
            }
            Message::ChannelUnsubscribed(Ok(_)) => {
                self.set_info("Canal removido dos inscritos.");
                self.reload_library_task()
            }
            Message::ChannelUnsubscribed(Err(err)) => {
                self.set_error(format!("Erro ao remover canal: {err}"));
                self.reload_library_task()
            }

            // Embedded Player + Notes + Transcript + AI Chat + Fullscreen
            Message::PlayVideo(video_id) => {
                let Some(video) = self.videos.iter().find(|v| v.id == video_id) else {
                    return Task::none();
                };
                let url = video.url.clone();
                let initial_notes = video.notes.as_deref().unwrap_or_default();

                self.search_mode = SearchMode::Local;
                self.editing_tags_video_id = None;
                self.tag_input.clear();
                self.active_playback = Some(ActivePlayback {
                    video_id: video_id.clone(),
                    preview_item: None,
                    preview_video: None,
                    player: None,
                    frame: None,
                    is_loading: true,
                    is_fullscreen: false,
                    show_notes_panel: true,
                    side_panel_tab: SidePanelTab::Notes,
                    notes_content: text_editor::Content::with_text(initial_notes),
                    notes_dirty: false,
                    transcript: None,
                    subtitle_cues: Vec::new(),
                    show_subtitles: false,
                    is_transcribing: false,
                    transcript_error: None,
                    chat_history: Vec::new(),
                    chat_input: String::new(),
                    is_chat_loading: false,
                    chat_error: None,
                    error: None,
                });

                let vid_for_stream = video_id.clone();
                let stream_task = Task::perform(
                    async move {
                        let result = resolve_stream_url(&url)
                            .await
                            .map_err(|err| err.to_string());
                        (vid_for_stream, result)
                    },
                    |(video_id, result)| Message::StreamResolved { video_id, result },
                );

                if let Some(db) = self.db.clone() {
                    let context_task = Task::perform(
                        load_video_context(db, video_id),
                        |(video_id, transcript, chat_history)| Message::VideoContextLoaded {
                            video_id,
                            transcript,
                            chat_history,
                        },
                    );
                    Task::batch([stream_task, context_task])
                } else {
                    stream_task
                }
            }
            Message::VideoContextLoaded {
                video_id,
                transcript,
                chat_history,
            } => {
                if let Some(playback) = self.active_playback.as_mut() {
                    if playback.video_id == video_id {
                        playback.subtitle_cues = transcript
                            .as_ref()
                            .map(|tr| parse_transcript_cues(&tr.content))
                            .unwrap_or_default();
                        playback.transcript = transcript;
                        playback.chat_history = chat_history;
                    }
                }
                Task::none()
            }
            Message::SelectSidePanelTab(tab) => {
                if let Some(playback) = self.active_playback.as_mut() {
                    playback.side_panel_tab = tab;
                }
                Task::none()
            }
            Message::FetchTranscript { force_ai } => {
                let Some(db) = self.db.clone() else {
                    self.set_error("Banco de dados ainda não conectado.");
                    return Task::none();
                };
                let active_key = self.active_ai_key().cloned();
                if force_ai && active_key.is_none() {
                    let msg = "Cadastre uma chave de IA em 'Chaves IA' para transcrever áudio.";
                    if let Some(playback) = self.active_playback.as_mut() {
                        playback.side_panel_tab = SidePanelTab::Transcript;
                        playback.transcript_error = Some(msg.to_string());
                    }
                    self.set_error(msg);
                    return Task::none();
                }

                let Some(playback) = self.active_playback.as_mut() else {
                    return Task::none();
                };
                if playback.is_transcribing {
                    return Task::none();
                }

                let video_id = playback.video_id.clone();
                let Some(video) = self.videos.iter().find(|v| v.id == video_id) else {
                    return Task::none();
                };
                let video_url = video.url.clone();

                playback.is_transcribing = true;
                playback.transcript_error = None;
                playback.side_panel_tab = SidePanelTab::Transcript;

                Task::perform(
                    async move {
                        let result = fetch_or_transcribe_video(
                            db, &video_id, &video_url, active_key, force_ai,
                        )
                        .await;
                        (video_id, result)
                    },
                    |(video_id, result)| Message::TranscriptReady { video_id, result },
                )
            }
            Message::TranscriptReady { video_id, result } => {
                if let Some(playback) = self.active_playback.as_mut() {
                    if playback.video_id == video_id {
                        playback.is_transcribing = false;
                        match result {
                            Ok(transcript) => {
                                let label = transcript.source.label();
                                let cues = parse_transcript_cues(&transcript.content);
                                let has_cues = !cues.is_empty();
                                playback.subtitle_cues = cues;
                                if has_cues {
                                    playback.show_subtitles = true;
                                }
                                playback.transcript = Some(transcript);
                                playback.transcript_error = None;
                                self.set_info(format!("Transcrição salva ({label})."));
                            }
                            Err(err) => {
                                playback.transcript_error = Some(err.clone());
                                self.set_error(format!("Falha na transcrição: {err}"));
                            }
                        }
                    }
                }
                Task::none()
            }
            Message::SelectActiveAiKey(option) => {
                self.selected_ai_key_id = Some(option.id);
                Task::none()
            }
            Message::ChatInputChanged(value) => {
                if let Some(playback) = self.active_playback.as_mut() {
                    playback.chat_input = value;
                }
                Task::none()
            }
            Message::SendChatPrompt => {
                let Some(db) = self.db.clone() else {
                    self.set_error("Banco de dados ainda não conectado.");
                    return Task::none();
                };
                let Some(key) = self.active_ai_key().cloned() else {
                    self.set_error("Cadastre uma chave de IA em 'Chaves IA' para usar o chat.");
                    return Task::none();
                };

                let Some(playback) = self.active_playback.as_mut() else {
                    return Task::none();
                };
                if playback.is_chat_loading {
                    return Task::none();
                }

                let question = playback.chat_input.trim().to_string();
                if question.is_empty() {
                    return Task::none();
                }

                let video_id = playback.video_id.clone();
                let Some(video) = self.videos.iter().find(|v| v.id == video_id).cloned() else {
                    return Task::none();
                };

                let history_snapshot = playback.chat_history.clone();
                let transcript_text = playback.transcript.as_ref().map(|tr| tr.content.clone());
                let current_notes = {
                    let text = playback.notes_content.text();
                    if text.trim().is_empty() {
                        video.notes.clone()
                    } else {
                        Some(text)
                    }
                };

                // Optimistically show user's question in chat immediately.
                playback.chat_history.push(ChatMessage {
                    id: 0,
                    video_id: video_id.clone(),
                    role: ChatRole::User,
                    content: question.clone(),
                    provider_name: None,
                    created_at: String::new(),
                });
                playback.chat_input.clear();
                playback.is_chat_loading = true;
                playback.chat_error = None;

                Task::perform(
                    async move {
                        let result = send_ai_chat_turn(
                            db,
                            key,
                            video,
                            transcript_text,
                            current_notes,
                            history_snapshot,
                            question,
                        )
                        .await;
                        (video_id, result)
                    },
                    |(video_id, result)| Message::ChatReplyReceived { video_id, result },
                )
            }
            Message::ChatReplyReceived { video_id, result } => {
                if let Some(playback) = self.active_playback.as_mut() {
                    if playback.video_id == video_id {
                        playback.is_chat_loading = false;
                        match result {
                            Ok(reply) => {
                                playback.chat_error = None;
                                playback.chat_history.push(reply);
                            }
                            Err(err) => {
                                playback.chat_error = Some(err.clone());
                                self.set_error(format!("Erro no chat de IA: {err}"));
                            }
                        }
                    }
                }
                Task::none()
            }
            Message::ClearVideoChat => {
                let Some(db) = self.db.clone() else {
                    return Task::none();
                };
                let Some(playback) = self.active_playback.as_mut() else {
                    return Task::none();
                };
                let video_id = playback.video_id.clone();
                playback.chat_history.clear();
                Task::perform(
                    async move {
                        let result = db
                            .chat()
                            .clear_for_video(&video_id)
                            .await
                            .map_err(|e| e.to_string());
                        (video_id, result)
                    },
                    |(video_id, result)| Message::VideoChatCleared { video_id, result },
                )
            }
            Message::VideoChatCleared { video_id, result } => {
                if let Err(err) = result {
                    self.set_error(format!(
                        "Erro ao limpar conversa do vídeo {video_id}: {err}"
                    ));
                }
                Task::none()
            }
            Message::StreamResolved { video_id, result } => {
                let Some(playback) = self.active_playback.as_mut() else {
                    return Task::none();
                };
                if playback.video_id != video_id {
                    return Task::none();
                }

                playback.is_loading = false;
                match result {
                    Ok(stream_url) => match VideoPlayer::start(&stream_url) {
                        Ok(player) => {
                            playback.player = Some(player);
                            playback.error = None;
                        }
                        Err(err) => {
                            playback.error = Some(err);
                        }
                    },
                    Err(err) => {
                        playback.error = Some(err);
                    }
                }
                Task::none()
            }
            Message::PlayerTick => {
                if let Some(playback) = self.active_playback.as_mut() {
                    if let Some(player) = playback.player.as_mut() {
                        let poll = player.poll();
                        if let Some(frame) = poll.new_frame {
                            playback.frame = Some(frame);
                        }
                        if let Some(err) = poll.error {
                            playback.error = Some(err);
                            playback.player = None;
                        }
                        let _ = (poll.position_secs, poll.duration_secs, poll.ended);
                    }
                }
                Task::none()
            }
            Message::PlayerTogglePlayPause => {
                if let Some(player) = self
                    .active_playback
                    .as_mut()
                    .and_then(|playback| playback.player.as_mut())
                {
                    player.toggle_play_pause();
                }
                Task::none()
            }
            Message::PlayerSeek(seconds) => {
                if let Some(player) = self
                    .active_playback
                    .as_mut()
                    .and_then(|playback| playback.player.as_mut())
                {
                    player.seek_seconds(seconds);
                }
                Task::none()
            }
            Message::PlayerSeekRelative(delta) => {
                if let Some(player) = self
                    .active_playback
                    .as_mut()
                    .and_then(|playback| playback.player.as_mut())
                {
                    player.seek_relative(delta);
                }
                Task::none()
            }
            Message::PlayerVolumeChanged(volume) => {
                if let Some(player) = self
                    .active_playback
                    .as_mut()
                    .and_then(|playback| playback.player.as_mut())
                {
                    player.set_volume(volume);
                }
                Task::none()
            }
            Message::PlayerToggleMute => {
                if let Some(player) = self
                    .active_playback
                    .as_mut()
                    .and_then(|playback| playback.player.as_mut())
                {
                    player.toggle_mute();
                }
                Task::none()
            }
            Message::PlayerToggleSubtitles => {
                let mut missing_reason: Option<&'static str> = None;
                if let Some(playback) = self.active_playback.as_mut() {
                    if playback.subtitle_cues.is_empty() {
                        if playback.transcript.is_none() {
                            playback.show_notes_panel = true;
                            playback.side_panel_tab = SidePanelTab::Transcript;
                            missing_reason = Some(
                                "Extraia a transcrição primeiro para exibir legendas no vídeo.",
                            );
                        } else {
                            missing_reason = Some(
                                "A transcrição salva não contém marcações de tempo [MM:SS] para sincronizar legendas.",
                            );
                        }
                    } else {
                        playback.show_subtitles = !playback.show_subtitles;
                    }
                }
                if let Some(reason) = missing_reason {
                    self.set_info(reason);
                }
                Task::none()
            }
            Message::PlayerToggleFullscreen => {
                if let Some(playback) = self.active_playback.as_mut() {
                    playback.is_fullscreen = !playback.is_fullscreen;
                    if playback.is_fullscreen {
                        playback.show_notes_panel = false;
                    }
                    let target_mode = if playback.is_fullscreen {
                        window::Mode::Fullscreen
                    } else {
                        window::Mode::Windowed
                    };
                    set_window_mode(target_mode)
                } else {
                    Task::none()
                }
            }
            Message::PlayerToggleNotesPanel => {
                if let Some(playback) = self.active_playback.as_mut() {
                    playback.show_notes_panel = !playback.show_notes_panel;
                }
                Task::none()
            }
            Message::PlayerNotesAction(action) => {
                if let Some(playback) = self.active_playback.as_mut() {
                    let is_edit = action.is_edit();
                    playback.notes_content.perform(action);
                    if is_edit {
                        playback.notes_dirty = true;
                    }
                }
                Task::none()
            }
            Message::InsertTimestampNote => {
                if let Some(playback) = self.active_playback.as_mut() {
                    let pos = playback
                        .player
                        .as_ref()
                        .map(VideoPlayer::position_secs)
                        .unwrap_or(0.0);
                    let existing = playback.notes_content.text();
                    let prefix = if existing.is_empty() || existing.ends_with('\n') {
                        ""
                    } else {
                        "\n"
                    };
                    let snippet = format!("{prefix}[{}] ", format_timestamp(pos));
                    playback.notes_content.perform(text_editor::Action::Edit(
                        text_editor::Edit::Paste(Arc::new(snippet)),
                    ));
                    playback.notes_dirty = true;
                }
                Task::none()
            }
            Message::SaveVideoNotes => {
                let Some(playback) = self.active_playback.as_mut() else {
                    return Task::none();
                };
                let video_id = playback.video_id.clone();
                let raw = playback.notes_content.text();
                let normalized = if raw.trim().is_empty() {
                    None
                } else {
                    Some(raw)
                };

                if let Some(video) = self.videos.iter_mut().find(|v| v.id == video_id) {
                    video.notes = normalized.clone();
                }
                playback.notes_dirty = false;

                let Some(db) = self.db.clone() else {
                    return Task::none();
                };
                Task::perform(
                    async move {
                        db.videos()
                            .update_notes(&video_id, normalized)
                            .await
                            .map_err(|e| e.to_string())
                    },
                    Message::VideoNotesSaved,
                )
            }
            Message::VideoNotesSaved(Ok(updated)) => {
                if let Some(video) = self.videos.iter_mut().find(|v| v.id == updated.id) {
                    *video = updated;
                }
                Task::none()
            }
            Message::VideoNotesSaved(Err(err)) => {
                self.set_error(format!("Erro ao salvar anotações: {err}"));
                self.reload_library_task()
            }
            Message::ClosePlayer => self.close_playback_and_exit_fullscreen(),

            // Video actions
            Message::ToggleFavorite(video_id) => {
                if let Some(video) = self.videos.iter_mut().find(|v| v.id == video_id) {
                    video.is_favorite = !video.is_favorite;
                }
                let Some(db) = self.db.clone() else {
                    return Task::none();
                };
                Task::perform(
                    async move {
                        db.videos()
                            .toggle_favorite(&video_id)
                            .await
                            .map_err(|e| e.to_string())
                    },
                    Message::FavoriteToggled,
                )
            }
            Message::FavoriteToggled(Ok(updated)) => {
                if let Some(video) = self.videos.iter_mut().find(|v| v.id == updated.id) {
                    *video = updated;
                }
                Task::none()
            }
            Message::FavoriteToggled(Err(err)) => {
                self.set_error(format!("Erro ao atualizar favorito: {err}"));
                self.reload_library_task()
            }

            Message::MoveVideoToFolder(video_id, folder_option) => {
                if let Some(video) = self.videos.iter_mut().find(|v| v.id == video_id) {
                    video.folder_id = folder_option.id;
                }
                let Some(db) = self.db.clone() else {
                    return Task::none();
                };
                let target_folder = folder_option.id;
                Task::perform(
                    async move {
                        db.videos()
                            .move_to_folder(&video_id, target_folder)
                            .await
                            .map_err(|e| e.to_string())
                    },
                    Message::VideoMoved,
                )
            }
            Message::VideoMoved(Ok(updated)) => {
                if let Some(video) = self.videos.iter_mut().find(|v| v.id == updated.id) {
                    *video = updated;
                }
                Task::none()
            }
            Message::VideoMoved(Err(err)) => {
                self.set_error(format!("Erro ao mover vídeo: {err}"));
                self.reload_library_task()
            }

            Message::OpenTagEditor(video_id) => {
                if self.editing_tags_video_id.as_deref() == Some(video_id.as_str()) {
                    self.editing_tags_video_id = None;
                    self.tag_input.clear();
                    Task::none()
                } else {
                    self.editing_tags_video_id = Some(video_id);
                    self.tag_input.clear();
                    operation::focus(tag_editor_input_id())
                }
            }
            Message::TagInputChanged(input) => {
                self.tag_input = input;
                Task::none()
            }
            Message::CancelTagEditor => {
                self.editing_tags_video_id = None;
                self.tag_input.clear();
                Task::none()
            }
            Message::SubmitTags(video_id) => {
                let parsed = parse_tags_input(&self.tag_input);
                if parsed.is_empty() {
                    return Task::none();
                }

                if let Some(video) = self.videos.iter_mut().find(|v| v.id == video_id) {
                    for tag in &parsed {
                        if !video.tags.contains(tag) {
                            video.tags.push(tag.clone());
                        }
                    }
                    video.tags.sort();
                }
                self.editing_tags_video_id = None;
                self.tag_input.clear();

                let Some(db) = self.db.clone() else {
                    return Task::none();
                };
                Task::perform(
                    async move {
                        db.videos()
                            .add_tags(&video_id, &parsed)
                            .await
                            .map_err(|e| e.to_string())
                    },
                    Message::VideoTagsUpdated,
                )
            }
            Message::RemoveTag(video_id, tag) => {
                if let Some(video) = self.videos.iter_mut().find(|v| v.id == video_id) {
                    video.tags.retain(|item| item != &tag);
                }
                if self.active_tag.as_deref() == Some(tag.as_str())
                    && !self
                        .videos
                        .iter()
                        .any(|video| video.tags.iter().any(|item| item == &tag))
                {
                    self.active_tag = None;
                }

                let Some(db) = self.db.clone() else {
                    return Task::none();
                };
                Task::perform(
                    async move {
                        db.videos()
                            .remove_tag(&video_id, &tag)
                            .await
                            .map_err(|e| e.to_string())
                    },
                    Message::VideoTagsUpdated,
                )
            }
            Message::VideoTagsUpdated(Ok(updated)) => {
                if let Some(video) = self.videos.iter_mut().find(|v| v.id == updated.id) {
                    *video = updated;
                }
                Task::none()
            }
            Message::VideoTagsUpdated(Err(err)) => {
                self.set_error(format!("Erro ao atualizar tags: {err}"));
                self.reload_library_task()
            }

            Message::CopyVideoUrl(url) => {
                self.set_info("Link copiado para a área de transferência.");
                clipboard::write(url)
            }

            Message::OpenInBrowser(url) => match validate_external_youtube_url(&url) {
                Ok(safe_url) => Task::perform(
                    async move {
                        tokio::task::spawn_blocking(move || open::that_detached(&safe_url))
                            .await
                            .map_err(|err| err.to_string())?
                            .map_err(|err| err.to_string())
                    },
                    Message::ExternalOpenFinished,
                ),
                Err(err) => {
                    self.set_error(format!("URL bloqueada por segurança: {err}"));
                    Task::none()
                }
            },
            Message::ExternalOpenFinished(Ok(())) => Task::none(),
            Message::ExternalOpenFinished(Err(err)) => {
                self.set_error(format!("Não foi possível abrir o navegador: {err}"));
                Task::none()
            }

            Message::DeleteVideo(video_id) => {
                let exit_fs = if self
                    .active_playback
                    .as_ref()
                    .is_some_and(|playback| playback.video_id == video_id)
                {
                    self.close_playback_and_exit_fullscreen()
                } else {
                    Task::none()
                };
                self.videos.retain(|v| v.id != video_id);
                self.selected_video_ids.remove(&video_id);
                let Some(db) = self.db.clone() else {
                    return exit_fs;
                };
                let delete_task = Task::perform(
                    async move {
                        db.videos()
                            .delete(&video_id)
                            .await
                            .map_err(|e| e.to_string())?;
                        if let Ok(cache) = ThumbnailCache::default_local() {
                            let _ = cache.evict(&video_id).await;
                        }
                        Ok(video_id)
                    },
                    Message::VideoDeleted,
                );
                Task::batch([exit_fs, delete_task])
            }
            Message::VideoDeleted(Ok(_)) => {
                self.set_info("Vídeo removido da biblioteca.");
                Task::none()
            }
            Message::VideoDeleted(Err(err)) => {
                self.set_error(format!("Erro ao excluir vídeo: {err}"));
                self.reload_library_task()
            }

            Message::ToggleSelectionMode => {
                self.selection_mode = !self.selection_mode;
                if !self.selection_mode {
                    self.selected_video_ids.clear();
                }
                Task::none()
            }
            Message::ToggleVideoSelection(video_id) => {
                self.selection_mode = true;
                if !self.selected_video_ids.remove(&video_id) {
                    self.selected_video_ids.insert(video_id);
                }
                Task::none()
            }
            Message::SelectAllVisibleVideos => {
                self.selection_mode = true;
                let visible_ids: Vec<String> = visible_videos(
                    &self.videos,
                    self.active_filter,
                    self.active_channel.as_deref(),
                    self.active_tag.as_deref(),
                    &self.search_query,
                )
                .into_iter()
                .map(|video| video.id.clone())
                .collect();
                self.selected_video_ids.extend(visible_ids);
                Task::none()
            }
            Message::ClearVideoSelection => {
                self.selected_video_ids.clear();
                Task::none()
            }
            Message::DeleteSelectedVideos => {
                let ids: Vec<String> = self.selected_video_ids.drain().collect();
                self.selection_mode = false;
                if ids.is_empty() {
                    return Task::none();
                }

                let deleted_set: HashSet<&str> = ids.iter().map(String::as_str).collect();
                let exit_fs = if self
                    .active_playback
                    .as_ref()
                    .is_some_and(|playback| deleted_set.contains(playback.video_id.as_str()))
                {
                    self.close_playback_and_exit_fullscreen()
                } else {
                    Task::none()
                };

                if self
                    .editing_tags_video_id
                    .as_deref()
                    .is_some_and(|id| deleted_set.contains(id))
                {
                    self.editing_tags_video_id = None;
                    self.tag_input.clear();
                }

                self.videos.retain(|v| !deleted_set.contains(v.id.as_str()));
                if let Some(active_tag) = self.active_tag.as_deref() {
                    if !self
                        .videos
                        .iter()
                        .any(|video| video.tags.iter().any(|tag| tag == active_tag))
                    {
                        self.active_tag = None;
                    }
                }

                let Some(db) = self.db.clone() else {
                    return exit_fs;
                };
                let delete_task = Task::perform(
                    async move {
                        let deleted = db
                            .videos()
                            .delete_many(&ids)
                            .await
                            .map_err(|e| e.to_string())?;
                        if let Ok(cache) = ThumbnailCache::default_local() {
                            for id in &ids {
                                let _ = cache.evict(id).await;
                            }
                        }
                        Ok(deleted as usize)
                    },
                    Message::BulkVideosDeleted,
                );
                Task::batch([exit_fs, delete_task])
            }
            Message::BulkVideosDeleted(Ok(count)) => {
                let label = if count == 1 {
                    "1 vídeo removido da biblioteca.".to_string()
                } else {
                    format!("{count} vídeos removidos da biblioteca.")
                };
                self.set_info(label);
                Task::none()
            }
            Message::BulkVideosDeleted(Err(err)) => {
                self.set_error(format!("Erro ao excluir vídeos selecionados: {err}"));
                self.reload_library_task()
            }

            Message::QuickUrlChanged(url) => {
                self.quick_url_input = url;
                Task::none()
            }
            Message::SubmitQuickUrl => {
                let raw_url = self.quick_url_input.trim().to_string();
                if raw_url.is_empty() || self.is_ingesting {
                    return Task::none();
                }
                let Some(db) = self.db.clone() else {
                    self.set_error("Banco de dados ainda não conectado.");
                    return Task::none();
                };

                let target_folder = match (self.active_channel.as_ref(), self.active_filter) {
                    (None, VideoFilter::Folder(id)) => Some(id),
                    _ => None,
                };
                self.is_ingesting = true;
                self.banner = None;

                Task::perform(
                    ingest_video_url(db, raw_url, target_folder, Vec::new(), None),
                    Message::VideoIngested,
                )
            }
            Message::VideoIngested(Ok(video)) => {
                self.is_ingesting = false;
                self.quick_url_input.clear();
                let title = video.title.clone();
                self.videos.insert(0, video);
                self.set_info(format!("Vídeo \"{title}\" salvo na biblioteca."));
                Task::none()
            }
            Message::VideoIngested(Err(err)) => {
                self.is_ingesting = false;
                self.set_error(format!("Falha ao importar URL: {err}"));
                Task::none()
            }

            Message::FocusSearch => {
                let exit_fs = self.close_playback_and_exit_fullscreen();
                Task::batch([exit_fs, operation::focus(search_input_id())])
            }
            Message::EscapePressed => {
                if self.show_splash && self.db_initialized {
                    self.show_splash = false;
                    Task::none()
                } else if self.settings_menu_open {
                    self.settings_menu_open = false;
                    Task::none()
                } else if self.active_modal.is_some() {
                    self.active_modal = None;
                    Task::none()
                } else if self.selection_mode {
                    self.selection_mode = false;
                    self.selected_video_ids.clear();
                    Task::none()
                } else if self.editing_tags_video_id.is_some() {
                    self.editing_tags_video_id = None;
                    self.tag_input.clear();
                    Task::none()
                } else if let Some(playback) = self.active_playback.as_mut() {
                    if playback.is_fullscreen {
                        playback.is_fullscreen = false;
                        set_window_mode(window::Mode::Windowed)
                    } else {
                        self.active_playback = None;
                        Task::none()
                    }
                } else if self.show_new_folder_form {
                    self.show_new_folder_form = false;
                    self.new_folder_parent_id = None;
                    self.new_folder_name.clear();
                    Task::none()
                } else if self.show_new_channel_form {
                    self.show_new_channel_form = false;
                    self.new_channel_name.clear();
                    Task::none()
                } else if !self.search_query.is_empty() {
                    self.search_query.clear();
                    Task::none()
                } else if self.active_tag.is_some() {
                    self.active_tag = None;
                    Task::none()
                } else if self.active_channel.is_some() {
                    self.active_channel = None;
                    Task::none()
                } else if self.banner.is_some() {
                    self.banner = None;
                    Task::none()
                } else {
                    Task::none()
                }
            }
            Message::DismissBanner => {
                self.banner = None;
                Task::none()
            }
        }
    }

    pub fn view(&self) -> Element<'_, Message> {
        if self.show_splash {
            return splash::view(splash::SplashProps {
                i18n: &self.i18n,
                progress: self.splash_progress,
                db_ready: self.db_initialized,
            });
        }

        // True full-bleed fullscreen player mode (hides top bar and sidebar)
        if let Some(playback) = &self.active_playback {
            if playback.is_fullscreen {
                if let Some(player_el) = self.player_element(playback) {
                    return self.wrap_with_modal(player_el);
                }
            }
        }

        let folder_tree = build_folder_tree(&self.folders, &self.videos);
        let channel_list = build_channel_list(&self.channels, &self.videos);
        let parent_options = parent_folder_options(&folder_tree);
        let favorites_count = self.videos.iter().filter(|v| v.is_favorite).count();
        let unfiled_count = self.videos.iter().filter(|v| v.folder_id.is_none()).count();

        let top_bar = header::view(header::HeaderProps {
            i18n: &self.i18n,
            search_mode: self.search_mode,
            search_query: &self.search_query,
            youtube_searching: self.youtube_searching,
            total_videos: self.videos.len(),
            settings_menu_open: self.settings_menu_open,
            is_ingesting: self.is_ingesting,
        });

        let left_sidebar = sidebar::view(sidebar::SidebarProps {
            i18n: &self.i18n,
            active_filter: self.active_filter,
            active_channel: self.active_channel.as_deref(),
            total_videos: self.videos.len(),
            favorites_count,
            unfiled_count,
            folder_tree,
            channel_list,
            parent_folder_options: parent_options,
            show_new_folder_form: self.show_new_folder_form,
            new_folder_parent_id: self.new_folder_parent_id,
            new_folder_name: &self.new_folder_name,
            show_new_channel_form: self.show_new_channel_form,
            new_channel_name: &self.new_channel_name,
            db_connected: self.db.is_some(),
        });

        let main_area = self
            .active_playback
            .as_ref()
            .and_then(|playback| self.player_element(playback))
            .unwrap_or_else(|| {
                if self.search_mode == SearchMode::YouTube {
                    self.youtube_search_element()
                } else {
                    self.workspace_element()
                }
            });

        let body = row![left_sidebar, main_area]
            .width(Length::Fill)
            .height(Length::Fill);

        let base = container(
            column![top_bar, body]
                .width(Length::Fill)
                .height(Length::Fill),
        )
        .width(Length::Fill)
        .height(Length::Fill)
        .style(theme::app_root_style);

        self.wrap_with_modal(base.into())
    }

    fn wrap_with_modal<'a>(&'a self, base: Element<'a, Message>) -> Element<'a, Message> {
        match &self.active_modal {
            Some(ActiveModal::AddUrl {
                url_input,
                target_catalog_id,
                tags_input,
                notes_content,
            }) => {
                let options = folder_options(&self.folders);
                let selected_catalog = options
                    .iter()
                    .find(|opt| opt.id == *target_catalog_id)
                    .cloned()
                    .unwrap_or_else(FolderOption::unfiled);

                let modal = modals::add_url_modal(modals::AddUrlModalProps {
                    url_input,
                    folder_options: options,
                    selected_catalog,
                    tags_input,
                    notes_content,
                    is_ingesting: self.is_ingesting,
                });
                modals::modal_overlay(base, modal)
            }
            Some(ActiveModal::EditNotes {
                video_id,
                notes_content,
            }) => {
                if let Some(video) = self.videos.iter().find(|v| v.id == *video_id) {
                    let modal = modals::edit_notes_modal(modals::EditNotesModalProps {
                        video_title: &video.title,
                        channel_title: &video.channel_title,
                        notes_content,
                    });
                    modals::modal_overlay(base, modal)
                } else {
                    base
                }
            }
            Some(ActiveModal::AiKeys {
                editing_key_id,
                name_input,
                provider,
                secret_input,
                model_input,
                transcription_model_input,
                base_url_input,
            }) => {
                let modal = modals::ai_keys_modal(modals::AiKeysModalProps {
                    keys: &self.ai_keys,
                    editing_key_id: *editing_key_id,
                    name_input,
                    provider: *provider,
                    secret_input,
                    model_input,
                    transcription_model_input,
                    base_url_input,
                });
                modals::modal_overlay(base, modal)
            }
            Some(ActiveModal::DownloadVideo {
                video_id,
                quality,
                output_dir,
                is_downloading,
                completed_path,
                completed_size_bytes,
                error,
            }) => {
                if let Some(video) = self.videos.iter().find(|v| v.id == *video_id) {
                    let modal = modals::download_video_modal(modals::DownloadVideoModalProps {
                        video_title: &video.title,
                        channel_title: &video.channel_title,
                        quality: *quality,
                        output_dir,
                        is_downloading: *is_downloading,
                        completed_path: completed_path.as_deref(),
                        completed_size_bytes: *completed_size_bytes,
                        error: error.as_deref(),
                    });
                    modals::modal_overlay(base, modal)
                } else {
                    base
                }
            }
            Some(ActiveModal::YouTubeApiKey { key_input }) => {
                let modal = modals::youtube_api_key_modal(modals::YouTubeApiKeyModalProps {
                    key_input,
                    has_saved_key: self.has_youtube_api_key,
                });
                modals::modal_overlay(base, modal)
            }
            Some(ActiveModal::Language) => {
                let modal = modals::language_modal(modals::LanguageModalProps {
                    i18n: &self.i18n,
                    available_locales: self.i18n.available_locales(),
                    selected_locale: self.i18n.active_option(),
                    user_locales_dir: user_locales_dir().to_string_lossy().into_owned(),
                });
                modals::modal_overlay(base, modal)
            }
            Some(ActiveModal::Help) => modals::modal_overlay(base, modals::help_modal(&self.i18n)),
            None => {
                if self.settings_menu_open {
                    modals::settings_popup_overlay(
                        base,
                        modals::SettingsPopupProps {
                            i18n: &self.i18n,
                            has_youtube_api_key: self.has_youtube_api_key,
                            ai_keys_count: self.ai_keys.len(),
                            db_connected: self.db.is_some(),
                            is_exporting_json: self.is_exporting_json,
                        },
                    )
                } else {
                    base
                }
            }
        }
    }

    fn active_ai_key(&self) -> Option<&AiApiKey> {
        if let Some(id) = self.selected_ai_key_id {
            if let Some(found) = self.ai_keys.iter().find(|key| key.id == id) {
                return Some(found);
            }
        }
        self.ai_keys
            .iter()
            .find(|key| key.is_default)
            .or_else(|| self.ai_keys.first())
    }

    fn sync_selected_ai_key(&mut self) {
        if let Some(id) = self.selected_ai_key_id {
            if self.ai_keys.iter().any(|key| key.id == id) {
                return;
            }
        }
        self.selected_ai_key_id = self
            .ai_keys
            .iter()
            .find(|key| key.is_default)
            .or_else(|| self.ai_keys.first())
            .map(|key| key.id);
    }

    fn player_element<'a>(&'a self, playback: &'a ActivePlayback) -> Option<Element<'a, Message>> {
        let (video, is_preview) = match self.videos.iter().find(|v| v.id == playback.video_id) {
            Some(saved) => (saved, false),
            None => (playback.preview_video.as_ref()?, true),
        };
        let catalog_name = video
            .folder_id
            .and_then(|fid| self.folders.iter().find(|f| f.id == fid))
            .map(|f| f.name.as_str())
            .unwrap_or("Sem Catálogo");

        let (is_playing, is_muted, volume, position_secs, duration_secs) = match &playback.player {
            Some(player) => (
                player.is_playing(),
                player.is_muted(),
                player.volume(),
                player.position_secs(),
                player.duration_secs(),
            ),
            None => (false, false, 1.0, 0.0, 0.0),
        };

        let ai_key_options: Vec<AiKeyOption> =
            self.ai_keys.iter().map(AiKeyOption::from_key).collect();
        let selected_ai_key = self.active_ai_key().map(AiKeyOption::from_key);
        let active_subtitle = if playback.show_subtitles {
            active_subtitle_at(&playback.subtitle_cues, position_secs)
        } else {
            None
        };

        Some(player_view::view(player_view::PlayerViewProps {
            i18n: &self.i18n,
            is_preview,
            video,
            catalog_name,
            is_channel_subscribed: is_channel_subscribed(&self.channels, &video.channel_title),
            frame: playback.frame.as_ref(),
            is_loading: playback.is_loading,
            is_playing,
            is_muted,
            show_subtitles: playback.show_subtitles,
            has_subtitle_cues: !playback.subtitle_cues.is_empty(),
            active_subtitle,
            is_fullscreen: playback.is_fullscreen,
            show_notes_panel: playback.show_notes_panel,
            side_panel_tab: playback.side_panel_tab,
            notes_content: &playback.notes_content,
            notes_dirty: playback.notes_dirty,
            transcript: playback.transcript.as_ref(),
            is_transcribing: playback.is_transcribing,
            transcript_error: playback.transcript_error.as_deref(),
            ai_key_options,
            selected_ai_key,
            chat_history: &playback.chat_history,
            chat_input: &playback.chat_input,
            is_chat_loading: playback.is_chat_loading,
            chat_error: playback.chat_error.as_deref(),
            banner: self.banner.as_ref(),
            volume,
            position_secs,
            duration_secs,
            error: playback.error.as_deref(),
            editing_tags: self.editing_tags_video_id.as_deref() == Some(video.id.as_str()),
            tag_input: &self.tag_input,
        }))
    }

    fn youtube_search_element(&self) -> Element<'_, Message> {
        let options = folder_options(&self.folders);
        let selected_save_catalog = options
            .iter()
            .find(|opt| opt.id == self.youtube_save_catalog_id)
            .cloned()
            .unwrap_or_else(FolderOption::unfiled);

        let saved_video_ids: HashSet<&str> = self.videos.iter().map(|v| v.id.as_str()).collect();

        youtube_search::view(youtube_search::YouTubeSearchProps {
            i18n: &self.i18n,
            query: &self.search_query,
            max_results: YOUTUBE_SEARCH_LIMIT,
            grid_columns: responsive_grid_columns(self.window_width),
            selected_language: self.search_language,
            has_api_key: self.has_youtube_api_key,
            is_searching: self.youtube_searching,
            is_saving_all: self.youtube_saving_all,
            results: &self.youtube_results,
            saved_video_ids,
            saving_video_ids: &self.saving_youtube_ids,
            folder_options: options,
            selected_save_catalog,
            banner: self.banner.as_ref(),
        })
    }

    fn workspace_element(&self) -> Element<'_, Message> {
        let visible = visible_videos(
            &self.videos,
            self.active_filter,
            self.active_channel.as_deref(),
            self.active_tag.as_deref(),
            &self.search_query,
        );
        let all_tags = collect_tag_counts(&self.videos);
        let options = folder_options(&self.folders);
        let breadcrumb = folder_breadcrumb(
            &self.folders,
            self.active_filter,
            self.active_channel.as_deref(),
        );
        let section_title = active_section_title(
            &self.folders,
            self.active_filter,
            self.active_channel.as_deref(),
        );

        workspace::view(workspace::WorkspaceProps {
            i18n: &self.i18n,
            breadcrumb,
            section_title,
            active_filter: self.active_filter,
            active_channel: self.active_channel.as_deref(),
            active_tag: self.active_tag.as_deref(),
            all_tags,
            view_mode: self.view_mode,
            grid_columns: responsive_grid_columns(self.window_width),
            selection_mode: self.selection_mode,
            selected_video_ids: &self.selected_video_ids,
            videos: visible,
            folder_options: options,
            editing_tags_video_id: self.editing_tags_video_id.as_deref(),
            tag_input: &self.tag_input,
            quick_url_input: &self.quick_url_input,
            is_ingesting: self.is_ingesting,
            banner: self.banner.as_ref(),
        })
    }

    fn close_playback_and_exit_fullscreen(&mut self) -> Task<Message> {
        let was_fullscreen = self
            .active_playback
            .as_ref()
            .is_some_and(|playback| playback.is_fullscreen);
        self.active_playback = None;
        if was_fullscreen {
            set_window_mode(window::Mode::Windowed)
        } else {
            Task::none()
        }
    }

    fn reload_library_task(&self) -> Task<Message> {
        let Some(db) = self.db.clone() else {
            return Task::none();
        };
        Task::perform(load_library_snapshot(db), Message::LibraryReloaded)
    }

    fn set_info(&mut self, message: impl Into<String>) {
        self.banner = Some(StatusBanner {
            message: message.into(),
            is_error: false,
        });
    }

    fn set_error(&mut self, message: impl Into<String>) {
        self.banner = Some(StatusBanner {
            message: message.into(),
            is_error: true,
        });
    }
}

fn validate_external_youtube_url(raw: &str) -> Result<String, String> {
    let video_id = extract_video_id(raw).map_err(|err| err.to_string())?;
    canonical_video_url(&video_id).map_err(|err| err.to_string())
}

fn validate_local_open_path(raw: &str) -> Result<PathBuf, String> {
    let trimmed = raw.trim();
    if trimmed.is_empty() || trimmed.contains('\0') || trimmed.contains("://") {
        return Err("caminho inválido ou esquema URI não permitido".to_string());
    }
    let path = PathBuf::from(trimmed);
    let canonical = std::fs::canonicalize(&path)
        .map_err(|_| "o caminho especificado não existe localmente".to_string())?;
    if canonical.is_dir() {
        return Ok(canonical);
    }
    if canonical.is_file() {
        let ext = canonical
            .extension()
            .and_then(|e| e.to_str())
            .map(str::to_ascii_lowercase);
        if matches!(
            ext.as_deref(),
            Some("mp4" | "mkv" | "webm" | "m4a" | "mp3" | "mov" | "avi")
        ) {
            return Ok(canonical);
        }
        return Err("apenas pastas ou arquivos de mídia suportados podem ser abertos".to_string());
    }
    Err("tipo de arquivo não suportado para abertura externa".to_string())
}

fn set_window_mode(mode: window::Mode) -> Task<Message> {
    window::latest().then(move |id| match id {
        Some(id) => window::set_mode(id, mode),
        None => Task::none(),
    })
}

fn resolve_db_path() -> PathBuf {
    dirs::data_local_dir()
        .unwrap_or_else(|| PathBuf::from("."))
        .join(APP_DATA_DIR)
        .join(DB_FILE_NAME)
}

async fn migrate_legacy_data_between(
    legacy_dir: &std::path::Path,
    new_dir: &std::path::Path,
) -> bool {
    if !legacy_dir.is_dir() {
        return false;
    }

    let mut migrated = false;
    let new_db = new_dir.join(DB_FILE_NAME);
    let legacy_db = legacy_dir.join(DB_FILE_NAME);
    if !new_db.exists() && legacy_db.is_file() {
        for name in [DB_FILE_NAME, "library.db-wal", "library.db-shm"] {
            let src = legacy_dir.join(name);
            let dst = new_dir.join(name);
            if src.is_file() && !dst.exists() && tokio::fs::copy(&src, &dst).await.is_ok() {
                #[cfg(unix)]
                {
                    use std::os::unix::fs::PermissionsExt;
                    let _ = std::fs::set_permissions(&dst, std::fs::Permissions::from_mode(0o600));
                }
                migrated = true;
            }
        }
    }

    for name in ["youtube_api_key.txt", "language.txt"] {
        let src = legacy_dir.join(name);
        let dst = new_dir.join(name);
        if src.is_file() && !dst.exists() && tokio::fs::copy(&src, &dst).await.is_ok() {
            #[cfg(unix)]
            if name == "youtube_api_key.txt" {
                use std::os::unix::fs::PermissionsExt;
                let _ = std::fs::set_permissions(&dst, std::fs::Permissions::from_mode(0o600));
            }
            migrated = true;
        }
    }

    migrated
}

async fn migrate_legacy_data_if_needed(new_dir: &std::path::Path) -> bool {
    let legacy_dir = dirs::data_local_dir()
        .unwrap_or_else(|| PathBuf::from("."))
        .join(LEGACY_APP_DATA_DIR);
    migrate_legacy_data_between(&legacy_dir, new_dir).await
}

async fn initialize_database() -> Result<DatabaseLoaded, String> {
    let db_path = resolve_db_path();
    let mut migrated_legacy = false;
    if let Some(parent) = db_path.parent() {
        tokio::fs::create_dir_all(parent)
            .await
            .map_err(|err| err.to_string())?;
        migrated_legacy = migrate_legacy_data_if_needed(parent).await;
    }

    let db = Database::connect_file(&db_path)
        .await
        .map_err(|err| err.to_string())?;
    let snapshot = load_library_snapshot(db.clone()).await?;

    Ok(DatabaseLoaded {
        db,
        snapshot,
        migrated_legacy,
    })
}

async fn load_library_snapshot(db: Database) -> Result<LibrarySnapshot, String> {
    let folders = db.folders().list_all().await.map_err(|e| e.to_string())?;
    let videos = db
        .videos()
        .list(VideoFilter::All)
        .await
        .map_err(|e| e.to_string())?;
    let channels = db.channels().list_all().await.map_err(|e| e.to_string())?;
    let ai_keys = db.ai_keys().list_all().await.map_err(|e| e.to_string())?;

    Ok(LibrarySnapshot {
        folders,
        videos,
        channels,
        ai_keys,
    })
}

async fn load_video_context(
    db: Database,
    video_id: String,
) -> (String, Option<VideoTranscript>, Vec<ChatMessage>) {
    let transcript = db
        .transcripts()
        .get_by_video_id(&video_id)
        .await
        .ok()
        .flatten();
    let chat_history = db.chat().list_by_video(&video_id).await.unwrap_or_default();
    (video_id, transcript, chat_history)
}

async fn fetch_or_transcribe_video(
    db: Database,
    video_id: &str,
    video_url: &str,
    ai_key: Option<AiApiKey>,
    force_ai: bool,
) -> Result<VideoTranscript, String> {
    let mut youtube_reason: Option<String> = None;

    if !force_ai {
        match extract_youtube_subtitles(video_url, video_id).await {
            Ok(Some(subs)) => {
                return db
                    .transcripts()
                    .upsert(
                        video_id,
                        &subs.content,
                        TranscriptSource::YouTubeSubtitles,
                        subs.language.as_deref(),
                    )
                    .await
                    .map_err(|e| e.to_string());
            }
            Ok(None) => {
                youtube_reason =
                    Some("este vídeo não possui legendas disponíveis no YouTube".to_string());
            }
            Err(err) => {
                youtube_reason = Some(err.to_string());
            }
        }
    }

    let Some(key) = ai_key else {
        let base = youtube_reason.unwrap_or_else(|| {
            "nenhuma chave de IA cadastrada para transcrever o áudio".to_string()
        });
        return Err(format!(
            "{base}. Cadastre uma chave em 'Chaves IA' para transcrever o áudio via IA."
        ));
    };

    let audio_path = match download_audio_for_transcription(video_url, video_id).await {
        Ok(path) => path,
        Err(audio_err) => {
            return Err(match youtube_reason {
                Some(yt_err) => format!("YouTube: {yt_err} | Áudio p/ IA: {audio_err}"),
                None => audio_err.to_string(),
            });
        }
    };

    let ai = AiClient::new();
    let transcription_result = ai.transcribe_audio(&key, &audio_path).await;

    if let Some(parent) = audio_path.parent() {
        let _ = tokio::fs::remove_dir_all(parent).await;
    }

    let text = match transcription_result {
        Ok(text) => text,
        Err(ai_err) => {
            return Err(match youtube_reason {
                Some(yt_err) => format!("YouTube: {yt_err} | IA ({}): {ai_err}", key.name),
                None => ai_err.to_string(),
            });
        }
    };

    db.transcripts()
        .upsert(video_id, &text, TranscriptSource::AiTranscription, None)
        .await
        .map_err(|e| e.to_string())
}

async fn send_ai_chat_turn(
    db: Database,
    key: AiApiKey,
    video: Video,
    transcript: Option<String>,
    notes: Option<String>,
    history: Vec<ChatMessage>,
    question: String,
) -> Result<ChatMessage, String> {
    db.chat()
        .append(NewChatMessage {
            video_id: video.id.clone(),
            role: ChatRole::User,
            content: question.clone(),
            provider_name: None,
        })
        .await
        .map_err(|e| e.to_string())?;

    let ai = AiClient::new();
    let answer = ai
        .ask_about_video(
            &key,
            &video,
            transcript.as_deref(),
            notes.as_deref(),
            &history,
            &question,
        )
        .await
        .map_err(|e| e.to_string())?;

    db.chat()
        .append(NewChatMessage {
            video_id: video.id,
            role: ChatRole::Assistant,
            content: answer,
            provider_name: Some(key.name),
        })
        .await
        .map_err(|e| e.to_string())
}

async fn search_youtube_with_thumbs(
    query: String,
    language: SearchLanguage,
) -> Result<Vec<YouTubeSearchItem>, String> {
    let client = YouTubeClient::from_env();
    let results = client
        .search_videos_with_fallback(&query, YOUTUBE_SEARCH_LIMIT, language.api_code())
        .await
        .map_err(|err| err.to_string())?;

    let cache = ThumbnailCache::default_local().ok();
    let mut join_set = tokio::task::JoinSet::new();

    for (index, metadata) in results.into_iter().enumerate() {
        let cache_clone = cache.clone();
        join_set.spawn(async move {
            let cached_thumb_path = match (&cache_clone, &metadata.thumbnail_url) {
                (Some(cache), Some(url)) => cache
                    .get_or_download(&metadata.id, url)
                    .await
                    .ok()
                    .map(|path| path.to_string_lossy().into_owned()),
                _ => None,
            };
            (
                index,
                YouTubeSearchItem {
                    metadata,
                    cached_thumb_path,
                },
            )
        });
    }

    let mut ordered = Vec::new();
    while let Some(res) = join_set.join_next().await {
        if let Ok(item) = res {
            ordered.push(item);
        }
    }
    ordered.sort_by_key(|(index, _)| *index);

    Ok(ordered.into_iter().map(|(_, item)| item).collect())
}

async fn save_all_search_results(
    db: Database,
    items: Vec<YouTubeSearchItem>,
    folder_id: Option<i64>,
) -> Result<Vec<Video>, String> {
    let mut saved = Vec::new();
    for item in items {
        if db
            .videos()
            .get_by_id(&item.metadata.id)
            .await
            .map_err(|err| err.to_string())?
            .is_some()
        {
            continue;
        }
        let video = save_search_result(db.clone(), item, folder_id).await?;
        saved.push(video);
    }
    Ok(saved)
}

async fn save_search_result(
    db: Database,
    item: YouTubeSearchItem,
    folder_id: Option<i64>,
) -> Result<Video, String> {
    if let Some(existing) = db
        .videos()
        .get_by_id(&item.metadata.id)
        .await
        .map_err(|err| err.to_string())?
    {
        return Err(format!("vídeo \"{}\" já está salvo.", existing.title));
    }

    let local_thumb_path = match item.cached_thumb_path {
        Some(path) => Some(path),
        None => match (
            &item.metadata.thumbnail_url,
            ThumbnailCache::default_local(),
        ) {
            (Some(thumb_url), Ok(cache)) => cache
                .get_or_download(&item.metadata.id, thumb_url)
                .await
                .ok()
                .map(|path| path.to_string_lossy().into_owned()),
            _ => None,
        },
    };

    let new_video = item.metadata.into_new_video(folder_id, local_thumb_path);
    db.videos()
        .create(new_video)
        .await
        .map_err(|err| err.to_string())
}

async fn ingest_video_url(
    db: Database,
    raw_url: String,
    folder_id: Option<i64>,
    tags: Vec<String>,
    notes: Option<String>,
) -> Result<Video, String> {
    let client = YouTubeClient::from_env();
    let metadata = client
        .fetch_video_by_url(&raw_url)
        .await
        .map_err(|err| err.to_string())?;

    if let Some(existing) = db
        .videos()
        .get_by_id(&metadata.id)
        .await
        .map_err(|err| err.to_string())?
    {
        return Err(format!("vídeo \"{}\" já está salvo.", existing.title));
    }

    let local_thumb_path = match (&metadata.thumbnail_url, ThumbnailCache::default_local()) {
        (Some(thumb_url), Ok(cache)) => cache
            .get_or_download(&metadata.id, thumb_url)
            .await
            .ok()
            .map(|path| path.to_string_lossy().into_owned()),
        _ => None,
    };

    let mut new_video = metadata.into_new_video(folder_id, local_thumb_path);
    new_video.tags = tags;
    new_video.notes = notes;

    db.videos()
        .create(new_video)
        .await
        .map_err(|err| err.to_string())
}

async fn export_library_to_json_file(db: Database) -> Result<JsonExportSummary, String> {
    let export = db.export_library().await.map_err(|e| e.to_string())?;
    let json = export.to_pretty_json().map_err(|e| e.to_string())?;

    let export_dir = dirs::download_dir()
        .or_else(dirs::document_dir)
        .or_else(dirs::home_dir)
        .unwrap_or_else(|| PathBuf::from("."));
    tokio::fs::create_dir_all(&export_dir)
        .await
        .map_err(|e| e.to_string())?;

    let mut path = None;
    for attempt in 0..100u32 {
        let filename = if attempt == 0 {
            format!("vidkatalog-export-{}.json", export.exported_at_unix)
        } else {
            format!(
                "vidkatalog-export-{}-{attempt}.json",
                export.exported_at_unix
            )
        };
        let candidate = export_dir.join(filename);
        let mut opts = std::fs::OpenOptions::new();
        opts.write(true).create_new(true);
        #[cfg(unix)]
        {
            use std::os::unix::fs::OpenOptionsExt;
            opts.mode(0o600);
        }
        match opts.open(&candidate) {
            Ok(mut file) => {
                use std::io::Write;
                file.write_all(json.as_bytes()).map_err(|e| e.to_string())?;
                file.sync_all().map_err(|e| e.to_string())?;
                path = Some(candidate);
                break;
            }
            Err(err) if err.kind() == std::io::ErrorKind::AlreadyExists => continue,
            Err(err) => return Err(err.to_string()),
        }
    }

    let path =
        path.ok_or_else(|| "não foi possível criar arquivo de exportação único".to_string())?;

    Ok(JsonExportSummary {
        path: path.to_string_lossy().into_owned(),
        videos: export.videos.len(),
        catalogs: export.catalogs.len(),
        channels: export.subscribed_channels.len(),
        transcripts: export.transcripts.len(),
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::state::FolderOption;

    #[test]
    fn app_state_transitions_for_filters_channels_and_forms() {
        let (mut app, _) = App::boot();

        assert_eq!(app.active_filter, VideoFilter::All);
        assert_eq!(app.view_mode, ViewMode::Grid);
        assert_eq!(app.search_mode, SearchMode::Local);

        let _ = app.update(Message::SetSearchMode(SearchMode::YouTube));
        assert_eq!(app.search_mode, SearchMode::YouTube);
        assert_eq!(app.search_language, SearchLanguage::All);
        assert_eq!(YOUTUBE_SEARCH_LIMIT, 21);
        assert_eq!(
            app.title(),
            format!("VidKatalog — {}", app.i18n.t("search.title"))
        );

        let preview = YouTubeSearchItem {
            metadata: yt_core::YouTubeVideoMetadata {
                id: "preview12345".to_string(),
                url: "https://www.youtube.com/watch?v=preview12345".to_string(),
                title: "Preview Video".to_string(),
                channel_title: "Rust Channel".to_string(),
                thumbnail_url: None,
                duration: Some("10:00".to_string()),
            },
            cached_thumb_path: None,
        };
        let _ = app.update(Message::PreviewYouTubeResult(preview));
        assert_eq!(app.search_mode, SearchMode::YouTube);
        assert!(app
            .active_playback
            .as_ref()
            .is_some_and(|p| p.preview_item.is_some()));
        assert_eq!(app.title(), "VidKatalog — ▶ Preview Video");

        let _ = app.update(Message::ClosePlayer);
        assert!(app.active_playback.is_none());
        assert_eq!(app.search_mode, SearchMode::YouTube);

        let _ = app.update(Message::SelectSearchLanguage(SearchLanguage::English));
        assert_eq!(app.search_language, SearchLanguage::English);
        assert_eq!(app.search_language.api_code(), Some("en"));

        let _ = app.update(Message::SelectFilter(VideoFilter::Favorites));
        assert_eq!(app.search_mode, SearchMode::Local);
        assert_eq!(app.active_filter, VideoFilter::Favorites);
        assert_eq!(app.title(), "VidKatalog — Favoritos");

        let _ = app.update(Message::SelectChannelFilter(Some("Fireship".to_string())));
        assert_eq!(app.active_channel.as_deref(), Some("Fireship"));
        assert_eq!(app.title(), "VidKatalog — Fireship");

        let _ = app.update(Message::ToggleNewChannelForm);
        assert!(app.show_new_channel_form);
        let _ = app.update(Message::EscapePressed);
        assert!(!app.show_new_channel_form);

        let _ = app.update(Message::ToggleNewFolderForm { parent_id: Some(7) });
        assert!(app.show_new_folder_form);
        assert_eq!(app.new_folder_parent_id, Some(7));

        let _ = app.update(Message::SelectNewFolderParent(FolderOption::root_parent()));
        assert_eq!(app.new_folder_parent_id, None);
    }

    #[test]
    fn modals_including_ai_keys_open_edit_and_dismiss_cleanly() {
        let (mut app, _) = App::boot();
        app.videos.push(Video {
            id: "dQw4w9WgXcQ".to_string(),
            url: "https://www.youtube.com/watch?v=dQw4w9WgXcQ".to_string(),
            title: "Demo".to_string(),
            channel_title: "Channel".to_string(),
            thumbnail_url: None,
            local_thumb_path: None,
            duration: Some("3:33".to_string()),
            is_favorite: false,
            folder_id: None,
            notes: Some("Nota original".to_string()),
            tags: Vec::new(),
            created_at: "2026-12-02 00:00:00".to_string(),
        });

        app.ai_keys.push(AiApiKey {
            id: 42,
            name: "Gemini Pessoal".to_string(),
            provider: AiProvider::Gemini,
            api_key: "AIzaSyDemo12345678".to_string(),
            model: "gemini-2.5-flash".to_string(),
            transcription_model: Some("gemini-2.5-flash".to_string()),
            base_url: None,
            is_default: true,
            created_at: String::new(),
        });

        let _ = app.update(Message::OpenAiKeysModal);
        assert!(matches!(app.active_modal, Some(ActiveModal::AiKeys { .. })));

        let _ = app.update(Message::StartEditAiKey(42));
        if let Some(ActiveModal::AiKeys {
            editing_key_id,
            name_input,
            model_input,
            secret_input,
            ..
        }) = &app.active_modal
        {
            assert_eq!(*editing_key_id, Some(42));
            assert_eq!(name_input, "Gemini Pessoal");
            assert_eq!(model_input, "gemini-2.5-flash");
            assert!(secret_input.is_empty());
        } else {
            panic!("expected editing AiKeys modal");
        }

        let _ = app.update(Message::CancelEditAiKey);
        assert!(matches!(
            app.active_modal,
            Some(ActiveModal::AiKeys {
                editing_key_id: None,
                ..
            })
        ));

        let _ = app.update(Message::AiKeyFormProviderSelected(
            AiProvider::OpenAiCompatible,
        ));
        if let Some(ActiveModal::AiKeys {
            provider,
            model_input,
            transcription_model_input,
            ..
        }) = &app.active_modal
        {
            assert_eq!(*provider, AiProvider::OpenAiCompatible);
            assert_eq!(model_input, "gpt-4o-mini");
            assert_eq!(transcription_model_input, "whisper-1");
        } else {
            panic!("expected AiKeys modal");
        }

        let _ = app.update(Message::EscapePressed);
        assert!(app.active_modal.is_none());

        let _ = app.update(Message::OpenNotesModal("dQw4w9WgXcQ".to_string()));
        assert!(matches!(
            app.active_modal,
            Some(ActiveModal::EditNotes { .. })
        ));
        let _ = app.update(Message::SaveNotesModal);
        assert!(app.active_modal.is_none());
        assert_eq!(app.videos[0].notes.as_deref(), Some("Nota original"));
    }

    #[test]
    fn player_fullscreen_notes_transcript_tab_and_timestamp_transitions() {
        let (mut app, _) = App::boot();
        app.videos.push(Video {
            id: "dQw4w9WgXcQ".to_string(),
            url: "https://www.youtube.com/watch?v=dQw4w9WgXcQ".to_string(),
            title: "Demo".to_string(),
            channel_title: "Channel".to_string(),
            thumbnail_url: None,
            local_thumb_path: None,
            duration: Some("3:33".to_string()),
            is_favorite: false,
            folder_id: None,
            notes: Some("Nota inicial".to_string()),
            tags: Vec::new(),
            created_at: "2026-12-01 00:00:00".to_string(),
        });

        let _ = app.update(Message::PlayVideo("dQw4w9WgXcQ".to_string()));
        {
            let playback = app.active_playback.as_ref().unwrap();
            assert!(!playback.is_fullscreen);
            assert!(playback.show_notes_panel);
            assert_eq!(playback.side_panel_tab, SidePanelTab::Notes);
            assert_eq!(playback.notes_content.text().trim(), "Nota inicial");
            assert!(!playback.notes_dirty);
        }

        let _ = app.update(Message::SelectSidePanelTab(SidePanelTab::Transcript));
        assert_eq!(
            app.active_playback.as_ref().unwrap().side_panel_tab,
            SidePanelTab::Transcript
        );

        let _ = app.update(Message::TranscriptReady {
            video_id: "dQw4w9WgXcQ".to_string(),
            result: Err("HTTP 429: Too Many Requests".to_string()),
        });
        assert_eq!(
            app.active_playback
                .as_ref()
                .unwrap()
                .transcript_error
                .as_deref(),
            Some("HTTP 429: Too Many Requests")
        );
        assert!(app.banner.as_ref().is_some_and(|b| b.is_error));

        let _ = app.update(Message::TranscriptReady {
            video_id: "dQw4w9WgXcQ".to_string(),
            result: Ok(VideoTranscript {
                video_id: "dQw4w9WgXcQ".to_string(),
                content: "[00:00] Olá pessoal\n[00:05] Segunda linha".to_string(),
                source: TranscriptSource::YouTubeSubtitles,
                language: Some("pt".to_string()),
                updated_at: String::new(),
            }),
        });
        {
            let playback = app.active_playback.as_ref().unwrap();
            assert!(playback.transcript_error.is_none());
            assert_eq!(playback.subtitle_cues.len(), 2);
            assert!(playback.show_subtitles);
        }
        let _ = app.update(Message::PlayerToggleSubtitles);
        assert!(!app.active_playback.as_ref().unwrap().show_subtitles);
        let _ = app.update(Message::PlayerToggleSubtitles);
        assert!(app.active_playback.as_ref().unwrap().show_subtitles);

        let _ = app.update(Message::InsertTimestampNote);
        {
            let playback = app.active_playback.as_ref().unwrap();
            assert!(playback.notes_dirty);
            assert!(playback.notes_content.text().contains("[00:00]"));
        }

        let _ = app.update(Message::SaveVideoNotes);
        assert!(!app.active_playback.as_ref().unwrap().notes_dirty);
        assert!(app.videos[0].notes.as_deref().unwrap().contains("[00:00]"));

        // Enter fullscreen -> Escape exits fullscreen first, second Escape closes player
        let _ = app.update(Message::PlayerToggleFullscreen);
        assert!(app.active_playback.as_ref().unwrap().is_fullscreen);

        let _ = app.update(Message::EscapePressed);
        assert!(app.active_playback.is_some());
        assert!(!app.active_playback.as_ref().unwrap().is_fullscreen);

        let _ = app.update(Message::EscapePressed);
        assert!(app.active_playback.is_none());
    }

    #[test]
    fn download_modal_transitions() {
        let (mut app, _) = App::boot();
        app.videos.push(Video {
            id: "dQw4w9WgXcQ".to_string(),
            url: "https://www.youtube.com/watch?v=dQw4w9WgXcQ".to_string(),
            title: "Demo".to_string(),
            channel_title: "Channel".to_string(),
            thumbnail_url: None,
            local_thumb_path: None,
            duration: Some("3:33".to_string()),
            is_favorite: false,
            folder_id: None,
            notes: None,
            tags: Vec::new(),
            created_at: "2026-12-02 00:00:00".to_string(),
        });

        let _ = app.update(Message::OpenDownloadModal("dQw4w9WgXcQ".to_string()));
        assert!(matches!(
            app.active_modal,
            Some(ActiveModal::DownloadVideo {
                quality: DownloadQuality::Medium,
                ..
            })
        ));

        let _ = app.update(Message::DownloadQualitySelected(DownloadQuality::High));
        assert!(matches!(
            app.active_modal,
            Some(ActiveModal::DownloadVideo {
                quality: DownloadQuality::High,
                ..
            })
        ));

        let _ = app.update(Message::CloseModal);
        assert!(app.active_modal.is_none());

        // Settings popup toggles and auto-closes when opening AI Keys or Help
        assert!(!app.settings_menu_open);
        let _ = app.update(Message::ToggleSettingsMenu);
        assert!(app.settings_menu_open);
        let _ = app.update(Message::OpenHelpModal);
        assert!(!app.settings_menu_open);
        assert!(matches!(app.active_modal, Some(ActiveModal::Help)));
        let _ = app.update(Message::EscapePressed);
        assert!(app.active_modal.is_none());
    }

    #[test]
    fn phase4_youtube_search_save_preview_promotion_and_clear() {
        let (mut app, _) = App::boot();
        app.folders.push(Folder {
            id: 10,
            name: "Estudos".to_string(),
            parent_id: None,
            icon: "folder".to_string(),
            position: 0,
            created_at: String::new(),
        });

        let _ = app.update(Message::SelectFilter(VideoFilter::Folder(10)));
        let _ = app.update(Message::SetSearchMode(SearchMode::YouTube));
        assert_eq!(app.search_mode, SearchMode::YouTube);
        assert_eq!(app.youtube_save_catalog_id, Some(10));

        let _ = app.update(Message::SearchChanged("rust iced".to_string()));
        let item = YouTubeSearchItem {
            metadata: yt_core::YouTubeVideoMetadata {
                id: "dQw4w9WgXcQ".to_string(),
                url: "https://www.youtube.com/watch?v=dQw4w9WgXcQ".to_string(),
                title: "Rust Iced Architecture".to_string(),
                channel_title: "Rust Lab".to_string(),
                thumbnail_url: None,
                duration: Some("12:30".to_string()),
            },
            cached_thumb_path: None,
        };

        // Search finished populates results
        let _ = app.update(Message::YouTubeSearchFinished(Ok(vec![item.clone()])));
        assert!(!app.youtube_searching);
        assert_eq!(app.youtube_results.len(), 1);

        // Preview unsaved result -> Save -> YouTubeResultSaved promotes playback to saved library video
        let _ = app.update(Message::PreviewYouTubeResult(item.clone()));
        assert!(app
            .active_playback
            .as_ref()
            .is_some_and(|p| p.preview_item.is_some() && p.preview_video.is_some()));

        let saved_video = Video {
            id: "dQw4w9WgXcQ".to_string(),
            url: item.metadata.url.clone(),
            title: item.metadata.title.clone(),
            channel_title: item.metadata.channel_title.clone(),
            thumbnail_url: None,
            local_thumb_path: None,
            duration: Some("12:30".to_string()),
            is_favorite: false,
            folder_id: Some(10),
            notes: None,
            tags: Vec::new(),
            created_at: String::new(),
        };
        let _ = app.update(Message::YouTubeResultSaved {
            video_id: "dQw4w9WgXcQ".to_string(),
            result: Ok(saved_video),
        });
        assert_eq!(app.videos.len(), 1);
        assert!(app
            .active_playback
            .as_ref()
            .is_some_and(|p| p.preview_item.is_none() && p.preview_video.is_none()));

        // Search error sets error banner
        let _ = app.update(Message::YouTubeSearchFinished(Err(
            "Quota exceeded".to_string()
        )));
        assert!(app.banner.as_ref().is_some_and(|b| b.is_error));

        // ClearSearch in YouTube mode clears both query and results
        let _ = app.update(Message::ClearSearch);
        assert!(app.search_query.is_empty());
        assert!(app.youtube_results.is_empty());
    }

    #[test]
    fn phase4_add_url_modal_notes_sync_and_external_open_feedback() {
        let (mut app, _) = App::boot();
        app.folders.push(Folder {
            id: 5,
            name: "Tutoriais".to_string(),
            parent_id: None,
            icon: "folder".to_string(),
            position: 0,
            created_at: String::new(),
        });
        app.videos.push(Video {
            id: "vid12345678".to_string(),
            url: "https://www.youtube.com/watch?v=vid12345678".to_string(),
            title: "Tutorial".to_string(),
            channel_title: "Dev".to_string(),
            thumbnail_url: None,
            local_thumb_path: None,
            duration: Some("5:00".to_string()),
            is_favorite: false,
            folder_id: Some(5),
            notes: Some("Nota antiga".to_string()),
            tags: Vec::new(),
            created_at: String::new(),
        });

        // Open Add URL modal while inside Folder(5) pre-selects catalog 5
        let _ = app.update(Message::SelectFilter(VideoFilter::Folder(5)));
        let _ = app.update(Message::OpenAddUrlModal);
        assert!(matches!(
            app.active_modal,
            Some(ActiveModal::AddUrl {
                target_catalog_id: Some(5),
                ..
            })
        ));

        let _ = app.update(Message::ModalUrlChanged(
            "https://youtu.be/dQw4w9WgXcQ".to_string(),
        ));
        let _ = app.update(Message::ModalTagsChanged("#rust, gui".to_string()));
        let _ = app.update(Message::ModalCatalogSelected(FolderOption::unfiled()));
        if let Some(ActiveModal::AddUrl {
            url_input,
            target_catalog_id,
            tags_input,
            ..
        }) = &app.active_modal
        {
            assert_eq!(url_input, "https://youtu.be/dQw4w9WgXcQ");
            assert_eq!(*target_catalog_id, None);
            assert_eq!(tags_input, "#rust, gui");
        } else {
            panic!("expected AddUrl modal");
        }
        let _ = app.update(Message::CloseModal);
        assert!(app.active_modal.is_none());

        // Edit notes modal syncs both library video and active player notes
        let _ = app.update(Message::PlayVideo("vid12345678".to_string()));
        let _ = app.update(Message::OpenNotesModal("vid12345678".to_string()));
        let _ = app.update(Message::NotesModalAction(text_editor::Action::Edit(
            text_editor::Edit::Paste(Arc::new(" — atualizada".to_string())),
        )));
        let _ = app.update(Message::SaveNotesModal);
        assert!(app.videos[0]
            .notes
            .as_deref()
            .unwrap()
            .contains("atualizada"));
        assert!(app
            .active_playback
            .as_ref()
            .unwrap()
            .notes_content
            .text()
            .contains("atualizada"));

        // External browser open result handling
        let _ = app.update(Message::ExternalOpenFinished(Err(
            "xdg-open missing".to_string()
        )));
        assert!(app
            .banner
            .as_ref()
            .is_some_and(|b| b.is_error && b.message.contains("xdg-open missing")));
        let _ = app.update(Message::DismissBanner);
        assert!(app.banner.is_none());
    }

    #[test]
    fn settings_language_youtube_key_download_and_json_export_transitions() {
        let (mut app, _) = App::boot();
        app.videos.push(Video {
            id: "dQw4w9WgXcQ".to_string(),
            url: "https://www.youtube.com/watch?v=dQw4w9WgXcQ".to_string(),
            title: "Demo".to_string(),
            channel_title: "Chan".to_string(),
            thumbnail_url: None,
            local_thumb_path: None,
            duration: None,
            is_favorite: false,
            folder_id: None,
            notes: None,
            tags: Vec::new(),
            created_at: String::new(),
        });

        // Escape closes Settings popup first
        let _ = app.update(Message::ToggleSettingsMenu);
        assert!(app.settings_menu_open);
        let _ = app.update(Message::EscapePressed);
        assert!(!app.settings_menu_open);

        // Open Language modal closes Settings popup
        let _ = app.update(Message::ToggleSettingsMenu);
        let _ = app.update(Message::OpenLanguageModal);
        assert!(!app.settings_menu_open);
        assert!(matches!(app.active_modal, Some(ActiveModal::Language)));
        let _ = app.update(Message::CloseModal);

        // Open YouTube API Key modal and edit input
        let _ = app.update(Message::ToggleSettingsMenu);
        let _ = app.update(Message::OpenYouTubeApiKeyModal);
        assert!(!app.settings_menu_open);
        let _ = app.update(Message::YouTubeApiKeyInputChanged(
            "AIzaTest123".to_string(),
        ));
        assert!(matches!(
            &app.active_modal,
            Some(ActiveModal::YouTubeApiKey { key_input }) if key_input == "AIzaTest123"
        ));
        let _ = app.update(Message::CloseModal);

        // Export JSON without DB reports error; Exported Ok/Err resets flag
        let _ = app.update(Message::ExportLibraryJson);
        assert!(app.banner.as_ref().is_some_and(|b| b.is_error));
        app.is_exporting_json = true;
        let _ = app.update(Message::LibraryJsonExported(Ok(JsonExportSummary {
            path: "/tmp/export.json".to_string(),
            videos: 3,
            catalogs: 2,
            channels: 1,
            transcripts: 1,
        })));
        assert!(!app.is_exporting_json);
        assert!(app
            .banner
            .as_ref()
            .is_some_and(|b| !b.is_error && b.message.contains("/tmp/export.json")));

        // Download modal dir change + finished Ok/Err
        let _ = app.update(Message::OpenDownloadModal("dQw4w9WgXcQ".to_string()));
        let _ = app.update(Message::DownloadDirChanged("/tmp/downloads".to_string()));
        assert_eq!(app.last_download_dir, "/tmp/downloads");

        let _ = app.update(Message::VideoDownloadFinished(Ok(
            yt_core::DownloadedVideo {
                video_id: "dQw4w9WgXcQ".to_string(),
                path: PathBuf::from("/tmp/downloads/demo.mp4"),
                quality: DownloadQuality::High,
                size_bytes: 2048,
            },
        )));
        assert!(matches!(
            &app.active_modal,
            Some(ActiveModal::DownloadVideo {
                is_downloading: false,
                completed_path: Some(p),
                completed_size_bytes: Some(2048),
                error: None,
                ..
            }) if p == "/tmp/downloads/demo.mp4"
        ));

        let _ = app.update(Message::VideoDownloadFinished(Err(
            "yt-dlp failed".to_string()
        )));
        assert!(matches!(
            &app.active_modal,
            Some(ActiveModal::DownloadVideo {
                is_downloading: false,
                error: Some(err),
                ..
            }) if err == "yt-dlp failed"
        ));
    }

    #[test]
    fn ai_chat_tags_delete_playback_and_library_reload_cleanup() {
        let (mut app, _) = App::boot();
        app.folders.push(Folder {
            id: 1,
            name: "Rust".to_string(),
            parent_id: None,
            icon: "folder".to_string(),
            position: 0,
            created_at: String::new(),
        });
        app.videos.push(Video {
            id: "v_play_1".to_string(),
            url: "https://www.youtube.com/watch?v=v_play_1".to_string(),
            title: "Playing Video".to_string(),
            channel_title: "Rust Channel".to_string(),
            thumbnail_url: None,
            local_thumb_path: None,
            duration: None,
            is_favorite: false,
            folder_id: Some(1),
            notes: None,
            tags: vec!["rust".to_string()],
            created_at: String::new(),
        });

        let _ = app.update(Message::PlayVideo("v_play_1".to_string()));
        let _ = app.update(Message::VideoContextLoaded {
            video_id: "v_play_1".to_string(),
            transcript: Some(VideoTranscript {
                video_id: "v_play_1".to_string(),
                content: "[00:01] Hello".to_string(),
                source: TranscriptSource::YouTubeSubtitles,
                language: Some("en".to_string()),
                updated_at: String::new(),
            }),
            chat_history: vec![ChatMessage {
                id: 1,
                video_id: "v_play_1".to_string(),
                role: ChatRole::User,
                content: "Hi".to_string(),
                provider_name: None,
                created_at: String::new(),
            }],
        });
        {
            let pb = app.active_playback.as_ref().unwrap();
            assert_eq!(pb.subtitle_cues.len(), 1);
            assert_eq!(pb.chat_history.len(), 1);
        }

        // ChatReplyReceived appends assistant reply and clears loading flag
        app.active_playback.as_mut().unwrap().is_chat_loading = true;
        let _ = app.update(Message::ChatReplyReceived {
            video_id: "v_play_1".to_string(),
            result: Ok(ChatMessage {
                id: 2,
                video_id: "v_play_1".to_string(),
                role: ChatRole::Assistant,
                content: "Summary".to_string(),
                provider_name: Some("Gemini".to_string()),
                created_at: String::new(),
            }),
        });
        assert!(!app.active_playback.as_ref().unwrap().is_chat_loading);
        assert_eq!(app.active_playback.as_ref().unwrap().chat_history.len(), 2);

        // Deleting currently playing video closes player and removes video
        let _ = app.update(Message::DeleteVideo("v_play_1".to_string()));
        assert!(app.active_playback.is_none());
        assert!(app.videos.is_empty());

        // LibraryReloaded cleans up dangling active_filter, youtube_save_catalog_id, and active_tag
        app.active_filter = VideoFilter::Folder(999);
        app.youtube_save_catalog_id = Some(999);
        app.active_tag = Some("orphan-tag".to_string());
        let _ = app.update(Message::LibraryReloaded(Ok(LibrarySnapshot {
            folders: Vec::new(),
            videos: Vec::new(),
            channels: Vec::new(),
            ai_keys: Vec::new(),
        })));
        assert_eq!(app.active_filter, VideoFilter::All);
        assert_eq!(app.youtube_save_catalog_id, None);
        assert_eq!(app.active_tag, None);
    }

    #[test]
    fn vidkatalog_window_icon_and_branding_are_consistent() {
        let icon = iced::window::icon::from_file_data(
            include_bytes!("../../../assets/vidkatalog.png"),
            None,
        );
        assert!(
            icon.is_ok(),
            "embedded assets/vidkatalog.png must decode cleanly as a window icon"
        );

        let (app, _) = App::boot();
        assert_eq!(app.theme().to_string(), "VidKatalog Dark");
        assert!(app.title().starts_with("VidKatalog — "));
    }

    #[tokio::test]
    async fn legacy_data_migration_copies_once_and_never_overwrites_existing_files() {
        let base = std::env::temp_dir().join(format!(
            "vidkatalog_legacy_migration_qa_{}",
            std::process::id()
        ));
        let legacy_dir = base.join("beyond-youtube");
        let new_dir = base.join("vidkatalog");
        let _ = tokio::fs::remove_dir_all(&base).await;
        tokio::fs::create_dir_all(&new_dir).await.unwrap();

        // Missing legacy directory is a safe no-op
        assert!(!migrate_legacy_data_between(&legacy_dir, &new_dir).await);

        // Populate legacy directory with DB, WAL, API key, and saved language
        tokio::fs::create_dir_all(&legacy_dir).await.unwrap();
        tokio::fs::write(legacy_dir.join(DB_FILE_NAME), b"legacy-db")
            .await
            .unwrap();
        tokio::fs::write(legacy_dir.join("library.db-wal"), b"legacy-wal")
            .await
            .unwrap();
        tokio::fs::write(legacy_dir.join("youtube_api_key.txt"), b"AIzaLegacyKey")
            .await
            .unwrap();
        tokio::fs::write(legacy_dir.join("language.txt"), b"en")
            .await
            .unwrap();

        assert!(migrate_legacy_data_between(&legacy_dir, &new_dir).await);
        assert_eq!(
            tokio::fs::read(new_dir.join(DB_FILE_NAME)).await.unwrap(),
            b"legacy-db"
        );
        assert_eq!(
            tokio::fs::read(new_dir.join("library.db-wal"))
                .await
                .unwrap(),
            b"legacy-wal"
        );
        assert_eq!(
            tokio::fs::read(new_dir.join("youtube_api_key.txt"))
                .await
                .unwrap(),
            b"AIzaLegacyKey"
        );
        assert_eq!(
            tokio::fs::read(new_dir.join("language.txt")).await.unwrap(),
            b"en"
        );

        // Subsequent runs must NOT overwrite existing user files in new_dir
        tokio::fs::write(new_dir.join(DB_FILE_NAME), b"updated-db")
            .await
            .unwrap();
        tokio::fs::write(new_dir.join("language.txt"), b"pt-BR")
            .await
            .unwrap();
        assert!(!migrate_legacy_data_between(&legacy_dir, &new_dir).await);
        assert_eq!(
            tokio::fs::read(new_dir.join(DB_FILE_NAME)).await.unwrap(),
            b"updated-db"
        );
        assert_eq!(
            tokio::fs::read(new_dir.join("language.txt")).await.unwrap(),
            b"pt-BR"
        );

        // Even if new_dir already has library.db, missing youtube_api_key.txt still migrates
        tokio::fs::remove_file(new_dir.join("youtube_api_key.txt"))
            .await
            .unwrap();
        assert!(migrate_legacy_data_between(&legacy_dir, &new_dir).await);
        assert_eq!(
            tokio::fs::read(new_dir.join("youtube_api_key.txt"))
                .await
                .unwrap(),
            b"AIzaLegacyKey"
        );
        assert_eq!(
            tokio::fs::read(new_dir.join(DB_FILE_NAME)).await.unwrap(),
            b"updated-db"
        );

        let _ = tokio::fs::remove_dir_all(&base).await;
    }

    #[test]
    fn sec02_external_open_validators_block_dangerous_urls_and_paths() {
        assert_eq!(
            validate_external_youtube_url("https://youtu.be/dQw4w9WgXcQ?t=10").unwrap(),
            "https://www.youtube.com/watch?v=dQw4w9WgXcQ"
        );
        for dangerous_url in [
            "file:///etc/passwd",
            "javascript:alert(1)",
            "--exec=id",
            "/bin/sh",
            "https://evil.example/watch?v=dQw4w9WgXcQ",
        ] {
            assert!(
                validate_external_youtube_url(dangerous_url).is_err(),
                "must reject external URL: {dangerous_url}"
            );
        }

        // OpenLocalPath rejects URI schemes, null bytes, non-existent paths, and scripts/executables.
        assert!(validate_local_open_path("file:///etc/passwd").is_err());
        assert!(validate_local_open_path("https://example.com").is_err());
        assert!(validate_local_open_path("/tmp/nope\0bad").is_err());

        let tmp = std::env::temp_dir().join(format!("vidkatalog_sec02_{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&tmp);
        std::fs::create_dir_all(&tmp).unwrap();
        let script = tmp.join("payload.sh");
        let video = tmp.join("lesson.mp4");
        std::fs::write(&script, b"#!/bin/sh\n").unwrap();
        std::fs::write(&video, b"mp4").unwrap();

        assert!(validate_local_open_path(tmp.to_str().unwrap()).is_ok());
        assert!(validate_local_open_path(video.to_str().unwrap()).is_ok());
        assert!(validate_local_open_path(script.to_str().unwrap()).is_err());

        let _ = std::fs::remove_dir_all(&tmp);
    }

    #[test]
    fn splash_screen_waits_for_both_db_and_timer_and_allows_dismiss_once_ready() {
        // Case 1: Timer finishes before DB -> stays visible until DB finishes
        let (mut app, _) = App::boot();
        assert!(app.show_splash);
        assert!(!app.db_initialized);
        assert!(!app.splash_timer_done);

        let _ = app.update(Message::DismissSplash);
        assert!(app.show_splash, "cannot dismiss splash before DB init");

        let _ = app.update(Message::SplashMinDurationElapsed);
        assert!(app.splash_timer_done);
        assert!(app.show_splash, "must wait for DB ready");

        let _ = app.update(Message::DatabaseReady(Err("mock".to_string())));
        assert!(app.db_initialized);
        assert!(
            !app.show_splash,
            "splash closes once both timer and DB complete"
        );

        // Case 2: DB finishes before timer -> allows early click/Esc dismiss or closes on timer
        let (mut app2, _) = App::boot();
        let _ = app2.update(Message::DatabaseReady(Err("mock".to_string())));
        assert!(app2.db_initialized);
        assert!(
            app2.show_splash,
            "holds splash until minimum duration elapses"
        );

        let _ = app2.update(Message::SplashTick);
        assert!(app2.splash_progress >= 0.08 && app2.splash_progress <= 1.0);

        let _ = app2.update(Message::DismissSplash);
        assert!(!app2.show_splash, "click dismisses splash once DB is ready");

        // Case 3: Escape dismisses splash when DB is ready
        let (mut app3, _) = App::boot();
        let _ = app3.update(Message::DatabaseReady(Err("mock".to_string())));
        let _ = app3.update(Message::EscapePressed);
        assert!(!app3.show_splash);

        // Window resize updates responsive grid column width safely
        assert_eq!(responsive_grid_columns(app3.window_width), 3);
        let _ = app3.update(Message::WindowResized(1024.0));
        assert_eq!(responsive_grid_columns(app3.window_width), 2);
        let _ = app3.update(Message::WindowResized(780.0));
        assert_eq!(responsive_grid_columns(app3.window_width), 1);
        let _ = app3.update(Message::WindowResized(f32::NAN));
        assert_eq!(responsive_grid_columns(app3.window_width), 1);
    }

    #[test]
    fn multi_video_selection_and_bulk_delete_workflow() {
        let (mut app, _) = App::boot();
        app.show_splash = false;
        app.videos.push(Video {
            id: "sel_vid_001".to_string(),
            url: "https://www.youtube.com/watch?v=sel_vid_001".to_string(),
            title: "Why React isn&#39;t &quot;dead&quot;".to_string(),
            channel_title: "Dev &amp; Co".to_string(),
            thumbnail_url: None,
            local_thumb_path: None,
            duration: Some("5:00".to_string()),
            is_favorite: false,
            folder_id: None,
            notes: None,
            tags: vec!["react".to_string()],
            created_at: "2026-12-04 00:00:00".to_string(),
        });
        app.videos.push(Video {
            id: "sel_vid_002".to_string(),
            url: "https://www.youtube.com/watch?v=sel_vid_002".to_string(),
            title: "Rust Async".to_string(),
            channel_title: "Rustacean".to_string(),
            thumbnail_url: None,
            local_thumb_path: None,
            duration: Some("8:00".to_string()),
            is_favorite: true,
            folder_id: None,
            notes: None,
            tags: vec!["rust".to_string()],
            created_at: "2026-12-04 00:00:01".to_string(),
        });
        app.videos.push(Video {
            id: "sel_vid_003".to_string(),
            url: "https://www.youtube.com/watch?v=sel_vid_003".to_string(),
            title: "SQLite WAL".to_string(),
            channel_title: "DB Weekly".to_string(),
            thumbnail_url: None,
            local_thumb_path: None,
            duration: Some("12:00".to_string()),
            is_favorite: false,
            folder_id: None,
            notes: None,
            tags: vec!["sqlite".to_string()],
            created_at: "2026-12-04 00:00:02".to_string(),
        });

        // Window title decodes HTML entities for already-saved videos
        let _ = app.update(Message::PlayVideo("sel_vid_001".to_string()));
        assert_eq!(app.title(), "VidKatalog — ▶ Why React isn't \"dead\"");
        let _ = app.update(Message::ClosePlayer);

        // Enter selection mode, toggle, select all visible, clear, and Esc exit
        let _ = app.update(Message::ToggleSelectionMode);
        assert!(app.selection_mode);
        let _ = app.update(Message::SelectAllVisibleVideos);
        assert_eq!(app.selected_video_ids.len(), 3);
        let _ = app.update(Message::ClearVideoSelection);
        assert!(app.selected_video_ids.is_empty());
        let _ = app.update(Message::EscapePressed);
        assert!(!app.selection_mode);

        // Select 2 videos and bulk delete them optimistically
        let _ = app.update(Message::ToggleVideoSelection("sel_vid_001".to_string()));
        let _ = app.update(Message::ToggleVideoSelection("sel_vid_003".to_string()));
        assert!(app.selection_mode);
        assert_eq!(app.selected_video_ids.len(), 2);

        let _ = app.update(Message::DeleteSelectedVideos);
        assert!(!app.selection_mode);
        assert!(app.selected_video_ids.is_empty());
        assert_eq!(app.videos.len(), 1);
        assert_eq!(app.videos[0].id, "sel_vid_002");
    }
}
