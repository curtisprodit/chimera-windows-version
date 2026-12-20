//! FL Studio overlaps calls that CLAP keeps apart: it activates (after the restart a latency change
//! asks for) and flushes parameters on one thread while another is in `process`. nih-plug's wrapper
//! panicked there ("already mutably borrowed", atomic_refcell) inside `extern "C"` functions, which
//! aborts the host: FL closed when switching to Beatbox while notes played (CHIMERA-crash.log).
//! vendor/nih_plug waits those borrows out. This drives the real CLAP entry the same way.

use clap_sys::audio_buffer::clap_audio_buffer;
use clap_sys::events::{
    CLAP_CORE_EVENT_SPACE_ID, CLAP_EVENT_NOTE_OFF, CLAP_EVENT_NOTE_ON, clap_event_header, clap_event_note, clap_input_events, clap_output_events,
};
use clap_sys::factory::plugin_factory::{CLAP_PLUGIN_FACTORY_ID, clap_plugin_factory};
use clap_sys::host::clap_host;
use clap_sys::plugin::clap_plugin;
use clap_sys::process::clap_process;
use clap_sys::version::CLAP_VERSION;
use std::ffi::{c_char, c_void};
use std::ptr;
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};
use std::time::{Duration, Instant};

unsafe extern "C" fn host_get_ext(_: *const clap_host, _: *const c_char) -> *const c_void {
    ptr::null()
}
unsafe extern "C" fn host_noop(_: *const clap_host) {}

unsafe extern "C" fn in_size(list: *const clap_input_events) -> u32 {
    let events = unsafe { &*((*list).ctx as *const Vec<clap_event_note>) };
    events.len() as u32
}
unsafe extern "C" fn in_get(list: *const clap_input_events, i: u32) -> *const clap_event_header {
    let events = unsafe { &*((*list).ctx as *const Vec<clap_event_note>) };
    &events[i as usize].header
}
unsafe extern "C" fn out_push(_: *const clap_output_events, _: *const clap_event_header) -> bool {
    true
}

struct Plugin(*const clap_plugin);
// SAFETY: the point of the test is calling it from two threads, as FL Studio does
unsafe impl Send for Plugin {}
unsafe impl Sync for Plugin {}
impl Plugin {
    // a method, so closures capture the whole `Plugin` (Sync) rather than its raw pointer field
    fn p(&self) -> *const clap_plugin {
        self.0
    }
}

fn note(kind: u16, key: i16, time: u32) -> clap_event_note {
    clap_event_note {
        header: clap_event_header { size: size_of::<clap_event_note>() as u32, time, space_id: CLAP_CORE_EVENT_SPACE_ID, type_: kind, flags: 0 },
        note_id: -1,
        port_index: 0,
        channel: 0,
        key,
        velocity: 0.8,
    }
}

#[test]
fn activating_and_flushing_while_processing_does_not_abort() {
    const FS: f64 = 48_000.0;
    const BLOCK: u32 = 256;
    let host = Box::leak(Box::new(clap_host {
        clap_version: CLAP_VERSION,
        host_data: ptr::null_mut(),
        name: c"test".as_ptr(),
        vendor: c"test".as_ptr(),
        url: c"https://example.invalid".as_ptr(),
        version: c"1.0".as_ptr(),
        get_extension: Some(host_get_ext),
        request_restart: Some(host_noop),
        request_process: Some(host_noop),
        request_callback: Some(host_noop),
    }));
    let plugin = unsafe {
        let factory = (chimera_plugin::clap_entry.get_factory.unwrap())(CLAP_PLUGIN_FACTORY_ID.as_ptr()) as *const clap_plugin_factory;
        let p = ((*factory).create_plugin.unwrap())(factory, host, c"com.github.jamesondh.chimera".as_ptr());
        assert!(((*p).init.unwrap())(p));
        assert!(((*p).activate.unwrap())(p, FS, 1, BLOCK));
        assert!(((*p).start_processing.unwrap())(p));
        Plugin(p)
    };
    let flush = unsafe {
        #[repr(C)]
        struct Params {
            _count: *const c_void,
            _info: *const c_void,
            _value: *const c_void,
            _to_text: *const c_void,
            _from_text: *const c_void,
            flush: Option<unsafe extern "C" fn(*const clap_plugin, *const clap_input_events, *const clap_output_events)>,
        }
        let ext = ((*plugin.p()).get_extension.unwrap())(plugin.p(), c"clap.params".as_ptr()) as *const Params;
        (*ext).flush.unwrap()
    };

    let stop = AtomicBool::new(false);
    let (blocks, restarts) = (AtomicUsize::new(0), AtomicUsize::new(0));
    std::thread::scope(|s| {
        // the audio thread: blocks with a stream of notes, as from a MIDI keyboard
        s.spawn(|| {
            let mut left = vec![0.0f32; BLOCK as usize];
            let mut right = vec![0.0f32; BLOCK as usize];
            let mut t = 0i64;
            while !stop.load(Ordering::Relaxed) {
                let key = 48 + (t / BLOCK as i64 % 24) as i16;
                let mut events = vec![note(CLAP_EVENT_NOTE_ON, key, 0), note(CLAP_EVENT_NOTE_OFF, key - 1, BLOCK / 2)];
                let in_ev = clap_input_events { ctx: &mut events as *mut _ as *mut c_void, size: Some(in_size), get: Some(in_get) };
                let out_ev = clap_output_events { ctx: ptr::null_mut(), try_push: Some(out_push) };
                let mut channels = [left.as_mut_ptr(), right.as_mut_ptr()];
                let mut out = clap_audio_buffer { data32: channels.as_mut_ptr(), data64: ptr::null_mut(), channel_count: 2, latency: 0, constant_mask: 0 };
                let process = clap_process {
                    steady_time: t,
                    frames_count: BLOCK,
                    transport: ptr::null(),
                    audio_inputs: ptr::null(),
                    audio_outputs: &mut out,
                    audio_inputs_count: 0,
                    audio_outputs_count: 1,
                    in_events: &in_ev,
                    out_events: &out_ev,
                };
                unsafe { ((*plugin.p()).process.unwrap())(plugin.p(), &process) };
                t += BLOCK as i64;
                blocks.fetch_add(1, Ordering::Relaxed);
            }
        });
        // the main thread, as FL does after request_restart, and its parameter flushes
        s.spawn(|| {
            let until = Instant::now() + Duration::from_secs(3);
            while Instant::now() < until {
                let mut none: Vec<clap_event_note> = Vec::new();
                let in_ev = clap_input_events { ctx: &mut none as *mut _ as *mut c_void, size: Some(in_size), get: Some(in_get) };
                let out_ev = clap_output_events { ctx: ptr::null_mut(), try_push: Some(out_push) };
                unsafe {
                    flush(plugin.p(), &in_ev, &out_ev);
                    ((*plugin.p()).deactivate.unwrap())(plugin.p());
                    assert!(((*plugin.p()).activate.unwrap())(plugin.p(), FS, 1, BLOCK));
                }
                restarts.fetch_add(1, Ordering::Relaxed);
            }
            stop.store(true, Ordering::Relaxed);
        });
    });
    let (blocks, restarts) = (blocks.into_inner(), restarts.into_inner());
    eprintln!("{blocks} blocks processed across {restarts} overlapping restarts and flushes");
    assert!(blocks > 100 && restarts > 10, "they overlapped too little to mean anything");
    unsafe {
        ((*plugin.p()).stop_processing.unwrap())(plugin.p());
        ((*plugin.p()).deactivate.unwrap())(plugin.p());
        ((*plugin.p()).destroy.unwrap())(plugin.p());
    }
}
