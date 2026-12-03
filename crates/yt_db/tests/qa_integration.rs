use std::path::PathBuf;
use std::time::{SystemTime, UNIX_EPOCH};

use yt_core::models::DEFAULT_FOLDER_ICON;
use yt_core::{
    AiProvider, ChatRole, LibraryExport, NewAiApiKey, NewChannel, NewChatMessage, NewFolder,
    NewVideo, TranscriptSource, UpdateAiApiKey, UpdateFolder, UpdateVideo, VideoFilter,
};
use yt_db::{Database, DbError};

fn sample_video(id: &str, title: &str, channel: &str) -> NewVideo {
    let mut video = NewVideo::new(
        id,
        format!("https://www.youtube.com/watch?v={id}"),
        title,
        channel,
    );
    video.thumbnail_url = Some(format!("https://i.ytimg.com/vi/{id}/hqdefault.jpg"));
    video.duration = Some("10:00".to_string());
    video
}

fn unique_temp_db_path(label: &str) -> PathBuf {
    let nanos = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .expect("system clock after UNIX_EPOCH")
        .as_nanos();
    std::env::temp_dir().join(format!(
        "vidkatalog_qa_{label}_{}_{nanos}.sqlite",
        std::process::id()
    ))
}

fn cleanup_sqlite_files(path: &PathBuf) {
    let _ = std::fs::remove_file(path);
    let _ = std::fs::remove_file(format!("{}-wal", path.display()));
    let _ = std::fs::remove_file(format!("{}-shm", path.display()));
}

#[tokio::test]
async fn folder_crud_validation_defaults_and_noop_update() {
    let db = Database::connect_in_memory().await.unwrap();
    let folders = db.folders();

    let created = folders
        .create(NewFolder::new("  Music  ").with_icon("   "))
        .await
        .unwrap();
    assert_eq!(created.name, "Music");
    assert_eq!(created.icon, DEFAULT_FOLDER_ICON);
    assert_eq!(created.position, 0);

    let unchanged = folders
        .update(created.id, UpdateFolder::default())
        .await
        .unwrap();
    assert_eq!(unchanged, created);

    let empty_name_err = folders
        .update(
            created.id,
            UpdateFolder {
                name: Some("   ".to_string()),
                ..Default::default()
            },
        )
        .await
        .unwrap_err();
    assert!(matches!(empty_name_err, DbError::InvalidInput(_)));

    let custom_icon = folders
        .update(
            created.id,
            UpdateFolder {
                icon: Some("  headphones  ".to_string()),
                ..Default::default()
            },
        )
        .await
        .unwrap();
    assert_eq!(custom_icon.icon, "headphones");

    let reset_icon = folders
        .update(
            created.id,
            UpdateFolder {
                icon: Some("   ".to_string()),
                ..Default::default()
            },
        )
        .await
        .unwrap();
    assert_eq!(reset_icon.icon, DEFAULT_FOLDER_ICON);

    assert!(!folders.delete(999_999).await.unwrap());
}

#[tokio::test]
async fn folder_ordering_uses_position_then_name_then_id() {
    let db = Database::connect_in_memory().await.unwrap();
    let folders = db.folders();

    let z_pos0 = folders
        .create(NewFolder::new("Zeta").with_position(0))
        .await
        .unwrap();
    let a_pos0_first = folders
        .create(NewFolder::new("Alpha").with_position(0))
        .await
        .unwrap();
    let a_pos0_second = folders
        .create(NewFolder::new("Alpha").with_position(0))
        .await
        .unwrap();
    let neg_pos = folders
        .create(NewFolder::new("Pinned").with_position(-1))
        .await
        .unwrap();

    let roots = folders.list_children(None).await.unwrap();
    assert_eq!(
        roots.iter().map(|f| f.id).collect::<Vec<_>>(),
        vec![neg_pos.id, a_pos0_first.id, a_pos0_second.id, z_pos0.id]
    );
}

