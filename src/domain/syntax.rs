//! Shared, lazy, bounded code highlighting. No language guessing or frontend I/O.
use std::{
    collections::VecDeque,
    hash::{DefaultHasher, Hash, Hasher},
    sync::{Arc, LazyLock, Mutex},
};
use syntect::{
    easy::HighlightLines, highlighting::ThemeSet, parsing::SyntaxSet, util::LinesWithEndings,
};

pub(super) const MAX_CODE_BYTES: usize = 16 * 1024;
const MAX_LINE_BYTES: usize = 1024;
const MAX_LINES: usize = 500;
const MAX_SPANS: usize = 4096;
const CACHE_BYTES: usize = 2 * 1024 * 1024;
const CACHE_ENTRIES: usize = 32;
static SYNTAXES: LazyLock<SyntaxSet> = LazyLock::new(SyntaxSet::load_defaults_newlines);
static THEMES: LazyLock<ThemeSet> = LazyLock::new(ThemeSet::load_defaults);
static CACHE: LazyLock<Mutex<Cache>> = LazyLock::new(|| Mutex::new(Cache::default()));

#[derive(Clone, Copy, Debug, PartialEq, Eq, serde::Serialize)]
pub struct Colors {
    pub light: [u8; 3],
    pub dark: [u8; 3],
}
#[derive(Debug)]
pub struct Span {
    pub text: String,
    pub colors: Colors,
}
struct Entry {
    fingerprint: u64,
    language: String,
    source: String,
    spans: Arc<[Span]>,
    bytes: usize,
}
#[derive(Default)]
struct Cache {
    entries: VecDeque<Entry>,
    bytes: usize,
}
impl Cache {
    fn get(&mut self, fingerprint: u64, language: &str, source: &str) -> Option<Arc<[Span]>> {
        let index = self.entries.iter().position(|entry| {
            entry.fingerprint == fingerprint && entry.language == language && entry.source == source
        })?;
        let entry = self.entries.remove(index)?;
        let spans = entry.spans.clone();
        self.entries.push_back(entry);
        Some(spans)
    }
    fn insert(&mut self, fingerprint: u64, language: &str, source: &str, spans: Arc<[Span]>) {
        let bytes = std::mem::size_of::<Entry>()
            + language.len()
            + source.len()
            + std::mem::size_of_val(spans.as_ref())
            + spans.iter().map(|span| span.text.capacity()).sum::<usize>();
        if bytes > CACHE_BYTES {
            return;
        }
        while self.entries.len() >= CACHE_ENTRIES || self.bytes + bytes > CACHE_BYTES {
            let Some(entry) = self.entries.pop_front() else {
                break;
            };
            self.bytes -= entry.bytes;
        }
        self.bytes += bytes;
        self.entries.push_back(Entry {
            fingerprint,
            language: language.into(),
            source: source.into(),
            spans,
            bytes,
        });
    }
}
fn language(token: &str) -> String {
    match token
        .split_whitespace()
        .next()
        .unwrap_or("")
        .to_ascii_lowercase()
        .as_str()
    {
        "rs" => "rust".into(),
        "py" | "python3" => "python".into(),
        "js" => "javascript".into(),
        "shell" | "bash" | "zsh" => "sh".into(),
        "yml" => "yaml".into(),
        "c++" => "cpp".into(),
        "c#" => "cs".into(),
        token => token.into(),
    }
}

/// A compact label for an explicit fence language; never infer from source.
pub fn label(token: &str) -> Option<String> {
    let token = token.split_whitespace().next()?;
    let canonical = language(token);
    let label: String = match canonical.as_str() {
        "rust" => "Rust".into(),
        "python" => "Python".into(),
        "javascript" => "JavaScript".into(),
        "ts" | "typescript" => "TypeScript".into(),
        "sh" => "Shell".into(),
        "json" => "JSON".into(),
        "yaml" => "YAML".into(),
        "html" => "HTML".into(),
        "css" => "CSS".into(),
        "sql" => "SQL".into(),
        "text" | "plain" | "plaintext" | "txt" | "none" => "Text".into(),
        _ => token.chars().filter(|c| !c.is_control()).take(64).collect(),
    };
    (!label.is_empty()).then_some(label)
}

