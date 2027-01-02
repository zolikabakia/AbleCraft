//! A CLAP plugin for the tests, in this program: an instrument whose latency is its "Look" control
//! and is part of its state. As CLAP asks, a new latency counts from its next activation, which it
//! asks its host for. Added by AbleCraft (AbleCraft #1736).

use super::{
    Bundle, CLAP_EVENT_MIDI, CLAP_EVENT_NOTE_OFF, CLAP_EVENT_NOTE_ON, CLAP_EVENT_PARAM_VALUE, CLAP_EXT_LATENCY, CLAP_EXT_NOTE_PORTS, CLAP_EXT_PARAMS,
    CLAP_EXT_STATE, CLAP_VERSION, CStr, Instance, c_char, c_void, clap_event_midi, clap_event_note, clap_event_param_value, clap_host, clap_id,
    clap_input_events, clap_istream, clap_note_port_info, clap_ostream, clap_output_events, clap_param_info, clap_plugin, clap_plugin_entry, clap_plugin_factory, clap_plugin_latency,
    clap_plugin_note_ports, clap_plugin_params, clap_plugin_state, clap_process,
};
use clap_sys::ext::note_ports::{CLAP_NOTE_DIALECT_CLAP, CLAP_NOTE_DIALECT_MIDI};
use clap_sys::plugin::clap_plugin_descriptor;
use clap_sys::process::CLAP_PROCESS_CONTINUE;

/// The latency with which it refuses to be activated.
pub(crate) const REFUSES: u32 = 4_700;

/// The instance, behind `clap_plugin.plugin_data`.
struct Fake {
    plugin: clap_plugin,
    host: *const clap_host,
    look: u32,
    /// The latency it was activated with.
    counted: u32,
    active: bool,
    /// It asks for its restart from `on_main_thread`, not from `process`.
    by_callback: bool,
    /// It asks for nothing, and says its new latency at once.
    quiet: bool,
    heard: Vec<String>,
}

fn of<'a>(p: *const clap_plugin) -> &'a mut Fake {
    // SAFETY: `plugin_data` is the boxed `Fake` made by `create`, alive until the instance goes;
    // the tests call the plugin from one thread at a time.
    unsafe { &mut *(*p).plugin_data.cast::<Fake>() }
}

impl Fake {
    /// The latency wanted now isn't the one it was activated with: it asks for its restart.
    fn ask(&mut self, by_callback: bool) {
        if !self.active || self.quiet || self.look == self.counted {
            return;
        }
        // SAFETY: the host struct outlives the instance.
        let h = unsafe { *self.host };
        let f = if by_callback { h.request_callback } else { h.request_restart };
        if let Some(f) = f {
            // SAFETY: a host call any thread may make.
            unsafe { f(self.host) };
        }
    }
}

unsafe extern "C" fn init(_: *const clap_plugin) -> bool {
    true
}

unsafe extern "C" fn end(p: *const clap_plugin) {
    // SAFETY: made by `Box::into_raw` in `create`; the host ends an instance once.
    drop(unsafe { Box::from_raw((*p).plugin_data.cast::<Fake>()) });
}

unsafe extern "C" fn activate(p: *const clap_plugin, _: f64, _: u32, _: u32) -> bool {
    let f = of(p);
    if f.look == REFUSES {
        return false;
    }
    (f.active, f.counted) = (true, f.look);
    f.heard.push("activate".into());
    true
}

unsafe extern "C" fn deactivate(p: *const clap_plugin) {
    of(p).active = false;
}

unsafe extern "C" fn start(_: *const clap_plugin) -> bool {
    true
}

unsafe extern "C" fn nothing(_: *const clap_plugin) {}

unsafe extern "C" fn on_main_thread(p: *const clap_plugin) {
    of(p).ask(false);
}

