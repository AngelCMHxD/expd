//! Exact `v2.1.0` `MediaShadeContent` (`396×194`) and `MediaVolumeShadeContent` (`276px`):
//! - Full-bleed cover-cropped album art + 3-stop tonal scrim + multi-wave `SparkleRipple`
//! - Player selector dropdown + Audio Mixer shortcut (morphs into `QuickSettings(Audio)`)
//! - Clickable title (`MediaFocusPlayer`), morphing `64×50` white Play/Pause button (`r: 18 <-> 25`)
//! - Android 17 `SquigglySeekBar` with live sine wave while playing
//! - Right-click `MediaVolumeShade` with multi-signal PipeWire stream matcher & MPRIS fallback

use expd_core::audio::{AppAudioStream, AudioState};
use expd_core::mpris::MediaState;
use expd_ui::icons::{AppIconCache, IconName, ResolvedIcon, vector_icon};
use expd_ui::motion::{EFFECTS_FAST, MotionScale, SPATIAL_DEFAULT, Spring};
use expd_ui::theme::{ExpdTheme, with_alpha};
use expd_ui::widgets::{SparkleWave, a17_slider, sparkle_ripple};
use iced::gradient::Linear;
use iced::widget::{Space, button, column, container, image, mouse_area, row, stack, svg, text};
use iced::{Alignment, Background, Border, Color, ContentFit, Element, Length, Radians, mouse};
use std::cell::RefCell;
use std::time::Instant;

#[derive(Debug, Clone)]
pub enum MediaShadeMessage {
    TogglePlay,
    Prev,
    Next,
    SeekFraction(f32),
    TogglePlayerMenu,
    SelectPlayer(String),
    FocusPlayer,
    OpenAudioMixer,
    SetAppVolume(f32),
    ToggleAppMute,
    ScrollAppVolume(f32),
}

pub struct MediaShadeState {
    pub player_menu_open: bool,
    pub waves: Vec<SparkleWave>,
    wave_seq: u64,
    pub wave_amp: Spring,
    pub wave_phase: f32,
    pub saved_mpris_vol: f64,
    /// Smoothly interpolated & spring-animated seek progress (`0.0..=1.0`).
    pub seek_spring: Spring,
    seek_initialized: bool,
    last_track_key: String,
    anchor_pos_sec: f64,
    anchor_time: Option<Instant>,
    /// Short grace after a user seek so stale MPRIS snapshots don't yank the thumb back.
    user_seek_until: Option<Instant>,
}

impl Default for MediaShadeState {
    fn default() -> Self {
        Self {
            player_menu_open: false,
            waves: Vec::new(),
            wave_seq: 1,
            wave_amp: Spring::new_normalized(0.0, EFFECTS_FAST),
            wave_phase: 0.0,
            saved_mpris_vol: 0.5,
            seek_spring: Spring::new_normalized(0.0, SPATIAL_DEFAULT),
            seek_initialized: false,
            last_track_key: String::new(),
            anchor_pos_sec: 0.0,
            anchor_time: None,
            user_seek_until: None,
        }
    }
}

impl MediaShadeState {
    pub fn spawn_ripple(&mut self) {
        self.wave_seq = self.wave_seq.wrapping_add(1);
        self.waves.push(SparkleWave::spawn((0.84, 0.56), self.wave_seq));
    }

    pub fn on_user_seek(&mut self, frac: f32, length_sec: f64) {
        let f = frac.clamp(0.0, 1.0);
        let now = Instant::now();
        self.seek_spring.set_target(f);
        self.seek_initialized = true;
        self.anchor_pos_sec = f as f64 * length_sec.max(0.0);
        self.anchor_time = Some(now);
        self.user_seek_until = Some(now + std::time::Duration::from_millis(450));
    }

