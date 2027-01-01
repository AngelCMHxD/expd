//! Interactive Android 17 Quick Settings tile editor widgets matching `v2.1.0`
//! `QsEditTilesPage.qml`:
//! - [`tile_editor_grid`]: 4-column greedy-packed active tile grid with click-to-select,
//!   drag-to-reorder with live spring-animated reflow, A17 right-edge pill resize handle
//!   (`1×1 <-> 2×1`), double-click resize toggle, and spring-animated container height.
//! - [`available_tile_button`]: `48×48` squircle/circle tile with smooth press squish,
//!   radius morph, dimmed active state, overhanging `20×20` primary `"+"` badge, and
//!   centered single-line ellipsized label.

use crate::icons::{IconName, vector_icon};
use crate::motion::{EFFECTS_FAST, MotionScale, SPATIAL_FAST, Spring, SpringPreset};
use crate::theme::{ExpdTheme, lerp_color, with_alpha};
use crate::{UiInteractionEvent, emit_ui_interaction};
use iced::advanced::layout::{Layout, Limits, Node};
use iced::advanced::renderer::{self, Quad};
use iced::advanced::widget::{Operation, Tree, Widget, tree};
use iced::advanced::{Clipboard, Shell};
use iced::widget::text;
use iced::{
    Background, Border, Color, Element, Event, Length, Point, Rectangle, Shadow, Size,
    Transformation, Vector, mouse, window,
};
use std::collections::HashMap;
use std::time::{Duration, Instant};

const COLS: u8 = 4;
const GRID_PAD: f32 = 10.0;
const GRID_GAP: f32 = 8.0;
const ROW_H: f32 = 58.0;
const DRAG_THRESHOLD_PX: f32 = 7.0;
const SWAP_COOLDOWN: Duration = Duration::from_millis(35);
const DOUBLE_CLICK_WINDOW: Duration = Duration::from_millis(320);

/// Snappy spatial spring matching QML `Motion.spatialSpring` with `damping: 0.72`.
const REFLOW_SPRING: SpringPreset = SpringPreset {
    stiffness: 460.0,
    damping: 31.0,
};

#[derive(Debug, Clone)]
pub struct TileEditorItem {
    pub id: String,
    pub label: String,
    pub icon: IconName,
    pub span: u8,
}

#[derive(Debug, Clone, Copy)]
struct PackedSlot {
    target_x: f32,
    target_y: f32,
    target_w: f32,
}

struct TileAnim {
    x: Spring,
    y: Spring,
    w: Spring,
    scale: Spring,
    hover: Spring,
}

impl TileAnim {
    fn new(x: f32, y: f32, w: f32, pop_in: bool) -> Self {
        let mut scale = Spring::new_normalized(if pop_in { 0.86 } else { 1.0 }, SPATIAL_FAST);
        scale.set_target(1.0);
        Self {
            x: Spring::new(x, REFLOW_SPRING),
            y: Spring::new(y, REFLOW_SPRING),
            w: Spring::new(w, REFLOW_SPRING),
            scale,
            hover: Spring::new_normalized(0.0, EFFECTS_FAST),
        }
    }

    fn is_moving(&self) -> bool {
        !self.x.is_settled()
            || !self.y.is_settled()
            || !self.w.is_settled()
            || !self.scale.is_settled()
            || !self.hover.is_settled()
    }
}

struct PressedTile {
    id: String,
    start_p: Point,
    grab_offset: Vector,
    drag_pointer: Point,
    active_drag: bool,
}

struct ResizingTile {
    id: String,
    start_x: f32,
    start_span: u8,
}

struct TileEditorState {
    anims: HashMap<String, TileAnim>,
    box_h: Spring,
    initialized: bool,
    hovered_tile: Option<String>,
    hovered_handle: bool,
    handle_h: Spring,
    pressed: Option<PressedTile>,
    resizing: Option<ResizingTile>,
    last_click: Option<(String, Instant)>,
    last_swap: Option<Instant>,
    last_frame: Option<Instant>,
    // Drop-target slot hint while dragging a tile
    drop_x: Spring,
    drop_y: Spring,
    drop_w: Spring,
    drop_op: Spring,
    drop_active: bool,
    // Cached geometry from last layout for hit-testing
    inner_w: f32,
    col_w: f32,
    slots: Vec<PackedSlot>,
}

impl Default for TileEditorState {
    fn default() -> Self {
        Self {
            anims: HashMap::new(),
            box_h: Spring::new(ROW_H + GRID_PAD * 2.0, REFLOW_SPRING),
            initialized: false,
            hovered_tile: None,
            hovered_handle: false,
            handle_h: Spring::new(16.0, EFFECTS_FAST),
            pressed: None,
            resizing: None,
            last_click: None,
            last_swap: None,
            last_frame: None,
            drop_x: Spring::new(0.0, REFLOW_SPRING),
            drop_y: Spring::new(0.0, REFLOW_SPRING),
            drop_w: Spring::new(74.0, REFLOW_SPRING),
            drop_op: Spring::new_normalized(0.0, EFFECTS_FAST),
            drop_active: false,
            inner_w: 320.0,
            col_w: 74.0,
            slots: Vec::new(),
        }
    }
}

impl TileEditorState {
    fn is_animating(&self) -> bool {
        !self.box_h.is_settled()
            || !self.handle_h.is_settled()
            || !self.drop_x.is_settled()
            || !self.drop_y.is_settled()
            || !self.drop_w.is_settled()
            || !self.drop_op.is_settled()
            || self.anims.values().any(TileAnim::is_moving)
    }

    fn dragged_id(&self) -> Option<&str> {
        self.pressed
            .as_ref()
            .filter(|p| p.active_drag)
            .map(|p| p.id.as_str())
    }
}

pub struct TileEditorGrid<'a, Message> {
    items: Vec<TileEditorItem>,
    selected_id: Option<String>,
    theme: ExpdTheme,
    children: Vec<Element<'a, Message>>,
    on_select: Box<dyn Fn(String) -> Message + 'a>,
    on_drag_start: Box<dyn Fn() -> Message + 'a>,
    on_reorder: Box<dyn Fn(String, usize) -> Message + 'a>,
    on_drag_end: Box<dyn Fn() -> Message + 'a>,
    on_set_span: Box<dyn Fn(String, u8) -> Message + 'a>,
}

