//! Route terminal sessions to their existing host, never to an editor.
use crate::{agents::sessions::Session, app::process::output_with_timeout};
use std::{
    collections::{HashMap, HashSet},
    path::{Path, PathBuf},
    process::Command,
    time::Duration,
};

const SCHEME: &str = "agent-monitor-terminal";

pub fn target(session: &Session) -> String {
    let mut url = url::Url::parse("agent-monitor-terminal://session").unwrap();
    url.query_pairs_mut()
        .append_pair("agent", session.agent)
        .append_pair("id", &session.id)
        .append_pair("cwd", &session.cwd.to_string_lossy());
    url.to_string()
}

/// Explicit inventory action, distinct from focusing an already-live client.
pub fn launch_target(cwd: &Path, resume: Option<&str>) -> String {
    let mut url = url::Url::parse("agent-monitor-terminal://launch").unwrap();
    url.query_pairs_mut()
        .append_pair("agent", "codex")
        .append_pair("cwd", &cwd.to_string_lossy());
    if let Some(id) = resume {
        url.query_pairs_mut().append_pair("id", id);
    }
    url.to_string()
}

#[derive(Debug, PartialEq, Eq)]
struct Launch {
    cwd: PathBuf,
    resume: Option<String>,
}
fn launch_request(value: &str) -> Option<Launch> {
    let url = url::Url::parse(value).ok()?;
    if url.scheme() != SCHEME || url.host_str() != Some("launch") {
        return None;
    }
    let fields: HashMap<_, _> = url
        .query_pairs()
        .map(|(key, value)| (key.into_owned(), value.into_owned()))
        .collect();
    if fields.get("agent")?.as_str() != "codex" {
        return None;
    }
    let cwd = PathBuf::from(fields.get("cwd")?);
    if !cwd.is_absolute() {
        return None;
    }
    let resume = fields.get("id").cloned();
    if resume.as_ref().is_some_and(|id| id.trim().is_empty()) {
        return None;
    }
    Some(Launch { cwd, resume })
}
fn shell_quote(value: &str) -> String {
    format!("'{}'", value.replace('\'', "'\"'\"'"))
}
fn launch_command(launch: &Launch) -> String {
    let start = match &launch.resume {
        Some(id) => format!("codex resume -- {}", shell_quote(id)),
        None => "codex".into(),
    };
    format!(
        "cd -- {} && {start}",
        shell_quote(&launch.cwd.to_string_lossy())
    )
}
fn launch(launch: Launch) -> anyhow::Result<()> {
    anyhow::ensure!(
        launch.cwd.is_dir(),
        "Restore the missing worktree folder before opening Terminal"
    );
    let command = launch_command(&launch);
    let (status, _, error) = output_with_timeout(
        Command::new("/usr/bin/osascript").args(["-e", LAUNCH_SCRIPT, "--", &command]),
        Duration::from_secs(30),
    )?;
    anyhow::ensure!(
        status == Some(0),
        "Could not start Codex in Terminal: {}",
        error.trim()
    );
    Ok(())
}
const LAUNCH_SCRIPT: &str = r#"on run argv
    set startCommand to item 1 of argv
    tell application id "com.apple.Terminal"
        do script startCommand
        activate
    end tell
end run"#;

#[derive(Debug)]
struct Process {
    pid: u32,
    parent: u32,
    tty: String,
    command: String,
    args: String,
}

fn process_lines(text: &str) -> HashMap<u32, Process> {
    text.lines()
        .filter_map(|line| {
            let mut fields = line.split_whitespace();
            let pid = fields.next()?.parse().ok()?;
            let parent = fields.next()?.parse().ok()?;
            let tty = fields.next()?.to_owned();
            let command = fields.collect::<Vec<_>>().join(" ");
            Some((
                pid,
                Process {
                    pid,
                    parent,
                    tty,
                    command,
                    args: String::new(),
                },
            ))
        })
        .collect()
}

