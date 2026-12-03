use std::path::{Path, PathBuf};
use std::time::Duration;

use serde::{Deserialize, Serialize};
use tokio::process::Command;

use crate::error::{CoreError, CoreResult};
use crate::stream_resolver::resolve_yt_dlp_binary;
use crate::youtube_url::{canonical_video_url, is_valid_video_id};

const VIDEO_DOWNLOAD_TIMEOUT_SECS: u64 = 1800;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum DownloadQuality {
    Low,
    Medium,
    High,
}

impl DownloadQuality {
    pub const ALL: [Self; 3] = [Self::Low, Self::Medium, Self::High];

    pub fn label(self) -> &'static str {
        match self {
            Self::Low => "Baixa (360p)",
            Self::Medium => "Média (720p)",
            Self::High => "Alta (1080p+)",
        }
    }

    pub fn description(self) -> &'static str {
        match self {
            Self::Low => "Arquivo leve, ideal para economia de espaço e download rápido.",
            Self::Medium => "Equilíbrio entre nitidez HD (720p) e tamanho do arquivo.",
            Self::High => "Máxima qualidade disponível no YouTube (1080p ou superior).",
        }
    }

    pub fn format_selector(self) -> &'static str {
        match self {
            Self::Low => {
                "bestvideo[height<=360][ext=mp4]+bestaudio[ext=m4a]/best[height<=360][ext=mp4]/best[height<=360]/worst"
            }
            Self::Medium => {
                "bestvideo[height<=720][ext=mp4]+bestaudio[ext=m4a]/best[height<=720][ext=mp4]/best[height<=720]/best"
            }
            Self::High => "bestvideo[ext=mp4]+bestaudio[ext=m4a]/bestvideo+bestaudio/best",
        }
    }
}

