mod bottom_morph;
mod cairo_helpers;
mod calendar_shade;
mod context_menu;
mod dock;
mod icons;
mod ipc;
mod keyboard_shade;
mod launcher_view;
mod media_pill;
mod media_shade;
mod morph;
mod notifications_shade;
mod osd;
mod quick_settings;
mod session_view;
mod status_pill;
mod style;
mod thumb_cache;
mod toasts;
mod tooltip;
mod topbar;
mod tray_menu;
mod wallpaper_layer;
mod wallpaper_view;
mod workspace_pill;

use bottom_morph::{ActiveBottom, BottomMorphWindow};
use dock::{BottomDockWindow, DockMode};
use expressive_core::audio;
use expressive_core::audio_viz;
use expressive_core::backlight;
use expressive_core::bangs::BangCatalog;
use expressive_core::bluetooth;
use expressive_core::calendar;
use expressive_core::config::ShellConfig;
use expressive_core::desktop::AppCatalog;
use expressive_core::logind;
use expressive_core::mpris;
use expressive_core::network;
use expressive_core::notifications::{self, NotificationEvent};
use expressive_core::power_profiles;
use expressive_core::theme::{self, Palette};
use expressive_core::tray;
use expressive_core::umbriel;
use expressive_core::upower;
use expressive_core::wallpaper::WallpaperHandle;
use gtk4::glib;
use gtk4::prelude::*;
use ipc::IpcCommand;
use launcher_view::{LauncherCommand, LauncherView};
use libadwaita as adw;
use morph::{ActiveShade, MorphShadeWindow};
use quick_settings::QsHeaderAction;
use session_view::SessionView;
use std::cell::{Cell, RefCell};
use std::rc::Rc;
use std::sync::Arc;
use topbar::TopBarCallbacks;
use wallpaper_layer::WallpaperLayerWindow;
use wallpaper_view::WallpaperView;

