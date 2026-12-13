use crate::traits::{
    AdapterCapabilities, PresentationAdapter, PresentationError, SlideInspector, SlideNavigator,
};
use rc_protocol::{BlankMode, OverlayMode, SlideState};
use std::sync::Mutex;
use std::time::{Duration, Instant};

const DEFAULT_AVAILABILITY_TTL: Duration = Duration::from_secs(2);

/// Segregated backend port for macOS `AppleScript` (`osascript`) execution (DIP/ISP).
pub trait AppleScriptRunner: Send + Sync {
    fn run(&self, script: &str) -> Result<String, PresentationError>;
}

/// Default macOS `osascript` process runner.
pub struct OsascriptRunner;

impl AppleScriptRunner for OsascriptRunner {
    #[allow(unused_variables)]
    fn run(&self, script: &str) -> Result<String, PresentationError> {
        #[cfg(target_os = "macos")]
        {
            let output = std::process::Command::new("/usr/bin/osascript")
                .arg("-e")
                .arg(script)
                .output()
                .map_err(|e| PresentationError::Backend(e.to_string()))?;
            if !output.status.success() {
                let err = String::from_utf8_lossy(&output.stderr).trim().to_string();
                return Err(PresentationError::Backend(if err.is_empty() {
                    "osascript failed".to_string()
                } else {
                    err
                }));
            }
            Ok(String::from_utf8_lossy(&output.stdout).trim().to_string())
        }
        #[cfg(not(target_os = "macos"))]
        {
            Err(PresentationError::UnsupportedCapability(
                "macOS AppleScript",
            ))
        }
    }
}

/// Parses `"current|total|presenting|blank"` emitted by `AppleScript` state queries.
pub fn parse_applescript_slide_state(
    app_name: &str,
    raw: &str,
) -> Result<SlideState, PresentationError> {
    let parts: Vec<&str> = raw.trim().split('|').collect();
    if parts.len() < 4 {
        return Err(PresentationError::Backend(format!(
            "unexpected {app_name} AppleScript state: {raw}"
        )));
    }
    let current_slide: u16 = parts[0]
        .trim()
        .parse()
        .map_err(|_| PresentationError::Backend(format!("invalid current slide: {}", parts[0])))?;
    let total_slides: u16 = parts[1]
        .trim()
        .parse()
        .map_err(|_| PresentationError::Backend(format!("invalid total slides: {}", parts[1])))?;
    let is_presenting = matches!(parts[2].trim(), "1" | "true" | "True");
    let blank_mode = match parts[3].trim().to_ascii_lowercase().as_str() {
        "black" => Some(BlankMode::Black),
        "white" => Some(BlankMode::White),
        _ => None,
    };

    Ok(SlideState {
        app_name: app_name.to_string(),
        current_slide: current_slide.max(1),
        total_slides: total_slides.max(1),
        is_presenting,
        blank_mode,
        overlay_mode: OverlayMode::Hidden,
    })
}

fn cached_availability(
    cache: &Mutex<Option<(Instant, bool)>>,
    ttl: Duration,
    probe: impl FnOnce() -> bool,
) -> bool {
    if !ttl.is_zero() {
        if let Ok(guard) = cache.lock() {
            if let Some((checked_at, cached)) = *guard {
                if checked_at.elapsed() < ttl {
                    return cached;
                }
            }
        }
    }
    let available = probe();
    if !ttl.is_zero() {
        if let Ok(mut guard) = cache.lock() {
            *guard = Some((Instant::now(), available));
        }
    }
    available
}

/// Native macOS Apple Keynote adapter backed by `AppleScript`.
pub struct MacOsKeynoteAdapter<R: AppleScriptRunner = OsascriptRunner> {
    runner: R,
    availability_ttl: Duration,
    availability_cache: Mutex<Option<(Instant, bool)>>,
}

impl MacOsKeynoteAdapter<OsascriptRunner> {
    pub fn native() -> Self {
        Self {
            runner: OsascriptRunner,
            availability_ttl: DEFAULT_AVAILABILITY_TTL,
            availability_cache: Mutex::new(None),
        }
    }
}

