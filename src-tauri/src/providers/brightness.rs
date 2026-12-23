//! Monitor brightness over DDC/CI (VCP code 0x10), one slider per physical
//! monitor, primary first. Monitors that refuse DDC/CI report
//! `supported: false` and their slider stays disabled: nothing is faked.
//!
//! After reading or setting, the current values are also written to
//! `Documents/IlhaNta/brightness-state.json` (`{"main": 80, "side": 60}`,
//! percent) so a local plugin panel that only reads files can show the
//! real values. The plugin cannot set brightness; this provider can.

use std::sync::{Arc, Mutex, OnceLock};

use serde::Serialize;
use serde_json::Value;
use tauri::Manager;
use windows::Win32::Devices::Display::{
    DestroyPhysicalMonitors, GetNumberOfPhysicalMonitorsFromHMONITOR,
    GetPhysicalMonitorsFromHMONITOR, GetVCPFeatureAndVCPFeatureReply, PHYSICAL_MONITOR,
    SetVCPFeature,
};
use windows::core::BOOL;
use windows::Win32::Foundation::{HANDLE, LPARAM, RECT};
use windows::Win32::Graphics::Gdi::{
    EnumDisplayMonitors, GetMonitorInfoW, HDC, HMONITOR, MONITORINFO,
};

use super::Provider;
use crate::hub::Hub;

pub const ID: &str = "brightness";
/// VCP code for luminance (brightness).
const VCP_BRIGHTNESS: u8 = 0x10;
const MONITORINFOF_PRIMARY: u32 = 1;

#[derive(Debug, Clone, PartialEq, Serialize, Default)]
#[serde(rename_all = "camelCase")]
struct MonitorBrightness {
    /// Physical monitor description from Windows (often generic).
    name: String,
    primary: bool,
    /// Percent, when the monitor answered over DDC/CI.
    brightness: Option<u32>,
    supported: bool,
}

#[derive(Debug, Clone, PartialEq, Serialize, Default)]
struct BrightnessState {
    monitors: Vec<MonitorBrightness>,
}

/// One physical monitor handle, closed on drop.
struct Physical {
    handle: HANDLE,
    name: String,
    primary: bool,
}

impl Drop for Physical {
    fn drop(&mut self) {
        let monitors = [PHYSICAL_MONITOR {
            hPhysicalMonitor: self.handle,
            szPhysicalMonitorDescription: [0; 128],
        }];
        unsafe {
            let _ = DestroyPhysicalMonitors(&monitors);
        }
    }
}

unsafe extern "system" fn collect_monitor(
    monitor: HMONITOR,
    _hdc: HDC,
    _rect: *mut RECT,
    data: LPARAM,
) -> BOOL {
    let list = unsafe { &mut *(data.0 as *mut Vec<HMONITOR>) };
    list.push(monitor);
    BOOL(1)
}

fn display_monitors() -> Vec<HMONITOR> {
    let mut list: Vec<HMONITOR> = Vec::new();
    unsafe {
        let _ = EnumDisplayMonitors(
            None,
            None,
            Some(collect_monitor),
            LPARAM(&mut list as *mut Vec<HMONITOR> as isize),
        );
    }
    list
}

fn is_primary(monitor: HMONITOR) -> bool {
    let mut info = MONITORINFO {
        cbSize: std::mem::size_of::<MONITORINFO>() as u32,
        ..Default::default()
    };
    unsafe { GetMonitorInfoW(monitor, &mut info) }.as_bool()
        && info.dwFlags & MONITORINFOF_PRIMARY != 0
}

/// Every physical monitor, primary first.
fn physical_monitors() -> Vec<Physical> {
    let mut out = Vec::new();
    for monitor in display_monitors() {
        let primary = is_primary(monitor);
        let mut count = 0u32;
        if unsafe { GetNumberOfPhysicalMonitorsFromHMONITOR(monitor, &mut count) }.is_err()
            || count == 0
        {
            continue;
        }
        let mut physical = vec![PHYSICAL_MONITOR::default(); count as usize];
        if unsafe { GetPhysicalMonitorsFromHMONITOR(monitor, &mut physical) }.is_err() {
            continue;
        }
        for entry in physical {
            // Copy out of the packed struct before taking references.
            let description = entry.szPhysicalMonitorDescription;
            let end = description
                .iter()
                .position(|&c| c == 0)
                .unwrap_or(description.len());
            let name = String::from_utf16_lossy(&description[..end])
                .trim()
                .to_string();
            out.push(Physical {
                handle: entry.hPhysicalMonitor,
                name,
                primary,
            });
        }
    }
    out.sort_by_key(|m| !m.primary);
    out
}

