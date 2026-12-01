use sqlx::SqlitePool;
use yt_core::models::DEFAULT_FOLDER_ICON;
use yt_core::{Folder, NewFolder, UpdateFolder};

use crate::error::{DbError, DbResult};

#[derive(Debug, sqlx::FromRow)]
struct FolderRow {
    id: i64,
    name: String,
    parent_id: Option<i64>,
    icon: Option<String>,
    position: i64,
    created_at: Option<String>,
}

impl From<FolderRow> for Folder {
    fn from(row: FolderRow) -> Self {
        Self {
            id: row.id,
            name: row.name,
            parent_id: row.parent_id,
            icon: row.icon.unwrap_or_else(|| DEFAULT_FOLDER_ICON.to_string()),
            position: row.position,
            created_at: row.created_at.unwrap_or_default(),
        }
    }
}

#[derive(Debug, Clone)]
pub struct FolderRepository {
    pool: SqlitePool,
}

impl FolderRepository {
    pub fn new(pool: SqlitePool) -> Self {
        Self { pool }
    }

    pub async fn create(&self, input: NewFolder) -> DbResult<Folder> {
        let name = input.name.trim();
        if name.is_empty() {
            return Err(DbError::InvalidInput(
                "folder name cannot be empty".to_string(),
            ));
        }

        let icon = input
            .icon
            .as_deref()
            .map(str::trim)
            .filter(|value| !value.is_empty())
            .unwrap_or(DEFAULT_FOLDER_ICON);
        let position = input.position.unwrap_or(0);

        let row = sqlx::query_as::<_, FolderRow>(
            r#"
            INSERT INTO folders (name, parent_id, icon, position)
            VALUES (?1, ?2, ?3, ?4)
            RETURNING id, name, parent_id, icon, position, created_at
            "#,
        )
        .bind(name)
        .bind(input.parent_id)
        .bind(icon)
        .bind(position)
        .fetch_one(&self.pool)
        .await?;

        Ok(row.into())
    }

    pub async fn get_by_id(&self, id: i64) -> DbResult<Option<Folder>> {
        let row = sqlx::query_as::<_, FolderRow>(
            r#"
            SELECT id, name, parent_id, icon, position, created_at
            FROM folders
            WHERE id = ?1
            "#,
        )
        .bind(id)
        .fetch_optional(&self.pool)
        .await?;

        Ok(row.map(Into::into))
    }

    pub async fn list_all(&self) -> DbResult<Vec<Folder>> {
        let rows = sqlx::query_as::<_, FolderRow>(
            r#"
            SELECT id, name, parent_id, icon, position, created_at
            FROM folders
            ORDER BY position ASC, name ASC, id ASC
            "#,
        )
        .fetch_all(&self.pool)
        .await?;

        Ok(rows.into_iter().map(Into::into).collect())
    }

    pub async fn list_children(&self, parent_id: Option<i64>) -> DbResult<Vec<Folder>> {
        let rows = match parent_id {
            Some(pid) => {
                sqlx::query_as::<_, FolderRow>(
                    r#"
                    SELECT id, name, parent_id, icon, position, created_at
                    FROM folders
                    WHERE parent_id = ?1
                    ORDER BY position ASC, name ASC, id ASC
                    "#,
                )
                .bind(pid)
                .fetch_all(&self.pool)
                .await?
            }
            None => {
                sqlx::query_as::<_, FolderRow>(
                    r#"
                    SELECT id, name, parent_id, icon, position, created_at
                    FROM folders
                    WHERE parent_id IS NULL
                    ORDER BY position ASC, name ASC, id ASC
                    "#,
                )
                .fetch_all(&self.pool)
                .await?
            }
        };

        Ok(rows.into_iter().map(Into::into).collect())
    }