unsafe extern "C" fn process(p: *const clap_plugin, x: *const clap_process) -> i32 {
    let f = of(p);
    // SAFETY: the host's event list and its events are valid for the call, each of the type its
    // header says.
    unsafe {
        let list = (*x).in_events;
        let (Some(size), Some(get)) = ((*list).size, (*list).get) else { return CLAP_PROCESS_CONTINUE };
        for i in 0..size(list) {
            let e = get(list, i);
            match (*e).type_ {
                CLAP_EVENT_NOTE_ON => {
                    let n = &*e.cast::<clap_event_note>();
                    f.heard.push(format!("on {} {:.0}", n.key, n.velocity * 127.0));
                }
                CLAP_EVENT_NOTE_OFF => f.heard.push(format!("off {}", (*e.cast::<clap_event_note>()).key)),
                CLAP_EVENT_MIDI => f.heard.push(format!("midi {:?}", (*e.cast::<clap_event_midi>()).data)),
                CLAP_EVENT_PARAM_VALUE => f.look = (*e.cast::<clap_event_param_value>()).value as u32,
                _ => {}
            }
        }
    }
    f.ask(f.by_callback);
    CLAP_PROCESS_CONTINUE
}

unsafe extern "C" fn latency(p: *const clap_plugin) -> u32 {
    let f = of(p);
    if f.quiet { f.look } else { f.counted }
}

static LATENCY: clap_plugin_latency = clap_plugin_latency { get: Some(latency) };

unsafe extern "C" fn save(p: *const clap_plugin, s: *const clap_ostream) -> bool {
    let bytes = of(p).look.to_le_bytes();
    // SAFETY: the host's stream, valid for the call.
    unsafe { (*s).write.is_some_and(|w| w(s, bytes.as_ptr().cast::<c_void>(), 4) == 4) }
}

unsafe extern "C" fn load(p: *const clap_plugin, s: *const clap_istream) -> bool {
    let mut bytes = [0u8; 4];
    // SAFETY: as above; the buffer has four bytes.
    if !unsafe { (*s).read.is_some_and(|r| r(s, bytes.as_mut_ptr().cast::<c_void>(), 4) == 4) } {
        return false;
    }
    let f = of(p);
    f.look = u32::from_le_bytes(bytes);
    f.ask(f.by_callback);
    true
}

static STATE: clap_plugin_state = clap_plugin_state { save: Some(save), load: Some(load) };

unsafe extern "C" fn one(_: *const clap_plugin) -> u32 {
    1
}

unsafe extern "C" fn param_info(_: *const clap_plugin, _: u32, i: *mut clap_param_info) -> bool {
    // SAFETY: the host's struct, valid for the call.
    let i = unsafe { &mut *i };
    (i.id, i.min_value, i.max_value, i.default_value) = (7, 0.0, 4_800.0, 0.0);
    true
}

unsafe extern "C" fn param_value(p: *const clap_plugin, _: clap_id, v: *mut f64) -> bool {
    // SAFETY: the host's out-pointer, valid for the call.
    unsafe { *v = f64::from(of(p).look) };
    true
}

unsafe extern "C" fn flush(p: *const clap_plugin, list: *const clap_input_events, _: *const clap_output_events) {
    let f = of(p);
    // SAFETY: as in `process`: the host's list and its parameter events, valid for the call.
    unsafe {
        let (Some(size), Some(get)) = ((*list).size, (*list).get) else { return };
        for i in 0..size(list) {
            let e = get(list, i);
            if (*e).type_ == CLAP_EVENT_PARAM_VALUE {
                f.look = (*e.cast::<clap_event_param_value>()).value as u32;
                f.heard.push(format!("flush {}", f.look));
            }
        }
    }
}

static PARAMS: clap_plugin_params = clap_plugin_params {
    count: Some(one),
    get_info: Some(param_info),
    get_value: Some(param_value),
    value_to_text: None,
    text_to_value: None,
    flush: Some(flush),
};

unsafe extern "C" fn note_ports(_: *const clap_plugin, input: bool) -> u32 {
    u32::from(input)
}

