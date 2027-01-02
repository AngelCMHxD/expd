//! QuickSettings M3 Expressive tiles (`wide_tile`, `split_tile`, `compact_tile`) and
//! `smooth_pill_button` matching `v2.1.0` `WideTile.qml`, `SplitTile.qml`, and `HeaderIconBtn`:
//! - Smooth `160ms` hover color transitions (never an abrupt instant snap!)
//! - Smooth `SPATIAL_DEFAULT` radius morph (`active ? 18 : 29` / `20 : 31` / icon `12 : 22`)
//! - Smooth `SPATIAL_FAST` press squish (`0.96` / `0.97`, icon circle `1.05` hover / `0.90` press)
//! - Exact `SplitTile` hit/hover areas: hovering the body smoothly highlights the ENTIRE rounded
//!   pill with zero vertical seam, while hovering the `44×44` icon circle smoothly highlights ONLY
//!   the icon circle
//! - Native single-line `cosmic-text` ellipsizing (`…`) + `with_layer` clipping so long labels or
//!   SSIDs NEVER overflow out of a tile
//! - `0%` idle CPU when animations settle

use crate::icons::{IconName, vector_icon};
use crate::motion::{EFFECTS_FAST, MotionScale, SPATIAL_DEFAULT, SPATIAL_FAST, Spring};
use crate::theme::{ExpdTheme, lerp_color, with_alpha};
use crate::{UiInteractionEvent, emit_ui_interaction};
use iced::advanced::layout::{Layout, Limits, Node};
use iced::advanced::renderer::{self, Quad};
use iced::advanced::widget::{Operation, Tree, Widget, tree};
use iced::advanced::{Clipboard, Shell};
use iced::widget::{column, text};
use iced::{
    Background, Border, Color, Element, Event, Length, Point, Rectangle, Shadow, Size,
    Transformation, mouse, window,
};
use std::time::{Duration, Instant};

fn elided_line<'a>(
    s: impl Into<String>,
    size: f32,
    font: iced::Font,
    color: Color,
) -> iced::widget::Text<'a> {
    text(s.into())
        .size(size)
        .font(font)
        .color(color)
        .width(Length::Fill)
        .wrapping(text::Wrapping::Glyph)
        .ellipsize(iced::advanced::text::Ellipsize::End(
            iced::advanced::text::EllipsizeHeightLimit::Lines(1),
        ))
}

// ───────────────────── Stateful Animated Wide / Compact Tile ─────────────────────

struct SimpleTileState {
    hovered: bool,
    pressed: bool,
    hover_spring: Spring,
    radius_spring: Spring,
    scale_spring: Spring,
    initialized: bool,
    last_frame: Option<Instant>,
}

impl Default for SimpleTileState {
    fn default() -> Self {
        Self {
            hovered: false,
            pressed: false,
            hover_spring: Spring::new_normalized(0.0, EFFECTS_FAST),
            radius_spring: Spring::new(29.0, SPATIAL_DEFAULT),
            scale_spring: Spring::new_normalized(1.0, SPATIAL_FAST),
            initialized: false,
            last_frame: None,
        }
    }
}

impl SimpleTileState {
    fn is_moving(&self) -> bool {
        !self.hover_spring.is_settled()
            || !self.radius_spring.is_settled()
            || !self.scale_spring.is_settled()
    }
}

struct AnimatedTile<'a, Message> {
    icon: Element<'a, Message>,
    text_col: Option<Element<'a, Message>>,
    active: bool,
    bg_rest: Color,
    bg_hover: Color,
    target_radius: f32,
    height: f32,
    pad_left: f32,
    pad_right: f32,
    on_toggle: Message,
    on_menu: Option<Message>,
}

