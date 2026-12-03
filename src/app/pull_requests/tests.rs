use super::*;
use serde_json::json;
fn pr() -> Value {
    json!({"user":{"login":"author"},"head":{"sha":"current"}})
}
fn review(state: &str, time: &str) -> Value {
    json!({"user":{"login":"reviewer"},"commit_id":"current","state":state,"submitted_at":time,"body":""})
}
fn pushed() -> i64 {
    timestamp(&json!("2026-11-27T10:00:00Z")).unwrap()
}
#[test]
fn approval_survives_followup_comment_and_independent_new_comment() {
    let mut comment = review("COMMENTED", "2026-11-27T10:02:00Z");
    comment["body"] = json!("One suggestion");
    assert_eq!(
        summarize(
            &pr(),
            &[review("APPROVED", "2026-11-27T10:01:00Z"), comment],
            &[],
            &[],
            &[],
            Some(pushed())
        ),
        (Some(Review::Approved), Some(true))
    );
}
#[test]
fn push_and_new_review_round_invalidate_old_decisions() {
    let old = review("APPROVED", "2026-11-27T09:59:00Z");
    assert_eq!(
        summarize(&pr(), &[old], &[], &[], &[], Some(pushed())).0,
        Some(Review::Missing)
    );
    let old = review("APPROVED", "2026-11-27T10:01:00Z");
    let timeline = [json!({"event":"review_requested","created_at":"2026-11-27T10:02:00Z"})];
    assert_eq!(
        summarize(&pr(), &[old], &timeline, &[], &[], Some(pushed())).0,
        Some(Review::Missing)
    );
}
#[test]
fn pending_and_changes_requested_take_precedence() {
    let mut p = pr();
    p["requested_reviewers"] = json!([{"login":"other"}]);
    assert_eq!(
        summarize(
            &p,
            &[review("APPROVED", "2026-11-27T10:01:00Z")],
            &[],
            &[],
            &[],
            Some(pushed())
        )
        .0,
        Some(Review::Waiting)
    );
    let mut change = review("CHANGES_REQUESTED", "2026-11-27T10:03:00Z");
    change["user"]["login"] = json!("other");
    assert_eq!(
        summarize(
            &pr(),
            &[review("APPROVED", "2026-11-27T10:01:00Z"), change],
            &[],
            &[],
            &[],
            Some(pushed())
        )
        .0,
        Some(Review::Changes)
    );
}
#[test]
fn author_reply_does_not_reset_other_comment_boundary() {
    let comments = [
        json!({"user":{"login":"other"},"created_at":"2026-11-27T10:01:00Z","body":"feedback"}),
        json!({"user":{"login":"author"},"created_at":"2026-11-27T10:04:00Z","body":"reply"}),
    ];
    assert_eq!(
        summarize(&pr(), &[], &[], &comments, &[], Some(pushed())).1,
        Some(true)
    );
    assert_eq!(
        summarize(&pr(), &[], &[], &comments[1..], &[], Some(pushed())).1,
        Some(false)
    );
    assert_eq!(
        summarize(&pr(), &[], &[], &comments, &[], None),
        (None, None)
    );
}
#[test]
fn remote_activity_must_match_head_and_uses_actual_push_time() {
    let activity = [
        json!({"activity_type":"push","timestamp":"2026-11-27T10:00:00Z","after":"old"}),
        json!({"activity_type":"force_push","timestamp":"2026-11-27T10:05:00Z","after":"current"}),
    ];
    assert_eq!(last_push(&activity, "current"), Some(pushed() + 300_000));
    assert_eq!(last_push(&activity, "old"), None);
}
#[test]
fn github_remotes_are_validated_without_retaining_credentials() {
    for remote in [
        "git@github.com:example/project.git",
        "https://github.com/example/project.git",
        "ssh://git@github.com/example/project.git",
    ] {
        assert_eq!(slug(remote).as_deref(), Some("example/project"));
    }
    for remote in [
        "https://other.example/example/project",
        "git@github.com:../project",
        "https://github.com/example/a/b",
    ] {
        assert!(slug(remote).is_none());
    }
}
#[test]
fn local_changes_exclude_commits_and_include_untracked() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path();
    git(path, &["init", "-b", "feature"]).unwrap();
    git(path, &["config", "user.name", "Test"]).unwrap();
    git(path, &["config", "user.email", "test@example.invalid"]).unwrap();
    git(
        path,
        &[
            "-c",
            "commit.gpgsign=false",
            "commit",
            "--allow-empty",
            "-m",
            "first",
        ],
    )
    .unwrap();
    let first = git(path, &["rev-parse", "HEAD"]).unwrap();
    git(
        path,
        &[
            "-c",
            "commit.gpgsign=false",
            "commit",
            "--allow-empty",
            "-m",
            "second",
        ],
    )
    .unwrap();

    assert!(!local(path).unwrap());
    assert_eq!(local_diff(path).unwrap(), LocalDiff::default());
    git(path, &["checkout", "--detach", &first]).unwrap();
    assert!(!local(path).unwrap());
    assert_eq!(local_diff(path).unwrap(), LocalDiff::default());
    std::fs::write(path.join("new.txt"), "untracked").unwrap();
    assert!(local(path).unwrap());
    assert_eq!(
        local_diff(path).unwrap(),
        LocalDiff {
            ahead: 0,
            added: 1,
            removed: 0
        }
    );
}

