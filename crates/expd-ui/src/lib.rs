//! Material 3 Expressive design system, physics motion engine, and shared widgets for `expd`.
//!
//! Strictly platform-agnostic: zero Wayland/SCTK calls, zero D-Bus/FFmpeg/Luau dependencies.

pub mod icons;
pub mod morph_box;
pub mod motion;
pub mod theme;
pub mod transform;
pub mod widgets;

use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Mutex, OnceLock};

/// Semantic UI interaction events emitted by base `expd-ui` controls when subscribed
/// (e.g. by a Lua UI sounds plugin). Zero-cost when disabled (`AtomicBool::load`).
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum UiInteractionEvent {
    PanelOpen,
    PanelClose,
    TileClick,
    Toggle(bool),
    Slider(f32),
    Button,
    Hover,
}

type UiInteractionSink = Box<dyn Fn(UiInteractionEvent) + Send + Sync>;

static UI_INTERACTIONS_ENABLED: AtomicBool = AtomicBool::new(false);
static UI_INTERACTION_SINK: OnceLock<Mutex<Option<UiInteractionSink>>> = OnceLock::new();

pub fn set_ui_interactions_enabled(enabled: bool) {
    UI_INTERACTIONS_ENABLED.store(enabled, Ordering::Relaxed);
}

pub fn ui_interactions_enabled() -> bool {
    UI_INTERACTIONS_ENABLED.load(Ordering::Relaxed)
}

pub fn set_ui_interaction_sink(sink: Option<UiInteractionSink>) {
    let slot = UI_INTERACTION_SINK.get_or_init(|| Mutex::new(None));
    if let Ok(mut g) = slot.lock() {
        let active = sink.is_some();
        *g = sink;
        UI_INTERACTIONS_ENABLED.store(active, Ordering::Relaxed);
    }
}

#[inline]
pub fn emit_ui_interaction(ev: UiInteractionEvent) {
    if !UI_INTERACTIONS_ENABLED.load(Ordering::Relaxed) {
        return;
    }
    if let Some(slot) = UI_INTERACTION_SINK.get()
        && let Ok(g) = slot.lock()
        && let Some(cb) = g.as_ref()
    {
        cb(ev);
    }
}

pub use icons::{AppIconCache, IconName, vector_icon};
pub use morph_box::MorphBox;
pub use motion::{MotionScale, MorphSpring, Presence, PresenceState, Spring, SpringPreset};
pub use theme::{ExpdColors, ExpdTheme, Radii, ThemeAnimator, Typography};
