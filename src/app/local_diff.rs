//! On-demand patches for changed worktree files, without CLI or external diff drivers.
use anyhow::{Context, Result, ensure};
use git2::{Delta, DiffOptions, ErrorCode, Patch};
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use std::path::Path;

const MAX_FILES: usize = 20_000;
const FILE_LIMIT: u64 = 4 * 1024 * 1024;
const PATCH_LIMIT: usize = 2 * 1024 * 1024;

#[derive(Clone, Copy, Debug, Default, Deserialize)]
#[serde(rename_all = "snake_case")]
pub(crate) enum Source {
    #[default]
    All,
    Staged,
    Unstaged,
    Branch,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct Listing {
    directory: String,
    base: Option<String>,
    bases: Vec<String>,
    files: Vec<File>,
    selected: Option<Selection>,
}
#[derive(Serialize)]
struct File {
    path: String,
    status: &'static str,
}
#[derive(Serialize)]
struct Selection {
    path: String,
    patch: Option<String>,
    notice: Option<&'static str>,
    #[serde(skip_serializing_if = "Option::is_none")]
    revision: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    files: Option<FullFiles>,
    #[serde(
        rename = "trailingContextLines",
        skip_serializing_if = "Option::is_none"
    )]
    trailing_context_lines: Option<usize>,
}
#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct FullFiles {
    old_file: Option<FullFile>,
    new_file: Option<FullFile>,
}
#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct FullFile {
    name: String,
    contents: String,
    cache_key: String,
}

pub(crate) fn read(directory: &Path, selected: Option<&str>, source: Source) -> Result<Listing> {
    read_comparison(directory, selected, source, None)
}

pub(crate) fn read_comparison(directory: &Path, selected: Option<&str>, source: Source, base: Option<&str>) -> Result<Listing> {
    read_inner(directory, selected, source, base, None)
}

pub(crate) fn contents(
    directory: &Path,
    file: &str,
    source: Source,
    revision: &str,
) -> Result<FullFiles> {
    contents_comparison(directory, file, source, None, revision)
}

pub(crate) fn contents_comparison(directory: &Path, file: &str, source: Source, base: Option<&str>, revision: &str) -> Result<FullFiles> {
    ensure!(
        revision.len() == 64 && revision.bytes().all(|byte| byte.is_ascii_hexdigit()),
        "Invalid diff revision"
    );
    read_inner(directory, Some(file), source, base, Some(revision))?
        .selected
        .and_then(|selection| selection.files)
        .context("This file no longer has matching changes. Refresh local changes.")
}