impl<'a, Message: Clone + 'a> Widget<Message, iced::Theme, iced::Renderer>
    for AnimatedTile<'a, Message>
{
    fn tag(&self) -> tree::Tag {
        tree::Tag::of::<SimpleTileState>()
    }

    fn state(&self) -> tree::State {
        tree::State::new(SimpleTileState::default())
    }

    fn children(&self) -> Vec<Tree> {
        let mut out = vec![Tree::new(&self.icon)];
        if let Some(t) = &self.text_col {
            out.push(Tree::new(t));
        }
        out
    }

    fn diff(&mut self, tree: &mut Tree) {
        if let Some(t) = &mut self.text_col {
            tree.diff_children(&mut [&mut self.icon, t]);
        } else {
            tree.diff_children(std::slice::from_mut(&mut self.icon));
        }
    }

    fn size(&self) -> Size<Length> {
        Size::new(Length::Fill, Length::Fixed(self.height))
    }

    fn layout(&mut self, tree: &mut Tree, renderer: &iced::Renderer, limits: &Limits) -> Node {
        let state = tree.state.downcast_mut::<SimpleTileState>();
        if !state.initialized {
            state.radius_spring.snap(self.target_radius);
            state.initialized = true;
        } else if (state.radius_spring.target() - self.target_radius).abs() > 0.1 {
            state.radius_spring.set_target(self.target_radius);
        }

        let sz = limits.resolve(Length::Fill, Length::Fixed(self.height), Size::new(160.0, self.height));
        let icon_limits = Limits::new(Size::ZERO, Size::new(24.0, 24.0));
        let mut icon_node =
            self.icon
                .as_widget_mut()
                .layout(&mut tree.children[0], renderer, &icon_limits);
        let isz = icon_node.size();

        if let Some(t) = &mut self.text_col {
            let ix = self.pad_left;
            let iy = (sz.height - isz.height) * 0.5;
            icon_node.move_to_mut(Point::new(ix, iy));

            let tx = ix + isz.width + 11.0;
            let tw = (sz.width - tx - self.pad_right).max(16.0);
            let t_limits = Limits::new(Size::new(tw, 0.0), Size::new(tw, sz.height - 8.0));
            let mut t_node = t
                .as_widget_mut()
                .layout(&mut tree.children[1], renderer, &t_limits);
            let th = t_node.size().height;
            t_node.move_to_mut(Point::new(tx, (sz.height - th) * 0.5));
            Node::with_children(sz, vec![icon_node, t_node])
        } else {
            icon_node.move_to_mut(Point::new(
                (sz.width - isz.width) * 0.5,
                (sz.height - isz.height) * 0.5,
            ));
            Node::with_children(sz, vec![icon_node])
        }
    }

    fn update(
        &mut self,
        tree: &mut Tree,
        event: &Event,
        layout: Layout<'_>,
        cursor: mouse::Cursor,
        _renderer: &iced::Renderer,
        _clipboard: &mut dyn Clipboard,
        shell: &mut Shell<'_, Message>,
        _viewport: &Rectangle,
    ) {
        let state = tree.state.downcast_mut::<SimpleTileState>();
        let bounds = layout.bounds();
        let over = cursor.is_over(bounds);

        if over != state.hovered {
            state.hovered = over;
            state.hover_spring.set_target(if over { 1.0 } else { 0.0 });
            if !over {
                state.pressed = false;
                state.scale_spring.set_target(1.0);
            }
            shell.request_redraw();
        }

        match event {
            Event::Mouse(mouse::Event::ButtonPressed(mouse::Button::Left)) if over => {
                state.pressed = true;
                state.scale_spring.set_target(0.96);
                shell.capture_event();
                shell.request_redraw();
            }
            Event::Mouse(mouse::Event::ButtonReleased(mouse::Button::Left)) if state.pressed => {
                state.pressed = false;
                state.scale_spring.set_target(1.0);
                if over {
                    emit_ui_interaction(UiInteractionEvent::Toggle(!self.active));
                    shell.publish(self.on_toggle.clone());
                }
                shell.capture_event();
                shell.request_redraw();
            }
            Event::Mouse(mouse::Event::ButtonPressed(mouse::Button::Right)) if over => {
                if let Some(menu) = &self.on_menu {
                    emit_ui_interaction(UiInteractionEvent::TileClick);
                    shell.publish(menu.clone());
                    shell.capture_event();
                }
            }
            Event::Mouse(mouse::Event::CursorLeft) => {
                if state.hovered || state.pressed {
                    state.hovered = false;
                    state.pressed = false;
                    state.hover_spring.set_target(0.0);
                    state.scale_spring.set_target(1.0);
                    shell.request_redraw();
                }
            }
            Event::Window(window::Event::RedrawRequested(now)) => {
                if state.is_moving() {
                    let dt = match state.last_frame {
                        Some(prev) => {
                            let el = now.saturating_duration_since(prev);
                            if el < Duration::from_millis(2) {
                                shell.request_redraw();
                                return;
                            }
                            el.as_secs_f32().min(0.05)
                        }
                        None => 1.0 / 60.0,
                    };
                    state.last_frame = Some(*now);
                    let ms = MotionScale::default();
                    let a = state.hover_spring.step(dt, ms);
                    let b = state.radius_spring.step(dt, ms);
                    let c = state.scale_spring.step(dt, ms);
                    if a || b || c {
                        shell.request_redraw();
                    } else {
                        state.last_frame = None;
                    }
                } else {
                    state.last_frame = None;
                }
            }
            _ => {
                if state.is_moving() {
                    shell.request_redraw();
                }
            }
        }
    }

    fn mouse_interaction(
        &self,
        _tree: &Tree,
        layout: Layout<'_>,
        cursor: mouse::Cursor,
        _viewport: &Rectangle,
        _renderer: &iced::Renderer,
    ) -> mouse::Interaction {
        if cursor.is_over(layout.bounds()) {
            mouse::Interaction::Pointer
        } else {
            mouse::Interaction::default()
        }
    }

    fn operate(
        &mut self,
        _tree: &mut Tree,
        _layout: Layout<'_>,
        _renderer: &iced::Renderer,
        _operation: &mut dyn Operation,
    ) {
    }

    fn draw(
        &self,
        tree: &Tree,
        renderer: &mut iced::Renderer,
        theme: &iced::Theme,
        style: &renderer::Style,
        layout: Layout<'_>,
        cursor: mouse::Cursor,
        viewport: &Rectangle,
    ) {
        use iced::advanced::Renderer as _;

        let state = tree.state.downcast_ref::<SimpleTileState>();
        let bounds = layout.bounds();
        let ht = state.hover_spring.value().clamp(0.0, 1.0);
        let radius = state.radius_spring.value().clamp(8.0, bounds.height * 0.5);
        let scale = state.scale_spring.value().clamp(0.90, 1.06);
        let fill = lerp_color(self.bg_rest, self.bg_hover, ht);

        let draw_inner = |renderer: &mut iced::Renderer| {
            renderer.fill_quad(
                Quad {
                    bounds,
                    border: Border {
                        radius: radius.into(),
                        ..Default::default()
                    },
                    shadow: Shadow::default(),
                    snap: true,
                },
                Background::Color(fill),
            );

            let mut children = layout.children();
            let icon_layout = children.next().unwrap();
            self.icon.as_widget().draw(
                &tree.children[0],
                renderer,
                theme,
                style,
                icon_layout,
                cursor,
                viewport,
            );
            if let (Some(t), Some(t_layout)) = (&self.text_col, children.next()) {
                let clip = t_layout.bounds().intersection(viewport).unwrap_or(t_layout.bounds());
                renderer.with_layer(clip, |renderer| {
                    t.as_widget().draw(
                        &tree.children[1],
                        renderer,
                        theme,
                        style,
                        t_layout,
                        cursor,
                        &clip,
                    );
                });
            }
        };

        if (scale - 1.0).abs() > 0.002 {
            let cx = bounds.center_x();
            let cy = bounds.center_y();
            let tx = Transformation::translate(cx, cy)
                * Transformation::scale(scale)
                * Transformation::translate(-cx, -cy);
            renderer.with_transformation(tx, draw_inner);
        } else {
            draw_inner(renderer);
        }
    }
}

