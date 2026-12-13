use crate::traits::{
    AdapterCapabilities, PresentationAdapter, PresentationError, SlideInspector, SlideNavigator,
};
use rc_protocol::{BlankMode, OverlayMode, SlideState};
use std::sync::Mutex;
use std::time::{Duration, Instant};

const AVAILABILITY_TTL: Duration = Duration::from_secs(2);

/// Segregated backend port for Windows `PowerPoint` COM automation (DIP/ISP).
pub trait PowerPointComBackend: Send + Sync {
    fn is_running(&self) -> bool;
    fn run_script(&self, script: &str) -> Result<String, PresentationError>;
    fn export_slide_png(&self, slide_index: u16) -> Result<Vec<u8>, PresentationError>;
}

/// Default OS COM backend using `powershell.exe` + `PowerPoint.Application` COM object.
pub struct WindowsComScriptBackend {
    availability_cache: Mutex<Option<(Instant, bool)>>,
}

impl Default for WindowsComScriptBackend {
    fn default() -> Self {
        Self::new()
    }
}

impl WindowsComScriptBackend {
    pub fn new() -> Self {
        Self {
            availability_cache: Mutex::new(None),
        }
    }

    #[cfg(target_os = "windows")]
    fn exec_powershell(script: &str) -> Result<String, PresentationError> {
        let output = std::process::Command::new("powershell")
            .args(["-NoProfile", "-NonInteractive", "-Command", script])
            .output()
            .map_err(|e| PresentationError::Backend(e.to_string()))?;
        if !output.status.success() {
            let err = String::from_utf8_lossy(&output.stderr).trim().to_string();
            return Err(PresentationError::Backend(if err.is_empty() {
                "PowerPoint COM script failed".to_string()
            } else {
                err
            }));
        }
        Ok(String::from_utf8_lossy(&output.stdout).trim().to_string())
    }
}

impl PowerPointComBackend for WindowsComScriptBackend {
    fn is_running(&self) -> bool {
        if let Ok(guard) = self.availability_cache.lock() {
            if let Some((checked_at, cached)) = *guard {
                if checked_at.elapsed() < AVAILABILITY_TTL {
                    return cached;
                }
            }
        }

        #[cfg(target_os = "windows")]
        let running = Self::exec_powershell(
            "$pp = [Runtime.InteropServices.Marshal]::GetActiveObject('PowerPoint.Application'); if ($pp -and $pp.Presentations.Count -gt 0) { '1' } else { '0' }",
        )
        .map_or(false, |out| out.trim() == "1");

        #[cfg(not(target_os = "windows"))]
        let running = false;

        if let Ok(mut guard) = self.availability_cache.lock() {
            *guard = Some((Instant::now(), running));
        }
        running
    }

    #[allow(unused_variables)]
    fn run_script(&self, script: &str) -> Result<String, PresentationError> {
        #[cfg(target_os = "windows")]
        {
            Self::exec_powershell(script)
        }
        #[cfg(not(target_os = "windows"))]
        {
            Err(PresentationError::UnsupportedCapability(
                "Windows PowerPoint COM",
            ))
        }
    }

    #[allow(unused_variables)]
    fn export_slide_png(&self, slide_index: u16) -> Result<Vec<u8>, PresentationError> {
        #[cfg(target_os = "windows")]
        {
            if slide_index == 0 {
                return Err(PresentationError::InvalidSlideIndex(slide_index));
            }
            let tmp_path =
                std::env::temp_dir().join(format!("slidedeck-com-preview-{slide_index}.png"));
            let path_str = tmp_path.to_string_lossy().replace('\'', "''");
            let script = format!(
                "$pp = [Runtime.InteropServices.Marshal]::GetActiveObject('PowerPoint.Application'); \
                 $pres = $pp.ActivePresentation; \
                 if ({slide_index} -gt $pres.Slides.Count) {{ throw 'Slide out of bounds' }}; \
                 $pres.Slides.Item({slide_index}).Export('{path_str}', 'PNG', 960, 540)"
            );
            Self::exec_powershell(&script)?;
            let bytes =
                std::fs::read(&tmp_path).map_err(|e| PresentationError::Backend(e.to_string()))?;
            let _ = std::fs::remove_file(&tmp_path);
            Ok(bytes)
        }
        #[cfg(not(target_os = "windows"))]
        {
            Err(PresentationError::UnsupportedCapability(
                "Windows PowerPoint COM",
            ))
        }
    }
}

