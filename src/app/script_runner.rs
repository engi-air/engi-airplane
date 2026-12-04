//! Monitor-owned interactive script processes. Frontends exchange bounded PTY deltas.
use serde::{Deserialize, Serialize};
use std::{
    collections::HashMap,
    io::{Read, Write},
    path::{Component, Path, PathBuf},
    sync::{Arc, Mutex, mpsc},
    time::Duration,
};

#[derive(Debug, Deserialize)]
#[serde(tag = "action", rename_all = "snake_case", deny_unknown_fields)]
pub enum Request {
    List,
    Start {
        session: String,
        path: String,
        #[serde(default)]
        args: Vec<String>,
    },
    Poll {
        session: String,
        #[serde(default)]
        cursors: HashMap<String, u64>,
    },
    Input {
        session: String,
        run: String,
        data: String,
    },
    InputBytes {
        session: String,
        run: String,
        data: Vec<u8>,
    },
    Resize {
        session: String,
        run: String,
        columns: u16,
        rows: u16,
    },
    Remove {
        session: String,
        run: String,
    },
    Stop {
        session: String,
        run: String,
    },
}
impl Request {
    pub fn session(&self) -> &str {
        match self {
            Self::List => "",
            Self::Start { session, .. }
            | Self::Poll { session, .. }
            | Self::Input { session, .. }
            | Self::InputBytes { session, .. }
            | Self::Resize { session, .. }
            | Self::Remove { session, .. }
            | Self::Stop { session, .. } => session,
        }
    }
}
#[derive(Debug, Serialize)]
pub struct Snapshot {
    pub session: String,
    pub id: String,
    pub path: String,
    pub phase: &'static str,
    pub output: String,
    pub cursor: u64,
    pub reset: bool,
    pub code: Option<i32>,
    pub error: Option<String>,
}
#[derive(Debug, Serialize)]
pub struct Reply {
    pub runs: Vec<Snapshot>,
}
#[derive(Default)]
struct Output {
    text: String,
    base: u64,
    finished: bool,
    code: Option<i32>,
    error: Option<String>,
}
impl Output {
    fn append(&mut self, text: &str) {
        const LIMIT: usize = 128 * 1024;
        self.text.push_str(text);
        if self.text.len() > LIMIT {
            let mut drop = self.text.len() - LIMIT;
            while !self.text.is_char_boundary(drop) {
                drop += 1;
            }
            self.text.drain(..drop);
            self.base += drop as u64;
        }
    }
}
enum Control {
    Input(Vec<u8>),
    Resize { columns: u16, rows: u16 },
    Stop,
}
struct Run {
    id: String,
    owner: String,
    session: String,
    path: String,
    output: Arc<Mutex<Output>>,
    control: mpsc::SyncSender<Control>,
    worker: Option<std::thread::JoinHandle<()>>,
}
impl Run {
    fn summary(&self) -> Snapshot {
        let output = self.output.lock().unwrap();
        Snapshot {
            session: self.session.clone(),
            id: self.id.clone(),
            path: self.path.clone(),
            phase: if output.finished { "exited" } else { "running" },
            output: String::new(),
            cursor: output.base + output.text.len() as u64,
            reset: false,
            code: output.code,
            error: output.error.clone(),
        }
    }
    fn snapshot(&self, cursor: Option<u64>) -> Snapshot {
        let output = self.output.lock().unwrap();
        let offset = cursor
            .and_then(|cursor| cursor.checked_sub(output.base))
            .and_then(|offset| usize::try_from(offset).ok())
            .filter(|offset| *offset <= output.text.len() && output.text.is_char_boundary(*offset));
        Snapshot {
            session: self.session.clone(),
            id: self.id.clone(),
            path: self.path.clone(),
            phase: if output.finished { "exited" } else { "running" },
            output: output.text[offset.unwrap_or(0)..].to_owned(),
            cursor: output.base + output.text.len() as u64,
            reset: offset.is_none(),
            code: output.code,
            error: output.error.clone(),
        }
    }
}
impl Drop for Run {
    fn drop(&mut self) {
        let _ = self.control.try_send(Control::Stop);
        if let Some(worker) = self.worker.take() {
            let _ = worker.join();
        }
    }
}
#[derive(Default)]
pub struct Runner {
    runs: Vec<Run>,
    next: u64,
}
impl Runner {
    pub fn request(
        &mut self,
        owner: &str,
        request: Request,
        directory: Option<&Path>,
    ) -> Result<Reply, String> {
        if request.session().len() > 8192 {
            return Err("Invalid session".into());
        }
        match request {
            Request::List => Ok(Reply {
                runs: self
                    .runs
                    .iter()
                    .filter(|run| run.owner == owner)
                    .map(Run::summary)
                    .collect(),
            }),
            Request::Start {
                session,
                path,
                args,
            } => {
                if args.len() > 128
                    || args.iter().map(String::len).sum::<usize>() > 32768
                    || args.iter().any(|arg| arg.contains('\0'))
                {
                    return Err("Invalid script arguments".into());
                }
                let directory = directory.ok_or("Session directory is unavailable")?;
                let script = launcher(directory, &path)?;
                if matches!(&script, Launcher::Make { .. }) && !args.is_empty() {
                    return Err("Make targets do not accept script arguments".into());
                }
                if self
                    .runs
                    .iter()
                    .filter(|run| !run.output.lock().unwrap().finished)
                    .count()
                    >= 8
                {
                    return Err("Eight scripts are already running. Stop one first.".into());
                }
                if self.runs.len() >= 32 {
                    if let Some(index) = self
                        .runs
                        .iter()
                        .position(|run| run.output.lock().unwrap().finished)
                    {
                        self.runs.remove(index);
                    }
                }
                self.next += 1;
                let id = format!(
                    "script-{}-{}",
                    std::time::SystemTime::now()
                        .duration_since(std::time::UNIX_EPOCH)
                        .unwrap_or_default()
                        .as_millis(),
                    self.next
                );
                let output = Arc::new(Mutex::new(Output::default()));
                let (control, receiver) = mpsc::sync_channel(64);
                let worker_output = output.clone();
                let cwd = directory.to_owned();
                let worker = std::thread::Builder::new()
                    .name("script-terminal".into())
                    .spawn(move || {
                        if let Err(error) = terminal(&cwd, &script, &args, receiver, &worker_output)
                        {
                            let mut output = worker_output.lock().unwrap();
                            output.error = Some(error.to_string());
                            output.finished = true;
                        }
                    })
                    .map_err(|error| error.to_string())?;
                self.runs.push(Run {
                    id,
                    owner: owner.to_owned(),
                    session,
                    path,
                    output,
                    control,
                    worker: Some(worker),
                });
                Ok(Reply {
                    runs: vec![self.runs.last().unwrap().snapshot(None)],
                })
            }
            Request::Poll { session, cursors } => {
                if cursors.len() > 32 {
                    return Err("Invalid terminal cursors".into());
                }
                Ok(Reply {
                    runs: self
                        .runs
                        .iter()
                        .filter(|run| run.owner == owner && run.session == session)
                        .map(|run| run.snapshot(cursors.get(&run.id).copied()))
                        .collect(),
                })
            }
            Request::Input { session, run, data } => {
                if data.len() > 8192 {
                    return Err("Terminal input is too large".into());
                }
                self.control(owner, &session, &run, Control::Input(data.into_bytes()))?;
                Ok(Reply { runs: vec![] })
            }
            Request::InputBytes { session, run, data } => {
                if data.len() > 8192 {
                    return Err("Terminal input is too large".into());
                }
                self.control(owner, &session, &run, Control::Input(data))?;
                Ok(Reply { runs: vec![] })
            }
            Request::Resize {
                session,
                run,
                columns,
                rows,
            } => {
                if !(2..=500).contains(&columns) || !(2..=200).contains(&rows) {
                    return Err("Invalid terminal size".into());
                }
                self.control(owner, &session, &run, Control::Resize { columns, rows })?;
                Ok(Reply { runs: vec![] })
            }
            Request::Remove { session, run } => {
                let index = self
                    .runs
                    .iter()
                    .position(|entry| {
                        entry.owner == owner && entry.session == session && entry.id == run
                    })
                    .ok_or("Script process is unavailable")?;
                if !self.runs[index].output.lock().unwrap().finished {
                    return Err("Stop the script before removing its terminal".into());
                }
                self.runs.remove(index);
                Ok(Reply { runs: vec![] })
            }
            Request::Stop { session, run } => {
                self.control(owner, &session, &run, Control::Stop)?;
                Ok(Reply { runs: vec![] })
            }
        }
    }
    fn control(
        &self,
        owner: &str,
        session: &str,
        id: &str,
        control: Control,
    ) -> Result<(), String> {
        let run = self
            .runs
            .iter()
            .find(|run| run.id == id && run.owner == owner && run.session == session)
            .ok_or("Script process is unavailable")?;
        run.control
            .try_send(control)
            .map_err(|_| "Script stopped or its input queue is full".into())
    }
}
impl Drop for Runner {
    fn drop(&mut self) {
        for run in &self.runs {
            let _ = run.control.try_send(Control::Stop);
        }
    }
}
enum Launcher {
    Script(PathBuf),
    Make { file: String, target: String },
}
fn launcher(directory: &Path, path: &str) -> Result<Launcher, String> {
    if let Some(make) = path.strip_prefix("make:") {
        let (file, target) = make.split_once(':').ok_or("Invalid Make target")?;
        let available = crate::app::make_launchers::read(directory)?;
        if !available.iter().any(|makefile| {
            makefile.name == file && makefile.targets.iter().any(|item| item.name == target)
        }) {
            return Err("Make target is unavailable".into());
        }
        return Ok(Launcher::Make {
            file: file.into(),
            target: target.into(),
        });
    }
    script_path(directory, path).map(Launcher::Script)
}

