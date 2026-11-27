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
        }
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

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum VideoFilter {
    All,
    Favorites,
    Unfiled,
    Folder(i64),
}