#[test]
fn rebase_uses_reflog_action_time_not_commit_dates_or_author_replies() {
    let log = "refs/heads/feature@{1795777200 +0300}\0rebase (finish): refs/heads/feature onto abc\nrefs/heads/feature@{1795780000 +0300}\0commit: reply\n";
    assert_eq!(rebase_time(log), Some(1795777200000));
    assert_eq!(
        rebase_time("feature@{1795777200 +0300}\0commit: rebase (finish): text"),
        None
    );
    let comments = [
        json!({"user":{"login":"other"},"created_at":"2026-11-27T10:01:00Z","body":"feedback"}),
        json!({"user":{"login":"author"},"created_at":"2026-11-27T10:05:00Z","body":"reply"}),
    ];
    assert_eq!(
        newest_comment(&pr(), &[], &comments, &[]),
        Some(pushed() + 60000)
    );
}

#[test]
fn local_diff_excludes_commits_and_combines_staged_unstaged_and_untracked() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path();
    git(path, &["init", "-b", "feature"]).unwrap();
    git(path, &["config", "user.name", "Test"]).unwrap();
    git(path, &["config", "user.email", "test@example.invalid"]).unwrap();
    std::fs::write(path.join("file.txt"), "one\ntwo\nthree\n").unwrap();
    git(path, &["add", "file.txt"]).unwrap();
    git(
        path,
        &["-c", "commit.gpgsign=false", "commit", "-m", "base"],
    )
    .unwrap();

    std::fs::write(path.join("file.txt"), "one\nchanged\nthree\nfour\n").unwrap();
    git(path, &["add", "file.txt"]).unwrap();
    git(
        path,
        &["-c", "commit.gpgsign=false", "commit", "-m", "local"],
    )
    .unwrap();
    std::fs::write(path.join("file.txt"), "one\nchanged\nfour\nfive\n").unwrap();
    git(path, &["add", "file.txt"]).unwrap();
    std::fs::write(path.join("file.txt"), "one\nchanged\nfour\nsix\n").unwrap();
    std::fs::write(path.join("untracked\tfile\n.txt"), "new\nline").unwrap();
    std::fs::write(path.join("binary.dat"), [0, 1, 2, 3]).unwrap();
    std::os::unix::fs::symlink("/missing-target", path.join("link")).unwrap();
    assert_eq!(
        local_diff(path).unwrap(),
        LocalDiff {
            ahead: 0,
            added: 4,
            removed: 1
        }
    );
}