    pub fn sync_from_media(&mut self, media: &MediaState, snap: bool) {
        let now = Instant::now();
        let track_key = format!("{}|{}|{}", media.bus_name, media.track_id, media.title);
        let track_changed = track_key != self.last_track_key;
        if track_changed {
            self.last_track_key = track_key;
            self.user_seek_until = None;
        }

        if self.user_seek_until.is_some_and(|t| now < t) {
            return;
        }

        self.anchor_pos_sec = media.position_sec;
        self.anchor_time = Some(now);
        let target = media.progress() as f32;
        if snap || !self.seek_initialized {
            self.seek_spring.snap(target);
            self.seek_initialized = true;
        } else {
            self.seek_spring.set_target(target);
        }
    }

    pub fn is_animating(&self, playing: bool) -> bool {
        !self.waves.is_empty()
            || !self.wave_amp.is_settled()
            || !self.seek_spring.is_settled()
            || playing
    }

    pub fn tick(&mut self, now: Instant, dt: f32, media: &MediaState, scale: MotionScale) {
        let playing = media.is_playing;
        self.waves.retain(|w| w.is_alive(now));
        self.wave_amp.set_target(if playing { 1.0 } else { 0.0 });
        self.wave_amp.step(dt, scale);
        if playing {
            // 1400ms full cycle
            self.wave_phase = (self.wave_phase + dt * (std::f32::consts::TAU / 1.4))
                % std::f32::consts::TAU;
            // Continuously advance playback progress between 1s MPRIS polls!
            if media.length_sec > 0.0 {
                let elapsed = self
                    .anchor_time
                    .map(|t| now.saturating_duration_since(t).as_secs_f64())
                    .unwrap_or(0.0);
                let live_frac = ((self.anchor_pos_sec + elapsed) / media.length_sec).clamp(0.0, 1.0)
                    as f32;
                if !self.seek_initialized {
                    self.seek_spring.snap(live_frac);
                    self.seek_initialized = true;
                } else {
                    self.seek_spring.set_target(live_frac);
                }
            }
        }
        self.seek_spring.step(dt, scale);
    }
}

// ───────────────────── Multi-Signal PipeWire Stream Matcher ─────────────────────

const BROWSER_FAMILIES: [&str; 8] = [
    "firefox", "chromium", "chrome", "brave", "vivaldi", "zen", "helium", "librewolf",
];

fn normalize_token(s: &str) -> String {
    s.trim()
        .to_ascii_lowercase()
        .trim_end_matches(".desktop")
        .to_string()
}

/// Scores PipeWire `app_streams` against the active MPRIS player using the exact `v2.1.0`
/// multi-signal rubric (PID +120, desktop_entry/app_id +90/+65, player_name +70/+45,
/// bus token +55/+35, title/media_name +40, browser family +20).
pub fn match_player_stream<'a>(
    media: &MediaState,
    streams: &'a [AppAudioStream],
) -> Option<&'a AppAudioStream> {
    if !media.has_player() || streams.is_empty() {
        return None;
    }

    let de = normalize_token(&media.desktop_entry);
    let pname = normalize_token(&media.player_name);
    let title = media.title.trim().to_ascii_lowercase();
    let bus_tok = media
        .bus_name
        .strip_prefix("org.mpris.MediaPlayer2.")
        .unwrap_or("")
        .split('.')
        .next()
        .unwrap_or("")
        .to_ascii_lowercase();
    let ignore_bus = bus_tok.is_empty() || bus_tok == "plasma-browser-integration";

    let mut best: Option<(i32, &'a AppAudioStream)> = None;

    for st in streams {
        let mut score = 0i32;
        let s_app = normalize_token(&st.app_id);
        let s_bin = normalize_token(&st.binary);
        let s_name = normalize_token(&st.name);
        let s_media = st.media_name.trim().to_ascii_lowercase();

        if media.pid > 0 && st.pid == media.pid {
            score += 120;
        }
        if !de.is_empty() {
            if s_app == de || s_bin == de || s_name == de {
                score += 90;
            } else if (!s_app.is_empty() && (s_app.contains(&de) || de.contains(&s_app)))
                || (!s_bin.is_empty() && (s_bin.contains(&de) || de.contains(&s_bin)))
            {
                score += 65;
            }
        }
        if !pname.is_empty() {
            if s_name == pname || s_bin == pname || s_app == pname {
                score += 70;
            } else if s_name.contains(&pname) || s_bin.contains(&pname) || s_app.contains(&pname) {
                score += 45;
            }
        }
        if !ignore_bus {
            if s_bin == bus_tok || s_name == bus_tok || s_app == bus_tok {
                score += 55;
            } else if s_bin.contains(&bus_tok) || s_name.contains(&bus_tok) {
                score += 35;
            }
        }
        if !title.is_empty() && !s_media.is_empty() && (s_media.contains(&title) || title.contains(&s_media)) {
            score += 40;
        }
        if score == 0 {
            let p_browser = BROWSER_FAMILIES
                .iter()
                .find(|&&b| de.contains(b) || pname.contains(b) || bus_tok.contains(b));
            if let Some(&fam) = p_browser
                && (s_bin.contains(fam) || s_name.contains(fam) || s_app.contains(fam))
            {
                score += 20;
            }
        }

        if score > 0 && best.is_none_or(|(bs, _)| score > bs) {
            best = Some((score, st));
        }
    }

    best.map(|(_, s)| s)
}

