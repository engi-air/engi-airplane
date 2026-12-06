//! Read-only script discovery for the selected session's right panel.
use serde::Serialize;
use std::{
    io::{self, Read},
    path::Path,
};

#[derive(Debug, Serialize)]
pub struct Script {
    pub path: String,
    pub label: String,
    pub group: String,
    pub kind: &'static str,
    pub description: Option<String>,
    pub role: &'static str,
    #[serde(rename = "roleReason")]
    pub role_reason: &'static str,
    pub launch: serde_json::Value,
}
#[derive(Debug, Serialize)]
pub struct Listing {
    pub directory: String,
    pub files: Vec<Script>,
}

pub fn read(directory: &Path) -> Result<Listing, String> {
    let root = directory.join("scripts");
    let mut listing = Listing {
        directory: directory.display().to_string(),
        files: Vec::new(),
    };
    fn visit(
        root: &Path,
        directory: &Path,
        files: &mut Vec<Script>,
        depth: usize,
    ) -> io::Result<()> {
        if depth > 16 {
            return Err(io::Error::other("Scripts directory is nested too deeply"));
        }
        for entry in std::fs::read_dir(directory)? {
            let entry = entry?;
            let file_type = entry.file_type()?;
            let path = entry.path();
            if file_type.is_dir() {
                visit(root, &path, files, depth + 1)?;
            } else if file_type.is_file() {
                let kind = match path.extension().and_then(|extension| extension.to_str()) {
                    Some("sh") => "shell",
                    Some("py") => "python",
                    _ => continue,
                };
                if files.len() == 2000 {
                    return Err(io::Error::other("Too many scripts to list"));
                }
                let analysis = analyze_file(&path, kind);
                files.push(Script {
                    label: path.strip_prefix(root).unwrap().to_string_lossy().into_owned(),
                    group: "scripts/".into(),
                    path: path
                        .strip_prefix(root)
                        .unwrap()
                        .to_string_lossy()
                        .into_owned(),
                    kind,
                    description: analysis.description,
                    role: analysis.role,
                    role_reason: analysis.reason,
                    launch: serde_json::json!({"options":[], "commands":[], "commandRequired":false}),
                });
            }
        }
        Ok(())
    }
    match visit(&root, &root, &mut listing.files, 0) {
        Ok(()) => {}
        Err(error) if error.kind() == io::ErrorKind::NotFound && !root.exists() => {}
        Err(error) => return Err(format!("Could not read scripts: {error}")),
    }
    listing
        .files
        .sort_by(|left, right| left.path.cmp(&right.path));
    let mut command = std::process::Command::new("python3");
    command
        .args(["-I", "-S", "-c", include_str!("script_options.py")])
        .arg(&root);
    if let Ok((Some(0), output, _)) =
        crate::app::process::output_with_timeout(&mut command, std::time::Duration::from_secs(10))
        && output.len() <= 3 * 1024 * 1024
        && let Ok(schemas) =
            serde_json::from_str::<serde_json::Map<String, serde_json::Value>>(&output)
    {
        for script in &mut listing.files {
            if let Some(schema) = schemas.get(&script.path) {
                script.launch = schema.clone();
            }
        }
    }
    for makefile in crate::app::make_launchers::read(directory)? {
        for target in makefile.targets {
            listing.files.push(Script {
                path: format!("make:{}:{}", makefile.name, target.name),
                label: target.name,
                group: makefile.name.clone(),
                kind: "make",
                description: target.description,
                role: "script",
                role_reason: "Makefile target",
                launch: serde_json::json!({"options":[], "commands":[], "commandRequired":false}),
            });
        }
    }
    Ok(listing)
}

struct Analysis {
    description: Option<String>,
    role: &'static str,
    reason: &'static str,
}

fn analyze_file(path: &Path, kind: &str) -> Analysis {
    const LIMIT: u64 = 64 * 1024;
    let mut bytes = Vec::new();
    let result =
        std::fs::File::open(path).and_then(|file| file.take(LIMIT + 1).read_to_end(&mut bytes));
    if result.is_err() {
        return Analysis {
            description: None,
            role: "unknown",
            reason: "Could not read the source",
        };
    }
    let complete = bytes.len() <= LIMIT as usize;
    bytes.truncate(LIMIT as usize);
    analyze(&String::from_utf8_lossy(&bytes), path, kind, complete)
}

