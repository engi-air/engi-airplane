//! Explicit VS Code integration for Codex versions without the old client IPC.
//! VS Code keeps its JSON-RPC stdio interface; independent clients join the same
//! app-server over its native same-user Unix WebSocket transport.
mod setup;
use anyhow::{Context, Result, bail, ensure};
pub use setup::install;
use std::{
    ffi::OsString,
    fs::{self, OpenOptions},
    io::{self, BufRead, Read, Write},
    os::{
        fd::AsRawFd,
        unix::{
            fs::{FileTypeExt, MetadataExt, OpenOptionsExt, PermissionsExt},
            net::UnixStream,
            process::CommandExt,
        },
    },
    path::{Path, PathBuf},
    process::{Command, Stdio},
    sync::mpsc,
    thread,
    time::{Duration, Instant},
};
use tungstenite::{Message, WebSocket, client::client_with_config, protocol::WebSocketConfig};
const MAX_FRAME: usize = 256 * 1024 * 1024;
const MAX_INPUT: usize = 64 * 1024 * 1024;
const WAIT: Duration = Duration::from_secs(20);

pub fn socket_path() -> PathBuf {
    crate::app::core::codex_home().join("ai-agent-monitor/vscode.sock")
}

pub fn find_codex(home: &Path) -> Result<PathBuf> {
    let mut candidates = Vec::new();
    for directory in [".vscode/extensions", ".vscode-insiders/extensions"] {
        for entry in fs::read_dir(home.join(directory))
            .into_iter()
            .flatten()
            .flatten()
        {
            let name = entry.file_name().to_string_lossy().into_owned();
            if !name.starts_with("openai.chatgpt-") {
                continue;
            }
            let platform = match (std::env::consts::OS, std::env::consts::ARCH) {
                ("macos", "aarch64") => "macos-aarch64",
                ("macos", "x86_64") => "macos-x86_64",
                ("linux", "aarch64") => "linux-aarch64",
                ("linux", "x86_64") => "linux-x86_64",
                _ => continue,
            };
            let path = entry.path().join("bin").join(platform).join("codex");
            if path.is_file() {
                let version = name
                    .trim_start_matches("openai.chatgpt-")
                    .split(['.', '-'])
                    .filter_map(|part| part.parse::<u64>().ok())
                    .collect::<Vec<_>>();
                candidates.push((version, path));
            }
        }
    }
    candidates.sort_by(|a, b| b.0.cmp(&a.0));
    candidates
        .into_iter()
        .next()
        .map(|v| v.1)
        .context("Codex VS Code CLI not found. Reinstall the Codex extension or specify --codex.")
}

fn server_args(args: &[OsString]) -> Option<Vec<OsString>> {
    let index = args.iter().position(|a| a == "app-server")?;
    // Only replace the ordinary local stdio server. CLI tools, custom transports
    // and future unknown invocations continue to run the original executable.
    let mut i = 0;
    while i < index {
        if !matches!(
            args[i].to_str(),
            Some("-c" | "--config" | "--enable" | "--disable")
        ) || i + 1 >= index
        {
            return None;
        }
        i += 2;
    }
    if args[index + 1..]
        .iter()
        .any(|a| !matches!(a.to_str(), Some("--analytics-default-enabled" | "--stdio")))
    {
        return None;
    }
    Some(args.iter().filter(|a| *a != "--stdio").cloned().collect())
}

fn secure_directory(path: &Path) -> Result<()> {
    if !path.exists() {
        fs::create_dir_all(path)?;
        fs::set_permissions(path, fs::Permissions::from_mode(0o700))?;
    }
    let meta = fs::symlink_metadata(path)?;
    ensure!(
        meta.is_dir() && meta.uid() == unsafe { libc::geteuid() } && meta.mode() & 0o077 == 0,
        "Untrusted Codex bridge directory"
    );
    Ok(())
}
fn connect(path: &Path) -> Result<WebSocket<UnixStream>> {
    let entry = fs::symlink_metadata(path)?;
    ensure!(
        entry.uid() == unsafe { libc::geteuid() },
        "Untrusted Codex bridge socket entry"
    );
    // Codex publishes even explicit Unix listeners as same-user aliases to
    // hashed short socket paths. Validate both the entry and resolved endpoint.
    let resolved = fs::canonicalize(path)?;
    let meta = fs::symlink_metadata(&resolved)?;
    ensure!(
        meta.file_type().is_socket()
            && meta.uid() == unsafe { libc::geteuid() }
            && meta.mode() & 0o077 == 0,
        "Untrusted Codex bridge socket"
    );
    let socket = UnixStream::connect(&resolved)?;
    socket.set_read_timeout(Some(Duration::from_secs(5)))?;
    socket.set_write_timeout(Some(Duration::from_secs(5)))?;
    let config = WebSocketConfig::default()
        .read_buffer_size(65536)
        .write_buffer_size(0)
        .max_write_buffer_size(MAX_FRAME + 1024)
        .max_frame_size(Some(MAX_FRAME))
        .max_message_size(Some(MAX_FRAME));
    let (ws, _) = client_with_config("ws://localhost/", socket, Some(config))?;
    ws.get_ref()
        .set_read_timeout(Some(Duration::from_millis(50)))?;
    Ok(ws)
}

