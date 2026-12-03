//! Confirmed Git operations. Plans stay server-side and are rebuilt before use.
use crate::domain::{
    repository_action::{Choice, File, Preview},
    repository_inventory::Candidate,
};
use anyhow::{Context, Result, ensure};
use sha2::{Digest, Sha256};
use std::{path::{Path, PathBuf}, time::Duration};

fn git(path: &Path, args: &[&str]) -> Result<String> {
    let mut command = std::process::Command::new("git");
    command
        .arg("-C")
        .arg(path)
        .args(args)
        .env("GIT_OPTIONAL_LOCKS", "0")
        .env("GIT_TERMINAL_PROMPT", "0");
    let (status, text, _) =
        super::process::output_with_timeout(&mut command, Duration::from_secs(4))?;
    ensure!(status == Some(0), "Could not read repository metadata");
    ensure!(
        text.len() <= 4 * 1024 * 1024,
        "Repository metadata is too large"
    );
    Ok(text)
}


#[derive(Clone)]
pub(crate) struct Plan {
    pub view: Preview,
    pub source: Candidate,
    fingerprint: String,
    remote_sha: Option<String>,
    remote_url_hash: Option<String>,
}
#[derive(Clone, Debug)]
pub(crate) struct Outcome {
    pub completed: Vec<String>,
    pub error: Option<String>,
    pub path: String,
}
fn choice(id: &str, title: &str, destructive: bool) -> Choice {
    Choice {
        id: id.into(),
        title: title.into(),
        destructive,
    }
}
fn hash(bytes: &[u8]) -> String {
    format!("{:x}", Sha256::digest(bytes))
}
fn fresh_trees(repo: &Path) -> Result<Vec<crate::domain::repository_inventory::Worktree>> {
    Ok(super::repository_inventory::trees(&git(
        repo,
        &["worktree", "list", "--porcelain", "-z"],
    )?))
}
fn identity(path: &Path) -> PathBuf {
    path.canonicalize().unwrap_or_else(|_| path.to_owned())
}
fn files(path: &Path) -> Result<(Vec<File>, String)> {
    let status = git(
        path,
        &["status", "--porcelain=v1", "--untracked-files=all", "-z"],
    )?;
    ensure!(!status.is_empty(), "No uncommitted changes");
    let mut fields = status.split('\0').filter(|s| !s.is_empty());
    let mut files = Vec::new();
    while let Some(field) = fields.next() {
        ensure!(field.len() >= 4, "Invalid Git status");
        let code = &field[..2];
        let name = &field[3..];
        ensure!(
            !code.contains('U') && !matches!(code, "AA" | "DD"),
            "Resolve merge conflicts before continuing"
        );
        ensure!(
            Path::new(name)
                .components()
                .all(|c| matches!(c, std::path::Component::Normal(_))),
            "Invalid changed path"
        );
        let old_path = if code.contains('R') || code.contains('C') {
            Some(fields.next().context("Missing rename source")?.into())
        } else {
            None
        };
        files.push(File {
            path: name.into(),
            status: code.into(),
            old_path,
        });
    }
    ensure!(
        files.len() <= 10000,
        "Too many changed files for one operation"
    );
    let staged = git(path, &["ls-files", "--stage", "-z"])?;
    for item in &files {
        ensure!(
            !staged.split('\0').any(|line| line.starts_with("160000 ")
                && line
                    .split_once('\t')
                    .is_some_and(|(_, name)| name == item.path)),
            "Handle modified submodules separately"
        );
    }
    let mut digest = Sha256::new();
    digest.update(status.as_bytes());
    digest.update(staged.as_bytes());
    digest.update(
        git(
            path,
            &[
                "diff",
                "--binary",
                "--no-ext-diff",
                "--no-textconv",
                "HEAD",
                "--",
            ],
        )?
        .as_bytes(),
    );
    let mut remaining = 64 * 1024 * 1024u64;
    for item in &files {
        if item.status != "??" {
            continue;
        }
        let file = path.join(&item.path);
        let meta = std::fs::symlink_metadata(&file)?;
        digest.update(item.path.as_bytes());
        if meta.file_type().is_symlink() {
            digest.update(std::fs::read_link(&file)?.as_os_str().as_encoded_bytes());
        } else {
            ensure!(
                meta.is_file(),
                "Handle nested repositories or directories separately"
            );
            ensure!(
                file.canonicalize()?.starts_with(identity(path)),
                "Changed path escapes the worktree"
            );
            ensure!(meta.len() <= remaining, "New files exceed the review limit");
            remaining -= meta.len();
            use std::io::Read;
            let mut input = std::fs::File::open(file)?.take(meta.len().saturating_add(1));
            let mut buffer = [0; 65536];
            loop {
                let size = input.read(&mut buffer)?;
                if size == 0 {
                    break;
                }
                digest.update(&buffer[..size]);
            }
        }
    }
    Ok((files, format!("{:x}", digest.finalize())))
}
fn proposed_path(source: &Candidate) -> Result<PathBuf> {
    if let Some(path) = &source.directory {
        return Ok(path.into());
    }
    let root = Path::new(&source.repository);
    let branch = source.branch.as_deref().context("No branch is known")?;
    let mut name = branch
        .chars()
        .map(|c| {
            if c.is_ascii_alphanumeric() || "._-".contains(c) {
                c
            } else {
                '-'
            }
        })
        .take(100)
        .collect::<String>();
    if name.trim_matches('.').is_empty() {
        name = "worktree".into();
    }
    let base = format!(
        "{}--{}",
        root.file_name()
            .context("Invalid repository folder")?
            .to_string_lossy(),
        name
    );
    let parent = root.parent().context("Repository parent unavailable")?;
    let mut path = parent.join(&base);
    let mut suffix = 2;
    while path.exists() {
        path = parent.join(format!("{base}-{suffix}"));
        suffix += 1;
        ensure!(suffix < 10000, "No available worktree folder name");
    }
    Ok(path)
}
pub(crate) fn prepare(source: Candidate, operation: &str) -> Result<Plan> {
    ensure!(
        ["create", "delete", "commit", "discard"].contains(&operation),
        "Unknown worktree operation"
    );
    let repo = Path::new(&source.repository);
    let trees = fresh_trees(repo)?;
    let path = proposed_path(&source)?;
    let existing = trees
        .iter()
        .find(|t| identity(Path::new(&t.path)) == identity(&path));
    let mut choices = Vec::new();
    let mut warnings = Vec::new();
    let mut changed = Vec::new();
    let mut content = String::new();
    let mut remote_sha = None;
    let mut remote_url_hash = None;
    let mut remote_branch = None;
    let branch = existing
        .and_then(|t| t.branch.clone())
        .or(source.branch.clone());
    let broken_registration =
        operation == "delete" && existing.is_some_and(|tree| tree.prunable.is_some());
    let mut head = if path.is_dir() && !broken_registration {
        git(&path, &["rev-parse", "HEAD"])?.trim().into()
    } else {
        existing.map(|t| t.head.clone()).unwrap_or_default()
    };
    if operation == "create" {
        ensure!(
            !path.exists(),
            "Worktree folder already exists; refresh the list"
        );
        ensure!(
            !existing.is_some_and(|t| t.locked),
            "Git worktree registration is locked"
        );
        if let Some(branch) = &branch {
            git(repo, &["check-ref-format", "--branch", branch])?;
            if let Ok(local) = git(
                repo,
                &["rev-parse", "--verify", &format!("refs/heads/{branch}")],
            ) {
                head = local.trim().into();
                warnings.push("The existing local branch will be reused.".into());
            } else {
                let url = git(repo, &["remote", "get-url", "origin"])?;
                remote_url_hash = Some(hash(url.trim().as_bytes()));
                if let Some(pr) = source.pull_requests.first() {
                    ensure!(
                        !pr.head.is_empty(),
                        "Refresh PR metadata before creating its worktree"
                    );
                    head = pr.head.clone();
                    warnings.push(format!(
                        "Will fetch origin refs/pull/{}/head. No push will be performed.",
                        pr.number
                    ));
                } else {
                    warnings.push(
                        "Will fetch the selected branch from origin. No push will be performed."
                            .into(),
                    );
                }
            }
        } else {
            ensure!(!head.is_empty(), "Detached worktree has no saved commit");
        }
        choices.push(choice("create", "Create worktree", false));
    } else {
        let tree = existing.context("This folder is no longer registered as a worktree")?;
        if operation == "delete" {
            ensure!(!tree.locked, "Git worktree is locked");
            ensure!(
                identity(&path) != identity(repo),
                "The registered repository root cannot be removed"
            );
            ensure!(
                trees
                    .first()
                    .is_none_or(|t| identity(Path::new(&t.path)) != identity(&path)),
                "The main worktree cannot be removed"
            );
            ensure!(
                !std::env::current_dir()?.starts_with(&path),
                "The monitor is running from this worktree"
            );
            if broken_registration && path.exists() {
                warnings.push("Git worktree metadata is unavailable. Only its registration will be removed; the folder, all files and the local branch will be kept.".into());
                choices.push(choice(
                    "registration",
                    "Remove registration; keep folder and branch",
                    true,
                ));
            } else if !path.exists() {
                choices.push(choice("registration", "Remove missing registration", true));
            } else {
                ensure!(
                    git(
                        &path,
                        &["status", "--porcelain=v1", "--untracked-files=all"]
                    )?
                    .trim()
                    .is_empty(),
                    "Uncommitted or untracked files prevent deletion"
                );
                choices.push(choice("worktree", "Remove worktree only", true));
                if let Some(branch) = &branch {
                    if !trees.iter().any(|t| {
                        t.branch.as_ref() == Some(branch)
                            && identity(Path::new(&t.path)) != identity(&path)
                    }) {
                        choices.push(choice("branch", "Remove worktree and local branch", true));
                        remote_branch = Some(
                            git(
                                repo,
                                &["config", "--get", &format!("branch.{branch}.merge")],
                            )
                            .ok()
                            .filter(|_| {
                                git(
                                    repo,
                                    &["config", "--get", &format!("branch.{branch}.remote")],
                                )
                                .is_ok_and(|s| s.trim() == "origin")
                            })
                            .and_then(|s| s.trim().strip_prefix("refs/heads/").map(str::to_owned))
                            .unwrap_or_else(|| branch.clone()),
                        );
                        let url = git(repo, &["remote", "get-url", "--push", "--all", "origin"])
                            .ok()
                            .and_then(|text| {
                                let urls: Vec<_> =
                                    text.lines().filter(|s| !s.trim().is_empty()).collect();
                                (urls.len() == 1).then(|| urls[0].to_owned())
                            });
                        if let Some(url) = url {
                            remote_url_hash = Some(hash(url.trim().as_bytes()));
                            remote_sha = git(
                                repo,
                                &[
                                    "ls-remote",
                                    "--heads",
                                    url.trim(),
                                    &format!("refs/heads/{}", remote_branch.as_deref().unwrap()),
                                ],
                            )
                            .ok()
                            .and_then(|s| s.split_whitespace().next().map(str::to_owned));
                            if remote_sha.is_some() {
                                choices.push(choice(
                                    "remote",
                                    "Remove worktree, local and origin branch",
                                    true,
                                ));
                            }
                        }
                    }
                }
            }
        } else {
            ensure!(path.is_dir(), "Restore the missing worktree folder first");
            (changed, content) = files(&path)?;
            if operation == "commit" {
                choices.push(choice("commit", "Commit reviewed changes", false));
            } else {
                choices.push(choice("keep_new", "Discard changes; keep new files", true));
                choices.push(choice(
                    "delete_new",
                    "Discard changes and listed new files",
                    true,
                ));
            }
        }
    }
    let fingerprint = hash(
        serde_json::to_vec(&(
            &trees,
            &path,
            &branch,
            &head,
            &changed,
            &content,
            &remote_sha,
            &remote_url_hash,
            &remote_branch,
            &choices,
        ))?
        .as_slice(),
    );
    let title = match operation {
        "create" => "Create or restore worktree",
        "delete" if choices.iter().all(|choice| choice.id == "registration") => {
            "Remove worktree registration"
        }
        "delete" => "Remove worktree",
        "commit" => "Commit changes",
        _ => "Discard uncommitted changes",
    };
    let id = crate::app::ids::nonce();
    Ok(Plan {
        view: Preview {
            id,
            candidate: source.id.clone(),
            operation: operation.into(),
            title: title.into(),
            path: path.to_str().context("Non-Unicode path")?.into(),
            branch,
            head,
            remote_branch,
            origin_head: remote_sha.clone(),
            warnings,
            files: changed,
            choices,
            message_required: operation == "commit",
        },
        source,
        fingerprint,
        remote_sha,
        remote_url_hash,
    })
}
pub(crate) fn execute(plan: Plan, option: &str, message: &str) -> Outcome {
    let path = plan.view.path.clone();
    let mut result = Outcome {
        path: path.clone(),
        completed: Vec::new(),
        error: None,
    };
    let run = |result: &mut Outcome| -> Result<()> {
        ensure!(
            plan.view.choices.iter().any(|c| c.id == option),
            "This option was not offered"
        );
        ensure!(message.len() <= 16000, "Commit message is too long");
        if plan.view.operation == "commit" {
            ensure!(!message.trim().is_empty(), "Enter a commit message");
        }
        let checked = prepare(plan.source.clone(), &plan.view.operation)?;
        ensure!(
            checked.fingerprint == plan.fingerprint,
            "Repository, worktree or files changed after preview. Review a new plan"
        );
        let repo = Path::new(&plan.source.repository);
        let path = Path::new(&path);
        match plan.view.operation.as_str() {
            "create" => {
                if plan.source.directory.is_some() {
                    perform(repo, &["worktree", "remove", "--", &plan.view.path])?;
                    result.completed.push("Missing registration removed".into());
                }
                if let Some(branch) = &plan.view.branch {
                    if perform(
                        repo,
                        &["show-ref", "--verify", &format!("refs/heads/{branch}")],
                    )
                    .is_ok()
                    {
                        perform(repo, &["worktree", "add", "--", &plan.view.path, branch])?;
                    } else {
                        let reference = plan
                            .source
                            .pull_requests
                            .first()
                            .map(|pr| format!("refs/pull/{}/head", pr.number))
                            .unwrap_or_else(|| format!("refs/heads/{branch}"));
                        perform(repo, &["fetch", "origin", &reference])?;
                        result
                            .completed
                            .push("Requested Git reference fetched".into());
                        if !plan.view.head.is_empty() {
                            ensure!(
                                perform(repo, &["rev-parse", "FETCH_HEAD"])?.trim()
                                    == plan.view.head,
                                "The fetched PR head changed. Refresh and review it again"
                            );
                        }
                        perform(
                            repo,
                            &[
                                "worktree",
                                "add",
                                "-b",
                                branch,
                                "--",
                                &plan.view.path,
                                "FETCH_HEAD",
                            ],
                        )?;
                    }
                } else {
                    perform(
                        repo,
                        &[
                            "worktree",
                            "add",
                            "--detach",
                            "--",
                            &plan.view.path,
                            &plan.view.head,
                        ],
                    )?;
                }
                result.completed.push("Worktree created".into());
            }
            "delete" => {
                // Recheck the origin lease before any local deletion too.
                if option == "remote" {
                    ensure!(
                        checked.remote_sha == plan.remote_sha
                            && checked.remote_url_hash == plan.remote_url_hash,
                        "Origin changed after preview"
                    );
                }
                if option == "registration" {
                    remove_registration(repo, path)?;
                    result
                        .completed
                        .push("Worktree registration removed; folder and branch kept".into());
                } else {
                    perform(repo, &["worktree", "remove", "--", &plan.view.path])?;
                    result.completed.push("Worktree removed".into());
                }
                if matches!(option, "branch" | "remote") {
                    perform(
                        repo,
                        &[
                            "branch",
                            "-D",
                            "--",
                            plan.view.branch.as_deref().context("No local branch")?,
                        ],
                    )?;
                    result.completed.push("Local branch removed".into());
                }
                if option == "remote" {
                    let branch = plan
                        .view
                        .remote_branch
                        .as_deref()
                        .context("No origin branch")?;
                    let expected = plan.remote_sha.as_deref().context("No origin lease")?;
                    perform(
                        repo,
                        &[
                            "push",
                            &format!("--force-with-lease=refs/heads/{branch}:{expected}"),
                            "origin",
                            &format!(":refs/heads/{branch}"),
                        ],
                    )?;
                    result.completed.push("Origin branch removed".into());
                }
            }
            "commit" => {
                let indexed = perform(path, &["ls-files", "-z"])?;
                let indexed: std::collections::HashSet<_> =
                    indexed.split('\0').filter(|s| !s.is_empty()).collect();
                let mut names = Vec::new();
                for file in &plan.view.files {
                    if indexed.contains(file.path.as_str())
                        || std::fs::symlink_metadata(path.join(&file.path)).is_ok()
                    {
                        names.push(file.path.as_str());
                    }
                    if let Some(old) = &file.old_path {
                        if indexed.contains(old.as_str())
                            || std::fs::symlink_metadata(path.join(old)).is_ok()
                        {
                            names.push(old.as_str());
                        }
                    }
                }
                for chunk in names.chunks(64) {
                    let mut args = vec!["--literal-pathspecs", "add", "-A", "--"];
                    args.extend_from_slice(chunk);
                    perform(path, &args)?;
                }
                result.completed.push("Reviewed files staged".into());
                perform(path, &["commit", "-m", message.trim()])?;
                result
                    .completed
                    .push("Commit created; nothing pushed".into());
            }
            "discard" => {
                let additions: Vec<_> = plan
                    .view
                    .files
                    .iter()
                    .filter(|f| f.status.contains('A') || f.status.contains('C'))
                    .map(|f| f.path.as_str())
                    .collect();
                for chunk in additions.chunks(64) {
                    let mut args = vec![
                        "--literal-pathspecs",
                        "restore",
                        "--source=HEAD",
                        "--staged",
                        "--",
                    ];
                    args.extend_from_slice(chunk);
                    perform(path, &args)?;
                }
                perform(
                    path,
                    &[
                        "restore",
                        "--source=HEAD",
                        "--staged",
                        "--worktree",
                        "--",
                        ".",
                    ],
                )?;
                result.completed.push("Tracked files restored".into());
                if option == "delete_new" {
                    let mut names = plan
                        .view
                        .files
                        .iter()
                        .filter(|f| f.status == "??")
                        .map(|f| f.path.as_str())
                        .collect::<Vec<_>>();
                    names.extend(additions);
                    names.sort();
                    names.dedup();
                    for name in names {
                        let file = path.join(name);
                        if std::fs::symlink_metadata(&file).is_ok() {
                            std::fs::remove_file(&file)?;
                        }
                    }
                    result.completed.push("Listed new files removed".into());
                } else {
                    result.completed.push("New files kept".into());
                }
            }
            _ => anyhow::bail!("Unknown operation"),
        }
        Ok(())
    };
    if let Err(e) = run(&mut result) {
        result.error = Some(e.to_string());
    }
    result
}

