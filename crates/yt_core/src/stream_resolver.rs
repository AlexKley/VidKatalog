use std::path::PathBuf;

use tokio::process::Command;

use crate::error::{CoreError, CoreResult};
use crate::youtube_url::{canonical_video_url, extract_video_id};

const FORMAT_SELECTOR: &str =
    "best[ext=mp4][acodec!=none][vcodec!=none]/best[acodec!=none][vcodec!=none]/18/best";

pub fn resolve_yt_dlp_binary() -> PathBuf {
    let mut candidates = Vec::new();

    if let Some(data_dir) = dirs::data_local_dir() {
        candidates.push(data_dir.join("vidkatalog").join("bin").join("yt-dlp"));
    }
    if let Some(home_dir) = dirs::home_dir() {
        candidates.push(home_dir.join(".local").join("bin").join("yt-dlp"));
    }

    for candidate in candidates {
        if candidate.is_file() {
            return candidate;
        }
    }

    PathBuf::from("yt-dlp")
}

pub async fn resolve_stream_url(video_url: &str) -> CoreResult<String> {
    let video_id = extract_video_id(video_url)?;
    let safe_url = canonical_video_url(&video_id)?;

    let binary = resolve_yt_dlp_binary();
    let attempts: [&[&str]; 2] = [
        &[
            "-g",
            "--no-playlist",
            "--no-warnings",
            "-f",
            FORMAT_SELECTOR,
            "--",
            safe_url.as_str(),
        ],
        &[
            "-g",
            "--no-playlist",
            "--no-warnings",
            "--extractor-args",
            "youtube:player_client=android,ios,web",
            "-f",
            FORMAT_SELECTOR,
            "--",
            safe_url.as_str(),
        ],
    ];

    let mut last_error = String::new();

    for args in attempts {
        let output = Command::new(&binary)
            .args(args)
            .output()
            .await
            .map_err(|err| {
                if err.kind() == std::io::ErrorKind::NotFound {
                    CoreError::YtDlpNotFound
                } else {
                    CoreError::Io(err)
                }
            })?;

        if output.status.success() {
            let stdout = String::from_utf8_lossy(&output.stdout);
            if let Ok(url) = parse_yt_dlp_output(&stdout) {
                return Ok(url);
            }
        } else {
            let stderr = String::from_utf8_lossy(&output.stderr).trim().to_string();
            if !stderr.is_empty() {
                last_error = stderr;
            }
        }
    }

    if last_error.contains("Requested format is not available") {
        return Err(CoreError::StreamResolutionFailed(format!(
            "{last_error}\nDica: o yt-dlp instalado pode estar desatualizado para o YouTube atual. Atualize o binário em ~/.local/bin/yt-dlp."
        )));
    }

    let message = if last_error.is_empty() {
        "nenhuma URL de stream válida retornada pelo yt-dlp".to_string()
    } else {
        last_error
    };
    Err(CoreError::StreamResolutionFailed(message))
}

fn parse_yt_dlp_output(stdout: &str) -> CoreResult<String> {
    stdout
        .lines()
        .map(str::trim)
        .find(|line| validate_stream_url(line).is_ok())
        .map(str::to_string)
        .ok_or_else(|| {
            CoreError::StreamResolutionFailed(
                "nenhuma URL de stream válida retornada pelo yt-dlp".to_string(),
            )
        })
}

pub fn validate_stream_url(raw: &str) -> CoreResult<&str> {
    let trimmed = raw.trim();
    let parsed = url::Url::parse(trimmed)
        .map_err(|_| CoreError::StreamResolutionFailed("URL de stream inválida".to_string()))?;
    if !matches!(parsed.scheme(), "https" | "http")
        || !parsed.username().is_empty()
        || parsed.password().is_some()
        || parsed.host_str().is_none()
    {
        return Err(CoreError::StreamResolutionFailed(
            "esquema ou host de stream não permitido".to_string(),
        ));
    }
    Ok(trimmed)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_first_http_stream_url_from_yt_dlp_stdout() {
        let sample =
            "\nhttps://rr1---sn.googlevideo.com/videoplayback?id=123\nhttps://audio.example/stream\n";
        assert_eq!(
            parse_yt_dlp_output(sample).unwrap(),
            "https://rr1---sn.googlevideo.com/videoplayback?id=123"
        );
    }

    #[test]
    fn rejects_empty_or_non_http_output() {
        assert!(parse_yt_dlp_output("").is_err());
        assert!(parse_yt_dlp_output("not a url").is_err());
    }
}
