use std::path::PathBuf;
use std::sync::Arc;
use std::time::Duration;

use iced::widget::{column, container, image, operation, row, text_editor, Id};
use iced::{clipboard, keyboard, time, window, Element, Length, Subscription, Task, Theme};
use yt_core::{
    parse_tags_input, resolve_stream_url, Channel, Folder, NewChannel, NewFolder, ThumbnailCache,
    Video, VideoFilter, YouTubeClient,
};
use yt_db::Database;

use crate::components::{header, player_view, sidebar, workspace};
use crate::message::{DatabaseLoaded, LibrarySnapshot, Message};
use crate::player::{format_timestamp, VideoPlayer};
use crate::state::{
    active_section_title, build_channel_list, build_folder_tree, collect_tag_counts,
    folder_breadcrumb, folder_options, is_channel_subscribed, parent_folder_options,
    visible_videos, StatusBanner, ViewMode,
};
use crate::theme;

const APP_DATA_DIR: &str = "beyond-youtube";
const DB_FILE_NAME: &str = "library.db";
const PLAYER_TICK_MS: u64 = 33;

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

struct ActivePlayback {
    video_id: String,
    player: Option<VideoPlayer>,
    frame: Option<image::Handle>,
    is_loading: bool,
    is_fullscreen: bool,
    show_notes_panel: bool,
    notes_content: text_editor::Content,
    notes_dirty: bool,
    error: Option<String>,
}

pub struct App {
    db: Option<Database>,
    db_display_path: String,
    folders: Vec<Folder>,
    channels: Vec<Channel>,
    videos: Vec<Video>,
    active_filter: VideoFilter,
    active_channel: Option<String>,
    active_tag: Option<String>,
    search_query: String,
    view_mode: ViewMode,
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
    banner: Option<StatusBanner>,
}

impl App {
    pub fn boot() -> (Self, Task<Message>) {
        let app = Self {
            db: None,
            db_display_path: "Conectando...".to_string(),
            folders: Vec::new(),
            channels: Vec::new(),
            videos: Vec::new(),
            active_filter: VideoFilter::All,
            active_channel: None,
            active_tag: None,
            search_query: String::new(),
            view_mode: ViewMode::Grid,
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
            banner: None,
        };

        (
            app,
            Task::perform(initialize_database(), Message::DatabaseReady),
        )
    }

    pub fn title(&self) -> String {
        if let Some(playback) = &self.active_playback {
            if let Some(video) = self.videos.iter().find(|v| v.id == playback.video_id) {
                return format!("BeyondYouTube — ▶ {}", video.title);
            }
        }
        let section = active_section_title(
            &self.folders,
            self.active_filter,
            self.active_channel.as_deref(),
        );
        format!("BeyondYouTube — {section}")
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
                "n" | "N" => Some(Message::FocusQuickIngest),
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

        if has_active_player {
            Subscription::batch([
                keys,
                time::every(Duration::from_millis(PLAYER_TICK_MS)).map(|_| Message::PlayerTick),
            ])
        } else {
            keys
        }
    }

