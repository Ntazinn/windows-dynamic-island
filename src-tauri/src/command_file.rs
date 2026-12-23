//! Agent command channel: a local JSON file the island watches, so a local
//! agent (or script) can drive everything the island controls without
//! touching the mouse or the panel.
//!
//! Write `Documents/IlhaNta/island-command.json` with a fresh `id` per
//! command (rewriting the same id/content never reapplies, so toggles and
//! track skips are safe):
//!
//! ```json
//! {
//!   "id": "2026-01-01-1200-1",
//!   "brightness": { "main": 50, "side": 50 },
//!   "opacity": 90,
//!   "scale": 100,
//!   "module": "music",
//!   "gameMode": true,
//!   "hidden": false,
//!   "pinned": false,
//!   "collapse": false,
//!   "autostart": true,
//!   "notify": { "title": "Hi", "subtitle": "...", "seconds": 8, "module": "music" },
//!   "permissionAlert": { "active": true, "title": "...", "subtitle": "...", "seconds": 120 },
//!   "media": { "action": "pause", "volume": 50, "muted": false, "volumeTarget": "system" },
//!   "settings": { "appearance.opacity": 90 }
//! }
//! ```
//!
//! Every field is optional; only the ones present are applied. `settings`
//! is the generic escape hatch: any island setting key (the same flat keys
//! `settings.json` holds) can be set through it. `media.action` is one of
//! `play`, `pause`, `toggle`, `next`, `previous` (Windows media session,
//! the same path the music panel uses); `media.volume` is 0-100 for the
//! system output, or the player's own mixer entry with
//! `"volumeTarget": "app"`. `permissionAlert` only ever shows the alert
//! (it writes `permission-alert.json`); it can never approve anything.
//!
//! `Documents/IlhaNta/brightness-command.json` (`{"main": 50, "side": 50}`)
//! is kept as a small alias for brightness only.
//!
//! After each command (and whenever the visible state changes) the island
//! writes `Documents/IlhaNta/island-state.json` with the current values and
//! the last command's result, so the writer can read back proof instead of
//! assuming. Only island values go in there, never the whole settings map.

use std::path::PathBuf;
use std::sync::Arc;
use std::time::Duration;

use serde_json::{Map, Value, json};
use tauri::{AppHandle, Manager};

use crate::hub::Hub;
use crate::providers::{activities, brightness, music, now_ms};

const POLL: Duration = Duration::from_millis(500);

fn dir(app: &AppHandle) -> Option<PathBuf> {
    app.path().document_dir().ok().map(|docs| docs.join("IlhaNta"))
}

pub fn spawn(app: AppHandle, hub: Arc<Hub>) {
    std::thread::spawn(move || {
        let Some(dir) = dir(&app) else { return };
        let _ = std::fs::create_dir_all(&dir);
        // Content last applied per file: the idempotence key. A command is
        // applied once; the same file sitting there never reapplies.
        let mut last_command: Option<String> = None;
        let mut last_brightness: Option<String> = None;
        let mut last_result: Value = Value::Null;
        let mut last_state_text = String::new();
        // A command file left over from before startup must not fire on
        // launch (a stale "next track" would skip a song by itself).
        if let Ok(text) = std::fs::read_to_string(dir.join("island-command.json")) {
            last_command = Some(command_key(&text));
        }
        if let Ok(text) = std::fs::read_to_string(dir.join("brightness-command.json")) {
            last_brightness = Some(command_key(&text));
        }
        loop {
            std::thread::sleep(POLL);
            if let Ok(text) = std::fs::read_to_string(dir.join("island-command.json")) {
                let key = command_key(&text);
                if last_command.as_deref() != Some(key.as_str()) {
                    last_command = Some(key);
                    if let Ok(cmd) = serde_json::from_str::<Value>(&text) {
                        last_result = apply(&app, &hub, &dir, &cmd);
                    }
                }
            }
            if let Ok(text) = std::fs::read_to_string(dir.join("brightness-command.json")) {
                let key = command_key(&text);
                if last_brightness.as_deref() != Some(key.as_str()) {
                    last_brightness = Some(key);
                    if let Ok(cmd) = serde_json::from_str::<Value>(&text) {
                        let wrapped = json!({ "id": cmd["id"], "brightness": cmd });
                        last_result = apply(&app, &hub, &dir, &wrapped);
                    }
                }
            }
            // Mirror the current state for read-back proof.
            let state = state_json(&app, &hub, &last_result);
            let text = state.to_string();
            if text != last_state_text {
                last_state_text = text.clone();
                let _ = std::fs::write(dir.join("island-state.json"), text);
            }
        }
    });
}