#[tokio::test]
async fn folder_reparenting_allows_valid_move_and_blocks_direct_and_indirect_cycles() {
    let db = Database::connect_in_memory().await.unwrap();
    let folders = db.folders();

    let root_a = folders.create(NewFolder::new("Root A")).await.unwrap();
    let child_b = folders
        .create(NewFolder::new("Child B").with_parent(root_a.id))
        .await
        .unwrap();
    let grandchild_c = folders
        .create(NewFolder::new("Grandchild C").with_parent(child_b.id))
        .await
        .unwrap();
    let root_other = folders.create(NewFolder::new("Root Other")).await.unwrap();

    // Direct self-cycle: A -> A
    let direct_cycle = folders
        .update(
            root_a.id,
            UpdateFolder {
                parent_id: Some(Some(root_a.id)),
                ..Default::default()
            },
        )
        .await
        .unwrap_err();
    assert!(matches!(direct_cycle, DbError::InvalidInput(_)));

    // 2-node indirect cycle: A -> B -> A
    let two_node_cycle = folders
        .update(
            root_a.id,
            UpdateFolder {
                parent_id: Some(Some(child_b.id)),
                ..Default::default()
            },
        )
        .await
        .unwrap_err();
    assert!(matches!(two_node_cycle, DbError::InvalidInput(_)));

    // 3-node indirect cycle: A -> B -> C -> A
    let three_node_cycle = folders
        .update(
            root_a.id,
            UpdateFolder {
                parent_id: Some(Some(grandchild_c.id)),
                ..Default::default()
            },
        )
        .await
        .unwrap_err();
    assert!(matches!(three_node_cycle, DbError::InvalidInput(_)));

    // Tree root remains intact after rejected cycles
    let roots = folders.list_children(None).await.unwrap();
    assert_eq!(roots.len(), 2);

    // Valid reparenting into a separate branch succeeds
    let moved_b = folders
        .update(
            child_b.id,
            UpdateFolder {
                parent_id: Some(Some(root_other.id)),
                ..Default::default()
            },
        )
        .await
        .unwrap();
    assert_eq!(moved_b.parent_id, Some(root_other.id));
    assert!(folders
        .list_children(Some(root_a.id))
        .await
        .unwrap()
        .is_empty());
    assert_eq!(
        folders.list_children(Some(root_other.id)).await.unwrap(),
        vec![moved_b]
    );
}

#[tokio::test]
async fn folder_foreign_key_rejects_missing_parent_on_create_and_update() {
    let db = Database::connect_in_memory().await.unwrap();
    let folders = db.folders();

    let create_err = folders
        .create(NewFolder::new("Orphan").with_parent(404))
        .await
        .unwrap_err();
    assert!(matches!(create_err, DbError::Sqlx(_)));

    let existing = folders.create(NewFolder::new("Valid")).await.unwrap();
    let update_err = folders
        .update(
            existing.id,
            UpdateFolder {
                parent_id: Some(Some(404)),
                ..Default::default()
            },
        )
        .await
        .unwrap_err();
    assert!(matches!(update_err, DbError::Sqlx(_)));
}

