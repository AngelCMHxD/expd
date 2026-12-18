mod cairo_helpers;
mod ipc;
mod media_shade;
mod mini_qs;
mod morph;
mod style;
mod topbar;

use expressive_core::audio_viz;
use expressive_core::config::ShellConfig;
use expressive_core::mpris;
use expressive_core::theme::{self, Palette};
use expressive_core::umbriel;
use gtk4::glib;
use gtk4::prelude::*;
use ipc::IpcCommand;
use libadwaita as adw;
use morph::{ActiveShade, MorphShadeWindow};
use std::cell::{Cell, RefCell};
use std::rc::Rc;

fn main() -> anyhow::Result<()> {
    tracing_subscriber::fmt()
        .with_env_filter(
            tracing_subscriber::EnvFilter::try_from_default_env()
                .unwrap_or_else(|_| tracing_subscriber::EnvFilter::new("info")),
        )
        .init();

    let args: Vec<String> = std::env::args().collect();

    // Fast CLI IPC dispatch (`expressive-shell toggle media`, `toggle qs`, `stats`, `quit`)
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

    // Shared background Tokio runtime for all async Linux plumbing (zero subprocess polling)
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
    let ipc_rx = ipc::spawn_ipc_server(&rt_handle);

    let app = adw::Application::builder()
        .application_id("dev.expressiveshell.v2.poc")
        .flags(gtk4::gio::ApplicationFlags::NON_UNIQUE)
        .build();

    let cfg_rc = Rc::new(RefCell::new(cfg));
    let palette_rx = RefCell::new(Some(palette_rx));
    let umbriel_rx = RefCell::new(Some(umbriel_rx));
    let mpris_rx = RefCell::new(Some(mpris_handle.state_rx));
    let mpris_cmd_tx = mpris_handle.cmd_tx;
    let viz_rx = RefCell::new(Some(viz_handle.spectrum_rx.clone()));
    let viz_handle = Rc::new(viz_handle);
    let ipc_rx = RefCell::new(Some(ipc_rx));

    app.connect_activate(move |app| {
        let palette_rx = palette_rx.borrow_mut().take().expect("single activate");
        let umbriel_rx = umbriel_rx.borrow_mut().take().expect("single activate");
        let mpris_rx = mpris_rx.borrow_mut().take().expect("single activate");
        let viz_rx = viz_rx.borrow_mut().take().expect("single activate");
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
        let bar_slot: Rc<RefCell<Option<Rc<topbar::TopBarWindow>>>> = Rc::new(RefCell::new(None));

        // Build MediaShade view
        let shade_slot_qs = Rc::clone(&shade_slot);
        let media_view = media_shade::MediaShadeView::new(
            initial_palette.primary_rgb,
            mpris_cmd_tx.clone(),
            move || {
                if let Some(sh) = shade_slot_qs.borrow().as_ref() {
                    sh.open_or_morph(ActiveShade::QuickSettings);
                }
            },
        );

        // Build MiniQuickSettings view (with live Dark/Light CSS reload + FFT toggle!)
        let shade_slot_m = Rc::clone(&shade_slot);
        let dark_mode_cb = Rc::clone(&dark_mode);
        let cfg_dark = Rc::clone(&cfg_rc);
        let css_dark = css_provider.clone();
        let shade_dark = Rc::clone(&shade_slot);
        let bar_dark = Rc::clone(&bar_slot);
        let viz_user_cb = Rc::clone(&viz_user_enabled);
        let viz_handle_cb = Rc::clone(&viz_handle);
        let bar_viz_cb = Rc::clone(&bar_slot);

        let qs_view = mini_qs::MiniQsView::new(
            &initial_palette,
            move || {
                if let Some(sh) = shade_slot_m.borrow().as_ref() {
                    sh.open_or_morph(ActiveShade::Media);
                }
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
                if let Some(b) = bar_dark.borrow().as_ref() {
                    b.update_palette(&pal);
                }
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

        // Build Shared Morphing Shade Window (`expressive-shade`)
        let shade_win = MorphShadeWindow::new(
            app,
            motion.clone(),
            side_by_side,
            media_view,
            qs_view,
        );
        *shade_slot.borrow_mut() = Some(Rc::clone(&shade_win));

        // Build TopBar (`expressive-topbar`)
        let sh_m = Rc::clone(&shade_win);
        let sh_q = Rc::clone(&shade_win);
        let topbar = topbar::TopBarWindow::new(
            app,
            &initial_palette,
            motion,
            rt_handle.clone(),
            side_by_side,
            move || sh_m.toggle(ActiveShade::Media),
            move || sh_q.toggle(ActiveShade::QuickSettings),
        );
        *bar_slot.borrow_mut() = Some(Rc::clone(&topbar));

        {
            let tb = Rc::clone(&topbar);
            shade_win.set_on_state_change(move |st| {
                tb.set_active_shade(st);
            });
        }

        topbar.window.present();

        // 1 Hz clock + live PSS/RSS badge refresh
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

        // Bridge `expressive-core` watch channels onto GTK's main loop cleanly (no polling!)
        {
            let mut rx = palette_rx;
            let cfg_c = Rc::clone(&cfg_rc);
            let dark_c = Rc::clone(&dark_mode);
            let css_c = css_provider.clone();
            let tb = Rc::clone(&topbar);
            let sh = Rc::clone(&shade_win);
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
                }
            });
        }

        {
            let mut rx = umbriel_rx;
            let tb = Rc::clone(&topbar);
            glib::spawn_future_local(async move {
                // Apply initial state if already populated
                let initial = rx.borrow().clone();
                if !initial.workspaces.is_empty() {
                    tb.update_workspaces(&initial.workspaces);
                }
                while rx.changed().await.is_ok() {
                    let st = rx.borrow().clone();
                    tb.update_workspaces(&st.workspaces);
                }
            });
        }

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
                    vh.set_active(st.is_playing && viz_en.get());
                    if rx.changed().await.is_err() {
                        break;
                    }
                }
            });
        }

        {
            let mut rx = viz_rx;
            let tb = Rc::clone(&topbar);
            glib::spawn_future_local(async move {
                while rx.changed().await.is_ok() {
                    let spec = *rx.borrow();
                    tb.update_spectrum(spec);
                }
            });
        }

        {
            let sh = Rc::clone(&shade_win);
            let app_c = app.clone();
            glib::spawn_future_local(async move {
                while let Some(cmd) = ipc_rx.recv().await {
                    match cmd {
                        IpcCommand::ToggleMedia => sh.toggle(ActiveShade::Media),
                        IpcCommand::ToggleQs => sh.toggle(ActiveShade::QuickSettings),
                        IpcCommand::CloseShade => sh.close(),
                        IpcCommand::Quit => app_c.quit(),
                    }
                }
            });
        }

        let (pss, rss) = expressive_core::read_self_memory_mib();
        tracing::info!(
            "Expressive Shell v2 PoC ready (side_by_side={side_by_side}) — initial PSS={pss:.1} MiB, RSS={rss:.1} MiB"
        );
    });

    // Pass empty argv to GTK so our custom flags (`--side-by-side`) aren't rejected by GtkApplication
    app.run_with_args::<&str>(&[]);
    drop(rt);
    Ok(())
}