pub fn tile_editor_grid<'a, Message: Clone + 'a>(
    items: Vec<TileEditorItem>,
    selected_id: Option<String>,
    theme: &ExpdTheme,
    on_select: impl Fn(String) -> Message + 'a,
    on_drag_start: impl Fn() -> Message + 'a,
    on_reorder: impl Fn(String, usize) -> Message + 'a,
    on_drag_end: impl Fn() -> Message + 'a,
    on_set_span: impl Fn(String, u8) -> Message + 'a,
) -> Element<'a, Message> {
    let c = theme.colors;
    let mut children: Vec<Element<'a, Message>> = Vec::with_capacity(items.len() * 3);
    for item in &items {
        children.push(vector_icon(item.icon, 18.0, c.on_surface).into());
        children.push(vector_icon(item.icon, 16.0, c.on_surface).into());
        children.push(
            text(item.label.clone())
                .size(11.0)
                .font(theme.font_sans_medium)
                .color(c.on_surface)
                .width(Length::Fill)
                .wrapping(text::Wrapping::Glyph)
                .ellipsize(iced::advanced::text::Ellipsize::End(
                    iced::advanced::text::EllipsizeHeightLimit::Lines(1),
                ))
                .into(),
        );
    }

    Element::new(TileEditorGrid {
        items,
        selected_id,
        theme: theme.clone(),
        children,
        on_select: Box::new(on_select),
        on_drag_start: Box::new(on_drag_start),
        on_reorder: Box::new(on_reorder),
        on_drag_end: Box::new(on_drag_end),
        on_set_span: Box::new(on_set_span),
    })
}

fn pack_slots(items: &[TileEditorItem], inner_w: f32) -> (Vec<PackedSlot>, u8, f32) {
    let col_w = ((inner_w - GRID_GAP * (COLS as f32 - 1.0)) / COLS as f32).max(24.0);
    let mut col = 0u8;
    let mut row = 0u8;
    let mut slots = Vec::with_capacity(items.len());
    for item in items {
        let sp = if item.span <= 1 { 1 } else { 2 };
        if col + sp > COLS {
            row += 1;
            col = 0;
        }
        let target_x = col as f32 * (col_w + GRID_GAP);
        let target_y = row as f32 * (ROW_H + GRID_GAP);
        let target_w = sp as f32 * col_w + (sp as f32 - 1.0) * GRID_GAP;
        slots.push(PackedSlot {
            target_x,
            target_y,
            target_w,
        });
        col += sp;
    }
    let total_rows = if items.is_empty() { 1 } else { row + 1 };
    (slots, total_rows, col_w)
}

