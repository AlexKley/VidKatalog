use url::Url;

use crate::error::{CoreError, CoreResult};
use crate::models::AiProvider;

const VIDEO_ID_LEN: usize = 11;

pub fn is_valid_video_id(id: &str) -> bool {
    id.len() == VIDEO_ID_LEN
        && id
            .bytes()
            .all(|byte| byte.is_ascii_alphanumeric() || byte == b'-' || byte == b'_')
}

pub fn canonical_video_url(video_id: &str) -> CoreResult<String> {
    let trimmed = video_id.trim();
    if !is_valid_video_id(trimmed) {
        return Err(CoreError::InvalidVideoId(video_id.to_string()));
    }
    Ok(format!("https://www.youtube.com/watch?v={trimmed}"))
}

pub fn extract_video_id(input: &str) -> CoreResult<String> {
    let trimmed = input.trim();
    if trimmed.is_empty() {
        return Err(CoreError::InvalidYouTubeUrl(input.to_string()));
    }

    if is_valid_video_id(trimmed) {
        return Ok(trimmed.to_string());
    }

    let parsed = Url::parse(trimmed)
        .or_else(|_| Url::parse(&format!("https://{trimmed}")))
        .map_err(|_| CoreError::InvalidYouTubeUrl(input.to_string()))?;

    if !matches!(parsed.scheme(), "http" | "https")
        || !parsed.username().is_empty()
        || parsed.password().is_some()
    {
        return Err(CoreError::InvalidYouTubeUrl(input.to_string()));
    }

    let host = parsed
        .host_str()
        .map(str::to_ascii_lowercase)
        .ok_or_else(|| CoreError::InvalidYouTubeUrl(input.to_string()))?;

    let candidate = if host == "youtu.be" || host == "www.youtu.be" {
        parsed
            .path_segments()
            .and_then(|mut segments| segments.next())
            .filter(|segment| !segment.is_empty())
            .map(str::to_string)
    } else if is_youtube_host(&host) {
        extract_from_youtube_url(&parsed)
    } else {
        None
    };

    match candidate {
        Some(id) if is_valid_video_id(&id) => Ok(id),
        _ => Err(CoreError::InvalidYouTubeUrl(input.to_string())),
    }
}

pub fn is_allowed_youtube_url(raw: &str) -> bool {
    let trimmed = raw.trim();
    let Ok(parsed) = Url::parse(trimmed) else {
        return false;
    };
    if !matches!(parsed.scheme(), "http" | "https")
        || !parsed.username().is_empty()
        || parsed.password().is_some()
    {
        return false;
    }
    let Some(host) = parsed.host_str().map(str::to_ascii_lowercase) else {
        return false;
    };
    host == "youtu.be" || host == "www.youtu.be" || is_youtube_host(&host)
}

pub fn is_allowed_thumbnail_host(host: &str) -> bool {
    let lower = host.to_ascii_lowercase();
    matches!(
        lower.as_str(),
        "i.ytimg.com" | "img.youtube.com" | "yt3.ggpht.com" | "yt3.googleusercontent.com"
    ) || lower.ends_with(".ytimg.com")
        || lower.ends_with(".ggpht.com")
        || (lower.starts_with("yt") && lower.ends_with(".googleusercontent.com"))
}

pub fn validate_thumbnail_url(raw: &str) -> CoreResult<Url> {
    let trimmed = raw.trim();
    let parsed = Url::parse(trimmed).map_err(|_| CoreError::InvalidYouTubeUrl(raw.to_string()))?;
    if parsed.scheme() != "https" || !parsed.username().is_empty() || parsed.password().is_some() {
        return Err(CoreError::InvalidYouTubeUrl(raw.to_string()));
    }
    let Some(host) = parsed.host_str() else {
        return Err(CoreError::InvalidYouTubeUrl(raw.to_string()));
    };
    if !is_allowed_thumbnail_host(host) {
        return Err(CoreError::InvalidYouTubeUrl(raw.to_string()));
    }
    Ok(parsed)
}