/// Exact `v2.1.0` `WideTile` (`h=58`, smooth radius morph `18 <-> 29`, smooth hover & press squish).
pub fn wide_tile<'a, Message: Clone + 'a>(
    icon: IconName,
    title: impl Into<String>,
    subtitle: impl Into<String>,
    active: bool,
    theme: &ExpdTheme,
    on_toggle: Message,
) -> Element<'a, Message> {
    let c = theme.colors;
    let bg_rest = if active {
        c.primary
    } else {
        c.surface_container_high
    };
    let bg_hover = if active {
        lerp_color(c.primary, c.on_primary, 0.08)
    } else {
        c.surface_container_highest
    };
    let fg = if active { c.on_primary } else { c.on_surface };
    let sub_fg = if active {
        with_alpha(c.on_primary, 0.78)
    } else {
        c.on_surface_variant
    };

    let sub = subtitle.into();
    let mut text_col =
        column![elided_line(title, 12.0, theme.font_sans_semibold, fg)].spacing(0);
    if !sub.is_empty() {
        text_col = text_col.push(elided_line(sub, 10.0, theme.font_sans, sub_fg));
    }

    Element::new(AnimatedTile {
        icon: vector_icon(icon, 18.0, fg).into(),
        text_col: Some(text_col.width(Length::Fill).into()),
        active,
        bg_rest,
        bg_hover,
        target_radius: if active { 18.0 } else { 29.0 },
        height: 58.0,
        pad_left: 16.0,
        pad_right: 14.0,
        on_toggle,
        on_menu: None,
    })
}

/// Compact `1×1` QuickSettings tile (`h=58`, smooth radius morph `18 <-> 29`, smooth hover & press).
pub fn compact_tile<'a, Message: Clone + 'a>(
    icon: IconName,
    active: bool,
    theme: &ExpdTheme,
    on_toggle: Message,
    on_menu: Option<Message>,
) -> Element<'a, Message> {
    let c = theme.colors;
    let bg_rest = if active {
        c.primary
    } else {
        c.surface_container_high
    };
    let bg_hover = if active {
        lerp_color(c.primary, c.on_primary, 0.08)
    } else {
        c.surface_container_highest
    };
    let fg = if active { c.on_primary } else { c.on_surface };

    Element::new(AnimatedTile {
        icon: vector_icon(icon, 19.0, fg).into(),
        text_col: None,
        active,
        bg_rest,
        bg_hover,
        target_radius: if active { 18.0 } else { 29.0 },
        height: 58.0,
        pad_left: 0.0,
        pad_right: 0.0,
        on_toggle,
        on_menu,
    })
}

// ───────────────────── Stateful Animated SplitTile (Exact v2.1.0) ─────────────────────

struct SplitTileState {
    body_hovered: bool,
    icon_hovered: bool,
    pressed_icon: bool,
    pressed_body: bool,
    body_hover_s: Spring,
    icon_hover_s: Spring,
    tile_radius_s: Spring,
    icon_radius_s: Spring,
    tile_scale_s: Spring,
    icon_scale_s: Spring,
    initialized: bool,
    last_frame: Option<Instant>,
}