impl<'a, Message: Clone + 'a> TileEditorGrid<'a, Message> {
    fn tile_rect_inner(&self, state: &TileEditorState, idx: usize) -> Rectangle {
        let item = &self.items[idx];
        let slot = state.slots[idx];
        let (x, y, w) = if let Some(p) = state.pressed.as_ref().filter(|p| p.active_drag && p.id == item.id) {
            let max_y = (state.box_h.value() - GRID_PAD * 2.0).max(ROW_H);
            let dx = (p.drag_pointer.x - p.grab_offset.x).clamp(-12.0, (state.inner_w - slot.target_w + 12.0).max(0.0));
            let dy = (p.drag_pointer.y - p.grab_offset.y).clamp(-12.0, (max_y - ROW_H + 12.0).max(0.0));
            let cur_w = state.anims.get(&item.id).map(|a| a.w.value()).unwrap_or(slot.target_w);
            (dx, dy, cur_w)
        } else if let Some(anim) = state.anims.get(&item.id) {
            (anim.x.value(), anim.y.value(), anim.w.value())
        } else {
            (slot.target_x, slot.target_y, slot.target_w)
        };
        Rectangle::new(Point::new(x, y), Size::new(w, ROW_H))
    }

    fn selected_handle_rect_inner(&self, state: &TileEditorState) -> Option<(String, usize, Rectangle)> {
        let sel = self.selected_id.as_deref()?;
        if state.dragged_id() == Some(sel) {
            return None;
        }
        let idx = self.items.iter().position(|it| it.id == sel)?;
        if idx >= state.slots.len() {
            return None;
        }
        let tr = self.tile_rect_inner(state, idx);
        let hr = Rectangle::new(
            Point::new(tr.x + tr.width - 9.0, tr.y + (ROW_H - 36.0) * 0.5),
            Size::new(18.0, 36.0),
        );
        Some((sel.to_string(), idx, hr))
    }

    /// Evaluate every possible insertion index `0..=others.len()` by simulating the 4-column
    /// greedy row packer (which is invariant with respect to `cur_idx` during a drag, making
    /// ping-pong oscillation between `1×1` and `2×1` tiles mathematically impossible!).
    fn find_target_index(
        &self,
        state: &TileEditorState,
        drag_center: Point,
        drag_id: &str,
        cur_idx: usize,
    ) -> usize {
        let Some(drag_item) = self.items.iter().find(|it| it.id == drag_id) else {
            return cur_idx;
        };
        let drag_span = drag_item.span.clamp(1, 2);
        let other_spans: Vec<u8> = self
            .items
            .iter()
            .filter(|it| it.id != drag_id)
            .map(|it| it.span.clamp(1, 2))
            .collect();

        let col_w = state.col_w;
        let mut best_k = cur_idx.min(other_spans.len());
        let mut best_score = f32::MAX;

        for k in 0..=other_spans.len() {
            // Simulate greedy 4-column packing with `drag_span` inserted at index `k`.
            let mut col = 0u8;
            let mut row = 0u8;
            let mut drag_slot = (0u8, 0u8);
            let mut wasted_before = 0u32;

            for i in 0..=other_spans.len() {
                let sp = if i == k {
                    drag_span
                } else if i < k {
                    other_spans[i]
                } else {
                    other_spans[i - 1]
                };
                if col + sp > COLS {
                    if i <= k {
                        wasted_before += (COLS - col) as u32;
                    }
                    row += 1;
                    col = 0;
                }
                if i == k {
                    drag_slot = (col, row);
                }
                col += sp;
            }
            let total_rows = row + 1;

            let sx = drag_slot.0 as f32 * (col_w + GRID_GAP);
            let sy = drag_slot.1 as f32 * (ROW_H + GRID_GAP);
            let sw = drag_span as f32 * col_w + (drag_span as f32 - 1.0) * GRID_GAP;
            let cx = sx + sw * 0.5;
            let cy = sy + ROW_H * 0.5;

            let dx = drag_center.x - cx;
            let dy = (drag_center.y - cy) * 1.15;
            let mut score = dx.hypot(dy);
            // Tiny tie-breaker favoring tighter row packing (no unnecessary gaps/extra rows)
            score += wasted_before as f32 * 0.5 + total_rows as f32 * 0.1;
            // Small hysteresis bonus for staying in the current slot to prevent jitter on exact midpoints
            if k == cur_idx {
                score -= 6.0;
            }

            if score < best_score {
                best_score = score;
                best_k = k;
            }
        }

        best_k
    }

    fn draw_tile(
        &self,
        idx: usize,
        state: &TileEditorState,
        tree: &Tree,
        renderer: &mut iced::Renderer,
        theme: &iced::Theme,
        style: &renderer::Style,
        layout: Layout<'_>,
        cursor: mouse::Cursor,
        viewport: &Rectangle,
    ) {
        use iced::advanced::Renderer as _;

        let item = &self.items[idx];
        let c = self.theme.colors;
        let bounds = layout.bounds();
        let tr_inner = self.tile_rect_inner(state, idx);
        let tr = Rectangle::new(
            Point::new(bounds.x + GRID_PAD + tr_inner.x, bounds.y + GRID_PAD + tr_inner.y),
            tr_inner.size(),
        );
        let is_selected = self.selected_id.as_deref() == Some(item.id.as_str());
        let is_dragging = state.dragged_id() == Some(item.id.as_str());
        let scale = state
            .anims
            .get(&item.id)
            .map(|a| a.scale.value())
            .unwrap_or(1.0);
        let hover_t = if is_dragging {
            0.0
        } else {
            state
                .anims
                .get(&item.id)
                .map(|a| a.hover.value().clamp(0.0, 1.0))
                .unwrap_or(0.0)
        };

        let base_bg = if is_selected {
            c.surface_container_high
        } else {
            c.surface_container
        };
        let bg = if hover_t > 0.005 {
            lerp_color(base_bg, c.on_surface, 0.07 * hover_t)
        } else {
            base_bg
        };

        let shadow = if is_dragging {
            Shadow {
                color: Color::from_rgba(0.0, 0.0, 0.0, 0.30),
                offset: Vector::new(0.0, 6.0),
                blur_radius: 16.0,
            }
        } else {
            Shadow::default()
        };

        let draw_body = |renderer: &mut iced::Renderer| {
            renderer.fill_quad(
                Quad {
                    bounds: tr,
                    border: Border {
                        color: if is_selected {
                            c.primary
                        } else {
                            Color::TRANSPARENT
                        },
                        width: if is_selected { 2.0 } else { 0.0 },
                        radius: (ROW_H * 0.5).into(),
                    },
                    shadow,
                    snap: true,
                },
                Background::Color(bg),
            );

            let base_child = idx * 3;
            let mut child_layouts = layout.children().skip(base_child);
            let compact_l = child_layouts.next();
            let wide_icon_l = child_layouts.next();
            let wide_label_l = child_layouts.next();

            if item.span <= 1 {
                if let Some(cl) = compact_l {
                    self.children[base_child].as_widget().draw(
                        &tree.children[base_child],
                        renderer,
                        theme,
                        style,
                        cl,
                        cursor,
                        viewport,
                    );
                }
            } else {
                // Clip inner wide content to the animated pill width so expanding/shrinking
                // never lets text spill outside the pill.
                let clip = Rectangle::new(
                    Point::new(tr.x + 2.0, tr.y + 2.0),
                    Size::new((tr.width - 4.0).max(0.0), (tr.height - 4.0).max(0.0)),
                );
                renderer.with_layer(clip, |renderer| {
                    // 38×38 circular icon well
                    let well = Rectangle::new(
                        Point::new(tr.x + 8.0, tr.y + (ROW_H - 38.0) * 0.5),
                        Size::new(38.0, 38.0),
                    );
                    renderer.fill_quad(
                        Quad {
                            bounds: well,
                            border: Border {
                                radius: 19.0.into(),
                                ..Default::default()
                            },
                            shadow: Shadow::default(),
                            snap: true,
                        },
                        Background::Color(with_alpha(c.on_surface, 0.10)),
                    );

                    if let Some(il) = wide_icon_l {
                        self.children[base_child + 1].as_widget().draw(
                            &tree.children[base_child + 1],
                            renderer,
                            theme,
                            style,
                            il,
                            cursor,
                            viewport,
                        );
                    }
                    if let Some(ll) = wide_label_l {
                        self.children[base_child + 2].as_widget().draw(
                            &tree.children[base_child + 2],
                            renderer,
                            theme,
                            style,
                            ll,
                            cursor,
                            viewport,
                        );
                    }
                });
            }
        };

        if (scale - 1.0).abs() > 0.002 {
            let cx = tr.center_x();
            let cy = tr.center_y();
            let tx = Transformation::translate(cx, cy)
                * Transformation::scale(scale)
                * Transformation::translate(-cx, -cy);
            renderer.with_transformation(tx, draw_body);
        } else {
            draw_body(renderer);
        }
    }
}

