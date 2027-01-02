// Copyright (c) 2026 StreamOx Studio (Nufiiik) — Licensed under AGPL-3.0-only
// SPDX-License-Identifier: AGPL-3.0-only

//! Real Windows 10 (2004+) / Windows 11 Per-Process WASAPI Loopback Capture.
//!
//! Uses `ActivateAudioInterfaceAsync` with `VIRTUAL_AUDIO_DEVICE_PROCESS_LOOPBACK` and
//! `AUDIOCLIENT_ACTIVATION_PARAMS` (`AUDIOCLIENT_ACTIVATION_TYPE_PROCESS_LOOPBACK`,
//! `PROCESS_LOOPBACK_MODE_INCLUDE_TARGET_PROCESS_TREE`) to isolate audio from a single
//! target Win32 process tree (e.g. Spotify, Discord, Counter-Strike 2, VALORANT) into
//! 48 kHz stereo `f32` PCM frames without capturing any other desktop application.

use std::collections::VecDeque;
use std::sync::atomic::{AtomicBool, AtomicU32};
use std::sync::{Arc, Mutex};

/// Maximum buffered stereo sample pairs per process loopback ring (~80 ms at 48 kHz).
pub const PROCESS_RING_CAP: usize = 480 * 8;

/// Runs real per-process WASAPI loopback capture for `target_pid` until `stop` or `engine_running`
/// becomes false or `target_pid` changes.
///
/// Updates `active_flag` to `true` while a live WASAPI process-loopback session is streaming.
pub fn run_process_loopback_worker(
    target_pid: Arc<AtomicU32>,
    ring: Arc<Mutex<VecDeque<(f32, f32)>>>,
    active_flag: Arc<AtomicBool>,
    stop: Arc<AtomicBool>,
    engine_running: Arc<AtomicBool>,
) {
    #[cfg(target_os = "windows")]
    {
        win_loopback::worker_loop(target_pid, ring, active_flag, stop, engine_running);
    }
    #[cfg(not(target_os = "windows"))]
    {
        use std::sync::atomic::Ordering;
        use std::time::Duration;
        let _ = (target_pid, ring, active_flag);
        while !stop.load(Ordering::SeqCst) && engine_running.load(Ordering::SeqCst) {
            std::thread::sleep(Duration::from_millis(120));
        }
    }
}

#[cfg(target_os = "windows")]
mod win_loopback {
    use super::PROCESS_RING_CAP;
    use std::collections::VecDeque;
    use std::ffi::c_void;
    use std::sync::atomic::{AtomicBool, AtomicU32, Ordering};
    use std::sync::{Arc, Condvar, Mutex};
    use std::time::Duration;
    use windows_sys::Win32::System::LibraryLoader::{GetProcAddress, LoadLibraryA};

    const S_OK: i32 = 0;
    const E_NOINTERFACE: i32 = -2147467262_i32; // 0x80004002
    const COINIT_MULTITHREADED: u32 = 0x0;
    const VT_BLOB: u16 = 65;

    const AUDIOCLIENT_ACTIVATION_TYPE_PROCESS_LOOPBACK: u32 = 1;
    const PROCESS_LOOPBACK_MODE_INCLUDE_TARGET_PROCESS_TREE: u32 = 0;

    const AUDCLNT_SHAREMODE_SHARED: u32 = 0;
    const AUDCLNT_STREAMFLAGS_LOOPBACK: u32 = 0x0002_0000;
    const AUDCLNT_STREAMFLAGS_AUTOCONVERTPCM: u32 = 0x8000_0000;
    const AUDCLNT_STREAMFLAGS_SRC_DEFAULT_QUALITY: u32 = 0x0800_0000;
    const AUDCLNT_BUFFERFLAGS_SILENT: u32 = 0x2;
    const WAVE_FORMAT_IEEE_FLOAT: u16 = 0x0003;

    #[repr(C)]
    #[derive(Clone, Copy, PartialEq, Eq)]
    struct Guid {
        data1: u32,
        data2: u16,
        data3: u16,
        data4: [u8; 8],
    }