#[test]
fn detail_snapshot_refreshes_requested_review_even_with_an_old_changes_requested_decision() {
    let mut value = pr();
    value["number"] = json!(3287);
    value["title"] = json!("Current title");
    value["html_url"] = json!("https://github.com/example/demo/pull/3287");
    value["requested_reviewers"] = json!([true]);
    value["state"] = json!("open");
    value["ci"] = json!("success");
    let snapshot = graphql::Snapshot {
        pr: value, reviews: vec![review("CHANGES_REQUESTED", "2026-11-27T10:01:00Z")],
        timeline: vec![], comments: vec![], inline: vec![], requested_reviewers: vec![],
    };
    let previous = PullRequest { head: "current".into(), last_push_at: Some(pushed()), ..Default::default() };
    let mut api = github::Api::mock_graphql(|_| anyhow::bail!("No extra query expected"));
    let fresh = remote_pull_request(&mut api, &snapshot, Some(&previous)).unwrap();
    assert_eq!(fresh.review, Some(Review::Waiting));
    assert_eq!(fresh.title, "Current title");
    assert_eq!(fresh.ci.as_deref(), Some("success"));
}

#[test]
#[ignore = "read-only detail probe requiring explicitly supplied GitHub repository and PR"]
fn live_selected_pull_request_details_refresh_metadata() {
    let runtime = tokio::runtime::Runtime::new().unwrap();
    let github = crate::app::github_auth::GitHub::new(runtime.handle().clone());
    github.load();
    let repo = std::env::var("ENGI_AIRPLANE_TEST_PR_REPO").unwrap();
    let number = std::env::var("ENGI_AIRPLANE_TEST_PR_NUMBER").unwrap();
    let data = read_details_with(Some(&github), &format!("https://github.com/{repo}/pull/{number}"), None).unwrap();
    println!("PR {}: review {:?}, CI {:?}, {} discussion entries, requested reviewers {:?}", data.pull_request.number,
        data.pull_request.review, data.pull_request.ci, data.conversation.comments.len(), data.conversation.requested_reviewers);
    assert!(!data.conversation.created_at.is_empty());
}

#[test]
fn inspect_reports_working_copy_changes_without_a_pull_request() {
    let directory = tempfile::tempdir().unwrap();
    let path = directory.path();
    git(path, &["init", "-b", "feature"]).unwrap();
    git(path, &["config", "user.name", "Test"]).unwrap();
    git(path, &["config", "user.email", "test@example.invalid"]).unwrap();
    std::fs::write(path.join("tracked.txt"), "first\n").unwrap();
    git(path, &["add", "."]).unwrap();
    git(
        path,
        &["-c", "commit.gpgsign=false", "commit", "-m", "initial"],
    )
    .unwrap();
    std::fs::write(path.join("tracked.txt"), "first\nstaged\n").unwrap();
    git(path, &["add", "."]).unwrap();
    std::fs::write(path.join("tracked.txt"), "first\nstaged\nunstaged\n").unwrap();
    std::fs::write(path.join("untracked.txt"), "new\n").unwrap();
    let repository = Repository {
        directory: path.into(),
        branch: "feature".into(),
    };
    let dirty = inspect(repository.clone(), None, false, 1);
    assert!(dirty.pull_request.is_none());
    assert_eq!(dirty.local_changes, Some(true));
    assert_eq!(
        dirty.local_diff,
        Some(LocalDiff {
            added: 3,
            removed: 0,
            ahead: 0
        })
    );
    // Missing GitHub/origin metadata does not hide independently available Git data.
    let unavailable = inspect(repository.clone(), Some(dirty.clone()), true, 2);
    assert!(unavailable.error.is_some());
    assert_eq!(unavailable.local_changes, Some(true));
    assert_eq!(unavailable.local_diff, dirty.local_diff);
    git(path, &["add", "."]).unwrap();
    git(
        path,
        &["-c", "commit.gpgsign=false", "commit", "-m", "changes"],
    )
    .unwrap();
    let clean = inspect(repository, Some(dirty), false, 3);
    assert!(clean.pull_request.is_none());
    assert_eq!(clean.local_changes, Some(false));
    assert!(clean.local_diff.is_none());
}
