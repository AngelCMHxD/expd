use crate::cairo_helpers;
use crate::morph::ActiveShade;
use expressive_core::audio_viz::BAND_COUNT;
use expressive_core::config::MotionConfig;
use expressive_core::mpris::MediaState;
use expressive_core::theme::{Palette, Rgb};
use expressive_core::umbriel::{self, Workspace};
use gtk4::glib;
use gtk4::prelude::*;
use gtk4_layer_shell::{Edge, KeyboardMode, Layer, LayerShell};
use libadwaita as adw;
use libadwaita::prelude::*;
use std::cell::{Cell, RefCell};
use std::rc::Rc;

struct WsPillItem {
    id: String,
    index: i32,
    btn: gtk4::Button,
    cur_width: Rc<Cell<f64>>,
    active: bool,
    anim: Option<adw::SpringAnimation>,
}

struct VizDrawState {
    spectrum: [f32; BAND_COUNT],
    primary: Rgb,
    on_primary: Rgb,
    is_open: bool,
    visible: bool,
}

pub struct TopBarWindow {
    pub window: gtk4::Window,
    clock_label: gtk4::Label,
    ram_label: gtk4::Label,
    ws_box: gtk4::Box,
    ws_items: RefCell<Vec<WsPillItem>>,
    media_pill: gtk4::Overlay,
    media_label: gtk4::Label,
    viz_area: gtk4::DrawingArea,
    viz_state: Rc<RefCell<VizDrawState>>,
    qs_btn: gtk4::Button,
    motion: MotionConfig,
    rt: tokio::runtime::Handle,
}