fn render_small_app_icon<'a>(
    key: &str,
    size: f32,
    fallback_color: Color,
    icon_cache: &RefCell<AppIconCache>,
) -> Element<'a, MediaShadeMessage> {
    if !key.is_empty() {
        let mut cache = icon_cache.borrow_mut();
        match cache.resolve(key) {
            ResolvedIcon::Raster(h) => {
                return image(h)
                    .width(Length::Fixed(size))
                    .height(Length::Fixed(size))
                    .content_fit(ContentFit::Contain)
                    .into();
            }
            ResolvedIcon::Svg(h) => {
                return svg(h)
                    .width(Length::Fixed(size))
                    .height(Length::Fixed(size))
                    .into();
            }
            ResolvedIcon::Missing => {}
        }
    }
    vector_icon(IconName::Music, size - 3.0, fallback_color).into()
}

// ───────────────────── Full Media Shade (396×194) ─────────────────────

pub fn view_media<'a>(
    state: &'a MediaShadeState,
    media: &'a MediaState,
    icon_cache: &RefCell<AppIconCache>,
    theme: &ExpdTheme,
    opacity: f32,
) -> Element<'a, MediaShadeMessage> {
    let op = opacity.clamp(0.0, 1.0);
    let c = theme.colors;
    let has_player = media.has_player();
    let has_art = !media.local_art_path.is_empty()
        && std::path::Path::new(&media.local_art_path).is_file();
    let player_key = if !media.desktop_entry.is_empty() {
        media.desktop_entry.as_str()
    } else {
        media.player_name.as_str()
    };

    // 1. Backdrop layers:
    //    - Inset the album art 1px with concentric r=27 so `image.wgsl`'s 0.5px AA tail stays
    //      strictly inside the r=28 dark scrim + 1px border (zero bright un-scrimmed corner halo!).
    //    - Draw the 3-stop tonal scrim AND the 1px white@0.16 border together in one single-pass
    //      `quad/gradient.wgsl` SDF so straight edges and curved corners match 100% uniformly!
    let mut backdrop = stack![];
    if has_art {
        backdrop = backdrop.push(
            container(
                image(image::Handle::from_path(&media.local_art_path))
                    .width(Length::Fill)
                    .height(Length::Fill)
                    .content_fit(ContentFit::Cover)
                    .border_radius(27.0)
                    .opacity(op),
            )
            .padding(1.0)
            .width(Length::Fill)
            .height(Length::Fill),
        );
    }

    let scrim_grad = if has_art {
        Linear::new(Radians(std::f32::consts::PI))
            .add_stop(0.0, Color::from_rgba(0.06, 0.05, 0.12, 0.42 * op))
            .add_stop(0.55, Color::from_rgba(0.05, 0.04, 0.10, 0.62 * op))
            .add_stop(1.0, Color::from_rgba(0.04, 0.03, 0.08, 0.82 * op))
    } else {
        Linear::new(Radians(std::f32::consts::PI))
            .add_stop(0.0, with_alpha(c.primary_container, 0.55 * op))
            .add_stop(0.55, with_alpha(c.surface_container_high, 0.85 * op))
            .add_stop(1.0, with_alpha(c.surface_container, 0.96 * op))
    };

    backdrop = backdrop.push(
        container(Space::new().width(Length::Fill).height(Length::Fill)).style(move |_| {
            container::Style {
                background: Some(Background::Gradient(iced::Gradient::Linear(scrim_grad))),
                border: Border {
                    color: Color::from_rgba(1.0, 1.0, 1.0, 0.16 * op),
                    width: 1.0,
                    radius: 28.0.into(),
                },
                ..Default::default()
            }
        }),
    );

    if !state.waves.is_empty() {
        backdrop = backdrop.push(
            container(sparkle_ripple(&state.waves, Instant::now(), c.primary, 27.0))
                .padding(1.0)
                .width(Length::Fill)
                .height(Length::Fill),
        );
    }

    // 2. Top row: Player selector pill + Audio Mixer pill
    let white_op = Color::from_rgba(1.0, 1.0, 1.0, op);
    let player_btn = button(
        container(
            row![
                render_small_app_icon(player_key, 18.0, white_op, icon_cache),
                vector_icon(
                    if state.player_menu_open {
                        IconName::ChevronUp
                    } else {
                        IconName::ChevronDown
                    },
                    12.0,
                    Color::from_rgba(1.0, 1.0, 1.0, 0.82 * op),
                ),
            ]
            .spacing(4)
            .align_y(Alignment::Center),
        )
        .height(Length::Fill)
        .center_y(Length::Fill),
    )
    .height(Length::Fixed(30.0))
    .padding([0.0, 9.0])
    .style(move |_, status| {
        let bg = if state.player_menu_open {
            Color::from_rgba(1.0, 1.0, 1.0, 0.24 * op)
        } else if matches!(status, button::Status::Hovered | button::Status::Pressed) {
            Color::from_rgba(1.0, 1.0, 1.0, 0.16 * op)
        } else {
            Color::from_rgba(0.0, 0.0, 0.0, 0.22 * op)
        };
        button::Style {
            background: Some(Background::Color(bg)),
            text_color: white_op,
            border: Border {
                color: Color::from_rgba(
                    1.0,
                    1.0,
                    1.0,
                    if state.player_menu_open { 0.45 } else { 0.18 } * op,
                ),
                width: 1.0,
                radius: 15.0.into(),
            },
            ..Default::default()
        }
    })
    .on_press(MediaShadeMessage::TogglePlayerMenu);

    let mixer_btn = button(
        container(vector_icon(IconName::VolumeHigh, 15.0, white_op))
            .center_x(Length::Fill)
            .center_y(Length::Fill),
    )
    .width(Length::Fixed(42.0))
    .height(Length::Fixed(30.0))
    .padding(0)
    .style(move |_, status| {
        let bg = match status {
            button::Status::Hovered | button::Status::Pressed => {
                Color::from_rgba(1.0, 1.0, 1.0, 0.18 * op)
            }
            _ => Color::from_rgba(0.0, 0.0, 0.0, 0.24 * op),
        };
        button::Style {
            background: Some(Background::Color(bg)),
            text_color: white_op,
            border: Border {
                color: Color::from_rgba(1.0, 1.0, 1.0, 0.48 * op),
                width: 1.2,
                radius: 15.0.into(),
            },
            ..Default::default()
        }
    })
    .on_press(MediaShadeMessage::OpenAudioMixer);

    let top_row = row![player_btn, Space::new().width(Length::Fill), mixer_btn]
        .align_y(Alignment::Center);

    // 3. Middle row: Clickable title & artist + 64×50 morphing Play/Pause button
    let title_str = if media.title.is_empty() {
        "No media playing"
    } else {
        media.title.as_str()
    };
    let title_btn = button(
        text(title_str)
            .size(16.0)
            .font(theme.font_sans_bold)
            .color(white_op)
            .width(Length::Fill)
            .wrapping(text::Wrapping::Glyph)
            .ellipsize(iced::advanced::text::Ellipsize::End(
                iced::advanced::text::EllipsizeHeightLimit::Lines(1),
            )),
    )
    .width(Length::Fill)
    .padding(0)
    .style(move |_, _| button::Style {
        background: None,
        text_color: white_op,
        ..Default::default()
    });
    let title_el: Element<'_, MediaShadeMessage> = if has_player {
        title_btn.on_press(MediaShadeMessage::FocusPlayer).into()
    } else {
        title_btn.into()
    };

    let mut meta_col = column![title_el].spacing(3).width(Length::Fill);
    if !media.artist.is_empty() {
        meta_col = meta_col.push(
            text(media.artist.as_str())
                .size(13.0)
                .font(theme.font_sans_medium)
                .color(Color::from_rgba(1.0, 1.0, 1.0, 0.84 * op))
                .width(Length::Fill)
                .wrapping(text::Wrapping::Glyph)
                .ellipsize(iced::advanced::text::Ellipsize::End(
                    iced::advanced::text::EllipsizeHeightLimit::Lines(1),
                )),
        );
    }

    let play_radius = if media.is_playing { 18.0 } else { 25.0 };
    let play_fg = with_alpha(Color::from_rgb8(0x1B, 0x16, 0x30), op);
    let play_btn = button(
        container(vector_icon(
            if media.is_playing {
                IconName::Pause
            } else {
                IconName::Play
            },
            22.0,
            play_fg,
        ))
        .center_x(Length::Fill)
        .center_y(Length::Fill),
    )
    .width(Length::Fixed(64.0))
    .height(Length::Fixed(50.0))
    .padding(0)
    .style(move |_, status| {
        let bg = match status {
            button::Status::Pressed => Color::from_rgba(1.0, 1.0, 1.0, 0.88 * op),
            _ => white_op,
        };
        button::Style {
            background: Some(Background::Color(bg)),
            text_color: play_fg,
            border: Border {
                radius: play_radius.into(),
                ..Default::default()
            },
            ..Default::default()
        }
    })
    .on_press(MediaShadeMessage::TogglePlay);

    let mid_row = row![meta_col, play_btn]
        .spacing(14)
        .align_y(Alignment::Center);

    // 4. Bottom row: Prev + SquigglySeekBar + Next
    let transport_btn = |icon: IconName, enabled: bool, msg: MediaShadeMessage| {
        let b = button(
            container(vector_icon(
                icon,
                16.0,
                Color::from_rgba(1.0, 1.0, 1.0, (if enabled { 0.95 } else { 0.35 }) * op),
            ))
            .center_x(Length::Fill)
            .center_y(Length::Fill),
        )
        .width(Length::Fixed(32.0))
        .height(Length::Fixed(32.0))
        .padding(0)
        .style(move |_, status| {
            let bg = match status {
                button::Status::Hovered | button::Status::Pressed => {
                    Color::from_rgba(1.0, 1.0, 1.0, 0.16 * op)
                }
                _ => Color::TRANSPARENT,
            };
            button::Style {
                background: Some(Background::Color(bg)),
                text_color: white_op,
                border: Border {
                    radius: 16.0.into(),
                    ..Default::default()
                },
                ..Default::default()
            }
        });
        if enabled { b.on_press(msg) } else { b }
    };

    let seek_bar: Element<'_, MediaShadeMessage> = iced::widget::Canvas::new(
        expd_ui::widgets::SquigglySeekBar::new(
            if state.seek_initialized {
                state.seek_spring.value().clamp(0.0, 1.0)
            } else {
                media.progress() as f32
            },
            state.wave_amp.value(),
            state.wave_phase,
            has_player && media.can_seek,
            MediaShadeMessage::SeekFraction,
        )
        .colors(white_op, Color::from_rgba(1.0, 1.0, 1.0, 0.34 * op)),
    )
    .width(Length::Fill)
    .height(Length::Fixed(24.0))
    .into();

    let bot_row = row![
        transport_btn(
            IconName::SkipPrev,
            has_player && media.can_go_previous,
            MediaShadeMessage::Prev
        ),
        seek_bar,
        transport_btn(
            IconName::SkipNext,
            has_player && media.can_go_next,
            MediaShadeMessage::Next
        ),
    ]
    .spacing(8)
    .align_y(Alignment::Center);

    let content = container(
        column![
            top_row,
            Space::new().height(Length::Fill),
            mid_row,
            Space::new().height(10.0),
            bot_row,
        ]
        .width(Length::Fill)
        .height(Length::Fill),
    )
    .padding(iced::Padding {
        top: 16.0,
        right: 18.0,
        bottom: 14.0,
        left: 18.0,
    })
    .width(Length::Fill)
    .height(Length::Fill);

    let mut layered = stack![backdrop, content];

    // Optional player dropdown overlay
    if state.player_menu_open && !media.players.is_empty() {
        let mut p_col = column![].spacing(3).width(Length::Fixed(220.0));
        for p in &media.players {
            let active = p.bus_name == media.bus_name;
            let p_label = if !p.player_name.is_empty() {
                p.player_name.as_str()
            } else {
                p.bus_name.as_str()
            };
            let p_key = if !p.desktop_entry.is_empty() {
                p.desktop_entry.as_str()
            } else {
                p.player_name.as_str()
            };
            p_col = p_col.push(
                button(
                    row![
                        render_small_app_icon(p_key, 15.0, c.on_surface, icon_cache),
                        text(p_label)
                            .size(12.0)
                            .font(if active {
                                theme.font_sans_semibold
                            } else {
                                theme.font_sans
                            })
                            .color(if active {
                                c.on_primary_container
                            } else {
                                c.on_surface
                            })
                            .wrapping(text::Wrapping::None)
                            .width(Length::Fill),
                    ]
                    .spacing(8)
                    .align_y(Alignment::Center),
                )
                .width(Length::Fill)
                .padding([6.0, 10.0])
                .style(move |_, status| {
                    let bg = if active {
                        c.primary_container
                    } else if matches!(status, button::Status::Hovered | button::Status::Pressed) {
                        c.surface_container_highest
                    } else {
                        Color::TRANSPARENT
                    };
                    button::Style {
                        background: Some(Background::Color(bg)),
                        text_color: if active {
                            c.on_primary_container
                        } else {
                            c.on_surface
                        },
                        border: Border {
                            radius: 10.0.into(),
                            ..Default::default()
                        },
                        ..Default::default()
                    }
                })
                .on_press(MediaShadeMessage::SelectPlayer(p.bus_name.clone())),
            );
        }

        layered = layered.push(
            container(
                container(p_col).padding(6.0).style(move |_| container::Style {
                    background: Some(Background::Color(with_alpha(c.surface_container_high, 0.96))),
                    border: Border {
                        color: c.glass_border(),
                        width: 1.0,
                        radius: 16.0.into(),
                    },
                    ..Default::default()
                }),
            )
            .padding(iced::Padding {
                top: 50.0,
                right: 0.0,
                bottom: 0.0,
                left: 18.0,
            }),
        );
    }

    container(layered)
        .width(Length::Fill)
        .height(Length::Fixed(194.0))
        .into()
}