fn read_inner(
    directory: &Path,
    selected: Option<&str>,
    source: Source,
    base: Option<&str>,
    revision: Option<&str>,
) -> Result<Listing> {
    ensure!(
        selected.is_none_or(|path| path.len() <= 4096 && !path.contains('\0')),
        "Invalid diff file"
    );
    let repo = super::local_git::open(directory)?;
    let workdir = repo.workdir().context("Repository has no working tree")?;
    let head = match repo.head() {
        Ok(head) => Some(head.peel_to_tree()?),
        Err(error) if matches!(error.code(), ErrorCode::UnbornBranch | ErrorCode::NotFound) => None,
        Err(error) => return Err(error.into()),
    };
    let mut bases = repo.branches(None)?.filter_map(|entry| {
        let (branch, _) = entry.ok()?;
        let name = branch.name().ok()??;
        (!name.ends_with("/HEAD")).then(|| name.to_owned())
    }).collect::<Vec<_>>();
    bases.sort();
    bases.dedup();
    let mut resolved_base = None;
    let branch_tree = if matches!(source, Source::Branch) {
        let name = base.filter(|base| !base.is_empty()).map(str::to_owned)
            .or_else(|| repo.find_reference("refs/remotes/origin/HEAD").ok()
                .and_then(|reference| reference.symbolic_target().ok().flatten().map(|target| target.trim_start_matches("refs/remotes/").to_owned())))
            .or_else(|| ["origin/main", "origin/master", "main", "master"].into_iter()
                .find(|name| bases.iter().any(|base| base == name)).map(str::to_owned))
            .context("Select a base branch to compare changes.")?;
        ensure!(name.len() <= 1024 && !name.contains('\0'), "Invalid base branch");
        // PR branch names refer to the target repository's remote tracking ref.
        // Prefer that ref over a potentially stale local branch of the same name.
        let reference = repo.find_reference(&format!("refs/remotes/origin/{name}"))
            .or_else(|_| repo.find_reference(&format!("refs/remotes/{name}")))
            .or_else(|_| repo.find_reference(&format!("refs/heads/{name}")))
            .with_context(|| format!("Base branch {name} is not available locally. Fetch it and refresh."))?;
        let base_commit = reference.peel_to_commit()?;
        let head_commit = repo.head()?.peel_to_commit()?;
        let ancestor = repo.merge_base(head_commit.id(), base_commit.id())
            .context("The base branch and current branch have no common ancestor.")?;
        resolved_base = Some(name);
        Some(repo.find_commit(ancestor)?.tree()?)
    } else { None };
    let mut options = DiffOptions::new();
    options
        .update_index(false)
        .include_typechange(true)
        .include_untracked(true)
        .recurse_untracked_dirs(true)
        .show_untracked_content(true)
        .max_size(FILE_LIMIT as i64);
    let diff = match source {
        Source::All => repo.diff_tree_to_workdir_with_index(head.as_ref(), Some(&mut options))?,
        Source::Branch => repo.diff_tree_to_workdir_with_index(branch_tree.as_ref(), Some(&mut options))?,
        Source::Staged => repo.diff_tree_to_index(head.as_ref(), None, Some(&mut options))?,
        Source::Unstaged => repo.diff_index_to_workdir(None, Some(&mut options))?,
    };
    ensure!(
        diff.deltas().len() <= MAX_FILES,
        "Too many changed files to display"
    );
    let mut files = Vec::new();
    let mut selected_index = None;
    for (index, delta) in diff.deltas().enumerate() {
        let path = delta
            .new_file()
            .path()
            .or(delta.old_file().path())
            .and_then(Path::to_str)
            .context("Changed file has a non-Unicode path")?
            .to_owned();
        if selected == Some(path.as_str()) {
            selected_index = Some(index);
        }
        files.push(File {
            path,
            status: match delta.status() {
                Delta::Added | Delta::Untracked => "A",
                Delta::Deleted => "D",
                Delta::Renamed => "R",
                Delta::Typechange => "T",
                Delta::Conflicted => "U",
                _ => "M",
            },
        });
    }
    // A staged edit can be undone only in the working copy. Keep that file in
    // the combined tree even when its net patch against HEAD is empty.
    if matches!(source, Source::All) {
        let mut options = git2::StatusOptions::new();
        options
            .include_untracked(true)
            .recurse_untracked_dirs(true)
            .update_index(false);
        let status = repo.statuses(Some(&mut options))?;
        ensure!(
            status.len() <= MAX_FILES,
            "Too many changed files to display"
        );
        let mut known = files
            .iter()
            .map(|file| file.path.clone())
            .collect::<std::collections::HashSet<_>>();
        for entry in status.iter() {
            let path = entry
                .path()
                .context("Changed file has a non-Unicode path")?;
            if known.insert(path.to_owned()) {
                files.push(File {
                    path: path.into(),
                    status: "M",
                });
            }
        }
    }
    let selection = if let (Some(path), Some(index)) = (selected, selected_index) {
        let delta = diff.get_delta(index).context("Changed file disappeared")?;
        let too_large = [delta.old_file(), delta.new_file()]
            .iter()
            .any(|file| file.size() > FILE_LIMIT);
        let mut selection = Selection {
            path: path.into(),
            patch: None,
            notice: None,
            revision: None,
            files: None,
            trailing_context_lines: None,
        };
        if too_large {
            selection.notice = Some("This file is too large to preview.");
        } else if let Some(mut patch) = Patch::from_diff(&diff, index)? {
            let (context, added, removed) = patch.line_stats()?;
            if patch.size(true, true, true) > PATCH_LIMIT || context + added + removed > 20_000 {
                selection.notice = Some("This diff is too large to preview.");
            } else if patch.delta().flags().contains(git2::DiffFlags::BINARY) {
                selection.notice = Some("Binary file. No text preview available.");
            } else if patch.num_hunks() == 0 {
                selection.notice = Some("No text changes. File mode or metadata changed.");
            } else {
                let buffer = patch.to_buf()?;
                ensure!(
                    buffer.len() <= PATCH_LIMIT,
                    "This diff is too large to preview"
                );
                let mut digest = Sha256::new();
                digest.update(&buffer[..]);
                digest.update(patch.delta().old_file().id().as_bytes());
                digest.update(patch.delta().new_file().id().as_bytes());
                let patch_revision = format!("{:x}", digest.finalize());
                if let Some(expected) = revision {
                    ensure!(
                        expected == patch_revision,
                        "The file changed. Refresh local changes before expanding context."
                    );
                }
                // The patch omits unchanged EOF context. Count it now for the
                // selected file, using the same verified versions as expansion,
                // but keep their contents out of the initial response.
                let delta = patch.delta();
                let old_file = blob_contents(&repo, delta.old_file())?;
                let new_file = if matches!(source, Source::Staged) {
                    blob_contents(&repo, delta.new_file())?
                } else {
                    worktree_contents(workdir, delta.new_file())?
                };
                let (last_hunk, _) = patch.hunk(patch.num_hunks() - 1)?;
                let old_end = hunk_end(last_hunk.old_start(), last_hunk.old_lines());
                let new_end = hunk_end(last_hunk.new_start(), last_hunk.new_lines());
                let old_remaining = line_count(old_file.as_ref()).saturating_sub(old_end);
                let new_remaining = line_count(new_file.as_ref()).saturating_sub(new_end);
                ensure!(
                    old_remaining == new_remaining,
                    "File context does not match the patch. Refresh local changes."
                );
                selection.trailing_context_lines = Some(new_remaining);
                if revision.is_some() {
                    selection.files = Some(FullFiles { old_file, new_file });
                }
                selection.revision = Some(patch_revision);
                selection.patch = Some(String::from_utf8_lossy(&buffer).into_owned());
            }
        } else {
            selection.notice = Some("Binary file. No text preview available.");
        }
        Some(selection)
    } else if let Some(path) = selected.filter(|path| files.iter().any(|file| file.path == *path)) {
        Some(Selection {
            path: path.into(),
            patch: None,
            notice: Some(
                "No net changes against HEAD. Select Staged or Unstaged to inspect the separate changes.",
            ),
            revision: None,
            files: None,
            trailing_context_lines: None,
        })
    } else {
        None
    };
    files.sort_by(|left, right| left.path.cmp(&right.path));
    Ok(Listing {
        directory: workdir.to_string_lossy().into_owned(),
        base: resolved_base,
        bases,
        files,
        selected: selection,
    })
}