fn main() -> anyhow::Result<()> {
    thumb_cache::configure_allocator();

    let args: Vec<String> = std::env::args().collect();

    // Short-lived out-of-process image thumbnailer (`--make-thumb <src> <dst> <w> <h>`)
    // Runs before Tokio/GTK init so libglycin/4K decode buffers never touch the main daemon!
    if args.len() == 6 && args[1] == "--make-thumb" {
        let max_w: i32 = args[4].parse().unwrap_or(320);
        let max_h: i32 = args[5].parse().unwrap_or(180);
        thumb_cache::run_cli_make_thumb(&args[2], &args[3], max_w, max_h)?;
        return Ok(());
    }

    tracing_subscriber::fmt()
        .with_env_filter(
            tracing_subscriber::EnvFilter::try_from_default_env()
                .unwrap_or_else(|_| tracing_subscriber::EnvFilter::new("info")),
        )
        .init();

    // Fast CLI IPC dispatch (`expressive-shell toggle qs`, `stats`, `test-notification`, `quit`)
    if args.len() >= 2 && !args[1].starts_with("--") {
        let cmd = args[1..].join(" ");
        match ipc::send_cli_command(&cmd) {
            Ok(resp) => {
                println!("{resp}");
                return Ok(());
            }
            Err(err) => {
                eprintln!("expressive-shell IPC error: {err}");
                std::process::exit(1);
            }
        }
    }

    let side_by_side = args.iter().any(|a| a == "--side-by-side");

    // Shared background Tokio runtime for all async Linux plumbing (zero subprocess polling!)
    let rt = tokio::runtime::Builder::new_multi_thread()
        .worker_threads(2)
        .enable_all()
        .build()?;
    let rt_handle = rt.handle().clone();

    let cfg = ShellConfig::load_or_default();
    let palette_rx = theme::spawn_palette_watcher(cfg.appearance.dark_mode);
    let umbriel_rx = umbriel::spawn_umbriel_watcher(&rt_handle);
    let mpris_handle = mpris::spawn_mpris(&rt_handle);
    let viz_handle = audio_viz::spawn_audio_visualizer();
    let audio_handle = Rc::new(audio::spawn_audio());
    let backlight_handle = Rc::new(backlight::spawn_backlight(&rt_handle));
    let upower_rx = upower::spawn_upower(&rt_handle);
    let net_handle = Rc::new(network::spawn_network(&rt_handle));
    let bt_handle = Rc::new(bluetooth::spawn_bluetooth(&rt_handle));
    let ppd_handle = Rc::new(power_profiles::spawn_power_profiles(&rt_handle));
    let notif_handle = notifications::spawn_notifications(&rt_handle);
    let cal_handle = Rc::new(calendar::spawn_calendar(&rt_handle));
    let tray_handle = tray::spawn_tray(&rt_handle);
    let bang_catalog = BangCatalog::spawn(&rt_handle);
    let wallpaper_handle = WallpaperHandle::spawn(&cfg.wallpaper, &rt_handle);
    let ipc_rx = ipc::spawn_ipc_server(&rt_handle);

    let app = adw::Application::builder()
        .application_id("dev.expressiveshell.v2")
        .flags(gtk4::gio::ApplicationFlags::NON_UNIQUE)
        .build();

    let cfg_rc = Rc::new(RefCell::new(cfg));
    let palette_rx = RefCell::new(Some(palette_rx));
    let umbriel_rx = RefCell::new(Some(umbriel_rx));
    let mpris_rx = RefCell::new(Some(mpris_handle.state_rx));
    let mpris_cmd_tx = mpris_handle.cmd_tx;
    let viz_rx = RefCell::new(Some(viz_handle.spectrum_rx.clone()));
    let viz_handle = Rc::new(viz_handle);
    let upower_rx = RefCell::new(Some(upower_rx));
    let ipc_rx = RefCell::new(Some(ipc_rx));

    app.connect_activate(move |app| {
        let palette_rx = palette_rx.borrow_mut().take().expect("single activate");
        let umbriel_rx = umbriel_rx.borrow_mut().take().expect("single activate");
        let mpris_rx = mpris_rx.borrow_mut().take().expect("single activate");
        let viz_rx = viz_rx.borrow_mut().take().expect("single activate");
        let upower_rx = upower_rx.borrow_mut().take().expect("single activate");
        let mut ipc_rx = ipc_rx.borrow_mut().take().expect("single activate");

        let css_provider = gtk4::CssProvider::new();
        let initial_palette = palette_rx.borrow().clone();
        {
            let cfg = cfg_rc.borrow();
            let css = style::build_css(
                &initial_palette,
                &cfg.appearance.font_sans,
                &cfg.appearance.font_mono,
            );
            css_provider.load_from_string(&css);
        }
        if let Some(display) = gtk4::gdk::Display::default() {
            gtk4::style_context_add_provider_for_display(
                &display,
                &css_provider,
                gtk4::STYLE_PROVIDER_PRIORITY_APPLICATION,
            );
        }

        let dark_mode = Rc::new(Cell::new(cfg_rc.borrow().appearance.dark_mode));
        let viz_user_enabled = Rc::new(Cell::new(cfg_rc.borrow().media.visualizer_enabled));
        let shade_slot: Rc<RefCell<Option<Rc<MorphShadeWindow>>>> = Rc::new(RefCell::new(None));
        let bottom_slot: Rc<RefCell<Option<Rc<BottomMorphWindow>>>> = Rc::new(RefCell::new(None));
        let dock_slot: Rc<RefCell<Option<Rc<BottomDockWindow>>>> = Rc::new(RefCell::new(None));
        let bar_slot: Rc<RefCell<Option<Rc<topbar::TopBarWindow>>>> = Rc::new(RefCell::new(None));

        let app_catalog = Rc::new(AppCatalog::scan());
        let motion_init = cfg_rc.borrow().motion.clone();

        // 1. CalendarShade
        let calendar_view = {
            let cfg = cfg_rc.borrow();
            calendar_shade::CalendarShadeView::new(
                Rc::clone(&cal_handle),
                &initial_palette,
                motion_init.clone(),
                &cfg.appearance.font_sans,
            )
        };

        // 2. MediaShade
        let shade_slot_audio = Rc::clone(&shade_slot);
        let shade_slot_close = Rc::clone(&shade_slot);
        let media_view = media_shade::MediaShadeView::new(
            &initial_palette,
            motion_init.clone(),
            Rc::clone(&app_catalog),
            mpris_cmd_tx.clone(),
            rt_handle.clone(),
            move || {
                if let Some(sh) = shade_slot_audio.borrow().as_ref() {
                    sh.open_qs_audio();
                }
            },
            move || {
                if let Some(sh) = shade_slot_close.borrow().as_ref() {
                    sh.close();
                }
            },
        );

        // 3. KeyboardShade
        let shade_slot_kb_cfg = Rc::clone(&shade_slot);
        let keyboard_view = {
            let cfg = cfg_rc.borrow();
            keyboard_shade::KeyboardShadeView::new(
                rt_handle.clone(),
                &initial_palette,
                motion_init.clone(),
                &cfg.appearance.font_sans,
                move || {
                    if let Some(sh) = shade_slot_kb_cfg.borrow().as_ref() {
                        sh.close();
                    }
                },
            )
        };

        // 4. NotificationsShade
        let shade_slot_dnd_n = Rc::clone(&shade_slot);
        let bar_slot_dnd_n = Rc::clone(&bar_slot);
        let shade_slot_open_qs = Rc::clone(&shade_slot);
        let shade_slot_open_n = Rc::clone(&shade_slot);
        let nh_for_n = Arc::clone(&notif_handle);
        let nh_for_open = Arc::clone(&notif_handle);
        let umbriel_rx_open = umbriel_rx.clone();
        let rt_for_open = rt_handle.clone();
        let notifications_view = notifications_shade::NotificationsShadeView::new(
            Arc::clone(&notif_handle),
            Rc::clone(&app_catalog),
            rt_handle.clone(),
            move |dnd| {
                if let Some(sh) = shade_slot_dnd_n.borrow().as_ref() {
                    sh.qs_view.set_dnd_visual(dnd);
                }
                if let Some(b) = bar_slot_dnd_n.borrow().as_ref() {
                    b.update_notifications_badge(nh_for_n.history_rx.borrow().len(), dnd);
                }
            },
            move || {
                if let Some(sh) = shade_slot_open_qs.borrow().as_ref() {
                    sh.toggle(ActiveShade::QuickSettings);
                }
            },
            move |entry| {
                if entry.has_default_action {
                    let h = Arc::clone(&nh_for_open);
                    let id = entry.id;
                    rt_for_open.spawn(async move {
                        h.invoke_action(id, "default").await;
                    });
                } else {
                    let de = entry
                        .desktop_entry
                        .to_lowercase()
                        .strip_suffix(".desktop")
                        .unwrap_or(&entry.desktop_entry.to_lowercase())
                        .to_string();
                    let an = entry.app_name.to_lowercase();
                    let matched_id = {
                        let st = umbriel_rx_open.borrow();
                        st.windows
                            .iter()
                            .find(|w| {
                                let wid = w.app_id.to_lowercase();
                                let wt = w.title.to_lowercase();
                                (!de.is_empty()
                                    && (wid == de || wid.contains(&de) || de.contains(&wid)))
                                    || (!an.is_empty()
                                        && (wid == an || wid.contains(&an) || wt.contains(&an)))
                            })
                            .map(|w| w.id.clone())
                    };
                    if let Some(win_id) = matched_id {
                        rt_for_open.spawn(async move {
                            let _ = expressive_core::umbriel::focus_window(&win_id).await;
                        });
                    }
                }
                if let Some(sh) = shade_slot_open_n.borrow().as_ref() {
                    sh.close();
                }
            },
        );

        // 5. QuickSettingsShade
        let nh_qs_dnd = Arc::clone(&notif_handle);
        let shade_slot_dnd_q = Rc::clone(&shade_slot);
        let bar_slot_dnd_q = Rc::clone(&bar_slot);
        let dark_mode_cb = Rc::clone(&dark_mode);
        let cfg_dark = Rc::clone(&cfg_rc);
        let css_dark = css_provider.clone();
        let shade_dark = Rc::clone(&shade_slot);
        let bottom_dark = Rc::clone(&bottom_slot);
        let bar_dark = Rc::clone(&bar_slot);
        let viz_user_cb = Rc::clone(&viz_user_enabled);
        let viz_handle_cb = Rc::clone(&viz_handle);
        let bar_viz_cb = Rc::clone(&bar_slot);

        let osd_win = osd::OsdWindow::new(app, &initial_palette, motion_init.clone(), side_by_side);
        let toasts_win = toasts::NotificationToastsWindow::new(
            app,
            &initial_palette,
            motion_init.clone(),
            Arc::clone(&notif_handle),
            rt_handle.clone(),
            side_by_side,
        );
        let context_menu_win =
            context_menu::ContextMenuWindow::new(app, motion_init.clone(), side_by_side);
        let tray_menu_ctrl = tray_menu::TrayContextMenuController::new(
            Rc::clone(&context_menu_win),
            Arc::clone(&tray_handle),
            rt_handle.clone(),
            side_by_side,
        );

        let osd_dark = Rc::clone(&osd_win);
        let toasts_dark = Rc::clone(&toasts_win);

        let qs_view = quick_settings::QuickSettingsView::new(
            &initial_palette,
            Rc::clone(&audio_handle),
            Rc::clone(&backlight_handle),
            Rc::clone(&net_handle),
            Rc::clone(&bt_handle),
            Rc::clone(&ppd_handle),
            move || {
                let next = !nh_qs_dnd.dnd();
                nh_qs_dnd.set_dnd(next);
                if let Some(sh) = shade_slot_dnd_q.borrow().as_ref() {
                    sh.notifications_view.set_dnd_visual(next);
                }
                if let Some(b) = bar_slot_dnd_q.borrow().as_ref() {
                    b.update_notifications_badge(nh_qs_dnd.history_rx.borrow().len(), next);
                }
                next
            },
            move || {
                let next_dark = !dark_mode_cb.get();
                dark_mode_cb.set(next_dark);
                let pal = Palette::load(next_dark);
                let css = {
                    let mut c = cfg_dark.borrow_mut();
                    c.appearance.dark_mode = next_dark;
                    style::build_css(&pal, &c.appearance.font_sans, &c.appearance.font_mono)
                };
                css_dark.load_from_string(&css);
                if let Some(sh) = shade_dark.borrow().as_ref() {
                    sh.update_palette(&pal);
                }
                if let Some(bm) = bottom_dark.borrow().as_ref() {
                    bm.update_palette(&pal);
                }
                if let Some(b) = bar_dark.borrow().as_ref() {
                    b.update_palette(&pal);
                }
                osd_dark.update_palette(&pal);
                toasts_dark.update_palette(&pal);
            },
            move |enabled| {
                viz_user_cb.set(enabled);
                if !enabled {
                    viz_handle_cb.set_active(false);
                }
                if let Some(b) = bar_viz_cb.borrow().as_ref() {
                    b.set_viz_enabled(enabled);
                }
            },
        );

        let motion = cfg_rc.borrow().motion.clone();
        let font_sans_shade = cfg_rc.borrow().appearance.font_sans.clone();

        // 5-way Shared Morphing Top Shade Window
        let shade_win = MorphShadeWindow::new(
            app,
            &font_sans_shade,
            motion.clone(),
            side_by_side,
            calendar_view,
            media_view,
            keyboard_view,
            notifications_view,
            qs_view,
        );
        *shade_slot.borrow_mut() = Some(Rc::clone(&shade_win));

        // =====================================================================
        // Milestone 3: Bottom Morphing Group (Launcher / Wallpapers / Session)
        //              + BottomDock (with native Wayland DND)
        //              + Static WallpaperLayer
        // =====================================================================
        let session_view = {
            let bm_close = Rc::clone(&bottom_slot);
            SessionView::new(rt_handle.clone(), move || {
                if let Some(bm) = bm_close.borrow().as_ref() {
                    bm.close();
                }
            })
        };

        let wallpaper_view = WallpaperView::new(
            Arc::clone(&wallpaper_handle),
            Rc::clone(&dark_mode),
        );

        let launcher_view = {
            let bm_close = Rc::clone(&bottom_slot);
            let bm_cmd = Rc::clone(&bottom_slot);
            let sh_cmd = Rc::clone(&shade_win);
            let nh_cmd = Arc::clone(&notif_handle);
            let bar_cmd = Rc::clone(&bar_slot);
            let rt_cmd = rt_handle.clone();
            let dock_pins = Rc::clone(&dock_slot);
            LauncherView::new(
                &initial_palette,
                Rc::clone(&app_catalog),
                Arc::clone(&bang_catalog),
                Rc::clone(&cfg_rc),
                Arc::clone(&notif_handle),
                Rc::clone(&context_menu_win),
                rt_handle.clone(),
                move || {
                    if let Some(bm) = bm_close.borrow().as_ref() {
                        bm.close();
                    }
                },
                move |cmd| match cmd {
                    LauncherCommand::OpenWallpapers => {
                        if let Some(bm) = bm_cmd.borrow().as_ref() {
                            bm.toggle(ActiveBottom::Wallpapers);
                        }
                    }
                    LauncherCommand::OpenSession => {
                        if let Some(bm) = bm_cmd.borrow().as_ref() {
                            bm.toggle(ActiveBottom::Session);
                        }
                    }
                    LauncherCommand::OpenQuickSettings => {
                        if let Some(bm) = bm_cmd.borrow().as_ref() {
                            bm.close();
                        }
                        sh_cmd.toggle(ActiveShade::QuickSettings);
                    }
                    LauncherCommand::OpenNotifications => {
                        if let Some(bm) = bm_cmd.borrow().as_ref() {
                            bm.close();
                        }
                        sh_cmd.toggle(ActiveShade::Notifications);
                    }
                    LauncherCommand::OpenCalendar => {
                        if let Some(bm) = bm_cmd.borrow().as_ref() {
                            bm.close();
                        }
                        sh_cmd.toggle(ActiveShade::Calendar);
                    }
                    LauncherCommand::ToggleDnd => {
                        let next = !nh_cmd.dnd();
                        nh_cmd.set_dnd(next);
                        sh_cmd.qs_view.set_dnd_visual(next);
                        sh_cmd.notifications_view.set_dnd_visual(next);
                        if let Some(b) = bar_cmd.borrow().as_ref() {
                            b.update_notifications_badge(nh_cmd.history_rx.borrow().len(), next);
                        }
                        if let Some(bm) = bm_cmd.borrow().as_ref() {
                            bm.close();
                        }
                    }
                    LauncherCommand::Lock => {
                        if let Some(bm) = bm_cmd.borrow().as_ref() {
                            bm.close();
                        }
                        rt_cmd.spawn(async {
                            let _ = logind::lock_session().await;
                        });
                    }
                    LauncherCommand::Suspend => {
                        if let Some(bm) = bm_cmd.borrow().as_ref() {
                            bm.close();
                        }
                        rt_cmd.spawn(async {
                            let _ = logind::suspend_system().await;
                        });
                    }
                    LauncherCommand::Reboot => {
                        if let Some(bm) = bm_cmd.borrow().as_ref() {
                            bm.close();
                        }
                        rt_cmd.spawn(async {
                            let _ = logind::reboot_system().await;
                        });
                    }
                    LauncherCommand::PowerOff => {
                        if let Some(bm) = bm_cmd.borrow().as_ref() {
                            bm.close();
                        }
                        rt_cmd.spawn(async {
                            let _ = logind::poweroff_system().await;
                        });
                    }
                },
                move || {
                    if let Some(dk) = dock_pins.borrow().as_ref() {
                        dk.refresh_pins();
                    }
                },
            )
        };

        let bottom_dock = {
            let bm_toggle = Rc::clone(&bottom_slot);
            BottomDockWindow::new(
                app,
                motion.clone(),
                Rc::clone(&cfg_rc),
                Rc::clone(&app_catalog),
                Rc::clone(&context_menu_win),
                rt_handle.clone(),
                side_by_side,
                move || {
                    if let Some(bm) = bm_toggle.borrow().as_ref() {
                        bm.toggle(ActiveBottom::Launcher);
                    }
                },
            )
        };
        *dock_slot.borrow_mut() = Some(Rc::clone(&bottom_dock));

        let bottom_morph = BottomMorphWindow::new(
            app,
            &font_sans_shade,
            motion.clone(),
            side_by_side,
            bottom_dock.mode(),
            launcher_view,
            wallpaper_view,
            session_view,
        );
        *bottom_slot.borrow_mut() = Some(Rc::clone(&bottom_morph));

        let wallpaper_layer = WallpaperLayerWindow::new(app, side_by_side);

        // In --side-by-side mode, clear MorphShadeWindow above fixed dock when DockMode::Always
        if side_by_side && bottom_dock.mode() == DockMode::Always {
            shade_win.set_side_by_side_bottom_margin(90);
        }

        // Keep Dock margins synced with BottomMorphWindow (and side-by-side MorphShadeWindow) when dock mode changes
        {
            let bm_c = Rc::clone(&bottom_morph);
            let sh_c = Rc::clone(&shade_win);
            bottom_dock.set_on_mode_change(move |mode| {
                bm_c.set_dock_mode(mode);
                if side_by_side {
                    sh_c.set_side_by_side_bottom_margin(if mode == DockMode::Always {
                        90
                    } else {
                        34
                    });
                }
            });
        }

        // Wire QuickSettings header actions (Wallpapers, Lock, Session/Power)
        {
            let sh_c = Rc::clone(&shade_win);
            let bm_c = Rc::clone(&bottom_morph);
            let rt_c = rt_handle.clone();
            shade_win.qs_view.set_on_header_action(move |act| {
                sh_c.close();
                match act {
                    QsHeaderAction::Wallpapers => bm_c.toggle(ActiveBottom::Wallpapers),
                    QsHeaderAction::Session => bm_c.toggle(ActiveBottom::Session),
                    QsHeaderAction::Lock => {
                        rt_c.spawn(async {
                            let _ = logind::lock_session().await;
                        });
                    }
                }
            });
        }

        // Mutual exclusion: opening BottomMorph closes TopMorph & ContextMenu and keeps Dock revealed
        {
            let sh_c = Rc::clone(&shade_win);
            let ctx_c = Rc::clone(&context_menu_win);
            let dk_c = Rc::clone(&bottom_dock);
            bottom_morph.set_on_state_change(move |st| {
                let open = st != ActiveBottom::None;
                dk_c.set_bottom_overlay_open(open);
                if open {
                    sh_c.close();
                    ctx_c.close();
                }
            });
        }

        // Full TopBar
        let sh_cal = Rc::clone(&shade_win);
        let sh_med = Rc::clone(&shade_win);
        let sh_kb = Rc::clone(&shade_win);
        let sh_not = Rc::clone(&shade_win);
        let sh_qs = Rc::clone(&shade_win);
        let tm_open = Rc::clone(&tray_menu_ctrl);
        let sh_close_for_tray = Rc::clone(&shade_win);
        let ctx_close_for_shade = Rc::clone(&context_menu_win);

        let (font_sans_tb, use_24h_clock) = {
            let c = cfg_rc.borrow();
            (c.appearance.font_sans.clone(), c.appearance.use_24h_clock)
        };
        let topbar = topbar::TopBarWindow::new(
            app,
            &initial_palette,
            motion,
            &font_sans_tb,
            use_24h_clock,
            app_catalog,
            mpris_cmd_tx.clone(),
            rt_handle.clone(),
            Arc::clone(&tray_handle),
            side_by_side,
            TopBarCallbacks {
                on_toggle_calendar: Box::new(move || sh_cal.toggle(ActiveShade::Calendar)),
                on_toggle_media: Box::new(move || sh_med.toggle(ActiveShade::Media)),
                on_toggle_keyboard: Box::new(move || sh_kb.toggle(ActiveShade::Keyboard)),
                on_toggle_notifications: Box::new(move || {
                    sh_not.toggle(ActiveShade::Notifications)
                }),
                on_toggle_qs: Box::new(move || sh_qs.toggle(ActiveShade::QuickSettings)),
                on_tray_menu: Box::new(move |item, x| {
                    sh_close_for_tray.close();
                    tm_open.open_for_item(&item, x);
                }),
            },
        );
        *bar_slot.borrow_mut() = Some(Rc::clone(&topbar));

        {
            let tb = Rc::clone(&topbar);
            let tw = Rc::clone(&toasts_win);
            let bm = Rc::clone(&bottom_morph);
            let dk = Rc::clone(&bottom_dock);
            shade_win.set_on_state_change(move |st| {
                tb.set_active_shade(st);
                tw.set_suppressed(st == ActiveShade::Notifications);
                dk.set_top_shade_suppressed(st != ActiveShade::None);
                if st != ActiveShade::None {
                    ctx_close_for_shade.close();
                    bm.close();
                }
            });
        }

        topbar.window.present();

        // 1 Hz clock + live PSS badge
        {
            let tb = Rc::clone(&topbar);
            let sh = Rc::clone(&shade_win);
            glib::timeout_add_seconds_local(1, move || {
                tb.refresh_clock_and_ram();
                if sh.active() == ActiveShade::QuickSettings {
                    sh.qs_view.refresh_stats();
                }
                glib::ControlFlow::Continue
            });
        }

        // =====================================================================
        // Reactive Bridges (Zero polling on GTK main thread!)
        // =====================================================================
        // Palette hot-reload
        {
            let mut rx = palette_rx;
            let cfg_c = Rc::clone(&cfg_rc);
            let dark_c = Rc::clone(&dark_mode);
            let css_c = css_provider.clone();
            let tb = Rc::clone(&topbar);
            let sh = Rc::clone(&shade_win);
            let bm = Rc::clone(&bottom_morph);
            let ow = Rc::clone(&osd_win);
            let tw = Rc::clone(&toasts_win);
            glib::spawn_future_local(async move {
                while rx.changed().await.is_ok() {
                    let pal = Palette::load(dark_c.get());
                    let css = {
                        let c = cfg_c.borrow();
                        style::build_css(&pal, &c.appearance.font_sans, &c.appearance.font_mono)
                    };
                    css_c.load_from_string(&css);
                    tb.update_palette(&pal);
                    sh.update_palette(&pal);
                    bm.update_palette(&pal);
                    ow.update_palette(&pal);
                    tw.update_palette(&pal);
                }
            });
        }

        // Umbriel workspaces + keyboard layouts + dock running apps
        {
            let mut rx = umbriel_rx;
            let tb = Rc::clone(&topbar);
            let sh = Rc::clone(&shade_win);
            let dk = Rc::clone(&bottom_dock);
            glib::spawn_future_local(async move {
                loop {
                    let st = rx.borrow().clone();
                    if !st.workspaces.is_empty() || !st.keyboard_layouts.is_empty() {
                        tb.update_umbriel(&st);
                        sh.keyboard_view.update(&st);
                        sh.media_view.update_umbriel(&st);
                    }
                    dk.update_umbriel(&st);
                    if rx.changed().await.is_err() {
                        break;
                    }
                }
            });
        }

        // Wallpaper catalog + active state -> WallpaperView + Static WallpaperLayer
        {
            let mut rx = wallpaper_handle.state_rx.clone();
            let bm = Rc::clone(&bottom_morph);
            let wl = Rc::clone(&wallpaper_layer);
            glib::spawn_future_local(async move {
                loop {
                    let st = rx.borrow().clone();
                    bm.wallpaper_view.update(&st);
                    wl.update(&st);
                    if rx.changed().await.is_err() {
                        break;
                    }
                }
            });
        }

        // MPRIS + PipeWire FFT gating
        {
            let mut rx = mpris_rx;
            let tb = Rc::clone(&topbar);
            let sh = Rc::clone(&shade_win);
            let vh = Rc::clone(&viz_handle);
            let viz_en = Rc::clone(&viz_user_enabled);
            glib::spawn_future_local(async move {
                loop {
                    let st = rx.borrow().clone();
                    tb.update_media(&st);
                    sh.update_media(&st);
                    if !st.has_player() && sh.active() == ActiveShade::Media {
                        sh.close();
                    }
                    vh.set_active(st.is_playing && viz_en.get());
                    if rx.changed().await.is_err() {
                        break;
                    }
                }
            });
        }

        // 24-band FFT spectrum
        {
            let mut rx = viz_rx;
            let tb = Rc::clone(&topbar);
            glib::spawn_future_local(async move {
                while rx.changed().await.is_ok() {
                    tb.update_spectrum(*rx.borrow());
                }
            });
        }

        // Native PipeWire-Pulse Audio + OSD
        {
            let mut rx = audio_handle.state_rx.clone();
            let tb = Rc::clone(&topbar);
            let sh = Rc::clone(&shade_win);
            let ow = Rc::clone(&osd_win);
            glib::spawn_future_local(async move {
                let mut prev_vol = -1.0f64;
                let mut prev_mute = false;
                let mut prev_mic_mute: Option<bool> = None;
                loop {
                    let st = rx.borrow().clone();
                    if st.connected {
                        tb.update_audio(&st);
                        sh.qs_view.update_audio(&st);
                        if sh.active() != ActiveShade::QuickSettings {
                            if prev_vol >= 0.0
                                && ((st.volume - prev_vol).abs() > 0.008 || st.muted != prev_mute)
                            {
                                let ic = if st.muted || st.volume <= 0.005 {
                                    "󰖁"
                                } else if st.volume > 0.5 {
                                    "󰕾"
                                } else {
                                    "󰖀"
                                };
                                let lbl = if st.muted { Some("Muted") } else { None };
                                ow.show_labeled(ic, st.volume, st.muted, lbl);
                            } else if let Some(pm) = prev_mic_mute
                                && st.mic_muted != pm
                            {
                                let ic = if st.mic_muted { "󰍭" } else { "󰍬" };
                                let val = if st.mic_muted { 0.0 } else { 1.0 };
                                let lbl = if st.mic_muted { "Mic off" } else { "Mic on" };
                                ow.show_labeled(ic, val, st.mic_muted, Some(lbl));
                            }
                        }
                        prev_vol = st.volume;
                        prev_mute = st.muted;
                        prev_mic_mute = Some(st.mic_muted);
                    }
                    if rx.changed().await.is_err() {
                        break;
                    }
                }
            });
        }

        // Native Backlight + OSD
        {
            let mut rx = backlight_handle.state_rx.clone();
            let sh = Rc::clone(&shade_win);
            let ow = Rc::clone(&osd_win);
            glib::spawn_future_local(async move {
                let mut prev_bri = -1.0f64;
                loop {
                    let st = rx.borrow().clone();
                    sh.qs_view.update_backlight(&st);
                    if st.available
                        && prev_bri >= 0.0
                        && (st.brightness - prev_bri).abs() >= 0.015
                        && sh.active() != ActiveShade::QuickSettings
                    {
                        ow.show("󰃠", st.brightness, false);
                    }
                    if st.available {
                        prev_bri = st.brightness;
                    }
                    if rx.changed().await.is_err() {
                        break;
                    }
                }
            });
        }

        // UPower Battery
        {
            let mut rx = upower_rx;
            let tb = Rc::clone(&topbar);
            let sh = Rc::clone(&shade_win);
            glib::spawn_future_local(async move {
                loop {
                    let st = rx.borrow().clone();
                    tb.update_battery(&st);
                    sh.qs_view.update_battery(&st);
                    if rx.changed().await.is_err() {
                        break;
                    }
                }
            });
        }

        // NetworkManager
        {
            let mut rx = net_handle.state_rx.clone();
            let tb = Rc::clone(&topbar);
            let sh = Rc::clone(&shade_win);
            glib::spawn_future_local(async move {
                loop {
                    let st = rx.borrow().clone();
                    tb.update_network(&st);
                    sh.qs_view.update_network(&st);
                    if rx.changed().await.is_err() {
                        break;
                    }
                }
            });
        }

        // BlueZ
        {
            let mut rx = bt_handle.state_rx.clone();
            let tb = Rc::clone(&topbar);
            let sh = Rc::clone(&shade_win);
            glib::spawn_future_local(async move {
                loop {
                    let st = rx.borrow().clone();
                    tb.update_bluetooth(&st);
                    sh.qs_view.update_bluetooth(&st);
                    if rx.changed().await.is_err() {
                        break;
                    }
                }
            });
        }

        // Power Profiles
        {
            let mut rx = ppd_handle.state_rx.clone();
            let sh = Rc::clone(&shade_win);
            glib::spawn_future_local(async move {
                loop {
                    let st = rx.borrow().clone();
                    sh.qs_view.update_power_profile(&st);
                    if rx.changed().await.is_err() {
                        break;
                    }
                }
            });
        }

        // Calendar (GOA + cache)
        {
            let mut rx = cal_handle.state_rx.clone();
            let sh = Rc::clone(&shade_win);
            glib::spawn_future_local(async move {
                loop {
                    let st = rx.borrow().clone();
                    sh.calendar_view.update(&st);
                    if rx.changed().await.is_err() {
                        break;
                    }
                }
            });
        }

        // System Tray (SNI)
        {
            let mut rx = tray_handle.items_rx.clone();
            let tb = Rc::clone(&topbar);
            glib::spawn_future_local(async move {
                loop {
                    let items = rx.borrow().clone();
                    tb.update_tray(&items);
                    if rx.changed().await.is_err() {
                        break;
                    }
                }
            });
        }

        // Notifications history + live Toasts
        {
            let mut rx = notif_handle.history_rx.clone();
            let nh = Arc::clone(&notif_handle);
            let tb = Rc::clone(&topbar);
            let sh = Rc::clone(&shade_win);
            glib::spawn_future_local(async move {
                loop {
                    let entries = rx.borrow().clone();
                    tb.update_notifications_badge(entries.len(), nh.dnd());
                    sh.notifications_view.update(&entries);
                    if rx.changed().await.is_err() {
                        break;
                    }
                }
            });
        }
        {
            let mut ev_rx = notif_handle.subscribe_events();
            let tw = Rc::clone(&toasts_win);
            let sh = Rc::clone(&shade_win);
            glib::spawn_future_local(async move {
                loop {
                    match ev_rx.recv().await {
                        Ok(NotificationEvent::Added(entry)) => {
                            if sh.active() != ActiveShade::Notifications {
                                tw.push_toast(&entry);
                            }
                        }
                        Ok(NotificationEvent::Closed(id)) => tw.remove_toast(id),
                        Err(tokio::sync::broadcast::error::RecvError::Lagged(_)) => continue,
                        Err(tokio::sync::broadcast::error::RecvError::Closed) => break,
                    }
                }
            });
        }

        // CLI IPC listener
        {
            let sh = Rc::clone(&shade_win);
            let bm = Rc::clone(&bottom_morph);
            let dk = Rc::clone(&bottom_dock);
            let nh = Arc::clone(&notif_handle);
            let rt_c = rt_handle.clone();
            let app_c = app.clone();
            glib::spawn_future_local(async move {
                while let Some(cmd) = ipc_rx.recv().await {
                    match cmd {
                        IpcCommand::ToggleCalendar => sh.toggle(ActiveShade::Calendar),
                        IpcCommand::ToggleMedia => sh.toggle(ActiveShade::Media),
                        IpcCommand::ToggleKeyboard => sh.toggle(ActiveShade::Keyboard),
                        IpcCommand::ToggleNotifications => sh.toggle(ActiveShade::Notifications),
                        IpcCommand::ToggleQs => sh.toggle(ActiveShade::QuickSettings),
                        IpcCommand::ToggleLauncher => bm.toggle(ActiveBottom::Launcher),
                        IpcCommand::ToggleWallpapers => bm.toggle(ActiveBottom::Wallpapers),
                        IpcCommand::ToggleSession => bm.toggle(ActiveBottom::Session),
                        IpcCommand::ToggleDock => {
                            dk.cycle_mode();
                        }
                        IpcCommand::SetDockMode(m) => {
                            dk.set_mode(DockMode::from_str(&m));
                        }
                        IpcCommand::TestNotification => {
                            let nh = Arc::clone(&nh);
                            rt_c.spawn(async move {
                                nh.push_local(
                                    "Expressive Shell",
                                    "dialog-information",
                                    "Hello from Rust v2!",
                                    "Native D-Bus notifications & Cairo countdown rings are live.",
                                )
                                .await;
                            });
                        }
                        IpcCommand::CloseShade => {
                            sh.close();
                            bm.close();
                        }
                        IpcCommand::Quit => app_c.quit(),
                    }
                }
            });
        }

        let (pss, rss) = expressive_core::read_self_memory_mib();
        tracing::info!(
            "Expressive Shell v2 ready (side_by_side={side_by_side}) — initial PSS={pss:.1} MiB, RSS={rss:.1} MiB"
        );
    });

    app.run_with_args::<&str>(&[]);
    drop(rt);
    Ok(())
}
