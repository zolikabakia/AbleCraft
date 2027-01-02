//! A VST3 plugin for the tests, in this program: an instrument in one component whose latency is its
//! "Look" control and its whole state. Added by AbleCraft (AbleCraft #1903), as the CLAP host has one.

use super::{
    Arc, Bundle, Class, ComWrapper, IAudioProcessorTrait, IBStreamTrait, IComponentHandlerTrait, IComponentTrait, IEditControllerTrait,
    IEventListTrait, IParamValueQueueTrait, IParameterChangesTrait, IPluginBaseTrait, IPluginFactoryTrait, Instance, Mutex, c_void, sb, sv,
};
use vst3::{ComPtr, ComRef};

/// The latency with which it refuses to be activated.
pub(crate) const REFUSES: u32 = 4_700;
const MOST: f64 = 4_800.0;

/// What the plugin was told, and its control.
#[derive(Default)]
pub(crate) struct Heard {
    pub look: u32,
    /// Its edit controller and its processor share the control, as in many plugins; not, it has the value
    /// with a block alone.
    pub one: bool,
    words: Vec<String>,
}
pub(crate) type Told = Arc<Mutex<Heard>>;

struct Part(Told);

impl Part {
    fn say(&self, what: String) {
        self.0.lock().unwrap().words.push(what);
    }
    fn look(&self) -> u32 {
        self.0.lock().unwrap().look
    }
    fn load(&self, s: *mut sb::IBStream) -> sb::tresult {
        let mut bytes = [0u8; 4];
        // SAFETY: the host's stream, valid for the call; the buffer has four bytes.
        unsafe { ComRef::from_raw(s).unwrap().read(bytes.as_mut_ptr().cast::<c_void>(), 4, std::ptr::null_mut()) };
        self.0.lock().unwrap().look = u32::from_le_bytes(bytes);
        sb::kResultOk
    }
    fn save(&self, s: *mut sb::IBStream) -> sb::tresult {
        let mut bytes = self.look().to_le_bytes();
        // SAFETY: as in `load`.
        unsafe { ComRef::from_raw(s).unwrap().write(bytes.as_mut_ptr().cast::<c_void>(), 4, std::ptr::null_mut()) }
    }
}

impl Class for Part {
    type Interfaces = (sv::IComponent, sv::IAudioProcessor, sv::IEditController);
}

#[allow(non_snake_case)]
impl IPluginBaseTrait for Part {
    unsafe fn initialize(&self, _: *mut vst3::Steinberg::FUnknown) -> sb::tresult {
        sb::kResultOk
    }
    unsafe fn terminate(&self) -> sb::tresult {
        sb::kResultOk
    }
}

#[allow(non_snake_case)]
impl IComponentTrait for Part {
    unsafe fn getControllerClassId(&self, _: *mut sb::TUID) -> sb::tresult {
        sb::kResultFalse
    }
    unsafe fn setIoMode(&self, _: sv::IoMode) -> sb::tresult {
        sb::kResultOk
    }
    /// One stereo output and one note input.
    unsafe fn getBusCount(&self, media: sv::MediaType, dir: sv::BusDirection) -> sb::int32 {
        let audio = media == sv::MediaTypes_::kAudio as sv::MediaType;
        i32::from(audio == (dir == sv::BusDirections_::kOutput as sv::BusDirection))
    }
    unsafe fn getBusInfo(&self, _: sv::MediaType, _: sv::BusDirection, _: sb::int32, _: *mut sv::BusInfo) -> sb::tresult {
        sb::kResultFalse
    }
    unsafe fn getRoutingInfo(&self, _: *mut sv::RoutingInfo, _: *mut sv::RoutingInfo) -> sb::tresult {
        sb::kResultFalse
    }
    unsafe fn activateBus(&self, _: sv::MediaType, _: sv::BusDirection, _: sb::int32, _: sb::TBool) -> sb::tresult {
        sb::kResultOk
    }
    unsafe fn setActive(&self, on: sb::TBool) -> sb::tresult {
        if on != 0 && self.look() == REFUSES {
            return sb::kResultFalse;
        }
        self.say(if on != 0 { "active" } else { "inactive" }.into());
        sb::kResultOk
    }
    unsafe fn setState(&self, s: *mut sb::IBStream) -> sb::tresult {
        self.load(s)
    }
    unsafe fn getState(&self, s: *mut sb::IBStream) -> sb::tresult {
        self.save(s)
    }
}