#[tokio::test]
async fn folder_deep_cascade_delete_unfiles_videos_at_every_level_and_keeps_siblings() {
    let db = Database::connect_in_memory().await.unwrap();
    let folders = db.folders();
    let videos = db.videos();

    let root = folders.create(NewFolder::new("Engineering")).await.unwrap();
    let child = folders
        .create(NewFolder::new("Rust").with_parent(root.id))
        .await
        .unwrap();
    let grandchild = folders
        .create(NewFolder::new("GUI").with_parent(child.id))
        .await
        .unwrap();
    let sibling = folders.create(NewFolder::new("Music")).await.unwrap();

    let mut v_root = sample_video("vid_root", "Root Talk", "Conf");
    v_root.folder_id = Some(root.id);
    v_root.is_favorite = true;

    let mut v_child = sample_video("vid_child", "Rust Talk", "Conf");
    v_child.folder_id = Some(child.id);
    v_child.notes = Some("Keep this note".to_string());

    let mut v_grand = sample_video("vid_grand", "Iced Talk", "Conf");
    v_grand.folder_id = Some(grandchild.id);

    let mut v_sibling = sample_video("vid_sib", "Jazz", "Radio");
    v_sibling.folder_id = Some(sibling.id);

    videos.create(v_root).await.unwrap();
    videos.create(v_child).await.unwrap();
    videos.create(v_grand).await.unwrap();
    videos.create(v_sibling).await.unwrap();

    // Direct video count per folder (does not double-count descendants)
    assert_eq!(folders.count_videos(root.id).await.unwrap(), 1);
    assert_eq!(folders.count_videos(child.id).await.unwrap(), 1);
    assert_eq!(folders.count_videos(grandchild.id).await.unwrap(), 1);
    assert_eq!(folders.count_videos(999_999).await.unwrap(), 0);

    assert!(folders.delete(root.id).await.unwrap());

    assert_eq!(folders.get_by_id(root.id).await.unwrap(), None);
    assert_eq!(folders.get_by_id(child.id).await.unwrap(), None);
    assert_eq!(folders.get_by_id(grandchild.id).await.unwrap(), None);
    assert!(folders.get_by_id(sibling.id).await.unwrap().is_some());

    let unfiled = videos.list(VideoFilter::Unfiled).await.unwrap();
    assert_eq!(unfiled.len(), 3);

    let surviving_root = videos.get_by_id("vid_root").await.unwrap().unwrap();
    assert!(surviving_root.is_favorite);
    assert_eq!(surviving_root.folder_id, None);

    let surviving_child = videos.get_by_id("vid_child").await.unwrap().unwrap();
    assert_eq!(surviving_child.notes.as_deref(), Some("Keep this note"));
    assert_eq!(surviving_child.folder_id, None);

    let surviving_sib = videos.get_by_id("vid_sib").await.unwrap().unwrap();
    assert_eq!(surviving_sib.folder_id, Some(sibling.id));
}

#[tokio::test]
async fn video_create_and_update_validate_all_required_fields() {
    let db = Database::connect_in_memory().await.unwrap();
    let videos = db.videos();

    let invalid_cases = [
        NewVideo::new("   ", "https://youtu.be/a", "Title", "Channel"),
        NewVideo::new("vid1", "   ", "Title", "Channel"),
        NewVideo::new("vid1", "https://youtu.be/a", "   ", "Channel"),
        NewVideo::new("vid1", "https://youtu.be/a", "Title", "   "),
    ];
    for case in invalid_cases {
        let err = videos.create(case).await.unwrap_err();
        assert!(matches!(err, DbError::InvalidInput(_)));
    }

    let created = videos
        .create(NewVideo::new(
            "  vid_trim  ",
            "  https://youtu.be/vid_trim  ",
            "  Clean Title  ",
            "  Clean Channel  ",
        ))
        .await
        .unwrap();
    assert_eq!(created.id, "vid_trim");
    assert_eq!(created.url, "https://youtu.be/vid_trim");
    assert_eq!(created.title, "Clean Title");
    assert_eq!(created.channel_title, "Clean Channel");

    let bad_title = videos
        .update(
            "vid_trim",
            UpdateVideo {
                title: Some("   ".to_string()),
                ..Default::default()
            },
        )
        .await
        .unwrap_err();
    assert!(matches!(bad_title, DbError::InvalidInput(_)));

    let bad_channel = videos
        .update(
            "vid_trim",
            UpdateVideo {
                channel_title: Some("".to_string()),
                ..Default::default()
            },
        )
        .await
        .unwrap_err();
    assert!(matches!(bad_channel, DbError::InvalidInput(_)));
}

#[tokio::test]
async fn video_foreign_key_rejects_missing_folder() {
    let db = Database::connect_in_memory().await.unwrap();
    let videos = db.videos();

    let mut invalid_create = sample_video("vid_fk_1", "Title", "Channel");
    invalid_create.folder_id = Some(999);
    let err = videos.create(invalid_create).await.unwrap_err();
    assert!(matches!(err, DbError::Sqlx(_)));

    videos
        .create(sample_video("vid_fk_2", "Title", "Channel"))
        .await
        .unwrap();
    let move_err = videos
        .move_to_folder("vid_fk_2", Some(999))
        .await
        .unwrap_err();
    assert!(matches!(move_err, DbError::Sqlx(_)));
}