fn hunk_end(start: u32, lines: u32) -> usize {
    start as usize + lines as usize - usize::from(lines > 0)
}

fn line_count(file: Option<&FullFile>) -> usize {
    let Some(file) = file else { return 0 };
    file.contents.bytes().filter(|byte| *byte == b'\n').count()
        + usize::from(!file.contents.is_empty() && !file.contents.ends_with('\n'))
}

fn full_file(file: git2::DiffFile<'_>, bytes: &[u8]) -> Result<FullFile> {
    ensure!(
        bytes.len() as u64 <= FILE_LIMIT,
        "This file is too large to expand"
    );
    ensure!(
        !bytes.iter().take(8000).any(|byte| *byte == 0),
        "Binary context cannot be expanded"
    );
    let mut oid = git2::Oid::hash_object(git2::ObjectType::Blob, bytes)?;
    let normalized;
    let bytes =
        if file.is_valid_id() && oid != file.id() && bytes.windows(2).any(|pair| pair == b"\r\n") {
            // libgit2 can apply its built-in CRLF normalization while producing a
            // patch. Accept that exact canonical blob, never an unchecked version.
            normalized = bytes
                .iter()
                .enumerate()
                .filter_map(|(index, byte)| {
                    if *byte == b'\r' && bytes.get(index + 1) == Some(&b'\n') {
                        None
                    } else {
                        Some(*byte)
                    }
                })
                .collect::<Vec<_>>();
            oid = git2::Oid::hash_object(git2::ObjectType::Blob, &normalized)?;
            normalized.as_slice()
        } else {
            bytes
        };
    ensure!(
        file.is_valid_id() && oid == file.id(),
        "The file changed. Refresh local changes before expanding context."
    );
    Ok(FullFile {
        name: file
            .path()
            .and_then(Path::to_str)
            .context("Invalid diff path")?
            .to_owned(),
        contents: String::from_utf8_lossy(bytes).into_owned(),
        cache_key: oid.to_string(),
    })
}

