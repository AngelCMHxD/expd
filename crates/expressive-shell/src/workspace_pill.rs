use expressive_core::config::MotionConfig;
use expressive_core::desktop::{self, AppCatalog};
use expressive_core::umbriel::{self, ScratchpadSummary, UmbrielState};
use gtk4::glib;
use gtk4::prelude::*;
use libadwaita as adw;
use libadwaita::prelude::*;
use std::cell::{Cell, RefCell};
use std::rc::Rc;

struct WsSlot {
    id: String,
    index: i32,
    active: bool,
    occupied: bool,
    container: gtk4::Box,
    content_box: gtk4::Overlay,
    halo_fixed: gtk4::Fixed,
    halo: gtk4::Box,
    icon_row: gtk4::Box,
    empty_dot: gtk4::Box,
    cur_w: Rc<Cell<f64>>,
    cur_h: Rc<Cell<f64>>,
    halo_x: Rc<Cell<f64>>,
    last_win_sig: Vec<(String, String)>,
    last_focus_idx: i32,
    size_anim: Option<adw::SpringAnimation>,
    halo_anim: Option<adw::SpringAnimation>,
}

struct ScratchpadSlot {
    name: String,
    app_id: String,
    visible: bool,
    chip: gtk4::Box,
    icon_holder: gtk4::Box,
    label: gtk4::Label,
}

/// 1:1 Rust + GTK4 port of `components/topbar/TopBarCenterPill.qml`:
/// - Inactive empty workspaces: 6x6 dots
/// - Inactive occupied workspaces: 8x8 dots
/// - Active workspace: spring-morphed 22px pill containing 14x14 running app icons + gliding 18x18 focus halo
/// - Right side: vertical divider + expandable scratchpad chips (e.g. Discord)
pub struct WorkspacePill {
    pub root: gtk4::Box,
    row: gtk4::Box,
    ws_group: gtk4::Box,
    divider: gtk4::Box,
    sp_group: gtk4::Box,
    ws_slots: RefCell<Vec<WsSlot>>,
    sp_slots: RefCell<Vec<ScratchpadSlot>>,
    catalog: Rc<AppCatalog>,
    motion: MotionConfig,
    rt: tokio::runtime::Handle,
}

impl WorkspacePill {
    pub fn new(
        catalog: Rc<AppCatalog>,
        motion: MotionConfig,
        rt: tokio::runtime::Handle,
    ) -> Rc<Self> {
        let root = gtk4::Box::builder()
            .orientation(gtk4::Orientation::Horizontal)
            .css_classes(["ws-container"])
            .height_request(26)
            .valign(gtk4::Align::Center)
            .hexpand(false)
            .build();

        let row = gtk4::Box::builder()
            .orientation(gtk4::Orientation::Horizontal)
            .spacing(6)
            .valign(gtk4::Align::Center)
            .margin_start(9)
            .margin_end(9)
            .build();

        let ws_group = gtk4::Box::builder()
            .orientation(gtk4::Orientation::Horizontal)
            .spacing(6)
            .valign(gtk4::Align::Center)
            .build();

        let divider = gtk4::Box::builder()
            .css_classes(["ws-divider"])
            .width_request(1)
            .height_request(12)
            .valign(gtk4::Align::Center)
            .visible(false)
            .build();

        let sp_group = gtk4::Box::builder()
            .orientation(gtk4::Orientation::Horizontal)
            .spacing(6)
            .valign(gtk4::Align::Center)
            .visible(false)
            .build();

        row.append(&ws_group);
        row.append(&divider);
        row.append(&sp_group);
        root.append(&row);

        // Scroll wheel switches prev/next workspace directly over $UMBRIEL_SOCKET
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
        root.add_controller(scroll);

        Rc::new(Self {
            root,
            row,
            ws_group,
            divider,
            sp_group,
            ws_slots: RefCell::new(Vec::new()),
            sp_slots: RefCell::new(Vec::new()),
            catalog,
            motion,
            rt,
        })
    }

