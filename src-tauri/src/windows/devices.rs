//! Camera device enumeration and notification through SetupAPI / Configuration Manager.
//!
//! * `enumerate_cameras` lists present imaging devices (the camera class) using SetupAPI.
//! * `spawn_device_watcher` registers for device interface notifications on a hidden
//!   window. It is event driven; the 3 second enumeration poll in the runtime is only a fallback.
//! * `set_device_enabled` uses Configuration Manager (CfgMgr32) to disable or enable one
//!   specific device instance. It requires administrator rights.

use std::ffi::c_void;
use std::sync::mpsc::Sender;
use std::sync::{Mutex, OnceLock};

use ::windows::core::{GUID, PCWSTR};
use ::windows::Win32::Devices::DeviceAndDriverInstallation::*;
use ::windows::Win32::Foundation::*;
use ::windows::Win32::Graphics::Gdi::HBRUSH;
use ::windows::Win32::System::LibraryLoader::GetModuleHandleW;
use ::windows::Win32::UI::WindowsAndMessaging::*;

/// GUID_DEVINTERFACE_IMAGE — the legacy imaging interface class.
pub const GUID_DEVINTERFACE_IMAGE: GUID = GUID::from_u128(0x6bdd1fc6_810f_11d0_bec7_08002be2092f);
/// KSCATEGORY_VIDEO_CAMERA — the interface class Windows 10/11 registers webcams under.
pub const KSCATEGORY_VIDEO_CAMERA: GUID = GUID::from_u128(0xe5323777_f976_4f5b_9b55_b94699c46e44);
/// KSCATEGORY_VIDEO — the older kernel streaming video interface class.
pub const KSCATEGORY_VIDEO: GUID = GUID::from_u128(0x6994ad05_93ef_11d0_a3cc_00a0c9223196);

/// Interface classes to scan, most specific first. On Windows 10/11 webcams usually expose
/// KSCATEGORY_VIDEO_CAMERA; a machine can return devices under more than one class, so the
/// results are merged and de-duplicated by instance ID.
const CAMERA_INTERFACE_CLASSES: [GUID; 3] = [KSCATEGORY_VIDEO_CAMERA, KSCATEGORY_VIDEO, GUID_DEVINTERFACE_IMAGE];

#[derive(Debug, Clone)]
pub struct RawCamera {
    pub instance_id: String,
    pub friendly_name: String,
    pub manufacturer: Option<String>,
}

fn wide(s: &str) -> Vec<u16> {
    s.encode_utf16().chain(std::iter::once(0)).collect()
}

fn from_wide_buf(buf: &[u16]) -> String {
    let end = buf.iter().position(|&c| c == 0).unwrap_or(buf.len());
    String::from_utf16_lossy(&buf[..end])
}

fn boxed_to_string(buf: &[u8]) -> String {
    let units: Vec<u16> = buf
        .chunks_exact(2)
        .map(|c| u16::from_ne_bytes([c[0], c[1]]))
        .take_while(|&c| c != 0)
        .collect();
    String::from_utf16_lossy(&units)
}

unsafe fn registry_property(
    hdev: HDEVINFO,
    devinfo: &SP_DEVINFO_DATA,
    prop: SETUP_DI_REGISTRY_PROPERTY,
) -> Option<String> {
    let mut buf = [0u8; 512];
    let mut required = 0u32;
    SetupDiGetDeviceRegistryPropertyW(hdev, devinfo, prop, None, Some(&mut buf), Some(&mut required))
        .ok()?;
    let s = boxed_to_string(&buf);
    if s.trim().is_empty() {
        None
    } else {
        Some(s.trim().to_string())
    }
}

unsafe fn device_instance_id(devinfo: &SP_DEVINFO_DATA) -> Option<String> {
    let mut buf = [0u16; 512];
    let cr = CM_Get_Device_IDW(devinfo.DevInst, &mut buf, 0);
    if cr == CR_SUCCESS {
        Some(from_wide_buf(&buf))
    } else {
        None
    }
}

