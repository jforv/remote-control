# ADR-003: Hybrid Presentation Adapter Strategy

## Status
Accepted

## Context
Presenters use PowerPoint and Keynote, but also Google Slides, Canva, Figma, and PDFs. Relying solely on native COM/AppleScript breaks web decks; relying solely on OS keystrokes loses speaker notes and slide previews.

## Decision
Implement a `PresentationAdapter` + `SlideNavigator` + `SlideInspector` trait hierarchy in `rc-presentation`. `AdapterRegistry` selects the highest-priority active native adapter (PowerPoint COM / Keynote OSA) and transparently falls back to `UniversalHidAdapter`.

## Consequences
- **Easier:** Works out-of-the-box with every presentation app on day one while enabling rich PowerPoint/Keynote metadata without changing `CommandDispatcher`.
- **Harder:** Native COM (`windows-rs`) and AppleScript bridges must be maintained per OS.