/// Parses `"current|total|presenting|blank"` emitted by COM state queries.
pub fn parse_com_slide_state(raw: &str) -> Result<SlideState, PresentationError> {
    let parts: Vec<&str> = raw.trim().split('|').collect();
    if parts.len() < 4 {
        return Err(PresentationError::Backend(format!(
            "unexpected PowerPoint COM state: {raw}"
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
        app_name: "Microsoft PowerPoint".to_string(),
        current_slide: current_slide.max(1),
        total_slides: total_slides.max(1),
        is_presenting,
        blank_mode,
        overlay_mode: OverlayMode::Hidden,
    })
}

/// Native Windows `PowerPoint` COM adapter implementing navigation, speaker notes, and slide PNG export.
pub struct WindowsPowerPointAdapter<B: PowerPointComBackend = WindowsComScriptBackend> {
    backend: B,
}

impl WindowsPowerPointAdapter<WindowsComScriptBackend> {
    pub fn native() -> Self {
        Self::with_backend(WindowsComScriptBackend::new())
    }
}

impl<B: PowerPointComBackend> WindowsPowerPointAdapter<B> {
    pub fn with_backend(backend: B) -> Self {
        Self { backend }
    }
}

impl<B: PowerPointComBackend> PresentationAdapter for WindowsPowerPointAdapter<B> {
    fn id(&self) -> &'static str {
        "windows-powerpoint"
    }

    fn display_name(&self) -> &'static str {
        "Microsoft PowerPoint (Windows COM)"
    }

    fn priority(&self) -> u8 {
        120
    }

    fn is_available(&self) -> bool {
        self.backend.is_running()
    }

    fn capabilities(&self) -> AdapterCapabilities {
        AdapterCapabilities::all()
    }

    fn navigator(&self) -> &dyn SlideNavigator {
        self
    }

    fn inspector(&self) -> Option<&dyn SlideInspector> {
        Some(self)
    }
}

impl<B: PowerPointComBackend> SlideNavigator for WindowsPowerPointAdapter<B> {
    fn next_slide(&self) -> Result<(), PresentationError> {
        self.backend
            .run_script(
                "$pp = [Runtime.InteropServices.Marshal]::GetActiveObject('PowerPoint.Application'); \
                 if ($pp.SlideShowWindows.Count -gt 0) { $pp.SlideShowWindows.Item(1).View.Next() }",
            )
            .map(|_| ())
    }

    fn prev_slide(&self) -> Result<(), PresentationError> {
        self.backend
            .run_script(
                "$pp = [Runtime.InteropServices.Marshal]::GetActiveObject('PowerPoint.Application'); \
                 if ($pp.SlideShowWindows.Count -gt 0) { $pp.SlideShowWindows.Item(1).View.Previous() }",
            )
            .map(|_| ())
    }

    fn first_slide(&self) -> Result<(), PresentationError> {
        self.backend
            .run_script(
                "$pp = [Runtime.InteropServices.Marshal]::GetActiveObject('PowerPoint.Application'); \
                 if ($pp.SlideShowWindows.Count -gt 0) { $pp.SlideShowWindows.Item(1).View.First() }",
            )
            .map(|_| ())
    }

    fn last_slide(&self) -> Result<(), PresentationError> {
        self.backend
            .run_script(
                "$pp = [Runtime.InteropServices.Marshal]::GetActiveObject('PowerPoint.Application'); \
                 if ($pp.SlideShowWindows.Count -gt 0) { $pp.SlideShowWindows.Item(1).View.Last() }",
            )
            .map(|_| ())
    }

    fn go_to_slide(&self, index: u16) -> Result<(), PresentationError> {
        if index == 0 {
            return Err(PresentationError::InvalidSlideIndex(index));
        }
        let script = format!(
            "$pp = [Runtime.InteropServices.Marshal]::GetActiveObject('PowerPoint.Application'); \
             if ($pp.SlideShowWindows.Count -gt 0) {{ $pp.SlideShowWindows.Item(1).View.GotoSlide({index}) }}"
        );
        self.backend.run_script(&script).map(|_| ())
    }

    fn start_presentation(&self) -> Result<(), PresentationError> {
        self.backend
            .run_script(
                "$pp = [Runtime.InteropServices.Marshal]::GetActiveObject('PowerPoint.Application'); \
                 $pp.ActivePresentation.SlideShowSettings.Run() | Out-Null",
            )
            .map(|_| ())
    }

    fn end_presentation(&self) -> Result<(), PresentationError> {
        self.backend
            .run_script(
                "$pp = [Runtime.InteropServices.Marshal]::GetActiveObject('PowerPoint.Application'); \
                 if ($pp.SlideShowWindows.Count -gt 0) { $pp.SlideShowWindows.Item(1).View.Exit() }",
            )
            .map(|_| ())
    }

