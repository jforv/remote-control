use crate::PresentationAdapter;

/// Strategy registry that picks the highest-priority available adapter (OCP).
pub struct AdapterRegistry {
    adapters: Vec<Box<dyn PresentationAdapter>>,
}

impl Default for AdapterRegistry {
    fn default() -> Self {
        Self::new()
    }
}

impl AdapterRegistry {
    pub fn new() -> Self {
        Self {
            adapters: Vec::new(),
        }
    }

    pub fn register(&mut self, adapter: Box<dyn PresentationAdapter>) {
        self.adapters.push(adapter);
        self.adapters
            .sort_by_key(|a| std::cmp::Reverse(a.priority()));
    }

    pub fn active(&self) -> Option<&dyn PresentationAdapter> {
        self.adapters
            .iter()
            .find(|adapter| adapter.is_available())
            .map(AsRef::as_ref)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::adapters::{MockPresentationAdapter, UniversalHidAdapter};

    #[test]
    fn selects_highest_priority_available_adapter_and_falls_back() {
        let mut reg = AdapterRegistry::new();
        reg.register(Box::new(UniversalHidAdapter::default()));
        let unavailable_native =
            MockPresentationAdapter::new("powerpoint", "PowerPoint", 100, false);
        reg.register(Box::new(unavailable_native));

        assert_eq!(
            reg.active().map(PresentationAdapter::id),
            Some("universal-hid")
        );

        let mut reg2 = AdapterRegistry::new();
        reg2.register(Box::new(UniversalHidAdapter::default()));
        reg2.register(Box::new(MockPresentationAdapter::new(
            "keynote", "Keynote", 100, true,
        )));
        assert_eq!(reg2.active().map(PresentationAdapter::id), Some("keynote"));
    }
}