#[tokio::test]
async fn video_favorites_optional_fields_and_not_found_paths() {
    let db = Database::connect_in_memory().await.unwrap();
    let videos = db.videos();

    let mut input = sample_video("vid_opt", "Initial", "Channel 1");
    input.local_thumb_path = Some("/cache/vid_opt.jpg".to_string());
    input.notes = Some("First note".to_string());
    let created = videos.create(input).await.unwrap();

    // Toggle false -> true -> false
    let fav_on = videos.toggle_favorite(&created.id).await.unwrap();
    assert!(fav_on.is_favorite);
    let fav_off = videos.toggle_favorite(&created.id).await.unwrap();
    assert!(!fav_off.is_favorite);

    // Clear all optional fields explicitly with Some(None)
    let cleared = videos
        .update(
            &created.id,
            UpdateVideo {
                channel_title: Some("  Channel 2  ".to_string()),
                thumbnail_url: Some(None),
                local_thumb_path: Some(None),
                duration: Some(None),
                notes: Some(None),
                ..Default::default()
            },
        )
        .await
        .unwrap();
    assert_eq!(cleared.channel_title, "Channel 2");
    assert_eq!(cleared.thumbnail_url, None);
    assert_eq!(cleared.local_thumb_path, None);
    assert_eq!(cleared.duration, None);
    assert_eq!(cleared.notes, None);

    // NotFound errors across all mutation helpers
    assert!(matches!(
        videos.toggle_favorite("missing").await.unwrap_err(),
        DbError::NotFound {
            entity: "video",
            ..
        }
    ));
    assert!(matches!(
        videos.move_to_folder("missing", None).await.unwrap_err(),
        DbError::NotFound {
            entity: "video",
            ..
        }
    ));
    assert!(matches!(
        videos.update_notes("missing", None).await.unwrap_err(),
        DbError::NotFound {
            entity: "video",
            ..
        }
    ));
}

#[tokio::test]
async fn video_search_handles_empty_wildcards_backslashes_and_missing_matches() {
    let db = Database::connect_in_memory().await.unwrap();
    let videos = db.videos();

    let mut v1 = sample_video("v1", "snake_case in Rust", "Dev Channel");
    v1.notes = Some(r"Windows path C:\tools\yt".to_string());

    let v2 = sample_video("v2", "snakecase in Rust", "Another Channel");

    let mut v3 = sample_video("v3", "Discount 50% Guide", "Deals");
    v3.notes = None;

    videos.create(v1).await.unwrap();
    videos.create(v2).await.unwrap();
    videos.create(v3).await.unwrap();

    // Empty and whitespace queries return all videos
    assert_eq!(videos.search("").await.unwrap().len(), 3);
    assert_eq!(videos.search("   ").await.unwrap().len(), 3);

    // Underscore must match literal '_' only, NOT any single char
    let underscore_matches = videos.search("snake_case").await.unwrap();
    assert_eq!(underscore_matches.len(), 1);
    assert_eq!(underscore_matches[0].id, "v1");

    // Percent sign must match literal '%' only
    let percent_matches = videos.search("50%").await.unwrap();
    assert_eq!(percent_matches.len(), 1);
    assert_eq!(percent_matches[0].id, "v3");

    // Backslash escape handling
    let backslash_matches = videos.search(r"C:\tools").await.unwrap();
    assert_eq!(backslash_matches.len(), 1);
    assert_eq!(backslash_matches[0].id, "v1");

    // Non-matching query and nonexistent folder filter return empty vec
    assert!(videos.search("no_such_term_xyz").await.unwrap().is_empty());
    assert!(videos
        .list(VideoFilter::Folder(987_654))
        .await
        .unwrap()
        .is_empty());
}

