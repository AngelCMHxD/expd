//! Platform surface abstraction isolating all Wayland/SCTK calls inside `platform/wayland.rs`.
//! Views and sub-models stay 100% platform-agnostic.

#![allow(dead_code)]

pub mod wayland;

use iced::{Subscription, Task, window};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SurfaceLayer {
    Background,
    Bottom,
    Top,
    Overlay,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum KeyboardFocus {
    None,
    OnDemand,
    Exclusive,
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct EdgeAnchors {
    pub top: bool,
    pub bottom: bool,
    pub left: bool,
    pub right: bool,
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct SurfaceMargins {
    pub top: i32,
    pub right: i32,
    pub bottom: i32,
    pub left: i32,
}

/// Opaque output handle isolated inside `platform`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum OutputTarget {
    Active,
    Output(wayland::OutputHandle),
}

#[derive(Debug, Clone)]
pub enum PlatformOutputEvent {
    Created {
        key: u32,
        name: String,
        handle: wayland::OutputHandle,
        logical_pos: (i32, i32),
        logical_size: (u32, u32),
    },
    Updated {
        key: u32,
        name: String,
        logical_pos: (i32, i32),
        logical_size: (u32, u32),
    },
    Removed {
        key: u32,
    },
}

#[derive(Debug, Clone)]
pub struct LayerSurfaceSpec {
    pub id: window::Id,
    pub namespace: String,
    pub layer: SurfaceLayer,
    pub output: OutputTarget,
    pub anchors: EdgeAnchors,
    pub size: Option<(Option<u32>, Option<u32>)>,
    pub exclusive_zone: i32,
    pub margins: SurfaceMargins,
    pub keyboard: KeyboardFocus,
    /// When `Some(rects)`, configures the initial Wayland input region (empty Vec = click-through).
    pub input_zones: Option<Vec<InputRect>>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct InputRect {
    pub x: i32,
    pub y: i32,
    pub width: i32,
    pub height: i32,
}

/// Platform-isolated surface manager facade.
pub struct PlatformSurface;

impl PlatformSurface {
    pub fn open_layer<M: 'static>(spec: LayerSurfaceSpec) -> Task<M> {
        wayland::open_layer_surface(spec)
    }

    pub fn close_layer<M: 'static>(id: window::Id) -> Task<M> {
        wayland::close_layer_surface(id)
    }

    pub fn set_input_zones<M: 'static>(id: window::Id, rects: Vec<InputRect>) -> Task<M> {
        wayland::set_input_zones(id, rects)
    }

    pub fn set_keyboard_focus<M: 'static>(id: window::Id, mode: KeyboardFocus) -> Task<M> {
        wayland::set_keyboard_focus(id, mode)
    }

    pub fn listen_outputs() -> Subscription<PlatformOutputEvent> {
        wayland::listen_outputs()
    }

    pub fn lock_session<M: 'static>() -> Task<M> {
        wayland::lock_session()
    }

    pub fn unlock_session<M: 'static>() -> Task<M> {
        wayland::unlock_session()
    }

    /// Open a frameless floating `xdg_toplevel` window (`decorations: false` avoids slow
    /// CPU `sctk-adwaita` CSD shadows on Umbriel).
    pub fn open_floating_window(width: f32, height: f32) -> (window::Id, Task<window::Id>) {
        wayland::open_floating_window(width, height)
    }
}
