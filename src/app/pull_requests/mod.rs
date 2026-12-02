//! Read-only GitHub/Git inspection. The monitor owns caching and refresh admission.
pub(crate) mod github;
pub(crate) mod graphql;
#[cfg(test)]
mod tests;
use crate::domain::pull_request::{LocalDiff, PullRequest, Repository, Review, Status};
use anyhow::{Context, Result};
use serde_json::Value;
use std::{
    collections::HashMap,
    path::Path,
    time::{Duration, Instant},
};

fn git(directory: &Path, args: &[&str]) -> Result<String> {
    let mut command = std::process::Command::new("git");
    command
        .arg("-C")
        .arg(directory)
        .args(args)
        .env("GIT_OPTIONAL_LOCKS", "0")
        .env("GIT_TERMINAL_PROMPT", "0");
    let (code, text, _) =
        crate::app::process::output_with_timeout(&mut command, Duration::from_secs(4))?;
    anyhow::ensure!(code == Some(0), "Repository data unavailable");
    Ok(text.trim_end().to_owned())
}
pub(crate) fn slug(remote: &str) -> Option<String> {
    let path = if let Some(path) = remote.strip_prefix("git@github.com:") {
        path.to_owned()
    } else {
        let parsed = url::Url::parse(remote).ok()?;
        if parsed.host_str() != Some("github.com") {
            return None;
        }
        parsed.path().trim_start_matches('/').to_owned()
    };
    let path = path.trim_end_matches('/').trim_end_matches(".git");
    let parts: Vec<_> = path.split('/').collect();
    (parts.len() == 2
        && parts.iter().all(|p| {
            !p.is_empty()
                && *p != "."
                && *p != ".."
                && p.bytes()
                    .all(|c| c.is_ascii_alphanumeric() || b"_.-".contains(&c))
        }))
    .then(|| path.to_owned())
}
fn timestamp(value: &Value) -> Option<i64> {
    chrono::DateTime::parse_from_rfc3339(value.as_str()?)
        .ok()
        .map(|d| d.timestamp_millis())
}
fn login(value: &Value) -> &str {
    value["user"]["login"].as_str().unwrap_or("")
}
fn after(value: &Value, field: &str, cutoff: i64) -> bool {
    timestamp(&value[field]).is_some_and(|t| t > cutoff)
}
fn comment(value: &Value, author: &str, field: &str, cutoff: i64) -> bool {
    !login(value).is_empty()
        && !login(value).eq_ignore_ascii_case(author)
        && after(value, field, cutoff)
        && value["body"]
            .as_str()
            .is_some_and(|body| !body.trim().is_empty())
}

