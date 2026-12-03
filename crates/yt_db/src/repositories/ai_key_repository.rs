use std::fmt;

use sqlx::SqlitePool;
use yt_core::{
    validate_ai_base_url, validate_ai_model_for_provider, AiApiKey, AiProvider, NewAiApiKey,
    UpdateAiApiKey,
};

use crate::error::{DbError, DbResult};

#[derive(sqlx::FromRow)]
struct AiApiKeyRow {
    id: i64,
    name: String,
    provider: String,
    api_key: String,
    model: String,
    transcription_model: Option<String>,
    base_url: Option<String>,
    is_default: bool,
    created_at: Option<String>,
}

impl fmt::Debug for AiApiKeyRow {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("AiApiKeyRow")
            .field("id", &self.id)
            .field("name", &self.name)
            .field("provider", &self.provider)
            .field("api_key", &"[REDACTED]")
            .field("model", &self.model)
            .field("transcription_model", &self.transcription_model)
            .field("base_url", &self.base_url)
            .field("is_default", &self.is_default)
            .field("created_at", &self.created_at)
            .finish()
    }
}

impl From<AiApiKeyRow> for AiApiKey {
    fn from(row: AiApiKeyRow) -> Self {
        Self {
            id: row.id,
            name: row.name,
            provider: AiProvider::parse(&row.provider),
            api_key: row.api_key,
            model: row.model,
            transcription_model: row.transcription_model,
            base_url: row.base_url,
            is_default: row.is_default,
            created_at: row.created_at.unwrap_or_default(),
        }
    }
}

#[derive(Debug, Clone)]
pub struct AiKeyRepository {
    pool: SqlitePool,
}

impl AiKeyRepository {
    pub fn new(pool: SqlitePool) -> Self {
        Self { pool }
    }

    pub async fn create(&self, input: NewAiApiKey) -> DbResult<AiApiKey> {
        let name = input.name.trim();
        if name.is_empty() {
            return Err(DbError::InvalidInput(
                "o nome da chave de IA não pode ser vazio".to_string(),
            ));
        }

        let api_key = input.api_key.trim();
        if api_key.is_empty() {
            return Err(DbError::InvalidInput(
                "a chave de API não pode ser vazia".to_string(),
            ));
        }

        let model = input
            .model
            .as_deref()
            .map(str::trim)
            .filter(|value| !value.is_empty())
            .unwrap_or_else(|| input.provider.default_chat_model())
            .to_string();
        validate_ai_model_for_provider(&model, input.provider)
            .map_err(|err| DbError::InvalidInput(err.to_string()))?;

        let transcription_model = match input
            .transcription_model
            .as_deref()
            .map(str::trim)
            .filter(|value| !value.is_empty())
        {
            Some(raw) => {
                validate_ai_model_for_provider(raw, input.provider)
                    .map_err(|err| DbError::InvalidInput(err.to_string()))?;
                Some(raw.to_string())
            }
            None => None,
        };

        let base_url = match input
            .base_url
            .as_deref()
            .map(str::trim)
            .filter(|value| !value.is_empty())
        {
            Some(raw) => {
                validate_ai_base_url(raw).map_err(|err| DbError::InvalidInput(err.to_string()))?;
                Some(raw.trim_end_matches('/').to_string())
            }
            None => None,
        };

        let mut tx = self.pool.begin().await?;

        let (existing_count,): (i64,) = sqlx::query_as("SELECT COUNT(*) FROM ai_api_keys")
            .fetch_one(&mut *tx)
            .await?;

        let should_be_default = input.is_default || existing_count == 0;
        if should_be_default {
            sqlx::query("UPDATE ai_api_keys SET is_default = 0")
                .execute(&mut *tx)
                .await?;
        }

        let row = sqlx::query_as::<_, AiApiKeyRow>(
            r#"
            INSERT INTO ai_api_keys (
                name, provider, api_key, model, transcription_model, base_url, is_default
            )
            VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7)
            RETURNING
                id, name, provider, api_key, model, transcription_model,
                base_url, is_default, created_at
            "#,
        )
        .bind(name)
        .bind(input.provider.as_str())
        .bind(api_key)
        .bind(model)
        .bind(transcription_model)
        .bind(base_url)
        .bind(should_be_default)
        .fetch_one(&mut *tx)
        .await?;