impl Default for SplitTileState {
    fn default() -> Self {
        Self {
            body_hovered: false,
            icon_hovered: false,
            pressed_icon: false,
            pressed_body: false,
            body_hover_s: Spring::new_normalized(0.0, EFFECTS_FAST),
            icon_hover_s: Spring::new_normalized(0.0, EFFECTS_FAST),
            tile_radius_s: Spring::new(29.0, SPATIAL_DEFAULT),
            icon_radius_s: Spring::new(21.0, SPATIAL_DEFAULT),
            tile_scale_s: Spring::new_normalized(1.0, SPATIAL_FAST),
            icon_scale_s: Spring::new_normalized(1.0, SPATIAL_FAST),
            initialized: false,
            last_frame: None,
        }
    }
}

impl SplitTileState {
    fn is_moving(&self) -> bool {
        !self.body_hover_s.is_settled()
            || !self.icon_hover_s.is_settled()
            || !self.tile_radius_s.is_settled()
            || !self.icon_radius_s.is_settled()
            || !self.tile_scale_s.is_settled()
            || !self.icon_scale_s.is_settled()
    }
}

struct AnimatedSplitTile<'a, Message> {
    icon_rest: Element<'a, Message>,
    icon_hover_el: Element<'a, Message>,
    text_col: Element<'a, Message>,
    chevron: Element<'a, Message>,
    active: bool,
    bg_rest: Color,
    bg_hover: Color,
    icon_bg_rest: Color,
    icon_bg_hover: Color,
    target_tile_radius: f32,
    target_icon_radius: f32,
    on_toggle: Message,
    on_menu: Message,
}

impl<'a, Message> AnimatedSplitTile<'a, Message> {
    fn icon_bounds(tile_bounds: Rectangle) -> Rectangle {
        let icon_sz = 42.0_f32;
        Rectangle::new(
            Point::new(
                tile_bounds.x + 8.0,
                tile_bounds.y + (tile_bounds.height - icon_sz) * 0.5,
            ),
            Size::new(icon_sz, icon_sz),
        )
    }
}