fn blob_contents(repo: &git2::Repository, file: git2::DiffFile<'_>) -> Result<Option<FullFile>> {
    if file.id().is_zero() {
        return Ok(None);
    }
    let (size, kind) = repo.odb()?.read_header(file.id())?;
    ensure!(
        kind == git2::ObjectType::Blob,
        "Submodule context cannot be expanded"
    );
    ensure!(
        size as u64 <= FILE_LIMIT,
        "This file is too large to expand"
    );
    let blob = repo.find_blob(file.id())?;
    Ok(Some(full_file(file, blob.content())?))
}

fn worktree_contents(root: &Path, file: git2::DiffFile<'_>) -> Result<Option<FullFile>> {
    use std::{
        ffi::CString,
        io::Read,
        os::{
            fd::{AsRawFd, FromRawFd},
            unix::ffi::OsStrExt,
        },
        path::Component,
    };
    if !file.exists() {
        return Ok(None);
    }
    ensure!(
        file.mode() != git2::FileMode::Commit,
        "Submodule context cannot be expanded"
    );
    let path = file.path().context("Invalid diff path")?;
    let mut parts = path.components().peekable();
    let mut directory = std::fs::File::open(root)?;
    while let Some(part) = parts.next() {
        let Component::Normal(name) = part else {
            anyhow::bail!("Invalid diff path")
        };
        let name = CString::new(name.as_bytes())?;
        if parts.peek().is_none() {
            let bytes = if file.mode() == git2::FileMode::Link {
                let mut bytes = vec![0; FILE_LIMIT as usize + 1];
                // readlinkat returns the link itself; it never follows its target.
                let length = unsafe {
                    libc::readlinkat(
                        directory.as_raw_fd(),
                        name.as_ptr(),
                        bytes.as_mut_ptr().cast(),
                        bytes.len(),
                    )
                };
                ensure!(length >= 0, "Could not read the changed symlink");
                bytes.truncate(length as usize);
                bytes
            } else {
                // Anchor every component to a directory FD. A raced symlink must
                // never turn a repository-relative request into an external read.
                let fd = unsafe {
                    libc::openat(
                        directory.as_raw_fd(),
                        name.as_ptr(),
                        libc::O_RDONLY | libc::O_NOFOLLOW | libc::O_NONBLOCK | libc::O_CLOEXEC,
                    )
                };
                ensure!(fd >= 0, "Could not read the changed file");
                let input = unsafe { std::fs::File::from_raw_fd(fd) };
                ensure!(
                    input.metadata()?.is_file(),
                    "Changed file is not a regular file"
                );
                ensure!(
                    input.metadata()?.len() <= FILE_LIMIT,
                    "This file is too large to expand"
                );
                let mut bytes = Vec::new();
                input.take(FILE_LIMIT + 1).read_to_end(&mut bytes)?;
                bytes
            };
            return Ok(Some(full_file(file, &bytes)?));
        }
        let fd = unsafe {
            libc::openat(
                directory.as_raw_fd(),
                name.as_ptr(),
                libc::O_RDONLY | libc::O_DIRECTORY | libc::O_NOFOLLOW | libc::O_CLOEXEC,
            )
        };
        ensure!(fd >= 0, "Changed file directory is unavailable");
        directory = unsafe { std::fs::File::from_raw_fd(fd) };
    }
    anyhow::bail!("Invalid diff path")
}

