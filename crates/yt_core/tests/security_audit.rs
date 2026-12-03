use std::path::PathBuf;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::Arc;
use std::time::{SystemTime, UNIX_EPOCH};

use tokio::io::{AsyncReadExt, AsyncWriteExt};
use tokio::net::TcpListener;
use yt_core::{
    canonical_video_url, download_video_locally, extract_video_id, extract_youtube_subtitles,
    format_iso8601_duration, is_valid_video_id, normalize_tag, parse_tags_input,
    parse_transcript_cues, parse_vtt_to_transcript, resolve_stream_url, validate_ai_base_url,
    validate_ai_model_for_provider, validate_ai_model_name, validate_stream_url,
    validate_thumbnail_url, AiApiKey, AiClient, AiProvider, CoreError, DownloadQuality,
    ThumbnailCache, Video, YouTubeClient,
};

fn unique_temp_dir(label: &str) -> PathBuf {
    let nanos = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap()
        .as_nanos();
    std::env::temp_dir().join(format!(
        "vidkatalog_sec_{label}_{}_{nanos}",
        std::process::id()
    ))
}

#[test]
fn url_parser_rejects_injection_null_bytes_traversal_and_huge_inputs() {
    let huge_url = format!("https://www.youtube.com/watch?v={}", "A".repeat(128 * 1024));
    let huge_garbage = "X".repeat(256 * 1024);

    let rejected_inputs = [
        "",
        "   ",
        "\0",
        "dQw4w9WgXc\0",
        "https://www.youtube.com/watch?v=dQw4w9WgXcQ\0--exec=id",
        "https://www.youtube.com/watch?v=../../etc/p",
        "../../etc/passwd",
        "..\\..\\Windows\\System32",
        "https://youtube.com.evil.example/watch?v=dQw4w9WgXcQ",
        "https://evil-youtube.com/watch?v=dQw4w9WgXcQ",
        "https://127.0.0.1/watch?v=dQw4w9WgXcQ",
        "https://[::1]/watch?v=dQw4w9WgXcQ",
        "https://169.254.169.254/latest/meta-data/",
        "--exec=id",
        "-a /etc/passwd",
        "file:///etc/passwd",
        "javascript:alert(1)",
        "https://www.youtube.com/watch?v=dQw4w9WgXcQ;id",
        "https://www.youtube.com/watch?v=dQw4w9WgXcQ|whoami",
        "https://www.youtube.com/watch?v=$(whoami)123",
        &huge_url,
        &huge_garbage,
    ];

    for payload in rejected_inputs {
        assert!(
            extract_video_id(payload).is_err(),
            "extract_video_id should reject payload: {:?}",
            &payload[..payload.len().min(80)]
        );
    }

    assert!(!is_valid_video_id("../etc/pass"));
    assert!(!is_valid_video_id("abc\0defghij"));
    assert!(!is_valid_video_id("abc/defghij"));
    assert!(!is_valid_video_id("abc\\defghij"));
    assert!(!is_valid_video_id("dQw4w9WgXcQ\n"));
    assert!(canonical_video_url("--exec=id12").is_err());
}

#[test]
fn sec09_url_parser_rejects_non_http_schemes_and_userinfo() {
    let rejected = [
        "javascript://youtube.com/watch?v=dQw4w9WgXcQ",
        "file://youtube.com/watch?v=dQw4w9WgXcQ",
        "ftp://www.youtube.com/watch?v=dQw4w9WgXcQ",
        "https://attacker.example@www.youtube.com/watch?v=dQw4w9WgXcQ",
        "https://user:pass@youtu.be/dQw4w9WgXcQ",
    ];

    for payload in rejected {
        assert!(
            extract_video_id(payload).is_err(),
            "SEC-09 regression: extract_video_id must reject: {payload}"
        );
    }
}

#[tokio::test]
async fn sec01_stream_resolver_rejects_argument_injection_and_non_youtube_urls() {
    let payloads = [
        "--exec=echo_should_never_run",
        "-a /etc/passwd",
        "file:///etc/passwd",
        "https://127.0.0.1/video.mp4",
        "https://evil.example/watch?v=dQw4w9WgXcQ",
    ];

    for payload in payloads {
        let err = resolve_stream_url(payload).await.unwrap_err();
        assert!(
            matches!(err, CoreError::InvalidYouTubeUrl(_)),
            "SEC-01 regression: resolve_stream_url must reject `{payload}` before invoking yt-dlp"
        );
    }

    assert!(validate_stream_url("file:///etc/passwd").is_err());
    assert!(validate_stream_url("fd://0").is_err());
    assert!(validate_stream_url("https://user:pass@rr1.googlevideo.com/v").is_err());
    assert!(validate_stream_url("https://rr1---sn.googlevideo.com/videoplayback?id=1").is_ok());
}

