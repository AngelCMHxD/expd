use crate::context_menu::{
    ContextMenuAnchor, ContextMenuItem, ContextMenuSpec, ContextMenuWindow, MenuIcon, MenuItemTone,
};
use crate::icons::{self, VectorIcon};
use crate::thumb_cache;
use expressive_core::bangs::{self, BangCatalog};
use expressive_core::config::ShellConfig;
use expressive_core::desktop::{self, AppCatalog, DesktopApp};
use expressive_core::notifications::NotificationHandle;
use expressive_core::theme::{Palette, Rgb};
use gtk4::gdk;
use gtk4::glib;
use gtk4::prelude::*;
use std::cell::{Cell, RefCell};
use std::collections::HashSet;
use std::rc::Rc;
use std::sync::Arc;

fn make_vec_icon(
    icon: VectorIcon,
    box_size: i32,
    draw_size: f64,
) -> (gtk4::DrawingArea, Rc<RefCell<VectorIcon>>) {
    let st = Rc::new(RefCell::new(icon));
    let area = gtk4::DrawingArea::builder()
        .content_width(box_size)
        .content_height(box_size)
        .halign(gtk4::Align::Center)
        .valign(gtk4::Align::Center)
        .build();
    let st_c = Rc::clone(&st);
    area.set_draw_func(move |w, cr, width, height| {
        let rgba = w.color();
        let fg = Rgb {
            r: rgba.red() as f64,
            g: rgba.green() as f64,
            b: rgba.blue() as f64,
        };
        let ic = st_c.borrow();
        icons::draw_icon(
            cr,
            &ic,
            width as f64 * 0.5,
            height as f64 * 0.5,
            draw_size,
            fg,
            fg,
            rgba.alpha() as f64,
        );
    });
    (area, st)
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum LauncherCommand {
    OpenWallpapers,
    OpenSession,
    OpenQuickSettings,
    OpenNotifications,
    OpenCalendar,
    ToggleDnd,
    Lock,
    Suspend,
    Reboot,
    PowerOff,
}

#[derive(Clone)]
enum ResultKind {
    App(DesktopApp),
    Command(LauncherCommand),
    BangOpen(String),
    BangFill(String),
    Calc(String),
    RunBg(String),
    RunTerm(String),
    Web(String),
}

#[derive(Clone)]
struct SearchRow {
    kind: ResultKind,
    title_markup: String,
    subtitle: String,
    badge: String,
    icon_name: Option<String>,
    vec_icon: Option<VectorIcon>,
}

struct SystemCmdSpec {
    cmd: LauncherCommand,
    name: &'static str,
    desc: &'static str,
    icon: VectorIcon,
    keywords: &'static str,
}

const SYSTEM_COMMANDS: &[SystemCmdSpec] = &[
    SystemCmdSpec {
        cmd: LauncherCommand::OpenWallpapers,
        name: "Wallpapers",
        desc: "Open wallpaper picker & Matugen theme generator",
        icon: VectorIcon::Wallpaper,
        keywords: "wallpaper background theme matugen",
    },
    SystemCmdSpec {
        cmd: LauncherCommand::OpenQuickSettings,
        name: "Quick Settings",
        desc: "Open control center (Wi-Fi, Bluetooth, Sound, Display)",
        icon: VectorIcon::Settings,
        keywords: "settings control center wifi bluetooth audio volume brightness",
    },
    SystemCmdSpec {
        cmd: LauncherCommand::OpenNotifications,
        name: "Notifications",
        desc: "View notification center & history",
        icon: VectorIcon::Bell {
            dnd: false,
            unread: false,
        },
        keywords: "notifications alerts history bell",
    },
    SystemCmdSpec {
        cmd: LauncherCommand::OpenCalendar,
        name: "Calendar",
        desc: "View monthly calendar & upcoming events",
        icon: VectorIcon::Customize,
        keywords: "calendar date agenda events schedule",
    },
    SystemCmdSpec {
        cmd: LauncherCommand::ToggleDnd,
        name: "Toggle Do Not Disturb",
        desc: "Mute or unmute notification popups",
        icon: VectorIcon::Bell {
            dnd: true,
            unread: false,
        },
        keywords: "dnd quiet mute notifications",
    },
    SystemCmdSpec {
        cmd: LauncherCommand::OpenSession,
        name: "Power & Session",
        desc: "Lock, suspend, reboot, or power off",
        icon: VectorIcon::Power,
        keywords: "session power menu logout",
    },
    SystemCmdSpec {
        cmd: LauncherCommand::Lock,
        name: "Lock Screen",
        desc: "Lock the current session",
        icon: VectorIcon::Lock,
        keywords: "lock screen session",
    },
    SystemCmdSpec {
        cmd: LauncherCommand::Suspend,
        name: "Suspend / Sleep",
        desc: "Put the computer to sleep",
        icon: VectorIcon::Moon,
        keywords: "sleep suspend hibernate",
    },
    SystemCmdSpec {
        cmd: LauncherCommand::Reboot,
        name: "Reboot",
        desc: "Restart the computer",
        icon: VectorIcon::Refresh,
        keywords: "reboot restart system",
    },
    SystemCmdSpec {
        cmd: LauncherCommand::PowerOff,
        name: "Power Off",
        desc: "Shut down the computer",
        icon: VectorIcon::Power,
        keywords: "shutdown poweroff turn off",
    },
];

#[derive(Clone, Copy, PartialEq, Eq)]
enum QueryMode {
    Search,
    Bang,
    Calc,
    Run,
    Web,
}

fn highlight_pango(text: &str, indices: &[usize], hex_color: &str) -> String {
    if indices.is_empty() {
        return glib::markup_escape_text(text).to_string();
    }
    let set: HashSet<usize> = indices.iter().copied().collect();
    let mut out = String::with_capacity(text.len() + indices.len() * 32);
    for (i, ch) in text.chars().enumerate() {
        let mut buf = [0u8; 4];
        let esc = glib::markup_escape_text(ch.encode_utf8(&mut buf));
        if set.contains(&i) {
            out.push_str(&format!("<b><span foreground='{hex_color}'>{esc}</span></b>"));
        } else {
            out.push_str(&esc);
        }
    }
    out
}

fn make_app_icon_widget(
    app: &DesktopApp,
    catalog: &AppCatalog,
    theme: Option<&gtk4::IconTheme>,
    size: i32,
    rt: &tokio::runtime::Handle,
) -> gtk4::Widget {
    let resolved = catalog
        .icon_for_app_id(&app.id)
        .or_else(|| {
            if !app.icon.is_empty() {
                Some(app.icon.clone())
            } else {
                None
            }
        });
    if let Some(ic) = resolved {
        if ic.starts_with('/') && std::path::Path::new(&ic).exists() {
            let cap = (size * 2).clamp(32, 96);
            let img = gtk4::Image::new();
            img.set_pixel_size(size);
            img.set_halign(gtk4::Align::Center);
            img.set_valign(gtk4::Align::Center);
            thumb_cache::populate_image_async(&img, ic, cap, cap, rt);
            return img.upcast();
        }
        if theme.is_some_and(|th| th.has_icon(&ic)) {
            let img = gtk4::Image::from_icon_name(&ic);
            img.set_pixel_size(size);
            img.set_halign(gtk4::Align::Center);
            img.set_valign(gtk4::Align::Center);
            return img.upcast();
        }
    }
    // Crisp monogram fallback
    let initial = app
        .name
        .chars()
        .next()
        .unwrap_or('?')
        .to_uppercase()
        .to_string();
    let lbl = gtk4::Label::builder()
        .label(&initial)
        .css_classes(["launcher-monogram"])
        .halign(gtk4::Align::Center)
        .valign(gtk4::Align::Center)
        .build();
    lbl.set_size_request(size, size);
    lbl.upcast()
}

/// Adaptive Expressive Hub + Spotlight/Raycast Hybrid App Launcher (`680 × 540`).
pub struct LauncherView {
    pub root: gtk4::Box,
    pub entry: gtk4::Entry,
    mode_icon: gtk4::DrawingArea,
    mode_icon_st: Rc<RefCell<VectorIcon>>,
    mode_badge: gtk4::Label,
    clear_btn: gtk4::Button,
    view_toggle_btn: gtk4::Button,
    view_toggle_ic: gtk4::DrawingArea,
    view_toggle_st: Rc<RefCell<VectorIcon>>,
    cat_scroll: gtk4::ScrolledWindow,
    cat_row: gtk4::Box,
    content_stack: gtk4::Stack,
    grid_scroll: gtk4::ScrolledWindow,
    browse_grid: gtk4::FlowBox,
    list_scroll: gtk4::ScrolledWindow,
    browse_list: gtk4::Box,
    search_scroll: gtk4::ScrolledWindow,
    search_list: gtk4::Box,
    footer_lbl: gtk4::Label,

    catalog: Rc<AppCatalog>,
    bangs: Arc<BangCatalog>,
    cfg: Rc<RefCell<ShellConfig>>,
    notif_handle: Arc<NotificationHandle>,
    ctx_menu: Rc<ContextMenuWindow>,
    rt: tokio::runtime::Handle,

    primary_hex: RefCell<String>,
    active_category: RefCell<String>,
    list_view_mode: Cell<bool>,
    selected_idx: Cell<usize>,
    last_hover_pt: Cell<(f64, f64)>,
    browse_loaded: Cell<usize>,
    browse_apps: RefCell<Vec<DesktopApp>>,
    browse_widgets: RefCell<Vec<gtk4::Button>>,
    search_rows: RefCell<Vec<SearchRow>>,
    search_widgets: RefCell<Vec<gtk4::Button>>,
    on_close: Rc<Box<dyn Fn()>>,
    on_command: Rc<Box<dyn Fn(LauncherCommand)>>,
    on_pins_changed: Rc<Box<dyn Fn()>>,
}

impl LauncherView {
    #[allow(clippy::too_many_arguments)]
    pub fn new(
        palette: &Palette,
        catalog: Rc<AppCatalog>,
        bangs: Arc<BangCatalog>,
        cfg: Rc<RefCell<ShellConfig>>,
        notif_handle: Arc<NotificationHandle>,
        ctx_menu: Rc<ContextMenuWindow>,
        rt: tokio::runtime::Handle,
        on_close: impl Fn() + 'static,
        on_command: impl Fn(LauncherCommand) + 'static,
        on_pins_changed: impl Fn() + 'static,
    ) -> Rc<Self> {
        let root = gtk4::Box::builder()
            .orientation(gtk4::Orientation::Vertical)
            .spacing(12)
            .margin_top(18)
            .margin_bottom(14)
            .margin_start(18)
            .margin_end(18)
            .hexpand(true)
            .vexpand(true)
            .build();

        // 1. Pill Search Bar (46px tall)
        let search_bar = gtk4::Box::builder()
            .orientation(gtk4::Orientation::Horizontal)
            .spacing(10)
            .css_classes(["launcher-search-bar"])
            .valign(gtk4::Align::Center)
            .build();
        search_bar.set_size_request(-1, 46);

        let (mode_icon, mode_icon_st) = make_vec_icon(VectorIcon::Search, 20, 16.0);
        mode_icon.add_css_class("launcher-mode-icon");

        let entry = gtk4::Entry::builder()
            .placeholder_text("Search apps, !bang, = math, > run, ? web…")
            .css_classes(["launcher-entry"])
            .hexpand(true)
            .has_frame(false)
            .build();

        let mode_badge = gtk4::Label::builder()
            .label("")
            .css_classes(["launcher-mode-badge"])
            .valign(gtk4::Align::Center)
            .visible(false)
            .build();

        let (clr_ic, _) = make_vec_icon(VectorIcon::Close, 14, 11.0);
        let clear_btn = gtk4::Button::builder()
            .css_classes(["launcher-bar-btn"])
            .child(&clr_ic)
            .focusable(false)
            .focus_on_click(false)
            .valign(gtk4::Align::Center)
            .visible(false)
            .build();
        clear_btn.set_size_request(26, 26);
        clear_btn.set_cursor_from_name(Some("pointer"));

        let (view_toggle_ic, view_toggle_st) = make_vec_icon(VectorIcon::List, 16, 14.0);
        let view_toggle_btn = gtk4::Button::builder()
            .css_classes(["launcher-bar-btn"])
            .child(&view_toggle_ic)
            .focusable(false)
            .focus_on_click(false)
            .valign(gtk4::Align::Center)
            .build();
        view_toggle_btn.set_size_request(30, 30);
        view_toggle_btn.set_cursor_from_name(Some("pointer"));

        search_bar.append(&mode_icon);
        search_bar.append(&entry);
        search_bar.append(&mode_badge);
        search_bar.append(&clear_btn);
        search_bar.append(&view_toggle_btn);
        root.append(&search_bar);

        // 2. Category filter strip (hidden in search mode)
        let cat_row = gtk4::Box::builder()
            .orientation(gtk4::Orientation::Horizontal)
            .spacing(6)
            .valign(gtk4::Align::Center)
            .build();
        let cat_scroll = gtk4::ScrolledWindow::builder()
            .hscrollbar_policy(gtk4::PolicyType::External)
            .vscrollbar_policy(gtk4::PolicyType::Never)
            .min_content_height(30)
            .max_content_height(30)
            .focusable(false)
            .child(&cat_row)
            .build();
        root.append(&cat_scroll);

        // 3. Content stack: browse_grid | browse_list | search_results
        let browse_grid = gtk4::FlowBox::builder()
            .homogeneous(true)
            .min_children_per_line(6)
            .max_children_per_line(6)
            .row_spacing(0)
            .column_spacing(0)
            .selection_mode(gtk4::SelectionMode::None)
            .focusable(false)
            .valign(gtk4::Align::Start)
            .build();
        let grid_scroll = gtk4::ScrolledWindow::builder()
            .hscrollbar_policy(gtk4::PolicyType::Never)
            .vscrollbar_policy(gtk4::PolicyType::Automatic)
            .vexpand(true)
            .focusable(false)
            .child(&browse_grid)
            .build();

        let browse_list = gtk4::Box::builder()
            .orientation(gtk4::Orientation::Vertical)
            .spacing(4)
            .valign(gtk4::Align::Start)
            .build();
        let list_scroll = gtk4::ScrolledWindow::builder()
            .hscrollbar_policy(gtk4::PolicyType::Never)
            .vscrollbar_policy(gtk4::PolicyType::Automatic)
            .vexpand(true)
            .focusable(false)
            .child(&browse_list)
            .build();

        let search_list = gtk4::Box::builder()
            .orientation(gtk4::Orientation::Vertical)
            .spacing(4)
            .valign(gtk4::Align::Start)
            .build();
        let search_scroll = gtk4::ScrolledWindow::builder()
            .hscrollbar_policy(gtk4::PolicyType::Never)
            .vscrollbar_policy(gtk4::PolicyType::Automatic)
            .vexpand(true)
            .focusable(false)
            .child(&search_list)
            .build();

        let content_stack = gtk4::Stack::builder()
            .transition_type(gtk4::StackTransitionType::Crossfade)
            .transition_duration(130)
            .vexpand(true)
            .hexpand(true)
            .build();
        content_stack.add_named(&grid_scroll, Some("grid"));
        content_stack.add_named(&list_scroll, Some("list"));
        content_stack.add_named(&search_scroll, Some("search"));
        root.append(&content_stack);

        // 4. Rounded v1 footer bar (`LauncherFooter.qml`) with hint text + 4 quick action buttons
        let footer_bar = gtk4::Box::builder()
            .orientation(gtk4::Orientation::Horizontal)
            .spacing(12)
            .css_classes(["launcher-footer-bar"])
            .valign(gtk4::Align::Center)
            .build();
        footer_bar.set_size_request(-1, 32);

        let footer_lbl = gtk4::Label::builder()
            .label("↵ Launch   ·   Tab List   ·   Right-click Menu")
            .css_classes(["launcher-footer"])
            .halign(gtk4::Align::Start)
            .hexpand(true)
            .ellipsize(gtk4::pango::EllipsizeMode::End)
            .build();
        footer_bar.append(&footer_lbl);

        let quick_row = gtk4::Box::builder()
            .orientation(gtk4::Orientation::Horizontal)
            .spacing(4)
            .valign(gtk4::Align::Center)
            .build();
        let on_command_rc: Rc<Box<dyn Fn(LauncherCommand)>> = Rc::new(Box::new(on_command));
        for (icon, tip, cmd) in [
            (VectorIcon::Wallpaper, "Wallpapers", LauncherCommand::OpenWallpapers),
            (VectorIcon::Settings, "Quick Settings", LauncherCommand::OpenQuickSettings),
            (VectorIcon::Lock, "Lock Screen", LauncherCommand::Lock),
            (VectorIcon::Power, "Power & Session", LauncherCommand::OpenSession),
        ] {
            let (ic_w, _) = make_vec_icon(icon, 16, 13.5);
            let qbtn = gtk4::Button::builder()
                .css_classes(["launcher-footer-btn"])
                .child(&ic_w)
                .tooltip_text(tip)
                .focusable(false)
                .focus_on_click(false)
                .valign(gtk4::Align::Center)
                .build();
            qbtn.set_size_request(24, 24);
            qbtn.set_cursor_from_name(Some("pointer"));
            let cb = Rc::clone(&on_command_rc);
            qbtn.connect_clicked(move |_| cb(cmd));
            quick_row.append(&qbtn);
        }
        footer_bar.append(&quick_row);
        root.append(&footer_bar);

        let view = Rc::new(Self {
            root,
            entry,
            mode_icon,
            mode_icon_st,
            mode_badge,
            clear_btn,
            view_toggle_btn,
            view_toggle_ic,
            view_toggle_st,
            cat_scroll,
            cat_row,
            content_stack,
            grid_scroll,
            browse_grid,
            list_scroll,
            browse_list,
            search_scroll,
            search_list,
            footer_lbl,
            catalog,
            bangs,
            cfg,
            notif_handle,
            ctx_menu,
            rt,
            primary_hex: RefCell::new(palette.primary.clone()),
            active_category: RefCell::new("All".to_string()),
            list_view_mode: Cell::new(false),
            selected_idx: Cell::new(0),
            last_hover_pt: Cell::new((-1.0, -1.0)),
            browse_loaded: Cell::new(0),
            browse_apps: RefCell::new(Vec::new()),
            browse_widgets: RefCell::new(Vec::new()),
            search_rows: RefCell::new(Vec::new()),
            search_widgets: RefCell::new(Vec::new()),
            on_close: Rc::new(Box::new(on_close)),
            on_command: on_command_rc,
            on_pins_changed: Rc::new(Box::new(on_pins_changed)),
        });

        // Wire search text changes
        {
            let weak = Rc::downgrade(&view);
            view.entry.connect_changed(move |_| {
                if let Some(v) = weak.upgrade() {
                    v.selected_idx.set(0);
                    v.sync_all();
                }
            });
        }
        {
            let weak = Rc::downgrade(&view);
            view.entry.connect_activate(move |_| {
                if let Some(v) = weak.upgrade() {
                    v.activate_selected();
                }
            });
        }
        {
            let ent = view.entry.clone();
            view.clear_btn.connect_clicked(move |_| {
                ent.set_text("");
                ent.grab_focus();
            });
        }
        {
            let weak = Rc::downgrade(&view);
            view.view_toggle_btn.connect_clicked(move |_| {
                if let Some(v) = weak.upgrade() {
                    v.toggle_browse_mode();
                }
            });
        }

        // Capture arrow / Tab / Escape keys on the search entry
        {
            let key_ctrl = gtk4::EventControllerKey::new();
            let weak = Rc::downgrade(&view);
            key_ctrl.connect_key_pressed(move |_, key, _, _| {
                let Some(v) = weak.upgrade() else {
                    return glib::Propagation::Proceed;
                };
                match key {
                    gdk::Key::Escape => {
                        if !v.entry.text().is_empty() {
                            v.entry.set_text("");
                            return glib::Propagation::Stop;
                        }
                        (v.on_close)();
                        glib::Propagation::Stop
                    }
                    gdk::Key::Tab => {
                        if v.entry.text().trim().is_empty() {
                            v.toggle_browse_mode();
                            return glib::Propagation::Stop;
                        }
                        glib::Propagation::Proceed
                    }
                    gdk::Key::Down => {
                        v.move_selection(if v.is_grid_active() { 6 } else { 1 });
                        glib::Propagation::Stop
                    }
                    gdk::Key::Up => {
                        v.move_selection(if v.is_grid_active() { -6 } else { -1 });
                        glib::Propagation::Stop
                    }
                    gdk::Key::Right if v.is_grid_active() => {
                        v.move_selection(1);
                        glib::Propagation::Stop
                    }
                    gdk::Key::Left if v.is_grid_active() => {
                        v.move_selection(-1);
                        glib::Propagation::Stop
                    }
                    _ => glib::Propagation::Proceed,
                }
            });
            view.entry.add_controller(key_ctrl);
        }

        // Progressive lazy-loading on scroll so opening Launcher only builds ~30 visible apps!
        for scroll in [&view.grid_scroll, &view.list_scroll] {
            let weak = Rc::downgrade(&view);
            scroll.vadjustment().connect_value_changed(move |adj| {
                if adj.page_size() > 20.0 && adj.upper() > adj.page_size() {
                    let remaining = adj.upper() - (adj.value() + adj.page_size());
                    if remaining < 160.0
                        && let Some(v) = weak.upgrade()
                    {
                        v.append_next_browse_batch(24);
                    }
                }
            });
        }

        // Stay completely empty until opened so startup allocates 0 launcher widgets/icons!
        view
    }

    pub fn on_close(&self) {
        while let Some(ch) = self.browse_grid.first_child() {
            self.browse_grid.remove(&ch);
        }
        while let Some(ch) = self.browse_list.first_child() {
            self.browse_list.remove(&ch);
        }
        while let Some(ch) = self.search_list.first_child() {
            self.search_list.remove(&ch);
        }
        while let Some(ch) = self.cat_row.first_child() {
            self.cat_row.remove(&ch);
        }
        self.browse_loaded.set(0);
        self.browse_widgets.borrow_mut().clear();
        self.search_widgets.borrow_mut().clear();
        self.browse_apps.borrow_mut().clear();
        self.search_rows.borrow_mut().clear();
        thumb_cache::trim_heap();
    }

    pub fn update_palette(&self, palette: &Palette) {
        *self.primary_hex.borrow_mut() = palette.primary.clone();
        self.mode_icon.queue_draw();
        self.view_toggle_ic.queue_draw();
    }

    pub fn reset_on_open(self: &Rc<Self>) {
        *self.active_category.borrow_mut() = "All".to_string();
        self.selected_idx.set(0);
        self.last_hover_pt.set((-1.0, -1.0));
        if !self.entry.text().is_empty() {
            self.entry.set_text("");
        } else {
            self.sync_all();
        }
        self.grid_scroll.vadjustment().set_value(0.0);
        self.list_scroll.vadjustment().set_value(0.0);
        self.search_scroll.vadjustment().set_value(0.0);
        self.entry.grab_focus();
    }

    fn is_search_mode(&self) -> bool {
        !self.entry.text().trim().is_empty()
    }

    fn is_grid_active(&self) -> bool {
        !self.is_search_mode() && !self.list_view_mode.get()
    }

    fn detect_query_mode(&self, trimmed: &str) -> QueryMode {
        if trimmed.starts_with('!') || self.bangs.parse(trimmed).is_some() {
            QueryMode::Bang
        } else if trimmed.starts_with('=') {
            QueryMode::Calc
        } else if trimmed.starts_with('>') {
            QueryMode::Run
        } else if trimmed.starts_with('?') {
            QueryMode::Web
        } else if bangs::eval_math(trimmed).is_some() {
            QueryMode::Calc
        } else {
            QueryMode::Search
        }
    }

    fn toggle_browse_mode(self: &Rc<Self>) {
        let next = !self.list_view_mode.get();
        self.list_view_mode.set(next);
        *self.view_toggle_st.borrow_mut() = if next {
            VectorIcon::Grid
        } else {
            VectorIcon::List
        };
        self.view_toggle_ic.queue_draw();
        self.sync_browse();
    }

    fn sync_all(self: &Rc<Self>) {
        let raw = self.entry.text().to_string();
        let trimmed = raw.trim();
        let search = !trimmed.is_empty();
        let mode = if search {
            self.detect_query_mode(trimmed)
        } else {
            QueryMode::Search
        };

        // Update search bar mode icon & badge
        *self.mode_icon_st.borrow_mut() = match mode {
            QueryMode::Bang => VectorIcon::Bolt,
            QueryMode::Calc => VectorIcon::Calculator,
            QueryMode::Run => VectorIcon::Terminal,
            QueryMode::Web => VectorIcon::Globe,
            QueryMode::Search => VectorIcon::Search,
        };
        self.mode_icon.queue_draw();

        let badge_txt = match mode {
            QueryMode::Bang => Some("BANG"),
            QueryMode::Calc => Some("CALC"),
            QueryMode::Run => Some("RUN"),
            QueryMode::Web => Some("WEB"),
            QueryMode::Search => None,
        };
        if let Some(b) = badge_txt {
            self.mode_badge.set_label(b);
            self.mode_badge.set_visible(true);
        } else {
            self.mode_badge.set_visible(false);
        }

        self.clear_btn.set_visible(!raw.is_empty());
        self.view_toggle_btn.set_visible(!search);
        self.cat_scroll.set_visible(!search);

        if search {
            self.content_stack.set_visible_child_name("search");
            self.sync_search(trimmed);
        } else {
            self.sync_browse();
        }
    }

    fn sync_browse(self: &Rc<Self>) {
        let active_cat = self.active_category.borrow().clone();
        let (pinned_set, launch_counts, sort_by_usage) = {
            let c = self.cfg.borrow();
            let pins: HashSet<String> = c
                .dock
                .pinned_apps
                .iter()
                .map(|s| s.to_lowercase())
                .collect();
            (
                pins,
                c.launcher.launch_counts.clone(),
                c.launcher.sort_by_usage,
            )
        };

        let mut cat_counts: std::collections::HashMap<&'static str, usize> =
            std::collections::HashMap::new();
        let mut has_frequent = false;
        let mut filtered: Vec<DesktopApp> = Vec::new();

        for app in &self.catalog.apps {
            if app.no_display {
                continue;
            }
            let cat = bangs::category_for_categories(&app.categories);
            *cat_counts.entry(cat).or_insert(0) += 1;
            let count = launch_counts.get(&app.id).copied().unwrap_or(0);
            if count > 0 {
                has_frequent = true;
            }
            let is_pinned = pinned_set.contains(&app.id.to_lowercase());
            let keep = match active_cat.as_str() {
                "All" => true,
                "Pinned" => is_pinned,
                "Frequent" => count > 0,
                other => cat == other,
            };
            if keep {
                filtered.push(app.clone());
            }
        }

        filtered.sort_by(|a, b| {
            if sort_by_usage {
                let ca = launch_counts.get(&a.id).copied().unwrap_or(0);
                let cb = launch_counts.get(&b.id).copied().unwrap_or(0);
                if ca != cb {
                    return cb.cmp(&ca);
                }
            }
            a.name.to_lowercase().cmp(&b.name.to_lowercase())
        });

        // Rebuild category chips
        while let Some(ch) = self.cat_row.first_child() {
            self.cat_row.remove(&ch);
        }
        let mut cats = vec!["All", "Pinned"];
        if has_frequent {
            cats.push("Frequent");
        }
        for c in [
            "Internet", "Dev", "Media", "System", "Office", "Graphics", "Games", "Other",
        ] {
            if cat_counts.get(c).copied().unwrap_or(0) > 0 {
                cats.push(c);
            }
        }
        for c in cats {
            let btn = gtk4::Button::builder()
                .label(c)
                .focusable(false)
                .focus_on_click(false)
                .css_classes(if active_cat == c {
                    vec!["launcher-cat-chip", "active"]
                } else {
                    vec!["launcher-cat-chip"]
                })
                .build();
            btn.set_cursor_from_name(Some("pointer"));
            let weak = Rc::downgrade(self);
            let cat_str = c.to_string();
            btn.connect_clicked(move |_| {
                if let Some(v) = weak.upgrade() {
                    *v.active_category.borrow_mut() = cat_str.clone();
                    v.selected_idx.set(0);
                    v.last_hover_pt.set((-1.0, -1.0));
                    v.grid_scroll.vadjustment().set_value(0.0);
                    v.list_scroll.vadjustment().set_value(0.0);
                    v.sync_browse();
                    v.entry.grab_focus();
                }
            });
            self.cat_row.append(&btn);
        }

        // Populate Grid or List
        while let Some(ch) = self.browse_grid.first_child() {
            self.browse_grid.remove(&ch);
        }
        while let Some(ch) = self.browse_list.first_child() {
            self.browse_list.remove(&ch);
        }

        let list_mode = self.list_view_mode.get();
        self.content_stack
            .set_visible_child_name(if list_mode { "list" } else { "grid" });

        let total = filtered.len();
        let sel = self.selected_idx.get().min(total.saturating_sub(1));
        self.selected_idx.set(sel);
        self.browse_loaded.set(0);
        self.browse_widgets.borrow_mut().clear();
        *self.browse_apps.borrow_mut() = filtered;

        // Render only the initial viewport slice (30 grid / 14 list) so open is instant & light!
        let initial_batch = if list_mode { 14 } else { 30 };
        self.append_next_browse_batch(initial_batch);

        self.footer_lbl.set_label(if list_mode {
            "↵ Launch   ·   Tab Grid   ·   Right-click Menu"
        } else {
            "↵ Launch   ·   Tab List   ·   Right-click Menu"
        });
    }

    fn append_next_browse_batch(self: &Rc<Self>, batch_size: usize) {
        if self.is_search_mode() {
            return;
        }
        let start = self.browse_loaded.get();
        let apps_slice: Vec<DesktopApp> = {
            let apps = self.browse_apps.borrow();
            if start >= apps.len() {
                return;
            }
            let end = (start + batch_size).min(apps.len());
            apps[start..end].to_vec()
        };
        if apps_slice.is_empty() {
            return;
        }

        let theme = gdk::Display::default().map(|d| gtk4::IconTheme::for_display(&d));
        let list_mode = self.list_view_mode.get();
        let sel = self.selected_idx.get();
        let mut widgets = self.browse_widgets.borrow_mut();

        for (offset, app) in apps_slice.iter().enumerate() {
            let idx = start + offset;
            let btn = if list_mode {
                self.build_browse_list_item(app, theme.as_ref(), idx, idx == sel)
            } else {
                self.build_browse_grid_item(app, theme.as_ref(), idx, idx == sel)
            };
            if list_mode {
                self.browse_list.append(&btn);
            } else {
                let child = gtk4::FlowBoxChild::new();
                child.set_focusable(false);
                child.set_child(Some(&btn));
                self.browse_grid.insert(&child, -1);
            }
            widgets.push(btn);
        }
        self.browse_loaded.set(start + apps_slice.len());
    }

    fn build_browse_grid_item(
        self: &Rc<Self>,
        app: &DesktopApp,
        theme: Option<&gtk4::IconTheme>,
        idx: usize,
        selected: bool,
    ) -> gtk4::Button {
        let col = gtk4::Box::builder()
            .orientation(gtk4::Orientation::Vertical)
            .spacing(6)
            .halign(gtk4::Align::Center)
            .valign(gtk4::Align::Center)
            .build();
        let ic = make_app_icon_widget(app, &self.catalog, theme, 42, &self.rt);
        let lbl = gtk4::Label::builder()
            .label(&app.name)
            .css_classes(["launcher-grid-label"])
            .ellipsize(gtk4::pango::EllipsizeMode::End)
            .max_width_chars(11)
            .build();
        col.append(&ic);
        col.append(&lbl);

        let btn = gtk4::Button::builder()
            .css_classes(if selected {
                vec!["launcher-grid-item", "selected"]
            } else {
                vec!["launcher-grid-item"]
            })
            .focusable(false)
            .focus_on_click(false)
            .child(&col)
            .build();
        btn.set_size_request(96, 84);
        btn.set_cursor_from_name(Some("pointer"));
        self.wire_app_interactions(&btn, app, idx);
        btn
    }

    fn build_browse_list_item(
        self: &Rc<Self>,
        app: &DesktopApp,
        theme: Option<&gtk4::IconTheme>,
        idx: usize,
        selected: bool,
    ) -> gtk4::Button {
        let row = gtk4::Box::builder()
            .orientation(gtk4::Orientation::Horizontal)
            .spacing(12)
            .valign(gtk4::Align::Center)
            .build();
        let ic = make_app_icon_widget(app, &self.catalog, theme, 30, &self.rt);
        let col = gtk4::Box::builder()
            .orientation(gtk4::Orientation::Vertical)
            .spacing(1)
            .hexpand(true)
            .build();
        let name = gtk4::Label::builder()
            .label(&app.name)
            .css_classes(["launcher-row-title"])
            .halign(gtk4::Align::Start)
            .ellipsize(gtk4::pango::EllipsizeMode::End)
            .build();
        let sub_text = if !app.comment.is_empty() {
            &app.comment
        } else if !app.generic_name.is_empty() {
            &app.generic_name
        } else {
            &app.id
        };
        let sub = gtk4::Label::builder()
            .label(sub_text)
            .css_classes(["launcher-row-sub"])
            .halign(gtk4::Align::Start)
            .ellipsize(gtk4::pango::EllipsizeMode::End)
            .build();
        col.append(&name);
        col.append(&sub);

        let cat_badge = gtk4::Label::builder()
            .label(bangs::category_for_categories(&app.categories))
            .css_classes(["launcher-row-badge"])
            .valign(gtk4::Align::Center)
            .build();

        row.append(&ic);
        row.append(&col);
        row.append(&cat_badge);

        let btn = gtk4::Button::builder()
            .css_classes(if selected {
                vec!["launcher-row", "selected"]
            } else {
                vec!["launcher-row"]
            })
            .focusable(false)
            .focus_on_click(false)
            .child(&row)
            .hexpand(true)
            .build();
        btn.set_size_request(-1, 48);
        btn.set_cursor_from_name(Some("pointer"));
        self.wire_app_interactions(&btn, app, idx);
        btn
    }

    /// Wire left-click launch, hover-follows-selection, right-click pin context menu, and native Wayland drag-to-dock!
    fn wire_app_interactions(self: &Rc<Self>, btn: &gtk4::Button, app: &DesktopApp, idx: usize) {
        // Hover moves the single active selection highlight (matching v1 LauncherBrowseGrid/List)
        {
            let weak = Rc::downgrade(self);
            let btn_c = btn.clone();
            let motion = gtk4::EventControllerMotion::new();
            motion.connect_motion(move |_, x, y| {
                let Some(v) = weak.upgrade() else { return };
                let (gx, gy) = if let Some(root_w) = btn_c.root().map(|r| r.upcast::<gtk4::Widget>())
                    && let Some(pt) = btn_c.compute_point(
                        &root_w,
                        &gtk4::graphene::Point::new(x as f32, y as f32),
                    )
                {
                    (pt.x() as f64, pt.y() as f64)
                } else {
                    (x, y)
                };
                let (lx, ly) = v.last_hover_pt.get();
                if lx < 0.0 {
                    v.last_hover_pt.set((gx, gy));
                    return;
                }
                if (gx - lx).abs() > 1.5 || (gy - ly).abs() > 1.5 {
                    v.last_hover_pt.set((gx, gy));
                    v.select_index(idx, false);
                }
            });
            btn.add_controller(motion);
        }
        // Left-click -> Launch app
        {
            let weak = Rc::downgrade(self);
            let app_c = app.clone();
            btn.connect_clicked(move |_| {
                if let Some(v) = weak.upgrade() {
                    v.launch_app(&app_c);
                }
            });
        }

        // Right-click -> Shared Morphing ContextMenu (Launch / Pin to Dock)
        {
            let weak = Rc::downgrade(self);
            let app_c = app.clone();
            let btn_c = btn.clone();
            let rclick = gtk4::GestureClick::builder().button(3).build();
            rclick.connect_released(move |_, _, x, y| {
                let Some(v) = weak.upgrade() else { return };
                let is_pinned = v
                    .cfg
                    .borrow()
                    .dock
                    .pinned_apps
                    .iter()
                    .any(|p| p.eq_ignore_ascii_case(&app_c.id));

                let items = vec![
                    ContextMenuItem::Action {
                        label: "Launch".to_string(),
                        icon: MenuIcon::Glyph("󰐊".to_string()),
                        enabled: true,
                        checked: false,
                        trailing_check: false,
                        tone: MenuItemTone::Normal,
                        submenu: Vec::new(),
                        on_activate: Some(Rc::new({
                            let w = Rc::downgrade(&v);
                            let a = app_c.clone();
                            move || {
                                if let Some(v) = w.upgrade() {
                                    v.launch_app(&a);
                                }
                            }
                        })),
                    },
                    ContextMenuItem::Action {
                        label: if is_pinned {
                            "Unpin from Dock".to_string()
                        } else {
                            "Pin to Dock".to_string()
                        },
                        icon: MenuIcon::Glyph(if is_pinned { "󰐄" } else { "󰐃" }.to_string()),
                        enabled: true,
                        checked: false,
                        trailing_check: false,
                        tone: MenuItemTone::Normal,
                        submenu: Vec::new(),
                        on_activate: Some(Rc::new({
                            let w = Rc::downgrade(&v);
                            let id = app_c.id.clone();
                            move || {
                                if let Some(v) = w.upgrade() {
                                    v.toggle_pin(&id);
                                }
                            }
                        })),
                    },
                ];

                // Compute anchor relative to window
                let (ax, ay) = if let Some(root_w) = btn_c.root().map(|r| r.upcast::<gtk4::Widget>())
                    && let Some(pt) = btn_c.compute_point(
                        &root_w,
                        &gtk4::graphene::Point::new(x as f32, y as f32),
                    )
                {
                    (pt.x() as f64, pt.y() as f64)
                } else {
                    (960.0, 540.0)
                };

                v.ctx_menu.open(ContextMenuSpec {
                    source_key: Some(format!("launcher:{}", app_c.id)),
                    width: 204.0,
                    row_height: 34,
                    anchor: ContextMenuAnchor::AtCursor { x: ax, y: ay },
                    items,
                });
            });
            btn.add_controller(rclick);
        }

        // Native Wayland DragSource (`application/x-expressive-app` for pinning onto BottomDock)
        {
            let drag = gtk4::DragSource::new();
            drag.set_actions(gdk::DragAction::COPY | gdk::DragAction::LINK);
            let app_id = app.id.clone();
            drag.connect_prepare(move |_, _, _| {
                let payload = format!("expressive-app:{app_id}");
                let bytes = glib::Bytes::from_owned(payload.into_bytes());
                Some(gdk::ContentProvider::for_bytes("text/plain", &bytes))
            });
            btn.add_controller(drag);
        }
    }

    fn toggle_pin(self: &Rc<Self>, app_id: &str) {
        {
            let mut c = self.cfg.borrow_mut();
            if let Some(pos) = c
                .dock
                .pinned_apps
                .iter()
                .position(|p| p.eq_ignore_ascii_case(app_id))
            {
                c.dock.pinned_apps.remove(pos);
            } else {
                c.dock.pinned_apps.push(app_id.to_string());
            }
            let _ = c.save();
        }
        (self.on_pins_changed)();
        if !self.is_search_mode() {
            self.sync_browse();
        }
    }

    fn sync_search(self: &Rc<Self>, raw: &str) {
        let mut rows: Vec<SearchRow> = Vec::new();
        let hl = self.primary_hex.borrow().clone();

        // 0. Helium-style !bangs
        if raw == "!" {
            for s in self.bangs.suggest("", 12) {
                rows.push(SearchRow {
                    kind: ResultKind::BangFill(format!("!{} ", s.trigger)),
                    title_markup: format!(
                        "<b>!{}</b>  —  {}",
                        glib::markup_escape_text(&s.trigger),
                        glib::markup_escape_text(&s.name)
                    ),
                    subtitle: format!("Press Enter to search {}", s.name),
                    badge: "BANG".into(),
                    icon_name: None,
                    vec_icon: Some(VectorIcon::Bolt),
                });
            }
            self.render_search_rows(rows);
            return;
        }
        if let Some(parsed) = self.bangs.parse(raw) {
            if let Some(entry) = parsed.entry.as_ref() {
                let url = BangCatalog::resolve_url(entry, &parsed.query);
                let title_markup = if parsed.query.is_empty() {
                    format!("Open <b>{}</b>", glib::markup_escape_text(&entry.name))
                } else {
                    format!(
                        "Search <b>{}</b> for <b>{}</b>",
                        glib::markup_escape_text(&entry.name),
                        glib::markup_escape_text(&parsed.query)
                    )
                };
                rows.push(SearchRow {
                    kind: ResultKind::BangOpen(url.clone()),
                    title_markup,
                    subtitle: url,
                    badge: format!("!{}", parsed.trigger.to_uppercase()),
                    icon_name: None,
                    vec_icon: Some(VectorIcon::Bolt),
                });
            }
            if parsed.at_start && parsed.query.is_empty() {
                for s in self.bangs.suggest(&parsed.trigger, 12) {
                    if parsed
                        .entry
                        .as_ref()
                        .is_some_and(|e| e.trigger == s.trigger)
                    {
                        continue;
                    }
                    rows.push(SearchRow {
                        kind: ResultKind::BangFill(format!("!{} ", s.trigger)),
                        title_markup: format!(
                            "<b>!{}</b>  —  {}",
                            glib::markup_escape_text(&s.trigger),
                            glib::markup_escape_text(&s.name)
                        ),
                        subtitle: format!("Press Enter to search {}", s.name),
                        badge: "BANG".into(),
                        icon_name: None,
                        vec_icon: Some(VectorIcon::Bolt),
                    });
                }
            }
            if !rows.is_empty() {
                self.render_search_rows(rows);
                return;
            }
        }

        // 1. Run shell command (`> cmd`)
        if let Some(cmd) = raw.strip_prefix('>') {
            let cmd = cmd.trim();
            if !cmd.is_empty() {
                let esc = glib::markup_escape_text(cmd);
                rows.push(SearchRow {
                    kind: ResultKind::RunBg(cmd.to_string()),
                    title_markup: format!("Run <b>{esc}</b>"),
                    subtitle: "Execute command in background shell".into(),
                    badge: "RUN".into(),
                    icon_name: None,
                    vec_icon: Some(VectorIcon::Terminal),
                });
                rows.push(SearchRow {
                    kind: ResultKind::RunTerm(cmd.to_string()),
                    title_markup: format!("Run in terminal: <b>{esc}</b>"),
                    subtitle: "Open in terminal window".into(),
                    badge: "TERM".into(),
                    icon_name: None,
                    vec_icon: Some(VectorIcon::Terminal),
                });
            }
            self.render_search_rows(rows);
            return;
        }

        // 2. Web search (`? query`)
        if let Some(term) = raw.strip_prefix('?') {
            let term = term.trim();
            if !term.is_empty() {
                rows.push(SearchRow {
                    kind: ResultKind::Web(term.to_string()),
                    title_markup: format!("Search web for <b>{}</b>", glib::markup_escape_text(term)),
                    subtitle: "Open in default browser".into(),
                    badge: "WEB".into(),
                    icon_name: None,
                    vec_icon: Some(VectorIcon::Globe),
                });
            }
            self.render_search_rows(rows);
            return;
        }

        // 3. Inline Math Calculator (`= expr` or auto-detected)
        let math_ans = bangs::eval_math(raw);
        if let Some(expr) = raw.strip_prefix('=') {
            let expr = expr.trim();
            let (title_markup, subtitle, ans) = if let Some(ans) = math_ans {
                (
                    format!("<b>{}</b>", glib::markup_escape_text(&ans)),
                    format!("{expr}  ·  Press Enter to copy result"),
                    ans,
                )
            } else {
                (
                    "<b>…</b>".to_string(),
                    if expr.is_empty() {
                        "Type a math expression (e.g. = 42 * 1.15)".to_string()
                    } else {
                        format!("{expr}  ·  Keep typing…")
                    },
                    String::new(),
                )
            };
            rows.push(SearchRow {
                kind: ResultKind::Calc(ans),
                title_markup,
                subtitle,
                badge: "CALC".into(),
                icon_name: None,
                vec_icon: Some(VectorIcon::Calculator),
            });
            self.render_search_rows(rows);
            return;
        }
        if let Some(ans) = math_ans {
            rows.push(SearchRow {
                kind: ResultKind::Calc(ans.clone()),
                title_markup: format!("<b>{}</b>", glib::markup_escape_text(&ans)),
                subtitle: format!("{raw}  ·  Press Enter to copy result"),
                badge: "CALC".into(),
                icon_name: None,
                vec_icon: Some(VectorIcon::Calculator),
            });
        }

        // 4. Built-in Shell Commands + Fuzzy Apps
        let mut scored: Vec<(f64, SearchRow)> = Vec::new();
        for spec in SYSTEM_COMMANDS {
            let m_name = bangs::fuzzy_score(spec.name, raw);
            let m_kw = bangs::fuzzy_score(spec.keywords, raw);
            let best = m_name.score.max(m_kw.score * 0.85);
            if best > 0.0 {
                scored.push((
                    best + 5.0,
                    SearchRow {
                        kind: ResultKind::Command(spec.cmd),
                        title_markup: if m_name.score > 0.0 {
                            highlight_pango(spec.name, &m_name.indices, &hl)
                        } else {
                            glib::markup_escape_text(spec.name).to_string()
                        },
                        subtitle: spec.desc.to_string(),
                        badge: "ACTION".into(),
                        icon_name: None,
                        vec_icon: Some(spec.icon.clone()),
                    },
                ));
            }
        }

        let (launch_counts, sort_by_usage) = {
            let c = self.cfg.borrow();
            (c.launcher.launch_counts.clone(), c.launcher.sort_by_usage)
        };

        for app in &self.catalog.apps {
            if app.no_display {
                continue;
            }
            let m_name = bangs::fuzzy_score(&app.name, raw);
            let m_gen = bangs::fuzzy_score(&app.generic_name, raw);
            let m_com = bangs::fuzzy_score(&app.comment, raw);
            let m_id = bangs::fuzzy_score(&app.id, raw);
            let best = m_name
                .score
                .max(m_gen.score * 0.80)
                .max(m_com.score * 0.65)
                .max(m_id.score * 0.75);
            if best <= 0.0 {
                continue;
            }
            let usage_boost = if sort_by_usage {
                (launch_counts.get(&app.id).copied().unwrap_or(0) as f64 * 2.0).min(20.0)
            } else {
                0.0
            };
            let sub = if !app.comment.is_empty() {
                app.comment.clone()
            } else if !app.generic_name.is_empty() {
                app.generic_name.clone()
            } else {
                app.id.clone()
            };
            scored.push((
                best + usage_boost,
                SearchRow {
                    kind: ResultKind::App(app.clone()),
                    title_markup: if m_name.score > 0.0 {
                        highlight_pango(&app.name, &m_name.indices, &hl)
                    } else {
                        glib::markup_escape_text(&app.name).to_string()
                    },
                    subtitle: sub,
                    badge: bangs::category_for_categories(&app.categories).to_uppercase(),
                    icon_name: self.catalog.icon_for_app_id(&app.id),
                    vec_icon: None,
                },
            ));
        }

        scored.sort_by(|a, b| b.0.partial_cmp(&a.0).unwrap_or(std::cmp::Ordering::Equal));
        for (_, row) in scored.into_iter().take(36) {
            rows.push(row);
        }

        // 5. Web search fallback at bottom
        rows.push(SearchRow {
            kind: ResultKind::Web(raw.to_string()),
            title_markup: format!("Search web for <b>{}</b>", glib::markup_escape_text(raw)),
            subtitle: "Open in default browser".into(),
            badge: "WEB".into(),
            icon_name: None,
            vec_icon: Some(VectorIcon::Globe),
        });

        self.render_search_rows(rows);
    }

    fn render_search_rows(self: &Rc<Self>, rows: Vec<SearchRow>) {
        while let Some(ch) = self.search_list.first_child() {
            self.search_list.remove(&ch);
        }
        let sel = self.selected_idx.get().min(rows.len().saturating_sub(1));
        self.selected_idx.set(sel);

        let theme = gdk::Display::default().map(|d| gtk4::IconTheme::for_display(&d));
        let mut widgets = Vec::with_capacity(rows.len());
        for (idx, item) in rows.iter().enumerate() {
            let hbox = gtk4::Box::builder()
                .orientation(gtk4::Orientation::Horizontal)
                .spacing(12)
                .valign(gtk4::Align::Center)
                .build();

            let icon_w: gtk4::Widget = match &item.kind {
                ResultKind::App(app) => {
                    make_app_icon_widget(app, &self.catalog, theme.as_ref(), 26, &self.rt)
                }
                _ => {
                    let badge = gtk4::Box::builder()
                        .css_classes(["launcher-vec-badge"])
                        .halign(gtk4::Align::Center)
                        .valign(gtk4::Align::Center)
                        .build();
                    badge.set_size_request(30, 30);
                    let ic = item.vec_icon.clone().unwrap_or(VectorIcon::Search);
                    let (da, _) = make_vec_icon(ic, 20, 16.0);
                    da.set_hexpand(true);
                    da.set_vexpand(true);
                    badge.append(&da);
                    badge.upcast()
                }
            };
            let _ = &item.icon_name;

            let mid = gtk4::Box::builder()
                .orientation(gtk4::Orientation::Vertical)
                .spacing(1)
                .hexpand(true)
                .build();
            let title = gtk4::Label::builder()
                .use_markup(true)
                .label(&item.title_markup)
                .css_classes(["launcher-row-title"])
                .halign(gtk4::Align::Start)
                .ellipsize(gtk4::pango::EllipsizeMode::End)
                .build();
            let sub = gtk4::Label::builder()
                .label(&item.subtitle)
                .css_classes(["launcher-row-sub"])
                .halign(gtk4::Align::Start)
                .ellipsize(gtk4::pango::EllipsizeMode::End)
                .build();
            mid.append(&title);
            mid.append(&sub);

            let badge_lbl = gtk4::Label::builder()
                .label(&item.badge)
                .css_classes(["launcher-row-badge"])
                .valign(gtk4::Align::Center)
                .build();

            hbox.append(&icon_w);
            hbox.append(&mid);
            hbox.append(&badge_lbl);

            let btn = gtk4::Button::builder()
                .css_classes(if idx == sel {
                    vec!["launcher-row", "selected"]
                } else {
                    vec!["launcher-row"]
                })
                .focusable(false)
                .focus_on_click(false)
                .child(&hbox)
                .hexpand(true)
                .build();
            btn.set_size_request(-1, 48);
            btn.set_cursor_from_name(Some("pointer"));

            let weak_m = Rc::downgrade(self);
            let btn_m = btn.clone();
            let motion = gtk4::EventControllerMotion::new();
            motion.connect_motion(move |_, x, y| {
                let Some(v) = weak_m.upgrade() else { return };
                let (gx, gy) = if let Some(root_w) = btn_m.root().map(|r| r.upcast::<gtk4::Widget>())
                    && let Some(pt) = btn_m.compute_point(
                        &root_w,
                        &gtk4::graphene::Point::new(x as f32, y as f32),
                    )
                {
                    (pt.x() as f64, pt.y() as f64)
                } else {
                    (x, y)
                };
                let (lx, ly) = v.last_hover_pt.get();
                if lx < 0.0 {
                    v.last_hover_pt.set((gx, gy));
                    return;
                }
                if (gx - lx).abs() > 1.5 || (gy - ly).abs() > 1.5 {
                    v.last_hover_pt.set((gx, gy));
                    v.select_index(idx, false);
                }
            });
            btn.add_controller(motion);

            let weak = Rc::downgrade(self);
            let row_kind = item.kind.clone();
            btn.connect_clicked(move |_| {
                if let Some(v) = weak.upgrade() {
                    v.execute_result(&row_kind);
                }
            });

            self.search_list.append(&btn);
            widgets.push(btn);
        }

        self.footer_lbl
            .set_label("↵ Run / Open   ·   ↑↓ Navigate   ·   Esc Clear");
        *self.search_rows.borrow_mut() = rows;
        *self.search_widgets.borrow_mut() = widgets;
    }

    fn select_index(&self, next: usize, scroll_into_view: bool) {
        let widgets = if self.is_search_mode() {
            self.search_widgets.borrow()
        } else {
            self.browse_widgets.borrow()
        };
        let len = widgets.len();
        if len == 0 || next >= len {
            return;
        }
        let cur = self.selected_idx.get().min(len - 1);
        if next == cur {
            return;
        }
        widgets[cur].remove_css_class("selected");
        widgets[next].add_css_class("selected");
        self.selected_idx.set(next);

        if scroll_into_view {
            let (scroll, container): (&gtk4::ScrolledWindow, gtk4::Widget) = if self.is_search_mode()
            {
                (&self.search_scroll, self.search_list.clone().upcast())
            } else if self.list_view_mode.get() {
                (&self.list_scroll, self.browse_list.clone().upcast())
            } else {
                (&self.grid_scroll, self.browse_grid.clone().upcast())
            };
            if let Some(bounds) = widgets[next].compute_bounds(&container) {
                let adj = scroll.vadjustment();
                let top = bounds.y() as f64;
                let bot = top + bounds.height() as f64;
                let val = adj.value();
                let page = adj.page_size();
                if bot > val + page {
                    adj.set_value((bot - page + 8.0).min(adj.upper() - page));
                } else if top < val {
                    adj.set_value((top - 8.0).max(0.0));
                }
            }
        }
    }

    fn move_selection(self: &Rc<Self>, delta: isize) {
        let total = if self.is_search_mode() {
            self.search_widgets.borrow().len()
        } else {
            self.browse_apps.borrow().len()
        };
        if total == 0 {
            return;
        }
        let cur = self.selected_idx.get().min(total - 1);
        let next = (cur as isize + delta).clamp(0, (total - 1) as isize) as usize;
        if !self.is_search_mode() {
            while next >= self.browse_loaded.get() && self.browse_loaded.get() < total {
                self.append_next_browse_batch(24);
            }
        }
        self.select_index(next, true);
    }

    fn activate_selected(self: &Rc<Self>) {
        if self.is_search_mode() {
            let idx = self.selected_idx.get();
            let item = self.search_rows.borrow().get(idx).cloned();
            if let Some(row) = item {
                self.execute_result(&row.kind);
            }
        } else {
            let idx = self.selected_idx.get();
            let app = self.browse_apps.borrow().get(idx).cloned();
            if let Some(a) = app {
                self.launch_app(&a);
            }
        }
    }

    fn execute_result(&self, kind: &ResultKind) {
        match kind {
            ResultKind::App(app) => self.launch_app(app),
            ResultKind::Command(cmd) => (self.on_command)(*cmd),
            ResultKind::BangOpen(url) => {
                (self.on_close)();
                desktop::open_url(url);
            }
            ResultKind::BangFill(prefix) => {
                self.entry.set_text(prefix);
                self.entry.set_position(-1);
                self.entry.grab_focus();
            }
            ResultKind::Calc(ans) => {
                if ans.is_empty() {
                    return;
                }
                if let Some(display) = gdk::Display::default() {
                    display.clipboard().set_text(ans);
                }
                let nh = Arc::clone(&self.notif_handle);
                let ans_c = ans.clone();
                self.rt.spawn(async move {
                    nh.push_local(
                        "Expressive Shell",
                        "accessories-calculator",
                        "Copied result",
                        &ans_c,
                    )
                    .await;
                });
                (self.on_close)();
            }
            ResultKind::RunBg(cmd) => {
                (self.on_close)();
                desktop::launch_shell_command(cmd);
            }
            ResultKind::RunTerm(cmd) => {
                (self.on_close)();
                desktop::launch_in_terminal(cmd);
            }
            ResultKind::Web(term) => {
                (self.on_close)();
                let url = format!(
                    "https://www.google.com/search?q={}",
                    bangs::url_encode(term)
                );
                desktop::open_url(&url);
            }
        }
    }

    fn launch_app(&self, app: &DesktopApp) {
        {
            let mut c = self.cfg.borrow_mut();
            *c.launcher.launch_counts.entry(app.id.clone()).or_insert(0) += 1;
            let _ = c.save();
        }
        (self.on_close)();
        desktop::launch_desktop_app(app, &[]);
    }
}