impl<R: AppleScriptRunner> MacOsKeynoteAdapter<R> {
    pub fn with_runner(runner: R) -> Self {
        Self {
            runner,
            availability_ttl: Duration::ZERO,
            availability_cache: Mutex::new(None),
        }
    }
}

impl<R: AppleScriptRunner> PresentationAdapter for MacOsKeynoteAdapter<R> {
    fn id(&self) -> &'static str {
        "macos-keynote"
    }

    fn display_name(&self) -> &'static str {
        "Apple Keynote"
    }

    fn priority(&self) -> u8 {
        120
    }

    fn is_available(&self) -> bool {
        cached_availability(&self.availability_cache, self.availability_ttl, || {
            self.runner
                .run("if application \"Keynote\" is running then return \"1\"\nreturn \"0\"")
                .is_ok_and(|out| out.trim() == "1")
        })
    }

    fn capabilities(&self) -> AdapterCapabilities {
        AdapterCapabilities::SLIDE_NAV
            | AdapterCapabilities::GOTO_SLIDE
            | AdapterCapabilities::SPEAKER_NOTES
    }

    fn navigator(&self) -> &dyn SlideNavigator {
        self
    }

    fn inspector(&self) -> Option<&dyn SlideInspector> {
        Some(self)
    }
}

impl<R: AppleScriptRunner> SlideNavigator for MacOsKeynoteAdapter<R> {
    fn next_slide(&self) -> Result<(), PresentationError> {
        self.runner
            .run("tell application \"Keynote\" to show next")
            .map(|_| ())
    }

    fn prev_slide(&self) -> Result<(), PresentationError> {
        self.runner
            .run("tell application \"Keynote\" to show previous")
            .map(|_| ())
    }

    fn first_slide(&self) -> Result<(), PresentationError> {
        self.runner
            .run("tell application \"Keynote\" to tell front document to set current slide to slide 1")
            .map(|_| ())
    }

    fn last_slide(&self) -> Result<(), PresentationError> {
        self.runner
            .run("tell application \"Keynote\" to tell front document to set current slide to last slide")
            .map(|_| ())
    }

    fn go_to_slide(&self, index: u16) -> Result<(), PresentationError> {
        if index == 0 {
            return Err(PresentationError::InvalidSlideIndex(index));
        }
        let script = format!(
            "tell application \"Keynote\" to tell front document to set current slide to slide {index}"
        );
        self.runner.run(&script).map(|_| ())
    }

    fn start_presentation(&self) -> Result<(), PresentationError> {
        self.runner
            .run("tell application \"Keynote\" to start front document")
            .map(|_| ())
    }

    fn end_presentation(&self) -> Result<(), PresentationError> {
        self.runner
            .run("tell application \"Keynote\" to stop front document")
            .map(|_| ())
    }

    fn toggle_blank(&self, _mode: BlankMode) -> Result<(), PresentationError> {
        Err(PresentationError::UnsupportedCapability("BLANK_SCREEN"))
    }
}

impl<R: AppleScriptRunner> SlideInspector for MacOsKeynoteAdapter<R> {
    fn current_state(&self) -> Result<SlideState, PresentationError> {
        let raw = self.runner.run(
            "tell application \"Keynote\"\n\
               set d to front document\n\
               set cur to slide number of current slide of d\n\
               set tot to count of slides of d\n\
               set p to playing\n\
               return (cur as text) & \"|\" & (tot as text) & \"|\" & (p as text) & \"|none\"\n\
             end tell",
        )?;
        parse_applescript_slide_state("Apple Keynote", &raw)
    }

    fn speaker_notes(&self, slide_index: u16) -> Result<String, PresentationError> {
        if slide_index == 0 {
            return Err(PresentationError::InvalidSlideIndex(slide_index));
        }
        let script = format!(
            "tell application \"Keynote\" to return presenter notes of slide {slide_index} of front document"
        );
        self.runner.run(&script)
    }