/// Idempotence key: the command `id` when present, else the raw content.
fn command_key(text: &str) -> String {
    serde_json::from_str::<Value>(text)
        .ok()
        .and_then(|v| v["id"].as_str().map(str::to_string))
        .unwrap_or_else(|| text.trim().to_string())
}

fn percent(value: &Value, min: u64, max: u64) -> Option<u64> {
    value.as_u64().map(|v| v.clamp(min, max))
}

fn clean(value: &Value, max: usize) -> Option<String> {
    let text = value.as_str()?.trim().to_string();
    if text.is_empty() {
        return None;
    }
    Some(text.chars().take(max).collect())
}

fn apply(app: &AppHandle, hub: &Arc<Hub>, dir: &PathBuf, cmd: &Value) -> Value {
    let mut applied: Vec<String> = Vec::new();
    let mut errors: Vec<String> = Vec::new();

    if let Some(b) = cmd.get("brightness").filter(|b| b.is_object()) {
        let main = percent(&b["main"], 0, 100).map(|v| v as u32);
        let side = percent(&b["side"], 0, 100).map(|v| v as u32);
        if main.is_some() || side.is_some() {
            match brightness::command_set(main, side) {
                Ok(()) => applied.push("brightness".into()),
                Err(e) => errors.push(e),
            }
        }
    }
    if let Some(v) = percent(&cmd["opacity"], 40, 100) {
        crate::settings::set(app, "appearance.opacity", json!(v));
        applied.push("opacity".into());
    }
    if let Some(v) = percent(&cmd["scale"], 70, 120) {
        crate::settings::set(app, "appearance.scale", json!(v));
        applied.push("scale".into());
    }
    if let Some(v) = cmd["gameMode"].as_bool() {
        crate::settings::set(app, "island.gameMode", json!(v));
        applied.push("gameMode".into());
    }
    if let Some(v) = cmd["hidden"].as_bool() {
        crate::settings::set(app, crate::tray::HIDDEN_KEY, json!(v));
        applied.push("hidden".into());
    }
    if let Some(v) = cmd["autostart"].as_bool() {
        match crate::autostart::set(app, v) {
            Ok(_) => applied.push("autostart".into()),
            Err(e) => errors.push(format!("autostart: {e}")),
        }
    }
    if let Some(settings) = cmd["settings"].as_object() {
        for (key, value) in settings {
            let valid = !key.is_empty()
                && key.len() <= 128
                && key
                    .chars()
                    .all(|c| c.is_ascii_alphanumeric() || matches!(c, '.' | '-' | '_'));
            if valid && !value.is_null() {
                crate::settings::set(app, key, value.clone());
                applied.push(format!("settings.{key}"));
            } else {
                errors.push(format!("settings.{key}: invalid"));
            }
        }
    }
    if let Some(module) = clean(&cmd["module"], 128) {
        hub.transient("island://open-module", module);
        applied.push("module".into());
    }
    if let Some(v) = cmd["pinned"].as_bool() {
        hub.transient("island://pin", v);
        applied.push("pinned".into());
    }
    if cmd["collapse"].as_bool() == Some(true) {
        hub.transient("island://collapse", ());
        applied.push("collapse".into());
    }
    if let Some(notify) = cmd.get("notify").filter(|n| n.is_object()) {
        match activities::handle() {
            Some(list) => {
                let seconds = notify["seconds"].as_u64().unwrap_or(8).clamp(2, 3600);
                let module = clean(&notify["module"], 128);
                list.upsert(activities::Activity {
                    id: clean(&notify["id"], 64).unwrap_or_else(|| "agent-notify".into()),
                    title: clean(&notify["title"], 120).unwrap_or_default(),
                    subtitle: clean(&notify["subtitle"], 300),
                    caption: clean(&notify["caption"], 40),
                    icon: clean(&notify["icon"], 32).or_else(|| Some("bell".into())),
                    image: None,
                    // Ordinary notifications keep the island purple; amber
                    // is reserved for permission alerts.
                    color: clean(&notify["color"], 16)
                        .filter(|c| c.starts_with('#') && c[1..].chars().all(|ch| ch.is_ascii_hexdigit()))
                        .or_else(|| Some("#A855F7".into())),
                    progress: notify["progress"].as_f64().filter(|p| p.is_finite()).map(|p| p.clamp(0.0, 1.0)),
                    expires_at: Some(now_ms() + seconds * 1000),
                    priority: 80,
                    action: None,
                    style: activities::Style::Standard,
                    expand: true,
                    source: "agent".into(),
                    updated_at: 0,
                });
                if let Some(module) = module {
                    list.open_module(&module);
                }
                applied.push("notify".into());
            }
            None => errors.push("notify: activities not started".into()),
        }
    }
    if let Some(alert) = cmd.get("permissionAlert") {
        // Reuse the existing alert file/watcher: alert only, never approves.
        let body = if alert.as_bool() == Some(false) || alert["active"].as_bool() == Some(false) {
            json!({ "active": false })
        } else {
            json!({
                "active": true,
                "id": clean(&alert["id"], 64).unwrap_or_else(|| format!("cmd-{}", now_ms())),
                "title": clean(&alert["title"], 120),
                "subtitle": clean(&alert["subtitle"], 300),
                "caption": clean(&alert["caption"], 40),
                "seconds": alert["seconds"].as_u64().unwrap_or(120).clamp(10, 3600),
            })
        };
        match std::fs::write(dir.join("permission-alert.json"), body.to_string()) {
            Ok(()) => applied.push("permissionAlert".into()),
            Err(e) => errors.push(format!("permissionAlert: {e}")),
        }
    }
    if let Some(media) = cmd.get("media").filter(|m| m.is_object()) {
        if let Some(action) = clean(&media["action"], 16) {
            match music::control_session(&action, None) {
                Ok(true) => applied.push(format!("media.{action}")),
                Ok(false) => errors.push(format!("media.{action}: no media session")),
                Err(e) => errors.push(format!("media.{action}: {e}")),
            }
        }
        let level = percent(&media["volume"], 0, 100);
        let muted = media["muted"].as_bool();
        if level.is_some() || muted.is_some() {
            let target = clean(&media["volumeTarget"], 8).unwrap_or_else(|| "system".into());
            let app_id = hub
                .get(music::ID)
                .and_then(|m| m["appId"].as_str().map(str::to_string))
                .unwrap_or_default();
            let payload = json!({
                "target": target,
                "appId": app_id,
                "level": level.map(|v| v as f64 / 100.0),
                "muted": muted,
            });
            match music::volume::set(&payload) {
                Ok(()) => applied.push("media.volume".into()),
                Err(e) => errors.push(format!("media.volume: {e}")),
            }
        }
    }

    json!({
        "id": cmd["id"],
        "at": now_ms(),
        "applied": applied,
        "errors": errors,
    })
}