impl std::fmt::Display for DownloadQuality {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(self.label())
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DownloadedVideo {
    pub video_id: String,
    pub path: PathBuf,
    pub quality: DownloadQuality,
    pub size_bytes: u64,
}

pub fn default_downloads_dir() -> PathBuf {
    dirs::video_dir()
        .or_else(dirs::download_dir)
        .or_else(dirs::data_local_dir)
        .unwrap_or_else(|| PathBuf::from("."))
        .join("VidKatalog")
}

pub async fn download_video_locally(
    _video_url: &str,
    video_id: &str,
    quality: DownloadQuality,
    destination_dir: &Path,
) -> CoreResult<DownloadedVideo> {
    if !is_valid_video_id(video_id) {
        return Err(CoreError::InvalidVideoId(video_id.to_string()));
    }

    let safe_url = canonical_video_url(video_id)?;
    tokio::fs::create_dir_all(destination_dir).await?;
    let canon_dest = std::fs::canonicalize(destination_dir)?;

    let output_template = canon_dest.join("%(title).80s [%(id)s].%(ext)s");
    let output_arg = output_template.to_string_lossy().into_owned();
    let url = safe_url.as_str();
    let format = quality.format_selector();
    let binary = resolve_yt_dlp_binary();

    let attempts: [Vec<&str>; 2] = [
        vec![
            "--no-playlist",
            "--no-warnings",
            "-f",
            format,
            "--merge-output-format",
            "mp4",
            "--print",
            "after_move:filepath",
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
            format,
            "--merge-output-format",
            "mp4",
            "--print",
            "after_move:filepath",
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
            Duration::from_secs(VIDEO_DOWNLOAD_TIMEOUT_SECS),
            cmd.output(),
        )
        .await
        .map_err(|_| {
            CoreError::StreamResolutionFailed(
                "tempo esgotado ao baixar o vídeo via yt-dlp".to_string(),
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
            let stdout = String::from_utf8_lossy(&output.stdout);
            let resolved_path = parse_printed_filepath(&stdout)
                .and_then(|path| ensure_contained_file(&path, &canon_dest))
                .or(find_downloaded_file_for_id(&canon_dest, video_id).await);

            if let Some(path) = resolved_path {
                let size_bytes = tokio::fs::metadata(&path)
                    .await
                    .map(|meta| meta.len())
                    .unwrap_or(0);
                return Ok(DownloadedVideo {
                    video_id: video_id.to_string(),
                    path,
                    quality,
                    size_bytes,
                });
            }
        } else {
            let stderr = String::from_utf8_lossy(&output.stderr).trim().to_string();
            if !stderr.is_empty() {
                last_error = stderr
                    .lines()
                    .find(|line| line.trim_start().starts_with("ERROR:"))
                    .map(|line| line.trim_start_matches("ERROR:").trim().to_string())
                    .unwrap_or(stderr);
            }
        }
    }

    Err(CoreError::StreamResolutionFailed(
        if last_error.is_empty() {
            "o yt-dlp não retornou o arquivo de vídeo baixado".to_string()
        } else {
            format!("falha ao baixar vídeo: {last_error}")
        },
    ))
}

fn ensure_contained_file(candidate: &Path, canon_dest: &Path) -> Option<PathBuf> {
    let canonical = std::fs::canonicalize(candidate).ok()?;
    if canonical.is_file() && canonical.starts_with(canon_dest) {
        Some(canonical)
    } else {
        None
    }
}

fn parse_printed_filepath(stdout: &str) -> Option<PathBuf> {
    stdout
        .lines()
        .map(str::trim)
        .rfind(|line| !line.is_empty())
        .map(PathBuf::from)
}

async fn find_downloaded_file_for_id(dir: &Path, video_id: &str) -> Option<PathBuf> {
    let needle = format!("[{video_id}]");
    let mut entries = tokio::fs::read_dir(dir).await.ok()?;
    while let Ok(Some(entry)) = entries.next_entry().await {
        let path = entry.path();
        if path.is_file() {
            if let Some(name) = path.file_name().and_then(|n| n.to_str()) {
                if name.contains(&needle) {
                    return Some(path);
                }
            }
        }
    }
    None
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn quality_selectors_target_expected_resolutions() {
        assert!(DownloadQuality::Low
            .format_selector()
            .contains("height<=360"));
        assert!(DownloadQuality::Medium
            .format_selector()
            .contains("height<=720"));
        assert!(DownloadQuality::High
            .format_selector()
            .contains("bestvideo"));
    }

    #[test]
    fn parses_last_non_empty_printed_filepath() {
        let stdout = "\n/home/user/Videos/VidKatalog/Rust Tutorial [dQw4w9WgXcQ].mp4\n\n";
        assert_eq!(
            parse_printed_filepath(stdout),
            Some(PathBuf::from(
                "/home/user/Videos/VidKatalog/Rust Tutorial [dQw4w9WgXcQ].mp4"
            ))
        );
        assert_eq!(parse_printed_filepath("   \n\n  "), None);
    }

    #[tokio::test]
    async fn download_rejects_invalid_video_id_and_locates_downloaded_file_by_id() {
        let dir = std::env::temp_dir().join(format!("vidkatalog_dl_qa_{}", std::process::id()));
        let _ = tokio::fs::remove_dir_all(&dir).await;

        let err = download_video_locally(
            "https://www.youtube.com/watch?v=bad",
            "../invalid",
            DownloadQuality::Medium,
            &dir,
        )
        .await
        .unwrap_err();
        assert!(matches!(err, CoreError::InvalidVideoId(_)));
        assert!(!dir.exists(), "invalid ID must fail before creating dir");

        tokio::fs::create_dir_all(&dir).await.unwrap();
        let target_file = dir.join("Rust Demo [dQw4w9WgXcQ].mp4");
        let other_file = dir.join("Other [abc12345678].mp4");
        tokio::fs::write(&target_file, b"mp4bytes").await.unwrap();
        tokio::fs::write(&other_file, b"other").await.unwrap();

        assert_eq!(
            find_downloaded_file_for_id(&dir, "dQw4w9WgXcQ").await,
            Some(target_file)
        );
        assert_eq!(find_downloaded_file_for_id(&dir, "missing1234").await, None);

        for quality in DownloadQuality::ALL {
            assert!(!quality.label().is_empty());
            assert!(!quality.description().is_empty());
            assert_eq!(quality.to_string(), quality.label());
        }

        let _ = tokio::fs::remove_dir_all(&dir).await;
    }
}