    const IID_IUNKNOWN: Guid = Guid {
        data1: 0x00000000,
        data2: 0x0000,
        data3: 0x0000,
        data4: [0xC0, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x46],
    };
    const IID_IAGILE_OBJECT: Guid = Guid {
        data1: 0x94EA2B94,
        data2: 0xE9CC,
        data3: 0x49E0,
        data4: [0xC0, 0xFF, 0xEE, 0x64, 0xCA, 0x8F, 0x5B, 0x90],
    };
    const IID_IACTIVATE_COMPLETION: Guid = Guid {
        data1: 0x41D949AB,
        data2: 0x9862,
        data3: 0x444A,
        data4: [0x80, 0xF6, 0xC2, 0x61, 0x33, 0x4D, 0xA5, 0xEB],
    };
    const IID_IAUDIO_CLIENT: Guid = Guid {
        data1: 0x1CB9AD4C,
        data2: 0xDBFA,
        data3: 0x4C32,
        data4: [0xB1, 0x78, 0xC2, 0xF5, 0x68, 0xA7, 0x03, 0xB2],
    };
    const IID_IAUDIO_CAPTURE_CLIENT: Guid = Guid {
        data1: 0xC8ADBD64,
        data2: 0xE71E,
        data3: 0x48A0,
        data4: [0xA4, 0xDE, 0x18, 0x5C, 0x39, 0x5C, 0xD3, 0x17],
    };

    #[repr(C)]
    struct AudioClientProcessLoopbackParams {
        target_process_id: u32,
        process_loopback_mode: u32,
    }

    #[repr(C)]
    struct AudioClientActivationParams {
        activation_type: u32,
        process_loopback_params: AudioClientProcessLoopbackParams,
    }

    #[repr(C)]
    struct PropVariantBlob {
        vt: u16,
        reserved1: u16,
        reserved2: u16,
        reserved3: u16,
        cb_size: u32,
        #[cfg(target_pointer_width = "64")]
        _pad: u32,
        p_blob_data: *mut u8,
    }

    #[repr(C, packed)]
    struct WaveFormatEx {
        w_format_tag: u16,
        n_channels: u16,
        n_samples_per_sec: u32,
        n_avg_bytes_per_sec: u32,
        n_block_align: u16,
        w_bits_per_sample: u16,
        cb_size: u16,
    }

    #[repr(C)]
    struct CompletionVtbl {
        query_interface:
            unsafe extern "system" fn(*mut CompletionHandler, *const Guid, *mut *mut c_void) -> i32,
        add_ref: unsafe extern "system" fn(*mut CompletionHandler) -> u32,
        release: unsafe extern "system" fn(*mut CompletionHandler) -> u32,
        activate_completed: unsafe extern "system" fn(*mut CompletionHandler, *mut c_void) -> i32,
    }

    #[repr(C)]
    struct CompletionHandler {
        vtbl: *const CompletionVtbl,
        ref_count: AtomicU32,
        signal: Arc<(Mutex<bool>, Condvar)>,
    }

    unsafe extern "system" fn handler_qi(
        this: *mut CompletionHandler,
        riid: *const Guid,
        ppv: *mut *mut c_void,
    ) -> i32 {
        if riid.is_null() || ppv.is_null() {
            return E_NOINTERFACE;
        }
        let g = *riid;
        if g == IID_IUNKNOWN || g == IID_IACTIVATE_COMPLETION || g == IID_IAGILE_OBJECT {
            *ppv = this as *mut c_void;
            handler_add_ref(this);
            S_OK
        } else {
            *ppv = std::ptr::null_mut();
            E_NOINTERFACE
        }
    }

    unsafe extern "system" fn handler_add_ref(this: *mut CompletionHandler) -> u32 {
        (*this).ref_count.fetch_add(1, Ordering::Relaxed) + 1
    }

    unsafe extern "system" fn handler_release(this: *mut CompletionHandler) -> u32 {
        let prev = (*this).ref_count.fetch_sub(1, Ordering::Release);
        if prev == 1 {
            std::sync::atomic::fence(Ordering::Acquire);
            drop(Box::from_raw(this));
            0
        } else {
            prev - 1
        }
    }

    unsafe extern "system" fn handler_activate_completed(
        this: *mut CompletionHandler,
        _op: *mut c_void,
    ) -> i32 {
        let (lock, cv) = &*(*this).signal;
        if let Ok(mut done) = lock.lock() {
            *done = true;
            cv.notify_all();
        }
        S_OK
    }