#[cfg(test)]
mod tests {
    use super::*;
    use git2::{Repository, Signature};
    fn commit(repo: &Repository) {
        let mut index = repo.index().unwrap();
        index
            .add_all(["*"], git2::IndexAddOption::DEFAULT, None)
            .unwrap();
        index.write().unwrap();
        let tree = repo.find_tree(index.write_tree().unwrap()).unwrap();
        let signature = Signature::now("Test", "test@example.invalid").unwrap();
        repo.commit(Some("HEAD"), &signature, &signature, "base", &tree, &[])
            .unwrap();
    }
    #[test]
    fn branch_changes_use_the_common_ancestor_and_include_working_changes() {
        let directory = tempfile::tempdir().unwrap();
        let repo = Repository::init(directory.path()).unwrap();
        let path = directory.path().join("file.txt");
        std::fs::write(&path, "base\n").unwrap();
        commit(&repo);
        let ancestor = repo.head().unwrap().peel_to_commit().unwrap();
        repo.branch("target", &ancestor, false).unwrap();
        let commit_edit = |text: &str| {
            std::fs::write(&path, text).unwrap();
            let mut index = repo.index().unwrap();
            index.add_path(Path::new("file.txt")).unwrap();
            index.write().unwrap();
            let tree = repo.find_tree(index.write_tree().unwrap()).unwrap();
            let parent = repo.head().unwrap().peel_to_commit().unwrap();
            let signature = Signature::now("Test", "test@example.invalid").unwrap();
            repo.commit(Some("HEAD"), &signature, &signature, "edit", &tree, &[&parent]).unwrap()
        };
        let feature = commit_edit("committed\n");
        // Advance the target independently: its new content must not leak into
        // the PR diff, which is measured from the common ancestor.
        repo.set_head("refs/heads/target").unwrap();
        commit_edit("target only\n");
        repo.set_head_detached(feature).unwrap();
        std::fs::write(&path, "staged\n").unwrap();
        let mut index = repo.index().unwrap();
        index.add_path(Path::new("file.txt")).unwrap();
        index.write().unwrap();
        std::fs::write(&path, "working\n").unwrap();
        std::fs::write(directory.path().join("new.txt"), "untracked\n").unwrap();
        let listing = read_comparison(directory.path(), Some("file.txt"), Source::Branch, Some("target")).unwrap();
        assert_eq!(listing.base.as_deref(), Some("target"));
        assert!(listing.files.iter().any(|file| file.path == "new.txt" && file.status == "A"));
        let selected = listing.selected.unwrap();
        let patch = selected.patch.unwrap();
        assert!(patch.contains("-base\n") && patch.contains("+working\n"));
        assert!(!patch.contains("target only"));
        let files = contents_comparison(directory.path(), "file.txt", Source::Branch, Some("target"), &selected.revision.unwrap()).unwrap();
        assert_eq!(files.old_file.unwrap().contents, "base\n");
        assert_eq!(files.new_file.unwrap().contents, "working\n");
        assert!(read_comparison(directory.path(), None, Source::Branch, Some("missing")).is_err());
    }