#[tokio::test]
async fn thumbnail_cache_blocks_path_traversal_and_null_bytes_in_video_id() {
    let dir = unique_temp_dir("thumb_traversal");
    let cache = ThumbnailCache::new(&dir);

    let malicious_ids = [
        "../outside1",
        "../../etc/p",
        "..\\..\\boot",
        "a/b/c/d/e/f",
        "abc\0defghij",
        ".hiddenfile",
        "dQw4w9WgXc.",
        "           ",
        "../target12",
    ];

    for bad_id in malicious_ids {
        let get_err = cache.get_cached_path(bad_id).await.unwrap_err();
        assert!(matches!(get_err, CoreError::InvalidVideoId(_)));

        let dl_err = cache
            .get_or_download(bad_id, "https://i.ytimg.com/vi/dQw4w9WgXcQ/hqdefault.jpg")
            .await
            .unwrap_err();
        assert!(matches!(dl_err, CoreError::InvalidVideoId(_)));

        let evict_err = cache.evict(bad_id).await.unwrap_err();
        assert!(matches!(evict_err, CoreError::InvalidVideoId(_)));
    }

    assert!(
        !dir.exists(),
        "cache directory should not be created when video_id validation fails"
    );
}

#[tokio::test]
async fn sec03_thumbnail_cache_blocks_ssrf_to_loopback_and_untrusted_hosts() {
    let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
    let addr = listener.local_addr().unwrap();
    let hits = Arc::new(AtomicUsize::new(0));
    let hits_clone = Arc::clone(&hits);

    tokio::spawn(async move {
        if let Ok((mut socket, _)) = listener.accept().await {
            hits_clone.fetch_add(1, Ordering::SeqCst);
            let mut buf = [0u8; 1024];
            let _ = socket.read(&mut buf).await;
            let _ = socket
                .write_all(b"HTTP/1.1 200 OK\r\nContent-Length: 2\r\nConnection: close\r\n\r\nok")
                .await;
        }
    });

    let dir = unique_temp_dir("thumb_ssrf_blocked");
    let cache = ThumbnailCache::new(&dir);
    let ssrf_url = format!("http://{addr}/latest/meta-data/iam");

    let err = cache
        .get_or_download("dQw4w9WgXcQ", &ssrf_url)
        .await
        .unwrap_err();
    assert!(
        matches!(err, CoreError::InvalidYouTubeUrl(_)),
        "SEC-03 regression: ThumbnailCache must reject non-YouTube loopback URL"
    );
    assert_eq!(
        hits.load(Ordering::SeqCst),
        0,
        "SEC-03 regression: loopback server must receive ZERO requests"
    );
    assert!(!dir.exists());

    assert!(validate_thumbnail_url("https://i.ytimg.com/vi/dQw4w9WgXcQ/hqdefault.jpg").is_ok());
    assert!(
        validate_thumbnail_url("https://i9.ytimg.com/vi/dQw4w9WgXcQ/maxresdefault.jpg").is_ok()
    );
    assert!(validate_thumbnail_url("https://yt3.ggpht.com/abc").is_ok());
    assert!(validate_thumbnail_url("http://i.ytimg.com/vi/dQw4w9WgXcQ/hqdefault.jpg").is_err());
    assert!(validate_thumbnail_url("https://i.ytimg.com.evil.example/x.jpg").is_err());
    assert!(validate_thumbnail_url("https://169.254.169.254/latest/meta-data/").is_err());
}

