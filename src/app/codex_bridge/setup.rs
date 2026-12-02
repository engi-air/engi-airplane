use super::*;
use serde_json::Value;
const KEY: &str = "chatgpt.cliExecutable";
const SIGNATURE: &str = "# AI Agent Monitor Codex stdio bridge";

fn skip(source: &[u8], mut i: usize) -> usize {
    loop {
        while source.get(i).is_some_and(u8::is_ascii_whitespace) {
            i += 1;
        }
        if source.get(i..i + 2) == Some(b"//") {
            while source.get(i).is_some_and(|b| *b != b'\n') {
                i += 1;
            }
        } else if source.get(i..i + 2) == Some(b"/*") {
            i += 2;
            while i < source.len() && source.get(i..i + 2) != Some(b"*/") {
                i += 1;
            }
            i = (i + 2).min(source.len());
        } else {
            return i;
        }
    }
}
fn string_end(source: &[u8], start: usize) -> Result<usize> {
    let quote = source[start];
    let mut i = start + 1;
    while i < source.len() {
        if source[i] == b'\\' {
            i += 2;
        } else if source[i] == quote {
            return Ok(i + 1);
        } else {
            i += 1;
        }
    }
    bail!("Unterminated VS Code settings string")
}
fn replace_setting(source: &str, value: &str) -> Result<String> {
    let config: Value = json5::from_str(source).context("Invalid VS Code settings JSONC")?;
    ensure!(config.is_object(), "VS Code settings must be an object");
    let bytes = source.as_bytes();
    let root = skip(bytes, 0);
    ensure!(bytes.get(root) == Some(&b'{'), "Invalid settings root");
    let mut depth = 1;
    let mut i = root + 1;
    while i < bytes.len() {
        i = skip(bytes, i);
        if i >= bytes.len() {
            break;
        }
        match bytes[i] {
            b'"' | b'\'' => {
                let end = string_end(bytes, i)?;
                let after = skip(bytes, end);
                if depth == 1
                    && bytes.get(after) == Some(&b':')
                    && json5::from_str::<String>(&source[i..end]).ok().as_deref() == Some(KEY)
                {
                    let start = skip(bytes, after + 1);
                    let end = if matches!(bytes.get(start), Some(b'"' | b'\'')) {
                        string_end(bytes, start)?
                    } else {
                        let mut end = start;
                        while bytes
                            .get(end)
                            .is_some_and(|b| !matches!(b, b',' | b'}') && !b.is_ascii_whitespace())
                        {
                            end += 1;
                        }
                        end
                    };
                    let mut out = source.to_owned();
                    out.replace_range(start..end, &serde_json::to_string(value)?);
                    let check: Value = json5::from_str(&out)?;
                    ensure!(check[KEY] == value, "Could not update Codex CLI setting");
                    return Ok(out);
                }
                i = end;
            }
            b'{' | b'[' => {
                depth += 1;
                i += 1;
            }
            b'}' | b']' => {
                depth -= 1;
                i += 1;
            }
            _ => i += 1,
        }
    }
    ensure!(
        config.get(KEY).is_none(),
        "Could not locate Codex CLI setting safely"
    );
    let entry = format!(
        "\n  {}: {},",
        serde_json::to_string(KEY)?,
        serde_json::to_string(value)?
    );
    let mut out = source.to_owned();
    out.insert_str(root + 1, &entry);
    let check: Value = json5::from_str(&out)?;
    ensure!(check[KEY] == value, "Could not add Codex CLI setting");
    Ok(out)
}
fn atomic(path: &Path, bytes: &[u8], mode: u32) -> Result<()> {
    fs::create_dir_all(path.parent().context("Missing config directory")?)?;
    let mut file = tempfile::NamedTempFile::new_in(path.parent().unwrap())?;
    file.as_file()
        .set_permissions(fs::Permissions::from_mode(mode))?;
    file.write_all(bytes)?;
    file.as_file().sync_all()?;
    file.persist(path)?;
    Ok(())
}

