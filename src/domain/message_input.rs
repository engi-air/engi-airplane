//! Validated human message attachments. Only inline image bytes are accepted.
use crate::domain::media::Image;
use anyhow::{Result, ensure};
use base64::{Engine, engine::general_purpose::STANDARD};
use serde_json::{Value, json};
use std::hash::{DefaultHasher, Hash, Hasher};

pub const MAX_IMAGES: usize = 4;
pub const MAX_BYTES: usize = 4 * 1024 * 1024;
pub const MAX_REQUEST_BYTES: usize = 6 * 1024 * 1024;

pub fn validate(text: &str, urls: &[String]) -> Result<Vec<Image>> {
    ensure!(
        text.chars().count() <= 16000 && (!text.trim().is_empty() || !urls.is_empty()),
        "Enter a message or attach an image (up to 16000 characters)"
    );
    ensure!(urls.len() <= MAX_IMAGES, "Attach up to 4 images");
    let mut total = 0;
    let mut images = Vec::new();
    for url in urls {
        ensure!(
            url.len() <= MAX_REQUEST_BYTES,
            "Images must total at most 4 MB"
        );
        let (prefix, encoded) = url
            .split_once(',')
            .ok_or_else(|| anyhow::anyhow!("Invalid image attachment"))?;
        let mime = match prefix {
            "data:image/png;base64" => "image/png",
            "data:image/jpeg;base64" => "image/jpeg",
            "data:image/webp;base64" => "image/webp",
            _ => anyhow::bail!("Paste a PNG, JPEG or WebP image"),
        };
        let data = STANDARD.decode(encoded)?;
        total += data.len();
        ensure!(
            !data.is_empty() && total <= MAX_BYTES,
            "Images must total at most 4 MB"
        );
        let valid = match mime {
            "image/png" => data.starts_with(b"\x89PNG\r\n\x1a\n"),
            "image/jpeg" => data.starts_with(&[0xff, 0xd8, 0xff]),
            _ => data.starts_with(b"RIFF") && data.get(8..12) == Some(b"WEBP"),
        };
        ensure!(valid, "Invalid image contents");
        let mut hash = DefaultHasher::new();
        mime.hash(&mut hash);
        data.hash(&mut hash);
        images.push(Image {
            id: format!("{:016x}-{}", hash.finish(), data.len()),
            mime,
            data: data.into(),
        });
    }
    Ok(images)
}

pub fn parts(text: &str, urls: &[String]) -> Value {
    let mut parts = Vec::new();
    if !text.is_empty() {
        parts.push(json!({"type":"text","text":text,"text_elements":[]}));
    }
    parts.extend(urls.iter().map(|url| json!({"type":"image","url":url})));
    Value::Array(parts)
}

#[cfg(test)]
mod tests {
    use super::*;
    const PNG: &str = "data:image/png;base64,iVBORw0KGgoAAAANSUhEUgAAAAEAAAABCAQAAAC1HAwCAAAAC0lEQVR42mP8/x8AAwMCAO+jf0kAAAAASUVORK5CYII=";
    #[test]
    fn image_only_input_is_valid_and_urls_or_malformed_images_are_rejected() {
        let urls = vec![PNG.into()];
        assert_eq!(validate("", &urls).unwrap()[0].dimensions(), Some((1, 1)));
        assert_eq!(parts("", &urls)[0]["type"], "image");
        assert!(validate("", &[]).is_err());
        assert!(validate("text", &["https://example.com/image.png".into()]).is_err());
        assert!(validate("text", &["data:image/png;base64,aGVsbG8=".into()]).is_err());
        assert!(validate("text", &vec![PNG.into(); 5]).is_err());
        let oversized = format!(
            "data:image/png;base64,{}",
            STANDARD.encode(vec![0u8; MAX_BYTES + 1])
        );
        assert!(validate("text", &[oversized]).is_err());
    }
}