/// Push activity has server timestamps, unlike commit authored/committed dates.
pub(crate) fn last_push(activity: &[Value], head: &str) -> Option<i64> {
    let event = activity
        .iter()
        .filter(|a| {
            matches!(
                a["activity_type"].as_str(),
                Some("push" | "force_push" | "branch_creation")
            )
        })
        .filter_map(|a| Some((timestamp(&a["timestamp"])?, a)))
        .max_by_key(|(time, _)| *time)?
        .1;
    (event["after"] == head)
        .then(|| timestamp(&event["timestamp"]))
        .flatten()
}
pub(crate) fn summarize(
    pr: &Value,
    reviews: &[Value],
    timeline: &[Value],
    comments: &[Value],
    inline: &[Value],
    pushed: Option<i64>,
) -> (Option<Review>, Option<bool>) {
    let author = login(pr);
    let pending = ["requested_reviewers", "requested_teams"]
        .iter()
        .any(|key| pr[*key].as_array().is_some_and(|a| !a.is_empty()));
    let Some(pushed) = pushed else {
        return (pending.then_some(Review::Waiting), None);
    };
    // A new review round on the same SHA also invalidates an earlier decision.
    let cutoff = timeline
        .iter()
        .filter(|e| e["event"] == "review_requested")
        .filter_map(|e| timestamp(&e["created_at"]))
        .max()
        .unwrap_or(pushed)
        .max(pushed);
    let mut latest = HashMap::<String, &str>::new();
    let mut ordered: Vec<_> = reviews.iter().collect();
    ordered.sort_by_key(|r| {
        (
            timestamp(&r["submitted_at"]).unwrap_or(0),
            r["id"].as_u64().unwrap_or(0),
        )
    });
    for review in ordered {
        let user = login(review);
        let state = review["state"].as_str().unwrap_or("");
        if user.is_empty()
            || user.eq_ignore_ascii_case(author)
            || state == "PENDING"
            || review["commit_id"] != pr["head"]["sha"]
            || !after(review, "submitted_at", cutoff)
        {
            continue;
        }
        let user = user.to_lowercase();
        if state != "COMMENTED" || !latest.contains_key(&user) {
            latest.insert(user, state);
        }
    }
    // Only pushes/rebases move the comments boundary. Author replies do not mark
    // other people's comments as seen, and an empty approval is not a comment.
    let new_comments = comments
        .iter()
        .chain(inline)
        .any(|c| comment(c, author, "created_at", pushed))
        || reviews
            .iter()
            .any(|r| comment(r, author, "submitted_at", pushed));
    let current_comments = comments
        .iter()
        .chain(inline)
        .any(|c| comment(c, author, "created_at", cutoff))
        || reviews
            .iter()
            .any(|r| comment(r, author, "submitted_at", cutoff));
    let review = if pending {
        Review::Waiting
    } else if latest.values().any(|s| *s == "CHANGES_REQUESTED") {
        Review::Changes
    } else if latest.values().any(|s| *s == "APPROVED") {
        Review::Approved
    } else if latest.values().any(|s| *s == "COMMENTED") || current_comments {
        Review::Changes
    } else {
        Review::Missing
    };
    (Some(review), Some(new_comments))
}
pub(crate) fn newest_comment(
    pr: &Value,
    reviews: &[Value],
    comments: &[Value],
    inline: &[Value],
) -> Option<i64> {
    let author = login(pr);
    comments
        .iter()
        .chain(inline)
        .filter(|c| comment(c, author, "created_at", i64::MIN))
        .filter_map(|c| timestamp(&c["created_at"]))
        .chain(
            reviews
                .iter()
                .filter(|r| comment(r, author, "submitted_at", i64::MIN))
                .filter_map(|r| timestamp(&r["submitted_at"])),
        )
        .max()
}
fn rebase_time(log: &str) -> Option<i64> {
    log.lines()
        .filter_map(|line| {
            let (selector, action) = line.split_once('\0')?;
            if !action.starts_with("rebase (finish):") {
                return None;
            }
            let time = selector
                .rsplit_once("@{")?
                .1
                .split('}')
                .next()?
                .split_whitespace()
                .next()?;
            time.parse::<i64>().ok()?.checked_mul(1000)
        })
        .max()
}
pub(crate) fn last_rebase(repository: &Repository) -> Option<i64> {
    let reference = format!("refs/heads/{}", repository.branch);
    let log = git(
        &repository.directory,
        &[
            "reflog",
            "show",
            "-n",
            "128",
            "--date=raw",
            "--format=%gD%x00%gs",
            &reference,
        ],
    )
    .ok()?;
    rebase_time(&log)
}
fn local(directory: &Path) -> Result<bool> {
    Ok(!git(
        directory,
        &["status", "--porcelain=v1", "--untracked-files=normal"],
    )?
    .is_empty())
}
/// Compare HEAD with the resulting working tree, including staged, unstaged
/// and untracked files. Committed work is excluded even before a push.
pub(crate) fn local_diff(directory: &Path) -> Result<LocalDiff> {
    let mut stats = LocalDiff::default();
    let numstat = git(
        directory,
        &[
            "diff",
            "--numstat",
            "-z",
            "--no-renames",
            "--no-ext-diff",
            "--no-textconv",
            "HEAD",
            "--",
        ],
    )?;
    for record in numstat.split('\0').filter(|record| !record.is_empty()) {
        let mut fields = record.splitn(3, '\t');
        let added = fields.next().context("Missing diff additions")?;
        let removed = fields.next().context("Missing diff deletions")?;
        if added == "-" || removed == "-" {
            continue;
        } // Binary files have no line count.
        stats.added += added.parse::<u64>()?;
        stats.removed += removed.parse::<u64>()?;
    }
    // Untracked files are absent from git diff. Read only bounded regular files,
    // never follow symlinks; count a symlink's target as Git's one-line blob.
    let untracked = git(
        directory,
        &["ls-files", "--others", "--exclude-standard", "-z"],
    )?;
    let mut remaining = 32 * 1024 * 1024;
    for file in untracked.split('\0').filter(|file| !file.is_empty()) {
        let path = directory.join(file);
        let metadata = std::fs::symlink_metadata(&path)?;
        if metadata.file_type().is_symlink() {
            stats.added += 1;
            continue;
        }
        if !metadata.is_file() {
            continue;
        }
        anyhow::ensure!(
            metadata.len() <= 4 * 1024 * 1024 && metadata.len() <= remaining,
            "Untracked files exceed the line-count limit"
        );
        use std::io::Read;
        let mut bytes = Vec::new();
        std::fs::File::open(&path)?
            .take(4 * 1024 * 1024 + 1)
            .read_to_end(&mut bytes)?;
        anyhow::ensure!(
            bytes.len() <= 4 * 1024 * 1024 && bytes.len() as u64 <= remaining,
            "Untracked files exceed the line-count limit"
        );
        remaining -= bytes.len() as u64;
        if bytes.iter().take(8000).any(|byte| *byte == 0) {
            continue;
        }
        stats.added += bytes.iter().filter(|byte| **byte == b'\n').count() as u64
            + u64::from(!bytes.is_empty() && !bytes.ends_with(b"\n"));
    }
    Ok(stats)
}
fn remote_snapshot(
    api: &mut github::Api,
    repo: &str,
    branch: &str,
    previous: Option<&PullRequest>,
) -> Result<Option<graphql::Snapshot>> {
    if let Some(previous) = previous {
        let snapshot = graphql::Snapshot::read(api, repo, previous.number)?;
        if snapshot.pr["state"] == "open"
            && snapshot.pr["head"]["ref"] == branch
            && snapshot.pr["head"]["repo"]["full_name"]
                .as_str()
                .is_some_and(|head_repo| head_repo.eq_ignore_ascii_case(repo))
        {
            return Ok(Some(snapshot));
        }
    }
    let (_, values) = graphql::list(api, repo, &[])?;
    let matching: Vec<_> = values
        .iter()
        .filter(|pr| {
            pr["head"]["ref"] == branch
                && pr["head"]["repo"]["full_name"]
                    .as_str()
                    .is_some_and(|head_repo| head_repo.eq_ignore_ascii_case(repo))
        })
        .collect();
    anyhow::ensure!(
        matching.len() <= 1,
        "Multiple open pull requests for this branch"
    );
    matching
        .first()
        .map(|pr| graphql::Snapshot::read(api, repo, pr["number"].as_u64().unwrap()))
        .transpose()
}