    static HANDLER_VTBL: CompletionVtbl = CompletionVtbl {
        query_interface: handler_qi,
        add_ref: handler_add_ref,
        release: handler_release,
        activate_completed: handler_activate_completed,
    };

    type CoInitializeExFn = unsafe extern "system" fn(*mut c_void, u32) -> i32;
    type CoUninitializeFn = unsafe extern "system" fn();
    type ActivateAudioInterfaceAsyncFn = unsafe extern "system" fn(
        *const u16,
        *const Guid,
        *mut PropVariantBlob,
        *mut CompletionHandler,
        *mut *mut c_void,
    ) -> i32;

    unsafe fn com_release(obj: *mut c_void) {
        if obj.is_null() {
            return;
        }
        let vtbl = *(obj as *const *const *const c_void);
        let release: unsafe extern "system" fn(*mut c_void) -> u32 =
            std::mem::transmute(*vtbl.add(2));
        release(obj);
    }

    unsafe fn op_get_activate_result(
        op: *mut c_void,
        hr_out: *mut i32,
        iface_out: *mut *mut c_void,
    ) -> i32 {
        let vtbl = *(op as *const *const *const c_void);
        let f: unsafe extern "system" fn(*mut c_void, *mut i32, *mut *mut c_void) -> i32 =
            std::mem::transmute(*vtbl.add(3));
        f(op, hr_out, iface_out)
    }

    unsafe fn audio_client_initialize(
        client: *mut c_void,
        share_mode: u32,
        stream_flags: u32,
        buffer_duration: i64,
        periodicity: i64,
        format: *const WaveFormatEx,
        session_guid: *const Guid,
    ) -> i32 {
        let vtbl = *(client as *const *const *const c_void);
        let f: unsafe extern "system" fn(
            *mut c_void,
            u32,
            u32,
            i64,
            i64,
            *const WaveFormatEx,
            *const Guid,
        ) -> i32 = std::mem::transmute(*vtbl.add(3));
        f(
            client,
            share_mode,
            stream_flags,
            buffer_duration,
            periodicity,
            format,
            session_guid,
        )
    }

    unsafe fn audio_client_start(client: *mut c_void) -> i32 {
        let vtbl = *(client as *const *const *const c_void);
        let f: unsafe extern "system" fn(*mut c_void) -> i32 = std::mem::transmute(*vtbl.add(10));
        f(client)
    }

    unsafe fn audio_client_stop(client: *mut c_void) -> i32 {
        let vtbl = *(client as *const *const *const c_void);
        let f: unsafe extern "system" fn(*mut c_void) -> i32 = std::mem::transmute(*vtbl.add(11));
        f(client)
    }

    unsafe fn audio_client_get_service(
        client: *mut c_void,
        riid: *const Guid,
        ppv: *mut *mut c_void,
    ) -> i32 {
        let vtbl = *(client as *const *const *const c_void);
        let f: unsafe extern "system" fn(*mut c_void, *const Guid, *mut *mut c_void) -> i32 =
            std::mem::transmute(*vtbl.add(14));
        f(client, riid, ppv)
    }

    unsafe fn capture_get_buffer(
        cap: *mut c_void,
        data: *mut *mut u8,
        frames: *mut u32,
        flags: *mut u32,
    ) -> i32 {
        let vtbl = *(cap as *const *const *const c_void);
        let f: unsafe extern "system" fn(
            *mut c_void,
            *mut *mut u8,
            *mut u32,
            *mut u32,
            *mut u64,
            *mut u64,
        ) -> i32 = std::mem::transmute(*vtbl.add(3));
        f(cap, data, frames, flags, std::ptr::null_mut(), std::ptr::null_mut())
    }

    unsafe fn capture_release_buffer(cap: *mut c_void, frames: u32) -> i32 {
        let vtbl = *(cap as *const *const *const c_void);
        let f: unsafe extern "system" fn(*mut c_void, u32) -> i32 =
            std::mem::transmute(*vtbl.add(4));
        f(cap, frames)
    }

    unsafe fn capture_get_next_packet_size(cap: *mut c_void, frames: *mut u32) -> i32 {
        let vtbl = *(cap as *const *const *const c_void);
        let f: unsafe extern "system" fn(*mut c_void, *mut u32) -> i32 =
            std::mem::transmute(*vtbl.add(5));
        f(cap, frames)
    }