pub fn validate_ai_base_url(raw: &str) -> CoreResult<Url> {
    let trimmed = raw.trim();
    let parsed = Url::parse(trimmed).map_err(|_| CoreError::AiError {
        provider: "config".to_string(),
        message: "URL base da API de IA inválida".to_string(),
    })?;
    if !parsed.username().is_empty() || parsed.password().is_some() {
        return Err(CoreError::AiError {
            provider: "config".to_string(),
            message: "URL base da API de IA não pode conter credenciais embutidas".to_string(),
        });
    }
    if parsed.query().is_some() || parsed.fragment().is_some() {
        return Err(CoreError::AiError {
            provider: "config".to_string(),
            message: "URL base da API de IA não pode conter query string ou fragmento".to_string(),
        });
    }
    let Some(host) = parsed.host_str() else {
        return Err(CoreError::AiError {
            provider: "config".to_string(),
            message: "URL base da API de IA sem host válido".to_string(),
        });
    };
    let lower_host = host.to_ascii_lowercase();
    let is_loopback = matches!(
        lower_host.as_str(),
        "localhost" | "127.0.0.1" | "::1" | "[::1]"
    );
    match parsed.scheme() {
        "https" => Ok(parsed),
        "http" if is_loopback => Ok(parsed),
        _ => Err(CoreError::AiError {
            provider: "config".to_string(),
            message: "URL base da API de IA deve usar HTTPS (HTTP permitido apenas para localhost/127.0.0.1)".to_string(),
        }),
    }
}

pub fn validate_ai_model_name(raw: &str) -> CoreResult<&str> {
    let trimmed = raw.trim();
    if trimmed.is_empty()
        || trimmed.len() > 128
        || trimmed.contains("..")
        || trimmed.starts_with('/')
        || trimmed.ends_with('/')
        || !trimmed
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || matches!(b, b'-' | b'_' | b'.' | b':' | b'/'))
    {
        return Err(CoreError::AiError {
            provider: "config".to_string(),
            message: "nome do modelo de IA contém caracteres inválidos".to_string(),
        });
    }
    Ok(trimmed)
}

pub fn validate_ai_model_for_provider(raw: &str, provider: AiProvider) -> CoreResult<&str> {
    let model = validate_ai_model_name(raw)?;
    if provider == AiProvider::Gemini && model.contains('/') {
        return Err(CoreError::AiError {
            provider: "config".to_string(),
            message: "nome do modelo Gemini não pode conter '/'".to_string(),
        });
    }
    Ok(model)
}

fn is_youtube_host(host: &str) -> bool {
    matches!(
        host,
        "youtube.com"
            | "www.youtube.com"
            | "m.youtube.com"
            | "music.youtube.com"
            | "youtube-nocookie.com"
            | "www.youtube-nocookie.com"
    )
}

fn extract_from_youtube_url(url: &Url) -> Option<String> {
    let segments: Vec<&str> = url
        .path_segments()
        .map(|iter| iter.filter(|segment| !segment.is_empty()).collect())
        .unwrap_or_default();

    if let Some(first) = segments.first().copied() {
        if matches!(first, "shorts" | "embed" | "live" | "v") {
            return segments.get(1).map(|id| (*id).to_string());
        }
    }

    url.query_pairs()
        .find(|(key, _)| key == "v")
        .map(|(_, value)| value.into_owned())
}