/// GraphQL no longer exposes a supported pushedDate. A known head keeps its
/// push timestamp; a new head is resolved from server-side repository activity.
pub(super) fn push_time(
    api: &mut github::Api,
    pr: &Value,
    cached: Option<i64>,
) -> Result<Option<i64>> {
    if cached.is_some() {
        return Ok(cached);
    }
    let head_repo = pr["head"]["repo"]["full_name"]
        .as_str()
        .context("Missing head repository")?;
    anyhow::ensure!(
        slug(&format!("https://github.com/{head_repo}")).as_deref() == Some(head_repo),
        "Invalid repository"
    );
    let branch = pr["head"]["ref"].as_str().context("Missing head branch")?;
    let head = pr["head"]["sha"].as_str().context("Missing head SHA")?;
    let query = url::form_urlencoded::Serializer::new(String::new())
        .append_pair("ref", &format!("refs/heads/{branch}"))
        .append_pair("per_page", "100")
        .finish();
    let activities = api.array(&format!("repos/{head_repo}/activity?{query}"), true)?;
    Ok(last_push(&activities, head))
}

fn remote_pull_request(
    api: &mut github::Api,
    snapshot: &graphql::Snapshot,
    previous: Option<&PullRequest>,
) -> Result<PullRequest> {
    let pr = &snapshot.pr;
    let number = pr["number"].as_u64().context("Invalid pull request")?;
    let title = pr["title"]
        .as_str()
        .context("Missing PR title")?
        .chars()
        .take(1024)
        .collect();
    let url = pr["html_url"]
        .as_str()
        .context("Missing PR link")?
        .to_owned();
    let head = pr["head"]["sha"]
        .as_str()
        .context("Missing PR head")?
        .to_owned();
    let cached_push = previous
        .filter(|previous| previous.head == head)
        .and_then(|previous| previous.last_push_at);
    let pushed = push_time(api, pr, cached_push)?;
    let reviews = &snapshot.reviews;
    let timeline = &snapshot.timeline;
    let comments = &snapshot.comments;
    let inline = &snapshot.inline;
    let last_comment_at = newest_comment(pr, reviews, comments, inline);
    let (review, new_comments) = summarize(pr, reviews, timeline, comments, inline, pushed);
    Ok(PullRequest {
        state: Some(
            if pr["merged_at"].is_null() {
                pr["state"].as_str().unwrap_or("open")
            } else {
                "merged"
            }
            .into(),
        ),
        ci: pr["ci"].as_str().map(str::to_owned),
        draft: pr["draft"].as_bool().unwrap_or(false),
        number,
        title,
        url,
        head,
        base: pr["base"]["ref"]
            .as_str()
            .filter(|name| !name.is_empty())
            .map(str::to_owned),
        last_push_at: pushed,
        last_comment_at,
        review,
        new_comments,
        local_changes: None,
        local_diff: None,
    })
}