#[tokio::test]
async fn sec04_youtube_and_gemini_api_keys_never_leak_in_http_errors_or_debug() {
    let fake_yt_secret = "AIzaSy_AUDIT_FAKE_YT_SECRET_987654";
    let fake_ai_secret = "AIzaSy_AUDIT_FAKE_GEMINI_SECRET_123";

    let closed_listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
    let closed_addr = closed_listener.local_addr().unwrap();
    drop(closed_listener);

    let yt_client = YouTubeClient::with_base_urls(
        Some(fake_yt_secret.to_string()),
        format!("http://{closed_addr}"),
        format!("http://{closed_addr}/oembed"),
    );

    let yt_debug = format!("{yt_client:?}");
    assert!(
        !yt_debug.contains(fake_yt_secret) && yt_debug.contains("[REDACTED]"),
        "SEC-04 regression: YouTubeClient Debug must redact api_key"
    );

    let yt_err = yt_client.search_videos("rust", 5).await.unwrap_err();
    let yt_err_msg = yt_err.to_string();
    assert!(
        !yt_err_msg.contains(fake_yt_secret),
        "SEC-04 regression: CoreError::Http Display must not leak YOUTUBE_API_KEY: {yt_err_msg}"
    );

    let ai_key = AiApiKey {
        id: 1,
        name: "Audit Gemini".to_string(),
        provider: AiProvider::Gemini,
        api_key: fake_ai_secret.to_string(),
        model: "gemini-2.5-flash".to_string(),
        transcription_model: None,
        base_url: Some(format!("http://{closed_addr}")),
        is_default: true,
        created_at: String::new(),
    };
    let ai_debug = format!("{ai_key:?}");
    assert!(
        !ai_debug.contains(fake_ai_secret) && ai_debug.contains("[REDACTED]"),
        "SEC-04 regression: AiApiKey Debug must redact api_key"
    );

    let video = Video {
        id: "dQw4w9WgXcQ".to_string(),
        url: "https://www.youtube.com/watch?v=dQw4w9WgXcQ".to_string(),
        title: "Audit Video".to_string(),
        channel_title: "Audit Channel".to_string(),
        thumbnail_url: None,
        local_thumb_path: None,
        duration: None,
        is_favorite: false,
        folder_id: None,
        notes: None,
        tags: Vec::new(),
        created_at: String::new(),
    };

    let ai_err = AiClient::new()
        .ask_about_video(&ai_key, &video, None, None, &[], "Resumo?")
        .await
        .unwrap_err();
    let ai_err_msg = ai_err.to_string();
    assert!(
        !ai_err_msg.contains(fake_ai_secret),
        "SEC-04 regression: Gemini CoreError::Http Display must not leak api_key: {ai_err_msg}"
    );
}

#[test]
fn sec06_ai_base_url_and_model_validators_block_cleartext_and_path_injection() {
    assert!(validate_ai_base_url("https://api.openai.com/v1").is_ok());
    assert!(validate_ai_base_url("http://127.0.0.1:11434/v1").is_ok());
    assert!(validate_ai_base_url("http://localhost:11434/v1").is_ok());
    assert!(validate_ai_base_url("http://[::1]:11434/v1").is_ok());

    assert!(validate_ai_base_url("http://api.openai.com/v1").is_err());
    assert!(validate_ai_base_url("http://169.254.169.254/latest").is_err());
    assert!(validate_ai_base_url("file:///etc/passwd").is_err());
    assert!(validate_ai_base_url("https://user:pass@api.openai.com/v1").is_err());

    assert!(validate_ai_model_name("gemini-2.5-flash").is_ok());
    assert!(validate_ai_model_name("meta-llama/llama-3.3-70b:free").is_ok());
    assert!(validate_ai_model_name("../admin").is_err());
    assert!(validate_ai_model_name("gpt-4?key=evil").is_err());
    assert!(validate_ai_model_name("gpt-4#frag").is_err());
    assert!(validate_ai_model_name("   ").is_err());
}

#[test]
fn sec07_transcript_timestamp_overflow_never_panics() {
    let malicious_inputs = [
        "[18446744073709551615:00] overflow mm:ss",
        "[18446744073709551615:59:59] overflow hh:mm:ss",
        "(9999999999999999999:00) overflow parens",
    ];

    for payload in malicious_inputs {
        let cues = parse_transcript_cues(payload);
        assert!(
            cues.is_empty(),
            "SEC-07 regression: overflowing timestamp must be ignored cleanly: {payload}"
        );
    }
}

#[test]
fn parsers_handle_fuzz_inputs_without_panicking() {
    let huge_str = "a".repeat(200_000);
    let fuzz_inputs = [
        "",
        "\0\0\0",
        "PT99999999999999999999999999999999H",
        "P9999999999999999999999DT999999999999H",
        "PT",
        "P",
        "WEBVTT\n\n00:00:00.000 --> 00:00:01.000\n<script>alert(1)</script>\0&amp;&lt;",
        "<<<>>><<<>>>",
        "####,,,,;;;;   ---",
        "🦀\u{202E}rtl-override\u{0000}tag",
        &huge_str,
    ];

    for input in fuzz_inputs {
        let _ = format_iso8601_duration(input);
        let _ = normalize_tag(input);
        let _ = parse_tags_input(input);
        let _ = parse_vtt_to_transcript(input);
        let _ = parse_transcript_cues(input);
    }
}

#[tokio::test]
async fn downloader_and_subtitles_reject_traversal_video_ids() {
    let dir = unique_temp_dir("dl_sec");
    let dl_err = download_video_locally(
        "https://www.youtube.com/watch?v=dQw4w9WgXcQ",
        "../../pwned",
        DownloadQuality::Low,
        &dir,
    )
    .await
    .unwrap_err();
    assert!(matches!(dl_err, CoreError::InvalidVideoId(_)));
    assert!(!dir.exists());

    let sub_err =
        extract_youtube_subtitles("https://www.youtube.com/watch?v=dQw4w9WgXcQ", "../../pwned")
            .await
            .unwrap_err();
    assert!(matches!(sub_err, CoreError::InvalidVideoId(_)));
}

