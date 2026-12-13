pub mod adapters;
pub mod dispatcher;
pub mod preview_cache;
pub mod registry;
pub mod traits;

pub use adapters::{
    AppleScriptRunner, MacOsKeynoteAdapter, MacOsPowerPointAdapter, MockPresentationAdapter,
    PowerPointComBackend, UniversalHidAdapter, WindowsPowerPointAdapter,
};
pub use dispatcher::CommandDispatcher;
pub use preview_cache::{SlidePreviewCache, MAX_PREVIEW_PNG_BYTES};
pub use registry::AdapterRegistry;
pub use traits::{
    AdapterCapabilities, OverlayPort, PresentationAdapter, PresentationError, SlideInspector,
    SlideNavigator,
};