fn choose<'a>(
    processes: &'a HashMap<u32, Process>,
    agent: &str,
    id: &str,
    directories: &HashMap<u32, PathBuf>,
    cwd: &Path,
) -> Option<&'a Process> {
    let candidates: Vec<_> = processes
        .values()
        .filter(|p| {
            p.tty != "??"
                && directories.contains_key(&p.pid)
                && crate::agents::tracking::is_agent_process(agent, &p.command)
        })
        .collect();
    let exact: Vec<_> = candidates
        .iter()
        .copied()
        .filter(|p| p.args.split_whitespace().any(|arg| arg == id))
        .collect();
    if exact.len() == 1 {
        return Some(exact[0]);
    }
    let matches: Vec<_> = candidates
        .into_iter()
        .filter(|p| {
            // A resumed client already bound to a different thread must never
            // be selected just because it shares this project's directory.
            !p.args.split_whitespace().any(|arg| {
                arg.len() == 36
                    && arg.bytes().filter(|byte| *byte == b'-').count() == 4
                    && arg != id
            }) && !cwd.as_os_str().is_empty()
                && directories
                    .get(&p.pid)
                    .is_some_and(|directory| directory == cwd)
        })
        .collect();
    (matches.len() == 1).then(|| matches[0])
}

fn host(processes: &HashMap<u32, Process>, mut pid: u32) -> Option<PathBuf> {
    for _ in 0..32 {
        let process = processes.get(&pid)?;
        if let Some(end) = process.command.find(".app/") {
            return Some(PathBuf::from(&process.command[..end + 4]));
        }
        if process.parent == pid {
            return None;
        }
        pid = process.parent;
    }
    None
}

fn directories(text: &str) -> HashMap<u32, PathBuf> {
    let mut result = HashMap::new();
    let mut pid = None;
    let mut cwd = false;
    for line in text.lines() {
        if let Some(value) = line.strip_prefix('p') {
            pid = value.parse::<u32>().ok();
            cwd = false;
        } else if let Some(fd) = line.strip_prefix('f') {
            cwd = fd == "cwd";
        } else if cwd && let (Some(pid), Some(path)) = (pid, line.strip_prefix('n')) {
            result.insert(pid, PathBuf::from(path));
        }
    }
    result
}

pub fn open(value: &str) -> Option<bool> {
    if let Some(request) = launch_request(value) {
        std::thread::spawn(move || {
            if let Err(error) = launch(request) {
                eprintln!("ai-agent-monitor: {error:#}");
            }
        });
        return Some(true);
    }
    dispatch(value, false)
}

pub fn activate(value: &str) -> Option<bool> {
    dispatch(value, true)
}

fn activation_target(value: &str) -> Option<(String, String, PathBuf)> {
    let url = url::Url::parse(value).ok()?;
    if url.scheme() != SCHEME || url.host_str() != Some("session") {
        return None;
    }
    let query: HashMap<_, _> = url
        .query_pairs()
        .map(|(k, v)| (k.into_owned(), v.into_owned()))
        .collect();
    let agent = query.get("agent")?.clone();
    if !matches!(agent.as_str(), "codex" | "claude") {
        return None;
    }
    Some((
        agent,
        query.get("id")?.clone(),
        PathBuf::from(query.get("cwd")?),
    ))
}
fn dispatch(value: &str, application_only: bool) -> Option<bool> {
    let (agent, id, cwd) = activation_target(value)?;
    std::thread::spawn(move || {
        let _ = focus(&agent, &id, &cwd, application_only);
    });
    Some(true)
}

/// Report the actual terminal host after its application-only activation command.
/// Discovery/Apple Events stay off the menu's main thread.
pub fn activate_observed(value: &str) -> Option<std::sync::mpsc::Receiver<Option<String>>> {
    let (agent, id, cwd) = activation_target(value)?;
    let (tx, rx) = std::sync::mpsc::channel();
    std::thread::spawn(move || {
        let app = focus(&agent, &id, &cwd, true).ok().flatten();
        let _ = tx.send(app.map(|path| path.to_string_lossy().into_owned()));
    });
    Some(rx)
}