    fn slide_preview_png(&self, _slide_index: u16) -> Result<Vec<u8>, PresentationError> {
        Err(PresentationError::UnsupportedCapability("SLIDE_PREVIEWS"))
    }
}

/// Native macOS Microsoft `PowerPoint` adapter backed by `AppleScript`.
pub struct MacOsPowerPointAdapter<R: AppleScriptRunner = OsascriptRunner> {
    runner: R,
    availability_ttl: Duration,
    availability_cache: Mutex<Option<(Instant, bool)>>,
}

impl MacOsPowerPointAdapter<OsascriptRunner> {
    pub fn native() -> Self {
        Self {
            runner: OsascriptRunner,
            availability_ttl: DEFAULT_AVAILABILITY_TTL,
            availability_cache: Mutex::new(None),
        }
    }
}

impl<R: AppleScriptRunner> MacOsPowerPointAdapter<R> {
    pub fn with_runner(runner: R) -> Self {
        Self {
            runner,
            availability_ttl: Duration::ZERO,
            availability_cache: Mutex::new(None),
        }
    }
}

impl<R: AppleScriptRunner> PresentationAdapter for MacOsPowerPointAdapter<R> {
    fn id(&self) -> &'static str {
        "macos-powerpoint"
    }

    fn display_name(&self) -> &'static str {
        "Microsoft PowerPoint (macOS)"
    }

    fn priority(&self) -> u8 {
        110
    }

    fn is_available(&self) -> bool {
        cached_availability(&self.availability_cache, self.availability_ttl, || {
            self.runner
                .run(
                    "if application \"Microsoft PowerPoint\" is running then return \"1\"\nreturn \"0\"",
                )
                .is_ok_and(|out| out.trim() == "1")
        })
    }

    fn capabilities(&self) -> AdapterCapabilities {
        AdapterCapabilities::SLIDE_NAV
            | AdapterCapabilities::GOTO_SLIDE
            | AdapterCapabilities::BLANK_SCREEN
            | AdapterCapabilities::SPEAKER_NOTES
    }

    fn navigator(&self) -> &dyn SlideNavigator {
        self
    }

    fn inspector(&self) -> Option<&dyn SlideInspector> {
        Some(self)
    }
}

impl<R: AppleScriptRunner> SlideNavigator for MacOsPowerPointAdapter<R> {
    fn next_slide(&self) -> Result<(), PresentationError> {
        self.runner
            .run("tell application \"Microsoft PowerPoint\" to go to next slide slide show view of slide show window 1")
            .map(|_| ())
    }

    fn prev_slide(&self) -> Result<(), PresentationError> {
        self.runner
            .run("tell application \"Microsoft PowerPoint\" to go to previous slide slide show view of slide show window 1")
            .map(|_| ())
    }

    fn first_slide(&self) -> Result<(), PresentationError> {
        self.runner
            .run("tell application \"Microsoft PowerPoint\" to go to first slide slide show view of slide show window 1")
            .map(|_| ())
    }

    fn last_slide(&self) -> Result<(), PresentationError> {
        self.runner
            .run("tell application \"Microsoft PowerPoint\" to go to last slide slide show view of slide show window 1")
            .map(|_| ())
    }

    fn go_to_slide(&self, index: u16) -> Result<(), PresentationError> {
        if index == 0 {
            return Err(PresentationError::InvalidSlideIndex(index));
        }
        let script = format!(
            "tell application \"Microsoft PowerPoint\" to go to slide slide show view of slide show window 1 number {index}"
        );
        self.runner.run(&script).map(|_| ())
    }

    fn start_presentation(&self) -> Result<(), PresentationError> {
        self.runner
            .run("tell application \"Microsoft PowerPoint\" to run slide show slide show settings of active presentation")
            .map(|_| ())
    }

    fn end_presentation(&self) -> Result<(), PresentationError> {
        self.runner
            .run("tell application \"Microsoft PowerPoint\" to exit slide show slide show view of slide show window 1")
            .map(|_| ())
    }

