use sqlx::SqlitePool;
use yt_core::{NewVideo, UpdateVideo, Video, VideoFilter};

use crate::error::{DbError, DbResult};

#[derive(Debug, sqlx::FromRow)]
struct VideoRow {
    id: String,
    url: String,
    title: String,
    channel_title: String,
    thumbnail_url: Option<String>,
    local_thumb_path: Option<String>,
    duration: Option<String>,
    is_favorite: bool,
    folder_id: Option<i64>,
    notes: Option<String>,
    created_at: Option<String>,
}

impl From<VideoRow> for Video {
    fn from(row: VideoRow) -> Self {
        Self {
            id: row.id,
            url: row.url,
            title: row.title,
            channel_title: row.channel_title,
            thumbnail_url: row.thumbnail_url,
            local_thumb_path: row.local_thumb_path,
            duration: row.duration,
            is_favorite: row.is_favorite,
            folder_id: row.folder_id,
            notes: row.notes,
            created_at: row.created_at.unwrap_or_default(),
        }
    }
}

#[derive(Debug, Clone)]
pub struct VideoRepository {
    pool: SqlitePool,
}

impl VideoRepository {
    pub fn new(pool: SqlitePool) -> Self {
        Self { pool }
    }

    pub async fn create(&self, input: NewVideo) -> DbResult<Video> {
        let id = require_non_empty(&input.id, "video id")?;
        let url = require_non_empty(&input.url, "video url")?;
        let title = require_non_empty(&input.title, "video title")?;
        let channel_title = require_non_empty(&input.channel_title, "channel title")?;

        let row = sqlx::query_as::<_, VideoRow>(
            r#"
            INSERT INTO videos (
                id, url, title, channel_title, thumbnail_url,
                local_thumb_path, duration, is_favorite, folder_id, notes
            )
            VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10)
            RETURNING
                id, url, title, channel_title, thumbnail_url,
                local_thumb_path, duration, is_favorite, folder_id, notes, created_at
            "#,
        )
        .bind(id)
        .bind(url)
        .bind(title)
        .bind(channel_title)
        .bind(input.thumbnail_url)
        .bind(input.local_thumb_path)
        .bind(input.duration)
        .bind(input.is_favorite)
        .bind(input.folder_id)
        .bind(input.notes)
        .fetch_one(&self.pool)
        .await?;