fn processes() -> anyhow::Result<HashMap<u32, Process>> {
    let timeout = Duration::from_secs(3);
    let (status, text, _) = output_with_timeout(
        Command::new("/bin/ps").args(["-axo", "pid=,ppid=,tty=,comm="]),
        timeout,
    )?;
    anyhow::ensure!(status == Some(0), "Could not inspect terminal clients");
    let mut processes = process_lines(&text);
    let (status, args, _) = output_with_timeout(
        Command::new("/bin/ps").args(["-axo", "pid=,args="]),
        timeout,
    )?;
    anyhow::ensure!(
        status == Some(0),
        "Could not inspect terminal client identities"
    );
    for line in args.lines() {
        let line = line.trim_start();
        if let Some((pid, args)) = line.split_once(char::is_whitespace)
            && let Ok(pid) = pid.parse::<u32>()
            && let Some(process) = processes.get_mut(&pid)
        {
            process.args = args.trim_start().to_owned();
        }
    }
    Ok(processes)
}

/// Reconcile current foreground clients, including threads originally created in
/// VS Code. A daemon-held rollout alone cannot keep a terminal session visible.
/// One terminal client can account for only one session; live IDE membership is
/// protected from directory-only guesses.
pub(crate) fn retain_live_codex(
    sessions: &mut Vec<Session>,
    files: &str,
    live_ide_ids: &HashSet<String>,
) -> anyhow::Result<()> {
    if !sessions.iter().any(|session| {
        matches!(
            session.client,
            crate::agents::sessions::Client::Terminal | crate::agents::sessions::Client::VSCode
        )
    }) {
        return Ok(());
    }
    let processes = processes()?;
    let directories = directories(files);
    let candidates: Vec<_> = sessions
        .iter()
        .filter(|session| {
            matches!(
                session.client,
                crate::agents::sessions::Client::Terminal | crate::agents::sessions::Client::VSCode
            )
        })
        .map(|session| {
            (
                session.id.clone(),
                crate::agents::codex::initial_directory(&session.id)
                    .unwrap_or_else(|| session.cwd.clone()),
                session.updated_at,
            )
        })
        .collect();
    let live = live_ids(&processes, &directories, &candidates, live_ide_ids);
    for session in sessions.iter_mut() {
        if live.contains(&session.id) {
            session.client = crate::agents::sessions::Client::Terminal;
            session.workspace = None;
        }
    }
    sessions.retain(|session| {
        session.client != crate::agents::sessions::Client::Terminal || live.contains(&session.id)
    });
    Ok(())
}

fn live_ids(
    processes: &HashMap<u32, Process>,
    directories: &HashMap<u32, PathBuf>,
    sessions: &[(String, PathBuf, i64)],
    live_ide_ids: &HashSet<String>,
) -> HashSet<String> {
    let mut clients: Vec<_> = processes
        .values()
        .filter(|process| {
            process.tty != "??"
                && directories.contains_key(&process.pid)
                && Path::new(&process.command)
                    .file_name()
                    .is_some_and(|name| name == "codex")
        })
        .collect();
    clients.sort_by_key(|process| process.pid);
    let mut live = HashSet::new();
    // Explicit resume identities win even when sessions share a directory.
    clients.retain(|process| {
        if let Some((id, _, _)) = sessions
            .iter()
            .find(|(id, _, _)| process.args.split_whitespace().any(|arg| arg == id))
        {
            live.insert(id.clone());
            return false;
        }
        // An explicitly resumed thread outside this snapshot cannot keep a
        // different transcript in the same directory visible.
        !process
            .args
            .split_whitespace()
            .any(|arg| arg.len() == 36 && arg.bytes().filter(|byte| *byte == b'-').count() == 4)
    });
    let mut remaining: Vec<_> = sessions
        .iter()
        .filter(|(id, _, _)| !live.contains(id) && !live_ide_ids.contains(id))
        .collect();
    remaining.sort_by(|a, b| b.2.cmp(&a.2).then_with(|| a.0.cmp(&b.0)));
    for (id, cwd, _) in remaining {
        if !cwd.as_os_str().is_empty()
            && let Some(index) = clients
                .iter()
                .position(|process| directories.get(&process.pid) == Some(cwd))
        {
            clients.remove(index);
            live.insert(id.clone());
        }
    }
    live
}