impl<'a, Message: Clone + 'a> Widget<Message, iced::Theme, iced::Renderer>
    for TileEditorGrid<'a, Message>
{
    fn tag(&self) -> tree::Tag {
        tree::Tag::of::<TileEditorState>()
    }

    fn state(&self) -> tree::State {
        tree::State::new(TileEditorState::default())
    }

    fn children(&self) -> Vec<Tree> {
        self.children.iter().map(Tree::new).collect()
    }

    fn diff(&mut self, tree: &mut Tree) {
        tree.diff_children(&mut self.children);
    }

    fn size(&self) -> Size<Length> {
        Size::new(Length::Fill, Length::Shrink)
    }

    fn layout(&mut self, tree: &mut Tree, renderer: &iced::Renderer, limits: &Limits) -> Node {
        let state = tree.state.downcast_mut::<TileEditorState>();
        let total_w = limits
            .resolve(Length::Fill, Length::Shrink, Size::new(340.0, ROW_H))
            .width;
        let inner_w = (total_w - GRID_PAD * 2.0).max(120.0);
        let (slots, total_rows, col_w) = pack_slots(&self.items, inner_w);
        let target_box_h = GRID_PAD * 2.0
            + total_rows as f32 * ROW_H
            + (total_rows.saturating_sub(1)) as f32 * GRID_GAP;

        // Prune removed items' animation state
        state
            .anims
            .retain(|id, _| self.items.iter().any(|it| &it.id == id));

        if !state.initialized {
            state.box_h.snap(target_box_h);
            for (item, slot) in self.items.iter().zip(slots.iter()) {
                state.anims.insert(
                    item.id.clone(),
                    TileAnim::new(slot.target_x, slot.target_y, slot.target_w, false),
                );
            }
            state.initialized = true;
        } else {
            if (state.box_h.target() - target_box_h).abs() > 0.25 {
                state.box_h.set_target(target_box_h);
            }
            let dragged = state.dragged_id().map(str::to_string);
            for (item, slot) in self.items.iter().zip(slots.iter()) {
                let is_dragged = dragged.as_deref() == Some(item.id.as_str());
                let anim = state.anims.entry(item.id.clone()).or_insert_with(|| {
                    TileAnim::new(slot.target_x, slot.target_y, slot.target_w, true)
                });
                if !is_dragged {
                    if (anim.x.target() - slot.target_x).abs() > 0.25 {
                        anim.x.set_target(slot.target_x);
                    }
                    if (anim.y.target() - slot.target_y).abs() > 0.25 {
                        anim.y.set_target(slot.target_y);
                    }
                }
                if (anim.w.target() - slot.target_w).abs() > 0.25 {
                    anim.w.set_target(slot.target_w);
                }
            }
        }

        state.inner_w = inner_w;
        state.col_w = col_w;
        state.slots = slots;

        // Sync gliding drop-target slot hint while dragging
        if let Some(drag_id) = state.dragged_id().map(str::to_string)
            && let Some(di) = self.items.iter().position(|it| it.id == drag_id)
            && di < state.slots.len()
        {
            let slot = state.slots[di];
            if !state.drop_active {
                state.drop_x.snap(slot.target_x);
                state.drop_y.snap(slot.target_y);
                state.drop_w.snap(slot.target_w);
                state.drop_active = true;
            } else {
                if (state.drop_x.target() - slot.target_x).abs() > 0.25 {
                    state.drop_x.set_target(slot.target_x);
                }
                if (state.drop_y.target() - slot.target_y).abs() > 0.25 {
                    state.drop_y.set_target(slot.target_y);
                }
                if (state.drop_w.target() - slot.target_w).abs() > 0.25 {
                    state.drop_w.set_target(slot.target_w);
                }
            }
            state.drop_op.set_target(1.0);
        } else {
            state.drop_active = false;
            state.drop_op.set_target(0.0);
        }

        let mut child_nodes = Vec::with_capacity(self.children.len());
        for (i, item) in self.items.iter().enumerate() {
            let slot = state.slots[i];
            let tr_inner = self.tile_rect_inner(state, i);
            let tx = GRID_PAD + tr_inner.x;
            let ty = GRID_PAD + tr_inner.y;
            let base = i * 3;

            // 0: compact 18×18 icon centered inside animated pill
            let c_lim = Limits::new(Size::ZERO, Size::new(24.0, 24.0));
            let mut c_node =
                self.children[base]
                    .as_widget_mut()
                    .layout(&mut tree.children[base], renderer, &c_lim);
            let csz = c_node.size();
            c_node.move_to_mut(Point::new(
                tx + (tr_inner.width - csz.width) * 0.5,
                ty + (ROW_H - csz.height) * 0.5,
            ));
            child_nodes.push(c_node);

            // 1: wide 16×16 icon centered inside the 38×38 left icon well
            let w_lim = Limits::new(Size::ZERO, Size::new(24.0, 24.0));
            let mut w_node = self.children[base + 1].as_widget_mut().layout(
                &mut tree.children[base + 1],
                renderer,
                &w_lim,
            );
            let wsz = w_node.size();
            w_node.move_to_mut(Point::new(
                tx + 8.0 + (38.0 - wsz.width) * 0.5,
                ty + (ROW_H - wsz.height) * 0.5,
            ));
            child_nodes.push(w_node);

            // 2: wide label laid out at TARGET wide width (prevents wrap/ellipsize jitter while springing!)
            let label_w = (slot.target_w - 8.0 - 38.0 - 8.0 - 12.0).max(20.0);
            let l_lim = Limits::new(Size::new(label_w, 0.0), Size::new(label_w, ROW_H - 8.0));
            let mut l_node = self.children[base + 2].as_widget_mut().layout(
                &mut tree.children[base + 2],
                renderer,
                &l_lim,
            );
            let lsz = l_node.size();
            l_node.move_to_mut(Point::new(
                tx + 8.0 + 38.0 + 8.0,
                ty + (ROW_H - lsz.height) * 0.5,
            ));
            child_nodes.push(l_node);
            let _ = item;
        }

        let cur_h = state.box_h.value().max(ROW_H + GRID_PAD * 2.0);
        Node::with_children(Size::new(total_w, cur_h), child_nodes)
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
        let state = tree.state.downcast_mut::<TileEditorState>();
        let bounds = layout.bounds();

        let to_inner = |pos: Point| {
            Point::new(pos.x - bounds.x - GRID_PAD, pos.y - bounds.y - GRID_PAD)
        };

        match event {
            Event::Mouse(mouse::Event::CursorMoved { .. }) => {
                if let Some(pos) = cursor.position() {
                    let p = to_inner(pos);

                    // 1. Active resize handle drag
                    if let Some(ref mut rz) = state.resizing {
                        let dx = p.x - rz.start_x;
                        let thresh = state.col_w * 0.42;
                        if rz.start_span == 1 && dx > thresh {
                            let id = rz.id.clone();
                            rz.start_span = 2;
                            rz.start_x = p.x;
                            emit_ui_interaction(UiInteractionEvent::TileClick);
                            shell.publish((self.on_set_span)(id, 2));
                            shell.invalidate_layout();
                        } else if rz.start_span == 2 && dx < -thresh {
                            let id = rz.id.clone();
                            rz.start_span = 1;
                            rz.start_x = p.x;
                            emit_ui_interaction(UiInteractionEvent::TileClick);
                            shell.publish((self.on_set_span)(id, 1));
                            shell.invalidate_layout();
                        }
                        shell.request_redraw();
                        return;
                    }

                    // 2. Active tile press / drag-to-reorder
                    let mut drag_started = false;
                    let mut reorder_req: Option<(String, usize)> = None;
                    if let Some(ref mut pt) = state.pressed {
                        pt.drag_pointer = p;
                        if !pt.active_drag {
                            let dist = (p.x - pt.start_p.x).hypot(p.y - pt.start_p.y);
                            if dist > DRAG_THRESHOLD_PX {
                                pt.active_drag = true;
                                state.last_click = None;
                                drag_started = true;
                            }
                        }
                        if pt.active_drag {
                            let now = Instant::now();
                            let cooled = state
                                .last_swap
                                .is_none_or(|t| now.saturating_duration_since(t) > SWAP_COOLDOWN);
                            if cooled {
                                let id = pt.id.clone();
                                if let Some(ci) = self.items.iter().position(|it| it.id == id)
                                    && ci < state.slots.len()
                                {
                                    let slot = state.slots[ci];
                                    let drag_center = Point::new(
                                        (p.x - pt.grab_offset.x) + slot.target_w * 0.5,
                                        (p.y - pt.grab_offset.y) + ROW_H * 0.5,
                                    );
                                    let target_idx =
                                        self.find_target_index(state, drag_center, &id, ci);
                                    if target_idx != ci {
                                        reorder_req = Some((id, target_idx));
                                        state.last_swap = Some(now);
                                    }
                                }
                            }
                        }
                    }

                    if drag_started {
                        if let Some(id) = state.pressed.as_ref().map(|p| p.id.clone())
                            && let Some(anim) = state.anims.get_mut(&id)
                        {
                            anim.scale.set_target(1.04);
                        }
                        shell.publish((self.on_drag_start)());
                    }
                    if let Some((id, target_idx)) = reorder_req {
                        shell.publish((self.on_reorder)(id, target_idx));
                    }
                    if state.pressed.as_ref().is_some_and(|p| p.active_drag) {
                        shell.invalidate_layout();
                        shell.request_redraw();
                        return;
                    }

                    // 3. Idle hover tracking (handle takes precedence over tile body)
                    let over_handle = self
                        .selected_handle_rect_inner(state)
                        .is_some_and(|(_, _, hr)| hr.contains(p));
                    if over_handle != state.hovered_handle {
                        state.hovered_handle = over_handle;
                        state
                            .handle_h
                            .set_target(if over_handle { 22.0 } else { 16.0 });
                        shell.request_redraw();
                    }

                    let new_hovered = if over_handle || !bounds.contains(pos) {
                        None
                    } else {
                        self.items
                            .iter()
                            .enumerate()
                            .rev()
                            .find(|&(i, _)| i < state.slots.len() && self.tile_rect_inner(state, i).contains(p))
                            .map(|(_, it)| it.id.clone())
                    };
                    if new_hovered != state.hovered_tile {
                        if let Some(prev) = &state.hovered_tile
                            && let Some(a) = state.anims.get_mut(prev)
                        {
                            a.hover.set_target(0.0);
                        }
                        if let Some(next) = &new_hovered
                            && let Some(a) = state.anims.get_mut(next)
                        {
                            a.hover.set_target(1.0);
                        }
                        state.hovered_tile = new_hovered;
                        shell.request_redraw();
                    }
                }
            }
            Event::Mouse(mouse::Event::CursorLeft) => {
                if state.resizing.is_none() && state.hovered_handle {
                    state.hovered_handle = false;
                    state.handle_h.set_target(16.0);
                    shell.request_redraw();
                }
                if let Some(prev) = state.hovered_tile.take()
                    && let Some(a) = state.anims.get_mut(&prev)
                {
                    a.hover.set_target(0.0);
                    shell.request_redraw();
                }
            }
            Event::Mouse(mouse::Event::ButtonPressed(mouse::Button::Left)) => {
                if let Some(pos) = cursor.position()
                    && bounds.contains(pos)
                {
                    let p = to_inner(pos);

                    // 1. Right-edge resize handle hit?
                    if let Some((sel_id, idx, hr)) = self.selected_handle_rect_inner(state)
                        && hr.contains(p)
                    {
                        let sp = self.items[idx].span.clamp(1, 2);
                        state.resizing = Some(ResizingTile {
                            id: sel_id,
                            start_x: p.x,
                            start_span: sp,
                        });
                        state.hovered_handle = true;
                        state.handle_h.set_target(22.0);
                        state.last_click = None;
                        shell.capture_event();
                        shell.request_redraw();
                        return;
                    }

                    // 2. Tile body hit?
                    if let Some((idx, item)) = self
                        .items
                        .iter()
                        .enumerate()
                        .rev()
                        .find(|&(i, _)| i < state.slots.len() && self.tile_rect_inner(state, i).contains(p))
                    {
                        let id = item.id.clone();
                        let span = item.span.clamp(1, 2);
                        let slot = state.slots[idx];

                        emit_ui_interaction(UiInteractionEvent::TileClick);
                        shell.publish((self.on_select)(id.clone()));

                        // Double-click toggles 1×1 <-> 2×1
                        let now = Instant::now();
                        if let Some((ref prev_id, prev_t)) = state.last_click
                            && prev_id == &id
                            && now.saturating_duration_since(prev_t) < DOUBLE_CLICK_WINDOW
                        {
                            state.last_click = None;
                            state.pressed = None;
                            shell.publish((self.on_set_span)(id, if span >= 2 { 1 } else { 2 }));
                            shell.capture_event();
                            shell.invalidate_layout();
                            shell.request_redraw();
                            return;
                        }

                        state.last_click = Some((id.clone(), now));
                        state.pressed = Some(PressedTile {
                            id,
                            start_p: p,
                            grab_offset: Vector::new(p.x - slot.target_x, p.y - slot.target_y),
                            drag_pointer: p,
                            active_drag: false,
                        });
                        shell.capture_event();
                        shell.request_redraw();
                    }
                }
            }
            Event::Mouse(mouse::Event::ButtonReleased(mouse::Button::Left)) => {
                if state.resizing.take().is_some() {
                    let over_handle = cursor
                        .position()
                        .is_some_and(|pos| {
                            let p = to_inner(pos);
                            self.selected_handle_rect_inner(state)
                                .is_some_and(|(_, _, hr)| hr.contains(p))
                        });
                    state.hovered_handle = over_handle;
                    state
                        .handle_h
                        .set_target(if over_handle { 22.0 } else { 16.0 });
                    shell.capture_event();
                    shell.request_redraw();
                    return;
                }
                if let Some(pt) = state.pressed.take() {
                    if pt.active_drag {
                        // Snap spring origin to exact drop point so tile glides home into its slot!
                        if let Some(idx) = self.items.iter().position(|it| it.id == pt.id)
                            && idx < state.slots.len()
                        {
                            let slot = state.slots[idx];
                            let max_y = (state.box_h.value() - GRID_PAD * 2.0).max(ROW_H);
                            let drop_x = (pt.drag_pointer.x - pt.grab_offset.x)
                                .clamp(-12.0, (state.inner_w - slot.target_w + 12.0).max(0.0));
                            let drop_y = (pt.drag_pointer.y - pt.grab_offset.y)
                                .clamp(-12.0, (max_y - ROW_H + 12.0).max(0.0));
                            if let Some(anim) = state.anims.get_mut(&pt.id) {
                                anim.x.snap(drop_x);
                                anim.y.snap(drop_y);
                                anim.x.set_target(slot.target_x);
                                anim.y.set_target(slot.target_y);
                                anim.scale.set_target(1.0);
                            }
                        }
                        shell.publish((self.on_drag_end)());
                        shell.invalidate_layout();
                    }
                    shell.capture_event();
                    shell.request_redraw();
                }
            }
            Event::Window(window::Event::RedrawRequested(now)) => {
                if state.is_animating() {
                    let dt = match state.last_frame {
                        Some(prev) => {
                            let el = now.saturating_duration_since(prev);
                            if el < Duration::from_millis(2) {
                                shell.request_redraw();
                                return;
                            }
                            el.as_secs_f32()
                        }
                        None => 1.0 / 60.0,
                    };
                    state.last_frame = Some(*now);
                    let ms = MotionScale::default();
                    let mut layout_dirty = false;
                    if state.box_h.step(dt, ms) {
                        layout_dirty = true;
                    }
                    let mut any_moving = !state.box_h.is_settled();
                    if state.handle_h.step(dt, ms) {
                        any_moving = true;
                    }
                    any_moving |= state.drop_x.step(dt, ms);
                    any_moving |= state.drop_y.step(dt, ms);
                    any_moving |= state.drop_w.step(dt, ms);
                    any_moving |= state.drop_op.step(dt, ms);
                    for anim in state.anims.values_mut() {
                        if anim.x.step(dt, ms) {
                            layout_dirty = true;
                            any_moving = true;
                        }
                        if anim.y.step(dt, ms) {
                            layout_dirty = true;
                            any_moving = true;
                        }
                        if anim.w.step(dt, ms) {
                            layout_dirty = true;
                            any_moving = true;
                        }
                        if anim.scale.step(dt, ms) {
                            any_moving = true;
                        }
                        if anim.hover.step(dt, ms) {
                            any_moving = true;
                        }
                    }
                    if layout_dirty {
                        shell.invalidate_layout();
                    }
                    if any_moving {
                        shell.request_redraw();
                    } else {
                        state.last_frame = None;
                    }
                } else {
                    state.last_frame = None;
                }
            }
            _ => {
                if state.is_animating() {
                    shell.request_redraw();
                }
            }
        }
    }

    fn mouse_interaction(
        &self,
        tree: &Tree,
        layout: Layout<'_>,
        cursor: mouse::Cursor,
        _viewport: &Rectangle,
        _renderer: &iced::Renderer,
    ) -> mouse::Interaction {
        let state = tree.state.downcast_ref::<TileEditorState>();
        if state.resizing.is_some() || state.hovered_handle {
            return mouse::Interaction::ResizingHorizontally;
        }
        if state.pressed.as_ref().is_some_and(|p| p.active_drag) {
            return mouse::Interaction::Grabbing;
        }
        if let Some(pos) = cursor.position()
            && layout.bounds().contains(pos)
            && state.hovered_tile.is_some()
        {
            return mouse::Interaction::Grab;
        }
        mouse::Interaction::default()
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

        let state = tree.state.downcast_ref::<TileEditorState>();
        let bounds = layout.bounds();
        let c = self.theme.colors;

        // Outer primary-outlined active grid container (`radius: 24`, `border: 1.5px`)
        renderer.fill_quad(
            Quad {
                bounds,
                border: Border {
                    color: with_alpha(c.primary, 0.85),
                    width: 1.5,
                    radius: 24.0.into(),
                },
                shadow: Shadow::default(),
                snap: true,
            },
            Background::Color(with_alpha(c.primary, 0.08)),
        );

        let dragged = state.dragged_id();
        let selected = self.selected_id.as_deref();

        // Pass 0: gliding destination slot hint while dragging a tile
        let drop_op = state.drop_op.value().clamp(0.0, 1.0);
        if drop_op > 0.01 {
            let hint_rect = Rectangle::new(
                Point::new(
                    bounds.x + GRID_PAD + state.drop_x.value() + 1.0,
                    bounds.y + GRID_PAD + state.drop_y.value() + 1.0,
                ),
                Size::new((state.drop_w.value() - 2.0).max(8.0), ROW_H - 2.0),
            );
            renderer.fill_quad(
                Quad {
                    bounds: hint_rect,
                    border: Border {
                        color: with_alpha(c.primary, 0.55 * drop_op),
                        width: 1.5,
                        radius: ((ROW_H - 2.0) * 0.5).into(),
                    },
                    shadow: Shadow::default(),
                    snap: true,
                },
                Background::Color(with_alpha(c.primary, 0.14 * drop_op)),
            );
        }

        // Pass 1: unselected, non-dragging tiles
        for (i, item) in self.items.iter().enumerate() {
            if i >= state.slots.len() {
                continue;
            }
            if dragged == Some(item.id.as_str()) || selected == Some(item.id.as_str()) {
                continue;
            }
            self.draw_tile(i, state, tree, renderer, theme, style, layout, cursor, viewport);
        }

        // Pass 2: selected tile (if not currently dragging) + A17 right-edge pill resize handle
        if let Some(sel) = selected
            && dragged != Some(sel)
            && let Some(i) = self.items.iter().position(|it| it.id == sel)
            && i < state.slots.len()
        {
            self.draw_tile(i, state, tree, renderer, theme, style, layout, cursor, viewport);

            // A17 right-edge pill resize handle (`6px × 16..22px`, `radius: 3`, centered on right border)
            let tr_inner = self.tile_rect_inner(state, i);
            let hh = state.handle_h.value().clamp(14.0, 24.0);
            let pill_rect = Rectangle::new(
                Point::new(
                    bounds.x + GRID_PAD + tr_inner.x + tr_inner.width - 3.0,
                    bounds.y + GRID_PAD + tr_inner.y + (ROW_H - hh) * 0.5,
                ),
                Size::new(6.0, hh),
            );
            renderer.fill_quad(
                Quad {
                    bounds: pill_rect,
                    border: Border {
                        radius: 3.0.into(),
                        ..Default::default()
                    },
                    shadow: Shadow::default(),
                    snap: true,
                },
                Background::Color(c.primary),
            );
        }

        // Pass 3: actively dragged tile on top of everything
        if let Some(drag_id) = dragged
            && let Some(i) = self.items.iter().position(|it| it.id == drag_id)
            && i < state.slots.len()
        {
            self.draw_tile(i, state, tree, renderer, theme, style, layout, cursor, viewport);
        }
    }
}

