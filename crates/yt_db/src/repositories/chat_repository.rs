use sqlx::SqlitePool;
use yt_core::{ChatMessage, ChatRole, NewChatMessage};

use crate::error::{DbError, DbResult};

#[derive(Debug, sqlx::FromRow)]
struct ChatMessageRow {
    id: i64,
    video_id: String,
    role: String,
    content: String,
    provider_name: Option<String>,
    created_at: Option<String>,
}

impl From<ChatMessageRow> for ChatMessage {
    fn from(row: ChatMessageRow) -> Self {
        Self {
            id: row.id,
            video_id: row.video_id,
            role: ChatRole::parse(&row.role),
            content: row.content,
            provider_name: row.provider_name,
            created_at: row.created_at.unwrap_or_default(),
        }
    }
}

#[derive(Debug, Clone)]
pub struct ChatRepository {
    pool: SqlitePool,
}

impl ChatRepository {
    pub fn new(pool: SqlitePool) -> Self {
        Self { pool }
    }

    pub async fn append(&self, input: NewChatMessage) -> DbResult<ChatMessage> {
        let content = input.content.trim();
        if content.is_empty() {
            return Err(DbError::InvalidInput(
                "chat message content cannot be empty".to_string(),
            ));
        }

        let row = sqlx::query_as::<_, ChatMessageRow>(
            r#"
            INSERT INTO video_chat_messages (video_id, role, content, provider_name)
            VALUES (?1, ?2, ?3, ?4)
            RETURNING id, video_id, role, content, provider_name, created_at
            "#,
        )
        .bind(&input.video_id)
        .bind(input.role.as_str())
        .bind(content)
        .bind(input.provider_name)
        .fetch_one(&self.pool)
        .await?;

        Ok(row.into())
    }

    pub async fn list_by_video(&self, video_id: &str) -> DbResult<Vec<ChatMessage>> {
        let rows = sqlx::query_as::<_, ChatMessageRow>(
            r#"
            SELECT id, video_id, role, content, provider_name, created_at
            FROM video_chat_messages
            WHERE video_id = ?1
            ORDER BY id ASC
            "#,
        )
        .bind(video_id)
        .fetch_all(&self.pool)
        .await?;

        Ok(rows.into_iter().map(Into::into).collect())
    }

    pub async fn list_all(&self) -> DbResult<Vec<ChatMessage>> {
        let rows = sqlx::query_as::<_, ChatMessageRow>(
            r#"
            SELECT id, video_id, role, content, provider_name, created_at
            FROM video_chat_messages
            ORDER BY video_id ASC, id ASC
            "#,
        )
        .fetch_all(&self.pool)
        .await?;

        Ok(rows.into_iter().map(Into::into).collect())
    }

    pub async fn clear_for_video(&self, video_id: &str) -> DbResult<u64> {
        let result = sqlx::query("DELETE FROM video_chat_messages WHERE video_id = ?1")
            .bind(video_id)
            .execute(&self.pool)
            .await?;

        Ok(result.rows_affected())
    }
}

#[cfg(test)]
mod tests {
    use yt_core::{ChatRole, NewChatMessage, NewVideo};

    use crate::Database;

    #[tokio::test]
    async fn append_list_clear_and_cascade_chat_messages() {
        let db = Database::connect_in_memory().await.unwrap();
        db.videos()
            .create(NewVideo::new(
                "vid_chat_1",
                "https://youtu.be/vid_chat_1",
                "Chat Test",
                "Channel",
            ))
            .await
            .unwrap();

        let q = db
            .chat()
            .append(NewChatMessage {
                video_id: "vid_chat_1".to_string(),
                role: ChatRole::User,
                content: "Qual o tema principal?".to_string(),
                provider_name: None,
            })
            .await
            .unwrap();
        let a = db
            .chat()
            .append(NewChatMessage {
                video_id: "vid_chat_1".to_string(),
                role: ChatRole::Assistant,
                content: "Arquitetura Elm no Iced.".to_string(),
                provider_name: Some("Gemini Pessoal".to_string()),
            })
            .await
            .unwrap();

        let history = db.chat().list_by_video("vid_chat_1").await.unwrap();
        assert_eq!(history, vec![q, a]);

        let cleared = db.chat().clear_for_video("vid_chat_1").await.unwrap();
        assert_eq!(cleared, 2);
        assert!(db
            .chat()
            .list_by_video("vid_chat_1")
            .await
            .unwrap()
            .is_empty());
    }
}