fn focus(
    agent: &str,
    id: &str,
    cwd: &Path,
    application_only: bool,
) -> anyhow::Result<Option<PathBuf>> {
    let timeout = Duration::from_secs(3);
    let processes = processes()?;
    // lsof limits cwd discovery to the agent's processes and the current user.
    // SAFETY: geteuid has no preconditions; discovery stays scoped to this user.
    let uid = unsafe { libc::geteuid() }.to_string();
    let (_, text, _) = output_with_timeout(
        Command::new("/usr/sbin/lsof").args([
            "-nP", "-a", "-u", &uid, "-c", agent, "-d", "cwd", "-F", "pn",
        ]),
        timeout,
    )?;
    let directories = directories(&text);
    let initial = if agent == "codex" {
        crate::agents::codex::initial_directory(id)
    } else {
        None
    };
    let process = choose(
        &processes,
        agent,
        id,
        &directories,
        initial.as_deref().unwrap_or(cwd),
    );
    let Some(process) = process else {
        let mut apps: Vec<_> = processes
            .values()
            .filter(|process| {
                process.tty != "??"
                    && Path::new(&process.command)
                        .file_name()
                        .is_some_and(|name| name == agent)
            })
            .filter_map(|process| host(&processes, process.pid))
            .collect();
        apps.sort();
        apps.dedup();
        if apps.len() == 1 {
            output_with_timeout(
                Command::new("/usr/bin/open").arg("-a").arg(&apps[0]),
                timeout,
            )?;
            return Ok(Some(apps[0].to_path_buf()));
        }
        return Ok(None);
    };
    let Some(app) = host(&processes, process.pid) else {
        return Ok(None);
    };
    if application_only {
        output_with_timeout(Command::new("/usr/bin/open").arg("-a").arg(&app), timeout)?;
        return Ok(Some(app.to_path_buf()));
    }
    let tty = format!("/dev/{}", process.tty);
    if app.file_name().is_some_and(|name| name == "Terminal.app") {
        output_with_timeout(
            Command::new("/usr/bin/osascript").args(["-e", TERMINAL_SCRIPT, "--", &tty]),
            Duration::from_secs(10),
        )?;
    } else if app.file_name().is_some_and(|name| name == "iTerm.app") {
        output_with_timeout(
            Command::new("/usr/bin/osascript").args(["-e", ITERM_SCRIPT, "--", &tty]),
            Duration::from_secs(10),
        )?;
    } else {
        // Hosts without a tab scripting interface still receive application focus.
        output_with_timeout(Command::new("/usr/bin/open").arg("-a").arg(&app), timeout)?;
    }
    Ok(Some(app.to_path_buf()))
}

const TERMINAL_SCRIPT: &str = r#"on run argv
    set wantedTTY to item 1 of argv
    tell application id "com.apple.Terminal"
        repeat with w in windows
            repeat with t in tabs of w
                if tty of t is wantedTTY then
                    set selected tab of w to t
                    set index of w to 1
                    activate
                    return
                end if
            end repeat
        end repeat
        activate
    end tell
end run"#;
const ITERM_SCRIPT: &str = r#"on run argv
    set wantedTTY to item 1 of argv
    tell application id "com.googlecode.iterm2"
        repeat with w in windows
            repeat with t in tabs of w
                repeat with s in sessions of t
                    if tty of s is wantedTTY then
                        select s
                        select t
                        select w
                        activate
                        return
                    end if
                end repeat
            end repeat
        end repeat
        activate
    end tell
end run"#;

