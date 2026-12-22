//! GPU temperature through NVIDIA's NVML, loaded dynamically from the
//! driver already installed (`nvml.dll`): no extra driver, no admin.
//! On a machine without an NVIDIA GPU (or without the library) every
//! call answers `None` and the panel shows no temperature instead of
//! inventing one.

use std::ffi::c_void;
use std::sync::OnceLock;

use windows::Win32::System::LibraryLoader::{GetProcAddress, LoadLibraryW};
use windows::core::{HSTRING, PCSTR};

type NvmlInit = unsafe extern "C" fn() -> i32;
type NvmlDeviceByIndex = unsafe extern "C" fn(u32, *mut *mut c_void) -> i32;
type NvmlTemperature = unsafe extern "C" fn(*mut c_void, u32, *mut u32) -> i32;

/// NVML_TEMPERATURE_GPU.
const TEMPERATURE_GPU: u32 = 0;
const NVML_SUCCESS: i32 = 0;

struct Nvml {
    device: *mut c_void,
    temperature: NvmlTemperature,
}

// Only the monitor sampler thread reads the temperature; NVML itself is
// safe to call from one thread at a time.
unsafe impl Send for Nvml {}
unsafe impl Sync for Nvml {}

static NVML: OnceLock<Option<Nvml>> = OnceLock::new();

fn load() -> Option<Nvml> {
    // The driver puts nvml.dll in System32; older installs keep it with
    // the management tools.
    let candidates = [
        "nvml.dll",
        r"C:\Windows\System32\nvml.dll",
        r"C:\Program Files\NVIDIA Corporation\NVSMI\nvml.dll",
    ];
    let library = candidates
        .iter()
        .find_map(|path| unsafe { LoadLibraryW(&HSTRING::from(*path)) }.ok())?;
    unsafe {
        let init: NvmlInit = std::mem::transmute(GetProcAddress(
            library,
            PCSTR(b"nvmlInit_v2\0".as_ptr()),
        )?);
        if init() != NVML_SUCCESS {
            return None;
        }
        let by_index: NvmlDeviceByIndex = std::mem::transmute(GetProcAddress(
            library,
            PCSTR(b"nvmlDeviceGetHandleByIndex_v2\0".as_ptr()),
        )?);
        let temperature: NvmlTemperature = std::mem::transmute(GetProcAddress(
            library,
            PCSTR(b"nvmlDeviceGetTemperature\0".as_ptr()),
        )?);
        let mut device: *mut c_void = std::ptr::null_mut();
        if by_index(0, &mut device) != NVML_SUCCESS || device.is_null() {
            return None;
        }
        Some(Nvml {
            device,
            temperature,
        })
    }
}

/// GPU temperature in Celsius, when NVML answers with a plausible value.
pub fn gpu_temperature_c() -> Option<f32> {
    let nvml = NVML.get_or_init(load).as_ref()?;
    let mut celsius = 0u32;
    let status = unsafe { (nvml.temperature)(nvml.device, TEMPERATURE_GPU, &mut celsius) };
    (status == NVML_SUCCESS && (5..=120).contains(&celsius)).then_some(celsius as f32)
}