    pub fn update(&self, state: &UmbrielState) {
        self.sync_workspaces(state);
        self.sync_scratchpads(&state.scratchpads());

        // Dynamic edge padding matching TopBarCenterPill.qml L59–63
        let first_active = state.workspaces.first().is_some_and(|w| w.active);
        let sps = state.scratchpads();
        let right_edge_active = if let Some(last_sp) = sps.last() {
            last_sp.visible
        } else {
            state.workspaces.last().is_some_and(|w| w.active)
        };
        self.row.set_margin_start(if first_active { 2 } else { 9 });
        self.row
            .set_margin_end(if right_edge_active { 2 } else { 9 });
    }

    fn sync_workspaces(&self, state: &UmbrielState) {
        let workspaces = &state.workspaces;
        let mut slots = self.ws_slots.borrow_mut();

        let same_ids = slots.len() == workspaces.len()
            && slots.iter().zip(workspaces.iter()).all(|(s, w)| s.id == w.id);

        if !same_ids {
            while let Some(child) = self.ws_group.first_child() {
                self.ws_group.remove(&child);
            }
            slots.clear();

            for ws in workspaces {
                let slot = self.create_ws_slot(ws.id.clone(), ws.index, ws.active, ws.occupied);
                self.ws_group.append(&slot.container);
                slots.push(slot);
            }
        }

        for (slot, ws) in slots.iter_mut().zip(workspaces.iter()) {
            slot.index = ws.index;
            let wins = state.windows_in_workspace(&ws.id);
            let win_sig: Vec<(String, String)> = wins
                .iter()
                .map(|w| (w.id.clone(), w.app_id.clone()))
                .collect();
            let focus_idx = wins
                .iter()
                .position(|w| w.active || w.focused)
                .map(|i| i as i32)
                .unwrap_or(-1);

            let active_changed = slot.active != ws.active;
            let occ_changed = slot.occupied != ws.occupied;
            let wins_changed = slot.last_win_sig != win_sig;
            let focus_changed = slot.last_focus_idx != focus_idx;

            slot.active = ws.active;
            slot.occupied = ws.occupied;

            // Update dot/pill CSS classes
            set_class(&slot.container, "ws-dot-active", ws.active);
            set_class(&slot.container, "ws-dot-occupied", !ws.active && ws.occupied);
            set_class(&slot.container, "ws-dot-empty", !ws.active && !ws.occupied);

            // Rebuild mini app icons inside active pill when windows change (or first build)
            if wins_changed || (active_changed && ws.active) {
                slot.last_win_sig = win_sig;
                while let Some(ch) = slot.icon_row.first_child() {
                    slot.icon_row.remove(&ch);
                }

                for w in &wins {
                    let item_btn = gtk4::Box::builder()
                        .width_request(18)
                        .height_request(18)
                        .halign(gtk4::Align::Center)
                        .valign(gtk4::Align::Center)
                        .build();
                    let icon = build_app_icon(&self.catalog, &w.app_id, "", 14, false);
                    item_btn.append(&icon);

                    let click = gtk4::GestureClick::builder().button(1).build();
                    let win_id = w.id.clone();
                    let rt = self.rt.clone();
                    click.connect_released(move |g, _, _, _| {
                        g.set_state(gtk4::EventSequenceState::Claimed);
                        let wid = win_id.clone();
                        rt.spawn(async move {
                            let _ = umbriel::focus_window(&wid).await;
                        });
                    });
                    item_btn.add_controller(click);
                    slot.icon_row.append(&item_btn);
                }
            }

            // Show/hide icon container vs empty dot inside active pill
            slot.content_box.set_visible(ws.active);
            if ws.active {
                let has_wins = !wins.is_empty();
                slot.empty_dot.set_visible(!has_wins);
                slot.icon_row.set_visible(has_wins);
                slot.halo_fixed.set_visible(has_wins && focus_idx >= 0);

                if has_wins && focus_idx >= 0 && (focus_changed || active_changed || wins_changed) {
                    let target_x = (focus_idx as f64) * 22.0; // 18px slot + 4px spacing
                    if let Some(old) = slot.halo_anim.take() {
                        old.pause();
                    }
                    if active_changed || slot.last_focus_idx < 0 {
                        slot.halo_x.set(target_x);
                        slot.halo_fixed.move_(&slot.halo, target_x, 0.0);
                    } else {
                        let from_x = slot.halo_x.get();
                        let fx = slot.halo_fixed.clone();
                        let h_w = slot.halo.clone();
                        let hx = Rc::clone(&slot.halo_x);
                        let target = adw::CallbackAnimationTarget::new(move |x| {
                            hx.set(x);
                            fx.move_(&h_w, x, 0.0);
                        });
                        let params = adw::SpringParams::new(
                            self.motion.morph_damping_ratio,
                            1.0,
                            self.motion.morph_stiffness,
                        );
                        let anim =
                            adw::SpringAnimation::new(&slot.halo, from_x, target_x, params, target);
                        anim.set_epsilon(0.15);
                        anim.play();
                        slot.halo_anim = Some(anim);
                    }
                }
                slot.last_focus_idx = focus_idx;
            } else {
                slot.last_focus_idx = -1;
            }

            // Spring-morph width & height between 6x6 / 8x8 dot and 22px active app-icon pill
            let (target_w, target_h) = if ws.active {
                let n = wins.len();
                let icons_w = if n > 0 {
                    (n as f64) * 18.0 + ((n - 1) as f64) * 4.0
                } else {
                    0.0
                };
                ((icons_w + 10.0).max(26.0), 22.0)
            } else if ws.occupied {
                (8.0, 8.0)
            } else {
                (6.0, 6.0)
            };

            let needs_size_anim = (slot.cur_w.get() - target_w).abs() > 0.5
                || (slot.cur_h.get() - target_h).abs() > 0.5
                || active_changed
                || occ_changed;

            if needs_size_anim {
                if let Some(old) = slot.size_anim.take() {
                    old.pause();
                }
                let from_w = slot.cur_w.get();
                let from_h = slot.cur_h.get();
                let cw = Rc::clone(&slot.cur_w);
                let ch = Rc::clone(&slot.cur_h);
                let cont = slot.container.clone();

                let target = adw::CallbackAnimationTarget::new(move |t| {
                    let w = (from_w + (target_w - from_w) * t).max(4.0);
                    let h = (from_h + (target_h - from_h) * t).max(4.0);
                    cw.set(w);
                    ch.set(h);
                    cont.set_size_request(w.round() as i32, h.round() as i32);
                });
                let params = adw::SpringParams::new(
                    self.motion.morph_damping_ratio,
                    1.0,
                    self.motion.morph_stiffness,
                );
                let anim = adw::SpringAnimation::new(&slot.container, 0.0, 1.0, params, target);
                anim.set_epsilon(0.004);
                anim.play();
                slot.size_anim = Some(anim);
            }
        }
    }