impl TopBarWindow {
    pub fn new(
        app: &adw::Application,
        palette: &Palette,
        motion: MotionConfig,
        rt: tokio::runtime::Handle,
        side_by_side_bottom: bool,
        on_toggle_media: impl Fn() + 'static,
        on_toggle_qs: impl Fn() + 'static,
    ) -> Rc<Self> {
        let window = gtk4::Window::builder()
            .application(app)
            .decorated(false)
            .default_height(34)
            .build();

        window.init_layer_shell();
        window.set_namespace(Some("expressive-topbar"));
        window.set_layer(Layer::Top);
        window.set_anchor(Edge::Left, true);
        window.set_anchor(Edge::Right, true);
        if side_by_side_bottom {
            window.set_anchor(Edge::Bottom, true);
            window.set_exclusive_zone(0);
        } else {
            window.set_anchor(Edge::Top, true);
            window.set_exclusive_zone(34);
        }
        window.set_keyboard_mode(KeyboardMode::None);

        let bar = gtk4::CenterBox::new();
        bar.add_css_class("topbar-root");
        bar.set_hexpand(true);
        bar.set_height_request(34);

        // LEFT: Clock + Live RAM PSS badge
        let left_box = gtk4::Box::builder()
            .orientation(gtk4::Orientation::Horizontal)
            .spacing(8)
            .valign(gtk4::Align::Center)
            .build();

        let clock_label = gtk4::Label::builder()
            .label("--:--")
            .css_classes(["clock-label"])
            .build();
        let clock_pill = gtk4::Box::builder()
            .css_classes(["topbar-pill"])
            .valign(gtk4::Align::Center)
            .build();
        clock_pill.append(&clock_label);

        let ram_label = gtk4::Label::builder()
            .label("PSS -- MiB")
            .css_classes(["ram-badge"])
            .valign(gtk4::Align::Center)
            .build();

        left_box.append(&clock_pill);
        left_box.append(&ram_label);

        // CENTER: Morphing Workspace Pills (`TopBarCenterPill.qml`)
        let ws_box = gtk4::Box::builder()
            .orientation(gtk4::Orientation::Horizontal)
            .spacing(6)
            .css_classes(["ws-container"])
            .valign(gtk4::Align::Center)
            .build();

        // Mouse wheel scrolls workspaces directly over $UMBRIEL_SOCKET
        let scroll = gtk4::EventControllerScroll::new(gtk4::EventControllerScrollFlags::VERTICAL);
        {
            let rt_scroll = rt.clone();
            scroll.connect_scroll(move |_, _, dy| {
                let action = if dy < 0.0 {
                    "workspace-previous"
                } else {
                    "workspace-next"
                };
                rt_scroll.spawn(async move {
                    let _ = umbriel::send_action(action).await;
                });
                glib::Propagation::Stop
            });
        }
        ws_box.add_controller(scroll);

        // RIGHT: Live 24-band Cairo FFT MediaPill + QuickSettings Status Pill
        let right_box = gtk4::Box::builder()
            .orientation(gtk4::Orientation::Horizontal)
            .spacing(8)
            .valign(gtk4::Align::Center)
            .build();

        let media_pill = gtk4::Overlay::new();
        media_pill.add_css_class("media-pill");
        media_pill.set_overflow(gtk4::Overflow::Hidden);
        media_pill.set_hexpand(false);
        media_pill.set_halign(gtk4::Align::End);
        media_pill.set_valign(gtk4::Align::Center);
        media_pill.set_size_request(164, 24);

        let viz_state = Rc::new(RefCell::new(VizDrawState {
            spectrum: [0.0; BAND_COUNT],
            primary: palette.primary_rgb,
            on_primary: palette.on_primary_rgb,
            is_open: false,
            visible: true,
        }));

        // 1:1 port of `TopBarMediaPill.qml`'s adaptive 24-band audio visualizer behind pill content
        let viz_area = gtk4::DrawingArea::builder()
            .content_width(164)
            .content_height(24)
            .hexpand(false)
            .vexpand(false)
            .can_target(false)
            .build();
        {
            let vs = Rc::clone(&viz_state);
            viz_area.set_draw_func(move |_area, cr, width, height| {
                let st = vs.borrow();
                if !st.visible || width < 24 {
                    return;
                }
                let w = width as f64;
                let h = height as f64;
                let pad_x = 6.0;
                let usable_w = w - pad_x * 2.0;
                let step = 4.5;
                let bar_w = 2.2;
                let count = ((usable_w / step).floor() as usize).max(4);
                let total_w = (count - 1) as f64 * step + bar_w;
                let start_x = (w - total_w) * 0.5;
                let max_h = (h - 6.0).max(2.0);

                if st.is_open {
                    cr.set_source_rgba(st.on_primary.r, st.on_primary.g, st.on_primary.b, 0.24);
                } else {
                    cr.set_source_rgba(st.primary.r, st.primary.g, st.primary.b, 0.30);
                }

                for i in 0..count {
                    let pos = if count > 1 {
                        (i as f64 / (count - 1) as f64) * (BAND_COUNT - 1) as f64
                    } else {
                        0.0
                    };
                    let lo = (pos.floor() as usize).min(BAND_COUNT - 1);
                    let hi = (lo + 1).min(BAND_COUNT - 1);
                    let frac = pos - lo as f64;
                    let val = st.spectrum[lo] as f64 * (1.0 - frac) + st.spectrum[hi] as f64 * frac;
                    let bh = (max_h * (0.12 + 0.88 * val)).max(2.5);
                    let bx = start_x + i as f64 * step;
                    let by = h - 3.0 - bh;
                    cairo_helpers::rounded_rect(cr, bx, by, bar_w, bh, 1.1);
                    let _ = cr.fill();
                }
            });
        }

        let media_inner = gtk4::Box::builder()
            .orientation(gtk4::Orientation::Horizontal)
            .spacing(6)
            .margin_start(10)
            .margin_end(10)
            .valign(gtk4::Align::Center)
            .halign(gtk4::Align::Center)
            .build();
        let media_icon = gtk4::Label::builder()
            .label("󰎆")
            .css_classes(["mono"])
            .build();
        let media_label = gtk4::Label::builder()
            .label("Media")
            .css_classes(["media-pill-label"])
            .ellipsize(gtk4::pango::EllipsizeMode::End)
            .max_width_chars(18)
            .build();
        media_inner.append(&media_icon);
        media_inner.append(&media_label);

        media_pill.set_child(Some(&viz_area));
        media_pill.add_overlay(&media_inner);

        let media_click = gtk4::GestureClick::new();
        media_click.connect_released(move |_, _, _, _| on_toggle_media());
        media_pill.add_controller(media_click);

        let qs_btn = gtk4::Button::builder()
            .label("󰕾   󰤨   Quick Settings")
            .css_classes(["topbar-pill"])
            .hexpand(false)
            .valign(gtk4::Align::Center)
            .build();
        qs_btn.connect_clicked(move |_| on_toggle_qs());

        right_box.append(&media_pill);
        right_box.append(&qs_btn);

        bar.set_start_widget(Some(&left_box));
        bar.set_center_widget(Some(&ws_box));
        bar.set_end_widget(Some(&right_box));
        window.set_child(Some(&bar));

        let this = Rc::new(Self {
            window,
            clock_label,
            ram_label,
            ws_box,
            ws_items: RefCell::new(Vec::new()),
            media_pill,
            media_label,
            viz_area,
            viz_state,
            qs_btn,
            motion,
            rt,
        });

        this.refresh_clock_and_ram();
        this
    }

    pub fn refresh_clock_and_ram(&self) {
        if let Ok(now) = glib::DateTime::now_local()
            && let Ok(fmt) = now.format("%a, %b %-d  ·  %-I:%M %p")
        {
            self.clock_label.set_label(&fmt);
        }
        let (pss, _rss) = expressive_core::read_self_memory_mib();
        self.ram_label.set_label(&format!("PSS {pss:.1} MiB"));
    }

