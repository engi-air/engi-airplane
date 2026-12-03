//! On-demand patches for changed worktree files, without CLI or external diff drivers.
use anyhow::{Context, Result, ensure};
use git2::{Delta, DiffOptions, ErrorCode, Patch};
use serde::{Deserialize, Serialize};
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
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct Listing {
    directory: String,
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
}

pub(crate) fn read(directory: &Path, selected: Option<&str>, source: Source) -> Result<Listing> {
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
        })
    } else {
        None
    };
    files.sort_by(|left, right| left.path.cmp(&right.path));
    Ok(Listing {
        directory: workdir.to_string_lossy().into_owned(),
        files,
        selected: selection,
    })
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