    fn create_ws_slot(&self, id: String, index: i32, active: bool, occupied: bool) -> WsSlot {
        let init_w = if active {
            26.0
        } else if occupied {
            8.0
        } else {
            6.0
        };
        let init_h = if active {
            22.0
        } else if occupied {
            8.0
        } else {
            6.0
        };

        let container = gtk4::Box::builder()
            .orientation(gtk4::Orientation::Horizontal)
            .halign(gtk4::Align::Center)
            .valign(gtk4::Align::Center)
            .width_request(init_w as i32)
            .height_request(init_h as i32)
            .overflow(gtk4::Overflow::Hidden)
            .css_classes(["ws-dot"])
            .build();
        container.set_cursor_from_name(Some("pointer"));

        // Left-click inactive dot -> switch workspace; Middle-click -> overview-toggle
        let click = gtk4::GestureClick::builder().button(0).build();
        {
            let rt = self.rt.clone();
            click.connect_released(move |g, _, _, _| {
                let btn = g.current_button();
                if btn == 2 {
                    rt.spawn(async move {
                        let _ = umbriel::toggle_overview().await;
                    });
                } else if btn == 1 {
                    rt.spawn(async move {
                        let _ = umbriel::switch_workspace(index).await;
                    });
                }
            });
        }
        container.add_controller(click);

        // Active inner overlay: gliding 18x18 halo + 18x18 icon row + empty fallback dot
        let content_box = gtk4::Overlay::new();
        content_box.set_halign(gtk4::Align::Center);
        content_box.set_valign(gtk4::Align::Center);
        content_box.set_hexpand(true);
        content_box.set_visible(active);

        let halo_fixed = gtk4::Fixed::new();
        halo_fixed.set_height_request(18);
        halo_fixed.set_halign(gtk4::Align::Start);
        halo_fixed.set_valign(gtk4::Align::Center);
        halo_fixed.set_can_target(false);

        let halo = gtk4::Box::builder()
            .css_classes(["ws-focus-halo"])
            .width_request(18)
            .height_request(18)
            .can_target(false)
            .build();
        halo_fixed.put(&halo, 0.0, 0.0);

        let icon_row = gtk4::Box::builder()
            .orientation(gtk4::Orientation::Horizontal)
            .spacing(4)
            .height_request(18)
            .halign(gtk4::Align::Center)
            .valign(gtk4::Align::Center)
            .build();

        let empty_dot = gtk4::Box::builder()
            .css_classes(["ws-empty-active-dot"])
            .width_request(6)
            .height_request(6)
            .halign(gtk4::Align::Center)
            .valign(gtk4::Align::Center)
            .visible(false)
            .build();

        // Base child = halo_fixed, overlays = icon_row + empty_dot so icons render ABOVE the focus halo
        content_box.set_child(Some(&halo_fixed));
        content_box.add_overlay(&icon_row);
        content_box.add_overlay(&empty_dot);

        container.append(&content_box);

        WsSlot {
            id,
            index,
            active,
            occupied,
            container,
            content_box,
            halo_fixed,
            halo,
            icon_row,
            empty_dot,
            cur_w: Rc::new(Cell::new(init_w)),
            cur_h: Rc::new(Cell::new(init_h)),
            halo_x: Rc::new(Cell::new(0.0)),
            last_win_sig: Vec::new(),
            last_focus_idx: -1,
            size_anim: None,
            halo_anim: None,
        }
    }