fn summary(text: &str) -> Option<String> {
    let paragraph = text
        .trim()
        .lines()
        .take_while(|line| !line.trim().is_empty())
        .collect::<Vec<_>>()
        .join(" ");
    let value = paragraph.split_whitespace().collect::<Vec<_>>().join(" ");
    if value.is_empty() {
        return None;
    }
    let mut shortened: String = value.chars().take(360).collect();
    if value.chars().count() > 360 {
        shortened.push('…');
    }
    Some(shortened)
}

fn description(source: &str, kind: &str) -> Option<String> {
    let mut comments = Vec::new();
    let mut code = source.trim_start_matches('\u{feff}');
    while let Some((line, rest)) = code.split_once('\n') {
        let line = line.trim();
        if line.is_empty() {
            code = rest;
            continue;
        }
        let Some(comment) = line.strip_prefix('#') else {
            break;
        };
        let comment = comment.trim();
        if !comment.starts_with('!')
            && !comment.contains("coding:")
            && !comment.contains("coding=")
            && !comment.starts_with("Copyright")
            && !comment.starts_with("SPDX-")
            && !comment.is_empty()
        {
            comments.push(comment);
        }
        code = rest;
    }
    if kind == "python" {
        let code = code.trim_start();
        let code = code
            .strip_prefix('r')
            .or_else(|| code.strip_prefix('u'))
            .unwrap_or(code);
        for quote in ["\"\"\"", "'''"] {
            if let Some(docstring) = code.strip_prefix(quote)
                && let Some((text, _)) = docstring.split_once(quote)
            {
                return summary(text);
            }
        }
    }
    summary(&comments.join(" "))
}

/// Ignore comments and quoted examples when looking for executable statements.
/// Preserve newlines and indentation so function bodies cannot become entry points.
fn code_without_strings(source: &str) -> String {
    let chars: Vec<_> = source.chars().collect();
    let mut code = String::new();
    let mut index = 0;
    while index < chars.len() {
        let character = chars[index];
        if character == '#' {
            while index < chars.len() && chars[index] != '\n' {
                index += 1;
            }
        } else if character == '\'' || character == '"' {
            // Raw/unicode Python docstring prefixes are part of the literal.
            if code.ends_with(['r', 'u', 'R', 'U'])
                && !code
                    .chars()
                    .rev()
                    .nth(1)
                    .is_some_and(|character| character.is_alphanumeric() || character == '_')
            {
                code.pop();
            }
            let triple = chars.get(index + 1) == Some(&character)
                && chars.get(index + 2) == Some(&character);
            let width = if triple { 3 } else { 1 };
            index += width;
            let start = index;
            while index < chars.len() {
                if chars[index] == '\\' {
                    index = (index + 2).min(chars.len());
                    continue;
                }
                if chars[index] == character
                    && (!triple
                        || (chars.get(index + 1) == Some(&character)
                            && chars.get(index + 2) == Some(&character)))
                {
                    break;
                }
                index += 1;
            }
            let text: String = chars[start..index].iter().collect();
            if !triple && text == "__main__" {
                code.push_str("'__main__'");
            } else {
                code.push(' ');
                for character in text.chars().filter(|character| *character == '\n') {
                    code.push(character);
                }
            }
            index = (index + width).min(chars.len());
        } else {
            code.push(character);
            index += 1;
        }
    }
    code
}