#[cfg(test)]
mod tests {
    #[test]
    fn inventory_launch_is_explicit_and_does_not_route_as_existing_client_focus() {
        let path = std::path::Path::new("/tmp/project with 'quotes'");
        for id in [None, Some("thread-id")] {
            let target = super::launch_target(path, id);
            let request = super::launch_request(&target).unwrap();
            assert_eq!(request.cwd, path);
            assert_eq!(request.resume.as_deref(), id);
            assert!(super::activation_target(&target).is_none());
        }
        for invalid in [
            "agent-monitor-terminal://launch?agent=codex&cwd=relative",
            "agent-monitor-terminal://launch?agent=claude&cwd=/tmp",
            "agent-monitor-terminal://launch?agent=codex&cwd=/tmp&id=",
        ] {
            assert!(super::launch_request(invalid).is_none());
        }
        assert!(
            super::launch_request("agent-monitor-terminal://session?agent=codex&cwd=/tmp&id=live")
                .is_none()
        );
        assert!(
            super::activation_target(
                "agent-monitor-terminal://session?agent=codex&cwd=/tmp&id=live"
            )
            .is_some()
        );
    }
    #[test]
    fn terminal_start_uses_exact_directory_and_resume_identity_without_shell_expansion() {
        let temporary = tempfile::tempdir().unwrap();
        let path = temporary
            .path()
            .join("project 'quoted' $(printf ignored); space");
        std::fs::create_dir(&path).unwrap();
        for id in [None, Some("thread'; printf injected; #")] {
            let launch = super::Launch {
                cwd: path.clone(),
                resume: id.map(str::to_owned),
            };
            // A shell-local fake codex records arguments; no real agent is started.
            let script = format!(
                "codex() {{ printf '%s\\0' \"$PWD\" \"$@\"; }}\n{}",
                super::launch_command(&launch)
            );
            let result = std::process::Command::new("/bin/zsh")
                .args(["-f", "-c", &script])
                .output()
                .unwrap();
            assert!(
                result.status.success(),
                "{}",
                String::from_utf8_lossy(&result.stderr)
            );
            let actual = result
                .stdout
                .split(|byte| *byte == 0)
                .filter(|value| !value.is_empty())
                .map(|value| String::from_utf8_lossy(value).into_owned())
                .collect::<Vec<_>>();
            let mut expected = vec![path.to_string_lossy().into_owned()];
            if let Some(id) = id {
                expected.extend(["resume".into(), "--".into(), id.into()]);
            }
            assert_eq!(actual, expected);
        }
    }

    #[test]
    fn versioned_claude_binary_routes_to_its_terminal() {
        let processes = super::process_lines(
            "10 2 ttys001 /Users/test/.local/share/claude/versions/2.1.3\n2 1 ?? /Applications/iTerm.app/Contents/MacOS/iTerm2",
        );
        let directories =
            std::collections::HashMap::from([(10, std::path::PathBuf::from("/work"))]);
        let process = super::choose(
            &processes,
            "claude",
            "chat",
            &directories,
            std::path::Path::new("/work"),
        )
        .unwrap();
        assert_eq!(process.pid, 10);
        assert_eq!(
            super::host(&processes, process.pid).unwrap(),
            std::path::Path::new("/Applications/iTerm.app")
        );
        assert!(
            super::choose(
                &processes,
                "codex",
                "chat",
                &directories,
                std::path::Path::new("/work")
            )
            .is_none()
        );
    }