impl<'a, Message: Clone + 'a> Widget<Message, iced::Theme, iced::Renderer>
    for AnimatedSplitTile<'a, Message>
{
    fn tag(&self) -> tree::Tag {
        tree::Tag::of::<SplitTileState>()
    }

    fn state(&self) -> tree::State {
        tree::State::new(SplitTileState::default())
    }

    fn children(&self) -> Vec<Tree> {
        vec![
            Tree::new(&self.icon_rest),
            Tree::new(&self.icon_hover_el),
            Tree::new(&self.text_col),
            Tree::new(&self.chevron),
        ]
    }

    fn diff(&mut self, tree: &mut Tree) {
        tree.diff_children(&mut [
            &mut self.icon_rest,
            &mut self.icon_hover_el,
            &mut self.text_col,
            &mut self.chevron,
        ]);
    }

    fn size(&self) -> Size<Length> {
        Size::new(Length::Fill, Length::Fixed(58.0))
    }

    fn layout(&mut self, tree: &mut Tree, renderer: &iced::Renderer, limits: &Limits) -> Node {
        let state = tree.state.downcast_mut::<SplitTileState>();
        if !state.initialized {
            state.tile_radius_s.snap(self.target_tile_radius);
            state.icon_radius_s.snap(self.target_icon_radius);
            state.initialized = true;
        } else {
            if (state.tile_radius_s.target() - self.target_tile_radius).abs() > 0.1 {
                state.tile_radius_s.set_target(self.target_tile_radius);
            }
            if (state.icon_radius_s.target() - self.target_icon_radius).abs() > 0.1 {
                state.icon_radius_s.set_target(self.target_icon_radius);
            }
        }

        let sz = limits.resolve(Length::Fill, Length::Fixed(58.0), Size::new(168.0, 58.0));
        let icon_box = Self::icon_bounds(Rectangle::new(Point::ORIGIN, sz));

        let icon_limits = Limits::new(Size::ZERO, Size::new(22.0, 22.0));
        let mut ir_node =
            self.icon_rest
                .as_widget_mut()
                .layout(&mut tree.children[0], renderer, &icon_limits);
        ir_node.move_to_mut(Point::new(
            icon_box.x + (icon_box.width - ir_node.size().width) * 0.5,
            icon_box.y + (icon_box.height - ir_node.size().height) * 0.5,
        ));

        let mut ih_node =
            self.icon_hover_el
                .as_widget_mut()
                .layout(&mut tree.children[1], renderer, &icon_limits);
        ih_node.move_to_mut(Point::new(
            icon_box.x + (icon_box.width - ih_node.size().width) * 0.5,
            icon_box.y + (icon_box.height - ih_node.size().height) * 0.5,
        ));

        let chev_limits = Limits::new(Size::ZERO, Size::new(16.0, 16.0));
        let mut chev_node =
            self.chevron
                .as_widget_mut()
                .layout(&mut tree.children[3], renderer, &chev_limits);
        let chev_x = (sz.width - 12.0 - chev_node.size().width).max(0.0);
        chev_node.move_to_mut(Point::new(
            chev_x,
            (sz.height - chev_node.size().height) * 0.5,
        ));

        let tx = icon_box.x + icon_box.width + 10.0;
        let tw = (chev_x - tx - 6.0).max(16.0);
        let t_limits = Limits::new(Size::new(tw, 0.0), Size::new(tw, sz.height - 8.0));
        let mut t_node =
            self.text_col
                .as_widget_mut()
                .layout(&mut tree.children[2], renderer, &t_limits);
        t_node.move_to_mut(Point::new(tx, (sz.height - t_node.size().height) * 0.5));

        Node::with_children(sz, vec![ir_node, ih_node, t_node, chev_node])
    }

    fn update(
        &mut self,
        tree: &mut Tree,
        event: &Event,
        layout: Layout<'_>,
        cursor: mouse::Cursor,
        _renderer: &iced::Renderer,
        _clipboard: &mut dyn Clipboard,
        shell: &mut Shell<'_, Message>,
        _viewport: &Rectangle,
    ) {
        let state = tree.state.downcast_mut::<SplitTileState>();
        let bounds = layout.bounds();
        let icon_box = Self::icon_bounds(bounds);
        let over_tile = cursor.is_over(bounds);
        let over_icon = over_tile && cursor.is_over(icon_box);
        let over_body = over_tile && !over_icon;

        if over_body != state.body_hovered {
            state.body_hovered = over_body;
            state
                .body_hover_s
                .set_target(if over_body { 1.0 } else { 0.0 });
            shell.request_redraw();
        }
        if over_icon != state.icon_hovered {
            state.icon_hovered = over_icon;
            state
                .icon_hover_s
                .set_target(if over_icon { 1.0 } else { 0.0 });
            if !state.pressed_icon {
                state
                    .icon_scale_s
                    .set_target(if over_icon { 1.05 } else { 1.0 });
            }
            shell.request_redraw();
        }

        match event {
            Event::Mouse(mouse::Event::ButtonPressed(mouse::Button::Left)) if over_tile => {
                if over_icon {
                    state.pressed_icon = true;
                    state.icon_scale_s.set_target(0.90);
                } else {
                    state.pressed_body = true;
                }
                state.tile_scale_s.set_target(0.97);
                shell.capture_event();
                shell.request_redraw();
            }
            Event::Mouse(mouse::Event::ButtonReleased(mouse::Button::Left))
                if state.pressed_icon || state.pressed_body =>
            {
                let was_icon = state.pressed_icon;
                let was_body = state.pressed_body;
                state.pressed_icon = false;
                state.pressed_body = false;
                state.tile_scale_s.set_target(1.0);
                state
                    .icon_scale_s
                    .set_target(if over_icon { 1.05 } else { 1.0 });
                if was_icon && over_icon {
                    emit_ui_interaction(UiInteractionEvent::Toggle(!self.active));
                    shell.publish(self.on_toggle.clone());
                } else if was_body && over_tile {
                    emit_ui_interaction(UiInteractionEvent::TileClick);
                    shell.publish(self.on_menu.clone());
                }
                shell.capture_event();
                shell.request_redraw();
            }
            Event::Mouse(mouse::Event::CursorLeft) => {
                if state.body_hovered
                    || state.icon_hovered
                    || state.pressed_icon
                    || state.pressed_body
                {
                    state.body_hovered = false;
                    state.icon_hovered = false;
                    state.pressed_icon = false;
                    state.pressed_body = false;
                    state.body_hover_s.set_target(0.0);
                    state.icon_hover_s.set_target(0.0);
                    state.tile_scale_s.set_target(1.0);
                    state.icon_scale_s.set_target(1.0);
                    shell.request_redraw();
                }
            }
            Event::Window(window::Event::RedrawRequested(now)) => {
                if state.is_moving() {
                    let dt = match state.last_frame {
                        Some(prev) => {
                            let el = now.saturating_duration_since(prev);
                            if el < Duration::from_millis(2) {
                                shell.request_redraw();
                                return;
                            }
                            el.as_secs_f32().min(0.05)
                        }
                        None => 1.0 / 60.0,
                    };
                    state.last_frame = Some(*now);
                    let ms = MotionScale::default();
                    let m1 = state.body_hover_s.step(dt, ms);
                    let m2 = state.icon_hover_s.step(dt, ms);
                    let m3 = state.tile_radius_s.step(dt, ms);
                    let m4 = state.icon_radius_s.step(dt, ms);
                    let m5 = state.tile_scale_s.step(dt, ms);
                    let m6 = state.icon_scale_s.step(dt, ms);
                    if m1 || m2 || m3 || m4 || m5 || m6 {
                        shell.request_redraw();
                    } else {
                        state.last_frame = None;
                    }
                } else {
                    state.last_frame = None;
                }
            }
            _ => {
                if state.is_moving() {
                    shell.request_redraw();
                }
            }
        }
    }

    fn mouse_interaction(
        &self,
        _tree: &Tree,
        layout: Layout<'_>,
        cursor: mouse::Cursor,
        _viewport: &Rectangle,
        _renderer: &iced::Renderer,
    ) -> mouse::Interaction {
        if cursor.is_over(layout.bounds()) {
            mouse::Interaction::Pointer
        } else {
            mouse::Interaction::default()
        }
    }

    fn operate(
        &mut self,
        _tree: &mut Tree,
        _layout: Layout<'_>,
        _renderer: &iced::Renderer,
        _operation: &mut dyn Operation,
    ) {
    }

    fn draw(
        &self,
        tree: &Tree,
        renderer: &mut iced::Renderer,
        theme: &iced::Theme,
        style: &renderer::Style,
        layout: Layout<'_>,
        cursor: mouse::Cursor,
        viewport: &Rectangle,
    ) {
        use iced::advanced::Renderer as _;

        let state = tree.state.downcast_ref::<SplitTileState>();
        let bounds = layout.bounds();
        let icon_box = Self::icon_bounds(bounds);
        let bht = state.body_hover_s.value().clamp(0.0, 1.0);
        let iht = state.icon_hover_s.value().clamp(0.0, 1.0);
        let tile_r = state.tile_radius_s.value().clamp(8.0, bounds.height * 0.5);
        let icon_r = state.icon_radius_s.value().clamp(8.0, icon_box.height * 0.5);
        let tile_sc = state.tile_scale_s.value().clamp(0.92, 1.05);
        let icon_sc = state.icon_scale_s.value().clamp(0.86, 1.08);

        let tile_fill = lerp_color(self.bg_rest, self.bg_hover, bht);
        let icon_fill = lerp_color(self.icon_bg_rest, self.icon_bg_hover, iht);

        let draw_all = |renderer: &mut iced::Renderer| {
            // Full rounded pill background (ZERO vertical seam!)
            renderer.fill_quad(
                Quad {
                    bounds,
                    border: Border {
                        radius: tile_r.into(),
                        ..Default::default()
                    },
                    shadow: Shadow::default(),
                    snap: true,
                },
                Background::Color(tile_fill),
            );

            let mut children = layout.children();
            let ir_layout = children.next().unwrap();
            let ih_layout = children.next().unwrap();
            let t_layout = children.next().unwrap();
            let chev_layout = children.next().unwrap();

            // Left 42×42 icon circle/squircle with independent hover scale & color
            let draw_icon_circle = |renderer: &mut iced::Renderer| {
                renderer.fill_quad(
                    Quad {
                        bounds: icon_box,
                        border: Border {
                            radius: icon_r.into(),
                            ..Default::default()
                        },
                        shadow: Shadow::default(),
                        snap: true,
                    },
                    Background::Color(icon_fill),
                );
                if iht > 0.5 {
                    self.icon_hover_el.as_widget().draw(
                        &tree.children[1],
                        renderer,
                        theme,
                        style,
                        ih_layout,
                        cursor,
                        viewport,
                    );
                } else {
                    self.icon_rest.as_widget().draw(
                        &tree.children[0],
                        renderer,
                        theme,
                        style,
                        ir_layout,
                        cursor,
                        viewport,
                    );
                }
            };

            if (icon_sc - 1.0).abs() > 0.002 {
                let icx = icon_box.center_x();
                let icy = icon_box.center_y();
                let itx = Transformation::translate(icx, icy)
                    * Transformation::scale(icon_sc)
                    * Transformation::translate(-icx, -icy);
                renderer.with_transformation(itx, draw_icon_circle);
            } else {
                draw_icon_circle(renderer);
            }

            // Clipped & ellipsized text column
            let clip = t_layout
                .bounds()
                .intersection(viewport)
                .unwrap_or(t_layout.bounds());
            renderer.with_layer(clip, |renderer| {
                self.text_col.as_widget().draw(
                    &tree.children[2],
                    renderer,
                    theme,
                    style,
                    t_layout,
                    cursor,
                    &clip,
                );
            });

            // Right chevron
            self.chevron.as_widget().draw(
                &tree.children[3],
                renderer,
                theme,
                style,
                chev_layout,
                cursor,
                viewport,
            );
        };

        if (tile_sc - 1.0).abs() > 0.002 {
            let cx = bounds.center_x();
            let cy = bounds.center_y();
            let tx = Transformation::translate(cx, cy)
                * Transformation::scale(tile_sc)
                * Transformation::translate(-cx, -cy);
            renderer.with_transformation(tx, draw_all);
        } else {
            draw_all(renderer);
        }
    }
}