        tx.commit().await?;
        Ok(row.into())
    }

    pub async fn update(&self, id: i64, input: UpdateAiApiKey) -> DbResult<AiApiKey> {
        let name = input.name.trim();
        if name.is_empty() {
            return Err(DbError::InvalidInput(
                "o nome da chave de IA não pode ser vazio".to_string(),
            ));
        }

        let mut tx = self.pool.begin().await?;
        let existing = sqlx::query_as::<_, AiApiKeyRow>(
            r#"
            SELECT
                id, name, provider, api_key, model, transcription_model,
                base_url, is_default, created_at
            FROM ai_api_keys
            WHERE id = ?1
            "#,
        )
        .bind(id)
        .fetch_optional(&mut *tx)
        .await?
        .ok_or_else(|| DbError::NotFound {
            entity: "ai_api_key",
            identifier: id.to_string(),
        })?;

        let api_key = input
            .api_key
            .as_deref()
            .map(str::trim)
            .filter(|value| !value.is_empty())
            .map(str::to_string)
            .unwrap_or(existing.api_key);

        let model = input
            .model
            .as_deref()
            .map(str::trim)
            .filter(|value| !value.is_empty())
            .unwrap_or_else(|| input.provider.default_chat_model())
            .to_string();
        validate_ai_model_for_provider(&model, input.provider)
            .map_err(|err| DbError::InvalidInput(err.to_string()))?;

        let transcription_model = match input
            .transcription_model
            .as_deref()
            .map(str::trim)
            .filter(|value| !value.is_empty())
        {
            Some(raw) => {
                validate_ai_model_for_provider(raw, input.provider)
                    .map_err(|err| DbError::InvalidInput(err.to_string()))?;
                Some(raw.to_string())
            }
            None => None,
        };

        let base_url = match input
            .base_url
            .as_deref()
            .map(str::trim)
            .filter(|value| !value.is_empty())
        {
            Some(raw) => {
                validate_ai_base_url(raw).map_err(|err| DbError::InvalidInput(err.to_string()))?;
                Some(raw.trim_end_matches('/').to_string())
            }
            None => None,
        };

        let updated = sqlx::query_as::<_, AiApiKeyRow>(
            r#"
            UPDATE ai_api_keys
            SET name = ?1,
                provider = ?2,
                api_key = ?3,
                model = ?4,
                transcription_model = ?5,
                base_url = ?6
            WHERE id = ?7
            RETURNING
                id, name, provider, api_key, model, transcription_model,
                base_url, is_default, created_at
            "#,
        )
        .bind(name)
        .bind(input.provider.as_str())
        .bind(api_key)
        .bind(model)
        .bind(transcription_model)
        .bind(base_url)
        .bind(id)
        .fetch_one(&mut *tx)
        .await?;

        tx.commit().await?;
        Ok(updated.into())
    }

    pub async fn list_all(&self) -> DbResult<Vec<AiApiKey>> {
        let rows = sqlx::query_as::<_, AiApiKeyRow>(
            r#"
            SELECT
                id, name, provider, api_key, model, transcription_model,
                base_url, is_default, created_at
            FROM ai_api_keys
            ORDER BY is_default DESC, name COLLATE NOCASE ASC, id ASC
            "#,
        )
        .fetch_all(&self.pool)
        .await?;

        Ok(rows.into_iter().map(Into::into).collect())
    }

    pub async fn set_default(&self, id: i64) -> DbResult<AiApiKey> {
        let mut tx = self.pool.begin().await?;
        let exists = sqlx::query_as::<_, AiApiKeyRow>(
            r#"
            SELECT
                id, name, provider, api_key, model, transcription_model,
                base_url, is_default, created_at
            FROM ai_api_keys
            WHERE id = ?1
            "#,
        )
        .bind(id)
        .fetch_optional(&mut *tx)
        .await?;

        if exists.is_none() {
            return Err(DbError::NotFound {
                entity: "ai_api_key",
                identifier: id.to_string(),
            });
        }

        sqlx::query("UPDATE ai_api_keys SET is_default = 0")
            .execute(&mut *tx)
            .await?;

        let updated = sqlx::query_as::<_, AiApiKeyRow>(
            r#"
            UPDATE ai_api_keys
            SET is_default = 1
            WHERE id = ?1
            RETURNING
                id, name, provider, api_key, model, transcription_model,
                base_url, is_default, created_at
            "#,
        )
        .bind(id)
        .fetch_one(&mut *tx)
        .await?;

        tx.commit().await?;
        Ok(updated.into())
    }

    pub async fn delete(&self, id: i64) -> DbResult<bool> {
        let mut tx = self.pool.begin().await?;
        let result = sqlx::query("DELETE FROM ai_api_keys WHERE id = ?1")
            .bind(id)
            .execute(&mut *tx)
            .await?;

        if result.rows_affected() > 0 {
            let (defaults,): (i64,) =
                sqlx::query_as("SELECT COUNT(*) FROM ai_api_keys WHERE is_default = 1")
                    .fetch_one(&mut *tx)
                    .await?;
            if defaults == 0 {
                sqlx::query(
                    r#"
                    UPDATE ai_api_keys
                    SET is_default = 1
                    WHERE id = (SELECT id FROM ai_api_keys ORDER BY id ASC LIMIT 1)
                    "#,
                )
                .execute(&mut *tx)
                .await?;
            }
            tx.commit().await?;
            Ok(true)
        } else {
            tx.commit().await?;
            Ok(false)
        }
    }
}