    fn sync_scratchpads(&self, sps: &[ScratchpadSummary]) {
        let has_sp = !sps.is_empty();
        self.divider.set_visible(has_sp);
        self.sp_group.set_visible(has_sp);

        let mut slots = self.sp_slots.borrow_mut();
        let same_names = slots.len() == sps.len()
            && slots
                .iter()
                .zip(sps.iter())
                .all(|(s, sp)| s.name == sp.name);

        if !same_names {
            while let Some(ch) = self.sp_group.first_child() {
                self.sp_group.remove(&ch);
            }
            slots.clear();

            for sp in sps {
                let chip = gtk4::Box::builder()
                    .orientation(gtk4::Orientation::Horizontal)
                    .spacing(5)
                    .height_request(22)
                    .valign(gtk4::Align::Center)
                    .css_classes(["sp-chip"])
                    .build();
                chip.set_cursor_from_name(Some("pointer"));

                let icon_holder = gtk4::Box::builder()
                    .halign(gtk4::Align::Center)
                    .valign(gtk4::Align::Center)
                    .build();
                let icon = build_app_icon(&self.catalog, &sp.app_id, &sp.name, 14, sp.visible);
                icon_holder.append(&icon);

                let cap_name = capitalize(&sp.name);
                let label = gtk4::Label::builder()
                    .label(&cap_name)
                    .css_classes(["sp-label"])
                    .visible(sp.visible)
                    .build();

                chip.append(&icon_holder);
                chip.append(&label);

                let click = gtk4::GestureClick::builder().button(1).build();
                let name = sp.name.clone();
                let rt = self.rt.clone();
                click.connect_released(move |_, _, _, _| {
                    let n = name.clone();
                    rt.spawn(async move {
                        let _ = umbriel::toggle_scratchpad(&n).await;
                    });
                });
                chip.add_controller(click);

                self.sp_group.append(&chip);
                slots.push(ScratchpadSlot {
                    name: sp.name.clone(),
                    app_id: sp.app_id.clone(),
                    visible: sp.visible,
                    chip,
                    icon_holder,
                    label,
                });
            }
        }

        for (slot, sp) in slots.iter_mut().zip(sps.iter()) {
            slot.visible = sp.visible;
            set_class(&slot.chip, "visible", sp.visible);
            slot.label.set_visible(sp.visible);
            slot.icon_holder
                .set_opacity(if sp.visible { 1.0 } else { 0.6 });

            if slot.app_id != sp.app_id {
                slot.app_id = sp.app_id.clone();
                while let Some(ch) = slot.icon_holder.first_child() {
                    slot.icon_holder.remove(&ch);
                }
                let icon = build_app_icon(&self.catalog, &sp.app_id, &sp.name, 14, sp.visible);
                slot.icon_holder.append(&icon);
            }
        }
    }
}

