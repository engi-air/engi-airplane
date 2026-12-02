//! Read-only metadata lookup for dormant sessions; never starts/resumes a thread.
use crate::domain::repository_inventory::{SavedSession, Worktree};
use anyhow::{Context, Result};
use rusqlite::{Connection, OpenFlags};
use std::{
    collections::HashMap,
    path::{Path, PathBuf},
    time::Duration,
};

pub(crate) fn find(trees: &[Worktree]) -> Result<Vec<SavedSession>> {
    let home = crate::app::core::codex_home();
    if !home.is_dir() || trees.is_empty() {
        return Ok(Vec::new());
    }
    let mut databases: Vec<_> = std::fs::read_dir(home)?
        .flatten()
        .filter_map(|entry| {
            let path = entry.path();
            let version = path
                .file_name()?
                .to_str()?
                .strip_prefix("state_")?
                .strip_suffix(".sqlite")?
                .parse::<u32>()
                .ok()?;
            Some((version, path))
        })
        .collect();
    databases.sort_by_key(|(v, _)| std::cmp::Reverse(*v));
    let mut error = None;
    for (_, path) in databases {
        match read(&path, trees) {
            Ok(rows) => return Ok(rows),
            Err(e) => error = Some(e),
        }
    }
    match error {
        Some(e) => Err(e),
        None => Ok(Vec::new()),
    }
}
fn read(path: &Path, trees: &[Worktree]) -> Result<Vec<SavedSession>> {
    let db = Connection::open_with_flags(
        path,
        OpenFlags::SQLITE_OPEN_READ_ONLY | OpenFlags::SQLITE_OPEN_NO_MUTEX,
    )?;
    db.busy_timeout(Duration::from_millis(150))?;
    let columns = db
        .prepare("PRAGMA table_info(threads)")?
        .query_map([], |row| row.get::<_, String>(1))?
        .collect::<rusqlite::Result<Vec<_>>>()?;
    let has = |name: &str| columns.iter().any(|s| s == name);
    anyhow::ensure!(
        has("id") && has("cwd") && has("title"),
        "Unsupported Codex session index"
    );
    let title = if has("name") {
        "COALESCE(NULLIF(TRIM(name),''),title,'Untitled')"
    } else {
        "COALESCE(title,'Untitled')"
    };
    let updated = if has("updated_at_ms") && has("updated_at") {
        "COALESCE(updated_at_ms / 1000,updated_at,0)"
    } else if has("updated_at") {
        "COALESCE(updated_at,0)"
    } else {
        "0"
    };
    let branch = if has("git_branch") {
        "NULLIF(git_branch,'')"
    } else {
        "NULL"
    };
    let archived = if has("archived") {
        "AND archived = 0"
    } else {
        ""
    };
    let sql = format!(
        "SELECT id,{title},{branch},{updated} AS updated,cwd FROM threads WHERE cwd IS NOT NULL {archived} ORDER BY updated DESC,id"
    );
    let mut statement = db.prepare(&sql)?;
    let rows = statement.query_map([], |row| {
        Ok(SavedSession {
            id: row.get(0)?,
            title: row.get(1)?,
            directory: row.get(4)?,
            branch: row.get(2)?,
            updated_at: row.get(3)?,
        })
    })?;
    let roots: Vec<_> = trees
        .iter()
        .map(|tree| (tree, resolved(Path::new(&tree.path))))
        .collect();
    let mut directories = HashMap::new();
    let mut counts = HashMap::<&str, usize>::new();
    let mut result = Vec::new();
    for row in rows {
        let mut row = row.context("Could not read saved session metadata")?;
        let directory = directories
            .entry(row.directory.clone())
            .or_insert_with(|| resolved(Path::new(&row.directory)));
        let Some((tree, _)) = roots
            .iter()
            .filter(|(_, root)| directory.starts_with(root))
            .max_by_key(|(_, root)| root.components().count())
        else {
            continue;
        };
        let count = counts.entry(&tree.path).or_default();
        if *count >= 20
            || row.id.len() > 1024
            || row.title.len() > 4096
            || result.iter().any(|saved: &SavedSession| saved.id == row.id)
        {
            continue;
        }
        row.directory = tree.path.clone();
        result.push(row);
        *count += 1;
    }
    Ok(result)
}
// Resolve aliases even when the worktree itself has already been removed.
fn resolved(path: &Path) -> PathBuf {
    for parent in path.ancestors() {
        if let Ok(root) = parent.canonicalize() {
            return root.join(path.strip_prefix(parent).unwrap());
        }
    }
    path.to_owned()
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn metadata_matches_aliases_and_keeps_removed_worktree_paths() {
        use std::os::unix::fs::symlink;
        let tmp = tempfile::tempdir().unwrap();
        let root = tmp.path().join("workspace");
        std::fs::create_dir(&root).unwrap();
        let alias = tmp.path().join("alias");
        symlink(&root, &alias).unwrap();
        let tree = Worktree {
            path: root.join("removed").to_string_lossy().into_owned(),
            available: Some(false),
            prunable: None,
            local: None,
            branch: Some("renamed".into()),
            head: String::new(),
            locked: false,
        };
        let path = tmp.path().join("state.sqlite");
        let db = Connection::open(&path).unwrap();
        db.execute_batch("CREATE TABLE threads(id TEXT,title TEXT,cwd TEXT,git_branch TEXT,updated_at INT,archived INT)").unwrap();
        db.execute(
            "INSERT INTO threads VALUES('saved','Saved task',?1,'old-branch',1,0)",
            [alias.join("removed/src").to_string_lossy().as_ref()],
        )
        .unwrap();
        drop(db);
        let rows = read(&path, std::slice::from_ref(&tree)).unwrap();
        assert_eq!(rows.len(), 1);
        assert_eq!(rows[0].id, "saved");
        assert_eq!(rows[0].directory, tree.path);
    }

    #[test]
    fn saved_metadata_is_scoped_to_worktrees_and_ignores_archived_threads() {
        let tmp = tempfile::tempdir().unwrap();
        let path = tmp.path().join("state.sqlite");
        let db = Connection::open(&path).unwrap();
        db.execute_batch("CREATE TABLE threads(id TEXT,title TEXT,cwd TEXT,git_branch TEXT,updated_at INT,archived INT); INSERT INTO threads VALUES('old','Earlier','/work','feature',1,0),('new','Latest','/work','feature',2,0),('archived','Hidden','/work','feature',3,1),('other','Other','/elsewhere','main',4,0);").unwrap();
        drop(db);
        let rows = read(
            &path,
            &[Worktree {
                available: None,
                prunable: None,
                local: None,
                path: "/work".into(),
                branch: Some("feature".into()),
                head: String::new(),
                locked: false,
            }],
        )
        .unwrap();
        assert_eq!(rows.len(), 2);
        assert_eq!(rows[0].id, "new");
        assert_eq!(rows[0].branch.as_deref(), Some("feature"));
    }
}