    fn toggle_blank(&self, mode: BlankMode) -> Result<(), PresentationError> {
        let target_state = match mode {
            BlankMode::Black => 3, // ppSlideShowBlackScreen
            BlankMode::White => 4, // ppSlideShowWhiteScreen
        };
        let script = format!(
            "$pp = [Runtime.InteropServices.Marshal]::GetActiveObject('PowerPoint.Application'); \
             if ($pp.SlideShowWindows.Count -gt 0) {{ \
               $v = $pp.SlideShowWindows.Item(1).View; \
               if ($v.State -eq {target_state}) {{ $v.State = 1 }} else {{ $v.State = {target_state} }} \
             }}"
        );
        self.backend.run_script(&script).map(|_| ())
    }
}

impl<B: PowerPointComBackend> SlideInspector for WindowsPowerPointAdapter<B> {
    fn current_state(&self) -> Result<SlideState, PresentationError> {
        let raw = self.backend.run_script(
            "$pp = [Runtime.InteropServices.Marshal]::GetActiveObject('PowerPoint.Application'); \
             $pres = $pp.ActivePresentation; \
             $total = $pres.Slides.Count; \
             if ($pp.SlideShowWindows.Count -gt 0) { \
               $v = $pp.SlideShowWindows.Item(1).View; \
               $cur = $v.CurrentShowPosition; \
               $blank = switch ($v.State) { 3 { 'black' } 4 { 'white' } default { 'none' } }; \
               Write-Output \"$cur|$total|1|$blank\" \
             } else { \
               $cur = $pp.ActiveWindow.View.Slide.SlideIndex; \
               Write-Output \"$cur|$total|0|none\" \
             }",
        )?;
        parse_com_slide_state(&raw)
    }

    fn speaker_notes(&self, slide_index: u16) -> Result<String, PresentationError> {
        if slide_index == 0 {
            return Err(PresentationError::InvalidSlideIndex(slide_index));
        }
        let script = format!(
            "$pp = [Runtime.InteropServices.Marshal]::GetActiveObject('PowerPoint.Application'); \
             $slide = $pp.ActivePresentation.Slides.Item({slide_index}); \
             Write-Output $slide.NotesPage.Shapes.Placeholders(2).TextFrame.TextRange.Text"
        );
        self.backend.run_script(&script)
    }

    fn slide_preview_png(&self, slide_index: u16) -> Result<Vec<u8>, PresentationError> {
        self.backend.export_slide_png(slide_index)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    struct MockComBackend {
        running: bool,
        commands: Mutex<Vec<String>>,
    }

    impl MockComBackend {
        fn new(running: bool) -> Self {
            Self {
                running,
                commands: Mutex::new(Vec::new()),
            }
        }
    }

    impl PowerPointComBackend for MockComBackend {
        fn is_running(&self) -> bool {
            self.running
        }

        fn run_script(&self, script: &str) -> Result<String, PresentationError> {
            self.commands
                .lock()
                .map_err(|_| PresentationError::Backend("lock poisoned".to_string()))?
                .push(script.to_string());
            if script.contains("Write-Output \"$cur|$total") {
                Ok("4|18|1|black".to_string())
            } else if script.contains("NotesPage.Shapes") {
                Ok("Emphasize Q4 latency drop".to_string())
            } else {
                Ok(String::new())
            }
        }

        fn export_slide_png(&self, slide_index: u16) -> Result<Vec<u8>, PresentationError> {
            Ok(format!("PNG_SLIDE_{slide_index}").into_bytes())
        }
    }

    #[test]
    fn parses_com_state_and_dispatches_commands() {
        let adapter = WindowsPowerPointAdapter::with_backend(MockComBackend::new(true));
        assert!(adapter.is_available());
        assert_eq!(adapter.priority(), 120);

        adapter.next_slide().expect("next");
        adapter.prev_slide().expect("prev");
        adapter.first_slide().expect("first");
        adapter.last_slide().expect("last");
        adapter.go_to_slide(7).expect("goto");
        adapter.start_presentation().expect("start");
        adapter.end_presentation().expect("end");
        adapter.toggle_blank(BlankMode::White).expect("blank");

        let state = adapter.current_state().expect("state");
        assert_eq!(state.current_slide, 4);
        assert_eq!(state.total_slides, 18);
        assert!(state.is_presenting);
        assert_eq!(state.blank_mode, Some(BlankMode::Black));

        let notes = adapter.speaker_notes(4).expect("notes");
        assert_eq!(notes, "Emphasize Q4 latency drop");
        assert_eq!(
            adapter.slide_preview_png(4).expect("png"),
            b"PNG_SLIDE_4".to_vec()
        );
    }
}