    pub async fn update(&self, id: i64, input: UpdateFolder) -> DbResult<Folder> {
        let existing = self.get_by_id(id).await?.ok_or_else(|| DbError::NotFound {
            entity: "folder",
            identifier: id.to_string(),
        })?;

        let name = match input.name {
            Some(ref value) => {
                let trimmed = value.trim();
                if trimmed.is_empty() {
                    return Err(DbError::InvalidInput(
                        "folder name cannot be empty".to_string(),
                    ));
                }
                trimmed.to_string()
            }
            None => existing.name,
        };

        let parent_id = match input.parent_id {
            Some(Some(pid)) if pid == id => {
                return Err(DbError::InvalidInput(
                    "folder cannot be its own parent".to_string(),
                ));
            }
            Some(Some(pid)) => {
                if self.is_descendant(id, pid).await? {
                    return Err(DbError::InvalidInput(
                        "folder cannot be moved into one of its descendants".to_string(),
                    ));
                }
                Some(pid)
            }
            Some(None) => None,
            None => existing.parent_id,
        };

        let icon = match input.icon {
            Some(ref value) => {
                let trimmed = value.trim();
                if trimmed.is_empty() {
                    DEFAULT_FOLDER_ICON.to_string()
                } else {
                    trimmed.to_string()
                }
            }
            None => existing.icon,
        };

        let position = input.position.unwrap_or(existing.position);

        let row = sqlx::query_as::<_, FolderRow>(
            r#"
            UPDATE folders
            SET name = ?1, parent_id = ?2, icon = ?3, position = ?4
            WHERE id = ?5
            RETURNING id, name, parent_id, icon, position, created_at
            "#,
        )
        .bind(name)
        .bind(parent_id)
        .bind(icon)
        .bind(position)
        .bind(id)
        .fetch_one(&self.pool)
        .await?;

        Ok(row.into())
    }

    pub async fn delete(&self, id: i64) -> DbResult<bool> {
        let result = sqlx::query("DELETE FROM folders WHERE id = ?1")
            .bind(id)
            .execute(&self.pool)
            .await?;

        Ok(result.rows_affected() > 0)
    }

    pub async fn count_videos(&self, folder_id: i64) -> DbResult<i64> {
        let (count,): (i64,) = sqlx::query_as("SELECT COUNT(*) FROM videos WHERE folder_id = ?1")
            .bind(folder_id)
            .fetch_one(&self.pool)
            .await?;

        Ok(count)
    }

    async fn is_descendant(&self, ancestor_id: i64, candidate_id: i64) -> DbResult<bool> {
        let (found,): (i64,) = sqlx::query_as(
            r#"
            WITH RECURSIVE descendants(id) AS (
                SELECT id FROM folders WHERE parent_id = ?1
                UNION
                SELECT f.id FROM folders f
                INNER JOIN descendants d ON f.parent_id = d.id
            )
            SELECT EXISTS(SELECT 1 FROM descendants WHERE id = ?2)
            "#,
        )
        .bind(ancestor_id)
        .bind(candidate_id)
        .fetch_one(&self.pool)
        .await?;

        Ok(found != 0)
    }
}

#[cfg(test)]
mod tests {
    use yt_core::{NewFolder, NewVideo, UpdateFolder};

    use crate::{Database, DbError};

    #[tokio::test]
    async fn create_and_get_folder_with_defaults() {
        let db = Database::connect_in_memory().await.unwrap();
        let repo = db.folders();

        let created = repo.create(NewFolder::new("  Rust Talks  ")).await.unwrap();
        assert_eq!(created.name, "Rust Talks");
        assert_eq!(created.parent_id, None);
        assert_eq!(created.icon, "folder");
        assert_eq!(created.position, 0);
        assert!(!created.created_at.is_empty());

        let fetched = repo.get_by_id(created.id).await.unwrap();
        assert_eq!(fetched, Some(created));
    }

    #[tokio::test]
    async fn create_folder_rejects_empty_name() {
        let db = Database::connect_in_memory().await.unwrap();
        let err = db
            .folders()
            .create(NewFolder::new("   "))
            .await
            .unwrap_err();
        assert!(matches!(err, DbError::InvalidInput(_)));
    }