#[tokio::test]
async fn file_database_persists_across_reopen_and_enforces_foreign_keys() {
    let db_path = unique_temp_db_path("persist");
    cleanup_sqlite_files(&db_path);

    let folder_id = {
        let db = Database::connect_file(&db_path).await.unwrap();
        let folder = db
            .folders()
            .create(NewFolder::new("Saved Talks"))
            .await
            .unwrap();
        let mut video = sample_video("persist001", "SQLite WAL Mode", "DB Talks");
        video.folder_id = Some(folder.id);
        video.is_favorite = true;
        db.videos().create(video).await.unwrap();
        db.close().await;
        folder.id
    };

    // Reopen using connection URL to validate Database::connect + migration idempotency
    let url = format!("sqlite://{}", db_path.display());
    let reopened = Database::connect(&url).await.unwrap();

    let fetched_folder = reopened.folders().get_by_id(folder_id).await.unwrap();
    assert!(fetched_folder.is_some());

    let fetched_video = reopened
        .videos()
        .get_by_id("persist001")
        .await
        .unwrap()
        .unwrap();
    assert_eq!(fetched_video.folder_id, Some(folder_id));
    assert!(fetched_video.is_favorite);

    // Verify PRAGMA foreign_keys = ON still holds after reopen
    let fk_err = reopened
        .videos()
        .move_to_folder("persist001", Some(999_999))
        .await
        .unwrap_err();
    assert!(matches!(fk_err, DbError::Sqlx(_)));

    reopened.close().await;
    cleanup_sqlite_files(&db_path);
}

#[tokio::test]
async fn connect_in_memory_url_supports_concurrent_queries_and_atomic_toggles() {
    let db = Database::connect("sqlite::memory:").await.unwrap();
    let videos = db.videos();
    let folders = db.folders();

    videos
        .create(sample_video("conc01", "Concurrency", "Async Lab"))
        .await
        .unwrap();

    let (r1, r2, f1, f2) = tokio::join!(
        videos.toggle_favorite("conc01"),
        videos.toggle_favorite("conc01"),
        folders.create(NewFolder::new("F1")),
        folders.create(NewFolder::new("F2")),
    );

    r1.unwrap();
    r2.unwrap();
    f1.unwrap();
    f2.unwrap();

    // Two toggles from false must end back at false
    let final_video = videos.get_by_id("conc01").await.unwrap().unwrap();
    assert!(!final_video.is_favorite);
    assert_eq!(folders.list_all().await.unwrap().len(), 2);
}

#[tokio::test]
async fn end_to_end_local_library_workflow() {
    let db = Database::connect_in_memory().await.unwrap();
    let folders = db.folders();
    let videos = db.videos();

    // 1. User builds sidebar tree
    let dev = folders.create(NewFolder::new("Dev")).await.unwrap();
    let rust = folders
        .create(NewFolder::new("Rust").with_parent(dev.id))
        .await
        .unwrap();
    let watch_later = folders.create(NewFolder::new("Watch Later")).await.unwrap();

    // 2. User saves videos (filed + unfiled)
    let mut v1 = sample_video("e2e_1", "Iced Elm Architecture", "Rust GUI");
    v1.folder_id = Some(rust.id);
    videos.create(v1).await.unwrap();

    let v2 = sample_video("e2e_2", "SQLx Migrations", "Backend Rust");
    videos.create(v2).await.unwrap();

    // 3. User favorites, annotates, and moves videos
    videos.toggle_favorite("e2e_1").await.unwrap();
    videos
        .update_notes("e2e_2", Some("Apply to VidKatalog".to_string()))
        .await
        .unwrap();
    videos
        .move_to_folder("e2e_2", Some(watch_later.id))
        .await
        .unwrap();

    assert_eq!(videos.list(VideoFilter::All).await.unwrap().len(), 2);
    assert_eq!(videos.list(VideoFilter::Favorites).await.unwrap().len(), 1);
    assert_eq!(videos.list(VideoFilter::Unfiled).await.unwrap().len(), 0);
    assert_eq!(folders.count_videos(rust.id).await.unwrap(), 1);
    assert_eq!(folders.count_videos(watch_later.id).await.unwrap(), 1);

    // 4. Local search finds video by note content
    let search_hits = videos.search("VidKatalog").await.unwrap();
    assert_eq!(search_hits.len(), 1);
    assert_eq!(search_hits[0].id, "e2e_2");

    // 5. Deleting parent folder removes subfolder and moves its video back to Unfiled
    assert!(folders.delete(dev.id).await.unwrap());
    let unfiled = videos.list(VideoFilter::Unfiled).await.unwrap();
    assert_eq!(unfiled.len(), 1);
    assert_eq!(unfiled[0].id, "e2e_1");
    assert!(unfiled[0].is_favorite);
}