fn script_path(directory: &Path, relative: &str) -> Result<PathBuf, String> {
    let path = Path::new(relative);
    if relative.is_empty()
        || relative.len() > 8192
        || path
            .components()
            .any(|part| !matches!(part, Component::Normal(_)))
        || !matches!(
            path.extension().and_then(|part| part.to_str()),
            Some("sh" | "py")
        )
    {
        return Err("Invalid script path".into());
    }
    let root = directory
        .join("scripts")
        .canonicalize()
        .map_err(|error| error.to_string())?;
    let script = root
        .join(path)
        .canonicalize()
        .map_err(|error| error.to_string())?;
    if !script.starts_with(&root) || !script.is_file() {
        return Err("Script is outside the scripts directory".into());
    }
    Ok(script)
}

#[cfg(unix)]
struct ProcessGroup(std::process::Child);
#[cfg(unix)]
impl Drop for ProcessGroup {
    fn drop(&mut self) {
        unsafe {
            libc::kill(-(self.0.id() as i32), libc::SIGKILL);
        }
        let _ = self.0.kill();
        let _ = self.0.wait();
    }
}

#[cfg(unix)]
fn terminal(
    directory: &Path,
    script: &Launcher,
    args: &[String],
    control: mpsc::Receiver<Control>,
    output: &Arc<Mutex<Output>>,
) -> std::io::Result<()> {
    use std::{
        fs::File,
        os::{
            fd::{AsRawFd, FromRawFd},
            unix::process::CommandExt,
        },
        process::{Command, Stdio},
    };
    let mut master = -1;
    let mut slave = -1;
    let mut size = libc::winsize {
        ws_row: 12,
        ws_col: 80,
        ws_xpixel: 0,
        ws_ypixel: 0,
    };
    if unsafe {
        libc::openpty(
            &mut master,
            &mut slave,
            std::ptr::null_mut(),
            std::ptr::null_mut(),
            &mut size,
        )
    } != 0
    {
        return Err(std::io::Error::last_os_error());
    }
    let mut master = unsafe { File::from_raw_fd(master) };
    let slave = unsafe { File::from_raw_fd(slave) };
    // Canonical erase must remove an entire UTF-8 character, not its final byte.
    let mut settings = unsafe { std::mem::zeroed::<libc::termios>() };
    if unsafe { libc::tcgetattr(slave.as_raw_fd(), &mut settings) } < 0 {
        return Err(std::io::Error::last_os_error());
    }
    settings.c_iflag |= libc::IUTF8;
    if unsafe { libc::tcsetattr(slave.as_raw_fd(), libc::TCSANOW, &settings) } < 0 {
        return Err(std::io::Error::last_os_error());
    }

    let descriptor = master.as_raw_fd();
    if unsafe { libc::fcntl(descriptor, libc::F_SETFD, libc::FD_CLOEXEC) } < 0 {
        return Err(std::io::Error::last_os_error());
    }
    let flags = unsafe { libc::fcntl(descriptor, libc::F_GETFL) };
    if flags < 0 || unsafe { libc::fcntl(descriptor, libc::F_SETFL, flags | libc::O_NONBLOCK) } < 0
    {
        return Err(std::io::Error::last_os_error());
    }
    let mut command = match script {
        Launcher::Script(path) => {
            let python = path.extension().is_some_and(|extension| extension == "py");
            let mut command = Command::new(if python { "python3" } else { "/bin/bash" });
            if python {
                command.arg("-u");
            }
            command.arg(path).args(args);
            command
        }
        Launcher::Make { file, target } => {
            let mut command = Command::new("make");
            command.args(["-f", file, "--", target]);
            command
        }
    };
    command
        .current_dir(directory)
        .env("TERM", "xterm-256color")
        .stdin(Stdio::from(slave.try_clone()?))
        .stdout(Stdio::from(slave.try_clone()?))
        .stderr(Stdio::from(slave));
    unsafe {
        command.pre_exec(|| {
            if libc::setsid() < 0 || libc::ioctl(0, libc::TIOCSCTTY as _, 0) < 0 {
                return Err(std::io::Error::last_os_error());
            }
            Ok(())
        });
    }
    let mut child = ProcessGroup(command.spawn()?);
    // Command retains its Stdio handles; close the parent's slave copies now.
    drop(command);
    let mut pending = Vec::new();
    let mut input = Vec::new();
    let mut stopped = None;
    let mut buffer = [0; 8192];
    loop {
        loop {
            match control.try_recv() {
                Ok(Control::Input(bytes)) => {
                    if input.len() + bytes.len() <= 64 * 1024 {
                        input.extend(bytes);
                    } else {
                        output.lock().unwrap().error = Some("Terminal input buffer is full".into());
                    }
                }
                Ok(Control::Resize { columns, rows }) => {
                    let size = libc::winsize {
                        ws_row: rows,
                        ws_col: columns,
                        ws_xpixel: 0,
                        ws_ypixel: 0,
                    };
                    if unsafe { libc::ioctl(descriptor, libc::TIOCSWINSZ as _, &size) } < 0 {
                        output.lock().unwrap().error =
                            Some(std::io::Error::last_os_error().to_string());
                    }
                }
                Ok(Control::Stop) | Err(mpsc::TryRecvError::Disconnected) => {
                    if stopped.is_none() {
                        unsafe {
                            libc::kill(-(child.0.id() as i32), libc::SIGTERM);
                        }
                        stopped = Some(std::time::Instant::now());
                    }
                    break;
                }
                Err(mpsc::TryRecvError::Empty) => break,
            }
        }
        if !input.is_empty() {
            match master.write(&input) {
                Ok(count) => {
                    input.drain(..count);
                }
                Err(error) if error.kind() == std::io::ErrorKind::WouldBlock => {}
                Err(_) => input.clear(),
            }
        }
        // Bound each pass so a noisy child cannot starve stop/input handling.
        for _ in 0..32 {
            match master.read(&mut buffer) {
                Ok(0) => break,
                Ok(count) => {
                    pending.extend_from_slice(&buffer[..count]);
                    decode_output(&mut pending, output);
                }
                Err(error) if error.kind() == std::io::ErrorKind::Interrupted => continue,
                Err(_) => break,
            }
        }
        if let Some(status) = child.0.try_wait()? {
            // The final bytes may arrive immediately after the first read pass.
            for _ in 0..32 {
                match master.read(&mut buffer) {
                    Ok(0) | Err(_) => break,
                    Ok(count) => pending.extend_from_slice(&buffer[..count]),
                }
            }
            decode_output(&mut pending, output);
            let mut output = output.lock().unwrap();
            if !pending.is_empty() {
                output.append(&String::from_utf8_lossy(&pending));
            }
            output.finished = true;
            output.code = status.code();
            // Stop descendants that inherited the terminal after the script exited.
            unsafe {
                libc::kill(-(child.0.id() as i32), libc::SIGHUP);
            }
            return Ok(());
        }
        if stopped.is_some_and(|at| at.elapsed() >= Duration::from_secs(1)) {
            unsafe {
                libc::kill(-(child.0.id() as i32), libc::SIGKILL);
            }
        }
        std::thread::sleep(Duration::from_millis(20));
    }
}
fn decode_output(pending: &mut Vec<u8>, output: &Arc<Mutex<Output>>) {
    loop {
        match std::str::from_utf8(pending) {
            Ok(text) => {
                output.lock().unwrap().append(text);
                pending.clear();
                return;
            }
            Err(error) => {
                let prefix = error.valid_up_to();
                if prefix > 0 {
                    let text = std::str::from_utf8(&pending[..prefix]).unwrap();
                    output.lock().unwrap().append(text);
                    pending.drain(..prefix);
                }
                if let Some(length) = error.error_len() {
                    output.lock().unwrap().append("�");
                    pending.drain(..length);
                } else {
                    return;
                }
            }
        }
    }
}
#[cfg(not(unix))]
fn terminal(
    _: &Path,
    _: &Launcher,
    _: &[String],
    _: mpsc::Receiver<Control>,
    _: &Arc<Mutex<Output>>,
) -> std::io::Result<()> {
    Err(std::io::Error::other(
        "Interactive scripts require a Unix terminal",
    ))
}