/// Heredoc text is data, including apostrophes and braces that are not shell syntax.
/// Keep line boundaries so function nesting is still analyzed correctly.
fn without_shell_heredocs(source: &str) -> String {
    use std::collections::VecDeque;
    let mut pending = VecDeque::<(String, bool)>::new();
    let mut output = String::new();
    let mut quote = None;
    for line in source.split_inclusive('\n') {
        let text = line.trim_end_matches('\n');
        if let Some((delimiter, tabs)) = pending.front() {
            let candidate = if *tabs { text.trim_start_matches('\t') } else { text };
            if candidate == delimiter { pending.pop_front(); }
            if line.ends_with('\n') { output.push('\n'); }
            continue;
        }
        output.push_str(line);
        let chars = text.chars().collect::<Vec<_>>();
        let mut i = 0;
        while i < chars.len() {
            let c = chars[i];
            if c == '\\' && quote != Some('\'') { i += 2; continue; }
            if let Some(active) = quote {
                if c == active { quote = None; }
                i += 1; continue;
            }
            if matches!(c, '\'' | '"') { quote = Some(c); i += 1; continue; }
            if c == '#' && (i == 0 || chars[i - 1].is_whitespace() || ";|&()".contains(chars[i - 1])) { break; }
            if c != '<' || chars.get(i + 1) != Some(&'<') { i += 1; continue; }
            // A here-string is an ordinary expression, not a document body.
            if chars.get(i + 2) == Some(&'<') { i += 3; continue; }
            i += 2;
            let tabs = chars.get(i) == Some(&'-');
            if tabs { i += 1; }
            while chars.get(i).is_some_and(|c| c.is_whitespace()) { i += 1; }
            let mut delimiter = String::new();
            let mut delimiter_quote = None;
            let mut started = false;
            while let Some(&c) = chars.get(i) {
                if let Some(active) = delimiter_quote {
                    if c == active { delimiter_quote = None; }
                    else if c == '\\' && active == '"' && chars.get(i + 1).is_some() {
                        i += 1; delimiter.push(chars[i]);
                    } else { delimiter.push(c); }
                } else if c.is_whitespace() || ";|&()< >".contains(c) { break; }
                else if matches!(c, '\'' | '"') { delimiter_quote = Some(c); }
                else if c == '\\' && chars.get(i + 1).is_some() { i += 1; delimiter.push(chars[i]); }
                else { delimiter.push(c); }
                started = true;
                i += 1;
            }
            if started && delimiter_quote.is_none() { pending.push_back((delimiter, tabs)); }
        }
    }
    output
}

fn shell_function_definition(line: &str) -> bool {
    let (line, keyword) = match line.strip_prefix("function ") {
        Some(rest) => (rest.trim_start(), true),
        None => (line, false),
    };
    let name = line.chars().take_while(|c| c.is_ascii_alphanumeric() || *c == '_').collect::<String>();
    if name.is_empty() || name.starts_with(|c: char| c.is_ascii_digit()) { return false; }
    let rest = line[name.len()..].trim_start();
    let rest = if let Some(rest) = rest.strip_prefix("()") { rest.trim_start() }
        else if keyword { rest } else { return false; };
    rest.is_empty() || rest.starts_with('{')
}