        Ok(row.into())
    }

    pub async fn get_by_id(&self, id: &str) -> DbResult<Option<Video>> {
        let row = sqlx::query_as::<_, VideoRow>(
            r#"
            SELECT
                id, url, title, channel_title, thumbnail_url,
                local_thumb_path, duration, is_favorite, folder_id, notes, created_at
            FROM videos
            WHERE id = ?1
            "#,
        )
        .bind(id)
        .fetch_optional(&self.pool)
        .await?;

        Ok(row.map(Into::into))
    }

    pub async fn list(&self, filter: VideoFilter) -> DbResult<Vec<Video>> {
        let rows = match filter {
            VideoFilter::All => {
                sqlx::query_as::<_, VideoRow>(
                    r#"
                    SELECT
                        id, url, title, channel_title, thumbnail_url,
                        local_thumb_path, duration, is_favorite, folder_id, notes, created_at
                    FROM videos
                    ORDER BY created_at DESC, id ASC
                    "#,
                )
                .fetch_all(&self.pool)
                .await?
            }
            VideoFilter::Favorites => {
                sqlx::query_as::<_, VideoRow>(
                    r#"
                    SELECT
                        id, url, title, channel_title, thumbnail_url,
                        local_thumb_path, duration, is_favorite, folder_id, notes, created_at
                    FROM videos
                    WHERE is_favorite = 1
                    ORDER BY created_at DESC, id ASC
                    "#,
                )
                .fetch_all(&self.pool)
                .await?
            }
            VideoFilter::Unfiled => {
                sqlx::query_as::<_, VideoRow>(
                    r#"
                    SELECT
                        id, url, title, channel_title, thumbnail_url,
                        local_thumb_path, duration, is_favorite, folder_id, notes, created_at
                    FROM videos
                    WHERE folder_id IS NULL
                    ORDER BY created_at DESC, id ASC
                    "#,
                )
                .fetch_all(&self.pool)
                .await?
            }
            VideoFilter::Folder(folder_id) => {
                sqlx::query_as::<_, VideoRow>(
                    r#"
                    SELECT
                        id, url, title, channel_title, thumbnail_url,
                        local_thumb_path, duration, is_favorite, folder_id, notes, created_at
                    FROM videos
                    WHERE folder_id = ?1
                    ORDER BY created_at DESC, id ASC
                    "#,
                )
                .bind(folder_id)
                .fetch_all(&self.pool)
                .await?
            }
        };

        Ok(rows.into_iter().map(Into::into).collect())
    }

    pub async fn search(&self, query: &str) -> DbResult<Vec<Video>> {
        let trimmed = query.trim();
        if trimmed.is_empty() {
            return self.list(VideoFilter::All).await;
        }

        let escaped = trimmed
            .replace('\\', "\\\\")
            .replace('%', "\\%")
            .replace('_', "\\_");
        let pattern = format!("%{escaped}%");

        let rows = sqlx::query_as::<_, VideoRow>(
            r#"
            SELECT
                id, url, title, channel_title, thumbnail_url,
                local_thumb_path, duration, is_favorite, folder_id, notes, created_at
            FROM videos
            WHERE title LIKE ?1 ESCAPE '\'
               OR channel_title LIKE ?1 ESCAPE '\'
               OR COALESCE(notes, '') LIKE ?1 ESCAPE '\'
            ORDER BY created_at DESC, id ASC
            "#,
        )
        .bind(pattern)
        .fetch_all(&self.pool)
        .await?;

        Ok(rows.into_iter().map(Into::into).collect())
    }

    pub async fn update(&self, id: &str, input: UpdateVideo) -> DbResult<Video> {
        let existing = self.get_by_id(id).await?.ok_or_else(|| DbError::NotFound {
            entity: "video",
            identifier: id.to_string(),
        })?;

        let title = match input.title {
            Some(ref value) => require_non_empty(value, "video title")?.to_string(),
            None => existing.title,
        };
        let channel_title = match input.channel_title {
            Some(ref value) => require_non_empty(value, "channel title")?.to_string(),
            None => existing.channel_title,
        };
        let thumbnail_url = input.thumbnail_url.unwrap_or(existing.thumbnail_url);
        let local_thumb_path = input.local_thumb_path.unwrap_or(existing.local_thumb_path);
        let duration = input.duration.unwrap_or(existing.duration);
        let is_favorite = input.is_favorite.unwrap_or(existing.is_favorite);
        let folder_id = input.folder_id.unwrap_or(existing.folder_id);
        let notes = input.notes.unwrap_or(existing.notes);

        let row = sqlx::query_as::<_, VideoRow>(
            r#"
            UPDATE videos
            SET
                title = ?1,
                channel_title = ?2,
                thumbnail_url = ?3,
                local_thumb_path = ?4,
                duration = ?5,
                is_favorite = ?6,
                folder_id = ?7,
                notes = ?8
            WHERE id = ?9
            RETURNING
                id, url, title, channel_title, thumbnail_url,
                local_thumb_path, duration, is_favorite, folder_id, notes, created_at
            "#,
        )
        .bind(title)
        .bind(channel_title)
        .bind(thumbnail_url)
        .bind(local_thumb_path)
        .bind(duration)
        .bind(is_favorite)
        .bind(folder_id)
        .bind(notes)
        .bind(id)
        .fetch_one(&self.pool)
        .await?;

        Ok(row.into())
    }

    pub async fn set_favorite(&self, id: &str, is_favorite: bool) -> DbResult<Video> {
        self.update(
            id,
            UpdateVideo {
                is_favorite: Some(is_favorite),
                ..Default::default()
            },
        )
        .await
    }

    pub async fn toggle_favorite(&self, id: &str) -> DbResult<Video> {
        let row = sqlx::query_as::<_, VideoRow>(
            r#"
            UPDATE videos
            SET is_favorite = CASE WHEN is_favorite = 0 THEN 1 ELSE 0 END
            WHERE id = ?1
            RETURNING
                id, url, title, channel_title, thumbnail_url,
                local_thumb_path, duration, is_favorite, folder_id, notes, created_at
            "#,
        )
        .bind(id)
        .fetch_optional(&self.pool)
        .await?
        .ok_or_else(|| DbError::NotFound {
            entity: "video",
            identifier: id.to_string(),
        })?;

        Ok(row.into())
    }

    pub async fn move_to_folder(&self, id: &str, folder_id: Option<i64>) -> DbResult<Video> {
        self.update(
            id,
            UpdateVideo {
                folder_id: Some(folder_id),
                ..Default::default()
            },
        )
        .await
    }

    pub async fn update_notes(&self, id: &str, notes: Option<String>) -> DbResult<Video> {
        self.update(
            id,
            UpdateVideo {
                notes: Some(notes),
                ..Default::default()
            },
        )
        .await
    }

    pub async fn delete(&self, id: &str) -> DbResult<bool> {
        let result = sqlx::query("DELETE FROM videos WHERE id = ?1")
            .bind(id)
            .execute(&self.pool)
            .await?;

        Ok(result.rows_affected() > 0)
    }
}