    fn toggle_blank(&self, mode: BlankMode) -> Result<(), PresentationError> {
        let state = match mode {
            BlankMode::Black => "slide show state black screen",
            BlankMode::White => "slide show state white screen",
        };
        let script = format!(
            "tell application \"Microsoft PowerPoint\" to set slide show state of slide show view of slide show window 1 to {state}"
        );
        self.runner.run(&script).map(|_| ())
    }
}

impl<R: AppleScriptRunner> SlideInspector for MacOsPowerPointAdapter<R> {
    fn current_state(&self) -> Result<SlideState, PresentationError> {
        let raw = self.runner.run(
            "tell application \"Microsoft PowerPoint\"\n\
               set tot to count of slides of active presentation\n\
               set cur to current show position of slide show view of slide show window 1\n\
               return (cur as text) & \"|\" & (tot as text) & \"|1|none\"\n\
             end tell",
        )?;
        parse_applescript_slide_state("Microsoft PowerPoint", &raw)
    }

    fn speaker_notes(&self, slide_index: u16) -> Result<String, PresentationError> {
        if slide_index == 0 {
            return Err(PresentationError::InvalidSlideIndex(slide_index));
        }
        let script = format!(
            "tell application \"Microsoft PowerPoint\" to return content of text range of text frame of shape 2 of notes page of slide {slide_index} of active presentation"
        );
        self.runner.run(&script)
    }

    fn slide_preview_png(&self, _slide_index: u16) -> Result<Vec<u8>, PresentationError> {
        Err(PresentationError::UnsupportedCapability("SLIDE_PREVIEWS"))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    struct MockAppleScriptRunner {
        keynote_running: bool,
        powerpoint_running: bool,
    }

    impl AppleScriptRunner for MockAppleScriptRunner {
        fn run(&self, script: &str) -> Result<String, PresentationError> {
            if script.contains("application \"Keynote\" is running") {
                return Ok(if self.keynote_running { "1" } else { "0" }.to_string());
            }
            if script.contains("application \"Microsoft PowerPoint\" is running") {
                return Ok(if self.powerpoint_running { "1" } else { "0" }.to_string());
            }
            if script.contains("slide number of current slide") {
                return Ok("2|14|true|none".to_string());
            }
            if script.contains("current show position") {
                return Ok("6|20|1|none".to_string());
            }
            if script.contains("presenter notes") {
                return Ok("Keynote speaker note".to_string());
            }
            if script.contains("notes page") {
                return Ok("PowerPoint macOS note".to_string());
            }
            Ok(String::new())
        }
    }

    #[test]
    fn keynote_adapter_reads_state_notes_and_navigates() {
        let adapter = MacOsKeynoteAdapter::with_runner(MockAppleScriptRunner {
            keynote_running: true,
            powerpoint_running: false,
        });
        assert!(adapter.is_available());
        adapter.next_slide().expect("next");
        adapter.go_to_slide(3).expect("goto");
        let state = adapter.current_state().expect("state");
        assert_eq!(state.app_name, "Apple Keynote");
        assert_eq!(state.current_slide, 2);
        assert_eq!(state.total_slides, 14);
        assert!(state.is_presenting);
        assert_eq!(
            adapter.speaker_notes(2).expect("notes"),
            "Keynote speaker note"
        );
        assert!(matches!(
            adapter.toggle_blank(BlankMode::Black),
            Err(PresentationError::UnsupportedCapability("BLANK_SCREEN"))
        ));
    }

    #[test]
    fn macos_powerpoint_adapter_reads_state_notes_and_blanks() {
        let adapter = MacOsPowerPointAdapter::with_runner(MockAppleScriptRunner {
            keynote_running: false,
            powerpoint_running: true,
        });
        assert!(adapter.is_available());
        adapter.toggle_blank(BlankMode::Black).expect("blank");
        let state = adapter.current_state().expect("state");
        assert_eq!(state.app_name, "Microsoft PowerPoint");
        assert_eq!(state.current_slide, 6);
        assert_eq!(state.total_slides, 20);
        assert_eq!(
            adapter.speaker_notes(6).expect("notes"),
            "PowerPoint macOS note"
        );
    }
}