// ───────────────────── Available Tile Card Cell (v2.1.0 Tray) ─────────────────────

struct AvailTileState {
    hovered: bool,
    pressed: bool,
    scale: Spring,
    hover: Spring,
    radius: Spring,
    initialized: bool,
    last_frame: Option<Instant>,
}

impl Default for AvailTileState {
    fn default() -> Self {
        Self {
            hovered: false,
            pressed: false,
            scale: Spring::new_normalized(1.0, SPATIAL_FAST),
            hover: Spring::new_normalized(0.0, EFFECTS_FAST),
            radius: Spring::new(16.0, EFFECTS_FAST),
            initialized: false,
            last_frame: None,
        }
    }
}

impl AvailTileState {
    fn is_moving(&self) -> bool {
        !self.scale.is_settled() || !self.hover.is_settled() || !self.radius.is_settled()
    }
}

struct AvailableTileButton<'a, Message> {
    icon: Element<'a, Message>,
    plus_icon: Element<'a, Message>,
    label: Element<'a, Message>,
    is_active: bool,
    theme: ExpdTheme,
    on_add: Message,
}

/// Exact `v2.1.0` Available Tiles tray item: `48×48` squircle (or dimmed circle when already
/// active), overhanging `20×20` primary `"+"` badge on top-right when removed, and centered
/// `10px` ellipsized label underneath.
pub fn available_tile_button<'a, Message: Clone + 'a>(
    icon: IconName,
    label: &str,
    is_active: bool,
    theme: &ExpdTheme,
    on_add: Message,
) -> Element<'a, Message> {
    let c = theme.colors;
    let icon_color = if is_active {
        with_alpha(c.on_surface, 0.34)
    } else {
        c.on_surface
    };
    let label_color = if is_active {
        with_alpha(c.on_surface_variant, 0.38)
    } else {
        c.on_surface
    };

    Element::new(AvailableTileButton {
        icon: vector_icon(icon, 18.0, icon_color).into(),
        plus_icon: vector_icon(IconName::Plus, 11.0, c.on_primary).into(),
        label: text(label.to_string())
            .size(10.0)
            .font(theme.font_sans)
            .color(label_color)
            .align_x(iced::alignment::Horizontal::Center)
            .width(Length::Fill)
            .wrapping(text::Wrapping::Glyph)
            .ellipsize(iced::advanced::text::Ellipsize::End(
                iced::advanced::text::EllipsizeHeightLimit::Lines(1),
            ))
            .into(),
        is_active,
        theme: theme.clone(),
        on_add,
    })
}