pub(crate) struct RemoteDetails {
    pub conversation: crate::domain::pull_request::Conversation,
    pub pull_request: PullRequest,
}
/// One fresh GraphQL snapshot supplies both the discussion and its PR indicators.
pub(crate) fn read_details(url: &str, previous: Option<&PullRequest>) -> Result<RemoteDetails> {
    let url = url::Url::parse(url)?;
    anyhow::ensure!(
        url.scheme() == "https" && url.host_str() == Some("github.com"),
        "Invalid pull request URL"
    );
    let parts: Vec<_> = url.path().trim_matches('/').split('/').collect();
    anyhow::ensure!(
        parts.len() == 4 && parts[2] == "pull",
        "Invalid pull request URL"
    );
    let repo = format!("{}/{}", parts[0], parts[1]);
    let mut api = github::Api::new(Instant::now() + Duration::from_secs(55));
    let snapshot = graphql::Snapshot::read_details(&api, &repo, parts[3].parse()?)?;
    let conversation = snapshot.conversation();
    anyhow::ensure!(
        serde_json::to_vec(&conversation)?.len() <= 8 * 1024 * 1024,
        "Pull request discussion is too large to cache"
    );
    Ok(RemoteDetails {
        conversation,
        pull_request: remote_pull_request(&mut api, &snapshot, previous)?,
    })
}

pub(crate) fn inspect(
    repository: Repository,
    previous: Option<Status>,
    network: bool,
    now: u64,
) -> Status {
    let mut result = previous.unwrap_or_else(|| Status::loading(repository.clone()));
    result.repository = repository.clone();
    result.loading = false;
    let update = || -> Result<Option<PullRequest>> {
        anyhow::ensure!(
            git(
                &repository.directory,
                &["symbolic-ref", "--quiet", "--short", "HEAD"]
            )? == repository.branch,
            "The branch changed. Refresh the session."
        );
        let remote = git(&repository.directory, &["remote", "get-url", "origin"])?;
        let Some(repo) = slug(&remote) else {
            return Ok(None);
        };
        let mut api = github::Api::new(Instant::now() + Duration::from_secs(55));
        let previous = result.pull_request.as_ref();
        let snapshot = remote_snapshot(&mut api, &repo, &repository.branch, previous)?;
        let Some(snapshot) = snapshot else {
            return Ok(None);
        };
        Ok(Some(remote_pull_request(&mut api, &snapshot, previous)?))
    };
    if network {
        match update() {
            Ok(pr) => {
                result.pull_request = pr;
                result.checked_at = now;
                result.error = None;
            }
            Err(error) => {
                result.error = Some(error.to_string());
            }
        }
    }
    result.local_error = None;
    if let Some(pr) = &mut result.pull_request {
        if let Some(pushed) = pr.last_push_at {
            let cutoff = last_rebase(&repository).unwrap_or(pushed).max(pushed);
            pr.new_comments = Some(pr.last_comment_at.is_some_and(|time| time > cutoff));
        }
        pr.local_diff = None;
        match local(&repository.directory) {
            Ok(changes) => {
                pr.local_changes = Some(changes);
                if changes {
                    match local_diff(&repository.directory) {
                        Ok(stats) => pr.local_diff = Some(stats),
                        Err(_) => {
                            result.local_error = Some(
                                "Local changes detected; line and commit counts are unavailable."
                                    .into(),
                            )
                        }
                    }
                }
            }
            Err(_) => {
                pr.local_changes = None;
                result.local_error =
                    Some("Local changes could not be checked without fetching Git data.".into());
            }
        }
    }
    result
}