fn setting(app: &AppHandle, key: &str) -> Value {
    app.try_state::<crate::settings::Settings>()
        .and_then(|s| s.get(key))
        .unwrap_or(Value::Null)
}

fn state_json(app: &AppHandle, hub: &Arc<Hub>, last_result: &Value) -> Value {
    let brightness = hub.get(brightness::ID).unwrap_or(Value::Null);
    let monitor = |index: usize| {
        brightness["monitors"]
            .get(index)
            .map(|m| m["brightness"].clone())
            .unwrap_or(Value::Null)
    };
    let media = hub.get(music::ID).unwrap_or(Value::Null);
    let volume_percent = |v: &Value| {
        v["level"]
            .as_f64()
            .map(|l| json!((l * 100.0).round() as i64))
            .unwrap_or(Value::Null)
    };
    // Module on/off switches only (ids, no other setting values).
    let mut modules = Map::new();
    if let Some(settings) = app.try_state::<crate::settings::Settings>() {
        for (key, value) in settings.snapshot() {
            if key.starts_with("module.") && key.ends_with(".enabled") {
                modules.insert(key, value);
            }
        }
    }
    json!({
        "brightness": { "main": monitor(0), "side": monitor(1) },
        "opacity": setting(app, "appearance.opacity"),
        "scale": setting(app, "appearance.scale"),
        "gameMode": setting(app, "island.gameMode"),
        "hidden": setting(app, crate::tray::HIDDEN_KEY),
        "autostart": crate::autostart::is_enabled(app),
        "modules": modules,
        "media": {
            "available": media["available"],
            "playing": media["playing"],
            "title": media["title"],
            "artist": media["artist"],
            "appId": media["appId"],
            "canNext": media["canNext"],
            "canPrevious": media["canPrevious"],
            "volume": volume_percent(&media["volume"]),
            "muted": media["volume"]["muted"],
            "appVolume": volume_percent(&media["appVolume"]),
            "appMuted": media["appVolume"]["muted"],
        },
        "lastCommand": last_result,
    })
}
