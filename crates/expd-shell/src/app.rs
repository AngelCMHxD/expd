//! `pop-os/iced` multi-surface daemon skeleton wired to `expd_core::runtime::CoreRuntime`
//! and `expd_ui::ThemeAnimator`. Phase 2–6 views plug directly into this daemon loop.

use crate::platform::{EdgeAnchors, KeyboardFocus, LayerSurfaceSpec, PlatformSurface, SurfaceLayer, SurfaceMargins};
use expd_core::runtime::{CoreCommand, CoreRuntime, CoreSignal};
use expd_core::theme::Palette;
use expd_ui::icons::{IconName, vector_icon};
use expd_ui::theme::{ExpdTheme, ThemeAnimator};
use expd_ui::widgets::{ButtonVariant, m3_button, pill};
use iced::widget::{container, row, text};
use iced::{Alignment, Color, Element, Length, Subscription, Task, Theme, window};
use std::sync::Arc;
use std::time::Instant;
use tracing::info;

#[derive(Debug, Clone)]
pub enum Message {
    IpcCommand(String),
    PaletteUpdated(Arc<Palette>),
    FrameTick(Instant),
    ToggleDarkMode,
    Quit,
}

pub struct ShellApp {
    core: Arc<CoreRuntime>,
    theme_anim: ThemeAnimator,
    topbar_id: window::Id,
}

impl ShellApp {
    pub fn boot(core: Arc<CoreRuntime>) -> (Self, Task<Message>) {
        let palette = core.snapshots.palette.borrow().clone();
        let theme_anim = ThemeAnimator::new(&palette);
        let topbar_id = window::Id::unique();
        let side_by_side = core.side_by_side;

        let open_bar = PlatformSurface::open_layer(LayerSurfaceSpec {
            id: topbar_id,
            namespace: "expd-topbar".to_string(),
            layer: SurfaceLayer::Top,
            anchors: EdgeAnchors {
                top: true,
                bottom: false,
                left: true,
                right: true,
            },
            size: Some((None, Some(36))),
            exclusive_zone: if side_by_side { 0 } else { 36 },
            margins: SurfaceMargins {
                top: if side_by_side { 46 } else { 0 },
                ..Default::default()
            },
            keyboard: KeyboardFocus::None,
        });

        let app = Self {
            core,
            theme_anim,
            topbar_id,
        };
        (app, open_bar)
    }

    pub fn title(&self, _id: window::Id) -> String {
        "expd".to_string()
    }

    pub fn theme(&self, _id: window::Id) -> Theme {
        self.theme_anim.theme().to_iced_theme()
    }

    pub fn style(&self, theme: &Theme) -> iced::theme::Style {
        iced::theme::Style {
            background_color: Color::TRANSPARENT,
            text_color: theme.palette().text,
            icon_color: theme.palette().text,
        }
    }

    pub fn update(&mut self, message: Message) -> Task<Message> {
        match message {
            Message::PaletteUpdated(pal) => {
                self.theme_anim.set_target(&pal, false);
                Task::none()
            }
            Message::FrameTick(now) => {
                self.theme_anim.tick(now);
                Task::none()
            }
            Message::ToggleDarkMode => {
                self.core.dispatch(CoreCommand::ToggleDarkMode);
                Task::none()
            }
            Message::IpcCommand(cmd) => {
                info!("shell: received IPC command: {cmd}");
                match cmd.as_str() {
                    "quit" => return self.update(Message::Quit),
                    "lock" => self.core.dispatch(CoreCommand::SessionLock),
                    _ => {}
                }
                Task::none()
            }
            Message::Quit => {
                info!("shell: shutting down cleanly");
                // Avoid pop-os/iced exit panic when xdg_toplevel windows are open alongside layers.
                std::process::exit(0);
            }
        }
    }