fn remove_registration(repo: &Path, path: &Path) -> Result<()> {
    let path_text = path.to_str().context("Non-Unicode worktree path")?;
    preserve_folder_while(path, || {
        perform(repo, &["worktree", "remove", "--", path_text]).map(|_| ())
    })
}

fn preserve_folder_while(path: &Path, remove: impl FnOnce() -> Result<()>) -> Result<()> {
    if !path.exists() {
        return remove();
    }
    // Git can unregister a missing checkout without deleting user files. Keep
    // the folder beside its original location while Git removes only this entry.
    let held = path
        .parent()
        .context("Worktree parent unavailable")?
        .join(format!(".engi-preserved-{}", crate::app::ids::nonce()));
    ensure!(!held.exists(), "Temporary preservation path already exists");
    std::fs::rename(path, &held).context("Could not preserve the worktree folder")?;
    let result = remove();
    ensure!(
        !path.exists(),
        "Worktree path was recreated. Preserved files remain at {}",
        held.display()
    );
    std::fs::rename(&held, path).with_context(|| {
        format!(
            "Could not restore the worktree folder. Preserved files remain at {}",
            held.display()
        )
    })?;
    result
}

fn perform(path: &Path, args: &[&str]) -> Result<String> {
    let mut command = std::process::Command::new("git");
    command
        .arg("-C")
        .arg(path)
        .args(args)
        .env("GIT_OPTIONAL_LOCKS", "0")
        .env("GIT_TERMINAL_PROMPT", "0");
    let (status, text, _) =
        super::process::output_with_timeout(&mut command, std::time::Duration::from_secs(60))?;
    ensure!(
        status == Some(0),
        "Git {} failed. Inspect the repository before retrying",
        args.first().unwrap_or(&"operation")
    );
    Ok(text)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::domain::repository_inventory::Candidate;
    fn run(path: &Path, args: &[&str]) -> String {
        git(path, args).unwrap()
    }
    fn fixture() -> (tempfile::TempDir, PathBuf, PathBuf, Candidate) {
        let tmp = tempfile::tempdir().unwrap();
        let root = tmp.path().join("main");
        let linked = tmp.path().join("linked");
        std::fs::create_dir(&root).unwrap();
        run(&root, &["init", "-q", "-b", "main"]);
        run(&root, &["config", "user.name", "Test"]);
        run(&root, &["config", "user.email", "test@example.invalid"]);
        std::fs::write(root.join("tracked.txt"), "original\n").unwrap();
        run(&root, &["add", "."]);
        run(&root, &["commit", "-qm", "Initial"]);
        run(
            &root,
            &[
                "worktree",
                "add",
                "-qb",
                "feature",
                linked.to_str().unwrap(),
            ],
        );
        let root = root.canonicalize().unwrap();
        let linked = linked.canonicalize().unwrap();
        let row = Candidate {
            id: format!("worktree:{}", linked.display()),
            kind: "worktree".into(),
            title: "feature".into(),
            repository: root.to_str().unwrap().into(),
            repository_name: "main".into(),
            directory: Some(linked.to_str().unwrap().into()),
            branch: Some("feature".into()),
            saved_session: None,
            worktree: None,
            pull_requests: vec![],
            error: None,
        };
        (tmp, root, linked, row)
    }
    #[test]
    fn broken_worktree_removal_preserves_files_branch_and_other_registrations() {
        let (_tmp, root, linked, row) = fixture();
        let other = root.parent().unwrap().join("other");
        run(
            &root,
            &["worktree", "add", "-qb", "other", other.to_str().unwrap()],
        );
        std::fs::remove_file(other.join(".git")).unwrap();
        std::fs::remove_file(linked.join(".git")).unwrap();
        std::fs::write(linked.join("untracked.txt"), "keep me").unwrap();
        let plan = prepare(row, "delete").unwrap();
        assert_eq!(plan.view.choices.len(), 1);
        assert_eq!(plan.view.choices[0].id, "registration");
        let outcome = execute(plan, "registration", "");
        assert!(outcome.error.is_none(), "{:?}", outcome.error);
        assert_eq!(
            std::fs::read_to_string(linked.join("tracked.txt")).unwrap(),
            "original\n"
        );
        assert_eq!(
            std::fs::read_to_string(linked.join("untracked.txt")).unwrap(),
            "keep me"
        );
        assert!(git(&root, &["show-ref", "--verify", "refs/heads/feature"]).is_ok());
        let trees = fresh_trees(&root).unwrap();
        assert!(!trees.iter().any(|tree| Path::new(&tree.path) == linked));
        assert!(trees.iter().any(|tree| Path::new(&tree.path) == other));
    }

    #[test]
    fn preserved_folder_is_restored_when_unregistration_fails() {
        let (_tmp, _root, linked, _) = fixture();
        let result = preserve_folder_while(&linked, || anyhow::bail!("Synthetic Git failure"));
        assert!(result.is_err());
        assert_eq!(
            std::fs::read_to_string(linked.join("tracked.txt")).unwrap(),
            "original\n"
        );
        assert!(linked.join(".git").exists());
    }

    #[test]
    fn repaired_metadata_invalidates_a_registration_only_confirmation() {
        let (_tmp, _root, linked, row) = fixture();
        let metadata = std::fs::read(linked.join(".git")).unwrap();
        std::fs::remove_file(linked.join(".git")).unwrap();
        let plan = prepare(row, "delete").unwrap();
        std::fs::write(linked.join(".git"), metadata).unwrap();
        let outcome = execute(plan, "registration", "");
        assert!(outcome.error.is_some());
        assert!(linked.join(".git").exists());
    }
    #[test]
    fn commit_requires_message_and_revalidation_before_staging() {
        let (_tmp, _root, path, row) = fixture();
        std::fs::write(path.join("tracked.txt"), "first\n").unwrap();
        let plan = prepare(row.clone(), "commit").unwrap();
        assert!(execute(plan.clone(), "commit", "").error.is_some());
        assert!(
            run(&path, &["diff", "--cached", "--name-only"])
                .trim()
                .is_empty()
        );
        std::fs::write(path.join("tracked.txt"), "changed after preview\n").unwrap();
        assert!(execute(plan, "commit", "Reviewed").error.is_some());
        assert!(
            run(&path, &["diff", "--cached", "--name-only"])
                .trim()
                .is_empty()
        );
        let result = execute(
            prepare(row, "commit").unwrap(),
            "commit",
            "Reviewed changes",
        );
        assert!(result.error.is_none(), "{:?}", result);
        assert!(run(&path, &["status", "--porcelain"]).trim().is_empty());
    }
    #[test]
    fn commit_handles_staged_renames_and_already_staged_deletions() {
        for rename in [true, false] {
            let (_tmp, _root, path, row) = fixture();
            if rename {
                run(&path, &["mv", "tracked.txt", "renamed.txt"]);
            } else {
                run(&path, &["rm", "tracked.txt"]);
            }
            let result = execute(
                prepare(row, "commit").unwrap(),
                "commit",
                "Reviewed rename or deletion",
            );
            assert!(result.error.is_none(), "{:?}", result);
            assert!(run(&path, &["status", "--porcelain"]).trim().is_empty());
            assert!(!path.join("tracked.txt").exists());
            assert_eq!(path.join("renamed.txt").exists(), rename);
        }
    }
    #[test]
    fn discard_preserves_new_staged_files_then_deletes_only_reviewed_files() {
        let (_tmp, root, path, row) = fixture();
        std::fs::write(root.join(".git/info/exclude"), "*.ignored\n").unwrap();
        std::fs::write(path.join("tracked.txt"), "changed\n").unwrap();
        std::fs::write(path.join("staged.txt"), "new\n").unwrap();
        run(&path, &["add", "staged.txt"]);
        std::fs::write(path.join("*[literal].txt"), "untracked\n").unwrap();
        std::fs::write(path.join("keep.ignored"), "keep\n").unwrap();
        let result = execute(prepare(row.clone(), "discard").unwrap(), "keep_new", "");
        assert!(result.error.is_none(), "{:?}", result);
        assert_eq!(
            std::fs::read_to_string(path.join("tracked.txt")).unwrap(),
            "original\n"
        );
        assert!(path.join("staged.txt").exists());
        assert!(path.join("*[literal].txt").exists());
        let result = execute(prepare(row, "discard").unwrap(), "delete_new", "");
        assert!(result.error.is_none(), "{:?}", result);
        assert!(!path.join("staged.txt").exists());
        assert!(!path.join("*[literal].txt").exists());
        assert!(path.join("keep.ignored").exists());
    }
    #[test]
    fn new_file_contents_changing_after_preview_prevent_discard() {
        let (_tmp, _root, path, row) = fixture();
        let file = path.join("new.txt");
        std::fs::write(&file, "one").unwrap();
        let plan = prepare(row, "discard").unwrap();
        std::fs::write(&file, "two").unwrap();
        assert!(execute(plan, "delete_new", "").error.is_some());
        assert_eq!(std::fs::read_to_string(file).unwrap(), "two");
    }
    #[test]
    fn dirty_locked_and_main_worktrees_are_not_deleted() {
        let (_tmp, root, path, row) = fixture();
        std::fs::write(path.join("new"), "keep").unwrap();
        assert!(prepare(row.clone(), "delete").is_err());
        std::fs::remove_file(path.join("new")).unwrap();
        run(&root, &["worktree", "lock", path.to_str().unwrap()]);
        assert!(prepare(row.clone(), "delete").is_err());
        run(&root, &["worktree", "unlock", path.to_str().unwrap()]);
        let mut main = row.clone();
        main.directory = Some(root.to_str().unwrap().into());
        assert!(prepare(main, "delete").is_err());
        assert!(path.exists());
    }
    #[test]
    fn unpushed_commits_do_not_block_the_selected_delete_scope() {
        for mode in ["worktree", "branch"] {
            let (_tmp, root, path, row) = fixture();
            run(&path, &["branch", "--set-upstream-to=main", "feature"]);
            run(&path, &["commit", "--allow-empty", "-qm", "Unpushed"]);
            let head = git(&path, &["rev-parse", "HEAD"]).unwrap();
            let result = execute(prepare(row, "delete").unwrap(), mode, "");
            assert!(result.error.is_none(), "{:?}", result);
            assert!(!path.exists());
            assert!(root.exists());
            assert_eq!(
                git(&root, &["show-ref", "--verify", "refs/heads/feature"]).is_ok(),
                mode == "worktree"
            );
            if mode == "worktree" {
                assert_eq!(git(&root, &["rev-parse", "feature"]).unwrap(), head);
            }
        }
    }
    #[test]
    fn missing_registration_can_be_restored_or_removed_without_pruning_other_records() {
        for restore in [true, false] {
            let (_tmp, root, path, row) = fixture();
            std::fs::remove_dir_all(&path).unwrap();
            let result = if restore {
                execute(prepare(row, "create").unwrap(), "create", "")
            } else {
                execute(prepare(row, "delete").unwrap(), "registration", "")
            };
            assert!(result.error.is_none(), "{:?}", result);
            assert_eq!(path.is_dir(), restore);
            assert!(root.exists());
            assert_eq!(
                fresh_trees(&root).unwrap().len(),
                if restore { 2 } else { 1 }
            );
        }
    }
    #[test]
    fn a_folder_reappearing_after_preview_is_not_removed() {
        let (_tmp, _root, path, row) = fixture();
        std::fs::remove_dir_all(&path).unwrap();
        let plan = prepare(row, "delete").unwrap();
        std::fs::create_dir(&path).unwrap();
        std::fs::write(path.join("keep"), "private").unwrap();
        assert!(execute(plan, "registration", "").error.is_some());
        assert!(path.join("keep").exists());
    }
    #[test]
    fn create_fetches_exact_pr_reference_from_local_bare_origin() {
        let (tmp, root, _path, mut row) = fixture();
        let origin = tmp.path().join("origin.git");
        run(
            tmp.path(),
            &["init", "--bare", "-q", origin.to_str().unwrap()],
        );
        run(
            &root,
            &["remote", "add", "origin", origin.to_str().unwrap()],
        );
        run(&root, &["push", "origin", "HEAD:refs/pull/123/head"]);
        row.directory = None;
        row.id = "pr:123".into();
        row.branch = Some("from-pr".into());
        row.pull_requests = vec![crate::domain::repository_inventory::PullRequest {
            ci: None,
            authored_by_viewer: Some(true),
            number: 123,
            title: "PR".into(),
            url: "https://github.com/example/demo/pull/123".into(),
            branch: "from-pr".into(),
            head_repository: "example/demo".into(),
            base: "main".into(),
            draft: false,
            state: "open".into(),
            head: run(&root, &["rev-parse", "HEAD"]).trim().into(),
            details: None,
        }];
        let plan = prepare(row, "create").unwrap();
        let path = PathBuf::from(&plan.view.path);
        let result = execute(plan, "create", "");
        assert!(result.error.is_none(), "{:?}", result);
        assert_eq!(
            run(&path, &["symbolic-ref", "--short", "HEAD"]).trim(),
            "from-pr"
        );
        assert!(path.join("tracked.txt").exists());
    }
    #[test]
    fn unoffered_options_never_mutate_the_repository() {
        let (_tmp, _root, path, row) = fixture();
        let plan = prepare(row, "delete").unwrap();
        assert!(execute(plan, "remote", "").error.is_some());
        assert!(path.is_dir());
        assert!(
            serde_json::from_value::<crate::domain::repository_action::Request>(
                serde_json::json!({"action":"confirm","id":"fake","option":"branch","path":"/"})
            )
            .is_err()
        );
    }
}

