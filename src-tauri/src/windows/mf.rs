//! Windows Media Foundation integration.
//!
//! * `enumerate_names` lists capture devices visible to the Media Foundation capture stack.
//! * `verify_capture` opens the camera source, requests one frame and reads it. It must only
//!   be called when no other application is capturing and no meeting is active.
//!
//! CamGuard never stores frames. The sample is dropped immediately after it is read.

use std::cell::Cell;
use std::sync::OnceLock;
use std::time::{Duration, Instant};

use ::windows::core::PWSTR;
use ::windows::Win32::Media::MediaFoundation::*;
use ::windows::Win32::System::Com::*;

thread_local! {
    static COM_INITIALIZED: Cell<bool> = const { Cell::new(false) };
}

static MF_STARTUP: OnceLock<Result<(), String>> = OnceLock::new();

/// Media Foundation is started once per process, but COM must be initialized on every thread
/// that calls into it. The runtime verifies the camera from pooled worker threads, so this is
/// done per thread instead of once per process.
fn ensure_mf() -> Result<(), String> {
    COM_INITIALIZED.with(|initialized| {
        if !initialized.get() {
            // S_FALSE or RPC_E_CHANGED_MODE mean the thread already has an apartment.
            let _ = unsafe { CoInitializeEx(None, COINIT_MULTITHREADED) };
            initialized.set(true);
        }
    });
    MF_STARTUP
        .get_or_init(|| unsafe { MFStartup(MF_VERSION, MFSTARTUP_FULL).map_err(|e| format!("MFStartup failed: {e}")) })
        .clone()
}

unsafe fn friendly_name(activate: &IMFActivate) -> Option<String> {
    let mut value = PWSTR::null();
    let mut len = 0u32;
    activate
        .GetAllocatedString(&MF_DEVSOURCE_ATTRIBUTE_FRIENDLY_NAME, &mut value, &mut len)
        .ok()?;
    if value.is_null() {
        return None;
    }
    let slice = std::slice::from_raw_parts(value.0, len as usize);
    let s = String::from_utf16_lossy(slice);
    CoTaskMemFree(Some(value.0 as *const _));
    Some(s)
}

unsafe fn activate_list() -> Result<Vec<IMFActivate>, String> {
    ensure_mf()?;
    let mut attrs: Option<IMFAttributes> = None;
    MFCreateAttributes(&mut attrs, 1).map_err(|e| format!("MFCreateAttributes failed: {e}"))?;
    let attrs = attrs.ok_or_else(|| "MFCreateAttributes returned no object".to_string())?;
    attrs
        .SetGUID(
            &MF_DEVSOURCE_ATTRIBUTE_SOURCE_TYPE,
            &MF_DEVSOURCE_ATTRIBUTE_SOURCE_TYPE_VIDCAP_GUID,
        )
        .map_err(|e| format!("SetGUID failed: {e}"))?;

    let mut ptr: *mut Option<IMFActivate> = std::ptr::null_mut();
    let mut count = 0u32;
    MFEnumDeviceSources(&attrs, &mut ptr, &mut count).map_err(|e| format!("MFEnumDeviceSources failed: {e}"))?;
    let mut list = Vec::new();
    if !ptr.is_null() {
        let slice = std::slice::from_raw_parts(ptr, count as usize);
        for item in slice {
            if let Some(a) = item {
                list.push(a.clone());
            }
        }
        CoTaskMemFree(Some(ptr as *const _));
    }
    Ok(list)
}

/// Friendly names of the video capture devices visible to Media Foundation.
pub fn enumerate_names() -> Result<Vec<String>, String> {
    unsafe {
        let list = activate_list()?;
        Ok(list.iter().filter_map(|a| friendly_name(a)).collect())
    }
}