pub fn format_iso8601_duration(iso: &str) -> Option<String> {
    let rest = iso.trim().strip_prefix('P')?;
    if rest.is_empty() {
        return None;
    }

    let (date_part, time_part) = match rest.split_once('T') {
        Some((date, time)) => (date, Some(time)),
        None => (rest, None),
    };

    let mut days: u64 = 0;
    let mut hours: u64 = 0;
    let mut minutes: u64 = 0;
    let mut seconds: u64 = 0;
    let mut parsed_any = false;

    if !date_part.is_empty() {
        let mut digits = String::new();
        for ch in date_part.chars() {
            if ch.is_ascii_digit() {
                digits.push(ch);
            } else if ch == 'D' {
                days = digits.parse().ok()?;
                digits.clear();
                parsed_any = true;
            } else {
                return None;
            }
        }
        if !digits.is_empty() {
            return None;
        }
    }

    if let Some(time) = time_part {
        let mut digits = String::new();
        for ch in time.chars() {
            if ch.is_ascii_digit() {
                digits.push(ch);
            } else {
                let value: u64 = digits.parse().ok()?;
                digits.clear();
                match ch {
                    'H' => hours = value,
                    'M' => minutes = value,
                    'S' => seconds = value,
                    _ => return None,
                }
                parsed_any = true;
            }
        }
        if !digits.is_empty() {
            return None;
        }
    }

    if !parsed_any {
        return None;
    }

    let total_hours = days.checked_mul(24)?.checked_add(hours)?;
    if total_hours == 0 && minutes == 0 && seconds == 0 {
        return None;
    }

    if total_hours > 0 {
        Some(format!("{total_hours}:{minutes:02}:{seconds:02}"))
    } else {
        Some(format!("{minutes}:{seconds:02}"))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn extracts_id_from_standard_and_variant_youtube_urls() {
        let cases = [
            "https://www.youtube.com/watch?v=dQw4w9WgXcQ",
            "https://www.youtube.com/watch?v=dQw4w9WgXcQ&t=42s&list=PL123",
            "https://m.youtube.com/watch?list=PL123&v=dQw4w9WgXcQ",
            "https://music.youtube.com/watch?v=dQw4w9WgXcQ",
            "https://youtu.be/dQw4w9WgXcQ",
            "https://youtu.be/dQw4w9WgXcQ?si=abcdef&t=15",
            "https://www.youtube.com/shorts/dQw4w9WgXcQ?feature=share",
            "https://www.youtube.com/embed/dQw4w9WgXcQ?autoplay=1",
            "https://www.youtube-nocookie.com/embed/dQw4w9WgXcQ",
            "https://www.youtube.com/live/dQw4w9WgXcQ?feature=shared",
            "https://www.youtube.com/v/dQw4w9WgXcQ",
            "youtube.com/watch?v=dQw4w9WgXcQ",
            "youtu.be/dQw4w9WgXcQ",
            "  dQw4w9WgXcQ  ",
        ];

        for input in cases {
            assert_eq!(
                extract_video_id(input).unwrap(),
                "dQw4w9WgXcQ",
                "failed for input: {input}"
            );
        }
    }

    #[test]
    fn rejects_invalid_or_non_youtube_urls() {
        let invalid_cases = [
            "",
            "   ",
            "https://vimeo.com/123456789",
            "https://evil-youtube.com/watch?v=dQw4w9WgXcQ",
            "https://www.youtube.com/watch?v=short",
            "https://www.youtube.com/watch?v=too_long_video_id",
            "https://www.youtube.com/channel/UC1234567890",
            "https://youtu.be/",
            "not a url at all",
            "../etc/pass",
        ];

        for input in invalid_cases {
            assert!(
                extract_video_id(input).is_err(),
                "expected error for input: {input}"
            );
        }
    }

    #[test]
    fn builds_canonical_url_and_validates_id() {
        assert_eq!(
            canonical_video_url("dQw4w9WgXcQ").unwrap(),
            "https://www.youtube.com/watch?v=dQw4w9WgXcQ"
        );
        assert!(canonical_video_url("bad").is_err());
        assert!(is_valid_video_id("aB1_-90XyZ2"));
        assert!(!is_valid_video_id("aB1_-90XyZ!"));
    }

    #[test]
    fn formats_iso8601_durations() {
        assert_eq!(format_iso8601_duration("PT4M13S").as_deref(), Some("4:13"));
        assert_eq!(
            format_iso8601_duration("PT1H2M5S").as_deref(),
            Some("1:02:05")
        );
        assert_eq!(format_iso8601_duration("PT45S").as_deref(), Some("0:45"));
        assert_eq!(format_iso8601_duration("PT1H").as_deref(), Some("1:00:00"));
        assert_eq!(
            format_iso8601_duration("P1DT2H3M4S").as_deref(),
            Some("26:03:04")
        );
        assert_eq!(format_iso8601_duration("P0D"), None);
        assert_eq!(format_iso8601_duration("INVALID"), None);
    }
}