#[tokio::test]
async fn video_tags_search_dedup_and_hash_only_query_regression() {
    let db = Database::connect_in_memory().await.unwrap();
    let videos = db.videos();

    let mut tagged = sample_video("tag_vid_1", "Async Rust Patterns", "Rust Lab");
    tagged.tags = vec![
        "#Rust".to_string(),
        "Async IO".to_string(),
        "rust".to_string(),
    ];
    let created = videos.create(tagged).await.unwrap();
    assert_eq!(
        created.tags,
        vec!["async-io".to_string(), "rust".to_string()]
    );

    let untagged = sample_video("tag_vid_2", "C# Basics", "DotNet");
    videos.create(untagged).await.unwrap();

    // Search with #tag matches tagged video
    let by_hash_tag = videos.search("#async-io").await.unwrap();
    assert_eq!(by_hash_tag.len(), 1);
    assert_eq!(by_hash_tag[0].id, "tag_vid_1");

    // Regression: bare "#" must NOT match every tagged video via LIKE '%%';
    // it should only match literal '#' in title/channel/notes ("C# Basics").
    let hash_only = videos.search("#").await.unwrap();
    assert_eq!(hash_only.len(), 1);
    assert_eq!(hash_only[0].id, "tag_vid_2");

    // Removing the only usage of a tag cleans up orphan rows
    let after_remove = videos.remove_tag("tag_vid_1", "async-io").await.unwrap();
    assert_eq!(after_remove.tags, vec!["rust".to_string()]);
    assert!(videos.search("#async-io").await.unwrap().is_empty());

    // Blank tag list is rejected
    let empty_tag_err = videos
        .add_tags("tag_vid_1", &["   ".to_string(), "###".to_string()])
        .await
        .unwrap_err();
    assert!(matches!(empty_tag_err, DbError::InvalidInput(_)));
}

#[tokio::test]
async fn video_notes_stay_synced_between_videos_and_video_notes_tables() {
    let db = Database::connect_in_memory().await.unwrap();
    let videos = db.videos();

    let mut input = sample_video("notes_sync_1", "Notes Sync", "Lab");
    input.notes = Some("Initial note".to_string());
    videos.create(input).await.unwrap();

    assert_eq!(
        videos
            .get_notes_by_video_id("notes_sync_1")
            .await
            .unwrap()
            .as_deref(),
        Some("Initial note")
    );

    // Updating notes via generic `update()` must synchronize `video_notes`
    let updated = videos
        .update(
            "notes_sync_1",
            UpdateVideo {
                notes: Some(Some("Updated via patch".to_string())),
                ..Default::default()
            },
        )
        .await
        .unwrap();
    assert_eq!(updated.notes.as_deref(), Some("Updated via patch"));
    assert_eq!(
        videos
            .get_notes_by_video_id("notes_sync_1")
            .await
            .unwrap()
            .as_deref(),
        Some("Updated via patch")
    );

    // Whitespace-only note clears both `videos.notes` and `video_notes`
    let cleared = videos
        .update_notes("notes_sync_1", Some("   ".to_string()))
        .await
        .unwrap();
    assert_eq!(cleared.notes, None);
    assert_eq!(
        videos.get_notes_by_video_id("notes_sync_1").await.unwrap(),
        None
    );
}