/// Enumerate present imaging devices (webcams) from the Windows device tree.
pub fn enumerate_cameras() -> Result<Vec<RawCamera>, String> {
    let mut out: Vec<RawCamera> = Vec::new();
    let mut first_error: Option<String> = None;
    for class in CAMERA_INTERFACE_CLASSES {
        if let Err(e) = unsafe { enumerate_class(&class, &mut out) } {
            if first_error.is_none() {
                first_error = Some(e);
            }
        }
    }
    if out.is_empty() {
        if let Some(e) = first_error {
            return Err(e);
        }
    }
    Ok(out)
}

unsafe fn enumerate_class(class: &GUID, out: &mut Vec<RawCamera>) -> Result<(), String> {
    {
        let hdev = SetupDiGetClassDevsW(
            Some(class),
            PCWSTR::null(),
            None,
            DIGCF_PRESENT | DIGCF_DEVICEINTERFACE,
        )
        .map_err(|e| format!("SetupDiGetClassDevsW failed: {e}"))?;

        let mut index = 0u32;
        loop {
            let mut did = SP_DEVICE_INTERFACE_DATA {
                cbSize: std::mem::size_of::<SP_DEVICE_INTERFACE_DATA>() as u32,
                ..Default::default()
            };
            if SetupDiEnumDeviceInterfaces(hdev, None, class, index, &mut did).is_err() {
                break;
            }
            index += 1;

            let mut required = 0u32;
            let _ = SetupDiGetDeviceInterfaceDetailW(hdev, &did, None, 0, Some(&mut required), None);
            if required < 8 {
                continue;
            }
            let mut buffer: Vec<u8> = vec![0u8; required as usize];
            let cb = std::mem::size_of::<SP_DEVICE_INTERFACE_DETAIL_DATA_W>() as u32;
            buffer[0..4].copy_from_slice(&cb.to_ne_bytes());
            let mut devinfo = SP_DEVINFO_DATA {
                cbSize: std::mem::size_of::<SP_DEVINFO_DATA>() as u32,
                ..Default::default()
            };
            let detail_ptr = buffer.as_mut_ptr() as *mut SP_DEVICE_INTERFACE_DETAIL_DATA_W;
            if SetupDiGetDeviceInterfaceDetailW(hdev, &did, Some(detail_ptr), required, None, Some(&mut devinfo))
                .is_err()
            {
                continue;
            }
            let instance_id = match device_instance_id(&devinfo) {
                Some(id) if !id.is_empty() => id,
                _ => boxed_to_string(&buffer[4..]),
            };
            if out.iter().any(|c| c.instance_id == instance_id) {
                continue;
            }
            let friendly = registry_property(hdev, &devinfo, SPDRP_FRIENDLYNAME)
                .or_else(|| registry_property(hdev, &devinfo, SPDRP_DEVICEDESC))
                .unwrap_or_else(|| "Unknown camera".to_string());
            let manufacturer = registry_property(hdev, &devinfo, SPDRP_MFG);
            out.push(RawCamera {
                instance_id,
                friendly_name: friendly,
                manufacturer,
            });
        }
        let _ = SetupDiDestroyDeviceInfoList(hdev);
    }
    Ok(())
}

// ---------------------------------------------------------------------------
// Device notifications (event driven)
// ---------------------------------------------------------------------------

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DeviceWatchEvent {
    Arrival,
    Removal,
    Changed,
}

static WATCH_TX: OnceLock<Mutex<Option<Sender<DeviceWatchEvent>>>> = OnceLock::new();

unsafe extern "system" fn wnd_proc(hwnd: HWND, msg: u32, wparam: WPARAM, lparam: LPARAM) -> LRESULT {
    if msg == WM_DEVICECHANGE {
        let code = wparam.0 as u32;
        let kind = match code {
            DBT_DEVICEARRIVAL => Some(DeviceWatchEvent::Arrival),
            DBT_DEVICEREMOVECOMPLETE => Some(DeviceWatchEvent::Removal),
            DBT_DEVNODES_CHANGED => Some(DeviceWatchEvent::Changed),
            _ => None,
        };
        if let Some(kind) = kind {
            if let Some(tx) = WATCH_TX.get().and_then(|m| m.lock().ok()).and_then(|g| g.clone()) {
                let _ = tx.send(kind);
            }
        }
        return LRESULT(1);
    }
    DefWindowProcW(hwnd, msg, wparam, lparam)
}