    pub fn update_palette(&self, palette: &Palette) {
        let mut st = self.viz_state.borrow_mut();
        st.primary = palette.primary_rgb;
        st.on_primary = palette.on_primary_rgb;
        drop(st);
        self.viz_area.queue_draw();
    }

    pub fn set_active_shade(&self, shade: ActiveShade) {
        let media_open = shade == ActiveShade::Media;
        let qs_open = shade == ActiveShade::QuickSettings;

        if media_open {
            self.media_pill.add_css_class("open");
        } else {
            self.media_pill.remove_css_class("open");
        }
        if qs_open {
            self.qs_btn.add_css_class("active-pill");
        } else {
            self.qs_btn.remove_css_class("active-pill");
        }

        self.viz_state.borrow_mut().is_open = media_open;
        self.viz_area.queue_draw();
    }

    pub fn set_viz_enabled(&self, enabled: bool) {
        self.viz_state.borrow_mut().visible = enabled;
        self.viz_area.queue_draw();
    }

    pub fn update_spectrum(&self, spec: [f32; BAND_COUNT]) {
        self.viz_state.borrow_mut().spectrum = spec;
        if self.viz_area.is_mapped() {
            self.viz_area.queue_draw();
        }
    }

    pub fn update_media(&self, state: &MediaState) {
        if state.has_player() {
            self.media_label.set_label(&state.title);
            if state.is_playing {
                self.media_pill.add_css_class("playing");
            } else {
                self.media_pill.remove_css_class("playing");
            }
        } else {
            self.media_label.set_label("Media");
            self.media_pill.remove_css_class("playing");
        }
    }

    /// Reconcile workspace pills in place and spring-morph pill widths on workspace switches!
    pub fn update_workspaces(&self, workspaces: &[Workspace]) {
        let mut items = self.ws_items.borrow_mut();
        let same_ids = items.len() == workspaces.len()
            && items
                .iter()
                .zip(workspaces.iter())
                .all(|(a, b)| a.id == b.id);

        if !same_ids {
            while let Some(child) = self.ws_box.first_child() {
                self.ws_box.remove(&child);
            }
            items.clear();

            for ws in workspaces {
                let target_w = if ws.active { 38.0 } else { 22.0 };
                let label = if ws.name.is_empty() {
                    ws.index.to_string()
                } else {
                    ws.name.clone()
                };
                let btn = gtk4::Button::builder()
                    .label(&label)
                    .css_classes(["ws-pill"])
                    .width_request(target_w as i32)
                    .height_request(20)
                    .build();
                if ws.occupied {
                    btn.add_css_class("occupied");
                }
                if ws.active {
                    btn.add_css_class("active");
                }

                let idx = ws.index;
                let rt = self.rt.clone();
                btn.connect_clicked(move |_| {
                    rt.spawn(async move {
                        let _ = umbriel::send_action(&format!("workspace-switch {idx}")).await;
                    });
                });

                self.ws_box.append(&btn);
                items.push(WsPillItem {
                    id: ws.id.clone(),
                    index: ws.index,
                    btn,
                    cur_width: Rc::new(Cell::new(target_w)),
                    active: ws.active,
                    anim: None,
                });
            }
            return;
        }

        // Update existing pills in place with smooth `adw::SpringAnimation` width morphing
        for (item, ws) in items.iter_mut().zip(workspaces.iter()) {
            if ws.occupied {
                item.btn.add_css_class("occupied");
            } else {
                item.btn.remove_css_class("occupied");
            }

            if item.active != ws.active {
                item.active = ws.active;
                if ws.active {
                    item.btn.add_css_class("active");
                } else {
                    item.btn.remove_css_class("active");
                }

                if let Some(old) = item.anim.take() {
                    old.pause();
                }

                let from_w = item.cur_width.get();
                let to_w = if ws.active { 38.0 } else { 22.0 };
                let btn_c = item.btn.clone();
                let cur_w_c = Rc::clone(&item.cur_width);

                let target = adw::CallbackAnimationTarget::new(move |w| {
                    cur_w_c.set(w);
                    btn_c.set_width_request(w.round().max(16.0) as i32);
                });
                let params = adw::SpringParams::new(
                    self.motion.morph_damping_ratio,
                    1.0,
                    self.motion.morph_stiffness,
                );
                let anim = adw::SpringAnimation::new(&item.btn, from_w, to_w, params, target);
                anim.set_epsilon(0.2);
                anim.play();
                item.anim = Some(anim);
            }
            let _ = item.index;
        }
    }
}