#[cfg(all(test, unix))]
mod tests {
    use super::*;
    fn poll(runner: &mut Runner, owner: &str) -> Vec<Snapshot> {
        runner
            .request(
                owner,
                Request::Poll {
                    session: "session".into(),
                    cursors: HashMap::new(),
                },
                None,
            )
            .unwrap()
            .runs
    }
    fn wait(runner: &mut Runner, condition: impl Fn(&Snapshot) -> bool) -> Snapshot {
        let deadline = std::time::Instant::now() + Duration::from_secs(8);
        loop {
            let run = poll(runner, "owner").remove(0);
            if condition(&run) {
                return run;
            }
            assert!(std::time::Instant::now() < deadline, "Timed out: {run:?}");
            std::thread::sleep(Duration::from_millis(20));
        }
    }
    #[test]
    fn identical_scripts_have_independent_terminals_and_controls() {
        let directory = tempfile::tempdir().unwrap();
        std::fs::create_dir(directory.path().join("scripts")).unwrap();
        std::fs::write(
            directory.path().join("scripts/parallel.py"),
            "value = input()\nprint('RESULT:' + value, flush=True)\ninput()\n",
        )
        .unwrap();
        let mut runner = Runner::default();
        let mut start = || {
            runner
                .request(
                    "owner",
                    Request::Start {
                        session: "session".into(),
                        path: "parallel.py".into(),
                        args: vec![],
                    },
                    Some(directory.path()),
                )
                .unwrap()
                .runs
                .remove(0)
                .id
        };
        let first = start();
        let second = start();
        assert_ne!(first, second);
        assert_eq!(poll(&mut runner, "owner").len(), 2);
        for (id, text) in [(&first, "first"), (&second, "second")] {
            runner
                .request(
                    "owner",
                    Request::Input {
                        session: "session".into(),
                        run: id.clone(),
                        data: format!("{text}\n"),
                    },
                    None,
                )
                .unwrap();
        }
        let deadline = std::time::Instant::now() + Duration::from_secs(8);
        loop {
            let runs = poll(&mut runner, "owner");
            let a = runs.iter().find(|run| run.id == first).unwrap();
            let b = runs.iter().find(|run| run.id == second).unwrap();
            if a.output.contains("RESULT:first") && b.output.contains("RESULT:second") {
                assert!(!a.output.contains("RESULT:second"));
                assert!(!b.output.contains("RESULT:first"));
                break;
            }
            assert!(std::time::Instant::now() < deadline);
            std::thread::sleep(Duration::from_millis(20));
        }
        runner
            .request(
                "owner",
                Request::Stop {
                    session: "session".into(),
                    run: first.clone(),
                },
                None,
            )
            .unwrap();
        loop {
            let runs = poll(&mut runner, "owner");
            assert_eq!(
                runs.iter().find(|run| run.id == second).unwrap().phase,
                "running"
            );
            if runs.iter().find(|run| run.id == first).unwrap().phase == "exited" {
                break;
            }
            assert!(std::time::Instant::now() < deadline);
            std::thread::sleep(Duration::from_millis(20));
        }
        runner
            .request(
                "owner",
                Request::Remove {
                    session: "session".into(),
                    run: first,
                },
                None,
            )
            .unwrap();
        let remaining = poll(&mut runner, "owner");
        assert_eq!(remaining.len(), 1);
        assert_eq!(remaining[0].id, second);
    }
    #[test]
    fn summaries_include_unopened_sessions_without_terminal_output() {
        let mut runner = Runner::default();
        let (control, _) = mpsc::sync_channel(1);
        runner.runs.push(Run {
            id: "run".into(),
            owner: "owner".into(),
            session: "unopened".into(),
            path: "hello.sh".into(),
            output: Arc::new(Mutex::new(Output {
                text: "private terminal output".into(),
                ..Output::default()
            })),
            control,
            worker: None,
        });
        let listed = runner.request("owner", Request::List, None).unwrap();
        assert_eq!(listed.runs.len(), 1);
        assert_eq!(listed.runs[0].session, "unopened");
        assert_eq!(listed.runs[0].phase, "running");
        assert!(listed.runs[0].output.is_empty());
        assert!(
            runner
                .request("other", Request::List, None)
                .unwrap()
                .runs
                .is_empty()
        );
        runner.runs[0].output.lock().unwrap().finished = true;
        assert_eq!(
            runner.request("owner", Request::List, None).unwrap().runs[0].phase,
            "exited"
        );
    }
    #[test]
    fn interactive_hello_scripts_accept_lines_and_single_keys() {
        for path in ["hello.sh", "hello.py"] {
            let directory = tempfile::tempdir().unwrap();
            std::fs::create_dir(directory.path().join("scripts")).unwrap();
            std::fs::copy(
                Path::new(env!("CARGO_MANIFEST_DIR"))
                    .join("scripts")
                    .join(path),
                directory.path().join("scripts").join(path),
            )
            .unwrap();
            let mut runner = Runner::default();
            let start = runner
                .request(
                    "owner",
                    Request::Start {
                        session: "session".into(),
                        path: path.into(),
                        args: vec![],
                    },
                    Some(directory.path()),
                )
                .unwrap();
            let id = start.runs[0].id.clone();
            wait(&mut runner, |run| run.output.contains("Enter a line: "));
            let send = |runner: &mut Runner, data: &str| {
                runner
                    .request(
                        "owner",
                        Request::Input {
                            session: "session".into(),
                            run: id.clone(),
                            data: data.into(),
                        },
                        None,
                    )
                    .unwrap();
            };
            send(&mut runner, "ПривеХ\u{7f}т\n");
            wait(&mut runner, |run| {
                run.output.contains("You entered: Привет")
                    && run.output.contains("r retry, q quit: ")
            });
            send(&mut runner, "r");
            wait(&mut runner, |run| {
                run.output.matches("Enter a line: ").count() == 2
            });
            send(&mut runner, "second\n");
            wait(&mut runner, |run| {
                run.output.contains("You entered: second")
            });
            send(&mut runner, "q");
            let last = wait(&mut runner, |run| run.phase == "exited");
            assert!(last.output.contains("Goodbye!"));
            assert_eq!(last.code, Some(0));
            assert!(poll(&mut runner, "other").is_empty());
            assert!(
                runner
                    .request(
                        "other",
                        Request::Input {
                            session: "session".into(),
                            run: id.clone(),
                            data: "x".into()
                        },
                        None
                    )
                    .is_err()
            );
            let delta = runner
                .request(
                    "owner",
                    Request::Poll {
                        session: "session".into(),
                        cursors: HashMap::from([(id, last.cursor)]),
                    },
                    None,
                )
                .unwrap();
            assert!(delta.runs[0].output.is_empty());
            assert!(!delta.runs[0].reset);
        }
    }
    #[test]
    fn paths_are_confined_and_stop_terminates_the_process_group() {
        let directory = tempfile::tempdir().unwrap();
        std::fs::create_dir(directory.path().join("scripts")).unwrap();
        std::fs::write(
            directory.path().join("scripts/wait.sh"),
            "sleep 60 &\nwait\n",
        )
        .unwrap();
        assert!(script_path(directory.path(), "../outside.sh").is_err());
        assert!(script_path(directory.path(), "/tmp/outside.sh").is_err());
        assert!(script_path(directory.path(), "wait.js").is_err());
        let mut runner = Runner::default();
        let run = runner
            .request(
                "owner",
                Request::Start {
                    session: "session".into(),
                    path: "wait.sh".into(),
                    args: vec![],
                },
                Some(directory.path()),
            )
            .unwrap()
            .runs
            .remove(0);
        let id = run.id.clone();
        assert!(
            runner
                .request(
                    "owner",
                    Request::Remove {
                        session: "session".into(),
                        run: id.clone()
                    },
                    None
                )
                .is_err()
        );
        runner
            .request(
                "owner",
                Request::Stop {
                    session: "session".into(),
                    run: run.id,
                },
                None,
            )
            .unwrap();
        wait(&mut runner, |run| run.phase == "exited");
        assert!(
            runner
                .request(
                    "other",
                    Request::Remove {
                        session: "session".into(),
                        run: id.clone()
                    },
                    None
                )
                .is_err()
        );
        runner
            .request(
                "owner",
                Request::Remove {
                    session: "session".into(),
                    run: id,
                },
                None,
            )
            .unwrap();
        assert!(poll(&mut runner, "owner").is_empty());
        assert!(directory.path().join("scripts/wait.sh").is_file());
    }
    #[test]
    fn output_is_bounded_and_utf8_survives_read_boundaries() {
        let output = Arc::new(Mutex::new(Output::default()));
        let bytes = "Привет".as_bytes();
        let mut pending = bytes[..1].to_vec();
        decode_output(&mut pending, &output);
        pending.extend_from_slice(&bytes[1..]);
        decode_output(&mut pending, &output);
        assert_eq!(output.lock().unwrap().text, "Привет");
        output.lock().unwrap().append(&"я".repeat(100_000));
        let output = output.lock().unwrap();
        assert!(output.text.len() <= 128 * 1024);
        assert!(output.text.is_char_boundary(0));
        assert!(output.base > 0);
    }
    #[test]
    fn resizing_updates_the_pty_and_notifies_the_foreground_process() {
        let directory = tempfile::tempdir().unwrap();
        std::fs::create_dir(directory.path().join("scripts")).unwrap();
        std::fs::write(
            directory.path().join("scripts/size.py"),
            r#"import os, signal

def resized(*args):
    size = os.get_terminal_size()
    print(f"SIZE {size.columns} {size.lines}", flush=True)

signal.signal(signal.SIGWINCH, resized)
print("READY", flush=True)
input()
"#,
        )
        .unwrap();
        let mut runner = Runner::default();
        let run = runner
            .request(
                "owner",
                Request::Start {
                    session: "session".into(),
                    path: "size.py".into(),
                    args: vec![],
                },
                Some(directory.path()),
            )
            .unwrap()
            .runs
            .remove(0);
        wait(&mut runner, |run| run.output.contains("READY"));
        assert!(
            runner
                .request(
                    "other",
                    Request::Resize {
                        session: "session".into(),
                        run: run.id.clone(),
                        columns: 100,
                        rows: 30
                    },
                    None
                )
                .is_err()
        );
        assert!(
            runner
                .request(
                    "owner",
                    Request::Resize {
                        session: "session".into(),
                        run: run.id.clone(),
                        columns: 0,
                        rows: 30
                    },
                    None
                )
                .is_err()
        );
        runner
            .request(
                "owner",
                Request::Resize {
                    session: "session".into(),
                    run: run.id.clone(),
                    columns: 100,
                    rows: 30,
                },
                None,
            )
            .unwrap();
        wait(&mut runner, |run| run.output.contains("SIZE 100 30"));
        runner
            .request(
                "owner",
                Request::InputBytes {
                    session: "session".into(),
                    run: run.id,
                    data: vec![113, 10],
                },
                None,
            )
            .unwrap();
        assert_eq!(wait(&mut runner, |run| run.phase == "exited").code, Some(0));
    }
    #[test]
    fn arguments_are_passed_literally_without_shell_interpolation() {
        for path in ["args.py", "args.sh"] {
            let directory = tempfile::tempdir().unwrap();
            std::fs::create_dir(directory.path().join("scripts")).unwrap();
            let source = if path.ends_with(".py") {
                "import sys\nfor arg in sys.argv[1:]:\n    print('<'+arg+'>')\n"
            } else {
                "printf '<%s>\\n' \"$@\"\n"
            };
            std::fs::write(directory.path().join("scripts").join(path), source).unwrap();
            let sentinel = directory.path().join("must-not-exist");
            let literal = format!("$(touch {})", sentinel.display());
            let mut runner = Runner::default();
            runner
                .request(
                    "owner",
                    Request::Start {
                        session: "session".into(),
                        path: path.into(),
                        args: vec!["two words".into(), literal.clone()],
                    },
                    Some(directory.path()),
                )
                .unwrap();
            let result = wait(&mut runner, |run| run.phase == "exited");
            assert_eq!(result.code, Some(0), "{}", result.output);
            assert!(result.output.contains("<two words>"));
            assert!(result.output.contains(&format!("<{literal}>")));
            assert!(!sentinel.exists());
        }
    }
    #[test]
    fn make_targets_run_in_the_project_terminal() {
        let directory = tempfile::tempdir().unwrap();
        std::fs::write(
            directory.path().join("Makefile"),
            "hello: ## Say hello\n\t@printf 'hello from make\\n'\n",
        )
        .unwrap();
        let listing = crate::app::session_scripts::read(directory.path()).unwrap();
        assert_eq!(listing.files.len(), 1);
        assert_eq!(listing.files[0].label, "hello");
        assert_eq!(listing.files[0].description.as_deref(), Some("Say hello"));
        assert!(launcher(directory.path(), "make:Makefile:missing").is_err());
        assert!(launcher(directory.path(), "make:Makefile:--help").is_err());
        let mut runner = Runner::default();
        runner
            .request(
                "owner",
                Request::Start {
                    session: "session".into(),
                    path: listing.files[0].path.clone(),
                    args: vec![],
                },
                Some(directory.path()),
            )
            .unwrap();
        let result = wait(&mut runner, |run| run.phase == "exited");
        assert_eq!(result.code, Some(0), "{}", result.output);
        assert!(result.output.contains("hello from make"));
    }
}
