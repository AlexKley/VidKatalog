use std::collections::HashMap;
use std::fmt;

use yt_core::{AiApiKey, Channel, Folder, Video, VideoFilter, YouTubeVideoMetadata};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ViewMode {
    Grid,
    List,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SidePanelTab {
    Notes,
    Transcript,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AiKeyOption {
    pub id: i64,
    pub label: String,
}

impl AiKeyOption {
    pub fn from_key(key: &AiApiKey) -> Self {
        Self {
            id: key.id,
            label: format!("{} ({})", key.name, key.model),
        }
    }
}

impl fmt::Display for AiKeyOption {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.label)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SearchMode {
    Local,
    YouTube,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SearchLanguage {
    All,
    Portuguese,
    English,
    Spanish,
    French,
    German,
    Japanese,
}

impl SearchLanguage {
    pub const ALL: [Self; 7] = [
        Self::All,
        Self::Portuguese,
        Self::English,
        Self::Spanish,
        Self::French,
        Self::German,
        Self::Japanese,
    ];

    pub fn api_code(self) -> Option<&'static str> {
        match self {
            Self::All => None,
            Self::Portuguese => Some("pt"),
            Self::English => Some("en"),
            Self::Spanish => Some("es"),
            Self::French => Some("fr"),
            Self::German => Some("de"),
            Self::Japanese => Some("ja"),
        }
    }
}

impl fmt::Display for SearchLanguage {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let label = match self {
            Self::All => "Todas as línguas",
            Self::Portuguese => "Português (PT)",
            Self::English => "Inglês (EN)",
            Self::Spanish => "Espanhol (ES)",
            Self::French => "Francês (FR)",
            Self::German => "Alemão (DE)",
            Self::Japanese => "Japonês (JA)",
        };
        f.write_str(label)
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct YouTubeSearchItem {
    pub metadata: YouTubeVideoMetadata,
    pub cached_thumb_path: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FolderOption {
    pub id: Option<i64>,
    pub label: String,
}

impl FolderOption {
    pub fn unfiled() -> Self {
        Self {
            id: None,
            label: "Sem Catálogo".to_string(),
        }
    }

    pub fn root_parent() -> Self {
        Self {
            id: None,
            label: "Catálogo Raiz".to_string(),
        }
    }

    pub fn from_folder(folder: &Folder) -> Self {
        Self {
            id: Some(folder.id),
            label: folder.name.clone(),
        }
    }
}

impl fmt::Display for FolderOption {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.label)
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FolderTreeItem {
    pub folder: Folder,
    pub depth: usize,
    pub video_count: usize,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ChannelListItem {
    pub channel: Channel,
    pub video_count: usize,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct StatusBanner {
    pub message: String,
    pub is_error: bool,
}

pub fn build_folder_tree(folders: &[Folder], videos: &[Video]) -> Vec<FolderTreeItem> {
    let mut items = Vec::with_capacity(folders.len());
    collect_children(folders, videos, None, 0, &mut items);
    items
}

fn collect_children(
    folders: &[Folder],
    videos: &[Video],
    parent_id: Option<i64>,
    depth: usize,
    out: &mut Vec<FolderTreeItem>,
) {
    let mut children: Vec<&Folder> = folders
        .iter()
        .filter(|folder| folder.parent_id == parent_id)
        .collect();

    children.sort_by(|a, b| {
        a.position
            .cmp(&b.position)
            .then_with(|| a.name.to_lowercase().cmp(&b.name.to_lowercase()))
            .then_with(|| a.id.cmp(&b.id))
    });

    for folder in children {
        let video_count = videos
            .iter()
            .filter(|video| video.folder_id == Some(folder.id))
            .count();
        out.push(FolderTreeItem {
            folder: folder.clone(),
            depth,
            video_count,
        });
        if depth < 8 {
            collect_children(folders, videos, Some(folder.id), depth + 1, out);
        }
    }
}

pub fn build_channel_list(channels: &[Channel], videos: &[Video]) -> Vec<ChannelListItem> {
    channels
        .iter()
        .map(|channel| {
            let needle = channel.name.to_lowercase();
            let video_count = videos
                .iter()
                .filter(|video| video.channel_title.to_lowercase() == needle)
                .count();
            ChannelListItem {
                channel: channel.clone(),
                video_count,
            }
        })
        .collect()
}

pub fn is_channel_subscribed(channels: &[Channel], channel_name: &str) -> bool {
    let needle = channel_name.trim().to_lowercase();
    if needle.is_empty() {
        return false;
    }
    channels
        .iter()
        .any(|channel| channel.name.to_lowercase() == needle)
}

pub fn folder_breadcrumb(
    folders: &[Folder],
    filter: VideoFilter,
    active_channel: Option<&str>,
) -> String {
    if let Some(channel) = active_channel {
        return format!("Biblioteca / Canais Inscritos / {channel}");
    }

    match filter {
        VideoFilter::All => "Biblioteca / Todos os Vídeos".to_string(),
        VideoFilter::Favorites => "Biblioteca / Favoritos".to_string(),
        VideoFilter::Unfiled => "Biblioteca / Sem Catálogo".to_string(),
        VideoFilter::Folder(folder_id) => {
            let mut chain = Vec::new();
            let mut cursor = Some(folder_id);
            let mut guard = 0;

            while let Some(id) = cursor {
                if guard > 16 {
                    break;
                }
                guard += 1;
                if let Some(folder) = folders.iter().find(|item| item.id == id) {
                    chain.push(folder.name.as_str());
                    cursor = folder.parent_id;
                } else {
                    break;
                }
            }

            chain.reverse();
            if chain.is_empty() {
                "Biblioteca".to_string()
            } else {
                format!("Catálogo / {}", chain.join(" / "))
            }
        }
    }
}

pub fn active_section_title(
    folders: &[Folder],
    filter: VideoFilter,
    active_channel: Option<&str>,
) -> String {
    if let Some(channel) = active_channel {
        return channel.to_string();
    }

    match filter {
        VideoFilter::All => "Todos os Vídeos".to_string(),
        VideoFilter::Favorites => "Favoritos".to_string(),
        VideoFilter::Unfiled => "Sem Catálogo".to_string(),
        VideoFilter::Folder(folder_id) => folders
            .iter()
            .find(|folder| folder.id == folder_id)
            .map(|folder| folder.name.clone())
            .unwrap_or_else(|| "Catálogo".to_string()),
    }
}

pub fn visible_videos<'a>(
    videos: &'a [Video],
    filter: VideoFilter,
    active_channel: Option<&str>,
    active_tag: Option<&str>,
    search_query: &str,
) -> Vec<&'a Video> {
    let needle = search_query.trim().to_lowercase();
    let tag_needle = needle.trim_start_matches('#');
    let channel_needle = active_channel.map(str::to_lowercase);

    videos
        .iter()
        .filter(|video| {
            if let Some(ref target_channel) = channel_needle {
                video.channel_title.to_lowercase() == *target_channel
            } else {
                match filter {
                    VideoFilter::All => true,
                    VideoFilter::Favorites => video.is_favorite,
                    VideoFilter::Unfiled => video.folder_id.is_none(),
                    VideoFilter::Folder(id) => video.folder_id == Some(id),
                }
            }
        })
        .filter(|video| match active_tag {
            Some(tag) => video.tags.iter().any(|item| item == tag),
            None => true,
        })
        .filter(|video| {
            if needle.is_empty() {
                return true;
            }
            video.title.to_lowercase().contains(&needle)
                || video.channel_title.to_lowercase().contains(&needle)
                || video
                    .notes
                    .as_deref()
                    .unwrap_or_default()
                    .to_lowercase()
                    .contains(&needle)
                || (!tag_needle.is_empty()
                    && video
                        .tags
                        .iter()
                        .any(|tag| tag.to_lowercase().contains(tag_needle)))
        })
        .collect()
}

pub fn collect_tag_counts(videos: &[Video]) -> Vec<(String, usize)> {
    let mut counts: HashMap<&str, usize> = HashMap::new();
    for video in videos {
        for tag in &video.tags {
            *counts.entry(tag.as_str()).or_insert(0) += 1;
        }
    }

    let mut pairs: Vec<(String, usize)> = counts
        .into_iter()
        .map(|(tag, count)| (tag.to_string(), count))
        .collect();
    pairs.sort_by(|a, b| b.1.cmp(&a.1).then_with(|| a.0.cmp(&b.0)));
    pairs
}

pub fn folder_options(folders: &[Folder]) -> Vec<FolderOption> {
    let mut options = Vec::with_capacity(folders.len() + 1);
    options.push(FolderOption::unfiled());
    for folder in folders {
        options.push(FolderOption::from_folder(folder));
    }
    options
}

pub fn parent_folder_options(folder_tree: &[FolderTreeItem]) -> Vec<FolderOption> {
    let mut options = Vec::with_capacity(folder_tree.len() + 1);
    options.push(FolderOption::root_parent());
    for item in folder_tree {
        let indent = "  ".repeat(item.depth);
        let prefix = if item.depth > 0 { "↳ " } else { "" };
        options.push(FolderOption {
            id: Some(item.folder.id),
            label: format!("{indent}{prefix}{}", item.folder.name),
        });
    }
    options
}

pub fn responsive_grid_columns(window_width: f32) -> usize {
    if window_width >= 1220.0 {
        3
    } else if window_width >= 880.0 {
        2
    } else {
        1
    }
}

pub fn truncate_text(input: &str, max_chars: usize) -> String {
    let mut chars = input.chars();
    let collected: String = chars.by_ref().take(max_chars).collect();
    if chars.next().is_some() {
        format!("{}…", collected.trim_end())
    } else {
        collected
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sample_folder(id: i64, name: &str, parent_id: Option<i64>, position: i64) -> Folder {
        Folder {
            id,
            name: name.to_string(),
            parent_id,
            icon: "folder".to_string(),
            position,
            created_at: "2026-12-01 00:00:00".to_string(),
        }
    }

    fn sample_channel(id: i64, name: &str) -> Channel {
        Channel {
            id,
            name: name.to_string(),
            url: None,
            created_at: "2026-12-01 00:00:00".to_string(),
        }
    }

    fn sample_video(
        id: &str,
        title: &str,
        channel: &str,
        folder_id: Option<i64>,
        is_favorite: bool,
        notes: Option<&str>,
        tags: &[&str],
    ) -> Video {
        Video {
            id: id.to_string(),
            url: format!("https://www.youtube.com/watch?v={id}"),
            title: title.to_string(),
            channel_title: channel.to_string(),
            thumbnail_url: None,
            local_thumb_path: None,
            duration: Some("10:00".to_string()),
            is_favorite,
            folder_id,
            notes: notes.map(str::to_string),
            tags: tags.iter().map(|tag| (*tag).to_string()).collect(),
            created_at: "2026-12-01 00:00:00".to_string(),
        }
    }

    #[test]
    fn builds_nested_catalog_tree_and_channel_counts() {
        let folders = vec![
            sample_folder(1, "Engineering", None, 1),
            sample_folder(2, "Design", None, 0),
            sample_folder(3, "Rust", Some(1), 0),
            sample_folder(4, "Iced", Some(3), 0),
        ];
        let channels = vec![sample_channel(1, "Gui Lab"), sample_channel(2, "Empty")];
        let videos = vec![
            sample_video("v1", "Iced UI", "Gui Lab", Some(4), true, None, &["iced"]),
            sample_video(
                "v2",
                "Rust Async",
                "gui lab",
                Some(3),
                false,
                None,
                &["rust"],
            ),
            sample_video("v3", "Loose Video", "Other", None, false, None, &[]),
        ];

        let tree = build_folder_tree(&folders, &videos);
        let summary: Vec<(&str, usize, usize)> = tree
            .iter()
            .map(|item| (item.folder.name.as_str(), item.depth, item.video_count))
            .collect();

        assert_eq!(
            summary,
            vec![
                ("Design", 0, 0),
                ("Engineering", 0, 0),
                ("Rust", 1, 1),
                ("Iced", 2, 1),
            ]
        );
        assert_eq!(
            folder_breadcrumb(&folders, VideoFilter::Folder(4), None),
            "Catálogo / Engineering / Rust / Iced"
        );
        assert_eq!(
            folder_breadcrumb(&folders, VideoFilter::All, Some("Gui Lab")),
            "Biblioteca / Canais Inscritos / Gui Lab"
        );

        let channel_items = build_channel_list(&channels, &videos);
        assert_eq!(channel_items[0].video_count, 2);
        assert_eq!(channel_items[1].video_count, 0);
        assert!(is_channel_subscribed(&channels, "GUI LAB"));
    }

    #[test]
    fn filters_videos_by_catalog_channel_tag_and_search_query() {
        let videos = vec![
            sample_video(
                "v1",
                "Iced Architecture",
                "Gui Lab",
                Some(1),
                true,
                Some("Elm"),
                &["rust", "iced"],
            ),
            sample_video(
                "v2",
                "SQLite Indexing",
                "DB Weekly",
                None,
                false,
                Some("FTS5"),
                &["sqlite", "rust"],
            ),
            sample_video(
                "v3",
                "Lo-Fi Radio",
                "Chill Beats",
                Some(1),
                true,
                None,
                &["music"],
            ),
        ];

        assert_eq!(
            visible_videos(&videos, VideoFilter::All, None, None, "").len(),
            3
        );
        assert_eq!(
            visible_videos(&videos, VideoFilter::Favorites, None, None, "").len(),
            2
        );
        assert_eq!(
            visible_videos(&videos, VideoFilter::Unfiled, None, None, "").len(),
            1
        );
        assert_eq!(
            visible_videos(&videos, VideoFilter::Folder(1), None, None, "").len(),
            2
        );
        assert_eq!(
            visible_videos(&videos, VideoFilter::All, Some("db weekly"), None, "").len(),
            1
        );

        let by_tag_chip = visible_videos(&videos, VideoFilter::All, None, Some("rust"), "");
        assert_eq!(by_tag_chip.len(), 2);

        let by_hash_search = visible_videos(&videos, VideoFilter::All, None, None, "#sqlite");
        assert_eq!(by_hash_search.len(), 1);
        assert_eq!(by_hash_search[0].id, "v2");

        let tag_counts = collect_tag_counts(&videos);
        assert_eq!(tag_counts[0], ("rust".to_string(), 2));
    }

    #[test]
    fn truncates_long_labels_cleanly_at_char_boundaries() {
        assert_eq!(truncate_text("Curto", 10), "Curto");
        assert_eq!(
            truncate_text("Título muito longo aqui", 12),
            "Título muito…"
        );
    }

    #[test]
    fn responsive_grid_columns_adapts_to_window_width() {
        assert_eq!(responsive_grid_columns(1440.0), 3);
        assert_eq!(responsive_grid_columns(1280.0), 3);
        assert_eq!(responsive_grid_columns(1220.0), 3);
        assert_eq!(responsive_grid_columns(1100.0), 2);
        assert_eq!(responsive_grid_columns(880.0), 2);
        assert_eq!(responsive_grid_columns(820.0), 1);
        assert_eq!(responsive_grid_columns(640.0), 1);
    }
}
