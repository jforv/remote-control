# Stage-Mode UI Design System — SlideDeck Remote

## 1. Design Principles
- **Dark-First Low Glare:** True OLED black (`#09090B`) minimizes screen light bleed in dark auditoriums.
- **WCAG AA Compliance:** All primary text (`#FAFAFA` on `#09090B`, `#F4F4F5` on `#18181B`) exceeds `12:1` contrast; semantic buttons exceed `4.5:1`.
- **Thumb-First Ergonomics:** Interactive controls use `>= 48px × 48px` targets and respect `prefers-reduced-motion`.

## 2. Color & Typography Tokens (`packages/ui-kit/src/tokens.css`)
| Token | Hex | Usage |
|---|---|---|
| `--bg-stage` | `#09090B` | Primary OLED canvas |
| `--bg-surface` | `#18181B` | Elevated cards, FAB radial sectors |
| `--bg-surface-hover` | `#27272A` | Active/hover surfaces |
| `--accent-primary` | `#6366F1` | Primary action (Next Slide, active mode pill) |
| `--accent-laser` | `#EF4444` | Laser pointer active indicator & dot |
| `--accent-spotlight` | `#F59E0B` | Spotlight & reconnecting warning |
| `--accent-connected` | `#10B981` | Live E2EE session badge |
| `--text-primary` | `#FAFAFA` | Primary labels & timer |
| `--text-muted` | `#A1A1AA` | Speaker notes metadata & hints |

## 3. Mobile Interaction Surfaces
1. **Floating Multi-Tool FAB (`FloatingMultiToolFab`):**
   - Draggable along screen edges; snaps magnetically via `EdgeSnapSpring` (critically damped, zero oscillation).
   - **Tap** expands radial arc of 6 tools (Laser, Spotlight, Ink, Blank, Air-Mouse, Volume Nav) at Fitts's Law equidistant radius (`88px`).
   - **Press-Drag-Release Marking Menu:** `RadialMenuClassifier` maps polar angle $\theta$ + dead-zone ($24\text{px}$) + $6^\circ$ hysteresis for instant eyes-free tool selection.
   - *Platform note:* Works identically in-app on **iOS & Android**. Phase 3 adds optional Android `SYSTEM_ALERT_WINDOW` floating bubble; iOS restricts overlays to in-app + hardware volume buttons.
2. **Gesture-to-Command Canvas (`GestureCanvas`):**
   - Swipe Left/Right → Next/Prev Slide
   - Long-Press (250 ms) + Drag → Live Laser Pointer (auto-releases on lift)
   - 2-Finger Tap → Toggle Blank Screen
   - 2-Finger Swipe Left/Down → Undo / Clear Ink
   - 3-Finger Swipe Up/Down → Start / End Presentation
3. **Hardware Volume Button Haptics:**
   - Vol Up (Short) → Next Slide (`1× crisp impact`)
   - Vol Down (Short) → Prev Slide (`2× soft impact`)
   - Vol Down (Long `550 ms`) → Toggle Blank Screen (`1× heavy notification`)
