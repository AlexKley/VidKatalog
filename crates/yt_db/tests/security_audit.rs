use std::time::{SystemTime, UNIX_EPOCH};

use yt_core::{
    AiProvider, ChatRole, NewAiApiKey, NewChannel, NewChatMessage, NewFolder, NewVideo,
    TranscriptSource, VideoFilter,
};
use yt_db::{Database, DbError};

const SQLI_PAYLOADS: &[&str] = &[
    "'; DROP TABLE videos; --",
    "' OR '1'='1",
    "\" OR \"1\"=\"1\" --",
    "test%' UNION SELECT api_key, name, provider, model, NULL, NULL, NULL, 0, NULL, NULL, NULL FROM ai_api_keys --",
    "Robert'); DELETE FROM folders; --",
    "1; ATTACH DATABASE '/tmp/pwn.db' AS pwn; --",
    "\\\\%_'; VACUUM; --",
    "null\0byte'; DROP TABLE tags; --",
];

#[tokio::test]
async fn sql_injection_payloads_are_neutralized_across_all_repositories() {
    let db = Database::connect_in_memory().await.unwrap();

    // Seed baseline records including a sensitive AI key to verify UNION/exfiltration fails.
    let baseline_folder = db
        .folders()
        .create(NewFolder::new("Baseline Catalog"))
        .await
        .unwrap();
    db.ai_keys()
        .create(NewAiApiKey::new(
            "Secret Provider",
            AiProvider::Gemini,
            "AIzaSy_SENSITIVE_DB_KEY",
        ))
        .await
        .unwrap();

    let mut baseline_video = NewVideo::new(
        "dQw4w9WgXcQ",
        "https://www.youtube.com/watch?v=dQw4w9WgXcQ",
        "Safe Video Title",
        "Safe Channel",
    );
    baseline_video.folder_id = Some(baseline_folder.id);
    baseline_video.tags = vec!["rust".to_string()];
    db.videos().create(baseline_video).await.unwrap();

    // Fuzz every repository write and query path with classic SQLi payloads.
    for (idx, payload) in SQLI_PAYLOADS.iter().enumerate() {
        // 1. Folder creation stores SQLi string literally without altering schema/rows.
        let folder = db
            .folders()
            .create(NewFolder::new(*payload))
            .await
            .expect("parameterized folder insert should succeed safely");
        assert_eq!(folder.name, payload.trim());

        // 2. Video search with SQLi / LIKE wildcard injection never dumps unrelated rows or breaks tables.
        let search_results = db
            .videos()
            .search(payload)
            .await
            .expect("parameterized video search should succeed safely");
        assert!(
            search_results.is_empty(),
            "SQLi search payload `{payload}` must not match Safe Video or leak ai_api_keys"
        );

        // 3. Video lookup / delete / tag operations treat SQLi as literal values.
        assert_eq!(db.videos().get_by_id(payload).await.unwrap(), None);
        assert!(!db.videos().delete(payload).await.unwrap());

        // 4. Channel subscribe & unsubscribe treat payload literally.
        let channel = db
            .channels()
            .subscribe(NewChannel::new(*payload))
            .await
            .unwrap();
        assert_eq!(channel.name, payload.trim());
        assert!(db.channels().unsubscribe(channel.id).await.unwrap());

        // 5. Video creation with SQLi in title/channel/notes/tags stores values literally.
        let vid_id = format!("secvid{:05}", idx);
        let mut v = NewVideo::new(
            &vid_id,
            format!("https://www.youtube.com/watch?v={vid_id}"),
            *payload,
            *payload,
        );
        v.notes = Some((*payload).to_string());
        v.tags = vec![(*payload).to_string()];
        let created = db.videos().create(v).await.unwrap();
        assert_eq!(created.title, payload.trim());

        // 6. Transcript & Chat repositories store SQLi literally.
        db.transcripts()
            .upsert(&vid_id, payload, TranscriptSource::Manual, Some(payload))
            .await
            .unwrap();
        db.chat()
            .append(NewChatMessage {
                video_id: vid_id.clone(),
                role: ChatRole::User,
                content: (*payload).to_string(),
                provider_name: Some((*payload).to_string()),
            })
            .await
            .unwrap();
    }

    // Verify original tables and baseline data survived completely intact.
    assert!(db
        .videos()
        .get_by_id("dQw4w9WgXcQ")
        .await
        .unwrap()
        .is_some());
    assert_eq!(
        db.videos().list(VideoFilter::All).await.unwrap().len(),
        1 + SQLI_PAYLOADS.len()
    );
    assert_eq!(
        db.folders().list_all().await.unwrap().len(),
        1 + SQLI_PAYLOADS.len()
    );

    // Verify export never leaks the stored AI key even after SQLi attempts.
    let export_json = db.export_library().await.unwrap().to_pretty_json().unwrap();
    assert!(!export_json.contains("AIzaSy_SENSITIVE_DB_KEY"));
}

