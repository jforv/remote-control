pub mod macos_applescript;
pub mod mock;
pub mod universal;
pub mod windows_powerpoint;

pub use macos_applescript::{
    AppleScriptRunner, MacOsKeynoteAdapter, MacOsPowerPointAdapter, OsascriptRunner,
};
pub use mock::MockPresentationAdapter;
pub use universal::UniversalHidAdapter;
pub use windows_powerpoint::{
    PowerPointComBackend, WindowsComScriptBackend, WindowsPowerPointAdapter,
};
