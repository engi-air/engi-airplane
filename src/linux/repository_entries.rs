//! Read-only worktree/PR opportunities below the live GTK session rows.
use super::widgets;
use crate::domain::repository_inventory::Candidate;
use gtk::prelude::*;

pub fn render(
    container: &gtk::Box,
    entries: &[Candidate],
    handle: &crate::actors::monitor::Handle,
) {
    for child in container.children() {
        container.remove(&child);
    }
    for entry in entries {
        let row = gtk::Box::new(gtk::Orientation::Vertical, 6);
        row.set_margin_start(16);
        row.set_margin_end(16);
        row.set_margin_top(12);
        row.set_margin_bottom(12);
        row.pack_start(
            &widgets::label(&entry.title, "title", true),
            false,
            false,
            0,
        );
        let caption = match entry.kind.as_str() {
            "resume" => "Saved Codex session",
            "pull_request" => "New session · No local worktree",
            _ => "New session · Worktree",
        };
        row.pack_start(&widgets::label(caption, "metadata", false), false, false, 0);
        row.pack_start(
            &widgets::label(&entry.repository_name, "metadata", true),
            false,
            false,
            0,
        );
        if let Some(path) = &entry.directory {
            let label = widgets::label(path, "metadata", true);
            label.set_selectable(true);
            row.pack_start(&label, false, false, 0);
        }
        if let Some(branch) = &entry.branch {
            row.pack_start(&widgets::label(branch, "metadata", true), false, false, 0);
        }
        if let Some(tree) = &entry.worktree {
            if tree.available == Some(false) {
                row.pack_start(
                    &widgets::label("Worktree folder is missing", "error", true),
                    false,
                    false,
                    0,
                );
            }
            if let Some(local) = &tree.local
                && local.dirty == Some(true)
            {
                let text = format!(
                    "+{}  −{}",
                    local.added.map(|v| v.to_string()).unwrap_or("?".into()),
                    local.removed.map(|v| v.to_string()).unwrap_or("?".into())
                );
                row.pack_start(&widgets::label(&text, "metadata", true), false, false, 0);
            }
        }
        for pr in &entry.pull_requests {
            let link = gtk::LinkButton::with_label(
                &pr.url,
                &format!("#{} {} → {}", pr.number, pr.title, pr.base),
            );
            row.pack_start(&link, false, false, 0);
            let status = if pr.state != "open" {
                pr.state.as_str()
            } else {
                pr.details
                    .as_ref()
                    .and_then(|d| d.review.as_deref())
                    .unwrap_or("Review unknown")
            };
            row.pack_start(&widgets::label(status, "metadata", false), false, false, 0);
        }
        let actions = gtk::FlowBox::new();
        actions.set_selection_mode(gtk::SelectionMode::None);
        actions.set_min_children_per_line(1);
        actions.set_max_children_per_line(3);
        actions.set_column_spacing(6);
        actions.set_row_spacing(6);
        let available = entry.directory.is_some()
            && entry
                .worktree
                .as_ref()
                .is_none_or(|t| t.available != Some(false));
        let mut controls = vec![("Refresh", "refresh", "")];
        if available {
            controls.extend([
                ("VS Code", "open", "vscode"),
                ("Remove…", "plan", "delete"),
                ("Commit…", "plan", "commit"),
                ("Discard…", "plan", "discard"),
            ]);
        } else {
            controls.push(("Create / restore…", "plan", "create"));
            if entry.directory.is_some() {
                controls.push(("Remove registration…", "plan", "delete"));
            }
        }
        for (title, action, value) in controls {
            let button = gtk::Button::with_label(title);
            let candidate = entry.id.clone();
            let monitor = handle.clone();
            if action == "plan" {
                button.set_sensitive(match value {
                    "delete" => {
                        entry.directory.as_deref() != Some(entry.repository.as_str())
                            && !entry.worktree.as_ref().is_some_and(|t| t.locked)
                    }
                    "commit" | "discard" => entry
                        .worktree
                        .as_ref()
                        .and_then(|t| t.local.as_ref())
                        .is_some_and(|l| l.dirty == Some(true)),
                    _ => !entry.worktree.as_ref().is_some_and(|t| t.locked),
                });
            }
            button.connect_clicked(move |_| {
                use crate::domain::repository_action::Request;
                let request = match action {
                    "refresh" => Request::Refresh {
                        candidate: candidate.clone(),
                    },
                    "open" => Request::Open {
                        candidate: candidate.clone(),
                        target: value.into(),
                    },
                    _ => Request::Plan {
                        candidate: candidate.clone(),
                        operation: value.into(),
                    },
                };
                let _ = monitor.send(crate::actors::monitor::Command::RepositoryAction(request));
            });
            actions.insert(&button, -1);
        }
        row.pack_start(&actions, false, false, 0);
        if let Some(error) = &entry.error {
            row.pack_start(&widgets::label(error, "metadata", true), false, false, 0);
        }
        container.pack_start(&row, false, false, 0);
    }
}
