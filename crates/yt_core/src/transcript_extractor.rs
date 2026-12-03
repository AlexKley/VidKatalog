use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};
use std::time::{Duration, SystemTime, UNIX_EPOCH};

use tokio::process::Command;

use crate::error::{CoreError, CoreResult};
use crate::stream_resolver::resolve_yt_dlp_binary;
use crate::youtube_url::{canonical_video_url, is_valid_video_id};

static TEMP_DIR_SEQ: AtomicU64 = AtomicU64::new(0);
const SUBTITLE_CMD_TIMEOUT_SECS: u64 = 60;
const AUDIO_DOWNLOAD_TIMEOUT_SECS: u64 = 300;
const FFMPEG_COMPRESS_TIMEOUT_SECS: u64 = 180;
const MAX_VTT_BYTES: u64 = 16 * 1024 * 1024;

struct TempDirGuard {
    path: Option<PathBuf>,
}

impl TempDirGuard {
    fn new(path: PathBuf) -> Self {
        Self { path: Some(path) }
    }

    fn path(&self) -> &Path {
        self.path.as_deref().unwrap_or_else(|| Path::new(""))
    }

    fn defuse(mut self) {
        self.path = None;
    }
}

impl Drop for TempDirGuard {
    fn drop(&mut self) {
        if let Some(dir) = self.path.take() {
            let _ = std::fs::remove_dir_all(dir);
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ExtractedSubtitles {
    pub content: String,
    pub language: Option<String>,
}

#[derive(Debug, Clone, PartialEq)]
pub struct SubtitleCue {
    pub start_secs: f64,
    pub end_secs: f64,
    pub text: String,
}

/// Parses a timestamped transcript (e.g. `[00:12] Olá mundo` or `[1:02:15] texto`)
/// into sorted subtitle cues suitable for live video overlay playback.
pub fn parse_transcript_cues(transcript: &str) -> Vec<SubtitleCue> {
    let mut raw_cues: Vec<(f64, String)> = Vec::new();

    for raw_line in transcript.lines() {
        let line = raw_line.trim();
        if line.is_empty() {
            continue;
        }

        if let Some((secs, rest)) = parse_leading_timestamp(line) {
            let text = rest.trim();
            if !text.is_empty() {
                raw_cues.push((secs, text.to_string()));
            }
        } else if let Some((_, last_text)) = raw_cues.last_mut() {
            last_text.push(' ');
            last_text.push_str(line);
        }
    }

    if raw_cues.is_empty() {
        return Vec::new();
    }

    raw_cues.sort_by(|a, b| a.0.total_cmp(&b.0));

    let mut cues = Vec::with_capacity(raw_cues.len());
    for i in 0..raw_cues.len() {
        let (start_secs, ref text) = raw_cues[i];
        let max_duration = 8.0;
        let end_secs = if let Some((next_start, _)) = raw_cues.get(i + 1) {
            if *next_start > start_secs {
                next_start.min(start_secs + max_duration)
            } else {
                start_secs + 4.0
            }
        } else {
            start_secs + 6.0
        }
        .max(start_secs + 0.5);

        cues.push(SubtitleCue {
            start_secs,
            end_secs,
            text: text.clone(),
        });
    }

    cues
}

/// Returns the active subtitle cue text for the given playback position in seconds.
pub fn active_subtitle_at(cues: &[SubtitleCue], position_secs: f64) -> Option<&str> {
    if cues.is_empty() || position_secs < 0.0 {
        return None;
    }

    let idx = cues.partition_point(|cue| cue.start_secs <= position_secs);
    if idx == 0 {
        return None;
    }

    let cue = &cues[idx - 1];
    if position_secs < cue.end_secs {
        Some(cue.text.as_str())
    } else {
        None
    }
}

fn parse_leading_timestamp(line: &str) -> Option<(f64, &str)> {
    // Format 1: `[MM:SS] text` or `[HH:MM:SS] text`
    if let Some(after_open) = line.strip_prefix('[') {
        if let Some((ts, rest)) = after_open.split_once(']') {
            if let Some(secs) = parse_clock_to_secs(ts.trim()) {
                return Some((secs, rest.trim_start_matches([' ', '-', ':'])));
            }
        }
    }

    // Format 2: `(MM:SS) text` or `(HH:MM:SS) text`
    if let Some(after_open) = line.strip_prefix('(') {
        if let Some((ts, rest)) = after_open.split_once(')') {
            if let Some(secs) = parse_clock_to_secs(ts.trim()) {
                return Some((secs, rest.trim_start_matches([' ', '-', ':'])));
            }
        }
    }

    // Format 3: `MM:SS text` or `HH:MM:SS - text`
    if let Some((first_token, rest)) = line.split_once(char::is_whitespace) {
        if let Some(secs) = parse_clock_to_secs(first_token.trim_end_matches(':')) {
            return Some((secs, rest.trim_start_matches([' ', '-', '–', '—'])));
        }
    }

    None
}

fn parse_clock_to_secs(raw: &str) -> Option<f64> {
    let base = raw.split('.').next()?.trim();
    let parts: Vec<&str> = base.split(':').collect();
    match parts.as_slice() {
        [mm, ss] => {
            let m: u64 = mm.parse().ok()?;
            let s: u64 = ss.parse().ok()?;
            if s >= 60 {
                return None;
            }
            let total = m.checked_mul(60)?.checked_add(s)?;
            Some(total as f64)
        }
        [hh, mm, ss] => {
            let h: u64 = hh.parse().ok()?;
            let m: u64 = mm.parse().ok()?;
            let s: u64 = ss.parse().ok()?;
            if m >= 60 || s >= 60 {
                return None;
            }
            let total = h
                .checked_mul(3600)?
                .checked_add(m.checked_mul(60)?)?
                .checked_add(s)?;
            Some(total as f64)
        }
        _ => None,
    }
}

pub async fn extract_youtube_subtitles(
    _video_url: &str,
    video_id: &str,
) -> CoreResult<Option<ExtractedSubtitles>> {
    if !is_valid_video_id(video_id) {
        return Err(CoreError::InvalidVideoId(video_id.to_string()));
    }

    let safe_url = canonical_video_url(video_id)?;
    let temp_guard = TempDirGuard::new(create_temp_work_dir("subs", video_id).await?);
    let temp_dir = temp_guard.path();
    let output_template = temp_dir.join("%(id)s.%(ext)s");
    let output_arg = output_template.to_string_lossy().into_owned();
    let url = safe_url.as_str();
    let binary = resolve_yt_dlp_binary();

    // Multi-pass subtitle strategy:
    // 1. Official/manual subtitles first (never hit YouTube auto-translation 429).
    // 2. Original-language auto-captions (`.*-orig`) — single track, works for any language,
    //    avoids rate-limiting on YouTube's auto-translated caption endpoints.
    // 3. Fallback auto-captions (`pt,en`) for older videos without `-orig` suffix.
    let passes: [Vec<&str>; 3] = [
        vec![
            "--skip-download",
            "--no-playlist",
            "--ignore-errors",
            "--write-subs",
            "--sub-langs",
            "pt-BR,pt,en,es,fr,de",
            "--sub-format",
            "vtt",
            "-o",
            &output_arg,
            "--",
            url,
        ],
        vec![
            "--skip-download",
            "--no-playlist",
            "--ignore-errors",
            "--write-auto-subs",
            "--sub-langs",
            ".*-orig",
            "--sub-format",
            "vtt",
            "-o",
            &output_arg,
            "--",
            url,
        ],
        vec![
            "--skip-download",
            "--no-playlist",
            "--ignore-errors",
            "--write-auto-subs",
            "--sub-langs",
            "pt,en",
            "--sleep-subtitles",
            "1",
            "--sub-format",
            "vtt",
            "-o",
            &output_arg,
            "--",
            url,
        ],
    ];

    let mut saw_rate_limit = false;
    let mut last_stderr_error: Option<String> = None;

    for args in passes {
        let mut cmd = Command::new(&binary);
        cmd.kill_on_drop(true).args(&args);

        let output =
            tokio::time::timeout(Duration::from_secs(SUBTITLE_CMD_TIMEOUT_SECS), cmd.output())
                .await
                .map_err(|_| {
                    CoreError::TranscriptUnavailable(
                        "tempo esgotado ao baixar legendas via yt-dlp".to_string(),
                    )
                })?
                .map_err(|err| {
                    if err.kind() == std::io::ErrorKind::NotFound {
                        CoreError::YtDlpNotFound
                    } else {
                        CoreError::Io(err)
                    }
                })?;

        let stderr = String::from_utf8_lossy(&output.stderr);
        if stderr.contains("429") || stderr.contains("Too Many Requests") {
            saw_rate_limit = true;
        }
        if let Some(err_line) = extract_yt_dlp_error_line(&stderr) {
            last_stderr_error = Some(err_line);
        }

        if let Some((path, lang)) = find_best_vtt_file(temp_dir).await {
            let meta = tokio::fs::metadata(&path).await?;
            if meta.len() > MAX_VTT_BYTES {
                return Err(CoreError::TranscriptUnavailable(
                    "arquivo de legenda excedeu o tamanho máximo permitido".to_string(),
                ));
            }
            let raw = tokio::fs::read_to_string(&path).await?;
            let cleaned = parse_vtt_to_transcript(&raw);
            if !cleaned.is_empty() {
                return Ok(Some(ExtractedSubtitles {
                    content: cleaned,
                    language: lang,
                }));
            }
            return Ok(None);
        }
    }

    drop(temp_guard);

    if saw_rate_limit {
        return Err(CoreError::TranscriptUnavailable(
            "o YouTube limitou temporariamente o download de legendas (HTTP 429). Aguarde alguns instantes ou tente 'Transcrever c/ IA'.".to_string(),
        ));
    }

    if let Some(err_line) = last_stderr_error {
        return Err(CoreError::TranscriptUnavailable(format!(
            "yt-dlp não conseguiu obter legendas: {err_line}"
        )));
    }

    Ok(None)
}

pub async fn download_audio_for_transcription(
    _video_url: &str,
    video_id: &str,
) -> CoreResult<PathBuf> {
    if !is_valid_video_id(video_id) {
        return Err(CoreError::InvalidVideoId(video_id.to_string()));
    }

    let safe_url = canonical_video_url(video_id)?;
    let temp_guard = TempDirGuard::new(create_temp_work_dir("audio", video_id).await?);
    let temp_dir = temp_guard.path();
    let output_template = temp_dir.join("%(id)s.%(ext)s");
    let output_arg = output_template.to_string_lossy().into_owned();
    let url = safe_url.as_str();
    let binary = resolve_yt_dlp_binary();

    let attempts: [Vec<&str>; 2] = [
        vec![
            "--no-playlist",
            "--no-warnings",
            "-f",
            "bestaudio[ext=m4a][filesize<24M]/bestaudio[filesize<24M]/worstaudio/bestaudio",
            "-o",
            &output_arg,
            "--",
            url,
        ],
        vec![
            "--no-playlist",
            "--no-warnings",
            "--extractor-args",
            "youtube:player_client=android,ios,web",
            "-f",
            "bestaudio[ext=m4a][filesize<24M]/bestaudio[filesize<24M]/worstaudio/bestaudio",
            "-o",
            &output_arg,
            "--",
            url,
        ],
    ];

    let mut last_error = String::new();

    for args in attempts {
        let mut cmd = Command::new(&binary);
        cmd.kill_on_drop(true).args(&args);

        let output = tokio::time::timeout(
            Duration::from_secs(AUDIO_DOWNLOAD_TIMEOUT_SECS),
            cmd.output(),
        )
        .await
        .map_err(|_| {
            CoreError::StreamResolutionFailed(
                "tempo esgotado ao baixar áudio para transcrição".to_string(),
            )
        })?
        .map_err(|err| {
            if err.kind() == std::io::ErrorKind::NotFound {
                CoreError::YtDlpNotFound
            } else {
                CoreError::Io(err)
            }
        })?;

        if output.status.success() {
            let mut entries = tokio::fs::read_dir(temp_dir).await?;
            while let Some(entry) = entries.next_entry().await? {
                let path = entry.path();
                if entry.file_type().await?.is_file() {
                    temp_guard.defuse();
                    return Ok(path);
                }
            }
        } else {
            let stderr = String::from_utf8_lossy(&output.stderr).trim().to_string();
            if !stderr.is_empty() {
                last_error = extract_yt_dlp_error_line(&stderr).unwrap_or(stderr);
            }
        }
    }

    drop(temp_guard);
    Err(CoreError::StreamResolutionFailed(
        if last_error.is_empty() {
            "nenhum arquivo de áudio foi baixado pelo yt-dlp".to_string()
        } else {
            format!("falha ao baixar áudio para transcrição: {last_error}")
        },
    ))
}

/// Attempts to compress an oversized audio file to lightweight mono speech MP3
/// (`16 kHz`, `24 kbps`, ~10 MB/hour) using `ffmpeg` if available on the host.
/// Returns `Some(new_path)` on success, or `None` if `ffmpeg` is unavailable or fails.
pub async fn compress_audio_for_speech(input_path: &Path) -> Option<PathBuf> {
    let canonical_input = std::fs::canonicalize(input_path).ok()?;
    if !canonical_input.is_file() {
        return None;
    }
    let parent = canonical_input.parent()?;
    let stem = canonical_input.file_stem()?.to_str()?;
    let output_path = parent.join(format!("{stem}_speech.mp3"));

    let mut cmd = Command::new("ffmpeg");
    cmd.kill_on_drop(true).args([
        "-y",
        "-loglevel",
        "error",
        "-protocol_whitelist",
        "file",
        "-i",
        canonical_input.to_string_lossy().as_ref(),
        "-vn",
        "-ac",
        "1",
        "-ar",
        "16000",
        "-b:a",
        "24k",
        output_path.to_string_lossy().as_ref(),
    ]);

    let status = tokio::time::timeout(
        Duration::from_secs(FFMPEG_COMPRESS_TIMEOUT_SECS),
        cmd.status(),
    )
    .await
    .ok()?
    .ok()?;

    if status.success() && output_path.is_file() {
        Some(output_path)
    } else {
        let _ = tokio::fs::remove_file(&output_path).await;
        None
    }
}

fn extract_yt_dlp_error_line(stderr: &str) -> Option<String> {
    stderr
        .lines()
        .map(str::trim)
        .find(|line| line.starts_with("ERROR:") || line.contains("HTTP Error"))
        .map(|line| {
            line.trim_start_matches("ERROR:")
                .trim_start_matches("WARNING:")
                .trim()
                .to_string()
        })
}

async fn create_temp_work_dir(prefix: &str, video_id: &str) -> CoreResult<PathBuf> {
    let base = std::env::temp_dir();
    for _ in 0..16 {
        let nanos = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap_or_default()
            .as_nanos();
        let seq = TEMP_DIR_SEQ.fetch_add(1, Ordering::Relaxed);
        let dir = base.join(format!(
            "vidkatalog_{prefix}_{video_id}_{}_{nanos}_{seq}",
            std::process::id()
        ));

        let mut builder = std::fs::DirBuilder::new();
        #[cfg(unix)]
        {
            use std::os::unix::fs::DirBuilderExt;
            builder.mode(0o700);
        }

        match builder.create(&dir) {
            Ok(()) => return Ok(dir),
            Err(err) if err.kind() == std::io::ErrorKind::AlreadyExists => continue,
            Err(err) => return Err(err.into()),
        }
    }

    Err(CoreError::Io(std::io::Error::new(
        std::io::ErrorKind::AlreadyExists,
        "could not create unique temporary work directory",
    )))
}

async fn find_best_vtt_file(dir: &Path) -> Option<(PathBuf, Option<String>)> {
    let mut files = Vec::new();
    let mut entries = tokio::fs::read_dir(dir).await.ok()?;
    while let Ok(Some(entry)) = entries.next_entry().await {
        let path = entry.path();
        if path.extension().and_then(|e| e.to_str()) == Some("vtt") {
            let lang = path
                .file_stem()
                .and_then(|stem| stem.to_str())
                .and_then(|stem| stem.rsplit('.').next())
                .map(str::to_string);
            files.push((path, lang));
        }
    }

    files.sort_by_key(|(_, lang)| match lang.as_deref() {
        Some(l) if l.starts_with("pt") => 0,
        Some(l) if l.ends_with("-orig") => 1,
        Some(l) if l.starts_with("en") => 2,
        _ => 3,
    });

    files.into_iter().next()
}

pub fn parse_vtt_to_transcript(raw_vtt: &str) -> String {
    let mut lines_out: Vec<String> = Vec::new();
    let mut current_timestamp: Option<String> = None;
    let mut last_text = String::new();

    for raw_line in raw_vtt.lines() {
        let line = raw_line.trim();
        if line.is_empty()
            || line.starts_with("WEBVTT")
            || line.starts_with("Kind:")
            || line.starts_with("Language:")
            || line.starts_with("NOTE")
            || line.chars().all(|c| c.is_ascii_digit())
        {
            continue;
        }

        if let Some((start, _)) = line.split_once("-->") {
            current_timestamp = format_vtt_timestamp(start.trim());
            continue;
        }

        let cleaned = decode_html_entities(&strip_vtt_tags(line))
            .split_whitespace()
            .collect::<Vec<_>>()
            .join(" ");

        if cleaned.is_empty() || cleaned == last_text {
            continue;
        }

        // YouTube rolling auto-captions often repeat the previous line as a prefix.
        let effective = if !last_text.is_empty() && cleaned.starts_with(&last_text) {
            cleaned[last_text.len()..].trim().to_string()
        } else {
            cleaned.clone()
        };

        last_text = cleaned;
        if effective.is_empty() {
            continue;
        }

        if let Some(ref ts) = current_timestamp {
            lines_out.push(format!("[{ts}] {effective}"));
        } else {
            lines_out.push(effective);
        }
    }

    lines_out.join("\n")
}

fn format_vtt_timestamp(raw: &str) -> Option<String> {
    let base = raw.split('.').next()?.trim();
    let parts: Vec<&str> = base.split(':').collect();
    match parts.as_slice() {
        [hh, mm, ss] => {
            let hours: u32 = hh.parse().ok()?;
            if hours > 0 {
                Some(format!("{hours}:{mm}:{ss}"))
            } else {
                Some(format!("{mm}:{ss}"))
            }
        }
        [mm, ss] => Some(format!("{mm}:{ss}")),
        _ => None,
    }
}

fn strip_vtt_tags(input: &str) -> String {
    let mut out = String::with_capacity(input.len());
    let mut inside_tag = false;
    for ch in input.chars() {
        match ch {
            '<' => inside_tag = true,
            '>' => inside_tag = false,
            _ if !inside_tag => out.push(ch),
            _ => {}
        }
    }
    out
}

fn decode_html_entities(input: &str) -> String {
    input
        .replace("&amp;", "&")
        .replace("&lt;", "<")
        .replace("&gt;", ">")
        .replace("&quot;", "\"")
        .replace("&#39;", "'")
        .replace("&nbsp;", " ")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn cleans_and_deduplicates_youtube_vtt_subtitles() {
        let sample = r#"WEBVTT
Kind: captions
Language: pt

00:00:01.000 --> 00:00:04.000 align:start position:0%
<c>Olá</c> <c>pessoal</c> &amp; bem-vindos

00:00:04.000 --> 00:00:06.000
Olá pessoal &amp; bem-vindos
hoje vamos falar de Rust

00:01:02.500 --> 00:01:05.000
hoje vamos falar de Rust
"#;

        let parsed = parse_vtt_to_transcript(sample);
        assert_eq!(
            parsed,
            "[00:01] Olá pessoal & bem-vindos\n[00:04] hoje vamos falar de Rust"
        );
    }

    #[test]
    fn extracts_concise_error_line_from_yt_dlp_stderr() {
        let stderr = "WARNING: some warning\nERROR: Unable to download video subtitles for 'pt': HTTP Error 429: Too Many Requests\n";
        assert_eq!(
            extract_yt_dlp_error_line(stderr).as_deref(),
            Some("Unable to download video subtitles for 'pt': HTTP Error 429: Too Many Requests")
        );
    }

    #[test]
    fn parses_timestamped_transcript_cues_and_looks_up_active_caption() {
        let transcript =
            "[00:02] Olá pessoal\n[00:05] Bem-vindos ao canal\n[01:02:10] Conclusão final";
        let cues = parse_transcript_cues(transcript);
        assert_eq!(cues.len(), 3);
        assert_eq!(active_subtitle_at(&cues, 1.0), None);
        assert_eq!(active_subtitle_at(&cues, 2.5), Some("Olá pessoal"));
        assert_eq!(active_subtitle_at(&cues, 5.1), Some("Bem-vindos ao canal"));
        assert_eq!(active_subtitle_at(&cues, 20.0), None);
        assert_eq!(active_subtitle_at(&cues, 3732.0), Some("Conclusão final"));
    }

    #[tokio::test]
    async fn parses_all_timestamp_formats_sorts_out_of_order_and_rejects_invalid_video_id() {
        let mixed = "\
(00:10) Segunda linha
continuação sem timestamp
00:02 - Primeira linha
[01:00:05] Terceira linha
";
        let cues = parse_transcript_cues(mixed);
        assert_eq!(cues.len(), 3);
        assert_eq!(cues[0].text, "Primeira linha");
        assert_eq!(cues[1].text, "Segunda linha continuação sem timestamp");
        assert_eq!(cues[2].text, "Terceira linha");

        assert_eq!(active_subtitle_at(&cues, -1.0), None);
        assert_eq!(active_subtitle_at(&cues, 2.0), Some("Primeira linha"));
        assert_eq!(
            active_subtitle_at(&cues, 10.5),
            Some("Segunda linha continuação sem timestamp")
        );
        assert_eq!(active_subtitle_at(&[], 0.0), None);
        assert!(parse_transcript_cues("Texto puro sem timestamps").is_empty());

        let err = extract_youtube_subtitles("https://youtu.be/bad", "../bad")
            .await
            .unwrap_err();
        assert!(matches!(err, CoreError::InvalidVideoId(_)));
    }
}