unsafe extern "C" fn note_port(_: *const clap_plugin, _: u32, _: bool, i: *mut clap_note_port_info) -> bool {
    // SAFETY: the host's struct, valid for the call.
    let i = unsafe { &mut *i };
    (i.supported_dialects, i.preferred_dialect) = (CLAP_NOTE_DIALECT_CLAP | CLAP_NOTE_DIALECT_MIDI, CLAP_NOTE_DIALECT_CLAP);
    true
}

static NOTES: clap_plugin_note_ports = clap_plugin_note_ports { count: Some(note_ports), get: Some(note_port) };

unsafe extern "C" fn extension(_: *const clap_plugin, id: *const c_char) -> *const c_void {
    // SAFETY: extension ids are NUL-terminated.
    let id = unsafe { CStr::from_ptr(id) };
    if id == CLAP_EXT_LATENCY {
        (&raw const LATENCY).cast()
    } else if id == CLAP_EXT_STATE {
        (&raw const STATE).cast()
    } else if id == CLAP_EXT_PARAMS {
        (&raw const PARAMS).cast()
    } else if id == CLAP_EXT_NOTE_PORTS {
        (&raw const NOTES).cast()
    } else {
        std::ptr::null()
    }
}

/// The plugin's only descriptor (the tests name the plugin themselves).
struct Descriptor(clap_plugin_descriptor);

// SAFETY: pointers to constants only.
unsafe impl Sync for Descriptor {}

static DESCRIPTOR: Descriptor = Descriptor(clap_plugin_descriptor {
    clap_version: CLAP_VERSION,
    id: c"fake".as_ptr(),
    name: c"Fake".as_ptr(),
    vendor: std::ptr::null(),
    url: std::ptr::null(),
    manual_url: std::ptr::null(),
    support_url: std::ptr::null(),
    version: std::ptr::null(),
    description: std::ptr::null(),
    features: std::ptr::null(),
});

unsafe extern "C" fn create(_: *const clap_plugin_factory, host: *const clap_host, id: *const c_char) -> *const clap_plugin {
    // SAFETY: the host's NUL-terminated id.
    let id = unsafe { CStr::from_ptr(id) };
    let (by_callback, quiet) = (id == c"by callback", id == c"quiet");
    let plugin = clap_plugin {
        desc: &DESCRIPTOR.0,
        plugin_data: std::ptr::null_mut(),
        init: Some(init),
        destroy: Some(end),
        activate: Some(activate),
        deactivate: Some(deactivate),
        start_processing: Some(start),
        stop_processing: Some(nothing),
        reset: Some(nothing),
        process: Some(process),
        get_extension: Some(extension),
        on_main_thread: Some(on_main_thread),
    };
    let f = Box::into_raw(Box::new(Fake { plugin, host, look: 0, counted: 0, active: false, by_callback, quiet, heard: Vec::new() }));
    // SAFETY: just made; it keeps its address until the instance ends.
    unsafe {
        (*f).plugin.plugin_data = f.cast::<c_void>();
        &raw const (*f).plugin
    }
}

static FACTORY: clap_plugin_factory = clap_plugin_factory { get_plugin_count: None, get_plugin_descriptor: None, create_plugin: Some(create) };
static ENTRY: clap_plugin_entry = clap_plugin_entry { clap_version: CLAP_VERSION, init: None, deinit: None, get_factory: None };

/// A new instance of the plugin; `how` it asks for its restart: "at once", "by callback" (from
/// `on_main_thread`), or "quiet" (not at all).
pub(crate) fn fake(how: &str) -> Instance {
    Bundle::of_test(&ENTRY, &FACTORY).instantiate(how).unwrap()
}

/// What `inst` was told since the last look.
pub(crate) fn heard(inst: &Instance) -> Vec<String> {
    std::mem::take(&mut of(inst.plugin).heard)
}
