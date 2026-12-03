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

        let db = Self::from_pool(pool).await?;

        #[cfg(unix)]
        if let Some(file_path) = extract_sqlite_file_path(trimmed) {
            restrict_sqlite_file_permissions(&file_path);
        }

        Ok(db)
    }

    pub async fn connect_file(path: impl AsRef<Path>) -> DbResult<Self> {
        let path_ref = path.as_ref();
        #[cfg(unix)]
        if let Some(parent) = path_ref.parent() {
            if !parent.as_os_str().is_empty() && parent != std::env::temp_dir() {
                use std::os::unix::fs::PermissionsExt;
                if parent.is_dir() {
                    let _ =
                        std::fs::set_permissions(parent, std::fs::Permissions::from_mode(0o700));
                }
            }
        }

        let options = SqliteConnectOptions::new()
            .filename(path_ref)
            .create_if_missing(true)
            .foreign_keys(true)
            .journal_mode(SqliteJournalMode::Wal);

        let pool = SqlitePoolOptions::new()
            .max_connections(5)
            .connect_with(options)
            .await?;

        let db = Self::from_pool(pool).await?;

        #[cfg(unix)]
        restrict_sqlite_file_permissions(path_ref);

        Ok(db)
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
            app: "VidKatalog".to_string(),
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

#[cfg(unix)]
fn extract_sqlite_file_path(database_url: &str) -> Option<std::path::PathBuf> {
    let raw = database_url
        .strip_prefix("sqlite://")
        .or_else(|| database_url.strip_prefix("sqlite:"))
        .unwrap_or(database_url);
    let path_part = raw.split('?').next()?.trim();
    if path_part.is_empty() || path_part == ":memory:" {
        return None;
    }
    Some(std::path::PathBuf::from(path_part))
}

#[cfg(unix)]
fn restrict_sqlite_file_permissions(path: &Path) {
    use std::ffi::OsString;
    use std::os::unix::fs::PermissionsExt;

    if let Some(parent) = path.parent() {
        if !parent.as_os_str().is_empty() && parent != std::env::temp_dir() && parent.is_dir() {
            let _ = std::fs::set_permissions(parent, std::fs::Permissions::from_mode(0o700));
        }
    }

    let perms = std::fs::Permissions::from_mode(0o600);
    let _ = std::fs::set_permissions(path, perms.clone());
    for suffix in ["-wal", "-shm"] {
        let mut sidecar_os = OsString::from(path.as_os_str());
        sidecar_os.push(suffix);
        let sidecar = std::path::PathBuf::from(sidecar_os);
        if sidecar.exists() {
            let _ = std::fs::set_permissions(&sidecar, perms.clone());
        }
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
        assert_eq!(export.app, "VidKatalog");
        assert_eq!(export.catalogs.len(), 1);
        assert_eq!(export.subscribed_channels.len(), 1);
        assert_eq!(export.videos.len(), 1);
        assert_eq!(export.transcripts.len(), 1);
        assert_eq!(export.chat_messages.len(), 1);

        let json = export.to_pretty_json().unwrap();
        assert!(json.contains("\"VidKatalog\""));
        assert!(json.contains("\"Nota importante\""));
        assert!(json.contains("\"Resuma o vídeo\""));
    }
}