#[cfg(test)]
mod tests {
    use yt_core::{AiProvider, NewAiApiKey};

    use crate::{Database, DbError};

    #[tokio::test]
    async fn create_multiple_named_keys_switch_default_and_delete() {
        let db = Database::connect_in_memory().await.unwrap();
        let repo = db.ai_keys();

        let err = repo
            .create(NewAiApiKey::new("  ", AiProvider::Gemini, "secret"))
            .await
            .unwrap_err();
        assert!(matches!(err, DbError::InvalidInput(_)));

        let first = repo
            .create(NewAiApiKey::new(
                "Gemini Pessoal",
                AiProvider::Gemini,
                "AIzaSyDemo12345678",
            ))
            .await
            .unwrap();
        assert!(first.is_default);
        assert_eq!(first.model, "gemini-2.5-flash");
        assert_eq!(first.masked_key(), "AIza••••5678");

        let mut second_input = NewAiApiKey::new(
            "Groq Trabalho",
            AiProvider::OpenAiCompatible,
            "gsk_1234567890",
        );
        second_input.base_url = Some("https://api.groq.com/openai/v1/".to_string());
        second_input.model = Some("llama-3.3-70b-versatile".to_string());
        let second = repo.create(second_input).await.unwrap();
        assert!(!second.is_default);
        assert_eq!(
            second.base_url.as_deref(),
            Some("https://api.groq.com/openai/v1")
        );

        let promoted = repo.set_default(second.id).await.unwrap();
        assert!(promoted.is_default);

        let all = repo.list_all().await.unwrap();
        assert_eq!(all.len(), 2);
        assert_eq!(all[0].id, second.id);
        assert!(!all[1].is_default);

        assert!(repo.delete(second.id).await.unwrap());
        let remaining = repo.list_all().await.unwrap();
        assert_eq!(remaining.len(), 1);
        assert!(remaining[0].is_default);

        // Update existing model while keeping original API key when api_key is None.
        let edited = repo
            .update(
                first.id,
                yt_core::UpdateAiApiKey {
                    name: "Gemini Pro".to_string(),
                    provider: AiProvider::Gemini,
                    api_key: None,
                    model: Some("gemini-2.5-pro".to_string()),
                    transcription_model: Some("gemini-2.5-flash".to_string()),
                    base_url: None,
                },
            )
            .await
            .unwrap();
        assert_eq!(edited.name, "Gemini Pro");
        assert_eq!(edited.model, "gemini-2.5-pro");
        assert_eq!(
            edited.transcription_model.as_deref(),
            Some("gemini-2.5-flash")
        );
        assert_eq!(edited.api_key, "AIzaSyDemo12345678");
    }
}