/// 1:1 port of `components/AppIcon.qml`: resolves FreeDesktop icon via `gtk::IconTheme`
/// (with `.desktop` lookup & Umbriel overrides) and falls back to a rounded monogram badge.
pub fn build_app_icon(
    catalog: &AppCatalog,
    app_id: &str,
    fallback_name: &str,
    size: i32,
    selected: bool,
) -> gtk4::Widget {
    if let Some(icon_ref) = catalog.icon_for_app_id(app_id) {
        if icon_ref.starts_with('/') && std::path::Path::new(&icon_ref).exists() {
            return gtk4::Image::builder()
                .file(&icon_ref)
                .pixel_size(size)
                .halign(gtk4::Align::Center)
                .valign(gtk4::Align::Center)
                .build()
                .upcast();
        }
        if let Some(display) = gtk4::gdk::Display::default() {
            let theme = gtk4::IconTheme::for_display(&display);
            if theme.has_icon(&icon_ref) {
                return gtk4::Image::builder()
                    .icon_name(&icon_ref)
                    .pixel_size(size)
                    .halign(gtk4::Align::Center)
                    .valign(gtk4::Align::Center)
                    .build()
                    .upcast();
            }
            let stem = icon_ref
                .trim_end_matches(".png")
                .trim_end_matches(".svg")
                .trim_end_matches(".webp");
            if stem != icon_ref && theme.has_icon(stem) {
                return gtk4::Image::builder()
                    .icon_name(stem)
                    .pixel_size(size)
                    .halign(gtk4::Align::Center)
                    .valign(gtk4::Align::Center)
                    .build()
                    .upcast();
            }
        }
    }

    // Monogram fallback badge (`AppIcon.qml` L31–47)
    let display = if !fallback_name.is_empty() {
        fallback_name.to_string()
    } else {
        catalog.display_name_for_app_id(app_id)
    };
    let initial = desktop::initial_for_name(&display);
    let badge = gtk4::Box::builder()
        .width_request(size)
        .height_request(size)
        .halign(gtk4::Align::Center)
        .valign(gtk4::Align::Center)
        .css_classes(if selected {
            vec!["app-monogram", "selected"]
        } else {
            vec!["app-monogram"]
        })
        .build();
    let lbl = gtk4::Label::builder()
        .label(&initial)
        .halign(gtk4::Align::Center)
        .valign(gtk4::Align::Center)
        .hexpand(true)
        .vexpand(true)
        .build();
    badge.append(&lbl);
    badge.upcast()
}

fn capitalize(s: &str) -> String {
    let mut chars = s.chars();
    match chars.next() {
        Some(first) => format!("{}{}", first.to_uppercase(), chars.as_str()),
        None => String::new(),
    }
}

fn set_class(widget: &impl IsA<gtk4::Widget>, class: &str, active: bool) {
    if active {
        widget.add_css_class(class);
    } else {
        widget.remove_css_class(class);
    }
}