fn require_non_empty<'a>(value: &'a str, field_name: &str) -> DbResult<&'a str> {
    let trimmed = value.trim();
    if trimmed.is_empty() {
        return Err(DbError::InvalidInput(format!(
            "{field_name} cannot be empty"
        )));
    }
    Ok(trimmed)
}

#[cfg(test)]
mod tests {
    use yt_core::{NewFolder, NewVideo, UpdateVideo, VideoFilter};

    use crate::{Database, DbError};

    fn sample_video(id: &str, title: &str, channel: &str) -> NewVideo {
        let mut video = NewVideo::new(
            id,
            format!("https://www.youtube.com/watch?v={id}"),
            title,
            channel,
        );
        video.thumbnail_url = Some(format!("https://i.ytimg.com/vi/{id}/hqdefault.jpg"));
        video.duration = Some("12:34".to_string());
        video
    }

    #[tokio::test]
    async fn create_get_and_reject_duplicate_video() {
        let db = Database::connect_in_memory().await.unwrap();
        let repo = db.videos();

        let created = repo
            .create(sample_video("abc12345678", "Learning Iced", "Rust GUI Lab"))
            .await
            .unwrap();

        assert_eq!(created.id, "abc12345678");
        assert_eq!(created.title, "Learning Iced");
        assert_eq!(created.channel_title, "Rust GUI Lab");
        assert!(!created.is_favorite);
        assert_eq!(created.folder_id, None);
        assert!(!created.created_at.is_empty());

        let fetched = repo.get_by_id("abc12345678").await.unwrap();
        assert_eq!(fetched, Some(created));
        assert_eq!(repo.get_by_id("missing").await.unwrap(), None);

        let dup_err = repo
            .create(sample_video("abc12345678", "Duplicate", "Channel"))
            .await
            .unwrap_err();
        assert!(matches!(dup_err, DbError::Sqlx(_)));
    }

    #[tokio::test]
    async fn create_video_validates_required_fields() {
        let db = Database::connect_in_memory().await.unwrap();
        let repo = db.videos();

        let err = repo
            .create(NewVideo::new("  ", "https://youtu.be/x", "Title", "Chan"))
            .await
            .unwrap_err();
        assert!(matches!(err, DbError::InvalidInput(_)));
    }

