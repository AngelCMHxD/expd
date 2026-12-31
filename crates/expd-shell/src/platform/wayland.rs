//! Sole Wayland / `pop-os/iced` SCTK integration module for `expd-shell`.
//! All `iced::platform_specific::*` imports are isolated to this single file.

use super::{EdgeAnchors, InputRect, KeyboardFocus, LayerSurfaceSpec, SurfaceLayer};
use iced::platform_specific::runtime::wayland::layer_surface::{
    IcedMargin, IcedOutput, SctkLayerSurfaceSettings,
};
use iced::platform_specific::shell::commands::layer_surface::{
    Anchor, KeyboardInteractivity, Layer, destroy_layer_surface, get_layer_surface,
    set_input_zone, set_keyboard_interactivity,
};
use iced::platform_specific::shell::commands::session_lock;
use iced::{Rectangle, Size, Task, window};

fn map_layer(layer: SurfaceLayer) -> Layer {
    match layer {
        SurfaceLayer::Background => Layer::Background,
        SurfaceLayer::Bottom => Layer::Bottom,
        SurfaceLayer::Top => Layer::Top,
        SurfaceLayer::Overlay => Layer::Overlay,
    }
}

fn map_keyboard(mode: KeyboardFocus) -> KeyboardInteractivity {
    match mode {
        KeyboardFocus::None => KeyboardInteractivity::None,
        KeyboardFocus::OnDemand => KeyboardInteractivity::OnDemand,
        KeyboardFocus::Exclusive => KeyboardInteractivity::Exclusive,
    }
}

fn map_anchor(a: EdgeAnchors) -> Anchor {
    let mut out = Anchor::empty();
    if a.top {
        out |= Anchor::TOP;
    }
    if a.bottom {
        out |= Anchor::BOTTOM;
    }
    if a.left {
        out |= Anchor::LEFT;
    }
    if a.right {
        out |= Anchor::RIGHT;
    }
    out
}

pub fn open_layer_surface<M: 'static>(spec: LayerSurfaceSpec) -> Task<M> {
    let settings = SctkLayerSurfaceSettings {
        id: spec.id,
        layer: map_layer(spec.layer),
        keyboard_interactivity: map_keyboard(spec.keyboard),
        input_zone: None,
        anchor: map_anchor(spec.anchors),
        output: IcedOutput::Active,
        namespace: spec.namespace,
        margin: IcedMargin {
            top: spec.margins.top,
            right: spec.margins.right,
            bottom: spec.margins.bottom,
            left: spec.margins.left,
        },
        size: spec.size,
        exclusive_zone: spec.exclusive_zone,
        size_limits: iced::Limits::NONE,
    };
    get_layer_surface(settings)
}

pub fn close_layer_surface<M: 'static>(id: window::Id) -> Task<M> {
    destroy_layer_surface(id)
}

pub fn set_input_zones<M: 'static>(id: window::Id, rects: Vec<InputRect>) -> Task<M> {
    let mapped: Vec<Rectangle> = rects
        .into_iter()
        .map(|r| Rectangle {
            x: r.x as f32,
            y: r.y as f32,
            width: r.width as f32,
            height: r.height as f32,
        })
        .collect();
    set_input_zone(id, Some(mapped))
}

pub fn set_keyboard_focus<M: 'static>(id: window::Id, mode: KeyboardFocus) -> Task<M> {
    set_keyboard_interactivity(id, map_keyboard(mode))
}

pub fn lock_session<M: 'static>() -> Task<M> {
    session_lock::lock()
}

pub fn unlock_session<M: 'static>() -> Task<M> {
    session_lock::unlock()
}

pub fn open_floating_window(width: f32, height: f32) -> (window::Id, Task<window::Id>) {
    window::open(window::Settings {
        size: Size::new(width, height),
        decorations: false,
        transparent: true,
        resizable: true,
        ..window::Settings::default()
    })
}