fn start_server(
    executable: &Path,
    args: &[OsString],
    path: &Path,
) -> Result<WebSocket<UnixStream>> {
    let directory = path.parent().context("Missing Codex bridge directory")?;
    secure_directory(directory)?;
    let lock = OpenOptions::new()
        .read(true)
        .write(true)
        .create(true)
        .truncate(false)
        .mode(0o600)
        .custom_flags(libc::O_NOFOLLOW)
        .open(directory.join("startup.lock"))?;
    let deadline = Instant::now() + WAIT;
    loop {
        if unsafe { libc::flock(lock.as_raw_fd(), libc::LOCK_EX | libc::LOCK_NB) } == 0 {
            break;
        }
        let error = io::Error::last_os_error();
        ensure!(
            error.kind() == io::ErrorKind::WouldBlock,
            "Could not lock Codex bridge startup: {error}"
        );
        ensure!(Instant::now() < deadline, "Codex bridge startup is busy");
        thread::sleep(Duration::from_millis(50));
    }
    // Never replace an active listener. Validate a stale entry before removal.
    match fs::symlink_metadata(path) {
        Ok(meta) => {
            ensure!(
                (meta.file_type().is_socket() || meta.file_type().is_symlink())
                    && meta.uid() == unsafe { libc::geteuid() },
                "Untrusted Codex bridge endpoint"
            );
            match UnixStream::connect(path) {
                Ok(socket) => {
                    drop(socket);
                    return connect(path);
                }
                Err(e)
                    if matches!(
                        e.kind(),
                        io::ErrorKind::ConnectionRefused | io::ErrorKind::NotFound
                    ) =>
                {
                    fs::remove_file(path)?
                }
                Err(e) => return Err(e.into()),
            }
        }
        Err(e) if e.kind() == io::ErrorKind::NotFound => {}
        Err(e) => return Err(e.into()),
    }
    let mut child = Command::new(executable)
        .args(args)
        .args([
            OsString::from("--listen"),
            OsString::from(format!(
                "unix://{}",
                path.to_str().context("Non-UTF8 socket path")?
            )),
        ])
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .process_group(0)
        .spawn()
        .context("Start shared Codex app-server")?;
    loop {
        if let Some(status) = child.try_wait()? {
            bail!("Shared Codex app-server exited during startup: {status}");
        }
        if fs::symlink_metadata(path).is_ok() {
            fs::set_permissions(path, fs::Permissions::from_mode(0o600))?;
            match connect(path) {
                Ok(ws) => return Ok(ws),
                Err(e) if Instant::now() >= deadline => {
                    let _ = child.kill();
                    let _ = child.wait();
                    return Err(e);
                }
                Err(_) => {}
            }
        }
        if Instant::now() >= deadline {
            let _ = child.kill();
            let _ = child.wait();
            bail!("Shared Codex app-server startup timed out");
        }
        thread::sleep(Duration::from_millis(50));
    }
}