    #[test]
    fn full_context_uses_the_matching_head_index_and_worktree_versions() {
        let directory = tempfile::tempdir().unwrap();
        let repo = Repository::init(directory.path()).unwrap();
        let base = (1..=100)
            .map(|line| format!("base {line}\n"))
            .collect::<String>();
        std::fs::write(directory.path().join("file.txt"), &base).unwrap();
        commit(&repo);
        let staged = base.replace("base 50\n", "staged 50\n");
        std::fs::write(directory.path().join("file.txt"), &staged).unwrap();
        let mut index = repo.index().unwrap();
        index.add_path(Path::new("file.txt")).unwrap();
        index.write().unwrap();
        let working = staged.replace("base 70\n", "working 70\n");
        std::fs::write(directory.path().join("file.txt"), &working).unwrap();
        for (source, old, new, trailing) in [
            (Source::All, &base, &working, 27),
            (Source::Staged, &base, &staged, 47),
            (Source::Unstaged, &staged, &working, 27),
        ] {
            let selected = read(directory.path(), Some("file.txt"), source)
                .unwrap()
                .selected
                .unwrap();
            assert!(!selected.patch.as_ref().unwrap().contains("base 1\n"));
            assert_eq!(selected.trailing_context_lines, Some(trailing));
            assert!(selected.files.is_none());
            let full = contents(
                directory.path(),
                "file.txt",
                source,
                &selected.revision.unwrap(),
            )
            .unwrap();
            assert_eq!(full.old_file.unwrap().contents, *old);
            assert_eq!(full.new_file.unwrap().contents, *new);
        }
        let revision = read(directory.path(), Some("file.txt"), Source::All)
            .unwrap()
            .selected
            .unwrap()
            .revision
            .unwrap();
        std::fs::write(
            directory.path().join("file.txt"),
            working.replace("base 1\n", "changed while open\n"),
        )
        .unwrap();
        let error = contents(directory.path(), "file.txt", Source::All, &revision)
            .err()
            .unwrap()
            .to_string();
        assert!(error.contains("file changed"));
        assert!(contents(directory.path(), "../file.txt", Source::All, &revision).is_err());
    }

    #[test]
    fn trailing_context_is_known_before_loading_even_without_final_newline() {
        for (ending, final_newline) in [("\n", true), ("\n", false), ("\r\n", true)] {
            let directory = tempfile::tempdir().unwrap();
            let repo = Repository::init(directory.path()).unwrap();
            let mut base = (1..=30)
                .map(|line| format!("line {line}{ending}"))
                .collect::<String>();
            if !final_newline {
                base.truncate(base.len() - ending.len());
            }
            std::fs::write(directory.path().join("file.txt"), &base).unwrap();
            commit(&repo);
            for (line, expected) in [(10, 17), (30, 0)] {
                let changed = base.replace(&format!("line {line}"), "changed");
                std::fs::write(directory.path().join("file.txt"), &changed).unwrap();
                let selected = read(directory.path(), Some("file.txt"), Source::All)
                    .unwrap_or_else(|error| {
                        panic!("ending={ending:?}, final={final_newline}, line={line}: {error}")
                    })
                    .selected
                    .unwrap();
                assert_eq!(selected.trailing_context_lines, Some(expected));
                assert!(selected.files.is_none());
                let full = contents(
                    directory.path(),
                    "file.txt",
                    Source::All,
                    selected.revision.as_ref().unwrap(),
                )
                .unwrap();
                assert_eq!(
                    full.new_file.unwrap().contents.replace("\r\n", "\n"),
                    changed.replace("\r\n", "\n")
                );
            }
        }
    }

    #[test]
    fn full_context_does_not_follow_symlinks_or_require_a_committed_new_file() {
        use std::os::unix::fs::symlink;
        let directory = tempfile::tempdir().unwrap();
        git2::Repository::init(directory.path()).unwrap();
        let outside = tempfile::tempdir().unwrap();
        std::fs::write(outside.path().join("secret"), "not the symlink contents").unwrap();
        symlink(outside.path().join("secret"), directory.path().join("link")).unwrap();
        let selected = read(directory.path(), Some("link"), Source::All)
            .unwrap()
            .selected
            .unwrap();
        let full = contents(
            directory.path(),
            "link",
            Source::All,
            &selected.revision.unwrap(),
        )
        .unwrap();
        assert!(full.old_file.is_none());
        assert_eq!(
            full.new_file.unwrap().contents,
            outside.path().join("secret").to_str().unwrap()
        );
        assert!(
            contents(
                directory.path(),
                outside.path().join("secret").to_str().unwrap(),
                Source::All,
                &"0".repeat(64)
            )
            .is_err()
        );
    }

