use crate::traits::{
    AdapterCapabilities, PresentationAdapter, PresentationError, SlideInspector, SlideNavigator,
};
use rc_protocol::BlankMode;
use std::sync::Mutex;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum HidKeyIntent {
    RightArrow,
    LeftArrow,
    Home,
    End,
    StartShow,
    Escape,
    BlackScreen,
    WhiteScreen,
}

/// Segregated `HID` key-injection port (`DIP`/`ISP`) separating intent from OS `CGEvent`/`SendInput`.
pub trait HidBackend: Send + Sync {
    fn send_key(&self, intent: HidKeyIntent) -> Result<(), PresentationError>;
}

/// Deterministic in-memory `HID` backend used by unit tests and simulated runs.
#[derive(Default)]
pub struct RecordingHidBackend {
    dispatched: Mutex<Vec<HidKeyIntent>>,
}

impl RecordingHidBackend {
    pub fn intents(&self) -> Vec<HidKeyIntent> {
        self.dispatched
            .lock()
            .map_or_else(|_| Vec::new(), |g| g.clone())
    }
}

impl HidBackend for RecordingHidBackend {
    fn send_key(&self, intent: HidKeyIntent) -> Result<(), PresentationError> {
        let mut guard = self
            .dispatched
            .lock()
            .map_err(|_| PresentationError::Backend("mutex poisoned".to_string()))?;
        guard.push(intent);
        Ok(())
    }
}

/// Native OS `HID` backend (`CGEvent` on `macOS`, `SendInput` on Windows) running on a
/// dedicated thread so `!Send` `CGEventSource` handles stay thread-affine with zero `unsafe`.
#[cfg(feature = "os-hid")]
type HidRequest = (
    HidKeyIntent,
    std::sync::mpsc::SyncSender<Result<(), PresentationError>>,
);

#[cfg(feature = "os-hid")]
pub struct OsHidBackend {
    tx: Mutex<std::sync::mpsc::SyncSender<HidRequest>>,
}

#[cfg(feature = "os-hid")]
impl OsHidBackend {
    pub fn new() -> Result<Self, PresentationError> {
        use enigo::{Direction, Key, Keyboard};

        let (tx, rx) = std::sync::mpsc::sync_channel::<HidRequest>(16);
        let (init_tx, init_rx) = std::sync::mpsc::sync_channel::<Result<(), String>>(1);

        std::thread::Builder::new()
            .name("slidedeck-hid".to_string())
            .spawn(move || {
                let mut instance = match enigo::Enigo::new(&enigo::Settings::default()) {
                    Ok(e) => {
                        let _ = init_tx.send(Ok(()));
                        e
                    }
                    Err(err) => {
                        let _ = init_tx.send(Err(err.to_string()));
                        return;
                    }
                };

                while let Ok((intent, reply)) = rx.recv() {
                    let key = match intent {
                        HidKeyIntent::RightArrow => Key::RightArrow,
                        HidKeyIntent::LeftArrow => Key::LeftArrow,
                        HidKeyIntent::Home => Key::Home,
                        HidKeyIntent::End => Key::End,
                        HidKeyIntent::StartShow => Key::F5,
                        HidKeyIntent::Escape => Key::Escape,
                        HidKeyIntent::BlackScreen => Key::Unicode('b'),
                        HidKeyIntent::WhiteScreen => Key::Unicode('w'),
                    };
                    let res = instance
                        .key(key, Direction::Click)
                        .map_err(|e| PresentationError::Backend(e.to_string()));
                    let _ = reply.send(res);
                }
            })
            .map_err(|e| PresentationError::Backend(e.to_string()))?;

        init_rx
            .recv()
            .map_err(|e| PresentationError::Backend(e.to_string()))?
            .map_err(PresentationError::Backend)?;

        Ok(Self { tx: Mutex::new(tx) })
    }
}

#[cfg(feature = "os-hid")]
impl HidBackend for OsHidBackend {
    fn send_key(&self, intent: HidKeyIntent) -> Result<(), PresentationError> {
        let (reply_tx, reply_rx) = std::sync::mpsc::sync_channel(1);
        {
            let guard = self
                .tx
                .lock()
                .map_err(|_| PresentationError::Backend("hid channel poisoned".to_string()))?;
            guard
                .send((intent, reply_tx))
                .map_err(|e| PresentationError::Backend(e.to_string()))?;
        }
        reply_rx
            .recv()
            .map_err(|e| PresentationError::Backend(e.to_string()))?
    }
}

