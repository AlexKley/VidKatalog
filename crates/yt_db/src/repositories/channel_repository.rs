use sqlx::SqlitePool;
use yt_core::{is_allowed_youtube_url, Channel, NewChannel};

use crate::error::{DbError, DbResult};

#[derive(Debug, sqlx::FromRow)]
struct ChannelRow {
    id: i64,
    name: String,
    url: Option<String>,
    created_at: Option<String>,
}

impl From<ChannelRow> for Channel {
    fn from(row: ChannelRow) -> Self {
        Self {
            id: row.id,
            name: row.name,
            url: row.url,
            created_at: row.created_at.unwrap_or_default(),
        }
    }
}

#[derive(Debug, Clone)]
pub struct ChannelRepository {
    pool: SqlitePool,
}

impl ChannelRepository {
    pub fn new(pool: SqlitePool) -> Self {
        Self { pool }
    }

    pub async fn subscribe(&self, input: NewChannel) -> DbResult<Channel> {
        let name = input.name.trim();
        if name.is_empty() {
            return Err(DbError::InvalidInput(
                "channel name cannot be empty".to_string(),
            ));
        }

        let url = match input
            .url
            .as_deref()
            .map(str::trim)
            .filter(|value| !value.is_empty())
        {
            Some(raw) => {
                if !is_allowed_youtube_url(raw) {
                    return Err(DbError::InvalidInput(
                        "channel url must be a valid HTTP/HTTPS YouTube URL".to_string(),
                    ));
                }
                Some(raw.to_string())
            }
            None => None,
        };

        let existing = sqlx::query_as::<_, ChannelRow>(
            r#"
            SELECT id, name, url, created_at
            FROM channels
            WHERE name = ?1 COLLATE NOCASE
            "#,
        )
        .bind(name)
        .fetch_optional(&self.pool)
        .await?;

        if let Some(row) = existing {
            return Ok(row.into());
        }

        let row = sqlx::query_as::<_, ChannelRow>(
            r#"
            INSERT INTO channels (name, url)
            VALUES (?1, ?2)
            RETURNING id, name, url, created_at
            "#,
        )
        .bind(name)
        .bind(url)
        .fetch_one(&self.pool)
        .await?;

        Ok(row.into())
    }

    pub async fn list_all(&self) -> DbResult<Vec<Channel>> {
        let rows = sqlx::query_as::<_, ChannelRow>(
            r#"
            SELECT id, name, url, created_at
            FROM channels
            ORDER BY name COLLATE NOCASE ASC, id ASC
            "#,
        )
        .fetch_all(&self.pool)
        .await?;

        Ok(rows.into_iter().map(Into::into).collect())
    }

    pub async fn unsubscribe(&self, id: i64) -> DbResult<bool> {
        let result = sqlx::query("DELETE FROM channels WHERE id = ?1")
            .bind(id)
            .execute(&self.pool)
            .await?;

        Ok(result.rows_affected() > 0)
    }

    pub async fn unsubscribe_by_name(&self, name: &str) -> DbResult<bool> {
        let trimmed = name.trim();
        if trimmed.is_empty() {
            return Ok(false);
        }

        let result = sqlx::query("DELETE FROM channels WHERE name = ?1 COLLATE NOCASE")
            .bind(trimmed)
            .execute(&self.pool)
            .await?;

        Ok(result.rows_affected() > 0)
    }
}

#[cfg(test)]
mod tests {
    use yt_core::NewChannel;

    use crate::{Database, DbError};

    #[tokio::test]
    async fn subscribe_list_deduplicate_and_unsubscribe_channels() {
        let db = Database::connect_in_memory().await.unwrap();
        let repo = db.channels();

        let err = repo.subscribe(NewChannel::new("   ")).await.unwrap_err();
        assert!(matches!(err, DbError::InvalidInput(_)));

        let first = repo
            .subscribe(
                NewChannel::new("  Fireship  ").with_url("https://www.youtube.com/@Fireship"),
            )
            .await
            .unwrap();
        assert_eq!(first.name, "Fireship");
        assert_eq!(
            first.url.as_deref(),
            Some("https://www.youtube.com/@Fireship")
        );

        // Subscribing again case-insensitively returns existing channel without duplicating.
        let same = repo.subscribe(NewChannel::new("fireship")).await.unwrap();
        assert_eq!(same.id, first.id);

        let second = repo
            .subscribe(NewChannel::new("Crust of Rust"))
            .await
            .unwrap();
        let all = repo.list_all().await.unwrap();
        assert_eq!(all, vec![second.clone(), first.clone()]);

        assert!(repo.unsubscribe(first.id).await.unwrap());
        assert!(!repo.unsubscribe(first.id).await.unwrap());
        assert!(repo.unsubscribe_by_name("crust of rust").await.unwrap());
        assert!(repo.list_all().await.unwrap().is_empty());
    }
}