#[cfg(test)]
mod lease_tests {
    use super::*;
    #[test]
    fn changed_origin_lease_blocks_all_deletion_before_local_files_are_removed() {
        let tmp = tempfile::tempdir().unwrap();
        let root = tmp.path().join("main");
        let linked = tmp.path().join("linked");
        let bare = tmp.path().join("origin.git");
        std::fs::create_dir(&root).unwrap();
        let run = |path: &Path, args: &[&str]| git(path, args).unwrap();
        run(&root, &["init", "-q", "-b", "main"]);
        run(&root, &["config", "user.name", "Test"]);
        run(&root, &["config", "user.email", "test@example.invalid"]);
        run(&root, &["commit", "--allow-empty", "-qm", "Initial"]);
        run(
            tmp.path(),
            &["init", "--bare", "-q", bare.to_str().unwrap()],
        );
        run(&root, &["remote", "add", "origin", bare.to_str().unwrap()]);
        run(
            &root,
            &[
                "worktree",
                "add",
                "-qb",
                "feature",
                linked.to_str().unwrap(),
            ],
        );
        run(&linked, &["push", "-u", "origin", "feature"]);
        let root = root.canonicalize().unwrap();
        let linked = linked.canonicalize().unwrap();
        let row = Candidate {
            id: "wt".into(),
            kind: "worktree".into(),
            title: "feature".into(),
            repository: root.to_str().unwrap().into(),
            repository_name: "main".into(),
            directory: Some(linked.to_str().unwrap().into()),
            branch: Some("feature".into()),
            saved_session: None,
            worktree: None,
            pull_requests: vec![],
            error: None,
        };
        let plan = prepare(row, "delete").unwrap();
        assert!(plan.view.choices.iter().any(|c| c.id == "remote"));
        let next = run(
            &root,
            &[
                "commit-tree",
                "HEAD^{tree}",
                "-p",
                "HEAD",
                "-m",
                "Concurrent origin update",
            ],
        );
        run(
            &root,
            &[
                "push",
                "origin",
                &format!("{}:refs/heads/feature", next.trim()),
            ],
        );
        let result = execute(plan, "remote", "");
        assert!(result.error.is_some());
        assert!(result.completed.is_empty());
        assert!(linked.is_dir());
        assert!(git(&root, &["show-ref", "--verify", "refs/heads/feature"]).is_ok());
    }
}