#[tokio::test]
async fn ai_keys_crud_default_promotion_and_secret_preservation() {
    let db = Database::connect_in_memory().await.unwrap();
    let keys = db.ai_keys();

    // Validation rejects blank name or blank secret
    assert!(matches!(
        keys.create(NewAiApiKey::new("  ", AiProvider::Gemini, "secret"))
            .await
            .unwrap_err(),
        DbError::InvalidInput(_)
    ));
    assert!(matches!(
        keys.create(NewAiApiKey::new("Valid", AiProvider::Gemini, "   "))
            .await
            .unwrap_err(),
        DbError::InvalidInput(_)
    ));

    let k1 = keys
        .create(NewAiApiKey::new(
            "Gemini 1",
            AiProvider::Gemini,
            "AIzaFirstSecret1",
        ))
        .await
        .unwrap();
    assert!(k1.is_default);

    // Second key explicitly marked as default unsets k1
    let mut k2_in = NewAiApiKey::new("OpenAI 2", AiProvider::OpenAiCompatible, "sk-second-secret");
    k2_in.is_default = true;
    k2_in.base_url = Some("https://api.openai.com/v1/".to_string());
    let k2 = keys.create(k2_in).await.unwrap();
    assert!(k2.is_default);
    assert_eq!(k2.base_url.as_deref(), Some("https://api.openai.com/v1"));

    let listed = keys.list_all().await.unwrap();
    assert_eq!(listed[0].id, k2.id);
    assert!(listed[0].is_default);
    assert!(!listed[1].is_default);

    // Update keeping secret (api_key: None) and update replacing secret
    let kept = keys
        .update(
            k2.id,
            UpdateAiApiKey {
                name: "OpenAI Renamed".to_string(),
                provider: AiProvider::OpenAiCompatible,
                api_key: None,
                model: Some("gpt-4o".to_string()),
                transcription_model: Some("whisper-1".to_string()),
                base_url: None,
            },
        )
        .await
        .unwrap();
    assert_eq!(kept.api_key, "sk-second-secret");
    assert_eq!(kept.model, "gpt-4o");

    let rotated = keys
        .update(
            k2.id,
            UpdateAiApiKey {
                name: "OpenAI Rotated".to_string(),
                provider: AiProvider::OpenAiCompatible,
                api_key: Some("sk-rotated-9999".to_string()),
                model: None,
                transcription_model: None,
                base_url: None,
            },
        )
        .await
        .unwrap();
    assert_eq!(rotated.api_key, "sk-rotated-9999");
    assert_eq!(
        rotated.model,
        AiProvider::OpenAiCompatible.default_chat_model()
    );

    // NotFound errors
    assert!(matches!(
        keys.set_default(999_999).await.unwrap_err(),
        DbError::NotFound {
            entity: "ai_api_key",
            ..
        }
    ));
    assert!(matches!(
        keys.update(
            999_999,
            UpdateAiApiKey {
                name: "Ghost".to_string(),
                provider: AiProvider::Gemini,
                api_key: None,
                model: None,
                transcription_model: None,
                base_url: None,
            }
        )
        .await
        .unwrap_err(),
        DbError::NotFound {
            entity: "ai_api_key",
            ..
        }
    ));

    // Deleting current default auto-promotes remaining key
    assert!(keys.delete(k2.id).await.unwrap());
    let after_delete = keys.list_all().await.unwrap();
    assert_eq!(after_delete.len(), 1);
    assert_eq!(after_delete[0].id, k1.id);
    assert!(after_delete[0].is_default);
}