#[tokio::test]
async fn giant_strings_do_not_crash_sqlite_persistence_or_search() {
    let db = Database::connect_in_memory().await.unwrap();
    let giant_title = "T".repeat(128 * 1024);
    let giant_notes = "N".repeat(256 * 1024);
    let giant_query = "%_\\".repeat(4_096);

    let mut v = NewVideo::new(
        "dQw4w9WgXcQ",
        "https://www.youtube.com/watch?v=dQw4w9WgXcQ",
        giant_title.clone(),
        "Channel",
    );
    v.notes = Some(giant_notes.clone());

    let saved = db.videos().create(v).await.unwrap();
    assert_eq!(saved.title.len(), giant_title.len());
    assert_eq!(
        saved.notes.as_deref().map(str::len),
        Some(giant_notes.len())
    );

    let hits = db.videos().search(&giant_query).await.unwrap();
    assert!(hits.is_empty());
}

#[tokio::test]
async fn sec01_sec02_sec06_sec09_db_rejects_malicious_ids_urls_thumbnails_and_ai_config() {
    let db = Database::connect_in_memory().await.unwrap();

    // Invalid video ID (path traversal)
    let bad_id = NewVideo::new(
        "../../evil",
        "https://www.youtube.com/watch?v=dQw4w9WgXcQ",
        "Tampered",
        "Channel",
    );
    assert!(matches!(
        db.videos().create(bad_id).await.unwrap_err(),
        DbError::InvalidInput(_)
    ));

    // CLI argument injection payload in video URL
    let arg_inj = NewVideo::new(
        "dQw4w9WgXcQ",
        "--exec=benign_audit_marker",
        "Tampered",
        "Channel",
    );
    assert!(matches!(
        db.videos().create(arg_inj).await.unwrap_err(),
        DbError::InvalidInput(_)
    ));

    // Dangerous URI scheme in video URL
    let file_uri = NewVideo::new("dQw4w9WgXcQ", "file:///etc/passwd", "Tampered", "Channel");
    assert!(matches!(
        db.videos().create(file_uri).await.unwrap_err(),
        DbError::InvalidInput(_)
    ));

    // Untrusted SSRF thumbnail URL
    let mut ssrf_thumb = NewVideo::new(
        "dQw4w9WgXcQ",
        "https://www.youtube.com/watch?v=dQw4w9WgXcQ",
        "Tampered",
        "Channel",
    );
    ssrf_thumb.thumbnail_url = Some("http://169.254.169.254/latest/meta-data/".to_string());
    assert!(matches!(
        db.videos().create(ssrf_thumb).await.unwrap_err(),
        DbError::InvalidInput(_)
    ));

    // Untrusted channel URL
    let bad_channel = NewChannel::new("Evil").with_url("file:///etc/passwd");
    assert!(matches!(
        db.channels().subscribe(bad_channel).await.unwrap_err(),
        DbError::InvalidInput(_)
    ));

    // Cleartext remote AI base_url and path-traversal AI model name
    let mut cleartext_ai = NewAiApiKey::new("Bad HTTP", AiProvider::OpenAiCompatible, "sk-test");
    cleartext_ai.base_url = Some("http://api.external.example/v1".to_string());
    assert!(matches!(
        db.ai_keys().create(cleartext_ai).await.unwrap_err(),
        DbError::InvalidInput(_)
    ));

    let mut bad_model = NewAiApiKey::new("Bad Model", AiProvider::Gemini, "AIzaTest");
    bad_model.model = Some("../../admin".to_string());
    assert!(matches!(
        db.ai_keys().create(bad_model).await.unwrap_err(),
        DbError::InvalidInput(_)
    ));

    let mut slash_gemini_model = NewAiApiKey::new("Slash Gemini", AiProvider::Gemini, "AIzaTest");
    slash_gemini_model.model = Some("models/other".to_string());
    assert!(matches!(
        db.ai_keys().create(slash_gemini_model).await.unwrap_err(),
        DbError::InvalidInput(_)
    ));

    let mut query_base_url =
        NewAiApiKey::new("Query Base URL", AiProvider::OpenAiCompatible, "sk-test");
    query_base_url.base_url = Some("https://api.openai.com/v1?x=1".to_string());
    assert!(matches!(
        db.ai_keys().create(query_base_url).await.unwrap_err(),
        DbError::InvalidInput(_)
    ));
}

#[cfg(unix)]
#[tokio::test]
async fn sec05_sqlite_database_file_enforces_owner_only_permissions() {
    use std::os::unix::fs::PermissionsExt;

    let nanos = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap()
        .as_nanos();
    let dir = std::env::temp_dir().join(format!(
        "vidkatalog_sec05_perms_{}_{nanos}",
        std::process::id()
    ));
    std::fs::create_dir_all(&dir).unwrap();
    let db_path = dir.join("library.db");

    let db = Database::connect_file(&db_path).await.unwrap();
    let db_mode = std::fs::metadata(&db_path).unwrap().permissions().mode() & 0o777;
    assert_eq!(db_mode, 0o600, "SQLite DB file must be restricted to 0600");

    let dir_mode = std::fs::metadata(&dir).unwrap().permissions().mode() & 0o777;
    assert_eq!(
        dir_mode, 0o700,
        "App data directory must be restricted to 0700"
    );

    db.close().await;
    let _ = std::fs::remove_dir_all(&dir);
}