    #[tokio::test]
    async fn nested_folders_and_ordering() {
        let db = Database::connect_in_memory().await.unwrap();
        let repo = db.folders();

        let root_b = repo
            .create(NewFolder::new("Tutorials").with_position(2))
            .await
            .unwrap();
        let root_a = repo
            .create(NewFolder::new("Music").with_icon("music").with_position(1))
            .await
            .unwrap();
        let child_1 = repo
            .create(
                NewFolder::new("Iced UI")
                    .with_parent(root_b.id)
                    .with_position(1),
            )
            .await
            .unwrap();
        let child_0 = repo
            .create(
                NewFolder::new("SQLx")
                    .with_parent(root_b.id)
                    .with_position(0),
            )
            .await
            .unwrap();

        let roots = repo.list_children(None).await.unwrap();
        assert_eq!(roots, vec![root_a.clone(), root_b.clone()]);

        let children = repo.list_children(Some(root_b.id)).await.unwrap();
        assert_eq!(children, vec![child_0.clone(), child_1.clone()]);

        let all = repo.list_all().await.unwrap();
        assert_eq!(all.len(), 4);
    }

    #[tokio::test]
    async fn update_folder_fields_and_reparent() {
        let db = Database::connect_in_memory().await.unwrap();
        let repo = db.folders();

        let parent = repo.create(NewFolder::new("Dev")).await.unwrap();
        let child = repo
            .create(NewFolder::new("Rust").with_parent(parent.id))
            .await
            .unwrap();

        let updated = repo
            .update(
                child.id,
                UpdateFolder {
                    name: Some("Rust Systems".to_string()),
                    parent_id: Some(None),
                    icon: Some("code".to_string()),
                    position: Some(3),
                },
            )
            .await
            .unwrap();

        assert_eq!(updated.name, "Rust Systems");
        assert_eq!(updated.parent_id, None);
        assert_eq!(updated.icon, "code");
        assert_eq!(updated.position, 3);

        let self_parent_err = repo
            .update(
                child.id,
                UpdateFolder {
                    parent_id: Some(Some(child.id)),
                    ..Default::default()
                },
            )
            .await
            .unwrap_err();
        assert!(matches!(self_parent_err, DbError::InvalidInput(_)));

        let not_found_err = repo
            .update(999_999, UpdateFolder::default())
            .await
            .unwrap_err();
        assert!(matches!(
            not_found_err,
            DbError::NotFound {
                entity: "folder",
                ..
            }
        ));
    }

    #[tokio::test]
    async fn delete_folder_cascades_children_and_unfiles_videos() {
        let db = Database::connect_in_memory().await.unwrap();
        let folders = db.folders();
        let videos = db.videos();

        let parent = folders.create(NewFolder::new("Tech")).await.unwrap();
        let child = folders
            .create(NewFolder::new("Rust").with_parent(parent.id))
            .await
            .unwrap();

        let mut video_input = NewVideo::new(
            "dQw4w9WgXcQ",
            "https://www.youtube.com/watch?v=dQw4w9WgXcQ",
            "Rust Async Deep Dive",
            "Rustacean Channel",
        );
        video_input.folder_id = Some(child.id);
        videos.create(video_input).await.unwrap();

        assert_eq!(folders.count_videos(child.id).await.unwrap(), 1);

        let deleted = folders.delete(parent.id).await.unwrap();
        assert!(deleted);
        assert!(!folders.delete(parent.id).await.unwrap());

        assert_eq!(folders.get_by_id(parent.id).await.unwrap(), None);
        assert_eq!(folders.get_by_id(child.id).await.unwrap(), None);

        let surviving_video = videos.get_by_id("dQw4w9WgXcQ").await.unwrap().unwrap();
        assert_eq!(surviving_video.folder_id, None);
    }
}
