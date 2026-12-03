use std::path::Path;
use std::str::FromStr;
use std::time::{SystemTime, UNIX_EPOCH};

use sqlx::sqlite::{SqliteConnectOptions, SqliteJournalMode, SqlitePoolOptions};
use sqlx::SqlitePool;
use yt_core::{LibraryExport, VideoFilter};

use crate::error::DbResult;
use crate::repositories::{
    AiKeyRepository, ChannelRepository, ChatRepository, FolderRepository, TranscriptRepository,
    VideoRepository,
};

#[derive(Debug, Clone)]
pub struct Database {
    pool: SqlitePool,
}

impl Database {
    pub async fn connect(database_url: &str) -> DbResult<Self> {
        let trimmed = database_url.trim();
        if trimmed == ":memory:" || trimmed == "sqlite::memory:" {
            return Self::connect_in_memory().await;
        }

        let options = SqliteConnectOptions::from_str(trimmed)?
            .create_if_missing(true)
            .foreign_keys(true)
            .journal_mode(SqliteJournalMode::Wal);

        let pool = SqlitePoolOptions::new()
            .max_connections(5)
            .connect_with(options)
            .await?;

        Self::from_pool(pool).await
    }

    pub async fn connect_file(path: impl AsRef<Path>) -> DbResult<Self> {
        let options = SqliteConnectOptions::new()
            .filename(path.as_ref())
            .create_if_missing(true)
            .foreign_keys(true)
            .journal_mode(SqliteJournalMode::Wal);

        let pool = SqlitePoolOptions::new()
            .max_connections(5)
            .connect_with(options)
            .await?;

        Self::from_pool(pool).await
    }

    pub async fn connect_in_memory() -> DbResult<Self> {
        let options = SqliteConnectOptions::from_str("sqlite::memory:")?.foreign_keys(true);

        let pool = SqlitePoolOptions::new()
            .max_connections(1)
            .connect_with(options)
            .await?;

        Self::from_pool(pool).await
    }

    async fn from_pool(pool: SqlitePool) -> DbResult<Self> {
        sqlx::migrate!("./migrations").run(&pool).await?;
        Ok(Self { pool })
    }

    pub fn pool(&self) -> &SqlitePool {
        &self.pool
    }

    pub fn folders(&self) -> FolderRepository {
        FolderRepository::new(self.pool.clone())
    }

    pub fn videos(&self) -> VideoRepository {
        VideoRepository::new(self.pool.clone())
    }

    pub fn channels(&self) -> ChannelRepository {
        ChannelRepository::new(self.pool.clone())
    }

    pub fn ai_keys(&self) -> AiKeyRepository {
        AiKeyRepository::new(self.pool.clone())
    }

    pub fn transcripts(&self) -> TranscriptRepository {
        TranscriptRepository::new(self.pool.clone())
    }

    pub fn chat(&self) -> ChatRepository {
        ChatRepository::new(self.pool.clone())
    }

    pub async fn export_library(&self) -> DbResult<LibraryExport> {
        let catalogs = self.folders().list_all().await?;
        let subscribed_channels = self.channels().list_all().await?;
        let videos = self.videos().list(VideoFilter::All).await?;
        let transcripts = self.transcripts().list_all().await?;
        let chat_messages = self.chat().list_all().await?;
        let exported_at_unix = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap_or_default()
            .as_secs();

        Ok(LibraryExport {
            app: "BeyondYouTube".to_string(),
            schema_version: 1,
            exported_at_unix,
            catalogs,
            subscribed_channels,
            videos,
            transcripts,
            chat_messages,
        })
    }

    pub async fn close(&self) {
        self.pool.close().await;
    }
}

#[cfg(test)]
mod tests {
    use yt_core::{ChatRole, NewChannel, NewChatMessage, NewFolder, NewVideo, TranscriptSource};

    use crate::Database;

    #[tokio::test]
    async fn exports_complete_library_snapshot_as_json() {
        let db = Database::connect_in_memory().await.unwrap();
        let cat = db
            .folders()
            .create(NewFolder::new("Estudos"))
            .await
            .unwrap();
        db.channels()
            .subscribe(NewChannel::new("Fireship"))
            .await
            .unwrap();
        let mut v = NewVideo::new(
            "dQw4w9WgXcQ",
            "https://www.youtube.com/watch?v=dQw4w9WgXcQ",
            "Rust Tour",
            "Fireship",
        );
        v.folder_id = Some(cat.id);
        v.notes = Some("Nota importante".to_string());
        v.tags = vec!["rust".to_string()];
        db.videos().create(v).await.unwrap();
        db.transcripts()
            .upsert(
                "dQw4w9WgXcQ",
                "[00:01] Olá",
                TranscriptSource::YouTubeSubtitles,
                Some("pt"),
            )
            .await
            .unwrap();
        db.chat()
            .append(NewChatMessage {
                video_id: "dQw4w9WgXcQ".to_string(),
                role: ChatRole::User,
                content: "Resuma o vídeo".to_string(),
                provider_name: None,
            })
            .await
            .unwrap();

        let export = db.export_library().await.unwrap();
        assert_eq!(export.app, "BeyondYouTube");
        assert_eq!(export.catalogs.len(), 1);
        assert_eq!(export.subscribed_channels.len(), 1);
        assert_eq!(export.videos.len(), 1);
        assert_eq!(export.transcripts.len(), 1);
        assert_eq!(export.chat_messages.len(), 1);

        let json = export.to_pretty_json().unwrap();
        assert!(json.contains("\"BeyondYouTube\""));
        assert!(json.contains("\"Nota importante\""));
        assert!(json.contains("\"Resuma o vídeo\""));
    }
}