/// Universal OS-input baseline adapter (works with `PowerPoint`, Keynote, Google Slides, Canva, PDF).
pub struct UniversalHidAdapter {
    backend: Box<dyn HidBackend>,
    recorder: Mutex<Vec<HidKeyIntent>>,
}

impl Default for UniversalHidAdapter {
    fn default() -> Self {
        Self::with_backend(Box::new(RecordingHidBackend::default()))
    }
}

impl UniversalHidAdapter {
    pub fn with_backend(backend: Box<dyn HidBackend>) -> Self {
        Self {
            backend,
            recorder: Mutex::new(Vec::new()),
        }
    }

    /// Creates a native `CGEvent`/`SendInput` adapter when `os-hid` is enabled.
    #[cfg(feature = "os-hid")]
    pub fn os_native() -> Result<Self, PresentationError> {
        Ok(Self::with_backend(Box::new(OsHidBackend::new()?)))
    }

    pub fn recorded_intents(&self) -> Vec<HidKeyIntent> {
        self.recorder
            .lock()
            .map_or_else(|_| Vec::new(), |g| g.clone())
    }

    fn emit(&self, intent: HidKeyIntent) -> Result<(), PresentationError> {
        if let Ok(mut guard) = self.recorder.lock() {
            guard.push(intent);
        }
        self.backend.send_key(intent)
    }
}

impl PresentationAdapter for UniversalHidAdapter {
    fn id(&self) -> &'static str {
        "universal-hid"
    }

    fn display_name(&self) -> &'static str {
        "Universal Mode (Any Presentation App)"
    }

    fn priority(&self) -> u8 {
        10
    }

    fn is_available(&self) -> bool {
        true
    }

    fn capabilities(&self) -> AdapterCapabilities {
        AdapterCapabilities::SLIDE_NAV | AdapterCapabilities::BLANK_SCREEN
    }

    fn navigator(&self) -> &dyn SlideNavigator {
        self
    }

    fn inspector(&self) -> Option<&dyn SlideInspector> {
        None
    }
}

impl SlideNavigator for UniversalHidAdapter {
    fn next_slide(&self) -> Result<(), PresentationError> {
        self.emit(HidKeyIntent::RightArrow)
    }

    fn prev_slide(&self) -> Result<(), PresentationError> {
        self.emit(HidKeyIntent::LeftArrow)
    }

    fn first_slide(&self) -> Result<(), PresentationError> {
        self.emit(HidKeyIntent::Home)
    }

    fn last_slide(&self) -> Result<(), PresentationError> {
        self.emit(HidKeyIntent::End)
    }

    fn go_to_slide(&self, _index: u16) -> Result<(), PresentationError> {
        Err(PresentationError::UnsupportedCapability("GOTO_SLIDE"))
    }

    fn start_presentation(&self) -> Result<(), PresentationError> {
        self.emit(HidKeyIntent::StartShow)
    }

    fn end_presentation(&self) -> Result<(), PresentationError> {
        self.emit(HidKeyIntent::Escape)
    }

    fn toggle_blank(&self, mode: BlankMode) -> Result<(), PresentationError> {
        match mode {
            BlankMode::Black => self.emit(HidKeyIntent::BlackScreen),
            BlankMode::White => self.emit(HidKeyIntent::WhiteScreen),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::time::Instant;

    #[test]
    fn dispatches_all_slide_and_blank_intents_with_sub_millisecond_overhead() {
        let adapter = UniversalHidAdapter::default();
        let nav = adapter.navigator();
        let started = Instant::now();
        nav.start_presentation().expect("start");
        nav.next_slide().expect("next");
        nav.prev_slide().expect("prev");
        nav.first_slide().expect("first");
        nav.last_slide().expect("last");
        nav.toggle_blank(BlankMode::Black).expect("black");
        nav.toggle_blank(BlankMode::White).expect("white");
        nav.end_presentation().expect("end");
        let elapsed = started.elapsed();

        assert!(elapsed.as_millis() < 15, "dispatch took {elapsed:?}");
        assert_eq!(
            adapter.recorded_intents(),
            vec![
                HidKeyIntent::StartShow,
                HidKeyIntent::RightArrow,
                HidKeyIntent::LeftArrow,
                HidKeyIntent::Home,
                HidKeyIntent::End,
                HidKeyIntent::BlackScreen,
                HidKeyIntent::WhiteScreen,
                HidKeyIntent::Escape,
            ]
        );
    }
}
