//! Read-only previews for source links in a conversation. Never executes files.
use anyhow::{Context, Result, ensure};
use base64::{Engine, engine::general_purpose::STANDARD};
use serde::Serialize;
use std::{
    fs::File,
    io::Read,
    path::{Path, PathBuf},
};

const LIMIT: u64 = 1024 * 1024;
const IMAGE_LIMIT: u64 = 10 * 1024 * 1024;

pub(crate) struct Target {
    pub path: PathBuf,
    pub line: Option<usize>,
}

pub(crate) fn target(value: &str) -> Option<Target> {
    if value.is_empty()
        || value.len() > 8192
        || value.starts_with('#')
        || value.starts_with("//")
        || value.chars().any(char::is_control)
    {
        return None;
    }
    let (value, hash_line) = match value.rsplit_once("#L") {
        Some((path, line)) => (path, line.split('-').next()?.parse::<usize>().ok()),
        None => (value, None),
    };
    let (value, line) = if let Some((path, number)) = value.rsplit_once(':') {
        if let Ok(number) = number.parse::<usize>() {
            // file:line:column references use the preceding number as the line.
            if let Some((file, line)) = path.rsplit_once(':') {
                if let Ok(line) = line.parse::<usize>() {
                    (file, Some(line))
                } else {
                    (path, Some(number))
                }
            } else {
                (path, Some(number))
            }
        } else {
            (value, hash_line)
        }
    } else {
        (value, hash_line)
    };
    let path = if value.starts_with("file:") {
        url::Url::parse(value).ok()?.to_file_path().ok()?
    } else {
        if url::Url::parse(value).is_ok() {
            return None;
        }
        PathBuf::from(value)
    };
    if path.as_os_str().is_empty() || (!path.is_absolute() && path.extension().is_none()) {
        return None;
    }
    Some(Target {
        path,
        line: line.filter(|line| *line > 0),
    })
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct Source {
    path: String,
    text: String,
    line: Option<usize>,
    #[serde(skip_serializing_if = "Option::is_none")]
    image: Option<String>,
}

pub(crate) fn read(directory: &Path, roots: &[PathBuf], value: &str) -> Result<Source> {
    let target = target(value).context("This link is not a source file")?;
    let requested = if target.path.is_absolute() {
        target.path
    } else {
        directory.join(target.path)
    };
    let path = requested
        .canonicalize()
        .context("Source file is no longer available")?;
    ensure!(
        roots
            .iter()
            .filter_map(|root| root.canonicalize().ok())
            .any(|root| path.starts_with(root)),
        "Source file is outside the monitored repositories"
    );
    let metadata = path.metadata()?;
    ensure!(metadata.is_file(), "This link points to a folder");
    ensure!(
        metadata.len() <= IMAGE_LIMIT,
        "File preview is limited to 10 MB"
    );
    let file = File::open(&path).context("Could not open source file")?;
    ensure!(
        file.metadata()?.is_file(),
        "This link does not point to a regular file"
    );
    let mut bytes = vec![];
    file.take(IMAGE_LIMIT + 1).read_to_end(&mut bytes)?;
    ensure!(
        bytes.len() as u64 <= IMAGE_LIMIT,
        "File preview is limited to 10 MB"
    );
    let mime = if bytes.starts_with(b"\x89PNG\r\n\x1a\n") {
        Some("image/png")
    } else if bytes.starts_with(&[0xff, 0xd8, 0xff]) {
        Some("image/jpeg")
    } else if bytes.starts_with(b"RIFF") && bytes.get(8..12) == Some(b"WEBP") {
        Some("image/webp")
    } else {
        None
    };
    if let Some(mime) = mime {
        return Ok(Source {
            path: path.display().to_string(),
            text: String::new(),
            line: None,
            image: Some(format!("data:{mime};base64,{}", STANDARD.encode(&bytes))),
        });
    }
    ensure!(
        bytes.len() as u64 <= LIMIT,
        "Source preview is limited to 1 MB"
    );
    ensure!(
        !bytes.contains(&0),
        "Binary files cannot be previewed as source"
    );
    let text = String::from_utf8(bytes).context("Source file is not UTF-8 text")?;
    ensure!(
        text.lines().count() <= 20_000,
        "Source preview is limited to 20,000 lines"
    );
    Ok(Source {
        path: path.display().to_string(),
        text,
        line: target.line,
        image: None,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn local_png_links_return_an_image_instead_of_a_binary_source_error() {
        let root = tempfile::tempdir().unwrap();
        let fixture = crate::agents::codex::images::fixture();
        let url = fixture["payload"]["output"][0]["image_url"]
            .as_str()
            .unwrap();
        let bytes = STANDARD.decode(url.split_once(',').unwrap().1).unwrap();
        std::fs::write(root.path().join("sizes.png"), bytes).unwrap();
        let preview = read(root.path(), &[root.path().into()], "sizes.png").unwrap();
        assert_eq!(preview.image.as_deref(), Some(url));
        assert!(preview.text.is_empty());
        std::fs::write(root.path().join("fake.png"), "ordinary text").unwrap();
        let preview = read(root.path(), &[root.path().into()], "fake.png").unwrap();
        assert!(preview.image.is_none());
        assert_eq!(preview.text, "ordinary text");
    }

    #[test]
    fn source_links_preserve_lines_and_stay_inside_registered_roots() {
        let root = tempfile::tempdir().unwrap();
        let outside = tempfile::tempdir().unwrap();
        let path = root.path().join("source.py");
        std::fs::write(&path, "first\nsecond\nthird\n").unwrap();
        let source = read(
            root.path(),
            &[root.path().into()],
            &format!("{}:2", path.display()),
        )
        .unwrap();
        assert_eq!(source.line, Some(2));
        assert!(source.text.contains("second"));
        assert_eq!(target("source.py:2:8").unwrap().line, Some(2));
        let uri = format!("{}:2", url::Url::from_file_path(&path).unwrap());
        assert_eq!(
            read(root.path(), &[root.path().into()], &uri).unwrap().line,
            Some(2)
        );
        assert_eq!(target("source.py#L3").unwrap().line, Some(3));
        assert!(target("https://example.com/a.py").is_none());
        assert!(target("javascript:alert(1)").is_none());
        let secret = outside.path().join("secret.txt");
        std::fs::write(&secret, "private").unwrap();
        assert!(read(root.path(), &[root.path().into()], secret.to_str().unwrap()).is_err());
        std::os::unix::fs::symlink(&secret, root.path().join("escape.txt")).unwrap();
        assert!(read(root.path(), &[root.path().into()], "escape.txt").is_err());
    }
}
