//! GraphQL PR snapshots. All connections are paginated; incomplete data is never
//! interpreted as an approval, an absence of comments, or successful CI.
use super::github::Api;
use anyhow::{Context, Result, ensure};
use serde_json::{Value, json};
use std::collections::BTreeMap;

const CORE: &str = "number title url state isDraft headRefName headRefOid baseRefName
    author { login } headRepository { nameWithOwner }
    reviewRequests(first:1) { totalCount }
    statusCheckRollup { state }";
const DETAILS: &str = "bodyHTML createdAt updatedAt additions deletions changedFiles";
const COMMENT: &str = "id url author { login } body bodyHTML createdAt";
const INLINE_COMMENT: &str = "id url author { login } body bodyHTML createdAt path line diffHunk";
const PAGE: &str = "pageInfo { hasNextPage endCursor }";

fn quoted(text: &str) -> String {
    serde_json::to_string(text).unwrap()
}
fn repository(repo: &str, fields: &str) -> Result<String> {
    ensure!(
        super::slug(&format!("https://github.com/{repo}")).as_deref() == Some(repo),
        "Invalid repository"
    );
    let (owner, name) = repo.split_once('/').unwrap();
    Ok(format!(
        "query {{ viewer {{ login }} repository(owner:{},name:{}) {{ {fields} }} }}",
        quoted(owner),
        quoted(name)
    ))
}
fn nodes(connection: &Value) -> Result<Vec<Value>> {
    connection["nodes"]
        .as_array()
        .cloned()
        .context("Incomplete GraphQL connection")
}
fn cursor(connection: &Value) -> Result<Option<String>> {
    match connection["pageInfo"]["hasNextPage"].as_bool() {
        Some(false) => Ok(None),
        Some(true) => Ok(Some(
            connection["pageInfo"]["endCursor"]
                .as_str()
                .filter(|cursor| !cursor.is_empty())
                .context("Missing GraphQL cursor")?
                .into(),
        )),
        None => anyhow::bail!("Incomplete GraphQL pagination"),
    }
}
fn after(cursor: &Option<String>) -> String {
    cursor
        .as_ref()
        .map(|cursor| format!(",after:{}", quoted(cursor)))
        .unwrap_or_default()
}

/// Normalize transport names once; existing review-round semantics stay shared.
pub(super) fn normalize(pr: &Value) -> Result<Value> {
    ensure!(
        pr["number"].as_u64().is_some() && pr["headRefOid"].is_string(),
        "Incomplete GraphQL pull request"
    );
    Ok(json!({
        "number":pr["number"], "title":pr["title"], "html_url":pr["url"],
        "body_html":pr["bodyHTML"], "created_at":pr["createdAt"], "updated_at":pr["updatedAt"],
        "additions":pr["additions"], "deletions":pr["deletions"], "changed_files":pr["changedFiles"],
        "state":if pr["state"] == "OPEN" { "open" } else { "closed" },
        "merged_at":if pr["state"] == "MERGED" { json!(true) } else { Value::Null },
        "draft":pr["isDraft"], "user":pr["author"],
        "head":{"sha":pr["headRefOid"],"ref":pr["headRefName"],"repo":{"full_name":pr["headRepository"]["nameWithOwner"]}},
        "base":{"ref":pr["baseRefName"]},
        "requested_reviewers":if pr["reviewRequests"]["totalCount"].as_u64().unwrap_or(0)>0 { vec![true] } else { vec![] },
        "ci":pr["statusCheckRollup"]["state"].as_str().map(str::to_lowercase),
    }))
}

