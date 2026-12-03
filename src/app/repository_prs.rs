//! Own open PRs plus all-state lookups for local worktrees. Partial failures retain cache.
use super::pull_requests::{self, github::Api};
use crate::domain::repository_inventory::{Inventory, PullDetails, PullRequest};
use anyhow::{Context, Result, ensure};
use serde_json::Value;
use std::{
    collections::{BTreeMap, BTreeSet},
    time::{Duration, Instant},
};
fn row(repo: &str, value: &Value, previous: &Inventory, viewer: &str) -> Result<PullRequest> {
    let number = value["number"].as_u64().context("Missing PR number")?;
    let title = value["title"]
        .as_str()
        .context("Missing PR title")?
        .to_owned();
    ensure!(title.len() <= 4096, "PR title is too long");
    let head = value["head"]["sha"].as_str().unwrap_or("").to_owned();
    let details = previous
        .pull_requests
        .iter()
        .find(|p| p.number == number && p.head == head)
        .and_then(|p| p.details.clone());
    Ok(PullRequest {
        authored_by_viewer: Some(
            value["user"]["login"]
                .as_str()
                .is_some_and(|author| author.eq_ignore_ascii_case(viewer)),
        ),
        number,
        title,
        url: format!("https://github.com/{repo}/pull/{number}"),
        branch: value["head"]["ref"]
            .as_str()
            .context("Missing PR branch")?
            .into(),
        head_repository: value["head"]["repo"]["full_name"]
            .as_str()
            .unwrap_or("")
            .into(),
        base: value["base"]["ref"].as_str().unwrap_or("").into(),
        ci: value["ci"].as_str().map(str::to_owned),
        draft: value["draft"].as_bool().unwrap_or(false),
        state: if !value["merged_at"].is_null() {
            "merged"
        } else if value["state"] == "closed" {
            "closed"
        } else {
            "open"
        }
        .into(),
        head,
        details,
    })
}
fn details(
    api: &mut Api,
    repo: &str,
    pr: &Value,
    previous: Option<&PullDetails>,
    now: u64,
) -> Result<(PullDetails, Option<String>)> {
    let number = pr["number"].as_u64().context("Missing PR number")?;
    let snapshot = pull_requests::graphql::Snapshot::read(api, repo, number)?;
    ensure!(
        snapshot.pr["head"]["sha"] == pr["head"]["sha"],
        "PR changed during refresh"
    );
    let pushed = pull_requests::push_time(
        api,
        &snapshot.pr,
        previous.and_then(|details| details.last_push_at),
    )?;
    let (review, new_comments) = pull_requests::summarize(
        &snapshot.pr,
        &snapshot.reviews,
        &snapshot.timeline,
        &snapshot.comments,
        &snapshot.inline,
        pushed,
    );
    Ok((
        PullDetails {
            last_push_at: pushed,
            last_comment_at: pull_requests::newest_comment(
                &snapshot.pr,
                &snapshot.reviews,
                &snapshot.comments,
                &snapshot.inline,
            ),
            review: review.map(|review| {
                match review {
                    crate::domain::pull_request::Review::Waiting => "waiting",
                    crate::domain::pull_request::Review::Missing => "missing",
                    crate::domain::pull_request::Review::Approved => "approved",
                    crate::domain::pull_request::Review::Changes => "changes",
                }
                .into()
            }),
            new_comments,
            checked_at: now,
            error: None,
        },
        snapshot.pr["ci"].as_str().map(str::to_owned),
    ))
}
pub(crate) fn collect(
    github: Option<&super::github_auth::GitHub>,
    repo: &str,
    previous: &Inventory,
    now: u64,
) -> Result<(Vec<PullRequest>, BTreeMap<String, u64>, Option<String>)> {
    let api = Api::new(github, Instant::now() + Duration::from_secs(25));
    let branches: BTreeSet<_> = previous
        .worktrees
        .iter()
        .filter_map(|tree| tree.branch.clone())
        .collect();
    let branches: Vec<_> = branches.into_iter().collect();
    let (viewer, values) = pull_requests::graphql::list(&api, repo, &branches)?;
    let mut rows = BTreeMap::new();
    let mut raw = BTreeMap::new();
    let mut failed = false;
    for value in values {
        let pr = row(repo, &value, previous, &viewer)?;
        let registered = previous
            .worktrees
            .iter()
            .any(|tree| pr.matches_worktree(Some(repo), tree));
        if !(pr.state == "open" && pr.authored_by_viewer == Some(true)) && !registered {
            continue;
        }
        raw.insert(pr.number, value);
        rows.insert(pr.number, pr);
    }
    let checked = branches.into_iter().map(|branch| (branch, now)).collect();
    // Rotate bounded details work by last successful check, retaining older details on failure.
    let mut order: Vec<_> = rows.keys().copied().collect();
    order.sort_by_key(|number| {
        rows[number]
            .details
            .as_ref()
            .map(|d| d.checked_at)
            .unwrap_or(0)
    });
    let mut api = Api::new(github, Instant::now() + Duration::from_secs(25));
    let mut count = 0;
    for number in order {
        let pr = rows.get_mut(&number).unwrap();
        if pr.state != "open" {
            continue;
        }
        if pr
            .details
            .as_ref()
            .is_some_and(|d| d.error.is_none() && d.checked_at.saturating_add(300) > now)
        {
            continue;
        }
        if count >= 8 {
            failed = true;
            continue;
        }
        count += 1;
        let Some(value) = raw.get(&number) else {
            failed = true;
            continue;
        };
        match details(&mut api, repo, value, pr.details.as_ref(), now) {
            Ok((data, ci)) => {
                pr.details = Some(data);
                pr.ci = ci;
            }
            Err(_) => {
                failed = true;
                let mut old = pr.details.clone().unwrap_or_default();
                old.error = Some(
                    "PR review or comment details are unavailable; cached values are retained."
                        .into(),
                );
                pr.details = Some(old);
            }
        }
    }
    ensure!(rows.len() <= 4096, "Too many linked PRs to cache");
    Ok((rows.into_values().collect(),checked,failed.then(||"Some branch PRs or review details are pending or unavailable. Retrying in the background.".into())))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn author_is_the_authenticated_github_user() {
        let value = serde_json::json!({
            "number": 1, "title": "A change", "state": "open",
            "user": {"login": "MyAccount"},
            "head": {"ref": "feature", "repo": {"full_name": "example/demo"}},
        });
        let inventory = Inventory::default();
        assert_eq!(
            row("example/demo", &value, &inventory, "myaccount")
                .unwrap()
                .authored_by_viewer,
            Some(true)
        );
        assert_eq!(
            row("example/demo", &value, &inventory, "someone-else")
                .unwrap()
                .authored_by_viewer,
            Some(false)
        );
        let mut missing_author = value;
        missing_author.as_object_mut().unwrap().remove("user");
        assert_eq!(
            row("example/demo", &missing_author, &inventory, "myaccount")
                .unwrap()
                .authored_by_viewer,
            Some(false)
        );
    }
}