    pub fn view(&self, id: window::Id) -> Element<'_, Message> {
        let ui_theme: ExpdTheme = self.theme_anim.theme();
        let c = ui_theme.colors;
        if id == self.topbar_id {
            let mem = *self.core.snapshots.memory.borrow();
            let left = pill(
                row![
                    vector_icon(IconName::Clock, 14.0, c.primary),
                    text(format!("expd v{} (Phase 1)", env!("CARGO_PKG_VERSION")))
                        .size(ui_theme.typo.label)
                        .color(c.on_surface),
                ]
                .spacing(6)
                .align_y(Alignment::Center),
                &ui_theme,
                None,
            );
            let right = row![
                m3_button(
                    if c.dark_mode { "Dark" } else { "Light" },
                    Some(if c.dark_mode {
                        IconName::Moon
                    } else {
                        IconName::Sun
                    }),
                    ButtonVariant::Tonal,
                    &ui_theme,
                    Some(Message::ToggleDarkMode),
                ),
                pill(
                    text(format!("PSS {:.1} MiB", mem.pss_mib))
                        .size(ui_theme.typo.label)
                        .color(c.on_surface_variant),
                    &ui_theme,
                    None,
                ),
            ]
            .spacing(8)
            .align_y(Alignment::Center);

            container(
                row![
                    left,
                    iced::widget::Space::new().width(Length::Fill),
                    right,
                ]
                .align_y(Alignment::Center)
                .padding([0.0, 14.0]),
            )
            .width(Length::Fill)
            .height(Length::Fill)
            .center_y(Length::Fill)
            .into()
        } else {
            container(iced::widget::Space::new()).into()
        }
    }

    pub fn subscription(&self) -> Subscription<Message> {
        let mut subs = vec![
            Subscription::run_with(CoreSub(0, Arc::clone(&self.core)), palette_stream),
            Subscription::run_with(CoreSub(1, Arc::clone(&self.core)), ipc_stream),
        ];
        if self.theme_anim.is_animating() {
            subs.push(window::frames().map(|(_id, now)| Message::FrameTick(now)));
        }
        Subscription::batch(subs)
    }
}

struct CoreSub(u8, Arc<CoreRuntime>);

impl std::hash::Hash for CoreSub {
    fn hash<H: std::hash::Hasher>(&self, state: &mut H) {
        self.0.hash(state);
    }
}

fn palette_stream(sub: &CoreSub) -> impl iced::futures::Stream<Item = Message> + use<> {
    let rx = sub.1.snapshots.palette.clone();
    iced::futures::stream::unfold(rx, |mut rx| async move {
        rx.changed().await.ok()?;
        let pal = rx.borrow_and_update().clone();
        Some((Message::PaletteUpdated(pal), rx))
    })
}

fn ipc_stream(sub: &CoreSub) -> impl iced::futures::Stream<Item = Message> + use<> {
    let rx = sub.1.subscribe_signals();
    iced::futures::stream::unfold(rx, |mut rx| async move {
        loop {
            match rx.recv().await {
                Ok(CoreSignal::IpcCommand(cmd)) => {
                    return Some((Message::IpcCommand(cmd), rx));
                }
                Ok(_) => continue,
                Err(tokio::sync::broadcast::error::RecvError::Lagged(_)) => continue,
                Err(tokio::sync::broadcast::error::RecvError::Closed) => return None,
            }
        }
    })
}

pub fn run_daemon(side_by_side: bool) -> anyhow::Result<()> {
    let rt = tokio::runtime::Builder::new_multi_thread()
        .enable_all()
        .build()?;
    let core = CoreRuntime::start(rt.handle().clone(), side_by_side);

    iced::daemon(
        move || ShellApp::boot(Arc::clone(&core)),
        ShellApp::update,
        ShellApp::view,
    )
    .title(ShellApp::title)
    .theme(ShellApp::theme)
    .style(ShellApp::style)
    .subscription(ShellApp::subscription)
    .run()?;

    drop(rt);
    Ok(())
}