    pub fn worker_loop(
        target_pid: Arc<AtomicU32>,
        ring: Arc<Mutex<VecDeque<(f32, f32)>>>,
        active_flag: Arc<AtomicBool>,
        stop: Arc<AtomicBool>,
        engine_running: Arc<AtomicBool>,
    ) {
        unsafe {
            let ole32 = LoadLibraryA(c"ole32.dll".as_ptr().cast::<u8>());
            let mmdev = LoadLibraryA(c"mmdevapi.dll".as_ptr().cast::<u8>());
            if ole32.is_null() || mmdev.is_null() {
                return;
            }
            let co_init_ptr = GetProcAddress(ole32, c"CoInitializeEx".as_ptr().cast::<u8>());
            let co_uninit_ptr = GetProcAddress(ole32, c"CoUninitialize".as_ptr().cast::<u8>());
            let act_ptr = GetProcAddress(mmdev, c"ActivateAudioInterfaceAsync".as_ptr().cast::<u8>());
            let (Some(co_init_raw), Some(co_uninit_raw), Some(act_raw)) =
                (co_init_ptr, co_uninit_ptr, act_ptr)
            else {
                return;
            };
            let co_init: CoInitializeExFn = std::mem::transmute(co_init_raw);
            let co_uninit: CoUninitializeFn = std::mem::transmute(co_uninit_raw);
            let activate_fn: ActivateAudioInterfaceAsyncFn = std::mem::transmute(act_raw);

            let hr_com = co_init(std::ptr::null_mut(), COINIT_MULTITHREADED);
            let did_init = hr_com >= 0;

            while !stop.load(Ordering::SeqCst) && engine_running.load(Ordering::SeqCst) {
                let pid = target_pid.load(Ordering::Relaxed);
                if pid == 0 {
                    active_flag.store(false, Ordering::Relaxed);
                    std::thread::sleep(Duration::from_millis(200));
                    continue;
                }

                let ok = capture_pid_session(
                    activate_fn,
                    pid,
                    &target_pid,
                    &ring,
                    &active_flag,
                    &stop,
                    &engine_running,
                );
                active_flag.store(false, Ordering::Relaxed);
                if !ok {
                    std::thread::sleep(Duration::from_millis(400));
                }
            }

            active_flag.store(false, Ordering::Relaxed);
            if did_init {
                co_uninit();
            }
        }
    }

