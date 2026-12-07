pub mod adapters;
pub mod dispatcher;
pub mod preview_cache;
pub mod registry;
pub mod traits;

pub use adapters::{MockPresentationAdapter, UniversalHidAdapter};
pub use dispatcher::CommandDispatcher;
pub use preview_cache::SlidePreviewCache;
pub use registry::AdapterRegistry;
pub use traits::{
    AdapterCapabilities, OverlayPort, PresentationAdapter, PresentationError, SlideInspector,
    SlideNavigator,
};