/// Batch open PRs and all-state worktree branch lookups in groups of 20.
pub(crate) fn list(api: &Api, repo: &str, branches: &[String]) -> Result<(String, Vec<Value>)> {
    let mut selections = vec![("open".to_owned(), "states:[OPEN]".to_owned(), None)];
    selections.extend(branches.iter().enumerate().map(|(index, branch)| {
        (
            format!("branch{index}"),
            format!("headRefName:{}", quoted(branch)),
            None,
        )
    }));
    let mut found = BTreeMap::new();
    let mut viewer = None;
    for chunk in selections.chunks_mut(20) {
        let mut active = chunk.to_vec();
        for _ in 0..10 {
            let fields = active.iter().map(|(alias, filter, cursor)| format!(
                "{alias}:pullRequests(first:100,{filter}{}) {{ nodes {{ {CORE} }} {PAGE} }}", after(cursor)
            )).collect::<Vec<_>>().join("\n");
            let data = api.graphql(&repository(repo, &fields)?)?;
            viewer = data["viewer"]["login"]
                .as_str()
                .map(str::to_owned)
                .or(viewer);
            let mut pending = Vec::new();
            for (alias, filter, previous_cursor) in active {
                let connection = &data["repository"][&alias];
                for pr in nodes(connection)? {
                    let pr = normalize(&pr)?;
                    found.insert(pr["number"].as_u64().unwrap(), pr);
                }
                if let Some(next) = cursor(connection)? {
                    ensure!(
                        previous_cursor.as_ref() != Some(&next),
                        "GraphQL cursor did not advance"
                    );
                    pending.push((alias, filter, Some(next)));
                }
            }
            active = pending;
            if active.is_empty() {
                break;
            }
        }
        ensure!(
            active.is_empty(),
            "PR list exceeds the pagination limit; cached values retained"
        );
    }
    Ok((
        viewer
            .filter(|viewer| !viewer.is_empty())
            .context("GitHub account login unavailable")?,
        found.into_values().collect(),
    ))
}

pub(crate) struct Snapshot {
    pub pr: Value,
    pub reviews: Vec<Value>,
    pub timeline: Vec<Value>,
    pub comments: Vec<Value>,
    pub inline: Vec<Value>,
    pub requested_reviewers: Vec<String>,
}

fn selection(kind: &str, cursor: &Option<String>, details: bool) -> String {
    let rich = if details { "bodyHTML" } else { "" };
    let comment = if details {
        COMMENT
    } else {
        "author { login } body createdAt"
    };
    let inline = if details {
        INLINE_COMMENT
    } else {
        "author { login } body createdAt"
    };
    let after = after(cursor);
    match kind {
        "requestedReviewers" => format!(
            "requestedReviewers:reviewRequests(first:100{after}) {{ nodes {{ requestedReviewer {{ ... on User {{ login }} ... on Team {{ slug }} }} }} {PAGE} }}"
        ),
        "reviews" => format!(
            "reviews(first:100{after}) {{ nodes {{ id url author {{ login }} state body {rich} submittedAt commit {{ oid }} }} {PAGE} }}"
        ),
        "comments" => format!("comments(first:100{after}) {{ nodes {{ {comment} }} {PAGE} }}"),
        "timeline" => format!(
            "timeline:timelineItems(first:100,itemTypes:[REVIEW_REQUESTED_EVENT]{after}) {{ nodes {{ ... on ReviewRequestedEvent {{ createdAt }} }} {PAGE} }}"
        ),
        _ => format!(
            "threads:reviewThreads(first:20{after}) {{ nodes {{ id isResolved path line comments(first:100) {{ nodes {{ {inline} }} {PAGE} }} }} {PAGE} }}"
        ),
    }
}
fn comment(value: &Value) -> Value {
    json!({"id":value["id"],"html_url":value["url"],"user":value["author"],"body":value["body"],"body_html":value["bodyHTML"],"created_at":value["createdAt"],"path":value["path"],"line":value["line"],"diff_hunk":value["diffHunk"]})
}