/// An empty result means render the original code unchanged and without colors.
pub fn highlight(token: &str, code: &str) -> Arc<[Span]> {
    let language = language(token);
    if matches!(
        language.as_str(),
        "" | "text" | "plain" | "plaintext" | "txt" | "none"
    ) || code.is_empty()
        || code.len() > MAX_CODE_BYTES
        || code.lines().take(MAX_LINES + 1).count() > MAX_LINES
        || code.lines().any(|line| line.len() > MAX_LINE_BYTES)
    {
        return Arc::from([]);
    }
    let mut hash = DefaultHasher::new();
    language.hash(&mut hash);
    code.hash(&mut hash);
    let fingerprint = hash.finish();
    if let Some(spans) =
        CACHE
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .get(fingerprint, &language, code)
    {
        return spans;
    }
    // Do not hold the cache mutex while running syntax grammars.
    let spans: Arc<[Span]> = generate(&language, code).unwrap_or_default().into();
    let mut cache = CACHE.lock().unwrap_or_else(|e| e.into_inner());
    if let Some(existing) = cache.get(fingerprint, &language, code) {
        return existing;
    }
    cache.insert(fingerprint, &language, code, spans.clone());
    spans
}
fn generate(language: &str, code: &str) -> Option<Vec<Span>> {
    let syntax = SYNTAXES.find_syntax_by_token(language)?;
    if syntax.name == "Plain Text" {
        return None;
    }
    let mut dark = HighlightLines::new(syntax, THEMES.themes.get("base16-ocean.dark")?);
    let mut light = HighlightLines::new(syntax, THEMES.themes.get("InspiredGitHub")?);
    let mut spans: Vec<Span> = Vec::new();
    for line in LinesWithEndings::from(code) {
        let dark = dark.highlight_line(line, &SYNTAXES).ok()?;
        let light = light.highlight_line(line, &SYNTAXES).ok()?;
        let (mut d, mut l, mut offset, mut dark_offset, mut light_offset) = (0, 0, 0, 0, 0);
        while offset < line.len() {
            let (dark_style, dark_text) = dark.get(d)?;
            let (light_style, light_text) = light.get(l)?;
            let length = (dark_text.len() - dark_offset).min(light_text.len() - light_offset);
            if length == 0 {
                return None;
            }
            let text = line.get(offset..offset + length)?;
            let colors = Colors {
                dark: [
                    dark_style.foreground.r,
                    dark_style.foreground.g,
                    dark_style.foreground.b,
                ],
                light: [
                    light_style.foreground.r,
                    light_style.foreground.g,
                    light_style.foreground.b,
                ],
            };
            if let Some(previous) = spans.last_mut().filter(|span| span.colors == colors) {
                previous.text.push_str(text);
            } else {
                if spans.len() >= MAX_SPANS {
                    return None;
                }
                spans.push(Span {
                    text: text.into(),
                    colors,
                });
            }
            offset += length;
            dark_offset += length;
            light_offset += length;
            if dark_offset == dark_text.len() {
                d += 1;
                dark_offset = 0;
            }
            if light_offset == light_text.len() {
                l += 1;
                light_offset = 0;
            }
        }
    }
    Some(spans)
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn known_languages_preserve_source_and_have_theme_specific_colors() {
        for (language, source) in [
            (
                "rust",
                "// A comment\nfn main() { let value = \"café 🙂\"; }\n",
            ),
            ("python", "# A comment\ndef greet():\n    return 'hello'\n"),
            ("bash", "#!/bin/sh\necho \"hello\"\n"),
            ("json", "{\"name\": \"demo\", \"count\": 42}\n"),
            ("javascript", "// A comment\nconst answer = 'hello';\n"),
        ] {
            let spans = highlight(language, source);
            assert!(!spans.is_empty(), "{language}");
            assert_eq!(
                spans
                    .iter()
                    .map(|span| span.text.as_str())
                    .collect::<String>(),
                source
            );
            assert!(
                spans.iter().any(|span| span.colors != spans[0].colors),
                "{language}"
            );
            assert!(
                spans
                    .iter()
                    .any(|span| span.colors.light != span.colors.dark)
            );
        }
    }
    #[test]
    fn plain_unknown_and_oversized_blocks_do_not_run_highlighting() {
        for language in ["", "text", "plaintext", "unrecognized-language"] {
            assert!(highlight(language, "tree\n└── branch\n").is_empty());
        }
        assert!(highlight("rust", &"a".repeat(MAX_LINE_BYTES + 1)).is_empty());
        assert!(highlight("rust", &"x\n".repeat(MAX_LINES + 1)).is_empty());
        assert!(highlight("rust", &"code\n".repeat(MAX_CODE_BYTES)).is_empty());
    }
    #[test]
    fn results_are_reused_and_lru_storage_is_bounded() {
        let first = highlight("rust", "fn cached() {}\n");
        assert!(Arc::ptr_eq(&first, &highlight("rs", "fn cached() {}\n")));
        let mut cache = Cache::default();
        for index in 0..CACHE_ENTRIES + 10 {
            cache.insert(index as u64, "rust", &index.to_string(), Arc::from([]));
        }
        assert_eq!(cache.entries.len(), CACHE_ENTRIES);
        assert!(cache.bytes <= CACHE_BYTES);
        assert!(cache.get(0, "rust", "0").is_none());
        cache.insert(999, "rust", &"x".repeat(CACHE_BYTES), Arc::from([]));
        assert!(cache.bytes <= CACHE_BYTES);
    }
}
