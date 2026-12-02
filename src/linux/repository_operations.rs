//! Native GTK confirmations for the shared monitor-owned operation protocol.
use super::widgets;
use crate::{
    actors::monitor,
    domain::repository_action::{Request, Status},
};
use gtk::prelude::*;
pub struct Panel {
    dialog: gtk::Dialog,
    signature: String,
    message: gtk::Entry,
}
pub fn sync(
    parent: &gtk::Window,
    status: &Status,
    handle: &monitor::Handle,
    slot: &mut Option<Panel>,
) {
    let signature = serde_json::to_string(status).unwrap_or_default();
    if slot
        .as_ref()
        .is_some_and(|panel| panel.signature == signature)
    {
        return;
    }
    let draft = slot
        .as_ref()
        .map(|p| p.message.text().to_string())
        .unwrap_or_default();
    if let Some(panel) = slot.take() {
        unsafe {
            panel.dialog.destroy();
        }
    }
    if status.phase.is_empty() && status.error.is_none() {
        return;
    }
    let busy = matches!(status.phase.as_str(), "planning" | "running");
    let dialog = gtk::Dialog::with_buttons(
        Some(
            status
                .plan
                .as_ref()
                .map(|p| p.title.as_str())
                .unwrap_or("Worktree operation"),
        ),
        Some(parent),
        gtk::DialogFlags::MODAL,
        &[(
            if status.phase == "done" {
                "Close"
            } else {
                "Cancel"
            },
            gtk::ResponseType::Cancel,
        )],
    );
    dialog.set_default_size(440, 1);
    dialog.set_default_response(gtk::ResponseType::Cancel);
    let area = dialog.content_area();
    area.set_spacing(10);
    area.set_margin_start(16);
    area.set_margin_end(16);
    area.set_margin_top(16);
    area.set_margin_bottom(16);
    let message = gtk::Entry::new();
    message.set_placeholder_text(Some("Commit message"));
    message.set_text(&draft);
    if let Some(plan) = &status.plan {
        area.pack_start(
            &widgets::label(&plan.path, "metadata", true),
            false,
            false,
            0,
        );
        if let Some(branch) = &plan.branch {
            area.pack_start(
                &widgets::label(&format!("Branch: {branch}"), "metadata", true),
                false,
                false,
                0,
            );
        }
        area.pack_start(
            &widgets::label(&format!("HEAD: {}", plan.head), "metadata", true),
            false,
            false,
            0,
        );
        if let Some(head) = &plan.origin_head {
            area.pack_start(
                &widgets::label(&format!("Origin HEAD: {head}"), "metadata", true),
                false,
                false,
                0,
            );
        }
        for warning in &plan.warnings {
            area.pack_start(&widgets::label(warning, "metadata", true), false, false, 0);
        }
        if !plan.files.is_empty() {
            let scroll = gtk::ScrolledWindow::new(gtk::Adjustment::NONE, gtk::Adjustment::NONE);
            scroll.set_size_request(-1, 160);
            let text = plan
                .files
                .iter()
                .map(|f| format!("{}  {}", f.status, f.path))
                .collect::<Vec<_>>()
                .join("\n");
            scroll.add(&widgets::label(&text, "metadata", false));
            area.pack_start(&scroll, false, false, 0);
        }
        if plan.message_required && status.phase == "preview" {
            area.pack_start(&message, false, false, 0);
            message.set_sensitive(!busy);
        }
        if status.phase == "preview" {
            for (index, choice) in plan.choices.iter().enumerate() {
                let button =
                    dialog.add_button(&choice.title, gtk::ResponseType::Other(index as u16 + 1));
                if plan.message_required {
                    button.set_sensitive(!draft.trim().is_empty());
                    message.connect_changed(move |entry| {
                        button.set_sensitive(!entry.text().trim().is_empty())
                    });
                }
            }
        }
    }
    if busy {
        let spinner = gtk::Spinner::new();
        spinner.start();
        area.pack_start(&spinner, false, false, 0);
        if let Some(button) = dialog.widget_for_response(gtk::ResponseType::Cancel) {
            button.set_sensitive(false);
        }
    }
    if let Some(text) = &status.message {
        area.pack_start(&widgets::label(text, "metadata", true), false, false, 0);
    }
    if let Some(text) = &status.error {
        area.pack_start(&widgets::label(text, "error", true), false, false, 0);
    }
    let plan = status.plan.clone();
    let input = message.clone();
    let monitor = handle.clone();
    dialog.connect_response(move |_, response| {
        if busy {
            return;
        }
        let request =
            if let (gtk::ResponseType::Other(index), Some(plan)) = (response, plan.as_ref()) {
                if let Some(choice) = plan.choices.get(index.saturating_sub(1) as usize) {
                    Request::Confirm {
                        id: plan.id.clone(),
                        option: choice.id.clone(),
                        message: input.text().to_string(),
                    }
                } else {
                    return;
                }
            } else {
                Request::Cancel
            };
        let _ = monitor.send(monitor::Command::RepositoryAction(request));
    });
    dialog.connect_delete_event(move |_, _| gtk::glib::Propagation::Stop);
    dialog.show_all();
    slot.replace(Panel {
        dialog,
        signature,
        message,
    });
}