/// Exact `v2.1.0` `SplitTile`: unified rounded pill with smooth whole-pill body hover,
/// independent `42×42` icon squircle toggle, vertical centering, and clipped single-line ellipsis.
pub fn split_tile<'a, Message: Clone + 'a>(
    icon: IconName,
    title: impl Into<String>,
    subtitle: impl Into<String>,
    active: bool,
    theme: &ExpdTheme,
    on_toggle: Message,
    on_menu: Message,
) -> Element<'a, Message> {
    let c = theme.colors;
    let bg_rest = if active {
        c.primary_container
    } else {
        c.surface_container_high
    };
    let bg_hover = if active {
        lerp_color(c.primary_container, c.on_primary_container, 0.06)
    } else {
        c.surface_container_highest
    };
    let fg = if active {
        c.on_primary_container
    } else {
        c.on_surface
    };
    let sub_fg = if active {
        with_alpha(c.on_primary_container, 0.78)
    } else {
        c.on_surface_variant
    };
    let chev_fg = if active {
        with_alpha(c.on_primary_container, 0.72)
    } else {
        c.on_surface_variant
    };
    let icon_bg_rest = if active {
        with_alpha(c.primary, 0.24)
    } else {
        c.surface_container_highest
    };
    let icon_bg_hover = if active { c.primary } else { c.outline_variant };
    let icon_fg_hover = if active { c.on_primary } else { c.on_surface };

    let sub = subtitle.into();
    let mut text_col =
        column![elided_line(title, 12.0, theme.font_sans_semibold, fg)].spacing(1);
    if !sub.is_empty() {
        text_col = text_col.push(elided_line(sub, 10.0, theme.font_sans, sub_fg));
    }

    Element::new(AnimatedSplitTile {
        icon_rest: vector_icon(icon, 19.0, fg).into(),
        icon_hover_el: vector_icon(icon, 19.0, icon_fg_hover).into(),
        text_col: text_col.width(Length::Fill).into(),
        chevron: vector_icon(IconName::ChevronRight, 13.0, chev_fg).into(),
        active,
        bg_rest,
        bg_hover,
        icon_bg_rest,
        icon_bg_hover,
        target_tile_radius: if active { 20.0 } else { 29.0 },
        target_icon_radius: if active { 12.0 } else { 21.0 },
        on_toggle,
        on_menu,
    })
}

