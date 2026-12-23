//! Permission-request alert, driven by a JSON file an agent writes to
//! `Documents/IlhaNta/permission-alert.json`:
//!
//! ```json
//! {
//!   "active": true,
//!   "id": "2026-12-22-1330-1",
//!   "title": "Permission requested",
//!   "subtitle": "What is being asked. Approve in the official card.",
//!   "caption": "13:30",
//!   "seconds": 120
//! }
//! ```
//!
//! Writing `{"active": false}` (or deleting the file) clears the alert.
//! A new `id` shows it again; rewriting the same content does not.
//!
//! This is an alert only, by construction: the activity has no action and
//! no buttons, and nothing is ever written back to the file. Approving
//! stays in the official permission card, wherever that lives.

use std::path::PathBuf;
use std::time::Duration;

use serde::Deserialize;
use tauri::Manager;

use super::{Activities, Activity, Style};
use crate::providers::now_ms;

const ACTIVITY_ID: &str = "permission-alert";
const POLL: Duration = Duration::from_secs(1);
const DEFAULT_SECONDS: u64 = 120;

#[derive(Deserialize, Default)]
#[serde(default)]
struct PermissionAlert {
    active: bool,
    id: Option<String>,
    title: Option<String>,
    subtitle: Option<String>,
    caption: Option<String>,
    seconds: Option<u64>,
}

fn alert_path(activities: &Activities) -> Option<PathBuf> {
    activities
        .app()
        .path()
        .document_dir()
        .ok()
        .map(|docs| docs.join("IlhaNta").join("permission-alert.json"))
}

fn clean(value: Option<String>, max: usize) -> Option<String> {
    let value = value?.trim().to_string();
    if value.is_empty() {
        return None;
    }
    Some(value.chars().take(max).collect())
}

pub fn watch(activities: Activities) {
    let Some(path) = alert_path(&activities) else {
        return;
    };
    // Content key of the alert currently shown, so an unchanged file does
    // not re-peek the island on every poll.
    let mut shown: Option<String> = None;
    loop {
        std::thread::sleep(POLL);
        let parsed = match std::fs::read_to_string(&path) {
            Ok(text) => match serde_json::from_str::<PermissionAlert>(&text) {
                Ok(alert) => Some(alert),
                // Half-written file: keep whatever is shown until it parses.
                Err(_) => continue,
            },
            // Missing file = no request pending.
            Err(_) => None,
        };
        let Some(alert) = parsed.filter(|a| a.active) else {
            if shown.take().is_some() {
                activities.remove(ACTIVITY_ID);
            }
            continue;
        };
        let title = clean(alert.title, 120).unwrap_or_else(|| "Permission requested".into());
        let subtitle = clean(alert.subtitle, 300).unwrap_or_else(|| {
            "Approve in the official permission card. The island only alerts.".into()
        });
        // Always labelled, so it never reads as an ordinary notification.
        let caption = clean(alert.caption, 40).or_else(|| Some("PERMISSÃO AGUARDANDO".into()));
        let seconds = alert.seconds.unwrap_or(DEFAULT_SECONDS).clamp(10, 3600);
        let key = format!(
            "{}\u{1f}{title}\u{1f}{subtitle}\u{1f}{}\u{1f}{seconds}",
            alert.id.as_deref().unwrap_or_default(),
            caption.as_deref().unwrap_or_default()
        );
        if shown.as_deref() == Some(key.as_str()) {
            continue;
        }
        shown = Some(key);
        activities.upsert(Activity {
            id: ACTIVITY_ID.into(),
            title,
            subtitle: Some(subtitle),
            caption,
            icon: Some("lock".into()),
            image: None,
            // Amber, not the island purple: permission != ordinary notification.
            color: Some("#FF9F0A".into()),
            progress: None,
            expires_at: Some(now_ms() + seconds * 1000),
            priority: 90,
            // No action, no buttons: this can never approve anything.
            action: None,
            style: Style::Standard,
            expand: true,
            source: "permission".into(),
            updated_at: 0,
        });
    }
}