#[tokio::test]
async fn transcripts_and_chat_enforce_foreign_keys_validation_and_cascade() {
    let db = Database::connect_in_memory().await.unwrap();

    // FK rejects nonexistent video_id
    assert!(matches!(
        db.transcripts()
            .upsert(
                "missing_vid",
                "[00:01] Text",
                TranscriptSource::Manual,
                None
            )
            .await
            .unwrap_err(),
        DbError::Sqlx(_)
    ));
    assert!(matches!(
        db.chat()
            .append(NewChatMessage {
                video_id: "missing_vid".to_string(),
                role: ChatRole::User,
                content: "Hello".to_string(),
                provider_name: None,
            })
            .await
            .unwrap_err(),
        DbError::Sqlx(_)
    ));

    db.videos()
        .create(sample_video("tr_chat_vid", "AI Integration", "Rust AI"))
        .await
        .unwrap();

    // Empty content rejected
    assert!(matches!(
        db.transcripts()
            .upsert("tr_chat_vid", "   ", TranscriptSource::Manual, None)
            .await
            .unwrap_err(),
        DbError::InvalidInput(_)
    ));
    assert!(matches!(
        db.chat()
            .append(NewChatMessage {
                video_id: "tr_chat_vid".to_string(),
                role: ChatRole::User,
                content: "   ".to_string(),
                provider_name: None,
            })
            .await
            .unwrap_err(),
        DbError::InvalidInput(_)
    ));

    db.transcripts()
        .upsert(
            "tr_chat_vid",
            "[00:01] Intro",
            TranscriptSource::YouTubeSubtitles,
            Some("pt"),
        )
        .await
        .unwrap();
    db.chat()
        .append(NewChatMessage {
            video_id: "tr_chat_vid".to_string(),
            role: ChatRole::User,
            content: "Pergunta 1".to_string(),
            provider_name: None,
        })
        .await
        .unwrap();
    db.chat()
        .append(NewChatMessage {
            video_id: "tr_chat_vid".to_string(),
            role: ChatRole::Assistant,
            content: "Resposta 1".to_string(),
            provider_name: Some("Gemini".to_string()),
        })
        .await
        .unwrap();

    assert_eq!(db.transcripts().list_all().await.unwrap().len(), 1);
    assert_eq!(db.chat().list_all().await.unwrap().len(), 2);

    // Deleting parent video cascades both transcript and chat history
    assert!(db.videos().delete("tr_chat_vid").await.unwrap());
    assert!(db.transcripts().list_all().await.unwrap().is_empty());
    assert!(db.chat().list_all().await.unwrap().is_empty());
}

#[tokio::test]
async fn library_json_export_is_complete_and_never_leaks_api_secrets() {
    let db = Database::connect_in_memory().await.unwrap();

    let catalog = db
        .folders()
        .create(NewFolder::new("Arquitetura"))
        .await
        .unwrap();
    db.channels()
        .subscribe(NewChannel::new("RustConf").with_url("https://www.youtube.com/@RustConf"))
        .await
        .unwrap();
    db.ai_keys()
        .create(NewAiApiKey::new(
            "Chave Privada",
            AiProvider::Gemini,
            "SUPER_SECRET_KEY_DO_NOT_EXPORT_999",
        ))
        .await
        .unwrap();

    let mut video = sample_video("export_vid1", "Clean Architecture", "RustConf");
    video.folder_id = Some(catalog.id);
    video.is_favorite = true;
    video.notes = Some("Revisar camada de domínio".to_string());
    video.tags = vec!["rust".to_string(), "arquitetura".to_string()];
    db.videos().create(video).await.unwrap();

    db.transcripts()
        .upsert(
            "export_vid1",
            "[00:00] Bem-vindos",
            TranscriptSource::YouTubeSubtitles,
            Some("pt"),
        )
        .await
        .unwrap();
    db.chat()
        .append(NewChatMessage {
            video_id: "export_vid1".to_string(),
            role: ChatRole::User,
            content: "Qual o resumo?".to_string(),
            provider_name: None,
        })
        .await
        .unwrap();

    let export = db.export_library().await.unwrap();
    let pretty_json = export.to_pretty_json().unwrap();

    // Security assertion: secret AI key must NEVER appear in exported JSON
    assert!(!pretty_json.contains("SUPER_SECRET_KEY_DO_NOT_EXPORT_999"));
    assert!(!pretty_json.contains("Chave Privada"));

    // Round-trip deserialization verifies portability
    let decoded: LibraryExport = serde_json::from_str(&pretty_json).unwrap();
    assert_eq!(decoded.app, "VidKatalog");
    assert_eq!(decoded.schema_version, 1);
    assert_eq!(decoded.catalogs.len(), 1);
    assert_eq!(decoded.subscribed_channels.len(), 1);
    assert_eq!(decoded.videos.len(), 1);
    assert_eq!(decoded.videos[0].tags.len(), 2);
    assert_eq!(decoded.transcripts.len(), 1);
    assert_eq!(decoded.chat_messages.len(), 1);
}