    use super::*;
    #[test]
    fn resume_identity_wins_over_directory_and_ambiguous_directories_are_not_guessed() {
        let mut processes = process_lines(
            "10 2 ttys001 codex\n11 3 ttys002 /bin/codex\n12 1 ?? /bin/codex\n2 1 ?? /System/Applications/Utilities/Terminal.app/Contents/MacOS/Terminal\n3 1 ?? /Applications/Warp.app/Contents/MacOS/stable",
        );
        processes.get_mut(&11).unwrap().args = "codex".into();
        processes.get_mut(&10).unwrap().args =
            "codex resume 01a188b1-a902-7540-9b67-94747ca1ccf2".into();
        let dirs = HashMap::from([(10, PathBuf::from("/a")), (11, PathBuf::from("/a"))]);
        assert_eq!(
            choose(
                &processes,
                "codex",
                "01a188b1-a902-7540-9b67-94747ca1ccf2",
                &dirs,
                Path::new("/b")
            )
            .unwrap()
            .tty,
            "ttys001"
        );
        assert_eq!(
            choose(&processes, "codex", "other", &dirs, Path::new("/a"))
                .unwrap()
                .pid,
            11
        );
        processes.get_mut(&10).unwrap().args = "codex".into();
        assert!(choose(&processes, "codex", "other", &dirs, Path::new("/a")).is_none());
        assert!(choose(&processes, "codex", "other", &dirs, Path::new("")).is_none());
        assert_eq!(
            host(&processes, 10).unwrap(),
            Path::new("/System/Applications/Utilities/Terminal.app")
        );
        assert_eq!(
            host(&processes, 11).unwrap(),
            Path::new("/Applications/Warp.app")
        );
    }
    #[test]
    fn daemon_rollouts_do_not_keep_closed_terminal_sessions_alive() {
        let mut processes =
            process_lines("10 2 ttys001 codex\n20 1 ?? /bin/codex\n30 3 ttys002 codex");
        let dirs = HashMap::from([
            (10, PathBuf::from("/project")),
            (20, PathBuf::from("/closed")),
            (30, PathBuf::from("/resumed")),
        ]);
        let resumed = "01a10d25-27a3-73a3-838d-9dfb24104803";
        processes.get_mut(&30).unwrap().args = format!("codex resume {resumed}");
        let sessions = vec![
            ("old".into(), PathBuf::from("/project"), 1),
            ("current".into(), PathBuf::from("/project"), 2),
            ("closed".into(), PathBuf::from("/closed"), 3),
            (resumed.into(), PathBuf::from("/resumed"), 1),
            (
                "closed-in-resumed-directory".into(),
                PathBuf::from("/resumed"),
                9,
            ),
        ];
        assert_eq!(
            live_ids(&processes, &dirs, &sessions, &HashSet::new()),
            HashSet::from(["current".into(), resumed.into()])
        );
        processes.remove(&10);
        assert_eq!(
            live_ids(&processes, &dirs, &sessions, &HashSet::new()),
            HashSet::from([resumed.into()])
        );
        processes.remove(&30);
        assert!(live_ids(&processes, &dirs, &sessions, &HashSet::new()).is_empty());
    }

    #[test]
    fn terminal_resume_can_match_an_editor_origin_without_stealing_live_ide_membership() {
        let processes = process_lines("10 2 ttys001 codex\n20 1 ?? /bin/codex");
        let dirs = HashMap::from([
            (10, PathBuf::from("/project")),
            (20, PathBuf::from("/closed")),
        ]);
        let sessions = vec![
            ("editor-still-open".into(), PathBuf::from("/project"), 9),
            ("resumed-from-editor".into(), PathBuf::from("/project"), 2),
            ("closed-editor".into(), PathBuf::from("/closed"), 3),
        ];
        assert_eq!(
            live_ids(
                &processes,
                &dirs,
                &sessions,
                &HashSet::from(["editor-still-open".into()])
            ),
            HashSet::from(["resumed-from-editor".into()])
        );
        assert!(
            live_ids(
                &processes,
                &dirs,
                &sessions,
                &sessions.iter().map(|s| s.0.clone()).collect()
            )
            .is_empty()
        );
    }

    #[test]
    fn explicit_terminal_resume_identity_overrides_origin_and_directory() {
        let id = "01a188b1-a902-7540-9b67-94747ca1ccf2";
        let mut processes = process_lines("10 2 ttys001 codex");
        processes.get_mut(&10).unwrap().args = format!("codex resume {id}");
        let dirs = HashMap::from([(10, PathBuf::from("/different"))]);
        let sessions = vec![(id.into(), PathBuf::from("/original"), 1)];
        assert_eq!(
            live_ids(&processes, &dirs, &sessions, &HashSet::from([id.into()])),
            HashSet::from([id.into()])
        );
    }

    #[test]
    fn cwd_records_are_bound_to_their_process() {
        assert_eq!(
            directories(
                "p10\nfcwd\nn/work/one\nf5\nau\nn/not/the/directory\np20\nfcwd\nn/work/two with spaces\n"
            ),
            HashMap::from([
                (10, PathBuf::from("/work/one")),
                (20, PathBuf::from("/work/two with spaces"))
            ])
        );
    }
}