fn relay(
    mut ws: WebSocket<UnixStream>,
    input: impl BufRead + Send + 'static,
    mut output: impl Write,
) -> Result<()> {
    let (tx, rx) = mpsc::sync_channel::<std::result::Result<Option<String>, String>>(8);
    thread::spawn(move || {
        let mut input = input;
        loop {
            let mut line = Vec::new();
            let read = (&mut input)
                .take((MAX_INPUT + 1) as u64)
                .read_until(b'\n', &mut line);
            let value = match read {
                Ok(0) => Ok(None),
                Ok(_) if line.len() > MAX_INPUT => Err("Codex bridge input is too large".into()),
                Ok(_) => String::from_utf8(line)
                    .map(|s| Some(s.trim_end_matches(['\r', '\n']).to_owned()))
                    .map_err(|_| "Invalid UTF-8 on Codex stdio".into()),
                Err(e) => Err(format!("Read Codex stdio: {e}")),
            };
            let done = !matches!(&value, Ok(Some(_)));
            if tx.send(value).is_err() || done {
                break;
            }
        }
    });
    loop {
        // Bound each direction so a burst of client requests cannot starve
        // server replies and deadlock the two socket buffers.
        for _ in 0..32 {
            match rx.try_recv() {
                Ok(Ok(Some(line))) if !line.is_empty() => ws.send(Message::Text(line.into()))?,
                Ok(Ok(Some(_))) => {}
                Ok(Ok(None)) | Err(mpsc::TryRecvError::Disconnected) => {
                    let _ = ws.close(None);
                    return Ok(());
                }
                Ok(Err(error)) => bail!("{error}"),
                Err(mpsc::TryRecvError::Empty) => break,
            }
        }
        match ws.read() {
            Ok(Message::Text(text)) => {
                output.write_all(text.as_bytes())?;
                output.write_all(b"\n")?;
                output.flush()?;
            }
            Ok(Message::Close(_)) => return Ok(()),
            Ok(Message::Binary(_)) => bail!("Unexpected binary Codex message"),
            Ok(_) => ws.flush()?,
            Err(tungstenite::Error::Io(e))
                if matches!(
                    e.kind(),
                    io::ErrorKind::WouldBlock | io::ErrorKind::TimedOut
                ) => {}
            Err(e) => return Err(e.into()),
        }
    }
}

pub fn run(executable: Option<PathBuf>, args: Vec<OsString>) -> Result<()> {
    let executable = match executable {
        Some(path) => path,
        None => find_codex(&crate::app::core::home())?,
    };
    ensure!(
        executable.canonicalize()? != std::env::current_exe()?.canonicalize()?,
        "Codex bridge cannot call itself"
    );
    if let Some(server) = server_args(&args) {
        let ws = start_server(&executable, &server, &socket_path())?;
        relay(ws, io::BufReader::new(io::stdin()), io::stdout().lock())
    } else {
        Err(Command::new(executable).args(args).exec().into())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn bridge_replaces_only_the_normal_vscode_stdio_invocation() {
        let args = |s: &str| s.split_whitespace().map(OsString::from).collect::<Vec<_>>();
        assert!(server_args(&args("-c features.code_mode_host=true -c features.windows_sandbox_service=true app-server --analytics-default-enabled")).is_some());
        for s in [
            "--version",
            "features list",
            "app-server generate-ts --out /tmp/types",
            "app-server proxy",
            "app-server --listen ws://127.0.0.1:4000",
            "--unknown value app-server",
            "app-server future-command",
        ] {
            assert!(server_args(&args(s)).is_none(), "{s}");
        }
        assert!(
            !server_args(&args("app-server --stdio"))
                .unwrap()
                .contains(&OsString::from("--stdio"))
        );
    }
    #[test]
    fn refuses_unrelated_files_instead_of_replacing_them() {
        let root = tempfile::tempdir().unwrap();
        fs::set_permissions(root.path(), fs::Permissions::from_mode(0o700)).unwrap();
        let path = root.path().join("server.sock");
        fs::write(&path, b"unrelated").unwrap();
        assert!(start_server(Path::new("/not/a/codex"), &["app-server".into()], &path).is_err());
        assert_eq!(fs::read(path).unwrap(), b"unrelated");
    }
    #[test]
    fn relay_preserves_json_ids_payloads_and_separates_protocol_from_logs() {
        let root = tempfile::tempdir().unwrap();
        let path = root.path().join("server.sock");
        let listener = std::os::unix::net::UnixListener::bind(&path).unwrap();
        fs::set_permissions(&path, fs::Permissions::from_mode(0o600)).unwrap();
        let input =
            "{\"id\":\"request-42\",\"method\":\"initialize\",\"params\":{\"text\":\"café\"}}";
        let response = "{\"id\":\"request-42\",\"result\":{\"ok\":true}}";
        let server = thread::spawn(move || {
            let (socket, _) = listener.accept().unwrap();
            let mut ws = tungstenite::accept(socket).unwrap();
            assert_eq!(ws.read().unwrap().into_text().unwrap(), input);
            ws.send(Message::Text(response.into())).unwrap();
            ws.close(None).unwrap();
        });
        let alias = root.path().join("alias.sock");
        std::os::unix::fs::symlink(&path, &alias).unwrap();
        let ws = connect(&alias).unwrap();
        let (mut writer, reader) = UnixStream::pair().unwrap();
        let proxy = thread::spawn(move || {
            let mut output = Vec::new();
            relay(ws, io::BufReader::new(reader), &mut output).unwrap();
            output
        });
        writer.write_all(format!("{input}\n").as_bytes()).unwrap();
        let output = proxy.join().unwrap();
        drop(writer);
        server.join().unwrap();
        assert_eq!(String::from_utf8(output).unwrap(), format!("{response}\n"));
    }
}