/// Current brightness as (percent, raw current, raw maximum).
fn read_brightness(monitor: &Physical) -> Option<(u32, u32, u32)> {
    let (mut current, mut maximum) = (0u32, 0u32);
    let ok = unsafe {
        GetVCPFeatureAndVCPFeatureReply(
            monitor.handle,
            VCP_BRIGHTNESS,
            None,
            &mut current,
            Some(&mut maximum),
        )
    };
    if ok == 0 || maximum == 0 {
        return None;
    }
    let percent = (current as u64 * 100 / maximum as u64) as u32;
    Some((percent.min(100), current, maximum))
}

fn read_state() -> BrightnessState {
    let monitors = physical_monitors()
        .iter()
        .map(|m| {
            let reading = read_brightness(m);
            MonitorBrightness {
                name: m.name.clone(),
                primary: m.primary,
                brightness: reading.map(|(percent, _, _)| percent),
                supported: reading.is_some(),
            }
        })
        .collect();
    BrightnessState { monitors }
}

fn set_brightness(index: usize, percent: u32) -> bool {
    let monitors = physical_monitors();
    let Some(monitor) = monitors.get(index) else {
        return false;
    };
    let Some((_, _, maximum)) = read_brightness(monitor) else {
        return false;
    };
    let raw = (percent.min(100) as u64 * maximum as u64 / 100) as u32;
    (unsafe { SetVCPFeature(monitor.handle, VCP_BRIGHTNESS, raw) }) != 0
}

struct Ctx {
    hub: Arc<Hub>,
    state: Mutex<BrightnessState>,
}

impl Ctx {
    /// Re-reads every monitor over DDC/CI, publishes, and mirrors the real
    /// values to the JSON file a read-only plugin panel can display.
    fn refresh(&self) {
        let state = read_state();
        self.write_state_file(&state);
        *self.state.lock().unwrap() = state.clone();
        self.hub.publish(ID, &state);
    }

    fn write_state_file(&self, state: &BrightnessState) {
        let Some(dir) = self
            .hub
            .app()
            .path()
            .document_dir()
            .ok()
            .map(|docs| docs.join("IlhaNta"))
        else {
            return;
        };
        let value = |index: usize| {
            state
                .monitors
                .get(index)
                .and_then(|m| m.brightness)
                .map(Value::from)
                .unwrap_or(Value::Null)
        };
        let text = serde_json::json!({ "main": value(0), "side": value(1) }).to_string();
        if std::fs::create_dir_all(&dir).is_ok() {
            let _ = std::fs::write(dir.join("brightness-state.json"), text);
        }
    }
}

static CTX: OnceLock<Arc<Ctx>> = OnceLock::new();

/// Set brightness from the agent command file (`command_file.rs`), then
/// re-read and publish the real values like the panel sliders do.
pub fn command_set(main: Option<u32>, side: Option<u32>) -> Result<(), String> {
    // DDC/CI occasionally refuses a single set (seen live on the primary
    // monitor) and accepts the retry; try each monitor a few times and
    // still attempt the other one when the first fails.
    let mut errors = Vec::new();
    for (index, value) in [(0, main), (1, side)] {
        if let Some(value) = value {
            let mut done = false;
            for attempt in 0..3 {
                if attempt > 0 {
                    std::thread::sleep(std::time::Duration::from_millis(350));
                }
                if set_brightness(index, value) {
                    done = true;
                    break;
                }
            }
            if !done {
                errors.push(format!("brightness: monitor {index} refused DDC/CI"));
            }
        }
    }
    if let Some(ctx) = CTX.get() {
        ctx.refresh();
    }
    if errors.is_empty() {
        Ok(())
    } else {
        Err(errors.join("; "))
    }
}

#[derive(Default)]
pub struct BrightnessProvider {
    ctx: Mutex<Option<Arc<Ctx>>>,
}

impl Provider for BrightnessProvider {
    fn id(&self) -> &'static str {
        ID
    }

    fn start(self: Arc<Self>, hub: Arc<Hub>) {
        let ctx = Arc::new(Ctx {
            hub,
            state: Mutex::default(),
        });
        *self.ctx.lock().unwrap() = Some(ctx.clone());
        let _ = CTX.set(ctx.clone());
        // DDC/CI can be slow: first read off the startup path.
        std::thread::spawn(move || ctx.refresh());
    }

    fn action(&self, action: &str, payload: Value) -> Result<Value, String> {
        let ctx = self
            .ctx
            .lock()
            .unwrap()
            .clone()
            .ok_or("brightness not started")?;
        match action {
            // The panel opened: show the monitors' real current values.
            "refresh" => ctx.refresh(),
            "set" => {
                let index = payload["index"].as_u64().unwrap_or(0) as usize;
                let value = payload["value"].as_u64().unwrap_or(0) as u32;
                if !set_brightness(index, value) {
                    return Err("monitor refused DDC/CI brightness".into());
                }
                ctx.refresh();
            }
            _ => return Err(format!("{ID}: unknown action '{action}'")),
        }
        Ok(Value::Null)
    }
}
