use crate::icons::{self, VectorIcon};
use crate::thumb_cache;
use crate::tooltip::TooltipRequest;
use expressive_core::theme::Rgb;
use expressive_core::wallpaper::{WallpaperHandle, WallpaperState};
use gtk4::gdk;
use gtk4::glib;
use gtk4::prelude::*;
use std::cell::{Cell, RefCell};
use std::collections::HashMap;
use std::rc::Rc;
use std::sync::Arc;

fn make_vec_icon(icon: VectorIcon, box_size: i32, draw_size: f64) -> (gtk4::DrawingArea, Rc<RefCell<VectorIcon>>) {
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

struct ThumbCard {
    path: String,
    frame: gtk4::Button,
    check_badge: gtk4::Box,
    pic: gtk4::Picture,
    loaded: Cell<bool>,
}

/// M3 Expressive Wallpaper Picker (`720 × 490`):
/// - Header bar with Static/awww toggle, Auto-rotate toggle, and Shuffle button
/// - 3-column async-downscaled (`320×180`) thumbnail grid with GIF badge, active checkmark, and filename scrim
/// - Tears down decoded textures when closed so idle PSS impact is 0 MiB!
pub struct WallpaperView {
    pub root: gtk4::Box,
    awww_btn: gtk4::Button,
    awww_icon: gtk4::DrawingArea,
    awww_icon_st: Rc<RefCell<VectorIcon>>,
    awww_lbl: gtk4::Label,
    rot_btn: gtk4::Button,
    rot_lbl: gtk4::Label,
    grid: gtk4::FlowBox,
    empty_lbl: gtk4::Label,
    handle: Arc<WallpaperHandle>,
    dark_mode: Rc<Cell<bool>>,
    cards: RefCell<Vec<Rc<ThumbCard>>>,
    last_paths: RefCell<Vec<String>>,
    is_open: Cell<bool>,
    decode_gen: Cell<u64>,
    on_tooltip: Rc<RefCell<Option<Box<dyn Fn(TooltipRequest)>>>>,
}

impl WallpaperView {
    pub fn new(handle: Arc<WallpaperHandle>, dark_mode: Rc<Cell<bool>>) -> Rc<Self> {
        let root = gtk4::Box::builder()
            .orientation(gtk4::Orientation::Vertical)
            .spacing(14)
            .margin_top(20)
            .margin_bottom(20)
            .margin_start(20)
            .margin_end(20)
            .hexpand(true)
            .vexpand(true)
            .build();

        let on_tooltip: Rc<RefCell<Option<Box<dyn Fn(TooltipRequest)>>>> =
            Rc::new(RefCell::new(None));

        // Header bar
        let hdr = gtk4::Box::builder()
            .orientation(gtk4::Orientation::Horizontal)
            .spacing(8)
            .valign(gtk4::Align::Center)
            .build();

        let (hdr_ic, _) = make_vec_icon(VectorIcon::Wallpaper, 20, 17.0);
        let title_box = gtk4::Box::builder()
            .orientation(gtk4::Orientation::Horizontal)
            .spacing(8)
            .hexpand(true)
            .valign(gtk4::Align::Center)
            .build();
        let title_lbl = gtk4::Label::builder()
            .label("Wallpapers")
            .css_classes(["wp-title"])
            .halign(gtk4::Align::Start)
            .build();
        title_box.append(&hdr_ic);
        title_box.append(&title_lbl);

        // Static vs Animated (awww) toggle pill
        let (awww_icon, awww_icon_st) = make_vec_icon(VectorIcon::Play, 14, 12.0);
        let awww_lbl = gtk4::Label::builder()
            .label("Static (1st frame)")
            .css_classes(["wp-pill-lbl"])
            .build();
        let awww_inner = gtk4::Box::builder()
            .orientation(gtk4::Orientation::Horizontal)
            .spacing(6)
            .halign(gtk4::Align::Center)
            .valign(gtk4::Align::Center)
            .build();
        awww_inner.append(&awww_icon);
        awww_inner.append(&awww_lbl);

        let awww_btn = gtk4::Button::builder()
            .css_classes(["wp-toggle-pill"])
            .child(&awww_inner)
            .build();
        awww_btn.set_size_request(-1, 30);
        awww_btn.set_cursor_from_name(Some("pointer"));
        {
            let h = Arc::clone(&handle);
            awww_btn.connect_clicked(move |_| h.toggle_awww());
        }

        // Auto-rotate toggle pill
        let (rot_ic, _) = make_vec_icon(VectorIcon::Refresh, 14, 12.0);
        let rot_lbl = gtk4::Label::builder()
            .label("Rotate Off")
            .css_classes(["wp-pill-lbl"])
            .build();
        let rot_inner = gtk4::Box::builder()
            .orientation(gtk4::Orientation::Horizontal)
            .spacing(6)
            .halign(gtk4::Align::Center)
            .valign(gtk4::Align::Center)
            .build();
        rot_inner.append(&rot_ic);
        rot_inner.append(&rot_lbl);

        let rot_btn = gtk4::Button::builder()
            .css_classes(["wp-toggle-pill"])
            .child(&rot_inner)
            .build();
        rot_btn.set_size_request(-1, 30);
        rot_btn.set_cursor_from_name(Some("pointer"));
        {
            let h = Arc::clone(&handle);
            rot_btn.connect_clicked(move |_| {
                h.toggle_auto_rotate();
            });
        }

        // Circular Shuffle button
        let (shuf_ic, _) = make_vec_icon(VectorIcon::Shuffle, 16, 14.0);
        let shuf_btn = gtk4::Button::builder()
            .css_classes(["wp-shuffle-btn"])
            .child(&shuf_ic)
            .build();
        shuf_btn.set_size_request(30, 30);
        shuf_btn.set_cursor_from_name(Some("pointer"));
        {
            let h = Arc::clone(&handle);
            let dm = Rc::clone(&dark_mode);
            shuf_btn.connect_clicked(move |_| h.random_next(dm.get()));
        }
        attach_tooltip(&shuf_btn, Rc::clone(&on_tooltip), || {
            "Random wallpaper".to_string()
        });

        hdr.append(&title_box);
        hdr.append(&awww_btn);
        hdr.append(&rot_btn);
        hdr.append(&shuf_btn);
        root.append(&hdr);

        // 3-column thumbnail grid inside scrolled window
        let grid = gtk4::FlowBox::builder()
            .homogeneous(true)
            .min_children_per_line(3)
            .max_children_per_line(3)
            .row_spacing(10)
            .column_spacing(10)
            .selection_mode(gtk4::SelectionMode::None)
            .valign(gtk4::Align::Start)
            .hexpand(true)
            .build();

        let empty_lbl = gtk4::Label::builder()
            .label("No wallpapers found in ~/Pictures/Wallpapers")
            .css_classes(["qs-sub"])
            .margin_top(60)
            .halign(gtk4::Align::Center)
            .visible(false)
            .build();

        let scroll_inner = gtk4::Box::builder()
            .orientation(gtk4::Orientation::Vertical)
            .spacing(0)
            .build();
        scroll_inner.append(&empty_lbl);
        scroll_inner.append(&grid);

        let scroll = gtk4::ScrolledWindow::builder()
            .hscrollbar_policy(gtk4::PolicyType::Never)
            .vscrollbar_policy(gtk4::PolicyType::Automatic)
            .vexpand(true)
            .hexpand(true)
            .child(&scroll_inner)
            .build();

        root.append(&scroll);

        let view = Rc::new(Self {
            root,
            awww_btn,
            awww_icon,
            awww_icon_st,
            awww_lbl,
            rot_btn,
            rot_lbl,
            grid,
            empty_lbl,
            handle,
            dark_mode,
            cards: RefCell::new(Vec::new()),
            last_paths: RefCell::new(Vec::new()),
            is_open: Cell::new(false),
            decode_gen: Cell::new(0),
            on_tooltip,
        });

        view
    }

    pub fn set_on_tooltip(&self, cb: impl Fn(TooltipRequest) + 'static) {
        *self.on_tooltip.borrow_mut() = Some(Box::new(cb));
    }

    pub fn on_open(self: &Rc<Self>) {
        self.is_open.set(true);
        self.handle.refresh_list();
        let st = self.handle.snapshot();
        self.update(&st);
        self.start_async_thumbnail_decode();
    }

    /// Destroy thumbnail widgets and paintables when the picker closes so idle PSS returns to baseline.
    pub fn on_close(&self) {
        self.is_open.set(false);
        self.decode_gen.set(self.decode_gen.get().wrapping_add(1));
        for c in self.cards.borrow().iter() {
            c.pic.set_paintable(Option::<&gdk::Paintable>::None);
            c.loaded.set(false);
        }
        while let Some(ch) = self.grid.first_child() {
            self.grid.remove(&ch);
        }
        self.cards.borrow_mut().clear();
        self.last_paths.borrow_mut().clear();
        thumb_cache::trim_heap();
    }

    pub fn update(self: &Rc<Self>, state: &WallpaperState) {
        if !self.is_open.get() {
            return;
        }
        // Update header toggle states
        if state.has_awww {
            self.awww_btn.set_sensitive(true);
            self.awww_btn.set_opacity(1.0);
            if state.use_awww {
                self.awww_btn.add_css_class("active");
                self.awww_lbl.set_label("Animated (awww)");
                *self.awww_icon_st.borrow_mut() = VectorIcon::Play;
            } else {
                self.awww_btn.remove_css_class("active");
                self.awww_lbl.set_label("Static (1st frame)");
                *self.awww_icon_st.borrow_mut() = VectorIcon::Pause;
            }
        } else {
            self.awww_btn.remove_css_class("active");
            self.awww_btn.set_sensitive(false);
            self.awww_btn.set_opacity(0.48);
            self.awww_lbl.set_label("Static (1st frame)");
            *self.awww_icon_st.borrow_mut() = VectorIcon::Pause;
        }
        self.awww_icon.queue_draw();

        if state.auto_rotate {
            self.rot_btn.add_css_class("active");
            self.rot_lbl.set_label("Rotate On");
        } else {
            self.rot_btn.remove_css_class("active");
            self.rot_lbl.set_label("Rotate Off");
        }

        let has_any = !state.wallpapers.is_empty();
        self.empty_lbl.set_visible(!has_any);
        self.grid.set_visible(has_any);

        // Rebuild thumbnail cards only if the file list changed
        if *self.last_paths.borrow() != state.wallpapers {
            *self.last_paths.borrow_mut() = state.wallpapers.clone();
            while let Some(ch) = self.grid.first_child() {
                self.grid.remove(&ch);
            }
            let mut next_cards = Vec::with_capacity(state.wallpapers.len());
            for path in &state.wallpapers {
                let card = self.build_thumb_card(path);
                self.grid.insert(&card.frame, -1);
                next_cards.push(card);
            }
            *self.cards.borrow_mut() = next_cards;
        }

        // Update active highlight + checkmark badge
        for card in self.cards.borrow().iter() {
            let is_cur = card.path == state.current;
            if is_cur {
                card.frame.add_css_class("active");
            } else {
                card.frame.remove_css_class("active");
            }
            card.check_badge.set_visible(is_cur);
        }
    }

    fn build_thumb_card(&self, path: &str) -> Rc<ThumbCard> {
        let ov = gtk4::Overlay::new();
        ov.set_overflow(gtk4::Overflow::Hidden);
        ov.set_size_request(-1, 124);

        let pic = gtk4::Picture::new();
        pic.set_can_shrink(true);
        pic.set_content_fit(gtk4::ContentFit::Cover);
        pic.set_size_request(210, 124);
        ov.set_child(Some(&pic));

        // GIF / WebP badge (top-left)
        if WallpaperState::is_animated_file(path) {
            let gif_badge = gtk4::Label::builder()
                .label("GIF")
                .css_classes(["wp-gif-badge"])
                .halign(gtk4::Align::Start)
                .valign(gtk4::Align::Start)
                .margin_top(8)
                .margin_start(8)
                .build();
            ov.add_overlay(&gif_badge);
        }

        // Active checkmark badge (top-right)
        let (chk_ic, _) = make_vec_icon(VectorIcon::Check, 14, 12.0);
        let check_badge = gtk4::Box::builder()
            .css_classes(["wp-check-badge"])
            .halign(gtk4::Align::End)
            .valign(gtk4::Align::Start)
            .margin_top(8)
            .margin_end(8)
            .visible(false)
            .build();
        check_badge.set_size_request(22, 22);
        chk_ic.set_hexpand(true);
        chk_ic.set_vexpand(true);
        check_badge.append(&chk_ic);
        ov.add_overlay(&check_badge);

        // Bottom filename scrim
        let name_lbl = gtk4::Label::builder()
            .label(WallpaperState::display_name(path))
            .css_classes(["wp-thumb-name"])
            .halign(gtk4::Align::Fill)
            .valign(gtk4::Align::End)
            .xalign(0.0)
            .ellipsize(gtk4::pango::EllipsizeMode::End)
            .build();
        ov.add_overlay(&name_lbl);

        let frame = gtk4::Button::builder()
            .css_classes(["wp-thumb-card"])
            .overflow(gtk4::Overflow::Hidden)
            .child(&ov)
            .build();
        frame.set_size_request(210, 124);
        frame.set_cursor_from_name(Some("pointer"));

        {
            let h = Arc::clone(&self.handle);
            let dm = Rc::clone(&self.dark_mode);
            let p = path.to_string();
            frame.connect_clicked(move |_| {
                h.apply_wallpaper(&p, dm.get(), true);
            });
        }

        Rc::new(ThumbCard {
            path: path.to_string(),
            frame,
            check_badge,
            pic,
            loaded: Cell::new(false),
        })
    }

    /// Decode `320×180` thumbnails off the GTK main thread so 4K wallpapers never block UI or bloat RAM.
    fn start_async_thumbnail_decode(self: &Rc<Self>) {
        let generation = self.decode_gen.get().wrapping_add(1);
        self.decode_gen.set(generation);

        let pending: Vec<String> = self
            .cards
            .borrow()
            .iter()
            .filter(|c| !c.loaded.get())
            .map(|c| c.path.clone())
            .collect();
        if pending.is_empty() {
            return;
        }

        let (tx, rx) = std::sync::mpsc::channel::<(String, i32, i32, Vec<u8>)>();
        std::thread::Builder::new()
            .name("wp-thumbs".into())
            .spawn(move || {
                for path in pending {
                    if let Some((w, h, rgba)) =
                        thumb_cache::load_or_generate_rgba(&path, 320, 180)
                        && tx.send((path, w, h, rgba)).is_err()
                    {
                        break;
                    }
                }
            })
            .ok();

        let weak = Rc::downgrade(self);
        glib::timeout_add_local(std::time::Duration::from_millis(16), move || {
            let Some(view) = weak.upgrade() else {
                return glib::ControlFlow::Break;
            };
            if view.decode_gen.get() != generation {
                return glib::ControlFlow::Break;
            }
            let by_path: HashMap<String, Rc<ThumbCard>> = view
                .cards
                .borrow()
                .iter()
                .map(|c| (c.path.clone(), Rc::clone(c)))
                .collect();

            // Drain up to 4 thumbnails per frame so UI stays silky smooth at 120Hz
            let mut processed = 0;
            while processed < 4 {
                match rx.try_recv() {
                    Ok((path, w, h, rgba)) => {
                        if let Some(card) = by_path.get(&path) {
                            let bytes = glib::Bytes::from_owned(rgba);
                            let tex = gdk::MemoryTexture::new(
                                w,
                                h,
                                gdk::MemoryFormat::R8g8b8a8,
                                &bytes,
                                (w as usize) * 4,
                            );
                            card.pic.set_paintable(Some(&tex));
                            card.loaded.set(true);
                        }
                        processed += 1;
                    }
                    Err(std::sync::mpsc::TryRecvError::Empty) => {
                        return glib::ControlFlow::Continue;
                    }
                    Err(std::sync::mpsc::TryRecvError::Disconnected) => {
                        return glib::ControlFlow::Break;
                    }
                }
            }
            glib::ControlFlow::Continue
        });
    }
}

fn attach_tooltip(
    btn: &gtk4::Button,
    cb_ref: Rc<RefCell<Option<Box<dyn Fn(TooltipRequest)>>>>,
    label_fn: impl Fn() -> String + 'static,
) {
    let label_fn = Rc::new(label_fn);
    let motion = gtk4::EventControllerMotion::new();
    {
        let cb = Rc::clone(&cb_ref);
        let w = btn.clone().upcast::<gtk4::Widget>();
        let lf = Rc::clone(&label_fn);
        motion.connect_enter(move |_, _, _| {
            if let Some(f) = cb.borrow().as_ref() {
                f(TooltipRequest::Show {
                    target: w.clone(),
                    text: lf(),
                });
            }
        });
    }
    {
        let cb = Rc::clone(&cb_ref);
        let w = btn.clone().upcast::<gtk4::Widget>();
        motion.connect_leave(move |_| {
            if let Some(f) = cb.borrow().as_ref() {
                f(TooltipRequest::Hide {
                    target: Some(w.clone()),
                    immediate: false,
                });
            }
        });
    }
    btn.add_controller(motion);
    {
        let cb = Rc::clone(&cb_ref);
        btn.connect_clicked(move |_| {
            if let Some(f) = cb.borrow().as_ref() {
                f(TooltipRequest::Hide {
                    target: None,
                    immediate: true,
                });
            }
        });
    }
}