fn analyze(source: &str, path: &Path, kind: &str, complete: bool) -> Analysis {
    let description = description(source, kind);
    let source = source.trim_start_matches('\u{feff}');
    let shell_source;
    let code = code_without_strings(if kind == "shell" {
        shell_source = without_shell_heredocs(source);
        &shell_source
    } else { source });
    let mut definitions = false;
    let mut executable = false;
    if kind == "python" {
        let mut brackets = 0_i32;
        for line in code.lines() {
            let starts_statement = brackets == 0 && !line.starts_with(char::is_whitespace);
            for character in line.chars() {
                match character {
                    '(' | '[' | '{' => brackets += 1,
                    ')' | ']' | '}' => brackets = (brackets - 1).max(0),
                    _ => {}
                }
            }
            if !starts_statement {
                continue;
            }
            let line = line.trim();
            if line.is_empty() {
                continue;
            }
            let compact: String = line
                .chars()
                .filter(|character| !character.is_whitespace())
                .collect();
            if matches!(
                compact.as_str(),
                "if__name__=='__main__':" | "if'__main__'==__name__:"
            ) {
                return Analysis {
                    description,
                    role: "script",
                    reason: "Python __main__ entry point",
                };
            }
            if line.starts_with("def ")
                || line.starts_with("async def ")
                || line.starts_with("class ")
            {
                definitions = true;
            } else if !(line.starts_with("import ")
                || line.starts_with("from ")
                || line.starts_with('@')
                || (line.contains('=') && !line.contains('(')))
            {
                executable = true;
            }
        }
        if complete && path.file_name().is_some_and(|name| name == "__init__.py") && !executable {
            return Analysis {
                description,
                role: "library",
                reason: "Python package module",
            };
        }
    } else {
        let mut depth = 0_i32;
        for line in code.lines() {
            let line = line.trim();
            if line.is_empty() {
                continue;
            }
            let function = shell_function_definition(line);
            if depth == 0 {
                if function && (line.contains('{') || line.ends_with("()")) {
                    definitions = true;
                } else if !(line == "{"
                    || line == "}"
                    || line.starts_with("set ")
                    || line.starts_with("export ")
                    || line.starts_with("source ")
                    || line.starts_with(". ")
                    || (line.contains('=') && !line.contains("$(")))
                {
                    executable = true;
                }
            }
            depth += line.chars().filter(|character| *character == '{').count() as i32;
            depth -= line.chars().filter(|character| *character == '}').count() as i32;
            depth = depth.max(0);
        }
    }
    let (role, reason) = if executable {
        ("script", "Contains top-level executable statements")
    } else if complete && definitions {
        (
            "library",
            "Definitions only; no detected top-level execution",
        )
    } else {
        (
            "unknown",
            if complete {
                "No clear entry point or library structure"
            } else {
                "Only the first 64 KiB were analyzed"
            },
        )
    };
    Analysis {
        description,
        role,
        reason,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn lists_only_shell_and_python_scripts_including_subfolders() {
        let directory = tempfile::tempdir().unwrap();
        let scripts = directory.path().join("scripts");
        std::fs::create_dir_all(scripts.join("nested")).unwrap();
        for name in ["run.sh", "nested/check.py", "README.md", "tool.js"] {
            std::fs::write(scripts.join(name), "").unwrap();
        }
        std::fs::write(directory.path().join("outside.py"), "").unwrap();
        let listing = read(directory.path()).unwrap();
        assert_eq!(
            listing
                .files
                .iter()
                .map(|file| (file.path.as_str(), file.kind))
                .collect::<Vec<_>>(),
            vec![("nested/check.py", "python"), ("run.sh", "shell")]
        );
    }
    #[test]
    fn missing_scripts_folder_is_an_empty_list() {
        let directory = tempfile::tempdir().unwrap();
        assert!(read(directory.path()).unwrap().files.is_empty());
    }
    #[cfg(unix)]
    #[test]
    fn does_not_follow_links_outside_the_scripts_folder_or_cycles() {
        let directory = tempfile::tempdir().unwrap();
        let scripts = directory.path().join("scripts");
        std::fs::create_dir(&scripts).unwrap();
        std::os::unix::fs::symlink(directory.path(), scripts.join("loop")).unwrap();
        std::os::unix::fs::symlink("/tmp/outside.py", scripts.join("linked.py")).unwrap();
        assert!(read(directory.path()).unwrap().files.is_empty());
    }
    #[test]
    fn extracts_python_docstring_and_finds_real_entry_point() {
        let source = "#!/usr/bin/env python3\n# coding: utf-8\n\"\"\"Restart the monitor.\nPreserves access.\n\nDetailed usage follows.\"\"\"\nimport sys\ndef main():\n    pass\nif __name__ == \"__main__\":\n    main()\n";
        let result = analyze(source, Path::new("restart.py"), "python", true);
        assert_eq!(
            result.description.as_deref(),
            Some("Restart the monitor. Preserves access.")
        );
        assert_eq!(result.role, "script");
        assert_eq!(result.reason, "Python __main__ entry point");
    }
    #[test]
    fn docstring_examples_and_function_bodies_are_not_entry_points() {
        let source = "\"\"\"Helpers.\n\nif __name__ == '__main__':\n    example()\n\"\"\"\n# if __name__ == '__main__':\ndef helper(\n    value,\n):\n    print(value)\n";
        let result = analyze(source, Path::new("helpers.py"), "python", true);
        assert_eq!(result.description.as_deref(), Some("Helpers."));
        assert_eq!(result.role, "library");
        assert_eq!(
            analyze(
                "r\"\"\"Shared helpers.\"\"\"\ndef helper():\n    pass\n",
                Path::new("raw.py"),
                "python",
                true
            )
            .role,
            "library"
        );
        assert_eq!(
            analyze(
                "from .helpers import helper\n",
                Path::new("__init__.py"),
                "python",
                true
            )
            .role,
            "library"
        );
    }
    #[test]
    fn distinguishes_shell_helpers_from_scripts_that_invoke_them() {
        let helpers =
            "#!/bin/bash\n# Shared build helpers.\nset -eu\nlog() {\n  echo \"message\"\n}\n";
        let result = analyze(helpers, Path::new("helpers.sh"), "shell", true);
        assert_eq!(result.description.as_deref(), Some("Shared build helpers."));
        assert_eq!(result.role, "library");
        assert_eq!(
            analyze(
                &format!("{helpers}\nlog hello\n"),
                Path::new("build.sh"),
                "shell",
                true
            )
            .role,
            "script"
        );
        assert_eq!(
            analyze(
                "#!/bin/sh\n# Build locally.\ncd /repo\ncargo build\n",
                Path::new("build.sh"),
                "shell",
                true
            )
            .role,
            "script"
        );
    }
    #[test]
    fn shell_usage_heredocs_do_not_hide_the_entry_point() {
        let helper = "#!/bin/bash\nset -euo pipefail\nusage() {\n  cat <<'HELP'\nBuild with Xcode's tools.\nThese { braces and quotes \" aren't shell code.\nHELP\n}\n";
        assert_eq!(analyze(helper, Path::new("helpers.sh"), "shell", true).role, "library");
        let executable = format!("{helper}\nbuild_args=()\nwhile [[ $# -gt 0 ]]; do\n  shift\ndone\nflutter build ipa --release\n");
        assert_eq!(analyze(&executable, Path::new("build-ipa.sh"), "shell", true).role, "script");
        assert!(!shell_function_definition("build_args=()"));
        assert!(shell_function_definition("usage() {"));
        assert!(shell_function_definition("function usage {"));
    }
    #[test]
    fn shell_heredocs_support_tabs_multiple_documents_and_here_strings() {
        let source = "help() {\ncat <<-ONE <<\\TWO\n\tXcode's { tools\n\tONE\nmore ' text }\nTWO\n}\necho done\n";
        let code = without_shell_heredocs(source);
        assert!(!code.contains("Xcode") && !code.contains("more '"));
        assert!(code.contains("echo done"));
        assert_eq!(source.lines().count(), code.lines().count());
        assert_eq!(analyze(source, Path::new("run.sh"), "shell", true).role, "script");
        let inline = "cat <<< 'hello'\necho done\n";
        assert_eq!(without_shell_heredocs(inline), inline);
    }

    #[test]
    fn empty_or_truncated_source_is_not_assumed_to_be_a_library() {
        assert_eq!(
            analyze("", Path::new("empty.py"), "python", true).role,
            "unknown"
        );
        assert_eq!(
            analyze(
                "def helper():\n    pass\n",
                Path::new("big.py"),
                "python",
                false
            )
            .role,
            "unknown"
        );
        assert_eq!(
            analyze("print('hello')\n", Path::new("run.py"), "python", true).role,
            "script"
        );
        assert_eq!(summary(&"x".repeat(1000)).unwrap().chars().count(), 361);
    }
    #[test]
    fn launch_options_are_extracted_without_executing_the_source() {
        let directory = tempfile::tempdir().unwrap();
        std::fs::create_dir(directory.path().join("scripts")).unwrap();
        std::fs::write(
            directory.path().join("scripts/options.py"),
            r#"raise RuntimeError('must never run during discovery')
import argparse
parser = argparse.ArgumentParser()
parser.add_argument('--name', required=True)
"#,
        )
        .unwrap();
        let listing = read(directory.path()).unwrap();
        let options = &listing.files[0].launch["options"];
        assert_eq!(options[0]["flags"], serde_json::json!(["--name"]));
        assert_eq!(options[0]["required"], true);
    }
}