    unsafe fn capture_pid_session(
        activate_fn: ActivateAudioInterfaceAsyncFn,
        pid: u32,
        target_pid: &AtomicU32,
        ring: &Mutex<VecDeque<(f32, f32)>>,
        active_flag: &AtomicBool,
        stop: &AtomicBool,
        engine_running: &AtomicBool,
    ) -> bool {
        let signal = Arc::new((Mutex::new(false), Condvar::new()));
        let handler_ptr = Box::into_raw(Box::new(CompletionHandler {
            vtbl: &HANDLER_VTBL,
            ref_count: AtomicU32::new(1),
            signal: signal.clone(),
        }));

        let mut params = AudioClientActivationParams {
            activation_type: AUDIOCLIENT_ACTIVATION_TYPE_PROCESS_LOOPBACK,
            process_loopback_params: AudioClientProcessLoopbackParams {
                target_process_id: pid,
                process_loopback_mode: PROCESS_LOOPBACK_MODE_INCLUDE_TARGET_PROCESS_TREE,
            },
        };
        let mut prop = PropVariantBlob {
            vt: VT_BLOB,
            reserved1: 0,
            reserved2: 0,
            reserved3: 0,
            cb_size: std::mem::size_of::<AudioClientActivationParams>() as u32,
            #[cfg(target_pointer_width = "64")]
            _pad: 0,
            p_blob_data: (&mut params as *mut AudioClientActivationParams) as *mut u8,
        };

        // VIRTUAL_AUDIO_DEVICE_PROCESS_LOOPBACK = "VAD\\Process_Loopback"
        let device_id: Vec<u16> = "VAD\\Process_Loopback\0".encode_utf16().collect();
        let mut async_op: *mut c_void = std::ptr::null_mut();

        let hr = activate_fn(
            device_id.as_ptr(),
            &IID_IAUDIO_CLIENT,
            &mut prop,
            handler_ptr,
            &mut async_op,
        );
        if hr < 0 || async_op.is_null() {
            handler_release(handler_ptr);
            return false;
        }

        let completed = {
            let (lock, cv) = &*signal;
            let guard = lock.lock().unwrap();
            let (guard, _) = cv
                .wait_timeout_while(guard, Duration::from_millis(2500), |done| !*done)
                .unwrap();
            *guard
        };
        if !completed {
            com_release(async_op);
            handler_release(handler_ptr);
            return false;
        }

        let mut act_hr: i32 = -1;
        let mut audio_client: *mut c_void = std::ptr::null_mut();
        let get_hr = op_get_activate_result(async_op, &mut act_hr, &mut audio_client);
        com_release(async_op);
        handler_release(handler_ptr);

        if get_hr < 0 || act_hr < 0 || audio_client.is_null() {
            return false;
        }

        let fmt = WaveFormatEx {
            w_format_tag: WAVE_FORMAT_IEEE_FLOAT,
            n_channels: 2,
            n_samples_per_sec: 48_000,
            n_avg_bytes_per_sec: 48_000 * 8,
            n_block_align: 8,
            w_bits_per_sample: 32,
            cb_size: 0,
        };
        let flags = AUDCLNT_STREAMFLAGS_LOOPBACK
            | AUDCLNT_STREAMFLAGS_AUTOCONVERTPCM
            | AUDCLNT_STREAMFLAGS_SRC_DEFAULT_QUALITY;
        let init_hr = audio_client_initialize(
            audio_client,
            AUDCLNT_SHAREMODE_SHARED,
            flags,
            200_000, // 20 ms buffer
            0,
            &fmt,
            std::ptr::null(),
        );
        if init_hr < 0 {
            com_release(audio_client);
            return false;
        }

        let mut cap_client: *mut c_void = std::ptr::null_mut();
        let svc_hr =
            audio_client_get_service(audio_client, &IID_IAUDIO_CAPTURE_CLIENT, &mut cap_client);
        if svc_hr < 0 || cap_client.is_null() {
            com_release(audio_client);
            return false;
        }

        if audio_client_start(audio_client) < 0 {
            com_release(cap_client);
            com_release(audio_client);
            return false;
        }

        active_flag.store(true, Ordering::Relaxed);

        while !stop.load(Ordering::SeqCst)
            && engine_running.load(Ordering::SeqCst)
            && target_pid.load(Ordering::Relaxed) == pid
        {
            let mut packet_frames: u32 = 0;
            let hr_pkt = capture_get_next_packet_size(cap_client, &mut packet_frames);
            if hr_pkt < 0 {
                break;
            }
            if packet_frames == 0 {
                std::thread::sleep(Duration::from_millis(5));
                continue;
            }

            while packet_frames > 0 {
                let mut data_ptr: *mut u8 = std::ptr::null_mut();
                let mut num_frames: u32 = 0;
                let mut buf_flags: u32 = 0;
                let hr_buf =
                    capture_get_buffer(cap_client, &mut data_ptr, &mut num_frames, &mut buf_flags);
                if hr_buf < 0 {
                    break;
                }
                if num_frames > 0 {
                    let mut q = ring.lock().unwrap();
                    if (buf_flags & AUDCLNT_BUFFERFLAGS_SILENT) != 0 || data_ptr.is_null() {
                        for _ in 0..num_frames {
                            q.push_back((0.0, 0.0));
                        }
                    } else {
                        let floats = std::slice::from_raw_parts(
                            data_ptr as *const f32,
                            (num_frames as usize) * 2,
                        );
                        for ch in floats.as_chunks::<2>().0 {
                            q.push_back((ch[0].clamp(-1.0, 1.0), ch[1].clamp(-1.0, 1.0)));
                        }
                    }
                    while q.len() > PROCESS_RING_CAP {
                        q.pop_front();
                    }
                }
                let _ = capture_release_buffer(cap_client, num_frames);
                if capture_get_next_packet_size(cap_client, &mut packet_frames) < 0 {
                    break;
                }
            }
        }

        let _ = audio_client_stop(audio_client);
        com_release(cap_client);
        com_release(audio_client);
        true
    }
}