impl<'a, Message: Clone + 'a> Widget<Message, iced::Theme, iced::Renderer>
    for AvailableTileButton<'a, Message>
{
    fn tag(&self) -> tree::Tag {
        tree::Tag::of::<AvailTileState>()
    }

    fn state(&self) -> tree::State {
        tree::State::new(AvailTileState::default())
    }

    fn children(&self) -> Vec<Tree> {
        vec![
            Tree::new(&self.icon),
            Tree::new(&self.plus_icon),
            Tree::new(&self.label),
        ]
    }

    fn diff(&mut self, tree: &mut Tree) {
        tree.diff_children(&mut [&mut self.icon, &mut self.plus_icon, &mut self.label]);
    }

    fn size(&self) -> Size<Length> {
        Size::new(Length::Fill, Length::Fixed(74.0))
    }

    fn layout(&mut self, tree: &mut Tree, renderer: &iced::Renderer, limits: &Limits) -> Node {
        let state = tree.state.downcast_mut::<AvailTileState>();
        let target_r = if self.is_active { 24.0 } else { 16.0 };
        if !state.initialized {
            state.radius.snap(target_r);
            state.initialized = true;
        } else if (state.radius.target() - target_r).abs() > 0.1 {
            state.radius.set_target(target_r);
        }

        let sz = limits.resolve(Length::Fill, Length::Fixed(74.0), Size::new(72.0, 74.0));
        let box_x = (sz.width - 48.0) * 0.5;
        let box_y = 4.0;

        let i_lim = Limits::new(Size::ZERO, Size::new(24.0, 24.0));
        let mut i_node =
            self.icon
                .as_widget_mut()
                .layout(&mut tree.children[0], renderer, &i_lim);
        let isz = i_node.size();
        i_node.move_to_mut(Point::new(
            box_x + (48.0 - isz.width) * 0.5,
            box_y + (48.0 - isz.height) * 0.5,
        ));

        let p_lim = Limits::new(Size::ZERO, Size::new(16.0, 16.0));
        let mut p_node =
            self.plus_icon
                .as_widget_mut()
                .layout(&mut tree.children[1], renderer, &p_lim);
        let psz = p_node.size();
        // Badge sits at top-right of the 48×48 box with (-4, -4) overhang
        let bx = box_x + 48.0 - 20.0 + 4.0;
        let by = box_y - 4.0;
        p_node.move_to_mut(Point::new(
            bx + (20.0 - psz.width) * 0.5,
            by + (20.0 - psz.height) * 0.5,
        ));

        let l_lim = Limits::new(Size::new(sz.width, 0.0), Size::new(sz.width, 20.0));
        let mut l_node =
            self.label
                .as_widget_mut()
                .layout(&mut tree.children[2], renderer, &l_lim);
        l_node.move_to_mut(Point::new(0.0, box_y + 48.0 + 4.0));

        Node::with_children(sz, vec![i_node, p_node, l_node])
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
        let state = tree.state.downcast_mut::<AvailTileState>();
        let bounds = layout.bounds();

        match event {
            Event::Mouse(mouse::Event::CursorMoved { .. }) => {
                let hov = !self.is_active && cursor.is_over(bounds);
                if hov != state.hovered {
                    state.hovered = hov;
                    state.hover.set_target(if hov { 1.0 } else { 0.0 });
                    shell.request_redraw();
                }
            }
            Event::Mouse(mouse::Event::CursorLeft) => {
                if state.hovered {
                    state.hovered = false;
                    state.hover.set_target(0.0);
                    shell.request_redraw();
                }
            }
            Event::Mouse(mouse::Event::ButtonPressed(mouse::Button::Left)) => {
                if !self.is_active && cursor.is_over(bounds) {
                    state.pressed = true;
                    state.scale.set_target(0.92);
                    shell.capture_event();
                    shell.request_redraw();
                }
            }
            Event::Mouse(mouse::Event::ButtonReleased(mouse::Button::Left)) => {
                if state.pressed {
                    state.pressed = false;
                    state.scale.set_target(1.0);
                    if !self.is_active && cursor.is_over(bounds) {
                        emit_ui_interaction(UiInteractionEvent::TileClick);
                        shell.publish(self.on_add.clone());
                    }
                    shell.capture_event();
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
                            el.as_secs_f32()
                        }
                        None => 1.0 / 60.0,
                    };
                    state.last_frame = Some(*now);
                    let ms = MotionScale::default();
                    let m1 = state.scale.step(dt, ms);
                    let m2 = state.hover.step(dt, ms);
                    let m3 = state.radius.step(dt, ms);
                    if m1 || m2 || m3 {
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
        if !self.is_active && cursor.is_over(layout.bounds()) {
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

        let state = tree.state.downcast_ref::<AvailTileState>();
        let bounds = layout.bounds();
        let c = self.theme.colors;

        let box_x = bounds.x + (bounds.width - 48.0) * 0.5;
        let box_y = bounds.y + 4.0;
        let box_rect = Rectangle::new(Point::new(box_x, box_y), Size::new(48.0, 48.0));

        let mut ch = layout.children();
        let icon_l = ch.next().unwrap();
        let plus_l = ch.next().unwrap();
        let label_l = ch.next().unwrap();

        let base_bg = if self.is_active {
            with_alpha(c.surface_container, 0.34)
        } else {
            let ht = state.hover.value().clamp(0.0, 1.0);
            lerp_color(c.surface_container, c.surface_container_high, ht)
        };
        let r = state.radius.value().clamp(8.0, 24.0);
        let scale = if self.is_active {
            1.0
        } else {
            state.scale.value()
        };

        let draw_box = |renderer: &mut iced::Renderer| {
            renderer.fill_quad(
                Quad {
                    bounds: box_rect,
                    border: Border {
                        radius: r.into(),
                        ..Default::default()
                    },
                    shadow: Shadow::default(),
                    snap: true,
                },
                Background::Color(base_bg),
            );
            self.icon.as_widget().draw(
                &tree.children[0],
                renderer,
                theme,
                style,
                icon_l,
                cursor,
                viewport,
            );
        };

        if (scale - 1.0).abs() > 0.002 {
            let cx = box_rect.center_x();
            let cy = box_rect.center_y();
            let tx = Transformation::translate(cx, cy)
                * Transformation::scale(scale)
                * Transformation::translate(-cx, -cy);
            renderer.with_transformation(tx, draw_box);
        } else {
            draw_box(renderer);
        }

        // Primary "+" badge on removed (available) tiles
        if !self.is_active {
            let badge_rect = Rectangle::new(
                Point::new(box_x + 48.0 - 20.0 + 4.0, box_y - 4.0),
                Size::new(20.0, 20.0),
            );
            renderer.fill_quad(
                Quad {
                    bounds: badge_rect,
                    border: Border {
                        radius: 10.0.into(),
                        ..Default::default()
                    },
                    shadow: Shadow::default(),
                    snap: true,
                },
                Background::Color(c.primary),
            );
            self.plus_icon.as_widget().draw(
                &tree.children[1],
                renderer,
                theme,
                style,
                plus_l,
                cursor,
                viewport,
            );
        }

        // Label below
        self.label.as_widget().draw(
            &tree.children[2],
            renderer,
            theme,
            style,
            label_l,
            cursor,
            viewport,
        );
    }
}
