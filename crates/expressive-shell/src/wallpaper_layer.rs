use crate::thumb_cache;
use expressive_core::wallpaper::WallpaperState;
use gtk4::gdk;
use gtk4::glib;
use gtk4::prelude::*;
use gtk4_layer_shell::{Edge, KeyboardMode, Layer, LayerShell};
use libadwaita as adw;
use libadwaita::prelude::*;
use std::cell::{Cell, RefCell};
use std::rc::Rc;

/// Static low-power Wayland background wallpaper layer (`expressive-wallpaper`):
/// - Renders static 1st frame of images/GIFs at 0% idle CPU when `use_awww` is off.
/// - Crossfades smoothly between dual `gtk4::Picture` layers without blank flashes.
/// - Stays disabled in `--side-by-side` mode so it never covers an active v1 session wallpaper.
pub struct WallpaperLayerWindow {
    pub window: gtk4::Window,
    front: gtk4::Picture,
    back: gtk4::Picture,
    showing_front: Cell<bool>,
    current_path: RefCell<String>,
    disabled: bool,
}

impl WallpaperLayerWindow {
    pub fn new(app: &adw::Application, side_by_side: bool) -> Rc<Self> {
        let window = gtk4::Window::builder()
            .application(app)
            .decorated(false)
            .build();

        window.init_layer_shell();
        window.set_namespace(Some("expressive-wallpaper"));
        window.set_layer(Layer::Background);
        window.set_anchor(Edge::Top, true);
        window.set_anchor(Edge::Bottom, true);
        window.set_anchor(Edge::Left, true);
        window.set_anchor(Edge::Right, true);
        window.set_exclusive_zone(-1);
        window.set_keyboard_mode(KeyboardMode::None);

        let overlay = gtk4::Overlay::new();
        overlay.set_hexpand(true);
        overlay.set_vexpand(true);

        let back = gtk4::Picture::new();
        back.set_can_shrink(true);
        back.set_content_fit(gtk4::ContentFit::Cover);
        back.set_opacity(0.0);

        let front = gtk4::Picture::new();
        front.set_can_shrink(true);
        front.set_content_fit(gtk4::ContentFit::Cover);
        front.set_opacity(1.0);

        overlay.set_child(Some(&back));
        overlay.add_overlay(&front);
        window.set_child(Some(&overlay));
        window.set_visible(false);

        Rc::new(Self {
            window,
            front,
            back,
            showing_front: Cell::new(true),
            current_path: RefCell::new(String::new()),
            disabled: side_by_side,
        })
    }

    pub fn update(self: &Rc<Self>, state: &WallpaperState) {
        if self.disabled {
            return;
        }
        let should_show = !state.use_awww && !state.current.is_empty();
        if !should_show {
            if self.window.is_visible() {
                self.window.set_visible(false);
                // Drop textures when handed off to awww so idle RAM stays minimal
                self.front.set_paintable(Option::<&gdk::Paintable>::None);
                self.back.set_paintable(Option::<&gdk::Paintable>::None);
                self.current_path.borrow_mut().clear();
            }
            return;
        }

        if !self.window.is_visible() {
            self.window.present();
        }
        if *self.current_path.borrow() == state.current {
            return;
        }
        *self.current_path.borrow_mut() = state.current.clone();
        let path = state.current.clone();

        // Decode wallpaper out-of-process via thumb_cache so 4K PNGs / animated WebPs
        // never initialize libglycin or leave huge decode arenas inside the main daemon.
        let (tx, rx) = std::sync::mpsc::channel::<Option<(i32, i32, Vec<u8>)>>();
        std::thread::Builder::new()
            .name("wp-static".into())
            .spawn(move || {
                let res = thumb_cache::load_or_generate_rgba(&path, 1920, 1080);
                let _ = tx.send(res);
            })
            .ok();

        let weak = Rc::downgrade(self);
        let expected = state.current.clone();
        glib::timeout_add_local(std::time::Duration::from_millis(16), move || {
            let Some(layer) = weak.upgrade() else {
                return glib::ControlFlow::Break;
            };
            match rx.try_recv() {
                Ok(Some((w, h, rgba))) => {
                    if *layer.current_path.borrow() != expected || !layer.window.is_visible() {
                        return glib::ControlFlow::Break;
                    }
                    let bytes = glib::Bytes::from_owned(rgba);
                    let tex = gdk::MemoryTexture::new(
                        w,
                        h,
                        gdk::MemoryFormat::R8g8b8a8,
                        &bytes,
                        (w as usize) * 4,
                    );
                    let show_front = layer.showing_front.get();
                    if show_front {
                        layer.back.set_paintable(Some(&tex));
                        crossfade(&layer.front, &layer.back);
                        layer.showing_front.set(false);
                    } else {
                        layer.front.set_paintable(Some(&tex));
                        crossfade(&layer.back, &layer.front);
                        layer.showing_front.set(true);
                    }
                    glib::ControlFlow::Break
                }
                Ok(None) | Err(std::sync::mpsc::TryRecvError::Disconnected) => {
                    glib::ControlFlow::Break
                }
                Err(std::sync::mpsc::TryRecvError::Empty) => glib::ControlFlow::Continue,
            }
        });
    }
}

fn crossfade(out_pic: &gtk4::Picture, in_pic: &gtk4::Picture) {
    let out_c = out_pic.clone();
    let in_c = in_pic.clone();
    let target = adw::CallbackAnimationTarget::new(move |t| {
        in_c.set_opacity(t.clamp(0.0, 1.0));
        out_c.set_opacity((1.0 - t).clamp(0.0, 1.0));
    });
    let anim = adw::TimedAnimation::new(in_pic, 0.0, 1.0, 320, target);
    anim.set_easing(adw::Easing::EaseInOutCubic);
    anim.play();
}
