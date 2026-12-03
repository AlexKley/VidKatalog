use sqlx::SqlitePool;
use yt_core::{TranscriptSource, VideoTranscript};

use crate::error::{DbError, DbResult};

#[derive(Debug, sqlx::FromRow)]
struct TranscriptRow {
    video_id: String,
    content: String,
    source: String,
    language: Option<String>,
    updated_at: Option<String>,
}

impl From<TranscriptRow> for VideoTranscript {
    fn from(row: TranscriptRow) -> Self {
        Self {
            video_id: row.video_id,
            content: row.content,
            source: TranscriptSource::parse(&row.source),
            language: row.language,
            updated_at: row.updated_at.unwrap_or_default(),
        }
    }
}

#[derive(Debug, Clone)]
pub struct TranscriptRepository {
    pool: SqlitePool,
}

impl TranscriptRepository {
    pub fn new(pool: SqlitePool) -> Self {
        Self { pool }
    }

    pub async fn upsert(
        &self,
        video_id: &str,
        content: &str,
        source: TranscriptSource,
        language: Option<&str>,
    ) -> DbResult<VideoTranscript> {
        let trimmed_content = content.trim();
        if trimmed_content.is_empty() {
            return Err(DbError::InvalidInput(
                "transcript content cannot be empty".to_string(),
            ));
        }

        let row = sqlx::query_as::<_, TranscriptRow>(
            r#"
            INSERT INTO video_transcripts (video_id, content, source, language, updated_at)
            VALUES (?1, ?2, ?3, ?4, CURRENT_TIMESTAMP)
            ON CONFLICT(video_id) DO UPDATE SET
                content = excluded.content,
                source = excluded.source,
                language = excluded.language,
                updated_at = CURRENT_TIMESTAMP
            RETURNING video_id, content, source, language, updated_at
            "#,
        )
        .bind(video_id)
        .bind(trimmed_content)
        .bind(source.as_str())
        .bind(language)
        .fetch_one(&self.pool)
        .await?;

        Ok(row.into())
    }

    pub async fn get_by_video_id(&self, video_id: &str) -> DbResult<Option<VideoTranscript>> {
        let row = sqlx::query_as::<_, TranscriptRow>(
            r#"
            SELECT video_id, content, source, language, updated_at
            FROM video_transcripts
            WHERE video_id = ?1
            "#,
        )
        .bind(video_id)
        .fetch_optional(&self.pool)
        .await?;

        Ok(row.map(Into::into))
    }

    pub async fn list_all(&self) -> DbResult<Vec<VideoTranscript>> {
        let rows = sqlx::query_as::<_, TranscriptRow>(
            r#"
            SELECT video_id, content, source, language, updated_at
            FROM video_transcripts
            ORDER BY updated_at DESC, video_id ASC
            "#,
        )
        .fetch_all(&self.pool)
        .await?;

        Ok(rows.into_iter().map(Into::into).collect())
    }

    pub async fn delete(&self, video_id: &str) -> DbResult<bool> {
        let result = sqlx::query("DELETE FROM video_transcripts WHERE video_id = ?1")
            .bind(video_id)
            .execute(&self.pool)
            .await?;

        Ok(result.rows_affected() > 0)
    }
}

#[cfg(test)]
mod tests {
    use yt_core::{NewVideo, TranscriptSource};

    use crate::Database;

    #[tokio::test]
    async fn upsert_get_update_and_cascade_delete_transcript() {
        let db = Database::connect_in_memory().await.unwrap();
        db.videos()
            .create(NewVideo::new(
                "vid_tr_1",
                "https://youtu.be/vid_tr_1",
                "Transcript Test",
                "Channel",
            ))
            .await
            .unwrap();

        let saved = db
            .transcripts()
            .upsert(
                "vid_tr_1",
                "[00:00] Olá mundo",
                TranscriptSource::YouTubeSubtitles,
                Some("pt"),
            )
            .await
            .unwrap();
        assert_eq!(saved.source, TranscriptSource::YouTubeSubtitles);
        assert_eq!(saved.language.as_deref(), Some("pt"));

        let updated = db
            .transcripts()
            .upsert(
                "vid_tr_1",
                "[00:00] Versão IA melhorada",
                TranscriptSource::AiTranscription,
                Some("pt-BR"),
            )
            .await
            .unwrap();
        assert_eq!(updated.source, TranscriptSource::AiTranscription);
        assert_eq!(updated.content, "[00:00] Versão IA melhorada");

        db.videos().delete("vid_tr_1").await.unwrap();
        assert_eq!(
            db.transcripts().get_by_video_id("vid_tr_1").await.unwrap(),
            None
        );
    }
}