impl Snapshot {
    pub(crate) fn conversation(&self) -> crate::domain::pull_request::Conversation {
        use crate::domain::pull_request::{Comment, Conversation};
        fn text(value: &Value, field: &str) -> String {
            value[field].as_str().unwrap_or_default().to_owned()
        }
        fn rendered(value: &Value) -> String {
            value["body_html"]
                .as_str()
                .map(str::to_owned)
                .unwrap_or_else(|| {
                    let body = text(value, "body")
                        .replace('&', "&amp;")
                        .replace('<', "&lt;")
                        .replace('>', "&gt;");
                    format!("<p>{}</p>", body.replace('\n', "<br>"))
                })
        }
        let mut comments = BTreeMap::new();
        for (kind, values, date) in [
            ("comment", &self.comments, "created_at"),
            ("review", &self.reviews, "submitted_at"),
            ("inline", &self.inline, "created_at"),
        ] {
            for (index, value) in values.iter().enumerate() {
                if kind == "review" && value["state"] == "PENDING" {
                    continue;
                }
                let id = value["id"]
                    .as_str()
                    .map(str::to_owned)
                    .unwrap_or_else(|| index.to_string());
                let id = format!("{kind}:{id}");
                comments.insert(
                    id.clone(),
                    Comment {
                        id,
                        kind: kind.into(),
                        author: text(&value["user"], "login"),
                        created_at: text(value, date),
                        url: text(value, "html_url"),
                        html: rendered(value),
                        state: value["state"].as_str().map(str::to_owned),
                        path: value["path"].as_str().map(str::to_owned),
                        line: value["line"].as_u64(),
                        diff: value["diff_hunk"].as_str().map(str::to_owned),
                        resolved: value["resolved"].as_bool(),
                    },
                );
            }
        }
        let mut comments: Vec<_> = comments.into_values().collect();
        comments.sort_by(|a, b| (&a.created_at, &a.id).cmp(&(&b.created_at, &b.id)));
        Conversation {
            author: text(&self.pr["user"], "login"),
            created_at: text(&self.pr, "created_at"),
            updated_at: text(&self.pr, "updated_at"),
            html: rendered(&self.pr),
            additions: self.pr["additions"].as_u64().unwrap_or_default(),
            deletions: self.pr["deletions"].as_u64().unwrap_or_default(),
            changed_files: self.pr["changed_files"].as_u64().unwrap_or_default(),
            comments,
            requested_reviewers: self.requested_reviewers.clone(),
        }
    }

    pub(crate) fn read(api: &Api, repo: &str, number: u64) -> Result<Self> {
        Self::read_mode(api, repo, number, false)
    }
    pub(crate) fn read_details(api: &Api, repo: &str, number: u64) -> Result<Self> {
        Self::read_mode(api, repo, number, true)
    }
    fn read_mode(api: &Api, repo: &str, number: u64, details: bool) -> Result<Self> {
        let detail_fields = if details { DETAILS } else { "" };
        let mut result = Self {
            pr: Value::Null,
            reviews: vec![],
            timeline: vec![],
            comments: vec![],
            inline: vec![],
            requested_reviewers: vec![],
        };
        let mut active: Vec<_> = ["reviews", "comments", "timeline", "threads"]
            .into_iter()
            .map(|kind| (kind, None))
            .collect();
        if details {
            active.push(("requestedReviewers", None));
        }
        for _ in 0..50 {
            let fields = active
                .iter()
                .map(|(kind, cursor)| selection(kind, cursor, details))
                .collect::<Vec<_>>()
                .join("\n");
            let data = api.graphql(&repository(
                repo,
                &format!("pullRequest(number:{number}) {{ {CORE} {detail_fields} {fields} }}"),
            )?)?;
            let pr = &data["repository"]["pullRequest"];
            let normalized = normalize(pr)?;
            if !result.pr.is_null() {
                ensure!(
                    result.pr["head"]["sha"] == normalized["head"]["sha"],
                    "PR changed during pagination; retrying later"
                );
            }
            result.pr = normalized;
            let mut pending = Vec::new();
            for (kind, previous_cursor) in active {
                let connection = &pr[kind];
                for value in nodes(connection)? {
                    match kind {
                        "requestedReviewers" => {
                            let reviewer = &value["requestedReviewer"];
                            if let Some(name) = reviewer["login"].as_str().or_else(|| reviewer["slug"].as_str()) {
                                result.requested_reviewers.push(name.to_owned());
                            }
                        }
                        "reviews" => result.reviews.push(json!({"id":value["id"],"html_url":value["url"],"body_html":value["bodyHTML"],"user":value["author"],"state":value["state"],"body":value["body"],"submitted_at":value["submittedAt"],"commit_id":value["commit"]["oid"]})),
                        "comments" => result.comments.push(comment(&value)),
                        "timeline" => result.timeline.push(json!({"event":"review_requested","created_at":value["createdAt"]})),
                        _ => result.inline.extend(thread_comments(api, &value, details)?),
                    }
                }
                if let Some(next) = cursor(connection)? {
                    ensure!(
                        previous_cursor.as_ref() != Some(&next),
                        "GraphQL cursor did not advance"
                    );
                    pending.push((kind, Some(next)));
                }
            }
            active = pending;
            if active.is_empty() {
                return Ok(result);
            }
        }
        anyhow::bail!("PR history exceeds the pagination limit; cached values retained")
    }
}