#[allow(non_snake_case)]
impl IAudioProcessorTrait for Part {
    unsafe fn setBusArrangements(&self, _: *mut sv::SpeakerArrangement, _: sb::int32, _: *mut sv::SpeakerArrangement, _: sb::int32) -> sb::tresult {
        sb::kResultOk
    }
    unsafe fn getBusArrangement(&self, _: sv::BusDirection, _: sb::int32, arr: *mut sv::SpeakerArrangement) -> sb::tresult {
        // SAFETY: the host's out-pointer, valid for the call.
        unsafe { *arr = sv::SpeakerArr::kStereo };
        sb::kResultOk
    }
    unsafe fn canProcessSampleSize(&self, _: sb::int32) -> sb::tresult {
        sb::kResultOk
    }
    unsafe fn getLatencySamples(&self) -> sb::uint32 {
        self.look()
    }
    unsafe fn setupProcessing(&self, _: *mut sv::ProcessSetup) -> sb::tresult {
        sb::kResultOk
    }
    unsafe fn setProcessing(&self, _: sb::TBool) -> sb::tresult {
        sb::kResultOk
    }
    unsafe fn process(&self, data: *mut sv::ProcessData) -> sb::tresult {
        // SAFETY: the host's block with its parameter and event lists, valid for the call.
        unsafe {
            let d = &*data;
            let params = ComRef::from_raw(d.inputParameterChanges).unwrap();
            for i in 0..params.getParameterCount() {
                let q = ComRef::from_raw(params.getParameterData(i)).unwrap();
                let (mut at, mut v) = (0, 0.0);
                q.getPoint(0, &mut at, &mut v);
                let look = (v * MOST).round() as u32;
                self.0.lock().unwrap().look = look;
                self.say(format!("look {look}"));
            }
            let events = ComRef::from_raw(d.inputEvents).unwrap();
            for i in 0..events.getEventCount() {
                let mut e: sv::Event = std::mem::zeroed();
                events.getEvent(i, &mut e);
                if e.r#type == sv::Event_::EventTypes_::kNoteOnEvent as u16 {
                    let n = e.__field0.noteOn;
                    self.say(format!("on {} {:.0}", n.pitch, n.velocity * 127.0));
                } else {
                    self.say(format!("off {}", e.__field0.noteOff.pitch));
                }
            }
        }
        sb::kResultOk
    }
    unsafe fn getTailSamples(&self) -> sb::uint32 {
        0
    }
}

#[allow(non_snake_case)]
impl IEditControllerTrait for Part {
    unsafe fn setComponentState(&self, _: *mut sb::IBStream) -> sb::tresult {
        sb::kResultOk
    }
    unsafe fn setState(&self, _: *mut sb::IBStream) -> sb::tresult {
        sb::kResultOk
    }
    unsafe fn getState(&self, _: *mut sb::IBStream) -> sb::tresult {
        sb::kResultFalse
    }
    unsafe fn getParameterCount(&self) -> sb::int32 {
        1
    }
    unsafe fn getParameterInfo(&self, _: sb::int32, info: *mut sv::ParameterInfo) -> sb::tresult {
        // SAFETY: the host's struct, valid for the call.
        unsafe { (*info).id = 7 };
        sb::kResultOk
    }
    unsafe fn getParamStringByValue(&self, _: sv::ParamID, _: sv::ParamValue, _: *mut sv::String128) -> sb::tresult {
        sb::kResultFalse
    }
    unsafe fn getParamValueByString(&self, _: sv::ParamID, _: *mut sv::TChar, _: *mut sv::ParamValue) -> sb::tresult {
        sb::kResultFalse
    }
    unsafe fn normalizedParamToPlain(&self, _: sv::ParamID, n: sv::ParamValue) -> sv::ParamValue {
        n * MOST
    }
    unsafe fn plainParamToNormalized(&self, _: sv::ParamID, v: sv::ParamValue) -> sv::ParamValue {
        v / MOST
    }
    unsafe fn getParamNormalized(&self, _: sv::ParamID) -> sv::ParamValue {
        f64::from(self.look()) / MOST
    }
    unsafe fn setParamNormalized(&self, _: sv::ParamID, v: sv::ParamValue) -> sb::tresult {
        let mut h = self.0.lock().unwrap();
        if h.one {
            h.look = (v * MOST).round() as u32;
        }
        sb::kResultOk
    }
    unsafe fn setComponentHandler(&self, _: *mut sv::IComponentHandler) -> sb::tresult {
        sb::kResultOk
    }
    unsafe fn createView(&self, _: sb::FIDString) -> *mut sb::IPlugView {
        std::ptr::null_mut()
    }
}

/// Makes `Part`s that tell what they hear to one place.
struct Factory(Told);

impl Class for Factory {
    type Interfaces = (sb::IPluginFactory,);
}

#[allow(non_snake_case)]
impl IPluginFactoryTrait for Factory {
    unsafe fn getFactoryInfo(&self, _: *mut sb::PFactoryInfo) -> sb::tresult {
        sb::kResultFalse
    }
    unsafe fn countClasses(&self) -> sb::int32 {
        1
    }
    unsafe fn getClassInfo(&self, _: sb::int32, _: *mut sb::PClassInfo) -> sb::tresult {
        sb::kResultFalse
    }
    unsafe fn createInstance(&self, _: sb::FIDString, _: sb::FIDString, obj: *mut *mut c_void) -> sb::tresult {
        let part = ComWrapper::new(Part(self.0.clone()));
        let p: ComPtr<sv::IComponent> = part.to_com_ptr().unwrap();
        // SAFETY: the host's out-pointer; it takes over the reference (it asks for the component only).
        unsafe { *obj = p.into_raw().cast::<c_void>() };
        sb::kResultOk
    }
}

/// A new instance of the plugin, and what it is told.
pub(crate) fn fake() -> (Instance, Told) {
    let told = Told::default();
    let factory = ComWrapper::new(Factory(told.clone()));
    (Bundle::of_test(factory.to_com_ptr().unwrap()).instantiate(&[7; 16]).unwrap(), told)
}

/// What it was told since the last look.
pub(crate) fn heard(told: &Told) -> Vec<String> {
    std::mem::take(&mut told.lock().unwrap().words)
}

/// It asks its host for a restart, as one whose buses changed does, or says its latency changed.
pub(crate) fn ask(inst: &Instance, buses: bool) {
    let h = inst.host_ref().to_com_ptr::<sv::IComponentHandler>().unwrap();
    let flags = if buses { sv::RestartFlags_::kIoChanged } else { sv::RestartFlags_::kLatencyChanged };
    // SAFETY: a call the plugin may make while the host lives.
    unsafe { h.restartComponent(flags as i32) };
}