    #[tokio::test]
    async fn filter_and_search_videos() {
        let db = Database::connect_in_memory().await.unwrap();
        let folders = db.folders();
        let videos = db.videos();

        let rust_folder = folders.create(NewFolder::new("Rust")).await.unwrap();

        let mut v1 = sample_video("vid1", "Iced Architecture", "Gui Mastery");
        v1.folder_id = Some(rust_folder.id);
        v1.is_favorite = true;
        v1.notes = Some("Great Elm Architecture overview".to_string());

        let mut v2 = sample_video("vid2", "SQLite Indexing Tips", "DB Weekly");
        v2.notes = Some("Covers 100% of common query plans".to_string());

        let mut v3 = sample_video("vid3", "Lo-Fi Beats", "Chill Radio");
        v3.is_favorite = true;

        videos.create(v1).await.unwrap();
        videos.create(v2).await.unwrap();
        videos.create(v3).await.unwrap();

        assert_eq!(videos.list(VideoFilter::All).await.unwrap().len(), 3);

        let favorites = videos.list(VideoFilter::Favorites).await.unwrap();
        assert_eq!(favorites.len(), 2);
        assert!(favorites.iter().all(|v| v.is_favorite));

        let unfiled = videos.list(VideoFilter::Unfiled).await.unwrap();
        assert_eq!(unfiled.len(), 2);
        assert!(unfiled.iter().all(|v| v.folder_id.is_none()));

        let in_rust = videos
            .list(VideoFilter::Folder(rust_folder.id))
            .await
            .unwrap();
        assert_eq!(in_rust.len(), 1);
        assert_eq!(in_rust[0].id, "vid1");

        let by_title = videos.search("iced").await.unwrap();
        assert_eq!(by_title.len(), 1);
        assert_eq!(by_title[0].id, "vid1");

        let by_channel = videos.search("chill").await.unwrap();
        assert_eq!(by_channel.len(), 1);
        assert_eq!(by_channel[0].id, "vid3");

        let by_notes_with_percent = videos.search("100%").await.unwrap();
        assert_eq!(by_notes_with_percent.len(), 1);
        assert_eq!(by_notes_with_percent[0].id, "vid2");
    }

    #[tokio::test]
    async fn update_favorite_move_notes_and_delete_video() {
        let db = Database::connect_in_memory().await.unwrap();
        let folders = db.folders();
        let videos = db.videos();

        let folder = folders.create(NewFolder::new("Watch Later")).await.unwrap();
        videos
            .create(sample_video("vid_edit", "Initial Title", "Channel A"))
            .await
            .unwrap();

        let toggled = videos.toggle_favorite("vid_edit").await.unwrap();
        assert!(toggled.is_favorite);

        let moved = videos
            .move_to_folder("vid_edit", Some(folder.id))
            .await
            .unwrap();
        assert_eq!(moved.folder_id, Some(folder.id));

        let noted = videos
            .update_notes("vid_edit", Some("Rewatch at 05:20".to_string()))
            .await
            .unwrap();
        assert_eq!(noted.notes.as_deref(), Some("Rewatch at 05:20"));

        let patched = videos
            .update(
                "vid_edit",
                UpdateVideo {
                    title: Some("Updated Title".to_string()),
                    local_thumb_path: Some(Some("/tmp/vid_edit.jpg".to_string())),
                    is_favorite: Some(false),
                    folder_id: Some(None),
                    ..Default::default()
                },
            )
            .await
            .unwrap();
        assert_eq!(patched.title, "Updated Title");
        assert_eq!(
            patched.local_thumb_path.as_deref(),
            Some("/tmp/vid_edit.jpg")
        );
        assert!(!patched.is_favorite);
        assert_eq!(patched.folder_id, None);

        let missing_err = videos
            .set_favorite("does_not_exist", true)
            .await
            .unwrap_err();
        assert!(matches!(
            missing_err,
            DbError::NotFound {
                entity: "video",
                ..
            }
        ));

        assert!(videos.delete("vid_edit").await.unwrap());
        assert!(!videos.delete("vid_edit").await.unwrap());
        assert_eq!(videos.get_by_id("vid_edit").await.unwrap(), None);
    }
}