fn thread_comments(api: &Api, thread: &Value, details: bool) -> Result<Vec<Value>> {
    let fields = if details {
        INLINE_COMMENT
    } else {
        "author { login } body createdAt"
    };
    let mut connection = thread["comments"].clone();
    let id = thread["id"].as_str().context("Missing review thread ID")?;
    let mut comments = Vec::new();
    let mut previous = None;
    for _ in 0..50 {
        for value in nodes(&connection)? {
            let mut item = comment(&value);
            item["resolved"] = thread["isResolved"].clone();
            if item["path"].is_null() {
                item["path"] = thread["path"].clone();
            }
            if item["line"].is_null() {
                item["line"] = thread["line"].clone();
            }
            comments.push(item);
        }
        let Some(next) = cursor(&connection)? else {
            return Ok(comments);
        };
        ensure!(
            previous.as_ref() != Some(&next),
            "GraphQL cursor did not advance"
        );
        let data = api.graphql(&format!("query {{ node(id:{}) {{ ... on PullRequestReviewThread {{ comments(first:100,after:{}) {{ nodes {{ {fields} }} {PAGE} }} }} }} }}", quoted(id), quoted(&next)))?;
        previous = Some(next);
        connection = data["node"]["comments"].clone();
    }
    anyhow::bail!("Review thread exceeds the pagination limit; cached values retained")
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::{Arc, Mutex};

    #[test]
    fn rendered_description_and_thread_context_are_loaded_only_by_the_detail_reader() {
        let queries = Arc::new(Mutex::new(Vec::new()));
        let captured = queries.clone();
        let api = Api::mock_graphql(move |query| {
            captured.lock().unwrap().push(query.to_owned());
            let mut pr = core();
            pr["requestedReviewers"] = page(vec![json!({"requestedReviewer":{"login":"reviewer"}})], None);
            pr["bodyHTML"] = json!("<p><strong>Description</strong></p>");
            pr["createdAt"] = json!("2026-11-30T12:00:00Z");
            pr["additions"] = json!(12);
            pr["changedFiles"] = json!(2);
            pr["reviews"] = page(
                vec![
                    json!({"id":"review","author":{"login":"reviewer"},"body":"Looks good","bodyHTML":"<p>Looks good</p>","state":"APPROVED","submittedAt":"2026-11-30T12:02:00Z"}),
                ],
                None,
            );
            pr["comments"] = page(
                vec![
                    json!({"id":"comment","url":"https://github.com/example/demo/pull/42#issuecomment-1","author":{"login":"author"},"body":"Reply","bodyHTML":"<p>Reply</p>","createdAt":"2026-11-30T12:01:00Z"}),
                ],
                None,
            );
            pr["timeline"] = page(vec![], None);
            pr["threads"] = page(
                vec![
                    json!({"id":"thread","isResolved":true,"path":"src/main.rs","line":7,"comments":page(vec![json!({"id":"inline","author":{"login":"reviewer"},"body":"Check this","bodyHTML":"<p>Check this</p>","createdAt":"2026-11-30T12:03:00Z","diffHunk":"@@ -1 +1 @@\n+code"})], None)}),
                ],
                None,
            );
            Ok(json!({"data":{"repository":{"pullRequest":pr}}}))
        });
        Snapshot::read(&api, "example/demo", 42).unwrap();
        assert!(!queries.lock().unwrap()[0].contains("bodyHTML"));
        let data = Snapshot::read_details(&api, "example/demo", 42)
            .unwrap()
            .conversation();
        assert!(queries.lock().unwrap()[1].contains("bodyHTML"));
        assert_eq!(data.html, "<p><strong>Description</strong></p>");
        assert_eq!(data.author, "author");
        assert_eq!(data.requested_reviewers, vec!["reviewer"]);
        assert_eq!(data.additions, 12);
        assert_eq!(data.comments.len(), 3);
        assert_eq!(data.comments[0].id, "comment:comment");
        assert_eq!(data.comments[2].path.as_deref(), Some("src/main.rs"));
        assert_eq!(data.comments[2].line, Some(7));
        assert_eq!(data.comments[2].resolved, Some(true));
    }

    #[test]
    #[ignore = "read-only probe requiring explicitly supplied GitHub repository and PR"]
    fn live_graphql_snapshot_and_batched_branch_lookup() {
        let runtime = tokio::runtime::Runtime::new().unwrap();
        let github = crate::app::github_auth::GitHub::new(runtime.handle().clone());
        github.load();
        let repo = std::env::var("ENGI_AIRPLANE_TEST_PR_REPO").unwrap();
        let number = std::env::var("ENGI_AIRPLANE_TEST_PR_NUMBER")
            .unwrap()
            .parse()
            .unwrap();
        let api = Api::new(Some(&github), std::time::Instant::now() + std::time::Duration::from_secs(60));
        let snapshot = Snapshot::read_details(&api, &repo, number).unwrap();
        let conversation = snapshot.conversation();
        assert!(!conversation.created_at.is_empty());
        let branch = snapshot.pr["head"]["ref"].as_str().unwrap().to_owned();
        let (_, prs) = list(&api, &repo, &[branch]).unwrap();
        assert!(prs.iter().any(|pr| pr["number"] == number));
        println!(
            "PR {number}: CI {}, {} reviews, {} comments, {} inline comments; batch lookup passed",
            snapshot.pr["ci"],
            snapshot.reviews.len(),
            snapshot.comments.len(),
            snapshot.inline.len()
        );
    }

    fn core() -> Value {
        json!({"number":42,"title":"Feature","url":"https://github.com/example/demo/pull/42",
            "state":"OPEN","isDraft":false,"headRefName":"feature","headRefOid":"abc","baseRefName":"main",
            "author":{"login":"author"},"headRepository":{"nameWithOwner":"example/demo"},
            "requestedReviewers":{"nodes":[],"pageInfo":{"hasNextPage":false,"endCursor":null}},"reviewRequests":{"totalCount":0},"statusCheckRollup":{"state":"SUCCESS"}})
    }
    fn page(nodes: Vec<Value>, next: Option<&str>) -> Value {
        json!({"nodes":nodes,"pageInfo":{"hasNextPage":next.is_some(),"endCursor":next}})
    }
    fn full() -> Value {
        let mut pr = core();
        for connection in ["reviews", "comments", "timeline", "threads"] {
            pr[connection] = page(vec![], None);
        }
        pr
    }

    #[test]
    fn ci_is_aggregated_and_absence_of_checks_is_not_success() {
        for state in ["SUCCESS", "FAILURE", "ERROR", "PENDING", "EXPECTED"] {
            let mut pr = core();
            pr["statusCheckRollup"]["state"] = json!(state);
            assert_eq!(normalize(&pr).unwrap()["ci"], state.to_lowercase());
        }
        let mut pr = core();
        pr["statusCheckRollup"] = Value::Null;
        assert!(normalize(&pr).unwrap()["ci"].is_null());
    }

    #[test]
    fn ordinary_pr_needs_one_graphql_request_including_ci() {
        let calls = Arc::new(Mutex::new(Vec::new()));
        let recorded = calls.clone();
        let api = Api::mock_graphql(move |query| {
            recorded.lock().unwrap().push(query.to_owned());
            Ok(json!({"data":{"repository":{"pullRequest":full()}}}))
        });
        let snapshot = Snapshot::read(&api, "example/demo", 42).unwrap();
        assert_eq!(snapshot.pr["ci"], "success");
        let calls = calls.lock().unwrap();
        assert_eq!(calls.len(), 1);
        assert!(calls[0].contains("statusCheckRollup"));
        assert!(calls[0].contains("reviewThreads"));
    }

    #[test]
    fn independent_connections_and_nested_thread_replies_are_fully_paginated() {
        let calls = Arc::new(Mutex::new(Vec::new()));
        let recorded = calls.clone();
        let api = Api::mock_graphql(move |query| {
            recorded.lock().unwrap().push(query.to_owned());
            if query.contains("node(id:") {
                return Ok(
                    json!({"data":{"node":{"comments":page(vec![json!({"author":{"login":"reviewer"},"body":"Reply","createdAt":"2026-11-30T12:02:00Z"})],None)}}}),
                );
            }
            let mut pr = full();
            if query.contains("after:\"reviews-next\"") {
                pr["reviews"] = page(
                    vec![
                        json!({"id":"second","author":{"login":"reviewer"},"state":"APPROVED","commit":{"oid":"abc"},"submittedAt":"2026-11-30T12:03:00Z","body":""}),
                    ],
                    None,
                );
            } else {
                pr["reviews"] = page(vec![], Some("reviews-next"));
                pr["threads"] = page(
                    vec![
                        json!({"id":"thread-id","comments":page(vec![json!({"author":{"login":"reviewer"},"body":"First","createdAt":"2026-11-30T12:01:00Z"})],Some("thread-next"))}),
                    ],
                    None,
                );
            }
            Ok(json!({"data":{"repository":{"pullRequest":pr}}}))
        });
        let snapshot = Snapshot::read(&api, "example/demo", 42).unwrap();
        assert_eq!(snapshot.inline.len(), 2);
        assert_eq!(snapshot.reviews.len(), 1);
        assert_eq!(snapshot.reviews[0]["commit_id"], "abc");
        assert_eq!(calls.lock().unwrap().len(), 3);
        let last = calls.lock().unwrap().last().unwrap().clone();
        assert!(!last.contains("reviewThreads"));
        assert!(!last.contains("comments(first:"));
    }

    #[test]
    fn partial_graphql_errors_and_moving_heads_do_not_produce_a_complete_snapshot() {
        let api = Api::mock_graphql(|_| {
            Ok(
                json!({"data":{"repository":{"pullRequest":full()}},"errors":[{"message":"Unavailable"}]}),
            )
        });
        assert!(Snapshot::read(&api, "example/demo", 42).is_err());
        let api = Api::mock_graphql(|query| {
            let mut pr = full();
            if query.contains("after:") {
                pr["headRefOid"] = json!("new-head");
            } else {
                pr["reviews"] = page(vec![], Some("next"));
            }
            Ok(json!({"data":{"repository":{"pullRequest":pr}}}))
        });
        assert!(Snapshot::read(&api, "example/demo", 42).is_err());
    }

    #[test]
    fn lists_batch_worktree_branches_and_paginate_without_losing_closed_prs() {
        let api = Api::mock_graphql(|query| {
            assert!(query.contains("branch0:pullRequests"));
            let mut closed = core();
            closed["number"] = json!(43);
            closed["state"] = json!("MERGED");
            if query.contains("after:") {
                Ok(
                    json!({"data":{"viewer":{"login":"me"},"repository":{"branch0":page(vec![closed],None)}}}),
                )
            } else {
                Ok(
                    json!({"data":{"viewer":{"login":"me"},"repository":{"open":page(vec![core()],None),"branch0":page(vec![],Some("next"))}}}),
                )
            }
        });
        let (viewer, prs) = list(&api, "example/demo", &["feature".into()]).unwrap();
        assert_eq!(viewer, "me");
        assert_eq!(prs.len(), 2);
        assert!(!prs[1]["merged_at"].is_null());
    }
}