    pub fn update(&mut self, message: Message) -> Task<Message> {
        match message {
            Message::DatabaseReady(Ok(loaded)) => {
                self.db = Some(loaded.db);
                self.db_display_path = loaded.db_display_path;
                self.folders = loaded.snapshot.folders;
                self.videos = loaded.snapshot.videos;
                self.channels = loaded.snapshot.channels;
                Task::none()
            }
            Message::DatabaseReady(Err(err)) => {
                self.db_display_path = "Erro ao abrir banco".to_string();
                self.set_error(format!("Falha ao inicializar SQLite: {err}"));
                Task::none()
            }
            Message::LibraryReloaded(Ok(snapshot)) => {
                self.folders = snapshot.folders;
                self.videos = snapshot.videos;
                self.channels = snapshot.channels;
                if let VideoFilter::Folder(id) = self.active_filter {
                    if !self.folders.iter().any(|folder| folder.id == id) {
                        self.active_filter = VideoFilter::All;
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

            Message::SelectFilter(filter) => {
                let exit_fs = self.close_playback_and_exit_fullscreen();
                self.active_filter = filter;
                self.active_channel = None;
                exit_fs
            }
            Message::SelectChannelFilter(channel) => {
                let exit_fs = self.close_playback_and_exit_fullscreen();
                self.active_channel = channel;
                exit_fs
            }
            Message::SelectTagFilter(tag) => {
                let exit_fs = self.close_playback_and_exit_fullscreen();
                self.active_tag = tag;
                exit_fs
            }
            Message::SearchChanged(query) => {
                self.search_query = query;
                Task::none()
            }
            Message::ClearSearch => {
                self.search_query.clear();
                Task::none()
            }
            Message::SetViewMode(mode) => {
                self.view_mode = mode;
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
                self.active_channel = None;
                self.active_filter = VideoFilter::Folder(folder.id);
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

            // Embedded Player + Notes + Fullscreen
            Message::PlayVideo(video_id) => {
                let Some(video) = self.videos.iter().find(|v| v.id == video_id) else {
                    return Task::none();
                };
                let url = video.url.clone();
                let initial_notes = video.notes.as_deref().unwrap_or_default();

                self.editing_tags_video_id = None;
                self.tag_input.clear();
                self.active_playback = Some(ActivePlayback {
                    video_id: video_id.clone(),
                    player: None,
                    frame: None,
                    is_loading: true,
                    is_fullscreen: false,
                    show_notes_panel: true,
                    notes_content: text_editor::Content::with_text(initial_notes),
                    notes_dirty: false,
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

            Message::FocusQuickIngest => {
                let exit_fs = self.close_playback_and_exit_fullscreen();
                Task::batch([exit_fs, operation::focus(quick_url_input_id())])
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
                    ingest_video_url(db, raw_url, target_folder),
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
                if self.editing_tags_video_id.is_some() {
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
        // True full-bleed fullscreen player mode (hides top bar and sidebar)
        if let Some(playback) = &self.active_playback {
            if playback.is_fullscreen {
                if let Some(player_el) = self.player_element(playback) {
                    return player_el;
                }
            }
        }

        let folder_tree = build_folder_tree(&self.folders, &self.videos);
        let channel_list = build_channel_list(&self.channels, &self.videos);
        let parent_options = parent_folder_options(&folder_tree);
        let favorites_count = self.videos.iter().filter(|v| v.is_favorite).count();
        let unfiled_count = self.videos.iter().filter(|v| v.folder_id.is_none()).count();

        let top_bar = header::view(header::HeaderProps {
            db_display_path: &self.db_display_path,
            db_connected: self.db.is_some(),
            search_query: &self.search_query,
            total_videos: self.videos.len(),
            is_ingesting: self.is_ingesting,
        });

        let left_sidebar = sidebar::view(sidebar::SidebarProps {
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
            .unwrap_or_else(|| self.workspace_element());

        let body = row![left_sidebar, main_area]
            .width(Length::Fill)
            .height(Length::Fill);

        container(
            column![top_bar, body]
                .width(Length::Fill)
                .height(Length::Fill),
        )
        .width(Length::Fill)
        .height(Length::Fill)
        .style(theme::app_root_style)
        .into()
    }

    fn player_element<'a>(&'a self, playback: &'a ActivePlayback) -> Option<Element<'a, Message>> {
        let video = self.videos.iter().find(|v| v.id == playback.video_id)?;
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

        Some(player_view::view(player_view::PlayerViewProps {
            video,
            catalog_name,
            is_channel_subscribed: is_channel_subscribed(&self.channels, &video.channel_title),
            frame: playback.frame.as_ref(),
            is_loading: playback.is_loading,
            is_playing,
            is_muted,
            is_fullscreen: playback.is_fullscreen,
            show_notes_panel: playback.show_notes_panel,
            notes_content: &playback.notes_content,
            notes_dirty: playback.notes_dirty,
            volume,
            position_secs,
            duration_secs,
            error: playback.error.as_deref(),
            editing_tags: self.editing_tags_video_id.as_deref() == Some(video.id.as_str()),
            tag_input: &self.tag_input,
        }))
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
            breadcrumb,
            section_title,
            active_filter: self.active_filter,
            active_channel: self.active_channel.as_deref(),
            active_tag: self.active_tag.as_deref(),
            all_tags,
            view_mode: self.view_mode,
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

async fn initialize_database() -> Result<DatabaseLoaded, String> {
    let db_path = resolve_db_path();
    if let Some(parent) = db_path.parent() {
        tokio::fs::create_dir_all(parent)
            .await
            .map_err(|err| err.to_string())?;
    }

    let db = Database::connect_file(&db_path)
        .await
        .map_err(|err| err.to_string())?;
    let snapshot = load_library_snapshot(db.clone()).await?;

    let display = db_path
        .file_name()
        .and_then(|name| name.to_str())
        .map(|name| format!("~/{APP_DATA_DIR}/{name}"))
        .unwrap_or_else(|| db_path.display().to_string());

    Ok(DatabaseLoaded {
        db,
        db_display_path: display,
        snapshot,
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

    Ok(LibrarySnapshot {
        folders,
        videos,
        channels,
    })
}

async fn ingest_video_url(
    db: Database,
    raw_url: String,
    folder_id: Option<i64>,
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

    let new_video = metadata.into_new_video(folder_id, local_thumb_path);
    db.videos()
        .create(new_video)
        .await
        .map_err(|err| err.to_string())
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

        let _ = app.update(Message::SelectFilter(VideoFilter::Favorites));
        assert_eq!(app.active_filter, VideoFilter::Favorites);
        assert_eq!(app.title(), "BeyondYouTube — Favoritos");

        let _ = app.update(Message::SelectChannelFilter(Some("Fireship".to_string())));
        assert_eq!(app.active_channel.as_deref(), Some("Fireship"));
        assert_eq!(app.title(), "BeyondYouTube — Fireship");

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
    fn player_fullscreen_notes_and_timestamp_transitions() {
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
            assert_eq!(playback.notes_content.text().trim(), "Nota inicial");
            assert!(!playback.notes_dirty);
        }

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
}