    #[test]
    fn includes_only_uncommitted_staged_unstaged_and_new_files() {
        let directory = tempfile::tempdir().unwrap();
        let repo = Repository::init(directory.path()).unwrap();
        for name in ["staged", "edited", "deleted", "clean"] {
            std::fs::write(directory.path().join(name), "before\n").unwrap();
        }
        commit(&repo);
        std::fs::write(directory.path().join("staged"), "staged change\n").unwrap();
        let mut index = repo.index().unwrap();
        index.add_path(Path::new("staged")).unwrap();
        index.write().unwrap();
        std::fs::write(directory.path().join("edited"), "после\n").unwrap();
        std::fs::remove_file(directory.path().join("deleted")).unwrap();
        std::fs::write(directory.path().join("new"), "new file\n").unwrap();
        let result = read(directory.path(), Some("edited"), Source::All).unwrap();
        assert_eq!(
            result
                .files
                .iter()
                .map(|file| file.path.as_str())
                .collect::<Vec<_>>(),
            ["deleted", "edited", "new", "staged"]
        );
        assert!(result.selected.unwrap().patch.unwrap().contains("+после\n"));
        assert!(
            read(directory.path(), Some("new"), Source::All)
                .unwrap()
                .selected
                .unwrap()
                .patch
                .unwrap()
                .contains("+new file\n")
        );
        assert!(
            read(directory.path(), Some("../../etc/passwd"), Source::All)
                .unwrap()
                .selected
                .is_none()
        );
        assert!(
            read(directory.path(), Some(".git/config"), Source::All)
                .unwrap()
                .selected
                .is_none()
        );
    }
    #[test]
    fn staged_and_unstaged_changes_remain_visible_when_they_cancel_out() {
        let directory = tempfile::tempdir().unwrap();
        let repo = Repository::init(directory.path()).unwrap();
        std::fs::write(directory.path().join("file"), "base\n").unwrap();
        commit(&repo);
        std::fs::write(directory.path().join("file"), "staged\n").unwrap();
        let mut index = repo.index().unwrap();
        index.add_path(Path::new("file")).unwrap();
        index.write().unwrap();
        let before = std::fs::read(repo.path().join("index")).unwrap();
        std::fs::write(directory.path().join("file"), "base\n").unwrap();
        let combined = read(directory.path(), Some("file"), Source::All).unwrap();
        assert_eq!(combined.files.len(), 1);
        assert!(combined.selected.unwrap().notice.is_some());
        let staged = read(directory.path(), Some("file"), Source::Staged).unwrap();
        assert!(staged.selected.unwrap().patch.unwrap().contains("+staged"));
        let unstaged = read(directory.path(), Some("file"), Source::Unstaged).unwrap();
        assert!(unstaged.selected.unwrap().patch.unwrap().contains("+base"));
        assert_eq!(before, std::fs::read(repo.path().join("index")).unwrap());
    }
    #[test]
    fn supports_unborn_repositories_binary_files_and_ignores_external_drivers() {
        let directory = tempfile::tempdir().unwrap();
        let repo = Repository::init(directory.path()).unwrap();
        repo.config()
            .unwrap()
            .set_str("diff.external", "touch SHOULD_NOT_EXIST")
            .unwrap();
        std::fs::write(directory.path().join("binary"), b"a\0b").unwrap();
        std::fs::write(directory.path().join("text"), "hello\n").unwrap();
        let result = read(directory.path(), Some("binary"), Source::All).unwrap();
        assert_eq!(result.files.len(), 2);
        assert!(result.selected.unwrap().notice.unwrap().contains("Binary"));
        assert!(!directory.path().join("SHOULD_NOT_EXIST").exists());
        assert!(
            read(directory.path(), Some("text"), Source::All)
                .unwrap()
                .selected
                .unwrap()
                .patch
                .unwrap()
                .contains("+hello")
        );
    }
}