// ───────────────────── Right-Click App Volume Popup (276px) ─────────────────────

pub fn view_media_volume<'a>(
    media: &'a MediaState,
    audio: &'a AudioState,
    icon_cache: &RefCell<AppIconCache>,
    theme: &ExpdTheme,
) -> Element<'a, MediaShadeMessage> {
    let c = theme.colors;
    let matched = match_player_stream(media, &audio.app_streams);
    let mpris_vol = media.volume;
    let can_control = matched.is_some() || mpris_vol.is_some();

    let (cur_vol, is_muted, app_label) = if let Some(st) = matched {
        let lbl = if !st.name.is_empty() {
            st.name.clone()
        } else if !media.player_name.is_empty() {
            media.player_name.clone()
        } else {
            "Media".into()
        };
        (st.volume, st.muted, lbl)
    } else if let Some(mv) = mpris_vol {
        let lbl = if !media.player_name.is_empty() {
            media.player_name.clone()
        } else {
            "Media".into()
        };
        (mv, mv <= 0.005, lbl)
    } else {
        (
            0.0,
            false,
            if !media.player_name.is_empty() {
                media.player_name.clone()
            } else {
                "Media".into()
            },
        )
    };

    let vol_max = if cur_vol > 1.02 { 1.5_f32 } else { 1.0_f32 };
    let player_key = if !media.desktop_entry.is_empty() {
        media.desktop_entry.as_str()
    } else {
        media.player_name.as_str()
    };

    let mut hdr = row![
        render_small_app_icon(player_key, 16.0, c.primary, icon_cache),
        text(app_label)
            .size(12.0)
            .font(theme.font_sans_semibold)
            .color(c.on_surface)
            .wrapping(text::Wrapping::None)
            .width(Length::Fill),
    ]
    .spacing(8)
    .align_y(Alignment::Center);

    if can_control {
        let pct_str = if is_muted {
            "Muted".to_string()
        } else {
            format!("{}%", (cur_vol * 100.0).round() as i32)
        };
        hdr = hdr.push(
            text(pct_str)
                .size(11.0)
                .font(theme.font_mono)
                .color(if is_muted { c.error } else { c.primary }),
        );
    }

    let mut col = column![hdr].spacing(8).width(Length::Fill);

    if can_control {
        let vol_icon = if is_muted || cur_vol <= 0.005 {
            IconName::VolumeMute
        } else if cur_vol < 0.45 {
            IconName::VolumeLow
        } else {
            IconName::VolumeHigh
        };
        let slider = a17_slider(
            vol_icon,
            cur_vol as f32,
            0.0..=vol_max,
            is_muted,
            theme,
            MediaShadeMessage::SetAppVolume,
        );
        let mute_fg = if is_muted { c.on_error() } else { c.on_surface };
        let mute_btn = button(
            container(vector_icon(vol_icon, 15.0, mute_fg))
                .center_x(Length::Fill)
                .center_y(Length::Fill),
        )
        .width(Length::Fixed(34.0))
        .height(Length::Fixed(34.0))
        .padding(0)
        .style(move |_, status| {
            let bg = if is_muted {
                c.error
            } else if matches!(status, button::Status::Hovered | button::Status::Pressed) {
                c.surface_container_highest
            } else {
                c.surface_container_high
            };
            button::Style {
                background: Some(Background::Color(bg)),
                text_color: mute_fg,
                border: Border {
                    radius: 17.0.into(),
                    ..Default::default()
                },
                ..Default::default()
            }
        })
        .on_press(MediaShadeMessage::ToggleAppMute);

        col = col.push(row![slider, mute_btn].spacing(8).align_y(Alignment::Center));
    } else {
        col = col.push(
            text("No active audio stream for this player")
                .size(11.0)
                .font(theme.font_sans)
                .color(c.on_surface_variant),
        );
    }

    let body: Element<'_, MediaShadeMessage> = col.into();
    if can_control {
        mouse_area(body)
            .on_scroll(|delta| match delta {
                mouse::ScrollDelta::Lines { y, .. } | mouse::ScrollDelta::Pixels { y, .. } => {
                    MediaShadeMessage::ScrollAppVolume(if y > 0.0 { 0.05 } else { -0.05 })
                }
            })
            .into()
    } else {
        body
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn matches_player_stream_by_pid_and_name() {
        let mut media = MediaState::default();
        media.bus_name = "org.mpris.MediaPlayer2.spotify".into();
        media.player_name = "Spotify".into();
        media.desktop_entry = "spotify".into();
        media.title = "Track".into();
        media.pid = 4242;

        let streams = vec![
            AppAudioStream {
                index: 1,
                name: "Firefox".into(),
                binary: "firefox".into(),
                app_id: "firefox".into(),
                media_name: "Video".into(),
                pid: 1111,
                volume: 0.5,
                muted: false,
            },
            AppAudioStream {
                index: 2,
                name: "Spotify".into(),
                binary: "spotify".into(),
                app_id: "spotify".into(),
                media_name: "Track".into(),
                pid: 4242,
                volume: 0.8,
                muted: false,
            },
        ];

        let matched = match_player_stream(&media, &streams).expect("should match spotify");
        assert_eq!(matched.index, 2);
    }
}