/// Start a background thread with a hidden window that receives device interface
/// notifications for imaging devices (camera arrival / removal).
pub fn spawn_device_watcher(tx: Sender<DeviceWatchEvent>) -> std::io::Result<std::thread::JoinHandle<()>> {
    let cell = WATCH_TX.get_or_init(|| Mutex::new(None));
    if let Ok(mut guard) = cell.lock() {
        *guard = Some(tx);
    }
    std::thread::Builder::new()
        .name("camguard-device-watch".into())
        .spawn(|| unsafe {
            let hmodule = match GetModuleHandleW(None) {
                Ok(h) => h,
                Err(_) => return,
            };
            let hinstance = HINSTANCE(hmodule.0);
            let class_name = wide("CamGuardDeviceWatchWindow");
            let wc = WNDCLASSEXW {
                cbSize: std::mem::size_of::<WNDCLASSEXW>() as u32,
                style: WNDCLASS_STYLES(0),
                lpfnWndProc: Some(wnd_proc),
                cbClsExtra: 0,
                cbWndExtra: 0,
                hInstance: hinstance,
                hIcon: HICON::default(),
                hCursor: HCURSOR::default(),
                hbrBackground: HBRUSH::default(),
                lpszMenuName: PCWSTR::null(),
                lpszClassName: PCWSTR(class_name.as_ptr()),
                hIconSm: HICON::default(),
            };
            RegisterClassExW(&wc);
            let hwnd = match CreateWindowExW(
                WINDOW_EX_STYLE(0),
                PCWSTR(class_name.as_ptr()),
                PCWSTR(class_name.as_ptr()),
                WS_OVERLAPPED,
                0,
                0,
                0,
                0,
                None,
                None,
                Some(hinstance),
                None,
            ) {
                Ok(h) if !h.0.is_null() => h,
                _ => return,
            };

            // Register for every interface class CamGuard enumerates, so arrival and removal
            // notifications are delivered for the same devices.
            let mut notify_handles = Vec::new();
            for class in CAMERA_INTERFACE_CLASSES {
                let filter = DEV_BROADCAST_DEVICEINTERFACE_W {
                    dbcc_size: std::mem::size_of::<DEV_BROADCAST_DEVICEINTERFACE_W>() as u32,
                    dbcc_devicetype: DBT_DEVTYP_DEVICEINTERFACE.0,
                    dbcc_reserved: 0,
                    dbcc_classguid: class,
                    dbcc_name: [0],
                };
                if let Ok(h) = RegisterDeviceNotificationW(
                    HANDLE(hwnd.0),
                    &filter as *const _ as *const c_void,
                    DEVICE_NOTIFY_WINDOW_HANDLE,
                ) {
                    notify_handles.push(h);
                }
            }

            let mut msg = MSG::default();
            while GetMessageW(&mut msg, None, 0, 0).as_bool() {
                let _ = TranslateMessage(&msg);
                DispatchMessageW(&msg);
            }
        })
}

// ---------------------------------------------------------------------------
// Advanced recovery: enable / disable one device instance
// ---------------------------------------------------------------------------

/// Disable or enable exactly one device instance through Configuration Manager.
/// Returns an error if the caller is not elevated or the device cannot be located.
pub fn set_device_enabled(instance_id: &str, enable: bool) -> Result<(), String> {
    if !super::system::is_elevated() {
        return Err("Administrator privileges are required to change the device state.".into());
    }
    if instance_id.trim().is_empty() {
        return Err("Device instance ID is empty.".into());
    }
    unsafe {
        let id = wide(instance_id);
        let mut devinst = 0u32;
        let cr = CM_Locate_DevNodeW(&mut devinst, PCWSTR(id.as_ptr()), CM_LOCATE_DEVNODE_NORMAL);
        if cr != CR_SUCCESS {
            return Err(format!("Device instance was not found (CM error {})", cr.0));
        }
        let cr = if enable {
            CM_Enable_DevNode(devinst, 0)
        } else {
            // CM_DISABLE_UI_NOT_OK = 0x00000001 (suppress UI prompts)
            CM_Disable_DevNode(devinst, 1)
        };
        if cr != CR_SUCCESS {
            return Err(format!(
                "Windows rejected the device state change (CM error {})",
                cr.0
            ));
        }
        Ok(())
    }
}
