//! Discover literal Make targets without evaluating makefiles or recipes.
use serde::Serialize;
use std::{collections::HashSet, io::Read, path::Path};

#[derive(Debug, Serialize)]
pub struct Target {
    pub name: String,
    pub description: Option<String>,
}
#[derive(Debug, Serialize)]
pub struct Makefile {
    pub name: String,
    pub targets: Vec<Target>,
}
pub fn valid_target(name: &str) -> bool {
    !name.is_empty()
        && name.len() <= 256
        && !name.starts_with(['-', '.'])
        && name
            .chars()
            .all(|character| character.is_alphanumeric() || matches!(character, '_' | '-' | '.'))
}
pub fn read(directory: &Path) -> Result<Vec<Makefile>, String> {
    for name in ["GNUmakefile", "makefile", "Makefile"] {
        let path = directory.join(name);
        if !path.is_file() {
            continue;
        }
        let mut bytes = Vec::new();
        std::fs::File::open(&path)
            .and_then(|file| file.take(256 * 1024).read_to_end(&mut bytes))
            .map_err(|error| format!("Could not read {name}: {error}"))?;
        return Ok(vec![Makefile {
            name: name.into(),
            targets: parse(&String::from_utf8_lossy(&bytes)),
        }]);
    }
    Ok(vec![])
}
fn parse(source: &str) -> Vec<Target> {
    let mut targets = Vec::new();
    let mut seen = HashSet::new();
    let mut comment = None;
    let mut definition = false;
    let joined = source.replace("\\\n", " ");
    for line in joined.lines() {
        let trimmed = line.trim();
        if trimmed.starts_with("define ") {
            definition = true;
            continue;
        }
        if trimmed == "endef" {
            definition = false;
            continue;
        }
        if definition || line.starts_with('\t') {
            continue;
        }
        if let Some(text) = trimmed.strip_prefix('#') {
            let text = text.trim_start_matches('#').trim();
            comment = (!text.is_empty()
                && text.chars().any(|character| character.is_alphanumeric()))
            .then(|| text.to_owned());
            continue;
        }
        if trimmed.is_empty() {
            comment = None;
            continue;
        }
        let Some((names, rest)) = trimmed.split_once(':') else {
            comment = None;
            continue;
        };
        if rest.starts_with('=') || names.contains('=') {
            comment = None;
            continue;
        }
        let description = rest
            .split_once('#')
            .map(|(_, text)| text.trim_start_matches('#').trim().to_owned())
            .filter(|text| !text.is_empty())
            .or_else(|| comment.take());
        for name in names.split_whitespace() {
            if targets.len() >= 256 {
                break;
            }
            if valid_target(name) && seen.insert(name.to_owned()) {
                targets.push(Target {
                    name: name.into(),
                    description: description.clone(),
                });
            }
        }
        comment = None;
    }
    // Many projects document targets in the recipe of `make help`.
    for line in source.lines() {
        let line = line.trim().trim_start_matches('@');
        if !line.starts_with("echo ") && !line.starts_with("printf ") {
            continue;
        }
        let Some((_, usage)) = line.split_once("make ") else {
            continue;
        };
        let usage = usage.trim_end_matches(['"', '\'', ';']);
        let Some((name, description)) = usage.split_once(char::is_whitespace) else {
            continue;
        };
        let description = description.trim();
        if !description.is_empty()
            && !description.starts_with('-')
            && let Some(target) = targets
                .iter_mut()
                .find(|target| target.name == name && target.description.is_none())
        {
            target.description = Some(description.into());
        }
    }
    targets
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn finds_targets_and_descriptions_without_recipes_variables_or_patterns() {
        let source = "SHELL := /bin/bash\n.PHONY: build test clean\nbuild: ## Build application\n\t@echo hidden: recipe\n# Run tests\ntest:\n\techo ok\nclean:\n\trm -rf build\n%.o: %.c\nhelp:\n\t@echo \"  make clean    Remove build artifacts\"\n";
        let targets = parse(source);
        assert_eq!(
            targets
                .iter()
                .map(|target| target.name.as_str())
                .collect::<Vec<_>>(),
            ["build", "test", "clean", "help"]
        );
        assert_eq!(targets[0].description.as_deref(), Some("Build application"));
        assert_eq!(targets[1].description.as_deref(), Some("Run tests"));
        assert_eq!(
            targets[2].description.as_deref(),
            Some("Remove build artifacts")
        );
    }
    #[test]
    fn skips_macros_and_rejects_option_like_target_names() {
        let targets = parse("define template\nnot-a-target:\nendef\nstart stop:\nstart:\n");
        assert_eq!(targets.len(), 2);
        assert!(!valid_target("--eval=anything"));
        assert!(!valid_target("../outside"));
        assert!(valid_target("run-macos"));
    }
}