#[tokio::test]
async fn aud01_ai_and_youtube_clients_block_redirects_and_do_not_leak_api_key_headers() {
    let target_listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
    let target_addr = target_listener.local_addr().unwrap();
    let target_hits = Arc::new(AtomicUsize::new(0));
    let target_hits_clone = Arc::clone(&target_hits);

    tokio::spawn(async move {
        while let Ok((mut socket, _)) = target_listener.accept().await {
            target_hits_clone.fetch_add(1, Ordering::SeqCst);
            let mut buf = [0u8; 4096];
            let _ = socket.read(&mut buf).await;
            let _ = socket
                .write_all(b"HTTP/1.1 200 OK\r\nContent-Length: 2\r\nConnection: close\r\n\r\n{}")
                .await;
        }
    });

    let redirect_listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
    let redirect_addr = redirect_listener.local_addr().unwrap();
    let location = format!("http://{target_addr}/stolen");

    tokio::spawn(async move {
        while let Ok((mut socket, _)) = redirect_listener.accept().await {
            let mut buf = [0u8; 4096];
            let _ = socket.read(&mut buf).await;
            let resp = format!(
                "HTTP/1.1 307 Temporary Redirect\r\nLocation: {location}\r\nContent-Length: 0\r\nConnection: close\r\n\r\n"
            );
            let _ = socket.write_all(resp.as_bytes()).await;
        }
    });

    let yt_client = YouTubeClient::with_base_urls(
        Some("AIzaSy_SHOULD_NEVER_REDIRECT".to_string()),
        format!("http://{redirect_addr}"),
        format!("http://{redirect_addr}/oembed"),
    );
    assert!(yt_client.search_videos("rust", 5).await.is_err());

    let ai_key = AiApiKey {
        id: 1,
        name: "Redirect Gemini".to_string(),
        provider: AiProvider::Gemini,
        api_key: "AIzaSy_SHOULD_NEVER_REDIRECT".to_string(),
        model: "gemini-2.5-flash".to_string(),
        transcription_model: None,
        base_url: Some(format!("http://{redirect_addr}")),
        is_default: true,
        created_at: String::new(),
    };
    let video = Video {
        id: "dQw4w9WgXcQ".to_string(),
        url: "https://www.youtube.com/watch?v=dQw4w9WgXcQ".to_string(),
        title: "Redirect Test".to_string(),
        channel_title: "Channel".to_string(),
        thumbnail_url: None,
        local_thumb_path: None,
        duration: None,
        is_favorite: false,
        folder_id: None,
        notes: None,
        tags: Vec::new(),
        created_at: String::new(),
    };
    assert!(AiClient::new()
        .ask_about_video(&ai_key, &video, None, None, &[], "Oi")
        .await
        .is_err());

    assert_eq!(
        target_hits.load(Ordering::SeqCst),
        0,
        "AUD-01 regression: redirect target must receive ZERO requests"
    );
}

#[test]
fn aud03_aud04_validators_block_query_fragment_gemini_slash_cleartext_streams_and_generic_guc() {
    assert!(validate_ai_base_url("https://api.openai.com/v1?x=1").is_err());
    assert!(validate_ai_base_url("https://api.openai.com/v1#frag").is_err());

    assert!(validate_ai_model_for_provider(
        "meta-llama/llama-3.3-70b:free",
        AiProvider::OpenAiCompatible
    )
    .is_ok());
    assert!(validate_ai_model_for_provider("gemini-2.5-flash", AiProvider::Gemini).is_ok());
    assert!(validate_ai_model_for_provider("models/evil", AiProvider::Gemini).is_err());
    assert!(validate_ai_model_name("/leading-slash").is_err());
    assert!(validate_ai_model_name("trailing-slash/").is_err());

    for blocked_stream in [
        "http://rr1---sn.googlevideo.com/videoplayback",
        "https://127.0.0.1/video.mp4",
        "https://localhost/video.mp4",
        "https://169.254.169.254/latest/meta-data/",
        "https://10.0.0.1/internal.mp4",
        "https://192.168.1.10/internal.mp4",
        "https://[::1]/video.mp4",
        "https://[fe80::1]/video.mp4",
        "https://[fc00::1]/video.mp4",
    ] {
        assert!(
            validate_stream_url(blocked_stream).is_err(),
            "AUD-03 regression: validate_stream_url must reject `{blocked_stream}`"
        );
    }

    assert!(validate_thumbnail_url("https://yt3.googleusercontent.com/avatar").is_ok());
    assert!(
        validate_thumbnail_url("https://doc-0k-2s-docs.googleusercontent.com/evil.jpg").is_err()
    );
}