// ───────────────────── Smooth Animated Header / Action Pill Button ─────────────────────

struct PillBtnState {
    hovered: bool,
    pressed: bool,
    hover_s: Spring,
    scale_s: Spring,
    last_frame: Option<Instant>,
}

impl Default for PillBtnState {
    fn default() -> Self {
        Self {
            hovered: false,
            pressed: false,
            hover_s: Spring::new_normalized(0.0, EFFECTS_FAST),
            scale_s: Spring::new_normalized(1.0, SPATIAL_FAST),
            last_frame: None,
        }
    }
}

impl PillBtnState {
    fn is_moving(&self) -> bool {
        !self.hover_s.is_settled() || !self.scale_s.is_settled()
    }
}

struct SmoothPillBtn<'a, Message> {
    content: Element<'a, Message>,
    width: Length,
    height: f32,
    pad_x: f32,
    radius: f32,
    bg_rest: Color,
    bg_hover: Color,
    on_press: Message,
}

impl<'a, Message: Clone + 'a> Widget<Message, iced::Theme, iced::Renderer>
    for SmoothPillBtn<'a, Message>
{
    fn tag(&self) -> tree::Tag {
        tree::Tag::of::<PillBtnState>()
    }

    fn state(&self) -> tree::State {
        tree::State::new(PillBtnState::default())
    }

    fn children(&self) -> Vec<Tree> {
        vec![Tree::new(&self.content)]
    }

    fn diff(&mut self, tree: &mut Tree) {
        tree.diff_children(std::slice::from_mut(&mut self.content));
    }

    fn size(&self) -> Size<Length> {
        Size::new(self.width, Length::Fixed(self.height))
    }

    fn layout(&mut self, tree: &mut Tree, renderer: &iced::Renderer, limits: &Limits) -> Node {
        let inner_max_w = (limits.max().width - self.pad_x * 2.0).max(0.0);
        let child_limits = Limits::new(Size::ZERO, Size::new(inner_max_w, self.height));
        let mut child_node =
            self.content
                .as_widget_mut()
                .layout(&mut tree.children[0], renderer, &child_limits);
        let csz = child_node.size();
        let natural = Size::new(csz.width + self.pad_x * 2.0, self.height);
        let sz = limits.resolve(self.width, Length::Fixed(self.height), natural);
        child_node.move_to_mut(Point::new(
            (sz.width - csz.width) * 0.5,
            (sz.height - csz.height) * 0.5,
        ));
        Node::with_children(sz, vec![child_node])
    }

    fn update(
        &mut self,
        tree: &mut Tree,
        event: &Event,
        layout: Layout<'_>,
        cursor: mouse::Cursor,
        _renderer: &iced::Renderer,
        _clipboard: &mut dyn Clipboard,
        shell: &mut Shell<'_, Message>,
        _viewport: &Rectangle,
    ) {
        let state = tree.state.downcast_mut::<PillBtnState>();
        let over = cursor.is_over(layout.bounds());

        if over != state.hovered {
            state.hovered = over;
            state.hover_s.set_target(if over { 1.0 } else { 0.0 });
            if !over {
                state.pressed = false;
                state.scale_s.set_target(1.0);
            }
            shell.request_redraw();
        }

        match event {
            Event::Mouse(mouse::Event::ButtonPressed(mouse::Button::Left)) if over => {
                state.pressed = true;
                state.scale_s.set_target(0.90);
                shell.capture_event();
                shell.request_redraw();
            }
            Event::Mouse(mouse::Event::ButtonReleased(mouse::Button::Left)) if state.pressed => {
                state.pressed = false;
                state.scale_s.set_target(1.0);
                if over {
                    emit_ui_interaction(UiInteractionEvent::TileClick);
                    shell.publish(self.on_press.clone());
                }
                shell.capture_event();
                shell.request_redraw();
            }
            Event::Mouse(mouse::Event::CursorLeft) => {
                if state.hovered || state.pressed {
                    state.hovered = false;
                    state.pressed = false;
                    state.hover_s.set_target(0.0);
                    state.scale_s.set_target(1.0);
                    shell.request_redraw();
                }
            }
            Event::Window(window::Event::RedrawRequested(now)) => {
                if state.is_moving() {
                    let dt = match state.last_frame {
                        Some(prev) => {
                            let el = now.saturating_duration_since(prev);
                            if el < Duration::from_millis(2) {
                                shell.request_redraw();
                                return;
                            }
                            el.as_secs_f32().min(0.05)
                        }
                        None => 1.0 / 60.0,
                    };
                    state.last_frame = Some(*now);
                    let ms = MotionScale::default();
                    let a = state.hover_s.step(dt, ms);
                    let b = state.scale_s.step(dt, ms);
                    if a || b {
                        shell.request_redraw();
                    } else {
                        state.last_frame = None;
                    }
                } else {
                    state.last_frame = None;
                }
            }
            _ => {
                if state.is_moving() {
                    shell.request_redraw();
                }
            }
        }
    }

    fn mouse_interaction(
        &self,
        _tree: &Tree,
        layout: Layout<'_>,
        cursor: mouse::Cursor,
        _viewport: &Rectangle,
        _renderer: &iced::Renderer,
    ) -> mouse::Interaction {
        if cursor.is_over(layout.bounds()) {
            mouse::Interaction::Pointer
        } else {
            mouse::Interaction::default()
        }
    }

    fn operate(
        &mut self,
        _tree: &mut Tree,
        _layout: Layout<'_>,
        _renderer: &iced::Renderer,
        _operation: &mut dyn Operation,
    ) {
    }

    fn draw(
        &self,
        tree: &Tree,
        renderer: &mut iced::Renderer,
        theme: &iced::Theme,
        style: &renderer::Style,
        layout: Layout<'_>,
        cursor: mouse::Cursor,
        viewport: &Rectangle,
    ) {
        use iced::advanced::Renderer as _;

        let state = tree.state.downcast_ref::<PillBtnState>();
        let bounds = layout.bounds();
        let ht = state.hover_s.value().clamp(0.0, 1.0);
        let sc = state.scale_s.value().clamp(0.86, 1.06);
        let fill = lerp_color(self.bg_rest, self.bg_hover, ht);
        let child_layout = layout.children().next().unwrap();

        let draw_fn = |renderer: &mut iced::Renderer| {
            if fill.a > 0.005 {
                renderer.fill_quad(
                    Quad {
                        bounds,
                        border: Border {
                            radius: self.radius.into(),
                            ..Default::default()
                        },
                        shadow: Shadow::default(),
                        snap: true,
                    },
                    Background::Color(fill),
                );
            }
            self.content.as_widget().draw(
                &tree.children[0],
                renderer,
                theme,
                style,
                child_layout,
                cursor,
                viewport,
            );
        };

        if (sc - 1.0).abs() > 0.002 {
            let cx = bounds.center_x();
            let cy = bounds.center_y();
            let tx = Transformation::translate(cx, cy)
                * Transformation::scale(sc)
                * Transformation::translate(-cx, -cy);
            renderer.with_transformation(tx, draw_fn);
        } else {
            draw_fn(renderer);
        }
    }
}

/// Smoothly animated circular or pill button (`160ms` hover fade + spring press squish,
/// dead-center content).
pub fn smooth_pill_button<'a, Message: Clone + 'a>(
    content: impl Into<Element<'a, Message>>,
    width: Length,
    height: f32,
    pad_x: f32,
    bg_rest: Color,
    bg_hover: Color,
    on_press: Message,
) -> Element<'a, Message> {
    smooth_rounded_button(
        content,
        width,
        height,
        pad_x,
        height * 0.5,
        bg_rest,
        bg_hover,
        on_press,
    )
}

/// Smoothly animated rounded button with an explicit corner radius (e.g. concentric menu rows).
#[allow(clippy::too_many_arguments)]
pub fn smooth_rounded_button<'a, Message: Clone + 'a>(
    content: impl Into<Element<'a, Message>>,
    width: Length,
    height: f32,
    pad_x: f32,
    radius: f32,
    bg_rest: Color,
    bg_hover: Color,
    on_press: Message,
) -> Element<'a, Message> {
    Element::new(SmoothPillBtn {
        content: content.into(),
        width,
        height,
        pad_x,
        radius,
        bg_rest,
        bg_hover,
        on_press,
    })
}