/// Try to deliver one frame from the capture stack without keeping any data.
/// Returns a short technical description on success, or an error message.
pub fn verify_capture(friendly_name_hint: Option<&str>) -> Result<String, String> {
    unsafe {
        let list = activate_list()?;
        if list.is_empty() {
            return Err("No capture device is visible to Media Foundation".into());
        }
        let chosen = match friendly_name_hint {
            Some(hint) => list
                .iter()
                .find(|a| {
                    friendly_name(a)
                        .map(|n| crate::camera::names_match(&n, hint))
                        .unwrap_or(false)
                })
                .ok_or_else(|| {
                    format!("The selected camera ({hint}) is not visible to the Media Foundation capture stack")
                })?,
            None => &list[0],
        };

        let result = read_one_frame(chosen);
        // Always shut the device down. Releasing the interface alone does not guarantee that
        // the camera (and its LED) is released for other applications.
        let _ = chosen.ShutdownObject();
        result
    }
}

unsafe fn read_one_frame(chosen: &IMFActivate) -> Result<String, String> {
    let source: IMFMediaSource = chosen
        .ActivateObject()
        .map_err(|e| format!("Could not activate camera source: {e}"))?;

    let reader = MFCreateSourceReaderFromMediaSource(&source, None)
        .map_err(|e| format!("Source reader creation failed: {e}"))?;
    let stream_index = MF_SOURCE_READER_FIRST_VIDEO_STREAM.0 as u32;

    // Prefer RGB32, fall back to NV12.
    let mut type_set = false;
    let mut last_err = String::new();
    for subtype in [MFVideoFormat_RGB32, MFVideoFormat_NV12] {
        let media_type = MFCreateMediaType().map_err(|e| format!("MFCreateMediaType failed: {e}"))?;
        media_type
            .SetGUID(&MF_MT_MAJOR_TYPE, &MFMediaType_Video)
            .map_err(|e| format!("SetGUID major type failed: {e}"))?;
        media_type
            .SetGUID(&MF_MT_SUBTYPE, &subtype)
            .map_err(|e| format!("SetGUID subtype failed: {e}"))?;
        match reader.SetCurrentMediaType(stream_index, None, &media_type) {
            Ok(()) => {
                type_set = true;
                break;
            }
            Err(e) => last_err = format!("{e}"),
        }
    }
    if !type_set {
        return Err(format!("Camera rejected the requested frame format: {last_err}"));
    }

    // The first ReadSample call after starting a stream often returns a stream tick (flags
    // 0x100) without a sample; the frame arrives on a following call. Keep reading until a
    // real frame arrives, the stream fails, or the short deadline passes.
    let deadline = Instant::now() + Duration::from_secs(3);
    let mut delivered = false;
    let mut failure = "No frame was delivered by the camera within 3 seconds".to_string();
    loop {
        let mut actual_stream = 0u32;
        let mut flags = 0u32;
        let mut timestamp = 0i64;
        let mut sample: Option<IMFSample> = None;
        if let Err(e) = reader.ReadSample(
            stream_index,
            0,
            Some(&mut actual_stream as *mut u32),
            Some(&mut flags as *mut u32),
            Some(&mut timestamp as *mut i64),
            Some(&mut sample as *mut Option<IMFSample>),
        ) {
            failure = format!("Frame read failed: {e}");
            break;
        }
        if flags & MF_SOURCE_READERF_ERROR.0 as u32 != 0 {
            failure = "The camera reported a stream error".into();
            break;
        }
        if flags & MF_SOURCE_READERF_ENDOFSTREAM.0 as u32 != 0 {
            failure = "The camera stream ended before the first frame arrived".into();
            break;
        }
        if let Some(s) = &sample {
            if s.GetBufferCount().map(|n| n > 0).unwrap_or(false) {
                delivered = true;
                break;
            }
        }
        if Instant::now() >= deadline {
            break;
        }
        std::thread::sleep(Duration::from_millis(25));
    }
    let _ = reader.Flush(stream_index);
    if delivered {
        Ok("A frame was delivered by the Windows capture stack".into())
    } else {
        Err(failure)
    }
}