/// Explicit setup only. Never invoked during session discovery or ordinary launch.
pub fn install(settings: Option<PathBuf>, executable: Option<PathBuf>) -> Result<()> {
    let settings =
        settings.unwrap_or_else(|| crate::app::core::vscode_home().join("User/settings.json"));
    let original = match fs::symlink_metadata(&settings) {
        Ok(meta) => {
            ensure!(
                meta.is_file()
                    && meta.uid() == unsafe { libc::geteuid() }
                    && meta.len() <= 2 * 1024 * 1024,
                "Untrusted VS Code settings file"
            );
            fs::read_to_string(&settings)?
        }
        Err(e) if e.kind() == io::ErrorKind::NotFound => "{}\n".into(),
        Err(e) => return Err(e.into()),
    };
    let config: Value = json5::from_str(&original)?;
    let directory = crate::app::core::codex_home().join("ai-agent-monitor");
    secure_directory(&directory)?;
    let wrapper = directory.join("codex-vscode");
    if let Some(value) = config.get(KEY).filter(|v| !v.is_null()) {
        ensure!(
            value.as_str() == wrapper.to_str(),
            "A custom Codex CLI is already configured. Keep it or remove that setting explicitly before enabling the monitor bridge."
        );
    }
    let own = crate::app::core::bundle_executable();
    ensure!(own.is_file(), "Build the monitor app bundle first");
    let codex = match executable {
        Some(path) => Some(path),
        None => {
            find_codex(&crate::app::core::home())?;
            None
        }
    };
    let quote = |path: &Path| -> Result<String> {
        Ok(shlex::try_quote(path.to_str().context("Non-UTF8 integration path")?)?.into_owned())
    };
    let mut script = format!("#!/bin/sh\n{SIGNATURE}\nexec {} codex-proxy", quote(&own)?);
    if let Some(codex) = codex {
        ensure!(codex.is_file(), "Codex executable not found");
        script.push_str(&format!(" --codex {}", quote(&codex)?));
    }
    script.push_str(" -- \"$@\"\n");
    if wrapper.exists() {
        ensure!(
            fs::read_to_string(&wrapper)?.contains(SIGNATURE),
            "Refusing to replace an unrelated Codex wrapper"
        );
    }
    let updated = replace_setting(
        &original,
        wrapper.to_str().context("Non-UTF8 wrapper path")?,
    )?;
    let backup = directory.join("vscode-settings.before-bridge.jsonc");
    if !backup.exists() {
        let mut file = OpenOptions::new()
            .create_new(true)
            .write(true)
            .mode(0o600)
            .open(&backup)?;
        file.write_all(original.as_bytes())?;
    }
    if settings.exists() {
        ensure!(
            fs::read_to_string(&settings)? == original,
            "VS Code settings changed during setup; retry"
        );
    }
    atomic(&wrapper, script.as_bytes(), 0o700)?;
    atomic(&settings, updated.as_bytes(), 0o600)?;
    println!(
        "Configured Codex shared app-server bridge. Reload the VS Code window to activate.\nSettings: {}\nOriginal settings backup: {}",
        settings.display(),
        backup.display()
    );
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn settings_preserve_comments_and_touch_only_the_root_key() {
        let source = "{\n// \"chatgpt.cliExecutable\": \"comment\"\n\"nested\":{\"chatgpt.cliExecutable\":\"keep\"},\n\"chatgpt.cliExecutable\": /* keep comment */ null,\n\"other\":true,\n}";
        let out = replace_setting(source, "/path with spaces/codex").unwrap();
        assert!(out.contains("// \"chatgpt.cliExecutable\": \"comment\""));
        assert!(out.contains("\"nested\":{\"chatgpt.cliExecutable\":\"keep\"}"));
        assert!(out.contains("/* keep comment */ \"/path with spaces/codex\""));
        assert!(out.contains("\"other\":true,"));
        assert_eq!(
            replace_setting(&out, "/path with spaces/codex").unwrap(),
            out
        );
        for source in ["{}", "{/* comment */}", "{\"other\": {\"nested\":1}}"] {
            let out = replace_setting(source, "/wrapper").unwrap();
            let v: Value = json5::from_str(&out).unwrap();
            assert_eq!(v[KEY], "/wrapper");
        }
        assert!(replace_setting("[]", "/wrapper").is_err());
    }
}
