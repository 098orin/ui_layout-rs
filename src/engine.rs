use crate::layout_node::{SpacingKey, SpacingResolution};
use crate::{
    AlignContent, AlignItems, AutoSizeBehavior, BoxModel, BoxSizing, CustomObjectResult, Display,
    Edge, EdgeOption, FlexDirection, FlexWrap, FragmentNode, GridPlacement, GridPlacementEnd,
    GridRepeat, GridTrack, InlineBox, InnerDisplay, ItemFragment, JustifyContent, JustifyItems,
    LayoutBox, LayoutChild, LayoutNode, Length, LengthOrAuto, LineSpan, OuterDisplay, Placement,
    Position, Rect, Spacing, Style,
};

const EPSILON: f32 = 0.001;
const MAX_GRID_TRACKS: usize = 10_000;

use std::cell::RefCell;
use std::collections::HashMap;
use std::rc::Rc;

//=====================
// Benchmark
//=====================

#[cfg(feature = "layout-bench")]
use std::sync::atomic::{AtomicUsize, Ordering};

#[cfg(feature = "layout-bench")]
pub struct LayoutMetrics {
    pub layout_calls: AtomicUsize,
    pub cache_match: AtomicUsize,
    pub cache_miss_match: AtomicUsize,
}

#[cfg(feature = "layout-bench")]
impl LayoutMetrics {
    pub const fn new() -> Self {
        Self {
            layout_calls: AtomicUsize::new(0),
            cache_match: AtomicUsize::new(0),
            cache_miss_match: AtomicUsize::new(0),
        }
    }
}

#[cfg(feature = "layout-bench")]
impl Default for LayoutMetrics {
    fn default() -> Self {
        Self::new()
    }
}

#[cfg(feature = "layout-bench")]
impl LayoutMetrics {
    #[inline(always)]
    pub fn reset(&self) {
        self.layout_calls.store(0, Ordering::Relaxed);
        self.cache_match.store(0, Ordering::Relaxed);
        self.cache_miss_match.store(0, Ordering::Relaxed);
    }

    #[inline(always)]
    pub fn count_layout_call(&self) {
        self.layout_calls.fetch_add(1, Ordering::Relaxed);
    }

    #[inline(always)]
    pub fn count_cache_match(&self) {
        self.cache_match.fetch_add(1, Ordering::Relaxed);
    }

    #[inline(always)]
    pub fn count_cache_miss_match(&self) {
        self.cache_miss_match.fetch_add(1, Ordering::Relaxed);
    }

    #[inline(always)]
    pub fn layout_call_count(&self) -> usize {
        self.layout_calls.load(Ordering::Relaxed)
    }

    #[inline(always)]
    pub fn cache_match_count(&self) -> usize {
        self.cache_match.load(Ordering::Relaxed)
    }

    #[inline(always)]
    pub fn cache_miss_match_count(&self) -> usize {
        self.cache_miss_match.load(Ordering::Relaxed)
    }
}

//=====================
// Main code
//=====================

#[derive(Debug, Clone, Copy)]
pub enum LayoutItem {
    Node(usize),
    Fragments(usize, usize),
    Custom(usize),
}

struct GridItemSlot {
    item: LayoutItem,
    column: usize,
    row: usize,
    column_span: usize,
    row_span: usize,
    intrinsic_min_width: f32,
    intrinsic_width: f32,
    intrinsic_height: f32,
    /// パス1（intrinsic 測定）で求めた content-box の min/max 幅（マージン抜き）。
    /// パス2（配置）で `intrinsic_widths_for_node` の再計算を避けるために再利用する。
    intrinsic_min_content_width: f32,
    intrinsic_max_content_width: f32,
}

#[derive(Clone, Copy)]
pub(crate) struct FlexItemState {
    frozen_grow: bool,
    frozen_shrink: bool,

    // content-box main size (base or current)
    main_size: f32,

    main_padding: (f32, f32),
    main_border: (f32, f32),
    main_margin: (f32, f32),

    /// Whether the main-axis margins resolve to `auto`, so the positioning
    /// pass can count them without inspecting the style again.
    main_margin_start_auto: bool,
    main_margin_end_auto: bool,
    /// Resolved cross-axis margins (start, end) and whether they are `auto`.
    cross_margin: (f32, f32),
    cross_margin_start_auto: bool,
    cross_margin_end_auto: bool,

    main_min: Option<f32>,
    main_max: Option<f32>,

    grow: f32,
    shrink: f32,
}

/// One flex line resolved by the sizing pass.
///
/// The positioning pass reuses it instead of recomputing item margins, line
/// breaks and per-line cross sizes from the laid-out children.
#[derive(Clone, Default)]
pub(crate) struct FlexLinePlan {
    pub(crate) range: std::ops::Range<usize>,
    /// Cross size of the line, including any `align-content: stretch` growth.
    pub(crate) cross: f32,
    /// Sum of the items' outer main sizes plus the gaps between them.
    pub(crate) main_total: f32,
}

impl Default for FlexItemState {
    fn default() -> Self {
        Self {
            frozen_grow: false,
            frozen_shrink: false,
            main_size: 0.0,
            main_padding: (0.0, 0.0),
            main_border: (0.0, 0.0),
            main_margin: (0.0, 0.0),
            main_margin_start_auto: false,
            main_margin_end_auto: false,
            cross_margin: (0.0, 0.0),
            cross_margin_start_auto: false,
            cross_margin_end_auto: false,
            main_min: None,
            main_max: None,
            grow: 0.0,
            shrink: 1.0,
        }
    }
}

struct FlowCursor {
    x: f32,
    y: f32,
    current_x: f32,
    line_index: usize,
}

impl FlowCursor {
    fn pos(&self) -> (f32, f32) {
        (self.x, self.y)
    }

    fn line_ctx(&self) -> LineContext {
        LineContext {
            end_pos: self.pos(),
            current_x: self.current_x,
            margin_start: 0.0,
            margin_end: 0.0,
        }
    }

    fn update_from(&mut self, ctx: &LineContext) {
        self.x = ctx.end_pos.0;
        self.y = ctx.end_pos.1;
        self.current_x = ctx.current_x;
    }

    fn set_pos(&mut self, x: f32, y: f32) {
        self.x = x;
        self.y = y;
    }

    fn shift_y(&mut self, dy: f32) {
        self.y += dy;
    }
}

struct FlowAccum {
    prev_child_margin: f32,
    first_child_margin: f32,
    pending_advance: f32,
    /// True while no inline content has been placed on the current line.
    line_empty: bool,
    children_width: f32,
    children_height: f32,
    max_inline_line_height: f32,
    first_block_child_processed: bool,
    line_span_buf: Vec<LineSpan>,
}

struct FlowState {
    cursor: FlowCursor,
    accum: FlowAccum,
    padding: Edge,
    border: Edge,
    start_x: f32,
    end_y: f32,
    parent_current_x: f32,
    content_width_opt: Option<f32>,
    /// While an auto-width inline formatting context shrink-fits its content,
    /// the available width handed to children is progressively tightened to the
    /// computed content width (instead of the parent's raw available).
    tightened_available: Option<f32>,
    intrinsic_pass: bool,
    /// Whether sibling and parent-child margins should collapse.
    ///
    /// - `true`:  `InnerDisplay::Flow` — vertical margins collapse (CSS normal flow)
    /// - `false`: `InnerDisplay::FlowRoot` — margins are additive (new BFC)
    ///
    /// See: <https://www.w3.org/TR/CSS2/box.html#collapsing-margins>
    collapse_margins: bool,
}

impl FlowState {
    /// Starts a new line of inline content.
    ///
    /// A block child leaves its bottom margin in `prev_child_margin` so it can
    /// collapse with a following block. When inline content follows instead,
    /// that margin belongs above the line box: move the line cursor down by it
    /// once, so every inline box on the line shares the same origin.
    fn begin_inline_line(&mut self) {
        if self.accum.line_empty && self.accum.prev_child_margin > 0.0 {
            self.cursor.shift_y(self.accum.prev_child_margin);
            self.accum.prev_child_margin = 0.0;
        }
    }
}

struct FlexPlacementCtx {
    content_box: Rect,
    line_cross_offset: f32,
    cursor_main: f32,
    auto_unit: f32,
    gap_between: f32,
    gap: f32,
    reversed: bool,
}

/// Engine-internal layout context threaded through every layout pass.
///
/// Unlike the public [`crate::LayoutContext`] handed to custom objects, this
/// carries the full bookkeeping the engine needs: the containing block, the
/// actual free space and parent-assigned sizes for flex, and the inline-flow
/// line info. It is private to the crate and never exposed to custom layout
/// objects directly.
#[derive(Debug, Clone, Default)]
pub(crate) struct InternalLayoutContext {
    /// Containing block width for resolving percentages and intrinsic sizing.
    /// Independent of layout results.
    pub(crate) containing_block_width: Option<f32>,

    /// Containing block height for resolving percentages and intrinsic sizing.
    /// Independent of layout results.
    pub(crate) containing_block_height: Option<f32>,

    /// The actual free space available for layout after considering
    /// constraints such as sibling layout, margins, and line breaking.
    pub(crate) available_width: Option<f32>,

    /// Border-box width assigned by the parent (e.g. via flex stretch).
    pub(crate) parent_assigned_border_width: Option<f32>,

    /// Border-box height assigned by the parent (e.g. via flex stretch).
    pub(crate) parent_assigned_border_height: Option<f32>,

    /// Start position of the current line in parent coordinates.
    ///
    /// Only meaningful while laying out an inline-level object in an
    /// inline flow context; zero otherwise.
    pub(crate) start_pos: (f32, f32),

    /// Remaining inline size available on the current line before wrapping.
    ///
    /// Only meaningful while laying out an inline-level object in an
    /// inline flow context; zero otherwise.
    pub(crate) available_inline_size: f32,

    /// Line height of the containing inline formatting context.
    ///
    /// When an inline-level object's [`crate::LineSpan`]s occupy multiple
    /// lines, this value is used as the vertical advance between them.
    ///
    /// Only meaningful while laying out an inline-level object in an
    /// inline flow context; zero otherwise.
    pub(crate) line_height: f32,

    /// The block formatting context's floats and this flow's origin inside
    /// them, for float-aware in-line wrapping. `None` when the context does
    /// not participate in a flow formatting context (flex/grid items).
    pub(crate) space: Option<FloatSpaceState>,

    /// Viewport width, used for resolving `Vw` units.
    pub(crate) viewport_width: f32,

    /// Viewport height, used for resolving `Vh` units.
    pub(crate) viewport_height: f32,
}

impl InternalLayoutContext {
    /// Returns the containing-block size along the main axis.
    fn containing_block_main(&self, axis: Axis) -> Option<f32> {
        match axis {
            Axis::Horizontal => self.containing_block_width,
            Axis::Vertical => self.containing_block_height,
        }
    }

    /// Returns the containing-block size along the cross axis.
    fn containing_block_cross(&self, axis: Axis) -> Option<f32> {
        match axis {
            Axis::Horizontal => self.containing_block_height,
            Axis::Vertical => self.containing_block_width,
        }
    }
}

impl From<&InternalLayoutContext> for crate::LayoutContext {
    fn from(ctx: &InternalLayoutContext) -> Self {
        Self {
            containing_block_width: ctx.containing_block_width,
            containing_block_height: ctx.containing_block_height,
            start_pos: ctx.start_pos,
            available_inline_size: ctx.available_inline_size,
            float_space: ctx.space.as_ref().map(|s| s.avoider_with_origin(s.origin)),
            line_height: ctx.line_height,
            viewport_width: ctx.viewport_width,
            viewport_height: ctx.viewport_height,
        }
    }
}

// Provides helper methods to abstract width/height selection, reducing code duplication
// for row and column layout support.

/// Axis orientation
#[derive(Debug, Clone, Copy)]
pub enum Axis {
    Horizontal,
    Vertical,
}

impl Axis {
    #[inline]
    fn from_flex_direction(value: &FlexDirection) -> Axis {
        match value {
            FlexDirection::Row | FlexDirection::RowReverse => Axis::Horizontal,
            FlexDirection::Column | FlexDirection::ColumnReverse => Axis::Vertical,
        }
    }

    #[inline]
    fn is_reversed(value: &FlexDirection) -> bool {
        matches!(
            value,
            FlexDirection::RowReverse | FlexDirection::ColumnReverse
        )
    }

    #[inline]
    fn edge_main(&self, edge: &Edge) -> (f32, f32) {
        match self {
            Self::Horizontal => (edge.left, edge.right),
            Self::Vertical => (edge.top, edge.bottom),
        }
    }

    #[inline]
    fn rect_main(&self, rect: &Rect) -> f32 {
        match self {
            Axis::Horizontal => rect.width,
            Axis::Vertical => rect.height,
        }
    }

    #[inline]
    fn rect_cross(&self, rect: &Rect) -> f32 {
        match self {
            Axis::Horizontal => rect.height,
            Axis::Vertical => rect.width,
        }
    }

    #[inline]
    fn tuple_main(&self, (width, height): (f32, f32)) -> f32 {
        match self {
            Axis::Horizontal => width,
            Axis::Vertical => height,
        }
    }

    #[inline]
    fn tuple_cross(&self, (width, height): (f32, f32)) -> f32 {
        match self {
            Axis::Horizontal => height,
            Axis::Vertical => width,
        }
    }

    #[inline]
    fn size_main<'a>(&self, size: &'a crate::SizeStyle) -> &'a LengthOrAuto {
        match self {
            Axis::Horizontal => &size.width,
            Axis::Vertical => &size.height,
        }
    }

    #[inline]
    fn size_cross<'a>(&self, size: &'a crate::SizeStyle) -> &'a LengthOrAuto {
        match self {
            Axis::Horizontal => &size.height,
            Axis::Vertical => &size.width,
        }
    }

    #[inline]
    fn min_main<'a>(&self, size: &'a crate::SizeStyle) -> &'a LengthOrAuto {
        match self {
            Axis::Horizontal => &size.min_width,
            Axis::Vertical => &size.min_height,
        }
    }

    #[inline]
    fn max_main<'a>(&self, size: &'a crate::SizeStyle) -> &'a LengthOrAuto {
        match self {
            Axis::Horizontal => &size.max_width,
            Axis::Vertical => &size.max_height,
        }
    }

    #[inline]
    fn margin_cross_start<'a>(&self, s: &'a Spacing) -> &'a LengthOrAuto {
        match self {
            Axis::Horizontal => &s.margin_top,
            Axis::Vertical => &s.margin_left,
        }
    }

    #[inline]
    fn margin_cross_end<'a>(&self, s: &'a Spacing) -> &'a LengthOrAuto {
        match self {
            Axis::Horizontal => &s.margin_bottom,
            Axis::Vertical => &s.margin_right,
        }
    }

    #[inline]
    fn gap<'a>(&self, style: &'a Style) -> &'a LengthOrAuto {
        match self {
            Axis::Horizontal => &style.column_gap,
            Axis::Vertical => &style.row_gap,
        }
    }

    #[inline]
    fn cross_gap<'a>(&self, style: &'a Style) -> &'a LengthOrAuto {
        match self {
            Axis::Horizontal => &style.row_gap,
            Axis::Vertical => &style.column_gap,
        }
    }
}

pub struct LayoutEngine {
    /// Flex measurements for this invocation only. Final layout must still run:
    /// these entries describe content sizes, not descendant placement.
    flex_measurements: RefCell<HashMap<(usize, u64, u64), (f32, f32)>>,
    pub(crate) viewport_width: f32,
    pub(crate) viewport_height: f32,
    /// Whether the tree contains a float. Keeps the common no-float case on
    /// [`FloatSpaceState::empty`], which never allocates.
    pub(crate) has_floats: bool,
    /// Scratch buffer for flex item state, reused across layout passes to
    /// avoid per-flex-container heap allocations.
    pub(crate) flex_states: RefCell<Vec<FlexItemState>>,
    pub(crate) flex_line_ranges: RefCell<Vec<std::ops::Range<usize>>>,
    pub(crate) flex_resolved_lines: RefCell<Vec<FlexLinePlan>>,
    pub(crate) flex_outer_main_sizes: RefCell<Vec<f32>>,
    pub(crate) flex_line_cross_sizes: RefCell<Vec<f32>>,
    /// Item state and line plan from the flex sizing pass, consumed by the
    /// positioning pass that follows it.
    pub(crate) flex_plan_states: RefCell<Vec<FlexItemState>>,
    pub(crate) flex_plan_lines: RefCell<Vec<FlexLinePlan>>,
    pub(crate) flex_plan_ready: std::cell::Cell<bool>,
    /// Scratch buffer for grid slot construction (flattened `column_count *
    /// row_count` occupancy grid), reused across layout passes.
    pub(crate) grid_occupied: RefCell<Vec<bool>>,
    #[cfg(feature = "layout-bench")]
    layout_metrics: LayoutMetrics,
}

#[inline]
fn take_scratch<T>(cell: &RefCell<Vec<T>>) -> Vec<T> {
    let mut b = cell.borrow_mut();
    let mut v = std::mem::take(&mut *b);
    v.clear();
    v
}

#[inline]
fn restore_scratch<T>(cell: &RefCell<Vec<T>>, mut v: Vec<T>) {
    v.clear();
    let mut b = cell.borrow_mut();
    if v.capacity() > b.capacity() {
        *b = v;
    }
}

#[derive(Debug, Clone, Copy, Default)]
pub(crate) struct LineContext {
    /// End position of current line: (x, y)
    pub end_pos: (f32, f32),

    /// Current x offset in the flat inline coordinate space.
    pub current_x: f32,

    /// Collapsed top margin of the first child for parent-child margin collapsing.
    pub margin_start: f32,
    /// Collapsed bottom margin of the last child for parent-child margin collapsing.
    pub margin_end: f32,
}

pub(crate) const EMPTY_LINE_CONTEXT: LineContext = LineContext {
    end_pos: (0.0, 0.0),
    current_x: 0.0,
    margin_start: 0.0,
    margin_end: 0.0,
};

/// A floated box's outer (margin) extent, recorded in the coordinate space of
/// the block formatting context that owns it.
#[derive(Debug, Clone, Copy)]
pub(crate) struct FloatBox {
    pub(crate) side: crate::Float,
    /// Left edge of the margin box, in formatting-context coordinates.
    pub(crate) x: f32,
    /// Top edge of the margin box, in formatting-context coordinates.
    pub(crate) y: f32,
    /// Width of the margin box.
    pub(crate) w: f32,
    /// Height of the margin box.
    pub(crate) h: f32,
}

/// Computes the usable horizontal span `(start, end)` for an in-flow line at
/// vertical position `line_y` (relative to the start of the line).
///
/// Float coordinates are formatting-context-absolute; `origin` maps the
/// current flow's line space into that context's space. `begin` starts at
/// `0.0` and `end` is capped by `line_width` (the containing block width the
/// line is being laid out against). When floats on both sides leave no room,
/// `end` is clamped down to `start`.
pub(crate) fn floats_avail_at(
    floats: &[FloatBox],
    origin: (f32, f32),
    line_y: f32,
    line_width: f32,
) -> (f32, f32) {
    let y = origin.1 + line_y;
    let mut start = 0.0_f32;
    let mut end = line_width;
    for f in floats {
        if f.h <= 0.0 {
            continue;
        }
        if !(y >= f.y && y < f.y + f.h) {
            continue;
        }
        let rel = f.x - origin.0;
        match f.side {
            crate::Float::Left => start = start.max(rel + f.w),
            crate::Float::Right => end = end.min(rel),
            crate::Float::None => {}
        }
    }
    if end < start {
        // Floats from both sides collide on this line: nothing is usable.
        end = start;
    }
    (start.max(0.0), end)
}

/// The shared set of floats belonging to a block formatting context, visible
/// to every in-flow line box laid out inside it.
///
/// Plain `display: flow` containers share the float list with their parent
/// formatting context (the `Rc` is cloned), while `flow-root`, floated and
/// absolutely-positioned boxes (and flex/grid containers) establish a fresh
/// set. `origin` maps the current flow's line coordinates into the shared
/// context's coordinate space, so the same float list can be queried from
/// nested flows at different offsets.
#[derive(Debug, Clone)]
pub(crate) struct FloatSpaceState {
    pub(crate) floats: Option<Rc<RefCell<Vec<FloatBox>>>>,
    pub(crate) origin: (f32, f32),
    pub(crate) line_width: f32,
}

impl FloatSpaceState {
    #[inline]
    pub(crate) fn empty(line_width: f32) -> Self {
        Self {
            floats: None,
            origin: (0.0, 0.0),
            line_width,
        }
    }

    pub(crate) fn fresh(line_width: f32) -> Self {
        Self {
            floats: Some(Rc::new(RefCell::new(Vec::new()))),
            origin: (0.0, 0.0),
            line_width,
        }
    }

    /// Usable `(start, end)` horizontal span at flow-local line `y`.
    #[inline]
    pub(crate) fn avail_at(&self, line_y: f32) -> (f32, f32) {
        match &self.floats {
            Some(floats) => floats_avail_at(&floats.borrow(), self.origin, line_y, self.line_width),
            None => (0.0, self.line_width),
        }
    }

    pub(crate) fn place(&self, f: FloatBox) {
        if let Some(floats) = &self.floats {
            floats.borrow_mut().push(f);
        }
    }

    /// Bottom of the tallest `float: {side}` box in formatting-context
    /// coordinates, or `0.0` when there is none. Used for `clear:`.
    pub(crate) fn clear_bottom(&self, side: crate::Float) -> f32 {
        let Some(floats) = &self.floats else {
            return 0.0;
        };
        floats
            .borrow()
            .iter()
            .filter(|f| f.side == side && f.h > 0.0)
            .map(|f| f.y + f.h)
            .max_by(f32::total_cmp)
            .unwrap_or(0.0)
    }

    /// The greatest outer-top of any float currently in this formatting
    /// context, in formatting-context coordinates, or `None` when empty.
    ///
    /// CSS 2.1 9.5.1 rule 5: a floating box may not be placed higher than any
    /// floated (or block) box that precedes it in the source. Since floats are
    /// placed in source order, clamping a new float's top to this value
    /// enforces that rule.
    pub(crate) fn latest_top(&self) -> Option<f32> {
        let floats = self.floats.as_ref()?;
        floats
            .borrow()
            .iter()
            .filter(|f| f.h > 0.0)
            .map(|f| f.y)
            .max_by(f32::total_cmp)
    }

    /// Places a float of margin-box width `margin_w` on `side`, returning the
    /// flow-local `(margin_x, y)` of its margin box.
    ///
    /// Implements the CSS 2.1 9.5.1 placement order: the float is put as high
    /// as possible and then as far to `side` as possible. When it does not fit
    /// beside the floats already on its tentative line, it is shifted downward
    /// past obstructing floats until it fits (or no candidate helps, in which
    /// case it is placed in the lowest, widest slot). Candidate heights are the
    /// starting line plus every existing float's bottom below it; between those
    /// events the available span is constant, so testing them is sufficient.
    pub(crate) fn place_float_slot(
        &self,
        side: crate::Float,
        margin_w: f32,
        start_y: f32,
    ) -> (f32, f32) {
        let Some(floats_rc) = &self.floats else {
            let x = match side {
                crate::Float::Right => self.line_width - margin_w,
                _ => 0.0,
            };
            return (x, start_y);
        };
        let floats = floats_rc.borrow();
        let start_bfc = self.origin.1 + start_y;

        let mut candidates: Vec<f32> = Vec::with_capacity(floats.len() + 1);
        candidates.push(start_y);
        for f in floats.iter() {
            if f.h > 0.0 && f.y + f.h > start_bfc {
                candidates.push(f.y + f.h - self.origin.1);
            }
        }
        candidates.sort_by(f32::total_cmp);
        candidates.dedup_by(|a, b| (*a - *b).abs() <= 0.01);

        let x_for = |begin: f32, end: f32| match side {
            crate::Float::Right => end - margin_w,
            _ => begin,
        };

        for y in candidates.iter().copied() {
            let (begin, end) = floats_avail_at(&floats, self.origin, y, self.line_width);
            if (end - begin).max(0.0) >= margin_w {
                return (x_for(begin, end), y);
            }
        }

        let y = candidates.last().copied().unwrap_or(start_y);
        let (begin, end) = floats_avail_at(&floats, self.origin, y, self.line_width);
        (x_for(begin, end).max(begin), y)
    }

    /// Exposes this space to a custom layouter with a caller-supplied origin.
    pub(crate) fn avoider_with_origin(&self, origin: (f32, f32)) -> crate::FloatAvoider {
        crate::FloatAvoider {
            floats: self.floats.as_ref().map(Rc::clone),
            origin,
            line_width: self.line_width,
        }
    }
}

impl LayoutEngine {
    /// Main layout entry point.
    /// Initiates layout computation from the root node with specified viewport dimensions.
    pub fn layout(root: &mut LayoutNode, width: f32, height: f32) {
        let ctx = InternalLayoutContext {
            containing_block_width: Some(width),
            containing_block_height: Some(height),
            available_width: Some(width),
            parent_assigned_border_width: None,
            parent_assigned_border_height: None,
            viewport_width: width,
            viewport_height: height,
            ..Default::default()
        };

        // One walk refreshes the dirty flags, flattens `display: contents`
        // nodes and reports whether the whole-tree walks after layout have
        // anything to do at all, which they usually do not.
        let prep = crate::cache::prepare_pass(root);

        // A cached box may only be reused while the containing block and
        // viewport are unchanged, so cached boxes survive across passes and
        // repeated layouts of an unchanged tree stay cheap.
        let engine = LayoutEngine {
            flex_measurements: RefCell::new(HashMap::new()),
            viewport_width: width,
            viewport_height: height,
            has_floats: prep.has_floats,
            flex_states: RefCell::new(Vec::new()),
            flex_line_ranges: RefCell::new(Vec::new()),
            flex_resolved_lines: RefCell::new(Vec::new()),
            flex_outer_main_sizes: RefCell::new(Vec::new()),
            flex_line_cross_sizes: RefCell::new(Vec::new()),
            flex_plan_states: RefCell::new(Vec::new()),
            flex_plan_lines: RefCell::new(Vec::new()),
            flex_plan_ready: std::cell::Cell::new(false),
            grid_occupied: RefCell::new(Vec::new()),
            #[cfg(feature = "layout-bench")]
            layout_metrics: LayoutMetrics::new(),
        };

        let root_ctx = engine.layout_node(root, &ctx, EMPTY_LINE_CONTEXT, false);
        // The collapsed bottom margin (propagated via LineContext.margin_end)
        // extends below the document's content box. Since the document has no
        // parent to collapse with, include it in the document's border box
        // height so the scrollable area covers the full margin
        // (CSS 2.1 §8.3.1). Only border_box.height is adjusted; content_box
        // and padding_box are unchanged, matching the CSS box model where
        // margins sit outside the border box.
        if root_ctx.margin_end > 0.0 {
            if let LayoutBox::BlockBox(model) = &mut root.layout_box {
                model.border_box.height += root_ctx.margin_end;
                model.children_box.height += root_ctx.margin_end;
            }
        }
        // Every offset this walk applies comes from a non-`static` position,
        // so a wholly static tree (the common case) needs no walk at all.
        if prep.positioned {
            engine.apply_positioning(
                root,
                (0.0, 0.0),
                Rect {
                    x: 0.0,
                    y: 0.0,
                    width,
                    height,
                },
            );
        }

        // Only a pass that lifted a `display: contents` node left a restore
        // list behind.
        if prep.flattened {
            restore_flattened_children(root);
        }

        #[cfg(feature = "layout-bench")]
        println!(
            "layout calls    : {}",
            engine.layout_metrics.layout_call_count()
        );
        #[cfg(feature = "layout-bench")]
        println!(
            "cache match     : {}",
            engine.layout_metrics.cache_match_count()
        );
        #[cfg(feature = "layout-bench")]
        println!(
            "cache miss match: {}",
            engine.layout_metrics.cache_miss_match_count()
        );
    }

    /// Internal method for layout a node.
    /// Layouts a single node and its descendants.
    #[must_use]
    fn layout_node(
        &self,
        node: &mut LayoutNode,
        ctx: &InternalLayoutContext,
        line_ctx: LineContext,
        intrinsic_pass: bool,
    ) -> LineContext {
        // Check cache before hashing so leaf nodes and cold slots pay no key cost.
        // A dirty node was touched since the last pass: skip the cache and
        // recompute.
        let slot_index = intrinsic_pass as usize;
        let key = crate::cache::make_layout_key(ctx, self);

        if !node.subtree_dirty {
            if let Some((cached_key, (cached_layout_box, cached_line_ctx))) =
                &node.layout_box_cache[slot_index]
            {
                if *cached_key == key {
                    #[cfg(feature = "layout-bench")]
                    self.layout_metrics.count_cache_match();
                    node.layout_box = cached_layout_box.clone();
                    return *cached_line_ctx;
                }
            }
        }

        #[cfg(feature = "layout-bench")]
        self.layout_metrics.count_cache_miss_match();
        #[cfg(feature = "layout-bench")]
        self.layout_metrics.count_layout_call();

        let out = self.layout_by_display(node, ctx, line_ctx, intrinsic_pass);

        // The subtree's version fold was already refreshed before layout ran,
        // so a node that had to be laid out only needs the flag cleared: the
        // next pass compares the same fold and reuses the box below.
        node.subtree_dirty = false;

        // Leaf nodes (those without children) are never re-referenced from the
        // cache within the same pass, and a second layout either reaches the root
        // hit or recomputes everything, so leaves need no cache entry. Skipping
        // the write clone (LayoutBox::clone) for leaves reduces the initial cost.
        if !node.children.is_empty() {
            node.layout_box_cache[slot_index] = Some((key, (node.layout_box.clone(), out)));
        }

        out
    }

    fn layout_by_display(
        &self,
        node: &mut LayoutNode,
        ctx: &InternalLayoutContext,
        line_ctx: LineContext,
        intrinsic_pass: bool,
    ) -> LineContext {
        match node.style.display {
            Display::None | Display::Contents => {
                // `display: contents` nodes are normally flattened away during
                // child collection, so they never reach here. As a safety net,
                // treat them like `display: none`: no layout box.
                node.layout_box = LayoutBox::None;
                line_ctx
            }
            Display::OutsideInner {
                outer: OuterDisplay::Block,
                ..
            } => self.layout_block_level(node, ctx, line_ctx, intrinsic_pass),
            Display::OutsideInner {
                outer: OuterDisplay::Inline,
                ..
            } => self.layout_inline_level(node, ctx, line_ctx, intrinsic_pass),
        }
    }

    fn layout_block_level(
        &self,
        node: &mut LayoutNode,
        ctx: &InternalLayoutContext,
        line_ctx: LineContext,
        intrinsic_pass: bool,
    ) -> LineContext {
        let ((mut content_width_opt, mut content_height_opt), border, padding) =
            self.resolve_base_content_size_and_spacing(node, ctx);

        // Out-of-flow boxes with an `auto` dimension bounded by both opposite
        // offsets stretch to fill the containing block between them.
        if node.style.position.kind.is_out_of_flow() {
            let margin = self.resolve_margin(node, ctx);
            let (stretch_width, stretch_height) =
                self.resolve_out_of_flow_stretch(node, ctx, &border, &padding, &margin);
            content_width_opt = content_width_opt.or(stretch_width);
            content_height_opt = content_height_opt.or(stretch_height);
        }

        // --- Intrinsic pass ---
        if intrinsic_pass && let (Some(cw), Some(ch)) = (content_width_opt, content_height_opt) {
            let box_model = create_box_model(cw, ch, 0.0, 0.0, padding, border);

            node.layout_box = LayoutBox::BlockBox(box_model);

            return LineContext {
                end_pos: (0.0, line_ctx.end_pos.1 + ch),
                ..line_ctx
            };
        }

        // In-flow block boxes with an `auto` width stretch to the available
        // width. Out-of-flow (absolute/fixed) boxes shrink-to-fit instead,
        // so keep `auto` as `None` to let the inner display shrink-wrap
        // around its content.
        let content_width_opt = if node.style.position.kind.is_out_of_flow() {
            content_width_opt
        } else {
            content_width_opt.or(ctx.available_width.map(|v| {
                let padding_border_edge = border.left + border.right + padding.left + padding.right;
                let value = v - padding_border_edge;

                self.apply_size_constraints(
                    value,
                    &node.style.size,
                    ctx,
                    true,
                    &node.style.box_sizing,
                    padding_border_edge,
                )
            }))
        };

        self.layout_by_inner_display(
            node,
            ctx,
            line_ctx,
            (content_width_opt, content_height_opt),
            border,
            padding,
            intrinsic_pass,
        )
    }

    fn layout_inline_level(
        &self,
        node: &mut LayoutNode,
        ctx: &InternalLayoutContext,
        line_ctx: LineContext,
        intrinsic_pass: bool,
    ) -> LineContext {
        let ((content_width_opt, content_height_opt), border, padding) =
            self.resolve_base_content_size_and_spacing(node, ctx);

        self.layout_by_inner_display(
            node,
            ctx,
            line_ctx,
            (content_width_opt, content_height_opt),
            border,
            padding,
            intrinsic_pass,
        )
    }

    fn layout_by_inner_display(
        &self,
        node: &mut LayoutNode,
        ctx: &InternalLayoutContext,
        line_ctx: LineContext,
        size_opt: (Option<f32>, Option<f32>),
        border: Edge,
        padding: Edge,
        intrinsic_pass: bool,
    ) -> LineContext {
        match node.style.display.inner() {
            Some(InnerDisplay::Flow | InnerDisplay::FlowRoot) => self.layout_flow(
                node,
                ctx,
                line_ctx,
                size_opt,
                border,
                padding,
                intrinsic_pass,
            ),
            Some(InnerDisplay::Flex) => self.layout_flex(
                node,
                ctx,
                line_ctx,
                size_opt,
                border,
                padding,
                intrinsic_pass,
            ),
            Some(InnerDisplay::Grid) => self.layout_grid(
                node,
                ctx,
                line_ctx,
                size_opt,
                border,
                padding,
                intrinsic_pass,
            ),
            None => self.layout_flow(
                node,
                ctx,
                line_ctx,
                size_opt,
                border,
                padding,
                intrinsic_pass,
            ),
        }
    }

    fn layout_grid(
        &self,
        node: &mut LayoutNode,
        ctx: &InternalLayoutContext,
        line_ctx: LineContext,
        content_size_opt: (Option<f32>, Option<f32>),
        _border: Edge,
        _padding: Edge,
        intrinsic_pass: bool,
    ) -> LineContext {
        let (content_width_opt, content_height_opt) = content_size_opt;
        let column_gap = node
            .style
            .column_gap
            .resolve_with(content_width_opt, self.viewport_width, self.viewport_height)
            .unwrap_or(0.0)
            .max(0.0);
        let row_gap = node
            .style
            .row_gap
            .resolve_with(
                content_height_opt,
                self.viewport_width,
                self.viewport_height,
            )
            .unwrap_or(0.0)
            .max(0.0);

        let base_ctx = InternalLayoutContext {
            containing_block_width: content_width_opt.or(ctx.containing_block_width),
            containing_block_height: content_height_opt,
            available_width: None,
            parent_assigned_border_width: None,
            parent_assigned_border_height: None,
            viewport_width: ctx.viewport_width,
            viewport_height: ctx.viewport_height,
            ..Default::default()
        };
        self.layout_out_of_flow_node_children(node, &base_ctx, intrinsic_pass);

        let mut items = std::mem::take(&mut node.items_buf);
        items.clear();
        items.extend(
            LayoutItems::new(&node.children)
                .filter(|item| item_participates_in_normal_flow(&node.children, item)),
        );
        let item_count = items.len();
        let columns = expand_grid_tracks(
            &node.style.grid_template_columns,
            content_width_opt,
            column_gap,
            item_count,
            self.viewport_width,
            self.viewport_height,
        );
        let rows = expand_grid_tracks(
            &node.style.grid_template_rows,
            content_height_opt,
            row_gap,
            item_count,
            self.viewport_width,
            self.viewport_height,
        );
        let area_column_count = node
            .style
            .grid_template_areas
            .iter()
            .map(Vec::len)
            .max()
            .unwrap_or(0);
        let mut occupied = self.grid_occupied.borrow_mut();
        let mut slots = build_grid_slots(
            node,
            &items,
            columns.len().max(area_column_count),
            &mut *occupied,
        );
        drop(occupied);
        node.items_buf = items;

        for slot in &mut slots {
            let mut measure_ctx = base_ctx.clone();
            // Measure grid items at their intrinsic (shrink-to-fit) width
            // rather than stretching to the container's content width.
            // Otherwise `auto` tracks inflate to the full container width
            // and starve `1fr` / `minmax(0px, 1fr)` tracks.
            measure_ctx.available_width = None;
            measure_ctx.containing_block_width = None;
            let (width, height) = self.measure_grid_item(node, &slot.item, &measure_ctx, true);
            let margins = match slot.item {
                LayoutItem::Node(index) => {
                    self.resolve_margin(node.children[index].node().unwrap(), &measure_ctx)
                }
                _ => EdgeOption::default(),
            }
            .unwrap_or_default();
            let margin_width = margins.left + margins.right;
            (slot.intrinsic_min_width, slot.intrinsic_width) = match slot.item {
                LayoutItem::Node(index) => {
                    let child = node.children[index].node().unwrap();
                    let widths = self.intrinsic_widths_for_node(child, &measure_ctx);
                    slot.intrinsic_min_content_width = widths.min;
                    slot.intrinsic_max_content_width = widths.max;
                    (widths.min + margin_width, widths.max + margin_width)
                }
                _ => (width + margin_width, width + margin_width),
            };
            slot.intrinsic_height = height;
        }

        let column_count = slots
            .iter()
            .map(|slot| slot.column + slot.column_span)
            .max()
            .unwrap_or(1)
            .max(columns.len())
            .max(area_column_count)
            .max(1);
        let row_count = slots
            .iter()
            .map(|slot| slot.row + slot.row_span)
            .max()
            .unwrap_or(1)
            .max(rows.len())
            .max(node.style.grid_template_areas.len())
            .max(1);

        let mut column_intrinsic_min = vec![0.0f32; column_count];
        let mut column_intrinsic_max = vec![0.0f32; column_count];
        let mut row_intrinsic = vec![0.0f32; row_count];
        for slot in &slots {
            if slot.column_span == 1 {
                column_intrinsic_min[slot.column] =
                    column_intrinsic_min[slot.column].max(slot.intrinsic_min_width);
                column_intrinsic_max[slot.column] =
                    column_intrinsic_max[slot.column].max(slot.intrinsic_width);
            }
            if slot.row_span == 1 {
                row_intrinsic[slot.row] = row_intrinsic[slot.row].max(slot.intrinsic_height);
            }
        }

        let columns = resolve_grid_tracks(
            &columns,
            column_count,
            if intrinsic_pass {
                content_width_opt.or(ctx.containing_block_width)
            } else {
                content_width_opt
                    .or(ctx.containing_block_width)
                    .or(Some(self.viewport_width))
            },
            column_gap,
            &column_intrinsic_min,
            &column_intrinsic_max,
            None,
            self.viewport_width,
            self.viewport_height,
        );

        // Only now are the columns definite, which is what an item's ratio
        // needs to transfer a height to its row.
        if !intrinsic_pass {
            self.apply_grid_aspect_ratios(
                node,
                &slots,
                &columns,
                column_gap,
                &mut row_intrinsic,
                &base_ctx,
            );
        }

        let rows = resolve_grid_tracks(
            &rows,
            row_count,
            content_height_opt,
            row_gap,
            &row_intrinsic,
            &row_intrinsic,
            if node.style.align_content == AlignContent::Stretch {
                content_height_opt
            } else {
                None
            },
            self.viewport_width,
            self.viewport_height,
        );

        let padding = self.resolve_padding(node, ctx);
        let border = self.resolve_border(node, ctx);

        let children_width =
            columns.iter().sum::<f32>() + column_gap * column_count.saturating_sub(1) as f32;
        let children_height =
            rows.iter().sum::<f32>() + row_gap * row_count.saturating_sub(1) as f32;

        let width_before_constraints = content_width_opt.unwrap_or(children_width);
        let height_before_constraints = content_height_opt.unwrap_or(children_height);
        let final_width = self.apply_size_constraints(
            width_before_constraints,
            &node.style.size,
            ctx,
            true,
            &node.style.box_sizing,
            padding.left + padding.right + border.left + border.right,
        );

        let final_height = self.apply_size_constraints(
            height_before_constraints,
            &node.style.size,
            ctx,
            false,
            &node.style.box_sizing,
            padding.top + padding.bottom + border.top + border.bottom,
        );

        node.layout_box = LayoutBox::BlockBox(create_box_model(
            final_width,
            final_height,
            children_width,
            children_height,
            padding,
            border,
        ));

        if !intrinsic_pass {
            self.place_grid_items(
                node, &slots, &columns, &rows, column_gap, row_gap, &base_ctx,
            );
        }

        enforce_fixed_layout_height(node);

        LineContext {
            end_pos: match node.style.display.outer() {
                Some(OuterDisplay::Block) => {
                    (0.0, line_ctx.end_pos.1 + node.layout_box.height_box())
                }
                _ => (
                    line_ctx.end_pos.0 + node.layout_box.width_box(),
                    line_ctx.end_pos.1,
                ),
            },
            current_x: line_ctx.current_x + node.layout_box.width_box(),
            margin_start: 0.0,
            margin_end: 0.0,
        }
    }

    fn measure_grid_item(
        &self,
        node: &mut LayoutNode,
        item: &LayoutItem,
        ctx: &InternalLayoutContext,
        intrinsic_pass: bool,
    ) -> (f32, f32) {
        match *item {
            LayoutItem::Node(index) => {
                let child = node.children[index].node_mut().unwrap();
                let _ = self.layout_node(child, ctx, EMPTY_LINE_CONTEXT, intrinsic_pass);
                // A grid item contributes its outer (margin) size to track
                // sizing (CSS Grid §12.5), so the cell size it needs includes
                // its margins.
                let margins = self.resolve_margin(child, ctx).unwrap_or_default();
                (
                    child.layout_box.width_box() + margins.left + margins.right,
                    child.layout_box.height_box() + margins.top + margins.bottom,
                )
            }
            LayoutItem::Fragments(start, end) => {
                let range = start..end;
                let line_height = resolved_fragment_line_height(
                    &node.children,
                    range.clone(),
                    node.style.line_height.resolve_with(
                        None,
                        self.viewport_width,
                        self.viewport_height,
                    ),
                );
                let (width, height, _) = flow_fragment_range(
                    &mut node.children,
                    range.clone(),
                    EMPTY_LINE_CONTEXT,
                    0,
                    line_height,
                    ctx.available_width.unwrap_or(self.viewport_width),
                );
                (width, height)
            }
            LayoutItem::Custom(index) => {
                let object = node.children[index].custom_child().unwrap();
                let measured = object.layouter().measure(&crate::LayoutContext::from(ctx));
                (measured.width, measured.height)
            }
        }
    }

    /// Computes the min-content and max-content widths of a flow container's
    /// contents, following the intrinsic sizing rules of CSS 2.1 §10.3.9.
    ///
    /// Inline-level content contributes to a line: its max-content width is
    /// the sum of the inline items and its min-content width is the widest
    /// item, since a line may break between items. Block-level content is
    /// stacked, so it contributes its own intrinsic widths directly. Forced
    /// line breaks end the current inline line.
    fn measure_flow_intrinsic_width(
        &self,
        node: &LayoutNode,
        ctx: &InternalLayoutContext,
    ) -> IntrinsicWidths {
        let mut result = IntrinsicWidths::default();
        let mut line_max = 0.0;
        let mut line_min = 0.0;
        let mut has_line = false;

        for item in LayoutItems::new(&node.children) {
            match item {
                LayoutItem::Fragments(start, end) => {
                    for child in &node.children[start..end] {
                        let Some(fragment) = child.fragment() else {
                            continue;
                        };
                        if fragment.node.is_line_break() {
                            flush_intrinsic_line(
                                &mut result,
                                &mut line_max,
                                &mut line_min,
                                &mut has_line,
                            );
                        } else {
                            let width = fragment.node.width().max(0.0);
                            line_max += width;
                            line_min = line_min.max(width);
                            has_line = true;
                        }
                    }
                }
                LayoutItem::Node(index) => {
                    let child = node.children[index].node().unwrap();
                    if child.style.display == Display::None
                        || child.style.position.kind.is_out_of_flow()
                    {
                        continue;
                    }

                    let widths = self.intrinsic_widths_for_node(child, ctx);
                    let margin = self.resolve_margin(child, ctx);
                    let margin_w = margin.left.unwrap_or(0.0) + margin.right.unwrap_or(0.0);
                    let outer_min = (widths.min + margin_w).max(0.0);
                    let outer_max = (widths.max + margin_w).max(0.0);

                    if child.style.display.outer() == Some(OuterDisplay::Inline) {
                        line_max += outer_max;
                        line_min = line_min.max(outer_min);
                        has_line = true;
                    } else {
                        flush_intrinsic_line(
                            &mut result,
                            &mut line_max,
                            &mut line_min,
                            &mut has_line,
                        );
                        result.min = result.min.max(outer_min);
                        result.max = result.max.max(outer_max);
                    }
                }
                LayoutItem::Custom(index) => {
                    let object = node.children[index].custom_child().unwrap();
                    let style = object.style();
                    if style.display == Display::None || style.position.kind.is_out_of_flow() {
                        continue;
                    }

                    let measured = object.layouter().measure(&crate::LayoutContext::from(ctx));
                    let width = measured.width.max(0.0);

                    if style.display.outer() == Some(OuterDisplay::Inline) {
                        line_max += width;
                        line_min = line_min.max(width);
                        has_line = true;
                    } else {
                        flush_intrinsic_line(
                            &mut result,
                            &mut line_max,
                            &mut line_min,
                            &mut has_line,
                        );
                        result.min = result.min.max(width);
                        result.max = result.max.max(width);
                    }
                }
            }
        }

        flush_intrinsic_line(&mut result, &mut line_max, &mut line_min, &mut has_line);
        result
    }

    /// Returns the min-content and max-content border-box widths of `node`.
    fn intrinsic_widths_for_node(
        &self,
        node: &LayoutNode,
        ctx: &InternalLayoutContext,
    ) -> IntrinsicWidths {
        let style = &node.style;
        if style.display == Display::None {
            return IntrinsicWidths::default();
        }

        let padding = self.resolve_padding(node, ctx);
        let border = self.resolve_border(node, ctx);
        let pb_w = padding.left + padding.right + border.left + border.right;

        let mut content = match style.size.width.resolve_with(
            ctx.containing_block_width,
            self.viewport_width,
            self.viewport_height,
        ) {
            Some(width) => {
                let width = resolve_content_size_with_box_sizing(
                    &style.box_sizing,
                    width,
                    (padding.left, padding.right),
                    (border.left, border.right),
                );
                IntrinsicWidths {
                    min: width,
                    max: width,
                }
            }
            None => match style.display.inner() {
                Some(InnerDisplay::Flow) | Some(InnerDisplay::FlowRoot) => {
                    self.measure_flow_intrinsic_width(node, ctx)
                }
                Some(InnerDisplay::Flex) => self.measure_flex_intrinsic_width(node, ctx),
                Some(InnerDisplay::Grid) => self.measure_grid_intrinsic_width(node, ctx),
                None => IntrinsicWidths::default(),
            },
        };

        content.min = self
            .apply_size_constraints(content.min, &style.size, ctx, true, &style.box_sizing, pb_w)
            .max(0.0);
        content.max = self
            .apply_size_constraints(content.max, &style.size, ctx, true, &style.box_sizing, pb_w)
            .max(0.0)
            .max(content.min);

        IntrinsicWidths {
            min: content.min + pb_w,
            max: content.max + pb_w,
        }
    }

    fn measure_flex_intrinsic_width(
        &self,
        node: &LayoutNode,
        ctx: &InternalLayoutContext,
    ) -> IntrinsicWidths {
        let is_row = matches!(
            node.style.flex_direction,
            FlexDirection::Row | FlexDirection::RowReverse
        );
        let gap = if is_row {
            &node.style.column_gap
        } else {
            &node.style.row_gap
        }
        .resolve_with(
            ctx.containing_block_width,
            self.viewport_width,
            self.viewport_height,
        )
        .unwrap_or(0.0)
        .max(0.0);

        let mut min = 0.0_f32;
        let mut max = 0.0_f32;
        let mut item_count = 0usize;

        for item in LayoutItems::new(&node.children) {
            let width = match item {
                LayoutItem::Fragments(start, end) => node.children[start..end]
                    .iter()
                    .filter_map(|child| child.fragment())
                    .map(|fragment| fragment.node.width().max(0.0))
                    .sum::<f32>(),
                LayoutItem::Node(index) => {
                    let child = node.children[index].node().unwrap();
                    if child.style.display == Display::None
                        || child.style.position.kind.is_out_of_flow()
                    {
                        continue;
                    }
                    let widths = self.intrinsic_widths_for_node(child, ctx);
                    let margin = self.resolve_margin(child, ctx);
                    widths.max + margin.left.unwrap_or(0.0) + margin.right.unwrap_or(0.0)
                }
                LayoutItem::Custom(index) => {
                    let object = node.children[index].custom_child().unwrap();
                    let style = object.style();
                    if style.display == Display::None || style.position.kind.is_out_of_flow() {
                        continue;
                    }
                    let measured = object.layouter().measure(&crate::LayoutContext::from(ctx));
                    measured.width.max(0.0)
                }
            };

            if is_row {
                max += width;
                min = min.max(width);
                item_count += 1;
            } else {
                max = max.max(width);
                min = min.max(width);
            }
        }

        if is_row && item_count > 1 {
            max += gap * (item_count - 1) as f32;
        }

        IntrinsicWidths { min, max }
    }

    fn measure_grid_intrinsic_width(
        &self,
        node: &LayoutNode,
        ctx: &InternalLayoutContext,
    ) -> IntrinsicWidths {
        let mut min = 0.0_f32;
        let mut max = 0.0_f32;

        for item in LayoutItems::new(&node.children) {
            let width = match item {
                LayoutItem::Fragments(start, end) => node.children[start..end]
                    .iter()
                    .filter_map(|child| child.fragment())
                    .map(|fragment| fragment.node.width().max(0.0))
                    .sum::<f32>(),
                LayoutItem::Node(index) => {
                    let child = node.children[index].node().unwrap();
                    if child.style.display == Display::None
                        || child.style.position.kind.is_out_of_flow()
                    {
                        continue;
                    }
                    let widths = self.intrinsic_widths_for_node(child, ctx);
                    let margin = self.resolve_margin(child, ctx);
                    widths.max + margin.left.unwrap_or(0.0) + margin.right.unwrap_or(0.0)
                }
                LayoutItem::Custom(index) => {
                    let object = node.children[index].custom_child().unwrap();
                    let style = object.style();
                    if style.display == Display::None || style.position.kind.is_out_of_flow() {
                        continue;
                    }
                    let measured = object.layouter().measure(&crate::LayoutContext::from(ctx));
                    measured.width.max(0.0)
                }
            };

            min = min.max(width);
            max = max.max(width);
        }

        IntrinsicWidths { min, max }
    }

    #[allow(clippy::too_many_arguments)]
    fn place_grid_items(
        &self,
        node: &mut LayoutNode,
        slots: &[GridItemSlot],
        columns: &[f32],
        rows: &[f32],
        column_gap: f32,
        row_gap: f32,
        base_ctx: &InternalLayoutContext,
    ) {
        for slot in slots {
            let x = columns[..slot.column].iter().sum::<f32>() + column_gap * slot.column as f32;
            let y = rows[..slot.row].iter().sum::<f32>() + row_gap * slot.row as f32;
            let width = columns[slot.column..slot.column + slot.column_span]
                .iter()
                .sum::<f32>()
                + column_gap * slot.column_span.saturating_sub(1) as f32;
            let height = rows[slot.row..slot.row + slot.row_span].iter().sum::<f32>()
                + row_gap * slot.row_span.saturating_sub(1) as f32;

            match slot.item {
                LayoutItem::Node(index) => {
                    let child = node.children[index].node_mut().unwrap();

                    let justify = child
                        .style
                        .item_style
                        .justify_self
                        .unwrap_or(node.style.justify_items);
                    let align = child
                        .style
                        .item_style
                        .align_self
                        .unwrap_or(node.style.align_items);
                    let margins = self.resolve_margin(child, base_ctx);
                    let resolved_margins = margins;
                    let justify_stretches = matches!(justify, JustifyItems::Stretch)
                        && resolved_margins.left.is_some()
                        && resolved_margins.right.is_some();
                    let align_stretches = matches!(align, AlignItems::Stretch)
                        && resolved_margins.top.is_some()
                        && resolved_margins.bottom.is_some();
                    // The item's margin box fills the grid area.
                    let margins = resolved_margins.unwrap_or_default();
                    let area_width = (width - margins.left - margins.right).max(0.0);
                    let area_height = (height - margins.top - margins.bottom).max(0.0);

                    let assigned_width = if matches!(child.style.size.width, LengthOrAuto::Auto) {
                        Some(if justify_stretches {
                            area_width
                        } else {
                            // パス1の intrinsic 測定結果を再利用し、
                            // intrinsic_widths_for_node の再計算を避ける。
                            let intrinsic_min = slot.intrinsic_min_content_width;
                            let intrinsic_max = slot.intrinsic_max_content_width;
                            intrinsic_max.min(intrinsic_min.max(area_width))
                        })
                    } else {
                        None
                    };
                    let assigned_height = (align_stretches
                        && matches!(child.style.size.height, LengthOrAuto::Auto))
                    .then_some(area_height);
                    let child_ctx = InternalLayoutContext {
                        containing_block_width: Some(area_width),
                        containing_block_height: Some(area_height),
                        available_width: Some(area_width),
                        parent_assigned_border_width: assigned_width,
                        parent_assigned_border_height: assigned_height,
                        space: None,
                        ..*base_ctx
                    };
                    let _ = self.layout_node(child, &child_ctx, EMPTY_LINE_CONTEXT, false);

                    let child_width = child.layout_box.width_box();
                    let child_height = child.layout_box.height_box();
                    let offset_x = resolve_justify_position(
                        justify,
                        child_width + margins.left + margins.right,
                        width,
                    ) + margins.left;
                    let offset_y = resolve_align_position(
                        align,
                        child_height + margins.top + margins.bottom,
                        height,
                    ) + margins.top;

                    child
                        .layout_box
                        .shift_with_spans(x + offset_x, y + offset_y);
                }
                LayoutItem::Fragments(start, end) => {
                    let range = start..end;
                    let line_height = resolved_fragment_line_height(
                        &node.children,
                        range.clone(),
                        node.style.line_height.resolve_with(
                            None,
                            self.viewport_width,
                            self.viewport_height,
                        ),
                    );
                    let _ = flow_fragment_range(
                        &mut node.children,
                        range.clone(),
                        LineContext {
                            end_pos: (x, y),
                            current_x: x,
                            margin_start: 0.0,
                            margin_end: 0.0,
                        },
                        0,
                        line_height,
                        x + width,
                    );
                }
                LayoutItem::Custom(index) => {
                    let object = node.children[index].custom_child_mut().unwrap();
                    let measured = object
                        .layouter()
                        .measure(&crate::LayoutContext::from(base_ctx));
                    let box_width = if node.style.align_items == AlignItems::Stretch {
                        width
                    } else {
                        measured.width
                    };
                    let box_height = if node.style.align_items == AlignItems::Stretch {
                        height
                    } else {
                        measured.height
                    };
                    let mut box_model = create_box_model(
                        box_width,
                        box_height,
                        box_width,
                        box_height,
                        Edge::default(),
                        Edge::default(),
                    );
                    box_model.shift(x, y);
                    object.set_result(CustomObjectResult {
                        spans: Vec::new(),
                        box_model,
                    });
                }
            }
        }
    }

    /// TODO:
    /// Optimize for layout contexts.
    /// - Avoid allocate unnecessary.
    ///
    /// Fixes child height calculation.
    /// - Needs to account for the line layout algorithm.
    fn layout_flow(
        &self,
        node: &mut LayoutNode,
        ctx: &InternalLayoutContext,
        line_ctx: LineContext,
        content_size_opt: (Option<f32>, Option<f32>),
        border: Edge,
        padding: Edge,
        intrinsic_pass: bool,
    ) -> LineContext {
        let (mut content_width_opt, content_height_opt) = content_size_opt;

        let LineContext {
            end_pos: (_, end_y),
            current_x: parent_current_x,
            ..
        } = line_ctx;

        let line_height = node
            .style
            .line_height
            .resolve_with(None, self.viewport_width, self.viewport_height)
            .unwrap_or_default();

        // Auto-width inline formatting contexts (inline-block / flow-root) are
        // shrink-to-fit. CSS 2.1 §10.3.9 defines the used width as:
        //
        //     min(max(preferred minimum width, available width), preferred width)
        //
        // Measure the intrinsic widths before laying out the contents so the
        // inner flow is laid out against the final width from the start. The
        // previous approach re-ran the flow with the previously laid-out
        // content width, which does not converge for centered/right-aligned
        // content and can leave child boxes sized against an indefinite
        // containing block.
        let shrink_to_fit = node.style.display.outer() == Some(OuterDisplay::Inline)
            && node.style.display.inner() == Some(InnerDisplay::FlowRoot)
            && content_width_opt.is_none();

        if shrink_to_fit {
            let pb_w = padding.left + padding.right + border.left + border.right;
            let available_content = ctx.available_width.map(|width| (width - pb_w).max(0.0));
            let intrinsic = self.measure_flow_intrinsic_width(node, ctx);
            let preferred_min = intrinsic.min.max(0.0);
            let preferred = intrinsic.max.max(0.0);
            let used = match available_content {
                Some(available) => preferred.min(preferred_min.max(available)),
                None => preferred,
            };
            content_width_opt = Some(self.apply_size_constraints(
                used,
                &node.style.size,
                ctx,
                true,
                &node.style.box_sizing,
                pb_w,
            ));
        }

        let effective_available = ctx.available_width;
        let outbox_width = content_width_opt
            .or(effective_available)
            .or(ctx.containing_block_width)
            .unwrap_or(self.viewport_width);

        let state = {
            // The flow's block formatting context for floats. A `flow-root`
            // (including floats, which are blockified to flow-root) and any
            // out-of-flow box begin a fresh float list; plain `display: flow`
            // containers share the list of their parent formatting context
            // (whose `origin` was pointed at this flow before descending).
            let fresh_bfc = node.style.display.inner() == Some(InnerDisplay::FlowRoot)
                || node.style.position.kind.is_out_of_flow();
            let flow_space = match ctx.space.as_ref().filter(|_| !fresh_bfc) {
                Some(parent) => FloatSpaceState {
                    floats: parent.floats.as_ref().map(Rc::clone),
                    origin: parent.origin,
                    line_width: outbox_width,
                },
                None if self.has_floats => FloatSpaceState::fresh(outbox_width),
                None => FloatSpaceState::empty(outbox_width),
            };

            let base_ctx_for_child = InternalLayoutContext {
                containing_block_width: content_width_opt.or(ctx.containing_block_width),
                containing_block_height: content_height_opt,
                available_width: content_width_opt.or(effective_available),
                parent_assigned_border_width: None,
                parent_assigned_border_height: None,
                space: Some(flow_space.clone()),
                viewport_width: ctx.viewport_width,
                viewport_height: ctx.viewport_height,
                ..Default::default()
            };

            let mut state = FlowState {
                cursor: FlowCursor {
                    // An inline-level flow root (inline-block) establishes a new
                    // formatting context whose contents are laid out relative to
                    // its own content box, not relative to the position of the
                    // parent's line. Starting the cursor at the parent's line
                    // position would turn that position (a coordinate) into a
                    // width — e.g. `available_inline_size = outbox_width -
                    // cursor.x` would go negative and text would wrap every
                    // cluster. The absolute position is still carried by
                    // `start_x` (used for the atomic span's `line_pos`), and the
                    // parent re-applies its own line position when shifting the
                    // child box and its spans.
                    x: if node.style.display.inner() == Some(InnerDisplay::FlowRoot) {
                        0.0
                    } else {
                        line_ctx.end_pos.0
                    },
                    y: end_y,
                    current_x: 0.0,
                    line_index: 0,
                },
                accum: FlowAccum {
                    prev_child_margin: 0.0,
                    first_child_margin: 0.0,
                    pending_advance: 0.0,
                    line_empty: true,
                    children_width: 0.0,
                    children_height: 0.0,
                    max_inline_line_height: line_height,
                    first_block_child_processed: false,
                    line_span_buf: Vec::new(),
                },
                padding,
                border,
                start_x: line_ctx.end_pos.0,
                end_y,
                parent_current_x,
                content_width_opt,
                tightened_available: None,
                intrinsic_pass,
                // Only InnerDisplay::Flow collapses margins.
                // FlowRoot (flow-root / inline-block) establishes a new
                // Block Formatting Context, which isolates margin collapsing.
                collapse_margins: node.style.display.inner() == Some(InnerDisplay::Flow),
            };

            let mut items = std::mem::take(&mut node.items_buf);
            items.extend(LayoutItems::new(&node.children));
            for item in items.drain(..) {
                match item {
                    LayoutItem::Fragments(start, end) => {
                        let range = start..end;
                        self.process_flow_fragment_item(
                            node,
                            range,
                            outbox_width,
                            line_height,
                            &flow_space,
                            &mut state,
                        )
                    }
                    LayoutItem::Node(i) => self.process_flow_node_item(
                        node,
                        i,
                        ctx,
                        &base_ctx_for_child,
                        &flow_space,
                        &mut state,
                    ),
                    LayoutItem::Custom(i) => {
                        match node.children[i]
                            .custom_child()
                            .unwrap()
                            .style()
                            .display
                            .outer()
                        {
                            Some(OuterDisplay::Inline) => {
                                state.begin_inline_line();
                                let mut ctx_for_child =
                                    crate::LayoutContext::from(&base_ctx_for_child);
                                let cursor_pos = state.cursor.pos();
                                let (line_start, line_end) = flow_space.avail_at(cursor_pos.1);
                                let start_pos = (cursor_pos.0.max(line_start), cursor_pos.1);
                                ctx_for_child.start_pos = start_pos;
                                ctx_for_child.available_inline_size =
                                    (line_end - start_pos.0).max(0.0);
                                ctx_for_child.float_space = Some(flow_space.avoider_with_origin((
                                    flow_space.origin.0,
                                    flow_space.origin.1 + cursor_pos.1,
                                )));
                                ctx_for_child.line_height = line_height;
                                self.process_flow_custom_item(
                                    node,
                                    i,
                                    &ctx_for_child,
                                    outbox_width,
                                    &mut state,
                                );
                                state.accum.line_empty = false;
                            }
                            Some(OuterDisplay::Block) => {
                                let mut ctx_for_child =
                                    crate::LayoutContext::from(&base_ctx_for_child);
                                let child_position_y = state.cursor.y + state.accum.pending_advance;
                                ctx_for_child.float_space = Some(flow_space.avoider_with_origin((
                                    flow_space.origin.0,
                                    flow_space.origin.1 + child_position_y,
                                )));
                                self.process_flow_custom_block_item(
                                    node,
                                    i,
                                    &ctx_for_child,
                                    &mut state,
                                );
                            }
                            None => {}
                        }
                    }
                }
            }
            node.items_buf = items;

            state
        };

        self.finalize_flow_box(node, ctx, content_width_opt, content_height_opt, state)
    }

    fn process_flow_fragment_item(
        &self,
        node: &mut LayoutNode,
        range: std::ops::Range<usize>,
        outbox_width: f32,
        line_height: f32,
        space: &FloatSpaceState,
        state: &mut FlowState,
    ) {
        let mut fragment_node_buffer = node.children[range.clone()]
            .iter_mut()
            .filter_map(|c| match c {
                LayoutChild::Fragment(f) => Some(f),
                _ => None,
            })
            .collect();

        state.begin_inline_line();
        let line_ctx_for_child = state.cursor.line_ctx();

        let (line_spans, updated_line_ctx, updated_line_index) = Self::flow_fragments(
            &mut fragment_node_buffer,
            line_ctx_for_child,
            state.cursor.line_index,
            line_height,
            state.accum.pending_advance,
            outbox_width,
            space,
        );

        let had_line_spans = !line_spans.is_empty();

        if had_line_spans {
            let max_span_width = line_spans
                .iter()
                .map(|s| s.width())
                .filter(|w| !w.is_nan())
                .max_by(f32::total_cmp)
                .unwrap_or(0.0);
            state.accum.children_width = state.accum.children_width.max(max_span_width);
            // `updated_line_ctx.end_pos.1` only advances past a line's strut when
            // that line ends with a wrap/line-break, so add the strut once here
            // to cover the final line's height (CSS 2.1 §10.8).
            state.accum.children_height = state
                .accum
                .children_height
                .max(updated_line_ctx.end_pos.1 + state.accum.max_inline_line_height);
        }

        state.cursor.update_from(&updated_line_ctx);
        state.cursor.line_index = updated_line_index;

        for span in line_spans {
            push_or_merge_line_span(&mut state.accum.line_span_buf, span);
        }

        state.accum.max_inline_line_height = state.accum.max_inline_line_height.max(line_height);
        if had_line_spans {
            state.accum.pending_advance = state.accum.max_inline_line_height;
        }
        // A trailing line break leaves the next line empty; otherwise the
        // fragments now occupy this line.
        state.accum.line_empty = updated_line_ctx.current_x == 0.0;
    }

    fn process_flow_node_item(
        &self,
        node: &mut LayoutNode,
        i: usize,
        ctx: &InternalLayoutContext,
        base_ctx_for_child: &InternalLayoutContext,
        flow_space: &FloatSpaceState,
        state: &mut FlowState,
    ) {
        let outbox_width = flow_space.line_width;
        let child_node = match &mut node.children[i] {
            LayoutChild::Node(node) => node,
            _ => unreachable!(),
        };

        let child_display = child_node.style.display.outer();
        let child_is_block = child_display == Some(OuterDisplay::Block);
        let child_is_inline = child_display == Some(OuterDisplay::Inline);

        if child_node.style.position.kind.is_out_of_flow() {
            let _ = self.layout_node(
                child_node,
                base_ctx_for_child,
                EMPTY_LINE_CONTEXT,
                state.intrinsic_pass,
            );
            return;
        }

        // Floats are removed from the flow: they are placed against the edges
        // of the containing block and do not advance the vertical cursor.
        if child_node.style.float != crate::Float::None {
            self.process_flow_float_item(node, i, ctx, flow_space, outbox_width, state);
            return;
        }

        let child_margin = self.resolve_margin(child_node, ctx);
        let EdgeOption {
            left: ml_opt,
            top,
            right: mr_opt,
            bottom,
        } = child_margin;

        // A block-level box with `clear` is moved below the floats on the
        // requested side(s) before it is laid out.
        if child_is_block && child_node.style.clear != crate::Clear::None {
            let clear = child_node.style.clear;
            let target = match clear {
                crate::Clear::Left => flow_space.clear_bottom(crate::Float::Left),
                crate::Clear::Right => flow_space.clear_bottom(crate::Float::Right),
                crate::Clear::Both => flow_space
                    .clear_bottom(crate::Float::Left)
                    .max(flow_space.clear_bottom(crate::Float::Right)),
                crate::Clear::None => unreachable!(),
            };
            let shift = (target - (flow_space.origin.1 + state.cursor.y)).max(0.0);
            if shift > 0.0 {
                state.cursor.shift_y(shift);
            }
        }

        let available_for_child = state
            .tightened_available
            .or(state.content_width_opt)
            .or(ctx.available_width)
            .map(|width| width - ml_opt.unwrap_or_default() - mr_opt.unwrap_or_default());

        // The child's own float context. `flow-root` boxes (and the floats
        // themselves, which are blockified to flow-root) start a fresh float
        // list; plain `display: flow` blocks share the parent formatting
        // context's list, with the origin advanced to the child's content box
        // so its line boxes wrap around floats it overlaps after the CSS rule.
        let child_space = if child_node.style.display.inner() == Some(InnerDisplay::FlowRoot)
            || child_node.style.position.kind.is_out_of_flow()
        {
            let lw = available_for_child.unwrap_or(outbox_width);
            if self.has_floats {
                FloatSpaceState::fresh(lw)
            } else {
                FloatSpaceState::empty(lw)
            }
        } else if child_is_block {
            let c_border = self.resolve_border(child_node, ctx);
            let c_padding = self.resolve_padding(child_node, ctx);
            // The vertical origin is the child's content-box top in the shared
            // formatting context, so its line boxes wrap around any float they
            // overlap. It mirrors the margin-collapse logic applied when the
            // child is placed; only a first-child margin that collapses into
            // the child's own content (`updated_line_ctx.margin_start`) can
            // shift the real position slightly lower than this estimate.
            let top_collapses = state.collapse_margins
                && !state.accum.first_block_child_processed
                && state.border.top == 0.0
                && state.padding.top == 0.0;
            let estimated_margin_top = if state.collapse_margins {
                if top_collapses {
                    0.0
                } else {
                    state.accum.prev_child_margin.max(top.unwrap_or_default())
                }
            } else {
                state.accum.prev_child_margin + top.unwrap_or_default()
            };
            let origin_y = state.cursor.y
                + state.accum.pending_advance
                + estimated_margin_top
                + c_border.top
                + c_padding.top;
            FloatSpaceState {
                floats: flow_space.floats.as_ref().map(Rc::clone),
                origin: (
                    flow_space.origin.0
                        + ml_opt.unwrap_or_default()
                        + c_border.left
                        + c_padding.left,
                    flow_space.origin.1 + origin_y,
                ),
                line_width: outbox_width,
            }
        } else {
            // Inline-level: the line-space origin follows the current cursor.
            FloatSpaceState {
                floats: flow_space.floats.as_ref().map(Rc::clone),
                origin: (
                    flow_space.origin.0 + state.cursor.x,
                    flow_space.origin.1 + state.cursor.y,
                ),
                line_width: outbox_width,
            }
        };

        let ctx_for_child = InternalLayoutContext {
            available_width: available_for_child,
            space: Some(child_space),
            ..*base_ctx_for_child
        };
        if child_is_inline {
            state.begin_inline_line();
            let (line_start, _) = flow_space.avail_at(state.cursor.y);
            state.cursor.x = state.cursor.x.max(line_start);
        }

        let line_ctx_for_child = state.cursor.line_ctx();

        let layout_line_ctx = if child_is_block {
            EMPTY_LINE_CONTEXT
        } else {
            line_ctx_for_child
        };

        let updated_line_ctx = self.layout_node(
            child_node,
            &ctx_for_child,
            layout_line_ctx,
            state.intrinsic_pass,
        );

        let (child_position_x, child_position_y) = if child_is_block {
            (
                0.0,
                line_ctx_for_child.end_pos.1 + state.accum.pending_advance,
            )
        } else {
            line_ctx_for_child.end_pos
        };

        let (ml, mr) = resolve_flow_margin_auto(
            ml_opt,
            mr_opt,
            state.content_width_opt,
            child_node,
            child_is_block,
        );

        // How far the line advances past its origin. Atomic inline-blocks
        // grow the line by their vertical margins, so the following block
        // clears them.
        let mut line_advance = child_node.layout_box.height();

        let mut block_margin_top = 0.0;

        if child_is_block {
            // Block margin-left shifts the block within its containing block.
            child_node.layout_box.shift(ml, 0.0);

            let top_collapses = state.collapse_margins
                && !state.accum.first_block_child_processed
                && state.border.top == 0.0
                && state.padding.top == 0.0;

            let effective_top = top.unwrap_or_default().max(updated_line_ctx.margin_start);
            let effective_bottom = bottom.unwrap_or_default().max(updated_line_ctx.margin_end);

            if state.collapse_margins {
                if top_collapses {
                    // First block child with no border/padding above:
                    // store margin for potential collapse with parent.
                    state.accum.first_child_margin = effective_top;
                } else {
                    // Collapse the previous sibling's bottom margin with this child's top margin.
                    block_margin_top = state.accum.prev_child_margin.max(effective_top);

                    child_node.layout_box.shift(0.0, block_margin_top);
                    state.cursor.shift_y(block_margin_top);
                }
            } else {
                // Margins do not collapse inside a flow root.
                block_margin_top = state.accum.prev_child_margin + effective_top;

                child_node.layout_box.shift(0.0, block_margin_top);
                state.cursor.shift_y(block_margin_top);
            }

            state.accum.prev_child_margin = effective_bottom;
            state.accum.first_block_child_processed = true;
            state.accum.line_empty = true;

            state.cursor.set_pos(
                0.0,
                child_position_y + updated_line_ctx.end_pos.1 + block_margin_top,
            );

            child_node
                .layout_box
                .shift(child_position_x, child_position_y);
        } else {
            // Inline spans are positioned in the parent's line coordinates;
            // translate the child box from its local origin to the line start.
            child_node
                .layout_box
                .shift(child_position_x, child_position_y);

            // Inline-block (FlowRoot) is an atomic inline-level box but keeps
            // block-style vertical margins: shift down by margin_top.
            if child_node.style.display.inner() == Some(InnerDisplay::FlowRoot) {
                let effective_top = top.unwrap_or_default().max(updated_line_ctx.margin_start);
                let effective_bottom = bottom.unwrap_or_default().max(updated_line_ctx.margin_end);

                match &mut child_node.layout_box {
                    LayoutBox::InlineBox(inline) => {
                        inline.shift_with_spans(0.0, effective_top);
                    }
                    layout_box => layout_box.shift(0.0, effective_top),
                }

                // Apply left margin shift (same as inline-level processing below).
                match &mut child_node.layout_box {
                    LayoutBox::InlineBox(inline) => inline.shift_with_spans(ml, 0.0),
                    layout_box => layout_box.shift(ml, 0.0),
                }

                // Advance horizontal cursor for next sibling on the same line.
                let (child_right, border_bottom) = compute_child_layout_extent(child_node);
                state.cursor.x = child_right + mr;
                state.cursor.current_x = state.cursor.x;

                // Track children height for parent height calculation.
                // border_bottom already includes effective_top from the shift
                // above, so only effective_bottom needs to be added.
                let child_bottom = border_bottom + effective_bottom;
                state.accum.children_height = state.accum.children_height.max(child_bottom);
                line_advance = child_bottom - state.cursor.y;
                // FlowRoot establishes a new BFC: its bottom margin does not
                // collapse with the parent or following siblings.
                state.accum.prev_child_margin = 0.0;
            }

            if child_node.style.display.inner() != Some(InnerDisplay::FlowRoot) {
                // Inline-level margins consume inline space on both sides.
                state.cursor.update_from(&updated_line_ctx);

                state.cursor.x += ml + mr;
                state.cursor.current_x += ml + mr;

                // Inline children are laid out with `line_ctx_for_child`, so their
                // geometry is already positioned at the current inline cursor.
                // Apply the left margin once to both the box model and line spans;
                // shifting by `child_position_x` again would double-count the cursor offset.
                match &mut child_node.layout_box {
                    LayoutBox::InlineBox(inline) => inline.shift_with_spans(ml, 0.0),
                    layout_box => layout_box.shift(ml, 0.0),
                }
            }
        }

        if node.style.display.outer() == Some(OuterDisplay::Inline) && child_is_inline {
            collect_inline_spans_from_child(
                child_node,
                line_ctx_for_child,
                &mut state.accum.line_span_buf,
            );
        }

        // Only text-level inline boxes contribute to the line height here.
        // An atomic inline (an inline-block, for instance) affects the line
        // through `pending_advance`, and its full height must not be reused as
        // the height of the next text line.
        if child_is_inline && child_node.style.display.inner() == Some(InnerDisplay::Flow) {
            for line_box in child_node.layout_box.iter() {
                // Inline (non-atomic) elements' vertical padding/border do not
                // affect the line box height (CSS 2.1 §10.8); only the content
                // (text) height contributes.
                state.accum.max_inline_line_height = state
                    .accum
                    .max_inline_line_height
                    .max(line_box.content_box.height);
            }
        }

        let (child_right, child_bottom) = compute_child_layout_extent(child_node);

        state.accum.children_width = state.accum.children_width.max(child_right + mr);

        let inline_extent = compute_inline_extent(
            child_node,
            child_is_block,
            child_bottom,
            state.cursor.y,
            state.accum.prev_child_margin,
            state.accum.max_inline_line_height,
        );

        state.accum.children_height = state.accum.children_height.max(inline_extent);

        if child_is_inline {
            state.accum.pending_advance = state.accum.pending_advance.max(line_advance);
            state.accum.line_empty = false;
        } else {
            state.accum.pending_advance = 0.0;
        }
    }

    /// Lays out a float's contents against `avail_w`, using `outbox_width` as
    /// the containing-block width. A float's interior is its own block
    /// formatting context, so it gets a fresh [`FloatSpaceState`].
    fn layout_float_child(
        &self,
        child_node: &mut LayoutNode,
        ctx: &InternalLayoutContext,
        outbox_width: f32,
        avail_w: f32,
        intrinsic_pass: bool,
    ) {
        let ctx_for_child = InternalLayoutContext {
            containing_block_width: Some(outbox_width.max(0.0)),
            containing_block_height: None,
            available_width: Some(avail_w),
            parent_assigned_border_width: None,
            parent_assigned_border_height: None,
            space: Some(if self.has_floats {
                FloatSpaceState::fresh(avail_w)
            } else {
                FloatSpaceState::empty(avail_w)
            }),
            viewport_width: ctx.viewport_width,
            viewport_height: ctx.viewport_height,
            ..Default::default()
        };
        let _ = self.layout_node(
            child_node,
            &ctx_for_child,
            EMPTY_LINE_CONTEXT,
            intrinsic_pass,
        );
    }

    /// Lays out a floated child and parks it against the left or right edge of
    /// the containing block.
    ///
    /// Floats are removed from the flow: the vertical cursor is not advanced
    /// (later siblings and line boxes flow around it), gaps left by floats are
    /// tracked in [`FloatSpaceState`] so in-line content wraps around them, and
    /// the float always contributes to the parent's content height.
    ///
    /// `clear` on the float forces it below earlier floats on that side.
    ///
    /// Placement follows CSS 2.1 9.5.1: as high as possible, then as far to the
    /// requested side as possible, shifting down past obstructing floats (and
    /// never above a preceding float). Documented simplification: a float's
    /// height is measured once per candidate slot, and an auto width is
    /// shrink-to-fit against the free slot it finally lands in.
    fn process_flow_float_item(
        &self,
        node: &mut LayoutNode,
        i: usize,
        ctx: &InternalLayoutContext,
        flow_space: &FloatSpaceState,
        outbox_width: f32,
        state: &mut FlowState,
    ) {
        let child_node = match &mut node.children[i] {
            LayoutChild::Node(node) => node,
            _ => unreachable!(),
        };

        // A float is blockified but its auto width shrinks to fit instead of
        // stretching. For ordinary flow boxes reuse the inline flow-root shrink
        // machinery by treating them as inline flow-roots; boxes with a
        // different inner display (flex/grid) keep their layout mode and are
        // merely flagged shrink-to-fit.
        // Only bump the style version when a value actually changes; an
        // unconditional bump would keep the float's subtree permanently
        // dirty, because this rewrite runs again on every pass.
        if child_node.style.size.auto_behavior != AutoSizeBehavior::ShrinkToFit {
            child_node.style.size.auto_behavior = AutoSizeBehavior::ShrinkToFit;
            child_node.bump_style_version();
        }
        if matches!(
            child_node.style.display.inner(),
            Some(InnerDisplay::Flow) | Some(InnerDisplay::FlowRoot)
        ) {
            child_node.style.display = Display::OutsideInner {
                outer: OuterDisplay::Inline,
                inner: InnerDisplay::FlowRoot,
            };
            child_node.bump_style_version();
        }

        let child_margin = self.resolve_margin(child_node, ctx);
        let ml = child_margin.left.unwrap_or_default();
        let mr = child_margin.right.unwrap_or_default();
        let mt = child_margin.top.unwrap_or_default();
        let mb = child_margin.bottom.unwrap_or_default();

        let side = child_node.style.float;
        debug_assert!(matches!(side, crate::Float::Left | crate::Float::Right));

        // Rule 5 of CSS 2.1 9.5.1: a float may not be placed higher than a
        // float that precedes it in source order.
        let floor_y = flow_space
            .latest_top()
            .map(|top| top - flow_space.origin.1)
            .unwrap_or(f32::NEG_INFINITY);

        // `clear` first moves the float below the floats on the given side.
        let clear_target = match child_node.style.clear {
            crate::Clear::None => f32::NEG_INFINITY,
            crate::Clear::Left => flow_space.clear_bottom(crate::Float::Left),
            crate::Clear::Right => flow_space.clear_bottom(crate::Float::Right),
            crate::Clear::Both => flow_space
                .clear_bottom(crate::Float::Left)
                .max(flow_space.clear_bottom(crate::Float::Right)),
        };
        let start_y = state
            .cursor
            .y
            .max(clear_target - flow_space.origin.1)
            .max(floor_y);

        // A float's auto width is shrink-to-fit against its containing block
        // (CSS 2.1 10.3.5), not the narrow free slot. Whether the resulting
        // margin box fits the current line is decided by `place_float_slot`,
        // which drops the float below obstructing floats when it does not.
        let content_available = (outbox_width - ml - mr).max(0.0);
        self.layout_float_child(
            child_node,
            ctx,
            outbox_width,
            content_available,
            state.intrinsic_pass,
        );

        let bw = child_node.layout_box.width();
        let bh = child_node.layout_box.height();
        let margin_w = ml + bw + mr;
        let margin_h = mt + bh + mb;

        let (margin_x_flow, float_y_local) = flow_space.place_float_slot(side, margin_w, start_y);

        let border_x = margin_x_flow + ml;
        let border_y = float_y_local + mt;

        // Park the box.
        let current = child_node
            .layout_box
            .iter()
            .next()
            .map(|m| m.border_box)
            .unwrap_or_default();
        child_node
            .layout_box
            .shift_with_spans(border_x - current.x, border_y - current.y);

        flow_space.place(FloatBox {
            side,
            x: flow_space.origin.0 + margin_x_flow,
            y: flow_space.origin.1 + float_y_local,
            w: margin_w,
            h: margin_h,
        });

        state.accum.children_width = state.accum.children_width.max(margin_x_flow + margin_w);
        state.accum.children_height = state.accum.children_height.max(float_y_local + margin_h);
    }

    fn process_flow_custom_item(
        &self,
        node: &mut LayoutNode,
        i: usize,
        ctx_for_child: &crate::LayoutContext,
        outbox_width: f32,
        state: &mut FlowState,
    ) {
        let child = match &mut node.children[i] {
            LayoutChild::Custom(c) => c,
            _ => unreachable!(),
        };

        let layout_box = child.layouter_mut().layout(ctx_for_child);
        let is_none = matches!(layout_box, LayoutBox::None);

        let line_height = ctx_for_child.line_height;

        let (line_spans, box_model) = match layout_box {
            LayoutBox::InlineBox(inline) => {
                if inline.line_spans.is_empty() {
                    let mut bm = inline.box_model;
                    let width = bm.border_box.width;
                    let height = bm.border_box.height;

                    let (mut x, mut y) = state.cursor.pos();
                    let mut line_index = state.cursor.line_index;

                    if x + width > outbox_width && x > 0.0 {
                        x = 0.0;
                        y += line_height;
                        line_index += 1;
                    }

                    let span = LineSpan {
                        x_range: x..(x + width),
                        line_pos: (x, y),
                        line_index,
                    };

                    bm.shift(x - bm.border_box.x, y - bm.border_box.y);

                    state.accum.max_inline_line_height =
                        state.accum.max_inline_line_height.max(height);
                    state.accum.children_height = state.accum.children_height.max(y + height);

                    (vec![span], bm)
                } else {
                    let mut line_spans = inline.line_spans;
                    for span in &mut line_spans {
                        span.line_index += state.cursor.line_index;
                    }
                    (line_spans, inline.box_model)
                }
            }
            LayoutBox::BlockBox(mut bm) => {
                // The object declared an inline formatting context but
                // produced a block box. Place it atomically like a fragment:
                // the box is never split, so when it does not fit on a
                // non-empty line the whole box wraps to the next line.
                let width = bm.border_box.width;
                let height = bm.border_box.height;

                let (mut x, mut y) = state.cursor.pos();
                let mut line_index = state.cursor.line_index;

                if x + width > outbox_width && x > 0.0 {
                    x = 0.0;
                    y += line_height;
                    line_index += 1;
                }

                let span = LineSpan {
                    x_range: x..(x + width),
                    line_pos: (x, y),
                    line_index,
                };

                bm.shift(x - bm.border_box.x, y - bm.border_box.y);

                state.accum.max_inline_line_height = state.accum.max_inline_line_height.max(height);
                state.accum.children_height = state.accum.children_height.max(y + height);

                (vec![span], bm)
            }
            LayoutBox::None => (Vec::new(), BoxModel::default()),
        };

        let had_line_spans = !line_spans.is_empty();

        if had_line_spans {
            let max_span_width = line_spans
                .iter()
                .map(LineSpan::width)
                .filter(|w| !w.is_nan())
                .max_by(f32::total_cmp)
                .unwrap_or(0.0);

            state.accum.children_width = state.accum.children_width.max(max_span_width);

            if let Some(last_span) = line_spans.last() {
                state.accum.children_height = state
                    .accum
                    .children_height
                    .max(last_span.line_pos.1 + line_height);
            }
        }

        if let Some(last_span) = line_spans.last() {
            state.cursor.set_pos(
                last_span.line_pos.0 + last_span.width(),
                last_span.line_pos.1,
            );
            state.cursor.current_x = state.cursor.x;

            state.cursor.line_index = last_span.line_index;
        }

        for span in &line_spans {
            push_or_merge_line_span(&mut state.accum.line_span_buf, span.clone());
        }

        state.accum.max_inline_line_height = state.accum.max_inline_line_height.max(line_height);

        if had_line_spans {
            state.accum.pending_advance = state.accum.max_inline_line_height;
        }

        if !is_none {
            child.set_result(CustomObjectResult {
                spans: line_spans,
                box_model,
            });
        }
    }

    /// Lays out a block-level [`LayoutChild::Custom`] child in flow.
    ///
    /// Mirrors the block branch of [`Self::process_flow_node_item`]: the object
    /// forces a new line, is placed below the current block content, and its
    /// border-box [`BoxModel`] is stored in the child's
    /// [`CustomObjectResult::box_model`].
    fn process_flow_custom_block_item(
        &self,
        node: &mut LayoutNode,
        i: usize,
        ctx_for_child: &crate::LayoutContext,
        state: &mut FlowState,
    ) {
        let layout_box = match &mut node.children[i] {
            LayoutChild::Custom(c) => c.layouter_mut().layout(ctx_for_child),
            _ => unreachable!(),
        };
        let is_none = matches!(layout_box, LayoutBox::None);

        let (mut box_model, mut rect, spans) = match layout_box {
            LayoutBox::BlockBox(bm) => {
                let rect = bm.border_box;
                (bm, rect, Vec::new())
            }
            // The object declared a block formatting context but produced
            // an inline box. Wrap it in an anonymous block box: its box
            // model becomes the block (placed below on its own line) and
            // its spans are preserved for the result.
            LayoutBox::InlineBox(inline) => {
                let rect = inline.box_model.border_box;
                (inline.box_model, rect, inline.line_spans)
            }
            LayoutBox::None => (BoxModel::default(), Rect::default(), Vec::new()),
        };

        let child_position_x = 0.0;
        let child_position_y = state.cursor.y + state.accum.pending_advance;

        box_model.shift(child_position_x - rect.x, child_position_y - rect.y);
        rect = box_model.border_box;

        state.cursor.set_pos(0.0, child_position_y + rect.height);
        state.accum.children_width = state.accum.children_width.max(rect.width);
        state.accum.children_height = state
            .accum
            .children_height
            .max(child_position_y + rect.height);
        state.accum.first_block_child_processed = true;
        state.accum.prev_child_margin = 0.0;
        state.accum.pending_advance = 0.0;
        state.accum.line_empty = true;

        if !is_none && let LayoutChild::Custom(child) = &mut node.children[i] {
            child.set_result(CustomObjectResult { spans, box_model });
        }
    }

    fn finalize_flow_box(
        &self,
        node: &mut LayoutNode,
        ctx: &InternalLayoutContext,
        content_width_opt: Option<f32>,
        content_height_opt: Option<f32>,
        state: FlowState,
    ) -> LineContext {
        let FlowState {
            cursor:
                FlowCursor {
                    x: cursor_x,
                    y: cursor_y,
                    current_x,
                    ..
                },
            accum:
                FlowAccum {
                    children_width,
                    children_height,
                    max_inline_line_height,
                    prev_child_margin,
                    first_child_margin,
                    mut line_span_buf,
                    ..
                },
            padding,
            border,
            start_x,
            end_y,
            parent_current_x,
            collapse_margins,
            ..
        } = state;

        let pb_w = padding.left + padding.right + border.left + border.right;
        let pb_h = padding.top + padding.bottom + border.top + border.bottom;

        if node.style.display.outer() == Some(OuterDisplay::Inline) {
            let has_only_blocks = line_span_buf.is_empty();
            let content_w = children_width.max(current_x);
            let content_h = if has_only_blocks {
                children_height.max(max_inline_line_height)
            } else {
                max_inline_line_height
            };

            // An inline-block is an atomic inline-level flow root. Unlike a
            // normal inline box (which shrink-wraps), its explicit dimensions
            // (width/height, min/max constraints) are always applied — even
            // when the box has no children.
            let (content_w, content_h) =
                if node.style.display.inner() == Some(InnerDisplay::FlowRoot) {
                    (
                        self.apply_size_constraints(
                            content_width_opt.unwrap_or(content_w),
                            &node.style.size,
                            ctx,
                            true,
                            &node.style.box_sizing,
                            pb_w,
                        ),
                        self.apply_size_constraints(
                            content_height_opt.unwrap_or(content_h),
                            &node.style.size,
                            ctx,
                            false,
                            &node.style.box_sizing,
                            pb_h,
                        ),
                    )
                } else {
                    (content_w, content_h)
                };

            let mut box_model = create_box_model(
                content_w,
                content_h,
                children_width,
                children_height,
                padding,
                border,
            );

            // For inline boxes, shift the box model so that the content
            // origin is at (0, 0). Inline-block (FlowRoot) is an atomic box
            // and keeps its border/padding origin unshifted — its content
            // area remains inset relative to the border box, as browsers do.
            if node.style.display.inner() != Some(InnerDisplay::FlowRoot) {
                box_model.shift(-(border.left + padding.left), -(border.top + padding.top));
            }

            let line_spans = if node.style.display.inner() == Some(InnerDisplay::FlowRoot) {
                vec![LineSpan {
                    x_range: 0.0..content_w,
                    line_pos: (start_x, end_y),
                    line_index: 0,
                }]
            } else {
                for (i, span) in line_span_buf.iter_mut().enumerate() {
                    span.line_index = i;
                }
                line_span_buf
            };

            node.layout_box = LayoutBox::InlineBox(InlineBox {
                box_model,
                line_spans,
            });

            if node.style.display.inner() == Some(InnerDisplay::FlowRoot) && has_only_blocks {
                let content_height = if let LayoutBox::InlineBox(inline) = &node.layout_box {
                    inline.box_model.content_box.height
                } else {
                    0.0
                };
                Self::apply_block_align_content(node, content_height, children_height);
            }

            // Inline-block advances the inline cursor by its full width (it is
            // an atomic inline-level box).  Normal inline boxes only advance
            // by the placed current_x (the line-end position within the line).
            let (end_pos, current_x) = if node.style.display.inner() == Some(InnerDisplay::FlowRoot)
            {
                let width = node.layout_box.width();
                ((start_x + width, end_y), parent_current_x + width)
            } else {
                ((cursor_x, cursor_y), parent_current_x + current_x)
            };

            LineContext {
                end_pos,
                current_x,
                margin_start: 0.0,
                margin_end: 0.0,
            }
        } else {
            // A block-level node wrapping exactly one custom child behaves as
            // a replaced element (e.g. <button>/<img>/<input>). When
            // `SizeStyle::auto_behavior` is `AutoSizeBehavior::ShrinkToFit`,
            // an `auto` width/height shrink-wraps to the custom child's
            // intrinsic-based box instead of stretching to the containing
            // block (which also lets `margin: auto` center such elements).
            // The default is `AutoSizeBehavior::Fill`, i.e. stretch.
            // `content_width_opt` may already be Some(available_width) for an
            // `auto` size, so the explicit-ness is read from the style and the
            // parent assignment (flex) instead.
            let is_custom_leaf = node.style.display.outer() == Some(OuterDisplay::Block)
                && matches!(&node.children[..], [LayoutChild::Custom(_)]);
            let shrink_to_fit =
                is_custom_leaf && node.style.size.auto_behavior == AutoSizeBehavior::ShrinkToFit;
            let width_auto = matches!(node.style.size.width, LengthOrAuto::Auto);
            let height_auto = matches!(node.style.size.height, LengthOrAuto::Auto);

            // The custom child reports its own content-box extent; the
            // element's padding and border are added by `create_box_model`.
            // Subtracting `pb_*` here would size the content box to the child
            // extent minus the element's own spacing (e.g. a blockified
            // `<button>` flex item collapsing to 1.2px tall).
            let content_width =
                if shrink_to_fit && width_auto && ctx.parent_assigned_border_width.is_none() {
                    children_width.max(0.0)
                } else {
                    content_width_opt.unwrap_or(children_width)
                };

            // Margin collapsing only applies to InnerDisplay::Flow.
            // For FlowRoot the flags stay false so children_height is used as-is.
            let top_collapses = collapse_margins && border.top == 0.0 && padding.top == 0.0;
            let bottom_collapses =
                collapse_margins && border.bottom == 0.0 && padding.bottom == 0.0;

            let content_height =
                if shrink_to_fit && height_auto && ctx.parent_assigned_border_height.is_none() {
                    children_height.max(0.0)
                } else {
                    content_height_opt.unwrap_or(if bottom_collapses {
                        children_height - prev_child_margin
                    } else {
                        children_height
                    })
                };
            let children_h = if bottom_collapses {
                (children_height - prev_child_margin).max(0.0)
            } else {
                children_height
            };

            let content_width = self.apply_size_constraints(
                content_width,
                &node.style.size,
                ctx,
                true,
                &node.style.box_sizing,
                pb_w,
            );
            let content_height = self.apply_size_constraints(
                content_height,
                &node.style.size,
                ctx,
                false,
                &node.style.box_sizing,
                pb_h,
            );

            let mut box_model = create_box_model(
                content_width,
                content_height,
                children_width,
                children_h,
                padding,
                border,
            );

            // When box-sizing is border-box and padding+border exceeds the
            // specified size, the border box must equal the specified size
            // (content is clamped to 0 and padding/border are compressed).
            if node.style.box_sizing == BoxSizing::BorderBox {
                if let Some(specified_w) = node.style.size.width.resolve_with(
                    ctx.containing_block_width,
                    self.viewport_width,
                    self.viewport_height,
                ) && box_model.border_box.width > specified_w
                {
                    let excess = box_model.border_box.width - specified_w;
                    box_model.border_box.width = specified_w;
                    box_model.padding_box.width = (box_model.padding_box.width - excess).max(0.0);
                    box_model.content_box.width = (box_model.content_box.width - excess).max(0.0);
                }
                if let Some(specified_h) = node.style.size.height.resolve_with(
                    ctx.containing_block_height,
                    self.viewport_width,
                    self.viewport_height,
                ) && box_model.border_box.height > specified_h
                {
                    let excess = box_model.border_box.height - specified_h;
                    box_model.border_box.height = specified_h;
                    box_model.padding_box.height = (box_model.padding_box.height - excess).max(0.0);
                    box_model.content_box.height = (box_model.content_box.height - excess).max(0.0);
                }
            }

            node.layout_box = LayoutBox::BlockBox(box_model);
            enforce_fixed_layout_height(node);
            let block_height = node.layout_box.height_box();

            let content_height = if let LayoutBox::BlockBox(model) = &node.layout_box {
                model.content_box.height
            } else {
                block_height
            };
            Self::apply_block_align_content(node, content_height, children_h);

            LineContext {
                end_pos: (0.0, end_y + block_height),
                current_x: parent_current_x + current_x,
                // Propagate collapsed margins upward for the parent chain.
                // FlowRoot always yields 0.0 here, stopping the chain.
                margin_start: if top_collapses {
                    first_child_margin
                } else {
                    0.0
                },
                margin_end: if bottom_collapses {
                    prev_child_margin
                } else {
                    0.0
                },
            }
        }
    }

    fn apply_block_align_content(node: &mut LayoutNode, content_height: f32, children_h: f32) {
        let free_space = (content_height - children_h).max(0.0);
        if free_space <= 0.0 {
            return;
        }
        let align = node.style.align_content;
        let align = if align == AlignContent::Stretch {
            AlignContent::Start
        } else {
            align
        };
        let (offset, _, _) = resolve_align_content(align, free_space, 1);
        if offset.abs() <= f32::EPSILON {
            return;
        }
        let mut shifted = false;
        for child in &mut node.children {
            match child {
                LayoutChild::Node(child_node) => {
                    if child_node.style.position.kind.is_out_of_flow()
                        || child_node.style.float != crate::Float::None
                    {
                        continue;
                    }
                    child_node.layout_box.shift_with_spans(0.0, offset);
                    shifted = true;
                }
                LayoutChild::Fragment(fragment) => {
                    fragment.placement.offset.1 += offset;
                    shifted = true;
                }
                LayoutChild::Custom(custom) => {
                    if custom.style().position.kind.is_out_of_flow()
                        || custom.style().float != crate::Float::None
                    {
                        continue;
                    }
                    if let Some(result) = custom.result_mut() {
                        result.box_model.shift(0.0, offset);
                        for span in &mut result.spans {
                            span.line_pos.1 += offset;
                        }
                    }
                    shifted = true;
                }
            }
        }
        if shifted {
            match &mut node.layout_box {
                LayoutBox::BlockBox(model) => model.children_box.y += offset,
                LayoutBox::InlineBox(inline) => inline.box_model.children_box.y += offset,
                LayoutBox::None => {}
            }
        }
    }

    fn layout_flex(
        &self,
        node: &mut LayoutNode,
        ctx: &InternalLayoutContext,
        line_ctx: LineContext,
        content_size_opt: (Option<f32>, Option<f32>),
        border: Edge,
        padding: Edge,
        intrinsic_pass: bool,
    ) -> LineContext {
        let (content_width_opt, content_height_opt) = content_size_opt;

        if node.children.is_empty() {
            let final_width = content_width_opt.unwrap_or_else(|| {
                let pb_w = padding.left + padding.right + border.left + border.right;
                self.apply_size_constraints(
                    0.0,
                    &node.style.size,
                    ctx,
                    true,
                    &node.style.box_sizing,
                    pb_w,
                )
            });
            let final_height = content_height_opt.unwrap_or_else(|| {
                let pb_h = padding.top + padding.bottom + border.top + border.bottom;
                self.apply_size_constraints(
                    0.0,
                    &node.style.size,
                    ctx,
                    false,
                    &node.style.box_sizing,
                    pb_h,
                )
            });
            node.layout_box = LayoutBox::BlockBox(create_box_model(
                final_width,
                final_height,
                0.0,
                0.0,
                padding,
                border,
            ));
            return LineContext {
                end_pos: match node.style.display.outer() {
                    Some(OuterDisplay::Block) => {
                        (0.0, line_ctx.end_pos.1 + node.layout_box.height_box())
                    }
                    _ => (
                        line_ctx.end_pos.0 + node.layout_box.width_box(),
                        line_ctx.end_pos.1,
                    ),
                },
                current_x: line_ctx.current_x + node.layout_box.width_box(),
                margin_start: 0.0,
                margin_end: 0.0,
            };
        }

        let axis = Axis::from_flex_direction(&node.style.flex_direction);

        let base_ctx_for_children = InternalLayoutContext {
            containing_block_width: content_width_opt,
            containing_block_height: content_height_opt,
            available_width: if intrinsic_pass {
                content_width_opt
            } else {
                None
            },
            parent_assigned_border_width: None,
            parent_assigned_border_height: None,
            viewport_width: ctx.viewport_width,
            viewport_height: ctx.viewport_height,
            ..Default::default()
        };
        let (children_main, children_cross) =
            self.layout_flex_children(node, axis, intrinsic_pass, &base_ctx_for_children);

        let (mut children_width, mut children_height) = match axis {
            Axis::Horizontal => (children_main, children_cross),
            Axis::Vertical => (children_cross, children_main),
        };

        // Fallback to children size, but respect a definite size from the
        // containing block even during intrinsic measurement: otherwise a
        // flex container with a declared height reports only its children's
        // height to intrinsic ancestors (e.g. an auto grid row), which then
        // sizes the row too short and clips/overflows the content.

        let final_width = content_width_opt.unwrap_or_else(|| {
            let pb_w = padding.left + padding.right + border.left + border.right;
            self.apply_size_constraints(
                children_width,
                &node.style.size,
                ctx,
                true,
                &node.style.box_sizing,
                pb_w,
            )
        });

        let final_height = content_height_opt.unwrap_or_else(|| {
            let pb_h = padding.top + padding.bottom + border.top + border.bottom;
            self.apply_size_constraints(
                children_height,
                &node.style.size,
                ctx,
                false,
                &node.style.box_sizing,
                pb_h,
            )
        });

        // Detect whether constraints changed size
        let relayout_needed = (Some(final_width) != content_width_opt
            || Some(final_height) != content_height_opt)
            && !intrinsic_pass;

        // Only relayout if children actually use percentage-based sizes
        // that would resolve differently with the actual containing block.
        let relayout_needed = relayout_needed
            && node
                .children
                .iter()
                .any(|c| c.node().is_some_and(|n| n.style.has_percentage_size()));

        if relayout_needed {
            // Invalidate children's layout cache so they are re-measured
            // against the new containing block on relayout (e.g. align-content
            // stretch changes the assigned cross size). Without this, stale
            // cached boxes would be reused and stretching would not apply.
            for child in &mut node.children {
                if let LayoutChild::Node(child_node) = child {
                    child_node.layout_box_cache[false as usize] = None;
                }
            }

            // Update context
            let base_ctx_for_children = InternalLayoutContext {
                containing_block_width: Some(final_width),
                containing_block_height: Some(final_height),
                available_width: None,
                parent_assigned_border_width: None,
                parent_assigned_border_height: None,
                viewport_width: ctx.viewport_width,
                viewport_height: ctx.viewport_height,
                ..Default::default()
            };

            let (new_main, new_cross) =
                self.layout_flex_children(node, axis, intrinsic_pass, &base_ctx_for_children);

            (children_width, children_height) = match axis {
                Axis::Horizontal => (new_main, new_cross),
                Axis::Vertical => (new_cross, new_main),
            };
        }

        // Create box model
        node.layout_box = LayoutBox::BlockBox(create_box_model(
            final_width,
            final_height,
            children_width,
            children_height,
            padding,
            border,
        ));

        if !intrinsic_pass {
            self.position_flex_children(node, axis, ctx);

            // --- Flex post-corrections ---
            // Expand auto-width flex items to their children's margin-box
            // width, then reposition subsequent items to eliminate overlap.
            // Only applies to Row (not RowReverse) flex containers.
            if matches!(axis, Axis::Horizontal) && node.style.flex_direction == FlexDirection::Row {
                let expanded = self.expand_auto_flex_item_widths(node);
                if expanded {
                    self.reposition_flex_items_after_expansion(node);
                }
            }
            // Expand auto-size flex containers to fit their children.
            if node.style.size.width == LengthOrAuto::Auto {
                self.expand_auto_flex_width_to_children(node);
            }
            if node.style.size.height == LengthOrAuto::Auto {
                self.expand_auto_flex_height_to_children(node);
            }
        }

        LineContext {
            end_pos: match node.style.display.outer() {
                Some(OuterDisplay::Block) => {
                    (0.0, line_ctx.end_pos.1 + node.layout_box.height_box())
                }
                _ => (
                    line_ctx.end_pos.0 + node.layout_box.width_box(),
                    line_ctx.end_pos.1,
                ),
            },
            current_x: line_ctx.current_x + node.layout_box.width_box(),
            margin_start: 0.0,
            margin_end: 0.0,
        }
    }

    /// Expand auto-width flex items in a row flex container so they
    /// shrink-wrap to their children's margin-box width.
    fn expand_auto_flex_item_widths(&self, node: &mut LayoutNode) -> bool {
        let mut expanded = false;
        for child in &mut node.children {
            let LayoutChild::Node(child) = child else {
                continue;
            };
            if child.style.size.width != LengthOrAuto::Auto {
                continue;
            }
            let required_width = required_children_margin_box_width(child);
            if grow_auto_layout_width(child, required_width) {
                expanded = true;
            }
        }
        expanded
    }

    /// Reposition flex items on the same line after width expansion
    /// to eliminate overlap.
    fn reposition_flex_items_after_expansion(&self, node: &mut LayoutNode) {
        let snapshots: Vec<(f32, f32, f32)> = node
            .children
            .iter()
            .filter_map(LayoutChild::node)
            .filter(|child| !child.style.position.kind.is_out_of_flow())
            .map(|child| match child.layout_box.iter().next() {
                Some(m) => (m.border_box.x, m.border_box.width, m.border_box.y),
                None => (0.0, 0.0, 0.0),
            })
            .collect();

        let mut prev_margin_box_right = 0.0f32;
        let mut prev_y = f32::NAN;
        let mut snap_idx = 0;

        for child in &mut node.children {
            let LayoutChild::Node(child) = child else {
                continue;
            };
            if child.style.position.kind.is_out_of_flow() {
                continue;
            }
            if snap_idx >= snapshots.len() {
                break;
            }
            let (snap_x, snap_w, snap_y) = snapshots[snap_idx];
            snap_idx += 1;

            // Detect new flex line: reset when y changes.
            if !prev_y.is_nan() && (snap_y - prev_y).abs() > 1.0 {
                prev_margin_box_right = 0.0;
            }
            prev_y = snap_y;

            // On the same line, shift this item right to eliminate overlap.
            if prev_margin_box_right > 0.0 {
                let shift = (prev_margin_box_right - snap_x).max(0.0);
                if shift > 0.01 {
                    shift_layout_box_x(&mut child.layout_box, shift);
                }
            }

            // Update the right edge of this item's margin box.
            let mr = fixed_nonnegative_px(&child.style.spacing.margin_right);
            let actual_x = prev_margin_box_right.max(snap_x);
            prev_margin_box_right = actual_x + snap_w + mr;
        }
    }

    /// Expand an auto-width flex container to the widest child's
    /// margin-box width.
    fn expand_auto_flex_width_to_children(&self, node: &mut LayoutNode) {
        let required_width = required_children_margin_box_width(node);
        grow_auto_layout_width(node, required_width);
    }

    /// Expand an auto-height flex container to account for child bottom
    /// margins.
    fn expand_auto_flex_height_to_children(&self, node: &mut LayoutNode) {
        let required_height = node
            .children
            .iter()
            .filter_map(LayoutChild::node)
            .filter_map(|child| {
                child.layout_box.iter().next().map(|model| {
                    model.border_box.bottom()
                        + fixed_nonnegative_px(&child.style.spacing.margin_bottom)
                })
            })
            .fold(0.0, f32::max);
        grow_auto_layout_height(node, required_height);
    }

    /// Layout of Flex child elements
    /// Layouts flex children with flex algorithm.
    fn layout_flex_children(
        &self,
        node: &mut LayoutNode,
        axis: Axis,
        intrinsic_pass: bool,
        base_ctx_for_children: &InternalLayoutContext,
    ) -> (f32, f32) {
        self.layout_out_of_flow_node_children(node, base_ctx_for_children, intrinsic_pass);
        // A previous container's plan must not be reused if this pass returns
        // early (no items) or only measured intrinsically.
        self.flex_plan_ready.set(false);

        let mut flex_items = std::mem::take(&mut node.items_buf);
        flex_items.clear();
        flex_items.extend(
            LayoutItems::new(&node.children)
                .filter(|item| item_participates_in_normal_flow(&node.children, item)),
        );
        if flex_items.is_empty() {
            node.items_buf = flex_items;
            node.items_buf_ready.set(true);
            return (0.0, 0.0);
        }

        let cbm = base_ctx_for_children.containing_block_main(axis);
        let vw = self.viewport_width;

        let vh = self.viewport_height;

        let gap = axis
            .gap(&node.style)
            .resolve_with(cbm, vw, vh)
            .unwrap_or(0.0)
            .max(0.0);

        // Reuse scratch buffer to avoid per-flex-container heap allocations.
        // Take ownership of the Vec so the RefMut is released immediately,
        // preventing reentrant borrow panics in nested flex containers.
        let mut states = take_scratch(&self.flex_states);
        states.resize(flex_items.len(), FlexItemState::default());
        self.init_flex_item_states(node, axis, base_ctx_for_children, &flex_items, &mut states);

        let single_line = node.style.flex_wrap == FlexWrap::NoWrap || cbm.is_none();
        if single_line {
            self.resolve_flex_line(node, &flex_items, &mut states, gap, cbm);
            let line_cross = if node.style.flex_wrap == FlexWrap::NoWrap {
                base_ctx_for_children.containing_block_cross(axis)
            } else {
                None
            };
            let res = self.finalize_flex_children_layout(
                node,
                axis,
                base_ctx_for_children,
                intrinsic_pass,
                &flex_items,
                &states,
                line_cross,
                0.0,
            );
            // Only the no-wrap single-line path records a plan: it is the
            // path measurements showed it pays for, and keeping wrapped
            // containers on the direct computation avoids carrying a second
            // line-plan consumer for every wrap/align-content case.
            if !intrinsic_pass && node.style.flex_wrap == FlexWrap::NoWrap {
                self.store_flex_plan(
                    &states,
                    &[FlexLinePlan {
                        range: 0..states.len(),
                        cross: res.1,
                        main_total: res.0,
                    }],
                );
            }
            restore_scratch(&self.flex_states, states);
            node.items_buf = flex_items;
            node.items_buf_ready.set(true);
            return res;
        }

        let mut line_ranges = take_scratch(&self.flex_line_ranges);
        collect_flex_line_ranges_from_states_into(
            &states,
            gap,
            cbm,
            node.style.flex_wrap,
            &mut line_ranges,
        );
        let cross_gap = axis
            .cross_gap(&node.style)
            .resolve_with(base_ctx_for_children.containing_block_cross(axis), vw, vh)
            .unwrap_or(0.0)
            .max(0.0);

        let mut resolved_lines = take_scratch(&self.flex_resolved_lines);
        let mut max_main: f32 = 0.0;
        let mut total_cross: f32 = 0.0;

        for range in &line_ranges {
            let (start, end) = (range.start, range.end);
            let items = &flex_items[start..end];
            self.resolve_flex_line(node, items, &mut states[start..end], gap, cbm);
            let (main, cross) = self.finalize_flex_children_layout(
                node,
                axis,
                base_ctx_for_children,
                intrinsic_pass,
                items,
                &states[start..end],
                None,
                0.0,
            );
            max_main = max_main.max(main);
            total_cross += cross;
            resolved_lines.push(FlexLinePlan {
                range: range.clone(),
                cross,
                main_total: main,
            });
        }

        total_cross += cross_gap * resolved_lines.len().saturating_sub(1) as f32;

        if node.style.align_content == AlignContent::Stretch
            && let Some(container_cross) = base_ctx_for_children.containing_block_cross(axis)
        {
            let extra =
                (container_cross - total_cross).max(0.0) / resolved_lines.len().max(1) as f32;
            if extra > EPSILON {
                total_cross = cross_gap * resolved_lines.len().saturating_sub(1) as f32;
                for line in &mut resolved_lines {
                    let (start, end) = (line.range.start, line.range.end);
                    line.cross += extra;
                    let (main, final_cross) = self.finalize_flex_children_layout(
                        node,
                        axis,
                        base_ctx_for_children,
                        intrinsic_pass,
                        &flex_items[start..end],
                        &states[start..end],
                        Some(line.cross),
                        extra,
                    );
                    max_main = max_main.max(main);
                    line.cross = final_cross.max(line.cross);
                    line.main_total = main;
                    total_cross += line.cross;
                }
            }
        }

        restore_scratch(&self.flex_resolved_lines, resolved_lines);
        restore_scratch(&self.flex_line_ranges, line_ranges);
        restore_scratch(&self.flex_states, states);
        node.items_buf = flex_items;
        node.items_buf_ready.set(true);
        (max_main, total_cross)
    }

    /// Records the sizing pass's resolved items and lines so the positioning
    /// pass can reuse them.
    fn store_flex_plan(&self, states: &[FlexItemState], lines: &[FlexLinePlan]) {
        // Stored in place: `restore_scratch` clears what it is given, so
        // round-tripping the plan through it would leave an empty plan behind.
        let mut plan_states = self.flex_plan_states.borrow_mut();
        plan_states.clear();
        plan_states.extend_from_slice(states);
        let mut plan_lines = self.flex_plan_lines.borrow_mut();
        plan_lines.clear();
        plan_lines.extend_from_slice(lines);
        self.flex_plan_ready.set(true);
    }

    fn resolve_flex_line(
        &self,
        node: &LayoutNode,
        flex_items: &[LayoutItem],
        states: &mut [FlexItemState],
        gap: f32,
        containing_main: Option<f32>,
    ) {
        let item_len = flex_items.len();
        let mut total_grow = states
            .iter()
            .filter(|state| !state.frozen_grow)
            .map(|state| state.grow)
            .sum();
        let mut remaining = flex_remaining(containing_main, states, gap, item_len);

        loop {
            if remaining > EPSILON {
                if total_grow <= 0.0 {
                    break;
                }
                self.flex_grow_redistribution(
                    states,
                    flex_items,
                    &mut remaining,
                    item_len,
                    &mut total_grow,
                    node,
                );
                if remaining.abs() < EPSILON {
                    break;
                }
            } else if remaining < -EPSILON {
                let old_remaining = remaining;
                self.flex_shrink_redistribution(states, flex_items, &mut remaining, item_len, node);
                if (old_remaining - remaining).abs() < EPSILON {
                    break;
                }
            } else {
                break;
            }
        }
    }

    fn flex_children_main_total(
        &self,
        node: &mut LayoutNode,
        axis: Axis,
        ctx: &InternalLayoutContext,
        items: &[LayoutItem],
    ) -> f32 {
        let vw = self.viewport_width;
        let vh = self.viewport_height;
        items
            .iter()
            .map(|item| match *item {
                LayoutItem::Node(index) => {
                    let child = node.children[index].node().unwrap();
                    let tuple = (child.layout_box.width_box(), child.layout_box.height_box());
                    let margin = self.resolve_margin(child, ctx).unwrap_or_default();
                    let margin_main = axis.edge_main(&margin);
                    axis.tuple_main(tuple) + margin_main.0 + margin_main.1
                }
                LayoutItem::Fragments(start, end) => {
                    let range = start..end;
                    match axis {
                        Axis::Horizontal => node.children[range.clone()]
                            .iter()
                            .map(|f| f.fragment().unwrap().node.width())
                            .sum(),
                        Axis::Vertical => {
                            let line_height = resolved_fragment_line_height(
                                &node.children,
                                range.clone(),
                                node.style.line_height.resolve_with(None, vw, vh),
                            );
                            let line_count = node.children[range.clone()]
                                .iter()
                                .filter(|f| {
                                    f.fragment()
                                        .map(|fragment| fragment.node.is_line_break())
                                        .unwrap_or(false)
                                })
                                .count()
                                + 1;
                            line_height * line_count as f32
                        }
                    }
                }
                LayoutItem::Custom(index) => {
                    if let LayoutChild::Custom(child) = &mut node.children[index] {
                        if child.style().display == Display::None {
                            0.0
                        } else {
                            let measured = child
                                .layouter_mut()
                                .measure(&crate::LayoutContext::from(ctx));
                            let tuple = (measured.width, measured.height);
                            axis.tuple_main(tuple)
                        }
                    } else {
                        0.0
                    }
                }
            })
            .sum()
    }

    fn flex_children_cross_max(
        &self,
        node: &mut LayoutNode,
        axis: Axis,
        ctx: &InternalLayoutContext,
        items: &[LayoutItem],
    ) -> f32 {
        let vw = self.viewport_width;
        let vh = self.viewport_height;
        items.iter().fold(0.0_f32, |maximum, item| {
            let size = match *item {
                LayoutItem::Node(index) => {
                    let child = node.children[index].node().unwrap();
                    let tuple = (child.layout_box.width_box(), child.layout_box.height_box());
                    let margin = self.resolve_margin(child, ctx).unwrap_or_default();
                    let margin_cross = match axis {
                        Axis::Horizontal => margin.top + margin.bottom,
                        Axis::Vertical => margin.left + margin.right,
                    };
                    axis.tuple_cross(tuple) + margin_cross
                }
                LayoutItem::Fragments(start, end) => {
                    let range = start..end;
                    let line_height = resolved_fragment_line_height(
                        &node.children,
                        range.clone(),
                        node.style.line_height.resolve_with(None, vw, vh),
                    );
                    let line_count = node.children[range.clone()]
                        .iter()
                        .filter(|child| {
                            child
                                .fragment()
                                .is_some_and(|fragment| fragment.node.is_line_break())
                        })
                        .count()
                        + 1;
                    match axis {
                        Axis::Horizontal => line_height * line_count as f32,
                        Axis::Vertical => node.children[range.clone()]
                            .iter()
                            .map(|f| f.fragment().unwrap().node.width())
                            .sum(),
                    }
                }
                LayoutItem::Custom(index) => {
                    let object = node.children[index].custom_child().unwrap();
                    let measured = object.layouter().measure(&crate::LayoutContext::from(ctx));
                    axis.tuple_cross((measured.width, measured.height))
                }
            };
            maximum.max(size)
        })
    }

    fn count_main_axis_auto_margins(
        &self,
        node: &LayoutNode,
        axis: Axis,
        items: &[LayoutItem],
    ) -> usize {
        let mut count = 0usize;
        for item in items {
            if let LayoutItem::Node(index) = item
                && let crate::LayoutChild::Node(n) = &node.children[*index]
            {
                if n.style.position.kind.is_out_of_flow() {
                    continue;
                }
                let spacing = &n.style.spacing;
                match axis {
                    Axis::Horizontal => {
                        if spacing.margin_left == crate::LengthOrAuto::Auto {
                            count += 1;
                        }
                        if spacing.margin_right == crate::LengthOrAuto::Auto {
                            count += 1;
                        }
                    }
                    Axis::Vertical => {
                        if spacing.margin_top == crate::LengthOrAuto::Auto {
                            count += 1;
                        }
                        if spacing.margin_bottom == crate::LengthOrAuto::Auto {
                            count += 1;
                        }
                    }
                }
            }
        }
        count
    }

    fn position_flex_node_child(
        &self,
        node: &mut LayoutNode,
        axis: Axis,
        ctx: &InternalLayoutContext,
        index: usize,
        state: Option<&FlexItemState>,
        placement: &mut FlexPlacementCtx,
    ) {
        let child_node = node.children[index].node_mut().unwrap();

        // The sizing pass already resolved this item's margins; only the
        // fallback path has to consult the style.
        let resolved_margin = state
            .is_none()
            .then(|| self.resolve_margin(child_node, ctx).unwrap_or_default());
        let (margin_start_resolved, margin_end_resolved) = match state {
            Some(state) => state.main_margin,
            None => axis.edge_main(resolved_margin.as_ref().unwrap()),
        };

        let (margin_start_auto, margin_end_auto) = match state {
            Some(state) => (state.main_margin_start_auto, state.main_margin_end_auto),
            None => match axis {
                Axis::Horizontal => (
                    child_node.style.spacing.margin_left == crate::LengthOrAuto::Auto,
                    child_node.style.spacing.margin_right == crate::LengthOrAuto::Auto,
                ),
                Axis::Vertical => (
                    child_node.style.spacing.margin_top == crate::LengthOrAuto::Auto,
                    child_node.style.spacing.margin_bottom == crate::LengthOrAuto::Auto,
                ),
            },
        };

        let margin_start = if margin_start_auto {
            placement.auto_unit
        } else {
            margin_start_resolved
        };
        let margin_end = if margin_end_auto {
            placement.auto_unit
        } else {
            margin_end_resolved
        };

        let child_box_size = (
            child_node.layout_box.width_box(),
            child_node.layout_box.height_box(),
        );
        let child_main_size = axis.tuple_main(child_box_size);

        if placement.reversed {
            placement.cursor_main -= margin_end;
            placement.cursor_main -= child_main_size;
        } else {
            placement.cursor_main += margin_start;
        }

        let child_main_pos = match axis {
            Axis::Horizontal => placement.content_box.x + placement.cursor_main,
            Axis::Vertical => placement.content_box.y + placement.cursor_main,
        };

        let child_cross_size = axis.tuple_cross(child_box_size);
        let available_cross = axis.rect_cross(&placement.content_box);

        let (margin_cross_start_auto, margin_cross_end_auto) = match state {
            Some(state) => (state.cross_margin_start_auto, state.cross_margin_end_auto),
            None => (
                match axis {
                    Axis::Horizontal => {
                        child_node.style.spacing.margin_top == crate::LengthOrAuto::Auto
                    }
                    Axis::Vertical => {
                        child_node.style.spacing.margin_left == crate::LengthOrAuto::Auto
                    }
                },
                match axis {
                    Axis::Horizontal => {
                        child_node.style.spacing.margin_bottom == crate::LengthOrAuto::Auto
                    }
                    Axis::Vertical => {
                        child_node.style.spacing.margin_right == crate::LengthOrAuto::Auto
                    }
                },
            ),
        };
        let (margin_cross_start, margin_cross_end) = match state {
            Some(state) => state.cross_margin,
            None => {
                let margin = resolved_margin.as_ref().unwrap();
                match axis {
                    Axis::Horizontal => (margin.top, margin.bottom),
                    Axis::Vertical => (margin.left, margin.right),
                }
            }
        };

        let cross_offset = if margin_cross_start_auto || margin_cross_end_auto {
            let free_cross_space = (available_cross - child_cross_size).max(0.0);
            if margin_cross_start_auto && margin_cross_end_auto {
                free_cross_space / 2.0
            } else if margin_cross_start_auto {
                free_cross_space
            } else {
                0.0
            }
        } else {
            // Definite cross margins offset the item within the line and
            // reduce the space alignment distributes.
            margin_cross_start
                + resolve_align_position(
                    child_node
                        .style
                        .item_style
                        .align_self
                        .unwrap_or(node.style.align_items),
                    child_cross_size + margin_cross_start + margin_cross_end,
                    available_cross,
                )
        };

        let child_cross_pos = match axis {
            Axis::Horizontal => {
                placement.content_box.y + placement.line_cross_offset + cross_offset
            }
            Axis::Vertical => placement.content_box.x + placement.line_cross_offset + cross_offset,
        };

        let child_origin = match axis {
            Axis::Horizontal => (child_main_pos, child_cross_pos),
            Axis::Vertical => (child_cross_pos, child_main_pos),
        };

        let relative_x = child_origin.0 - placement.content_box.x;
        let relative_y = child_origin.1 - placement.content_box.y;
        child_node
            .layout_box
            .shift_with_spans(relative_x, relative_y);

        if placement.reversed {
            placement.cursor_main -= margin_start + placement.gap + placement.gap_between;
        } else {
            placement.cursor_main +=
                child_main_size + margin_end + placement.gap + placement.gap_between;
        }
    }

    fn position_flex_fragments(
        &self,
        node: &mut LayoutNode,
        axis: Axis,
        range: std::ops::Range<usize>,
        placement: &mut FlexPlacementCtx,
    ) {
        let vw = self.viewport_width;
        let vh = self.viewport_height;
        let line_height = resolved_fragment_line_height(
            &node.children,
            range.clone(),
            node.style.line_height.resolve_with(None, vw, vh),
        );
        let fragment_width: f32 = node.children[range.clone()]
            .iter()
            .map(|f| f.fragment().unwrap().node.width())
            .sum();
        let line_count = node.children[range.clone()]
            .iter()
            .filter(|f| {
                f.fragment()
                    .map(|fragment| fragment.node.is_line_break())
                    .unwrap_or(false)
            })
            .count()
            + 1;
        let fragment_height = line_height * line_count as f32;

        let item_main_size = match axis {
            Axis::Horizontal => fragment_width,
            Axis::Vertical => fragment_height,
        };

        let item_cross_size = match axis {
            Axis::Horizontal => fragment_height,
            Axis::Vertical => fragment_width,
        };

        let child_main_pos = if placement.reversed {
            placement.cursor_main -= item_main_size;
            match axis {
                Axis::Horizontal => placement.content_box.x + placement.cursor_main,
                Axis::Vertical => placement.content_box.y + placement.cursor_main,
            }
        } else {
            match axis {
                Axis::Horizontal => placement.content_box.x + placement.cursor_main,
                Axis::Vertical => placement.content_box.y + placement.cursor_main,
            }
        };

        let available_cross = axis.rect_cross(&placement.content_box);
        let cross_offset =
            resolve_align_position(node.style.align_items, item_cross_size, available_cross);

        let child_cross_pos = match axis {
            Axis::Horizontal => {
                placement.content_box.y + placement.line_cross_offset + cross_offset
            }
            Axis::Vertical => placement.content_box.x + placement.line_cross_offset + cross_offset,
        };

        let line_ctx = match axis {
            Axis::Horizontal => LineContext {
                end_pos: (child_main_pos, child_cross_pos),
                current_x: child_main_pos,
                margin_start: 0.0,
                margin_end: 0.0,
            },
            Axis::Vertical => LineContext {
                end_pos: (child_cross_pos, child_main_pos),
                current_x: child_cross_pos,
                margin_start: 0.0,
                margin_end: 0.0,
            },
        };

        let outbox_width = match axis {
            Axis::Horizontal => child_main_pos + item_main_size,
            Axis::Vertical => child_cross_pos + item_cross_size,
        };

        let _ = flow_fragment_range(
            &mut node.children,
            range,
            line_ctx,
            0,
            line_height,
            outbox_width,
        );

        if placement.reversed {
            placement.cursor_main -= placement.gap + placement.gap_between;
        } else {
            placement.cursor_main += item_main_size + placement.gap + placement.gap_between;
        }
    }

    fn position_flex_custom(
        &self,
        node: &mut LayoutNode,
        axis: Axis,
        ctx: &InternalLayoutContext,
        index: usize,
        placement: &mut FlexPlacementCtx,
    ) {
        let measured = {
            let object = node.children[index].custom_child().unwrap();
            if object.style().display == Display::None {
                return;
            }
            object.layouter().measure(&crate::LayoutContext::from(ctx))
        };
        let tuple = (measured.width, measured.height);
        let item_main_size = axis.tuple_main(tuple);
        let item_cross_size = axis.tuple_cross(tuple);

        if placement.reversed {
            placement.cursor_main -= item_main_size;
        }

        let item_main_pos = match axis {
            Axis::Horizontal => placement.content_box.x + placement.cursor_main,
            Axis::Vertical => placement.content_box.y + placement.cursor_main,
        };

        let available_cross = axis.rect_cross(&placement.content_box);
        let cross_offset =
            resolve_align_position(node.style.align_items, item_cross_size, available_cross);

        let item_cross_pos = match axis {
            Axis::Horizontal => {
                placement.content_box.y + placement.line_cross_offset + cross_offset
            }
            Axis::Vertical => placement.content_box.x + placement.line_cross_offset + cross_offset,
        };

        let (x, y) = match axis {
            Axis::Horizontal => (item_main_pos, item_cross_pos),
            Axis::Vertical => (item_cross_pos, item_main_pos),
        };
        let (box_w, box_h) = match axis {
            Axis::Horizontal => (item_main_size, item_cross_size),
            Axis::Vertical => (item_cross_size, item_main_size),
        };

        let mut box_model =
            create_box_model(box_w, box_h, box_w, box_h, Edge::default(), Edge::default());
        box_model.shift(x, y);

        if let LayoutChild::Custom(child) = &mut node.children[index] {
            child.set_result(CustomObjectResult {
                spans: Vec::new(),
                box_model,
            });
        }

        if placement.reversed {
            placement.cursor_main -= placement.gap + placement.gap_between;
        } else {
            placement.cursor_main += item_main_size + placement.gap + placement.gap_between;
        }
    }

    /// Set child positions.
    fn position_flex_children(
        &self,
        node: &mut LayoutNode,
        axis: Axis,
        ctx: &InternalLayoutContext,
    ) {
        if node.children.is_empty() {
            return;
        }

        let content_box = match &node.layout_box {
            LayoutBox::BlockBox(box_model) => box_model.content_box,
            _ => return,
        };

        let gap = axis
            .gap(&node.style)
            .resolve_with(
                ctx.containing_block_main(axis),
                self.viewport_width,
                self.viewport_height,
            )
            .unwrap_or(0.0)
            .max(0.0);

        let mut items = std::mem::take(&mut node.items_buf);
        // The sizing pass that just ran already collected the participating
        // children; walking every child again only repeats that check.
        if !node.items_buf_ready.replace(false) {
            items.clear();
            items.extend(
                LayoutItems::new(&node.children)
                    .filter(|item| item_participates_in_normal_flow(&node.children, item)),
            );
        }

        if items.is_empty() {
            node.items_buf = items;
            return;
        }

        let reversed_main = Axis::is_reversed(&node.style.flex_direction);

        // The sizing pass records the resolved item margins and the single
        // line's main total for no-wrap containers, so positioning reuses them
        // instead of re-resolving margins and rescanning the children.
        // Moved, not taken through `take_scratch`: the plan has to survive the
        // gap between the sizing pass that wrote it and this pass.
        let plan_states = std::mem::take(&mut *self.flex_plan_states.borrow_mut());
        let plan_lines = std::mem::take(&mut *self.flex_plan_lines.borrow_mut());
        let plan_ready = self.flex_plan_ready.replace(false);
        let plan_ok = plan_ready && plan_states.len() == items.len() && !plan_lines.is_empty();

        if node.style.flex_wrap == FlexWrap::NoWrap {
            let line_cross = axis.rect_cross(&content_box);
            let children_main_total = if plan_ok {
                plan_lines[0].main_total
            } else {
                self.flex_children_main_total(node, axis, ctx, &items)
            };
            let line_states = plan_ok.then(|| plan_states.as_slice());
            self.position_flex_line(
                node,
                axis,
                ctx,
                content_box,
                gap,
                &items,
                line_states,
                children_main_total,
                line_cross,
                0.0,
                reversed_main,
            );
            restore_scratch(&self.flex_plan_lines, plan_lines);
            restore_scratch(&self.flex_plan_states, plan_states);
            node.items_buf = items;
            return;
        }

        let cross_gap = axis
            .cross_gap(&node.style)
            .resolve_with(
                Some(axis.rect_cross(&content_box)),
                self.viewport_width,
                self.viewport_height,
            )
            .unwrap_or(0.0)
            .max(0.0);

        // Wrapped containers recompute their lines here. The plan the sizing
        // pass keeps only describes the single line of a no-wrap container, so
        // there is nothing to reuse for them.
        let mut lines: Vec<FlexLinePlan> = Vec::new();
        let mut outer_main_sizes = take_scratch(&self.flex_outer_main_sizes);
        outer_main_sizes.reserve(items.len());
        for item in &items {
            outer_main_sizes.push(self.flex_children_main_total(
                node,
                axis,
                ctx,
                std::slice::from_ref(item),
            ));
        }

        let mut line_ranges = take_scratch(&self.flex_line_ranges);
        collect_flex_line_ranges_into(
            &outer_main_sizes,
            gap,
            Some(axis.rect_main(&content_box)),
            node.style.flex_wrap,
            &mut line_ranges,
        );
        lines.reserve(line_ranges.len());
        for range in &line_ranges {
            lines.push(FlexLinePlan {
                range: range.clone(),
                cross: self.flex_children_cross_max(node, axis, ctx, &items[range.clone()]),
                main_total: outer_main_sizes[range.clone()].iter().sum::<f32>()
                    + gap * range.len().saturating_sub(1) as f32,
            });
        }
        restore_scratch(&self.flex_line_ranges, line_ranges);
        restore_scratch(&self.flex_outer_main_sizes, outer_main_sizes);
        let cross_gaps_total = cross_gap * lines.len().saturating_sub(1) as f32;
        let mut line_cross_sizes = take_scratch(&self.flex_line_cross_sizes);
        line_cross_sizes.extend(lines.iter().map(|line| line.cross));
        let remaining_cross =
            axis.rect_cross(&content_box) - line_cross_sizes.iter().sum::<f32>() - cross_gaps_total;
        let (cross_start, cross_between, cross_stretch) =
            resolve_align_content(node.style.align_content, remaining_cross, lines.len());
        if cross_stretch > 0.0 {
            for size in &mut line_cross_sizes {
                *size += cross_stretch;
            }
        }

        let mut cross_cursor = if node.style.flex_wrap == FlexWrap::WrapReverse {
            axis.rect_cross(&content_box) - cross_start
        } else {
            cross_start
        };

        for (line_index, line) in lines.iter().enumerate() {
            let line_items = &items[line.range.clone()];
            let line_cross = line_cross_sizes[line_index];
            let line_cross_pos = if node.style.flex_wrap == FlexWrap::WrapReverse {
                cross_cursor -= line_cross;
                cross_cursor
            } else {
                cross_cursor
            };

            self.position_flex_line(
                node,
                axis,
                ctx,
                content_box,
                gap,
                line_items,
                None,
                line.main_total,
                line_cross,
                line_cross_pos,
                reversed_main,
            );

            if node.style.flex_wrap == FlexWrap::WrapReverse {
                cross_cursor -= cross_gap + cross_between;
            } else {
                cross_cursor += line_cross + cross_gap + cross_between;
            }
        }

        restore_scratch(&self.flex_line_cross_sizes, line_cross_sizes);
        restore_scratch(&self.flex_plan_lines, plan_lines);
        restore_scratch(&self.flex_plan_states, plan_states);
        node.items_buf = items;
    }

    #[allow(clippy::too_many_arguments)]
    fn position_flex_line(
        &self,
        node: &mut LayoutNode,
        axis: Axis,
        ctx: &InternalLayoutContext,
        content_box: Rect,
        gap: f32,
        line_items: &[LayoutItem],
        states: Option<&[FlexItemState]>,
        children_main_total: f32,
        line_cross: f32,
        line_cross_pos: f32,
        reversed_main: bool,
    ) {
        let line_box = match axis {
            Axis::Horizontal => Rect {
                x: content_box.x,
                y: content_box.y,
                width: content_box.width,
                height: line_cross,
            },
            Axis::Vertical => Rect {
                x: content_box.x,
                y: content_box.y,
                width: line_cross,
                height: content_box.height,
            },
        };

        let gaps_total = gap * line_items.len().saturating_sub(1) as f32;
        let remaining_space = axis.rect_main(&line_box) - children_main_total - gaps_total;
        let auto_margin_count = match states {
            Some(states) => states
                .iter()
                .map(|state| {
                    state.main_margin_start_auto as usize + state.main_margin_end_auto as usize
                })
                .sum(),
            None => self.count_main_axis_auto_margins(node, axis, line_items),
        };
        let has_auto_margins = auto_margin_count > 0;
        let auto_unit = if has_auto_margins {
            remaining_space.max(0.0) / auto_margin_count as f32
        } else {
            0.0
        };
        let (start_offset, gap_between) = if has_auto_margins {
            (0.0, 0.0)
        } else {
            resolve_justify_content(
                node.style.justify_content,
                remaining_space,
                line_items.len(),
            )
        };
        let use_reversed_alg =
            reversed_main && !matches!(node.style.justify_content, JustifyContent::End);
        let cursor_main = if use_reversed_alg {
            axis.rect_main(&line_box) - start_offset
        } else if reversed_main {
            0.0
        } else {
            start_offset
        };
        let mut placement = FlexPlacementCtx {
            content_box: line_box,
            line_cross_offset: line_cross_pos,
            cursor_main,
            auto_unit,
            gap_between,
            gap,
            reversed: use_reversed_alg,
        };

        for (item_index, item) in line_items.iter().cloned().enumerate() {
            match item {
                LayoutItem::Node(index) => self.position_flex_node_child(
                    node,
                    axis,
                    ctx,
                    index,
                    states.and_then(|states| states.get(item_index)),
                    &mut placement,
                ),
                LayoutItem::Fragments(start, end) => {
                    let range = start..end;
                    self.position_flex_fragments(node, axis, range, &mut placement)
                }
                LayoutItem::Custom(index) => {
                    self.position_flex_custom(node, axis, ctx, index, &mut placement)
                }
            }
        }
    }

    fn layout_out_of_flow_node_children(
        &self,
        node: &mut LayoutNode,
        ctx: &InternalLayoutContext,
        intrinsic_pass: bool,
    ) {
        for child in &mut node.children {
            let LayoutChild::Node(child) = child else {
                continue;
            };
            if child.style.position.kind.is_out_of_flow() {
                let _ = self.layout_node(child, ctx, EMPTY_LINE_CONTEXT, intrinsic_pass);
            }
        }
    }

    /// Applies relative and out-of-flow offsets after normal sizing is complete.
    /// Coordinates passed to children are absolute solely for resolving a
    /// positioned descendant against an ancestor containing block; stored box
    /// coordinates remain relative to the direct parent's content box.
    fn apply_positioning(
        &self,
        node: &mut LayoutNode,
        parent_content_origin: (f32, f32),
        containing_block: Rect,
    ) {
        let Some(initial_box) = node.layout_box.iter().next() else {
            return;
        };
        let initial_border = initial_box.border_box;
        let border_size = initial_border.size();

        let offset_basis = if node.style.position.kind == Position::Fixed {
            (self.viewport_width, self.viewport_height)
        } else {
            (containing_block.width, containing_block.height)
        };
        let resolve_x = |value: &LengthOrAuto| {
            value.resolve_with(
                Some(offset_basis.0),
                self.viewport_width,
                self.viewport_height,
            )
        };
        let resolve_y = |value: &LengthOrAuto| {
            value.resolve_with(
                Some(offset_basis.1),
                self.viewport_width,
                self.viewport_height,
            )
        };

        let left = resolve_x(&node.style.position.left);
        let right = resolve_x(&node.style.position.right);
        let top = resolve_y(&node.style.position.top);
        let bottom = resolve_y(&node.style.position.bottom);

        if node.style.position.kind == Position::Sticky {
            node.layout_box.set_sticky_edges(EdgeOption {
                left,
                top,
                right,
                bottom,
            });
        } else {
            let (dx, dy) = match node.style.position.kind {
                Position::Static => (0.0, 0.0),
                Position::Relative => (
                    left.unwrap_or_else(|| -right.unwrap_or_default()),
                    top.unwrap_or_else(|| -bottom.unwrap_or_default()),
                ),
                Position::Absolute | Position::Fixed => {
                    let target = if node.style.position.kind == Position::Fixed {
                        Rect {
                            x: 0.0,
                            y: 0.0,
                            width: self.viewport_width,
                            height: self.viewport_height,
                        }
                    } else {
                        containing_block
                    };
                    // `left`/`top` place the *margin* box against the
                    // containing block, so the border box starts one margin
                    // further in. Resolving the margins needs a containing
                    // block for their percentages, which is the same one the
                    // offsets were resolved against.
                    let margin = self
                        .resolve_margin(
                            node,
                            &InternalLayoutContext {
                                containing_block_width: Some(offset_basis.0),
                                containing_block_height: Some(offset_basis.1),
                                viewport_width: self.viewport_width,
                                viewport_height: self.viewport_height,
                                ..Default::default()
                            },
                        )
                        .unwrap_or_default();
                    let target_x = if let Some(left) = left {
                        target.x + left + margin.left
                    } else if let Some(right) = right {
                        target.right() - right - margin.right - border_size.0
                    } else {
                        parent_content_origin.0 + initial_border.x
                    };
                    let target_y = if let Some(top) = top {
                        target.y + top + margin.top
                    } else if let Some(bottom) = bottom {
                        target.bottom() - bottom - margin.bottom - border_size.1
                    } else {
                        parent_content_origin.1 + initial_border.y
                    };
                    (
                        target_x - parent_content_origin.0 - initial_border.x,
                        target_y - parent_content_origin.1 - initial_border.y,
                    )
                }
                Position::Sticky => unreachable!(),
            };

            node.layout_box.shift(dx, dy);
        }

        let Some(positioned_box) = node.layout_box.iter().next() else {
            return;
        };
        let border = positioned_box.border_box;
        let border_origin = (
            parent_content_origin.0 + border.x,
            parent_content_origin.1 + border.y,
        );
        let content_origin = (
            border_origin.0 + positioned_box.content_box.x - border.x,
            border_origin.1 + positioned_box.content_box.y - border.y,
        );
        let child_containing_block = if node.style.position.kind == Position::Static {
            containing_block
        } else {
            Rect {
                x: border_origin.0 + positioned_box.padding_box.x - border.x,
                y: border_origin.1 + positioned_box.padding_box.y - border.y,
                width: positioned_box.padding_box.width,
                height: positioned_box.padding_box.height,
            }
        };

        for child in &mut node.children {
            if let LayoutChild::Node(child) = child {
                self.apply_positioning(child, content_origin, child_containing_block);
            }
        }
    }

    fn init_flex_item_states(
        &self,
        node: &mut LayoutNode,
        axis: Axis,
        base_ctx_for_children: &InternalLayoutContext,
        flex_items: &[LayoutItem],
        states: &mut [FlexItemState],
    ) -> f32 {
        let cbm = base_ctx_for_children.containing_block_main(axis);
        let cbc = base_ctx_for_children.containing_block_cross(axis);
        let vw = self.viewport_width;
        let vh = self.viewport_height;
        let mut total_grow = 0.0;

        let base_ctx_for_children_align_items = node.style.align_items;

        for (item, state) in flex_items.iter().zip(states.iter_mut()) {
            match *item {
                LayoutItem::Node(index) => {
                    let ctx = base_ctx_for_children;
                    let node = node.children.get_mut(index).unwrap().node_mut().unwrap();

                    // One memoized resolution serves padding, border and
                    // margin; asking for each separately would rebuild and
                    // compare the same key three times per item.
                    let spacing = self.resolve_spacing(node, ctx);
                    let padding = spacing.padding;
                    state.main_padding = axis.edge_main(&padding);

                    let border = spacing.border;
                    state.main_border = axis.edge_main(&border);

                    let margin = spacing.margin.unwrap_or_default();
                    state.main_margin = axis.edge_main(&margin);
                    let (main_start_auto, main_end_auto) = match axis {
                        Axis::Horizontal => (
                            node.style.spacing.margin_left == LengthOrAuto::Auto,
                            node.style.spacing.margin_right == LengthOrAuto::Auto,
                        ),
                        Axis::Vertical => (
                            node.style.spacing.margin_top == LengthOrAuto::Auto,
                            node.style.spacing.margin_bottom == LengthOrAuto::Auto,
                        ),
                    };
                    state.main_margin_start_auto = main_start_auto;
                    state.main_margin_end_auto = main_end_auto;
                    state.cross_margin = match axis {
                        Axis::Horizontal => (margin.top, margin.bottom),
                        Axis::Vertical => (margin.left, margin.right),
                    };
                    state.cross_margin_start_auto =
                        axis.margin_cross_start(&node.style.spacing) == &LengthOrAuto::Auto;
                    state.cross_margin_end_auto =
                        axis.margin_cross_end(&node.style.spacing) == &LengthOrAuto::Auto;

                    state.main_min = axis.min_main(&node.style.size).resolve_with(cbm, vw, vh);
                    state.main_max = axis.max_main(&node.style.size).resolve_with(cbm, vw, vh);

                    let basis = node.style.item_style.flex_basis.resolve_with(cbm, vw, vh);

                    // A stretched item is laid out at the line's cross size
                    // anyway, so measuring it against that size up front keeps
                    // the measurement from recursing into the subtree with an
                    // indefinite cross size.
                    let assigned_cross = cbc.and_then(|cross| {
                        let aligned = node
                            .style
                            .item_style
                            .align_self
                            .unwrap_or(base_ctx_for_children_align_items);
                        if aligned != AlignItems::Stretch
                            || axis.size_cross(&node.style.size) != &LengthOrAuto::Auto
                        {
                            return None;
                        }
                        let start = axis
                            .margin_cross_start(&node.style.spacing)
                            .resolve_with(cbc, vw, vh)?;
                        let end = axis
                            .margin_cross_end(&node.style.spacing)
                            .resolve_with(cbc, vw, vh)?;
                        Some((cross - start - end).max(0.0))
                    });
                    let measured_ctx = InternalLayoutContext {
                        space: base_ctx_for_children.space.clone(),
                        parent_assigned_border_width: match axis {
                            Axis::Horizontal => None,
                            Axis::Vertical => assigned_cross,
                        },
                        parent_assigned_border_height: match axis {
                            Axis::Horizontal => assigned_cross,
                            Axis::Vertical => None,
                        },
                        ..*base_ctx_for_children
                    };

                    let base_content_main = match basis {
                        Some(v) => {
                            let v = resolve_content_size_with_box_sizing(
                                &node.style.box_sizing,
                                v,
                                state.main_padding,
                                state.main_border,
                            );

                            // With an indefinite main-axis containing size, measure the item's content
                            // before flexing and use the larger of flex-basis and content size.
                            // This prevents nested growing flex items from collapsing below their
                            // content's required size.
                            if cbm.is_none() && node.style.item_style.flex_grow > 0.0 {
                                let content_size = self.measure_flex_content(
                                    node,
                                    &Self::indefinite_main_ctx(measured_ctx.clone(), axis),
                                );
                                let content_main = axis.tuple_main(content_size);
                                v.max(content_main)
                            } else {
                                v
                            }
                        }
                        None => {
                            let explicit = axis
                                .size_main(&node.style.size)
                                .resolve_with(cbm, vw, vh)
                                .map(|s| {
                                    resolve_content_size_with_box_sizing(
                                        &node.style.box_sizing,
                                        s,
                                        state.main_padding,
                                        state.main_border,
                                    )
                                });

                            match explicit {
                                None => {
                                    let content_size = self.measure_flex_content(
                                        node,
                                        &Self::indefinite_main_ctx(measured_ctx, axis),
                                    );
                                    axis.tuple_main(content_size)
                                }
                                Some(v) => v,
                            }
                        }
                    };

                    if !state.frozen_grow {
                        total_grow += node.style.item_style.flex_grow;
                        if node.style.item_style.flex_grow == 0.0 {
                            state.frozen_grow = true;
                        }
                    }

                    if node.style.item_style.flex_shrink == 0.0 {
                        state.frozen_shrink = true;
                    }

                    state.main_size = base_content_main;
                    state.grow = node.style.item_style.flex_grow;
                    state.shrink = node.style.item_style.flex_shrink;
                }
                LayoutItem::Fragments(start, end) => {
                    let range = start..end;
                    let line_height = resolved_fragment_line_height(
                        &node.children,
                        range.clone(),
                        node.style.line_height.resolve_with(None, vw, vh),
                    );
                    let (fragment_width, fragment_height, _) = flow_fragment_range(
                        &mut node.children,
                        range.clone(),
                        EMPTY_LINE_CONTEXT,
                        0,
                        line_height,
                        base_ctx_for_children.containing_block_width.unwrap_or(vw),
                    );

                    state.main_size = match axis {
                        Axis::Horizontal => fragment_width,
                        Axis::Vertical => fragment_height,
                    };
                }
                LayoutItem::Custom(index) => {
                    if let LayoutChild::Custom(child) = &mut node.children[index] {
                        if child.style().display == Display::None {
                            state.main_size = 0.0;
                        } else {
                            let measured = child
                                .layouter_mut()
                                .measure(&crate::LayoutContext::from(base_ctx_for_children));
                            let tuple = (measured.width, measured.height);
                            state.main_size = axis.tuple_main(tuple);
                        }
                    }
                }
            }
        }

        total_grow
    }

    /// Returns a measurement context whose main-axis containing block is
    /// indefinite, so that `flex-basis: auto` with `width: auto` is measured
    /// from the item's content instead of being stretched to the containing
    /// block's main size.
    fn indefinite_main_ctx(ctx: InternalLayoutContext, axis: Axis) -> InternalLayoutContext {
        match axis {
            Axis::Horizontal => InternalLayoutContext {
                containing_block_width: None,
                available_width: None,
                ..ctx
            },
            Axis::Vertical => InternalLayoutContext {
                containing_block_height: None,
                ..ctx
            },
        }
    }

    fn measure_flex_content(
        &self,
        node: &mut LayoutNode,
        ctx: &InternalLayoutContext,
    ) -> (f32, f32) {
        // A leaf has no recursive work to save; avoid a map lookup/allocation.
        if node.children.is_empty() {
            let _ = self.layout_node(node, ctx, EMPTY_LINE_CONTEXT, true);
            return layout_box_content_box(&node.layout_box).size();
        }
        let key = (
            node as *const LayoutNode as usize,
            crate::cache::make_layout_key(ctx, self),
            node.style_version(),
        );
        if let Some(size) = self.flex_measurements.borrow().get(&key).copied() {
            return size;
        }
        let _ = self.layout_node(node, ctx, EMPTY_LINE_CONTEXT, true);
        let size = layout_box_content_box(&node.layout_box).size();
        self.flex_measurements.borrow_mut().insert(key, size);
        size
    }

    fn flex_grow_redistribution(
        &self,
        states: &mut [FlexItemState],
        flex_items: &[LayoutItem],
        remaining: &mut f32,
        item_len: usize,
        total_grow: &mut f32,
        node: &LayoutNode,
    ) {
        let mut used = 0.0;

        for i in 0..item_len {
            if states[i].frozen_grow {
                continue;
            }

            let item = &flex_items[i];
            let grow = states[i].grow;
            let delta = *remaining * (grow / *total_grow);
            let min = states[i].main_min;
            let max = states[i].main_max;
            let old_size = states[i].main_size;

            let clamped_content = clamp_flex_main_size(
                old_size,
                delta,
                min,
                max,
                flex_padding_border(&states[i]),
                flex_item_box_sizing(item, node),
            );

            let actual = clamped_content - old_size;
            states[i].main_size = clamped_content;
            used += actual;

            if (old_size + delta - clamped_content).abs() > EPSILON {
                states[i].frozen_grow = true;
                *total_grow -= grow;
            }
        }

        *remaining -= used;
    }

    fn flex_shrink_redistribution(
        &self,
        states: &mut [FlexItemState],
        flex_items: &[LayoutItem],
        remaining: &mut f32,
        item_len: usize,
        node: &LayoutNode,
    ) {
        let mut total_shrink_factor = 0.0;

        for state in &mut *states {
            if state.frozen_shrink {
                continue;
            }
            total_shrink_factor += state.shrink * state.main_size;
        }

        if total_shrink_factor <= 0.0 {
            return;
        }

        let mut used = 0.0;

        for i in 0..item_len {
            if states[i].frozen_shrink {
                continue;
            }

            let item = &flex_items[i];
            let shrink = states[i].shrink;
            let basis = states[i].main_size;
            let ratio = (shrink * basis) / total_shrink_factor;
            let delta = *remaining * ratio;
            let new_size = states[i].main_size + delta;
            let min = states[i].main_min;
            let max = states[i].main_max;
            let old_size = states[i].main_size;

            let clamped_content = clamp_flex_main_size(
                old_size,
                delta,
                min,
                max,
                flex_padding_border(&states[i]),
                flex_item_box_sizing(item, node),
            );

            let actual = clamped_content - old_size;
            states[i].main_size = clamped_content;
            used += actual;

            if (clamped_content - new_size).abs() > EPSILON {
                states[i].frozen_shrink = true;
            }
        }

        *remaining -= used;
    }

    #[allow(clippy::too_many_arguments)]
    fn finalize_flex_children_layout(
        &self,
        node: &mut LayoutNode,
        axis: Axis,
        base_ctx_for_children: &InternalLayoutContext,
        intrinsic_pass: bool,
        flex_items: &[LayoutItem],
        states: &[FlexItemState],
        line_cross_size: Option<f32>,
        cross_stretch: f32,
    ) -> (f32, f32) {
        let vw = self.viewport_width;
        let vh = self.viewport_height;
        let gap = axis
            .gap(&node.style)
            .resolve_with(base_ctx_for_children.containing_block_main(axis), vw, vh)
            .unwrap_or(0.0)
            .max(0.0);
        let gaps = gap * flex_items.len().saturating_sub(1) as f32;
        let mut total_border_main: f32 = 0.0;
        let mut max_cross: f32 = 0.0;

        // On the final pass, invalidate children's layout cache only when
        // align-content stretch actually changed the assigned cross size.
        // Without invalidation, stale cached boxes would be reused and
        // stretching would not apply. When cross_stretch is 0 (e.g.
        // align-content: Start), children can safely reuse their cached
        // layout boxes.
        // Only this line's items need it: walking every child of the container
        // would repeat the same scan once per line, which is quadratic for a
        // wrapped container.
        if !intrinsic_pass && cross_stretch > EPSILON {
            for item in flex_items {
                if let LayoutItem::Node(index) = *item
                    && let LayoutChild::Node(child_node) = &mut node.children[index]
                {
                    child_node.layout_box_cache[false as usize] = None;
                }
            }
        }

        for (item, state) in flex_items.iter().zip(states) {
            match *item {
                LayoutItem::Node(index) => {
                    let child = node.children.get_mut(index).unwrap().node_mut().unwrap();

                    let stretched_cross = self.compute_stretched_cross(
                        child,
                        axis,
                        line_cross_size,
                        &node.style,
                        state.cross_margin_start_auto,
                        state.cross_margin_end_auto,
                        state.cross_margin,
                    );

                    let (parent_assigned_border_width, parent_assigned_border_height) = {
                        let main_bargin_box = state.main_size
                            + state.main_padding.0
                            + state.main_padding.1
                            + state.main_border.0
                            + state.main_border.1;
                        match axis {
                            Axis::Horizontal => (Some(main_bargin_box), stretched_cross),
                            Axis::Vertical => (stretched_cross, Some(main_bargin_box)),
                        }
                    };

                    let ctx_for_child = InternalLayoutContext {
                        parent_assigned_border_width,
                        parent_assigned_border_height,
                        space: None,
                        ..*base_ctx_for_children
                    };

                    let _ =
                        self.layout_node(child, &ctx_for_child, EMPTY_LINE_CONTEXT, intrinsic_pass);

                    let (main_margin_start, main_margin_end) = state.main_margin;
                    let cross_margin = state.cross_margin.0 + state.cross_margin.1;
                    let tuple = (child.layout_box.width_box(), child.layout_box.height_box());
                    total_border_main +=
                        axis.tuple_main(tuple) + main_margin_start + main_margin_end;
                    max_cross = max_cross.max(axis.tuple_cross(tuple) + cross_margin);
                }
                LayoutItem::Fragments(start, end) => {
                    let range = start..end;
                    let line_height = resolved_fragment_line_height(
                        &node.children,
                        range.clone(),
                        node.style.line_height.resolve_with(None, vw, vh),
                    );
                    let (fragment_width, fragment_height, _) = flow_fragment_range(
                        &mut node.children,
                        range.clone(),
                        EMPTY_LINE_CONTEXT,
                        0,
                        line_height,
                        base_ctx_for_children.containing_block_width.unwrap_or(vw),
                    );

                    total_border_main += axis.tuple_main((fragment_width, fragment_height));
                    max_cross = max_cross.max(axis.tuple_cross((fragment_width, fragment_height)));
                }
                LayoutItem::Custom(index) => {
                    let object = node
                        .children
                        .get_mut(index)
                        .unwrap()
                        .custom_child()
                        .unwrap();
                    if object.style().display == Display::None {
                        continue;
                    }
                    let measured = object
                        .layouter()
                        .measure(&crate::LayoutContext::from(base_ctx_for_children));
                    let tuple = (measured.width, measured.height);
                    total_border_main += axis.tuple_main(tuple);
                    max_cross = max_cross.max(axis.tuple_cross(tuple));
                }
            }
        }

        (total_border_main + gaps, max_cross)
    }

    fn compute_stretched_cross(
        &self,
        child: &LayoutNode,
        axis: Axis,
        cbc: Option<f32>,
        parent_style: &Style,
        cross_margin_start_auto: bool,
        cross_margin_end_auto: bool,
        cross_margin: (f32, f32),
    ) -> Option<f32> {
        let is_auto_margin = cross_margin_start_auto || cross_margin_end_auto;

        let align = child
            .style
            .item_style
            .align_self
            .unwrap_or(parent_style.align_items);

        let is_auto_cross = axis.size_cross(&child.style.size) == &LengthOrAuto::Auto;

        if !is_auto_margin && matches!(align, AlignItems::Stretch) && is_auto_cross {
            cbc.map(|v| v - cross_margin.0 - cross_margin.1)
        } else {
            None
        }
    }

    /// Lays out inline fragments, wrapping and breaking lines.
    ///
    /// `line_used` is the height already taken by other inline-level content on
    /// the current line (an atomic inline-block, for instance). A line box is
    /// as tall as its tallest inline content (CSS 2.1 §10.8), so a line break
    /// advances past both `line_height` and `line_used`.
    fn flow_fragments(
        fragments: &mut Vec<&mut FragmentNode>,
        line_ctx: LineContext,
        line_index: usize,
        line_height: f32,
        line_used: f32,
        _outbox_width: f32,
        space: &FloatSpaceState,
    ) -> (Vec<LineSpan>, LineContext, usize) {
        let mut line_used = line_used;
        let mut cursor_x = line_ctx.end_pos.0;
        let mut cursor_y = line_ctx.end_pos.1;

        let mut current_x = line_ctx.current_x;

        let mut line_index = line_index;

        let mut if_first_of_line = true;

        // Line-wrap against floats: each line is confined to the horizontal
        // span its vertical position leaves free (`line_origin`..`line_end`),
        // rather than the full `outbox_width`. `line_origin` is the local x
        // where the current line visually begins; `line_start_x` is the flat
        // (accumulated) coordinate used for span extents.
        let (line_origin_start, line_end_first) = space.avail_at(cursor_y);
        let mut line_origin = line_origin_start;
        let mut line_end = line_end_first;
        current_x = current_x.max(line_origin);
        cursor_x = cursor_x.max(line_origin);
        let mut line_start_x = current_x;
        let mut visual_line_start_x = cursor_x;

        let mut line_span_buf = Vec::new();

        for fragment_node in fragments {
            match fragment_node.node {
                ItemFragment::LineBreak => {
                    let span = LineSpan {
                        x_range: line_start_x..current_x,
                        line_pos: (visual_line_start_x, cursor_y),
                        line_index,
                    };

                    if line_span_buf.is_empty() {
                        line_span_buf.push(span);
                    } else {
                        push_or_merge_line_span(&mut line_span_buf, span);
                    }

                    fragment_node.placement = Placement {
                        offset: (cursor_x, cursor_y),
                        line_index,
                    };

                    cursor_y += line_height.max(line_used);
                    line_used = 0.0;
                    line_index += 1;
                    let (start, end) = space.avail_at(cursor_y);
                    line_origin = start;
                    cursor_x = start;
                    current_x = start;
                    line_start_x = start;
                    visual_line_start_x = start;
                    line_end = end;
                    if_first_of_line = true;
                }

                ItemFragment::Fragment(fragment_item) => {
                    // Wrap if fragment doesn't fit the line's float-free span
                    // and the line isn't physically empty (cursor_x > line_origin
                    // catches inline child mid-line after previous siblings).
                    if cursor_x + fragment_item.width > line_end
                        && (!if_first_of_line || cursor_x > line_origin)
                    {
                        if line_start_x != current_x {
                            push_or_merge_line_span(
                                &mut line_span_buf,
                                LineSpan {
                                    x_range: line_start_x..current_x,
                                    line_pos: (visual_line_start_x, cursor_y),
                                    line_index,
                                },
                            );
                        }

                        cursor_y += line_height.max(line_used);
                        line_used = 0.0;
                        line_index += 1;
                        let (start, end) = space.avail_at(cursor_y);
                        line_origin = start;
                        cursor_x = start;
                        current_x = start;
                        line_start_x = start;
                        visual_line_start_x = start;
                        line_end = end;
                    }

                    fragment_node.placement = Placement {
                        offset: (cursor_x, cursor_y),
                        line_index,
                    };

                    cursor_x += fragment_item.width;
                    current_x += fragment_item.width;
                    line_used = line_used.max(fragment_item.height);
                    if_first_of_line = false;
                }
            }
        }

        if !if_first_of_line {
            push_or_merge_line_span(
                &mut line_span_buf,
                LineSpan {
                    x_range: line_start_x..current_x,
                    line_pos: (visual_line_start_x, cursor_y),
                    line_index,
                },
            );
        }

        (
            line_span_buf,
            LineContext {
                end_pos: (cursor_x, cursor_y),
                current_x,
                margin_start: 0.0,
                margin_end: 0.0,
            },
            line_index,
        )
    }

    /// ((content_width_opt, content_height_opt), border, padding)
    fn resolve_base_content_size_and_spacing(
        &self,
        node: &LayoutNode,
        ctx: &InternalLayoutContext,
    ) -> ((Option<f32>, Option<f32>), Edge, Edge) {
        let size_style = &node.style.size;
        let box_sizing = &node.style.box_sizing;
        let SpacingResolution {
            border, padding, ..
        } = self.resolve_spacing(node, ctx);

        let vw = self.viewport_width;
        let vh = self.viewport_height;

        // --- width ---
        // Parent-assigned (flex) size takes priority over explicit size
        let content_width = ctx
            .parent_assigned_border_width
            .map(|v| (v - (padding.left + padding.right) - (border.left + border.right)).max(0.0))
            .or(size_style
                .width
                .resolve_with(ctx.containing_block_width, vw, vh)
                .map(|width| {
                    let padding_edge = (padding.left, padding.right);
                    let border_edge = (border.left, border.right);
                    resolve_content_size_with_box_sizing(
                        box_sizing,
                        width,
                        padding_edge,
                        border_edge,
                    )
                }))
            .map(|width| {
                self.apply_size_constraints(
                    width,
                    size_style,
                    ctx,
                    true,
                    box_sizing,
                    padding.left + padding.right + border.left + border.right,
                )
            });

        // --- height ---
        // Parent-assigned (flex) size takes priority over explicit size
        let content_height = ctx
            .parent_assigned_border_height
            .map(|v| (v - (padding.top + padding.bottom) - (border.top + border.bottom)).max(0.0))
            .or(size_style
                .height
                .resolve_with(ctx.containing_block_height, vw, vh)
                .map(|height| {
                    let padding_edge = (padding.top, padding.bottom);
                    let border_edge = (border.top, border.bottom);
                    resolve_content_size_with_box_sizing(
                        box_sizing,
                        height,
                        padding_edge,
                        border_edge,
                    )
                }))
            .map(|height| {
                self.apply_size_constraints(
                    height,
                    size_style,
                    ctx,
                    false,
                    box_sizing,
                    padding.top + padding.bottom + border.top + border.bottom,
                )
            });

        // Deriving here, before block-level `auto` widths stretch, lets a
        // definite height win over the stretch.
        let size =
            self.apply_aspect_ratio(node, ctx, (content_width, content_height), border, padding);

        (size, border, padding)
    }

    /// Raises each row's base size to the height that `aspect-ratio` transfers
    /// from the column tracks.
    ///
    /// Only items whose inline size comes from the track (`auto` width,
    /// `justify-self: stretch`) and whose height is `auto` transfer anything;
    /// for any other item the height was already known when the rows were
    /// first sized.
    fn apply_grid_aspect_ratios(
        &self,
        node: &LayoutNode,
        slots: &[GridItemSlot],
        columns: &[f32],
        column_gap: f32,
        row_intrinsic: &mut [f32],
        ctx: &InternalLayoutContext,
    ) {
        for slot in slots {
            let LayoutItem::Node(index) = slot.item else {
                continue;
            };
            let child = node.children[index].node().unwrap();
            let justify = child
                .style
                .item_style
                .justify_self
                .unwrap_or(node.style.justify_items);
            if !matches!(child.style.size.width, LengthOrAuto::Auto)
                || !matches!(child.style.size.height, LengthOrAuto::Auto)
                || !matches!(justify, JustifyItems::Stretch)
            {
                continue;
            }

            let span = slot.column_span.max(1);
            let track_width = columns.iter().skip(slot.column).take(span).sum::<f32>()
                + column_gap * span.saturating_sub(1) as f32;
            let padding = self.resolve_padding(child, ctx);
            let border = self.resolve_border(child, ctx);
            let horizontal = padding.left + padding.right + border.left + border.right;
            let vertical = padding.top + padding.bottom + border.top + border.bottom;
            let (_, content_height) = self.apply_aspect_ratio(
                child,
                ctx,
                (Some((track_width - horizontal).max(0.0)), None),
                border,
                padding,
            );
            let Some(content_height) = content_height else {
                continue;
            };
            row_intrinsic[slot.row] = row_intrinsic[slot.row].max(content_height + vertical);
        }
    }

    /// Fills in the axis a node leaves `auto` from its `aspect-ratio`.
    ///
    /// `size` is the already-resolved content-box `(width, height)`; the ratio
    /// (`width / height`) only applies when exactly one of them is definite.
    /// The derived axis is clamped by its own min/max constraints and is never
    /// fed back into the other axis, matching `resolve_custom_box_size`.
    ///
    /// Callers control which axis is definite first: a block-level box derives
    /// from its stretched `auto` width, a flex or grid item from the size its
    /// parent assigned, and a grid row from its track width.
    #[inline]
    fn apply_aspect_ratio(
        &self,
        node: &LayoutNode,
        ctx: &InternalLayoutContext,
        (width, height): (Option<f32>, Option<f32>),
        border: Edge,
        padding: Edge,
    ) -> (Option<f32>, Option<f32>) {
        let Some(ratio) = node.style.aspect_ratio.filter(|ratio| ratio.is_valid()) else {
            return (width, height);
        };
        let ratio = ratio.get();

        match (width, height) {
            (Some(width), None) => {
                let height = self.apply_size_constraints(
                    width / ratio,
                    &node.style.size,
                    ctx,
                    false,
                    &node.style.box_sizing,
                    padding.top + padding.bottom + border.top + border.bottom,
                );
                (Some(width), Some(height))
            }
            (None, Some(height)) => {
                let width = self.apply_size_constraints(
                    height * ratio,
                    &node.style.size,
                    ctx,
                    true,
                    &node.style.box_sizing,
                    padding.left + padding.right + border.left + border.right,
                );
                (Some(width), Some(height))
            }
            (None, None) => {
                let Some(containing_width) = ctx.containing_block_width else {
                    return (None, None);
                };
                let width = self.apply_size_constraints(
                    containing_width,
                    &node.style.size,
                    ctx,
                    true,
                    &node.style.box_sizing,
                    padding.left + padding.right + border.left + border.right,
                );
                let height = self.apply_size_constraints(
                    width / ratio,
                    &node.style.size,
                    ctx,
                    false,
                    &node.style.box_sizing,
                    padding.top + padding.bottom + border.top + border.bottom,
                );
                (Some(width), Some(height))
            }
            size => size,
        }
    }

    /// Applies min/max size constraints to a dimension value.
    #[inline]
    fn apply_size_constraints(
        &self,
        value: f32,
        size_style: &crate::SizeStyle,
        ctx: &InternalLayoutContext,
        is_width: bool,
        box_sizing: &BoxSizing,
        padding_border_edge: f32,
    ) -> f32 {
        let containing_size = if is_width {
            ctx.containing_block_width
        } else {
            ctx.containing_block_height
        };

        let (min_constraint, max_constraint) = resolve_min_max(
            size_style,
            containing_size,
            self.viewport_width,
            self.viewport_height,
            is_width,
        );

        let (min_constraint, max_constraint) = match box_sizing {
            BoxSizing::BorderBox => (
                min_constraint.map(|m| (m - padding_border_edge).max(0.0)),
                max_constraint.map(|m| (m - padding_border_edge).max(0.0)),
            ),
            _ => (min_constraint, max_constraint),
        };

        clamp(value, min_constraint, max_constraint)
    }

    /// Resolves a node's padding, border and margins, memoized on the node.
    ///
    /// A node's spacing is queried several times per pass (base size, flex
    /// item setup, flow placement, intrinsic widths), and every query walks
    /// twelve `Length` values. The resolved edges only depend on the node's own
    /// style and on the containing block and viewport captured in
    /// [`SpacingKey`], so the result is computed once and reused.
    #[inline]
    fn resolve_spacing(&self, node: &LayoutNode, ctx: &InternalLayoutContext) -> SpacingResolution {
        let key = SpacingKey::new(
            node.style_version(),
            ctx.containing_block_width,
            self.viewport_width,
            self.viewport_height,
        );

        if let Some(cached) = node.spacing_resolution.get() {
            if cached.key == key {
                return cached;
            }
        }

        let spacing = &node.style.spacing;
        let percentage_base = ctx.containing_block_width;
        let vw = self.viewport_width;
        let vh = self.viewport_height;
        let resolve_len = |length: &Length| -> f32 {
            length.resolve_with(percentage_base, vw, vh).unwrap_or(0.0)
        };

        let resolution = SpacingResolution {
            key,
            padding: Edge {
                left: resolve_len(&spacing.padding_left),
                top: resolve_len(&spacing.padding_top),
                right: resolve_len(&spacing.padding_right),
                bottom: resolve_len(&spacing.padding_bottom),
            },
            border: Edge {
                left: resolve_len(&spacing.border_left),
                top: resolve_len(&spacing.border_top),
                right: resolve_len(&spacing.border_right),
                bottom: resolve_len(&spacing.border_bottom),
            },
            margin: EdgeOption {
                left: spacing.margin_left.resolve_with(percentage_base, vw, vh),
                top: spacing.margin_top.resolve_with(percentage_base, vw, vh),
                right: spacing.margin_right.resolve_with(percentage_base, vw, vh),
                bottom: spacing.margin_bottom.resolve_with(percentage_base, vw, vh),
            },
        };

        node.spacing_resolution.set(Some(resolution));

        resolution
    }

    #[inline]
    fn resolve_padding(&self, node: &LayoutNode, ctx: &InternalLayoutContext) -> Edge {
        self.resolve_spacing(node, ctx).padding
    }

    #[inline]
    fn resolve_border(&self, node: &LayoutNode, ctx: &InternalLayoutContext) -> Edge {
        self.resolve_spacing(node, ctx).border
    }

    #[inline]
    fn resolve_margin(&self, node: &LayoutNode, ctx: &InternalLayoutContext) -> EdgeOption {
        self.resolve_spacing(node, ctx).margin
    }

    /// Resolves the used content size of an out-of-flow box whose `auto`
    /// dimension is bounded by both opposite offsets.
    ///
    /// CSS 2.1 §10.3.7 / §10.6.4: when `width` is `auto` and both `left` and
    /// `right` are non-`auto`, the used border-box width is
    /// `containing-block width − margins − left − right` (and likewise for
    /// `height` with `top`/`bottom`). The containing block is the viewport for
    /// `position: fixed` and the ancestor padding box otherwise. This lets
    /// full-viewport overlays (`position: fixed; inset: 0`) fill the viewport
    /// instead of shrink-wrapping their content.
    fn resolve_out_of_flow_stretch(
        &self,
        node: &LayoutNode,
        ctx: &InternalLayoutContext,
        border: &Edge,
        padding: &Edge,
        margin: &EdgeOption,
    ) -> (Option<f32>, Option<f32>) {
        let position = &node.style.position;
        if !position.kind.is_out_of_flow() {
            return (None, None);
        }

        let fixed = position.kind == Position::Fixed;
        let cb_width = if fixed {
            Some(self.viewport_width)
        } else {
            ctx.containing_block_width
        };
        let cb_height = if fixed {
            Some(self.viewport_height)
        } else {
            ctx.containing_block_height
        };

        let resolve = |value: &LengthOrAuto, basis: f32| {
            value.resolve_with(Some(basis), self.viewport_width, self.viewport_height)
        };

        let pb_w = border.left + border.right + padding.left + padding.right;
        let pb_h = border.top + border.bottom + padding.top + padding.bottom;

        let mut width = None;
        if matches!(node.style.size.width, LengthOrAuto::Auto)
            && let Some(cb_width) = cb_width
            && let (Some(left), Some(right)) = (
                resolve(&position.left, cb_width),
                resolve(&position.right, cb_width),
            )
        {
            let border_box_width = (cb_width
                - left
                - right
                - margin.left.unwrap_or(0.0)
                - margin.right.unwrap_or(0.0))
            .max(0.0);
            width = Some(self.apply_size_constraints(
                (border_box_width - pb_w).max(0.0),
                &node.style.size,
                ctx,
                true,
                &node.style.box_sizing,
                pb_w,
            ));
        }

        let mut height = None;
        if matches!(node.style.size.height, LengthOrAuto::Auto)
            && let Some(cb_height) = cb_height
            && let (Some(top), Some(bottom)) = (
                resolve(&position.top, cb_height),
                resolve(&position.bottom, cb_height),
            )
        {
            let border_box_height = (cb_height
                - top
                - bottom
                - margin.top.unwrap_or(0.0)
                - margin.bottom.unwrap_or(0.0))
            .max(0.0);
            height = Some(self.apply_size_constraints(
                (border_box_height - pb_h).max(0.0),
                &node.style.size,
                ctx,
                false,
                &node.style.box_sizing,
                pb_h,
            ));
        }

        (width, height)
    }
}

// ==========================================

fn restore_flattened_children(node: &mut LayoutNode) {
    use crate::RestoreEntry;

    let map = std::mem::take(&mut node.flatten_restore);

    if !map.is_empty() {
        let flat = std::mem::take(&mut node.children);
        let mut flat_iter = flat.into_iter();
        let mut new_children = Vec::with_capacity(map.len());

        for entry in map {
            match entry {
                RestoreEntry::Direct => {
                    new_children.push(flat_iter.next().expect("missing direct layout child"));
                }
                RestoreEntry::Contents {
                    mut shell,
                    child_count,
                } => {
                    for _ in 0..child_count {
                        shell
                            .children
                            .push(flat_iter.next().expect("missing contents grandchild"));
                    }
                    new_children.push(LayoutChild::Node(shell));
                }
                RestoreEntry::CustomContents { shell } => {
                    new_children.push(LayoutChild::Custom(shell));
                }
            }
        }

        node.children = new_children;
    }

    // This node may have no flattened children of its own while deeper nodes
    // do, so the walk continues even when the restore list was empty.
    for child in &mut node.children {
        if let LayoutChild::Node(child) = child {
            restore_flattened_children(child);
        }
    }
}

#[inline]
fn flex_state_outer_main_size(state: &FlexItemState) -> f32 {
    state.main_size
        + state.main_padding.0
        + state.main_padding.1
        + state.main_border.0
        + state.main_border.1
        + state.main_margin.0
        + state.main_margin.1
}

fn collect_flex_line_ranges_into(
    outer_main_sizes: &[f32],
    gap: f32,
    available_main: Option<f32>,
    flex_wrap: FlexWrap,
    lines: &mut Vec<std::ops::Range<usize>>,
) {
    lines.clear();
    if outer_main_sizes.is_empty() {
        return;
    }
    let Some(available_main) = available_main else {
        lines.push(0..outer_main_sizes.len());
        return;
    };
    if flex_wrap == FlexWrap::NoWrap {
        lines.push(0..outer_main_sizes.len());
        return;
    }

    let mut start = 0;
    let mut used = 0.0;
    for (index, size) in outer_main_sizes.iter().copied().enumerate() {
        let candidate = if index == start {
            size
        } else {
            used + gap + size
        };
        if index > start && candidate > available_main + EPSILON {
            lines.push(start..index);
            start = index;
            used = size;
        } else {
            used = candidate;
        }
    }
    lines.push(start..outer_main_sizes.len());
}

fn collect_flex_line_ranges_from_states_into(
    states: &[FlexItemState],
    gap: f32,
    available_main: Option<f32>,
    flex_wrap: FlexWrap,
    lines: &mut Vec<std::ops::Range<usize>>,
) {
    lines.clear();
    if states.is_empty() {
        return;
    }
    let Some(available_main) = available_main else {
        lines.push(0..states.len());
        return;
    };
    if flex_wrap == FlexWrap::NoWrap {
        lines.push(0..states.len());
        return;
    }

    let mut start = 0;
    let mut used = 0.0;
    for (index, state) in states.iter().enumerate() {
        let size = flex_state_outer_main_size(state);
        let candidate = if index == start {
            size
        } else {
            used + gap + size
        };
        if index > start && candidate > available_main + EPSILON {
            lines.push(start..index);
            start = index;
            used = size;
        } else {
            used = candidate;
        }
    }
    lines.push(start..states.len());
}

fn flex_remaining(cbm: Option<f32>, states: &[FlexItemState], gap: f32, item_len: usize) -> f32 {
    let total_base_main: f32 = states.iter().map(|i| i.main_size).sum();
    let total_main_padding: f32 = states
        .iter()
        .map(|i| i.main_padding.0 + i.main_padding.1)
        .sum();
    let total_main_border: f32 = states
        .iter()
        .map(|i| i.main_border.0 + i.main_border.1)
        .sum();
    let total_main_margin: f32 = states
        .iter()
        .map(|i| i.main_margin.0 + i.main_margin.1)
        .sum();
    let gaps = gap * item_len.saturating_sub(1) as f32;
    cbm.map(|m| {
        m - (total_base_main + gaps + total_main_padding + total_main_border + total_main_margin)
    })
    .unwrap_or(0.0)
}

fn build_grid_slots(
    node: &LayoutNode,
    items: &[LayoutItem],
    explicit_column_count: usize,
    occupied: &mut Vec<bool>,
) -> Vec<GridItemSlot> {
    let mut column_count = explicit_column_count.max(1);
    let mut row_count = 0usize;
    for item in items {
        let (column, row) = grid_item_placements(node, item);
        if let Some(start) = column.start
            && matches!(
                column.end,
                GridPlacementEnd::Span(_) | GridPlacementEnd::Line(_)
            )
        {
            let span = grid_placement_span(column, column_count);
            let end = start.saturating_sub(1).saturating_add(span);

            if end <= MAX_GRID_TRACKS {
                column_count = column_count.max(end);
            }
        }
        if let Some(start) = row.start
            && matches!(
                row.end,
                GridPlacementEnd::Span(_) | GridPlacementEnd::Line(_)
            )
        {
            let span = grid_placement_span(row, row_count);
            let end = start.saturating_sub(1).saturating_add(span);

            if end <= MAX_GRID_TRACKS {
                row_count = row_count.max(end);
            }
        }
    }

    // Ensure at least one row so the flattened occupancy grid is non-empty.
    row_count = row_count.max(1);

    occupied.clear();
    occupied.resize(column_count * row_count, false);
    let mut cursor = 0usize;
    let mut slots = Vec::with_capacity(items.len());
    for &item in items {
        let (column, row) = grid_item_placements(node, &item);
        let column_span = grid_placement_span(column, column_count).min(column_count);
        let row_span = grid_placement_span(row, row_count);
        let explicit_column = column.start.map(|line| line.saturating_sub(1));
        let explicit_row = row.start.map(|line| line.saturating_sub(1));

        let (placed_row, placed_column) = if let (Some(row), Some(column)) =
            (explicit_row, explicit_column)
        {
            (row, column.min(column_count.saturating_sub(column_span)))
        } else {
            let mut candidate = explicit_row
                .map(|row| row * column_count)
                .or_else(|| {
                    explicit_column.map(|column| cursor / column_count * column_count + column)
                })
                .unwrap_or(cursor);
            loop {
                let candidate_row = candidate / column_count;
                let candidate_column = explicit_column.unwrap_or(candidate % column_count);
                let row_matches = explicit_row.is_none_or(|row| row == candidate_row);
                if row_matches
                    && candidate_column + column_span <= column_count
                    && grid_cells_available(
                        &occupied,
                        column_count,
                        candidate_row,
                        candidate_column,
                        row_span,
                        column_span,
                    )
                {
                    break (candidate_row, candidate_column);
                }
                candidate = if explicit_column.is_some() {
                    (candidate_row + 1) * column_count + explicit_column.unwrap_or(0)
                } else {
                    candidate + 1
                };
                if explicit_row.is_some() && candidate / column_count > explicit_row.unwrap_or(0) {
                    break (
                        explicit_row.unwrap_or(0),
                        explicit_column
                            .unwrap_or(0)
                            .min(column_count.saturating_sub(column_span)),
                    );
                }
            }
        };

        occupied.resize((placed_row + row_span) * column_count, false);

        mark_grid_cells(
            occupied,
            column_count,
            placed_row,
            placed_column,
            row_span,
            column_span,
        );
        cursor = cursor.max(placed_row * column_count + placed_column + column_span);
        slots.push(GridItemSlot {
            item,
            column: placed_column,
            row: placed_row,
            column_span,
            row_span,
            intrinsic_min_width: 0.0,
            intrinsic_width: 0.0,
            intrinsic_height: 0.0,
            intrinsic_min_content_width: 0.0,
            intrinsic_max_content_width: 0.0,
        });
    }
    slots
}

/// Computes how many tracks a placement spans, resolving negative end lines
/// against `line_count` (the number of tracks on that axis).
fn grid_placement_span(placement: GridPlacement, line_count: usize) -> usize {
    match (placement.start, placement.end) {
        (_, GridPlacementEnd::Span(span)) => span.max(1),
        (Some(start), end) => resolve_grid_end_line(end, line_count)
            .map(|end_line| end_line.saturating_sub(start).max(1))
            .unwrap_or(1),
        (None, _) => 1,
    }
}

/// Resolves the end of a placement to a one-based grid line. `line_count` is
/// the number of tracks on the axis; negative lines count backwards from the
/// last line, so `NegativeLine(1)` is the line just past the last track.
fn resolve_grid_end_line(end: GridPlacementEnd, line_count: usize) -> Option<usize> {
    match end {
        GridPlacementEnd::Span(_) => None,
        GridPlacementEnd::Line(line) => Some(line),
        GridPlacementEnd::NegativeLine(n) => {
            let n = n.max(1);
            let last = line_count.saturating_add(1);
            Some(last.saturating_sub(n - 1).max(1))
        }
    }
}

fn grid_item_placements(node: &LayoutNode, item: &LayoutItem) -> (GridPlacement, GridPlacement) {
    let style = match item {
        LayoutItem::Node(index) => node.children[*index].node().map(|child| &child.style),
        LayoutItem::Custom(index) => node.children[*index]
            .custom_child()
            .map(|child| child.style()),
        LayoutItem::Fragments(..) => None,
    };
    let Some(style) = style else {
        return Default::default();
    };
    if let Some(area) = style.grid_area.as_deref()
        && let Some(placement) = named_grid_area(&node.style.grid_template_areas, area)
    {
        return placement;
    }
    (style.grid_column, style.grid_row)
}

fn named_grid_area(areas: &[Vec<String>], name: &str) -> Option<(GridPlacement, GridPlacement)> {
    let mut min_column: Option<usize> = None;
    let mut max_column: Option<usize> = None;
    let mut min_row: Option<usize> = None;
    let mut max_row: Option<usize> = None;

    for (row, names) in areas.iter().enumerate() {
        for (column, area) in names.iter().enumerate() {
            if area == name {
                min_column = Some(min_column.map_or(column, |v| v.min(column)));
                max_column = Some(max_column.map_or(column, |v| v.max(column)));
                min_row = Some(min_row.map_or(row, |v| v.min(row)));
                max_row = Some(max_row.map_or(row, |v| v.max(row)));
            }
        }
    }

    let (Some(min_column), Some(max_column), Some(min_row), Some(max_row)) =
        (min_column, max_column, min_row, max_row)
    else {
        return None;
    };

    Some((
        GridPlacement {
            start: Some(min_column + 1),
            end: GridPlacementEnd::Line(max_column + 2),
        },
        GridPlacement {
            start: Some(min_row + 1),
            end: GridPlacementEnd::Line(max_row + 2),
        },
    ))
}

fn grid_cells_available(
    occupied: &[bool],
    column_count: usize,
    row: usize,
    column: usize,
    row_span: usize,
    column_span: usize,
) -> bool {
    (row..row + row_span).all(|r| {
        let base = r * column_count;
        (column..column + column_span).all(|c| !occupied.get(base + c).copied().unwrap_or(false))
    })
}

fn mark_grid_cells(
    occupied: &mut [bool],
    column_count: usize,
    row: usize,
    column: usize,
    row_span: usize,
    column_span: usize,
) {
    for r in row..row + row_span {
        let base = r * column_count;
        for c in column..column + column_span {
            occupied[base + c] = true;
        }
    }
}

#[allow(clippy::too_many_arguments)]
fn expand_grid_tracks(
    tracks: &[GridTrack],
    available: Option<f32>,
    gap: f32,
    item_count: usize,
    viewport_width: f32,
    viewport_height: f32,
) -> Vec<GridTrack> {
    let mut expanded = Vec::new();
    for track in tracks {
        let GridTrack::Repeat(repeat, pattern) = track else {
            expanded.push(track.clone());
            continue;
        };
        if pattern.is_empty() {
            continue;
        }
        let count = match repeat {
            GridRepeat::Count(count) => *count,
            GridRepeat::AutoFit | GridRepeat::AutoFill => {
                let pattern_width = pattern
                    .iter()
                    .map(|track| {
                        grid_track_minimum(track, available, viewport_width, viewport_height)
                    })
                    .sum::<f32>()
                    + gap * pattern.len().saturating_sub(1) as f32;
                let fit = if pattern_width <= EPSILON {
                    1
                } else {
                    available
                        .map(|available| {
                            ((available + gap) / (pattern_width + gap)).floor() as usize
                        })
                        .unwrap_or(1)
                        .max(1)
                };
                match repeat {
                    GridRepeat::AutoFit => fit.min(item_count.div_ceil(pattern.len()).max(1)),
                    GridRepeat::AutoFill => fit,
                    GridRepeat::Count(_) => unreachable!(),
                }
            }
        }
        .min(MAX_GRID_TRACKS / pattern.len());
        for _ in 0..count {
            expanded.extend(pattern.iter().cloned());
        }
    }
    expanded
}

fn grid_track_minimum(
    track: &GridTrack,
    available: Option<f32>,
    viewport_width: f32,
    viewport_height: f32,
) -> f32 {
    match track {
        GridTrack::Breadth(breadth) => breadth
            .resolve_with(available, viewport_width, viewport_height)
            .unwrap_or(0.0)
            .max(0.0),
        GridTrack::Flex(_) => 0.0,
        GridTrack::MinMax(minimum, _) => {
            grid_track_minimum(minimum, available, viewport_width, viewport_height)
        }
        GridTrack::Repeat(_, pattern) => pattern
            .iter()
            .map(|track| grid_track_minimum(track, available, viewport_width, viewport_height))
            .sum(),
    }
}

fn grid_track_flex_factor(track: &GridTrack) -> f32 {
    match track {
        GridTrack::Flex(factor) => factor.max(0.0),
        GridTrack::MinMax(_, maximum) => grid_track_flex_factor(maximum),
        _ => 0.0,
    }
}

#[allow(clippy::too_many_arguments)]
fn resolve_grid_tracks(
    explicit: &[GridTrack],
    count: usize,
    available: Option<f32>,
    gap: f32,
    intrinsic_min: &[f32],
    intrinsic_max: &[f32],
    implicit_fallback: Option<f32>,
    viewport_width: f32,
    viewport_height: f32,
) -> Vec<f32> {
    let mut sizes = vec![0.0; count];
    let mut flex_total = 0.0;
    for index in 0..count {
        let is_implicit = index >= explicit.len();
        match explicit.get(index).cloned().unwrap_or_default() {
            GridTrack::Breadth(breadth) => {
                sizes[index] = breadth
                    .resolve_with(available, viewport_width, viewport_height)
                    .unwrap_or_else(|| {
                        if matches!(breadth, LengthOrAuto::Auto) && available.is_some() {
                            if is_implicit {
                                implicit_fallback.unwrap_or(intrinsic_min[index])
                            } else {
                                intrinsic_min[index]
                            }
                        } else if is_implicit {
                            implicit_fallback.unwrap_or(intrinsic_max[index])
                        } else {
                            intrinsic_max[index]
                        }
                    })
                    .max(0.0);
            }
            GridTrack::Flex(factor) => {
                flex_total += factor.max(0.0);
                if available.is_none() {
                    sizes[index] = if is_implicit {
                        implicit_fallback.unwrap_or(intrinsic_max[index])
                    } else {
                        intrinsic_max[index]
                    };
                }
            }
            GridTrack::MinMax(minimum, maximum) => {
                let minimum =
                    grid_track_minimum(&minimum, available, viewport_width, viewport_height);
                let factor = grid_track_flex_factor(&maximum);
                flex_total += factor;
                sizes[index] = minimum.max(if available.is_none() {
                    if is_implicit {
                        implicit_fallback.unwrap_or(intrinsic_max[index])
                    } else {
                        intrinsic_max[index]
                    }
                } else {
                    0.0
                });
                if factor == 0.0 {
                    sizes[index] = match maximum.as_ref() {
                        GridTrack::Breadth(breadth) => breadth
                            .resolve_with(available, viewport_width, viewport_height)
                            .unwrap_or(if is_implicit {
                                implicit_fallback.unwrap_or(intrinsic_max[index])
                            } else {
                                intrinsic_max[index]
                            }),
                        _ => {
                            if is_implicit {
                                implicit_fallback.unwrap_or(intrinsic_max[index])
                            } else {
                                intrinsic_max[index]
                            }
                        }
                    }
                    .max(minimum);
                }
            }
            GridTrack::Repeat(_, _) => unreachable!("grid repeats must be expanded first"),
        }
    }

    // Grow auto tracks from their minimum contribution toward max-content,
    // without consuming more than the definite space left in the grid.
    if let Some(available) = available {
        let gaps = gap * count.saturating_sub(1) as f32;
        let mut remaining = (available - gaps - sizes.iter().sum::<f32>()).max(0.0);
        let mut auto_tracks = (0..count)
            .filter(|index| {
                matches!(
                    explicit.get(*index).cloned().unwrap_or_default(),
                    GridTrack::Breadth(LengthOrAuto::Auto)
                )
            })
            .collect::<Vec<_>>();

        while remaining > f32::EPSILON && !auto_tracks.is_empty() {
            let share = remaining / auto_tracks.len() as f32;
            let mut used = 0.0;
            auto_tracks.retain(|index| {
                let growth = (intrinsic_max[*index] - sizes[*index]).max(0.0).min(share);
                sizes[*index] += growth;
                used += growth;
                intrinsic_max[*index] - sizes[*index] > f32::EPSILON
            });
            if used <= f32::EPSILON {
                break;
            }
            remaining -= used;
        }
    }

    if let Some(available) = available
        && flex_total > 0.0
    {
        let gaps = gap * count.saturating_sub(1) as f32;
        let remaining = (available - gaps - sizes.iter().sum::<f32>()).max(0.0);
        for (index, size) in sizes.iter_mut().enumerate() {
            if let Some(track) = explicit.get(index) {
                let factor = grid_track_flex_factor(track);
                if factor > 0.0 {
                    *size += remaining * factor / flex_total;
                }
            }
        }
    }
    sizes
}

fn flex_item_box_sizing(item: &LayoutItem, node: &LayoutNode) -> Option<BoxSizing> {
    if let LayoutItem::Node(index) = item {
        Some(node.children[*index].node().unwrap().style.box_sizing)
    } else {
        None
    }
}

fn flex_padding_border(state: &FlexItemState) -> f32 {
    state.main_padding.0 + state.main_padding.1 + state.main_border.0 + state.main_border.1
}

#[inline]
fn resolve_min_max(
    size_style: &crate::SizeStyle,
    containing_size: Option<f32>,
    vw: f32,
    vh: f32,
    is_width: bool,
) -> (Option<f32>, Option<f32>) {
    if is_width {
        (
            size_style.min_width.resolve_with(containing_size, vw, vh),
            size_style.max_width.resolve_with(containing_size, vw, vh),
        )
    } else {
        (
            size_style.min_height.resolve_with(containing_size, vw, vh),
            size_style.max_height.resolve_with(containing_size, vw, vh),
        )
    }
}

/// Resolves content size based on the box-sizing property.
///
/// # Arguments
/// * `box_sizing` - Box-sizing style
/// * `size` - The border or content box size to resolve
/// * `padding_edge` - (padding start, padding end)
/// * `border_edge` - (border start, border end)
#[inline]
fn resolve_content_size_with_box_sizing(
    box_sizing: &BoxSizing,
    size: f32,
    padding_edge: (f32, f32),
    border_edge: (f32, f32),
) -> f32 {
    match box_sizing {
        BoxSizing::ContentBox => size,
        BoxSizing::BorderBox => {
            size - padding_edge.0 - padding_edge.1 - border_edge.0 - border_edge.1
        }
    }
    .max(0.0)
}

/// Returns the content box of a laid-out box, regardless of whether it was
/// produced as a block or an inline box.
///
/// Flex item measurement needs the intrinsic main size of the child; an
/// inline-level child (e.g. `display: inline-block`) yields an
/// [`LayoutBox::InlineBox`], so reading only the block branch collapses it to
/// zero.
fn layout_box_content_box(layout_box: &LayoutBox) -> Rect {
    match layout_box {
        LayoutBox::BlockBox(b) => b.content_box,
        LayoutBox::InlineBox(l) => l.box_model.content_box,
        LayoutBox::None => Rect::default(),
    }
}

/// Intrinsic min-content and max-content widths.
#[derive(Clone, Copy, Default)]
struct IntrinsicWidths {
    min: f32,
    max: f32,
}

/// Folds the current inline line into the accumulated intrinsic widths.
fn flush_intrinsic_line(
    result: &mut IntrinsicWidths,
    line_max: &mut f32,
    line_min: &mut f32,
    has_line: &mut bool,
) {
    if *has_line {
        result.max = result.max.max(*line_max);
        result.min = result.min.max(*line_min);
        *line_max = 0.0;
        *line_min = 0.0;
        *has_line = false;
    }
}

/// Clamps a value between optional minimum and maximum bounds.
#[inline]
fn clamp(value: f32, min: Option<f32>, max: Option<f32>) -> f32 {
    let v = min.map_or(value, |m| value.max(m));
    max.map_or(v, |m| v.min(m))
}

/// Clamps a flex item's content size, accounting for box-sizing.
fn clamp_flex_main_size(
    main_size: f32,
    delta: f32,
    min: Option<f32>,
    max: Option<f32>,
    padding_border_main: f32,
    box_sizing: Option<BoxSizing>,
) -> f32 {
    let proposed_content = main_size + delta;
    match box_sizing {
        Some(BoxSizing::ContentBox) => clamp(proposed_content, min, max),
        Some(BoxSizing::BorderBox) => {
            let proposed_border = proposed_content + padding_border_main;
            let clamped_border = clamp(proposed_border, min, max);
            (clamped_border - padding_border_main).max(0.0)
        }
        None => clamp(proposed_content, min, max),
    }
}

fn item_participates_in_normal_flow(children: &[LayoutChild], item: &LayoutItem) -> bool {
    match item {
        LayoutItem::Node(index) => {
            let child = children[*index].node().unwrap();
            // `display: none` elements generate no box and must not take part
            // in flex/grid distribution (they would otherwise consume grow
            // space and gap slots as if they were visible).
            child.style.display != Display::None && !child.style.position.kind.is_out_of_flow()
        }
        LayoutItem::Fragments(..) => true,
        LayoutItem::Custom(index) => children[*index].custom_child().is_none_or(|object| {
            object.style().display != Display::None
                && !object.style().position.kind.is_out_of_flow()
        }),
    }
}

struct LayoutItems<'a> {
    children: &'a [LayoutChild],
    index: usize,
}

impl<'a> LayoutItems<'a> {
    fn new(children: &'a [LayoutChild]) -> Self {
        Self { children, index: 0 }
    }
}

impl<'a> Iterator for LayoutItems<'a> {
    type Item = LayoutItem;

    fn next(&mut self) -> Option<Self::Item> {
        let i = self.index;
        if i >= self.children.len() {
            return None;
        }
        match &self.children[i] {
            LayoutChild::Node(_) => {
                self.index = i + 1;
                Some(LayoutItem::Node(i))
            }
            LayoutChild::Fragment(_) => {
                let start = i;
                let mut end = i + 1;
                while end < self.children.len()
                    && matches!(self.children[end], LayoutChild::Fragment(_))
                {
                    end += 1;
                }
                self.index = end;
                Some(LayoutItem::Fragments(start, end))
            }
            LayoutChild::Custom(_) => {
                self.index = i + 1;
                Some(LayoutItem::Custom(i))
            }
        }
    }
}

fn resolved_fragment_line_height(
    children: &[LayoutChild],
    range: std::ops::Range<usize>,
    line_height: Option<f32>,
) -> f32 {
    line_height.unwrap_or_else(|| {
        children[range]
            .iter()
            .filter_map(|child| child.fragment())
            .map(|fragment| fragment.node.height())
            .fold(0.0_f32, f32::max)
    })
}

fn flow_fragment_range(
    children: &mut [LayoutChild],
    range: std::ops::Range<usize>,
    line_ctx: LineContext,
    line_index: usize,
    line_height: f32,
    outbox_width: f32,
) -> (f32, f32, LineContext) {
    let mut fragment_node_buffer = children[range]
        .iter_mut()
        .filter_map(|child| child.fragment_mut())
        .collect();

    let (line_spans, line_ctx, _) = LayoutEngine::flow_fragments(
        &mut fragment_node_buffer,
        line_ctx,
        line_index,
        line_height,
        0.0,
        outbox_width,
        &FloatSpaceState::empty(outbox_width),
    );

    let width = line_spans
        .iter()
        .map(|span| span.width())
        .filter(|width| !width.is_nan())
        .max_by(f32::total_cmp)
        .unwrap_or(0.0);

    let height = if line_spans.is_empty() {
        0.0
    } else {
        line_height * line_spans.len() as f32
    };

    (width, height, line_ctx)
}

fn push_or_merge_line_span(spans: &mut Vec<LineSpan>, span: LineSpan) {
    if let Some(last) = spans.last_mut()
        && last.line_pos.1 == span.line_pos.1
        && last.x_range.end >= span.x_range.start
    {
        last.x_range.end = last.x_range.end.max(span.x_range.end);
        last.x_range.start = last.x_range.start.min(span.x_range.start);
        last.line_pos.0 = last.line_pos.0.min(span.line_pos.0);
        return;
    }

    spans.push(span);
}

/// Creates a box model with specified dimensions and spacing.
#[inline]
fn create_box_model(
    content_width: f32,
    content_height: f32,
    children_width: f32,
    children_height: f32,
    padding_edge: Edge,
    border_edge: Edge,
) -> BoxModel {
    let Edge {
        left: pl,
        top: pt,
        right: pr,
        bottom: pb,
    } = padding_edge;
    let Edge {
        left: bl,
        top: bt,
        right: br,
        bottom: bb,
    } = border_edge;

    let content_width = content_width.max(0.0);
    let content_height = content_height.max(0.0);

    let border_box = Rect {
        x: 0.0,
        y: 0.0,
        width: content_width + pl + pr + bl + br,
        height: content_height + pt + pb + bt + bb,
    };

    let padding_box = Rect {
        x: bl,
        y: bt,
        width: content_width + pl + pr,
        height: content_height + pt + pb,
    };

    let content_box = Rect {
        x: bl + pl,
        y: bt + pt,
        width: content_width,
        height: content_height,
    };

    let children_box = Rect {
        width: children_width,
        height: children_height,
        ..content_box
    };

    BoxModel {
        sticky_edges: None,
        content_box,
        padding_box,
        border_box,
        children_box,
    }
}

fn resolve_justify_content(
    justify: JustifyContent,
    remaining_space: f32,
    items: usize,
) -> (f32, f32) {
    match justify {
        JustifyContent::Start => (0.0, 0.0),
        JustifyContent::Center => (remaining_space / 2.0, 0.0),
        JustifyContent::End => (remaining_space, 0.0),
        JustifyContent::SpaceBetween => {
            if items > 1 {
                (0.0, remaining_space / (items - 1) as f32)
            } else {
                (0.0, 0.0)
            }
        }
        JustifyContent::SpaceAround => {
            if items > 0 {
                let gap = remaining_space / items as f32;
                (gap / 2.0, gap)
            } else {
                (0.0, 0.0)
            }
        }
        JustifyContent::SpaceEvenly => {
            if items > 0 {
                let gap = remaining_space / (items + 1) as f32;
                (gap, gap)
            } else {
                (0.0, 0.0)
            }
        }
    }
}

fn resolve_align_content(
    align: AlignContent,
    remaining_space: f32,
    lines: usize,
) -> (f32, f32, f32) {
    match align {
        AlignContent::Start => (0.0, 0.0, 0.0),
        AlignContent::Center => (remaining_space / 2.0, 0.0, 0.0),
        AlignContent::End => (remaining_space, 0.0, 0.0),
        AlignContent::SpaceBetween if lines > 1 && remaining_space > 0.0 => {
            (0.0, remaining_space / (lines - 1) as f32, 0.0)
        }
        AlignContent::SpaceAround if lines > 0 && remaining_space > 0.0 => {
            let between = remaining_space / lines as f32;
            (between / 2.0, between, 0.0)
        }
        AlignContent::SpaceEvenly if lines > 0 && remaining_space > 0.0 => {
            let between = remaining_space / (lines + 1) as f32;
            (between, between, 0.0)
        }
        AlignContent::Stretch if lines > 0 && remaining_space > 0.0 => {
            (0.0, 0.0, remaining_space / lines as f32)
        }
        AlignContent::SpaceBetween
        | AlignContent::SpaceAround
        | AlignContent::SpaceEvenly
        | AlignContent::Stretch => (0.0, 0.0, 0.0),
    }
}

fn resolve_align_position(align: AlignItems, child_size: f32, available: f32) -> f32 {
    match align {
        AlignItems::Start => 0.0,
        AlignItems::Center => ((available - child_size) / 2.0).max(0.0),
        AlignItems::End => (available - child_size).max(0.0),
        AlignItems::Stretch => 0.0,
    }
}

fn resolve_justify_position(justify: JustifyItems, child_size: f32, available: f32) -> f32 {
    match justify {
        JustifyItems::Start => 0.0,
        JustifyItems::Center => ((available - child_size) / 2.0).max(0.0),
        JustifyItems::End => (available - child_size).max(0.0),
        JustifyItems::Stretch => 0.0,
    }
}

fn resolve_flow_margin_auto(
    ml_opt: Option<f32>,
    mr_opt: Option<f32>,
    content_width_opt: Option<f32>,
    child_node: &LayoutNode,
    child_is_block: bool,
) -> (f32, f32) {
    if child_is_block {
        let child_width = child_node.layout_box.width_box();
        match (ml_opt, mr_opt, content_width_opt) {
            (None, None, Some(cw)) => {
                let auto = ((cw - child_width) / 2.0).max(0.0);
                (auto, auto)
            }
            (None, Some(mr), Some(cw)) => {
                let auto = (cw - child_width - mr).max(0.0);
                (auto, mr)
            }
            (Some(ml), None, Some(cw)) => {
                let auto = (cw - child_width - ml).max(0.0);
                (ml, auto)
            }
            _ => (ml_opt.unwrap_or(0.0), mr_opt.unwrap_or(0.0)),
        }
    } else {
        (ml_opt.unwrap_or(0.0), mr_opt.unwrap_or(0.0))
    }
}

fn collect_inline_spans_from_child(
    child_node: &LayoutNode,
    line_ctx_for_child: LineContext,
    line_span_buf: &mut Vec<LineSpan>,
) {
    if let LayoutBox::InlineBox(child_inline) = &child_node.layout_box {
        // Atomic inlines (FlowRoot: inline-block, replaced elements) carry no
        // text line spans; their line span is a synthetic full-width span created
        // for layout bookkeeping, not actual text content. Collecting it would
        // make the parent appear to have text content and suppress the strut.
        if child_node.style.display.inner() == Some(InnerDisplay::FlowRoot) {
            return;
        }
        let x_offset = line_ctx_for_child.current_x;

        for child_span in &child_inline.line_spans {
            push_or_merge_line_span(
                line_span_buf,
                LineSpan {
                    x_range: (child_span.x_range.start + x_offset)
                        ..(child_span.x_range.end + x_offset),
                    line_pos: (child_span.line_pos.0 + x_offset, child_span.line_pos.1),
                    line_index: child_span.line_index,
                },
            );
        }
    }
}

fn compute_child_layout_extent(child_node: &LayoutNode) -> (f32, f32) {
    child_node
        .layout_box
        .iter()
        .map(|box_model| (box_model.border_box.right(), box_model.border_box.bottom()))
        .fold((0.0_f32, 0.0_f32), |acc, extent| {
            (acc.0.max(extent.0), acc.1.max(extent.1))
        })
}

fn compute_inline_extent(
    child_node: &LayoutNode,
    child_is_block: bool,
    child_bottom: f32,
    cursor_y: f32,
    previous_child_margin: f32,
    max_inline_line_height: f32,
) -> f32 {
    if child_is_block {
        child_bottom + previous_child_margin
    } else if cursor_y > child_bottom {
        cursor_y
    } else if cursor_y == child_bottom {
        // HEAD behavior: a line box carries the strut only when the child
        // contributes line spans; an atomic inline carries none, so the strut
        // cannot come from its spans here.
        let has_line_spans = match &child_node.layout_box {
            LayoutBox::InlineBox(b) => !b.line_spans.is_empty(),
            _ => false,
        };
        if has_line_spans {
            cursor_y + max_inline_line_height
        } else {
            child_bottom
        }
    } else {
        // cursor_y < child_bottom: the line's top is above the child's bottom,
        // so the line box must still be at least `cursor_y + strut` tall even
        // when the only content is an atomic inline with no line spans
        // (CSS 2.1 §10.8).
        child_bottom.max(cursor_y + max_inline_line_height)
    }
}

/// Resolves the content-box size for a custom/replaced element.
///
/// Takes the resolved CSS width/height (None = auto), the element's intrinsic size,
/// and the aspect ratio constraint, and returns the final content-box size.
///
/// Handles:
/// - Box-sizing: for BorderBox, the CSS size already includes padding/border
/// - Min/max constraints (absolute lengths only; percentages are skipped without containing block)
/// - Aspect ratio: when only one axis is specified, derive the other
///
/// Note: This is a helper for engines that manage custom node layout.
/// The engine is responsible for providing the viewport dimensions and intrinsic size.
#[allow(clippy::too_many_arguments)]
pub fn resolve_custom_box_size(
    style: &Style,
    intrinsic_width: f32,
    intrinsic_height: f32,
    aspect_ratio: Option<f32>,
    containing_block_width: Option<f32>,
    containing_block_height: Option<f32>,
    viewport_width: f32,
    viewport_height: f32,
) -> (f32, f32) {
    // Resolve CSS width/height
    let resolved_width =
        style
            .size
            .width
            .resolve_with(containing_block_width, viewport_width, viewport_height);
    let resolved_height =
        style
            .size
            .height
            .resolve_with(containing_block_height, viewport_width, viewport_height);
    // Whether each axis was given an explicit CSS size (before any
    // aspect-ratio derivation). An axis left `auto` is flexible and must
    // absorb min/max clamping so the aspect ratio survives.
    let width_specified = resolved_width.is_some();
    let height_specified = resolved_height.is_some();

    // Convert to content-box based on box-sizing
    let pb_h = style
        .spacing
        .padding_left
        .resolve_with(containing_block_width, viewport_width, viewport_height)
        .unwrap_or(0.0)
        + style
            .spacing
            .padding_right
            .resolve_with(containing_block_width, viewport_width, viewport_height)
            .unwrap_or(0.0)
        + style
            .spacing
            .border_left
            .resolve_with(containing_block_width, viewport_width, viewport_height)
            .unwrap_or(0.0)
        + style
            .spacing
            .border_right
            .resolve_with(containing_block_width, viewport_width, viewport_height)
            .unwrap_or(0.0);

    let pb_v = style
        .spacing
        .padding_top
        .resolve_with(containing_block_height, viewport_width, viewport_height)
        .unwrap_or(0.0)
        + style
            .spacing
            .padding_bottom
            .resolve_with(containing_block_height, viewport_width, viewport_height)
            .unwrap_or(0.0)
        + style
            .spacing
            .border_top
            .resolve_with(containing_block_height, viewport_width, viewport_height)
            .unwrap_or(0.0)
        + style
            .spacing
            .border_bottom
            .resolve_with(containing_block_height, viewport_width, viewport_height)
            .unwrap_or(0.0);

    let content_width = resolved_width.map(|w| match style.box_sizing {
        BoxSizing::ContentBox => w,
        BoxSizing::BorderBox => (w - pb_h).max(0.0),
    });
    let content_height = resolved_height.map(|h| match style.box_sizing {
        BoxSizing::ContentBox => h,
        BoxSizing::BorderBox => (h - pb_v).max(0.0),
    });

    // Apply aspect ratio (ratio = width / height). Derives the missing axis
    // when exactly one of width / height is specified.
    let (content_width, content_height) = if let Some(ratio) = aspect_ratio {
        if ratio > 0.0 {
            match (content_width, content_height) {
                (Some(w), None) => (Some(w), Some(w / ratio)),
                (None, Some(h)) => (Some(h * ratio), Some(h)),
                _ => (content_width, content_height),
            }
        } else {
            (content_width, content_height)
        }
    } else {
        (content_width, content_height)
    };

    // Fall back to intrinsic size
    let (mut width, mut height) = (
        content_width.unwrap_or(intrinsic_width),
        content_height.unwrap_or(intrinsic_height),
    );

    // Apply min/max constraints.
    //
    // When the element has an aspect ratio and at least one axis is
    // flexible (`auto`), the constraints are solved while preserving the
    // ratio (CSS 2.1 §10.4): clamping one axis re-derives the other, so
    // `img { max-width: 100% }` keeps its proportions. When both axes are
    // explicitly sized, constraints apply independently and the user's
    // dimensions win (matching browsers).
    let preserves_ratio =
        aspect_ratio.is_some_and(|r| r > 0.0) && (!width_specified || !height_specified);

    if preserves_ratio {
        let ratio = aspect_ratio.unwrap();

        let min_width = style.size.min_width.resolve_with(
            containing_block_width,
            viewport_width,
            viewport_height,
        );

        let max_width = style.size.max_width.resolve_with(
            containing_block_width,
            viewport_width,
            viewport_height,
        );

        let min_height = style.size.min_height.resolve_with(
            containing_block_height,
            viewport_width,
            viewport_height,
        );

        let max_height = style.size.max_height.resolve_with(
            containing_block_height,
            viewport_width,
            viewport_height,
        );

        // Convert all constraints into a valid height interval while
        // preserving the aspect ratio.
        let lower_height = min_height
            .into_iter()
            .chain(min_width.map(|w| w / ratio))
            .fold(0.0, f32::max);

        let upper_height = max_height
            .into_iter()
            .chain(max_width.map(|w| w / ratio))
            .fold(f32::INFINITY, f32::min);

        // Clamp the candidate height to the constraint interval.
        height = height.clamp(lower_height, upper_height);
        width = height * ratio;
    } else {
        // Independent min/max constraints.
        if let Some(min_w) = style.size.min_width.resolve_with(
            containing_block_width,
            viewport_width,
            viewport_height,
        ) {
            width = width.max(min_w);
        }

        if let Some(max_w) = style.size.max_width.resolve_with(
            containing_block_width,
            viewport_width,
            viewport_height,
        ) {
            width = width.min(max_w);
        }

        if let Some(min_h) = style.size.min_height.resolve_with(
            containing_block_height,
            viewport_width,
            viewport_height,
        ) {
            height = height.max(min_h);
        }

        if let Some(max_h) = style.size.max_height.resolve_with(
            containing_block_height,
            viewport_width,
            viewport_height,
        ) {
            height = height.min(max_h);
        }
    }

    (width, height)
}

// ---------------------------------------------------------------------------
// Post-layout utilities
// ---------------------------------------------------------------------------

/// Enforce declared height/min-height and shift bottom-anchored
/// out-of-flow elements upward so the bottom edge stays in place.
fn enforce_fixed_layout_height(node: &mut LayoutNode) {
    let declared = match (&node.style.size.height, &node.style.size.min_height) {
        (LengthOrAuto::Length(Length::Px(height)), LengthOrAuto::Length(Length::Px(minimum))) => {
            Some(height.max(*minimum))
        }
        (LengthOrAuto::Length(Length::Px(height)), _) => Some(*height),
        (_, LengthOrAuto::Length(Length::Px(minimum))) => Some(*minimum),
        _ => None,
    };
    let Some(declared) = declared else {
        return;
    };
    let Some(model) = node.layout_box.iter().next() else {
        return;
    };
    let current = if node.style.box_sizing == BoxSizing::BorderBox {
        model.border_box.height
    } else {
        model.content_box.height
    };
    let extra = declared - current;
    if extra <= 0.0 {
        return;
    }

    grow_layout_height(&mut node.layout_box, extra);
    if node.style.position.kind.is_out_of_flow()
        && node.style.position.top == LengthOrAuto::Auto
        && node.style.position.bottom != LengthOrAuto::Auto
    {
        shift_layout_box_y(&mut node.layout_box, -extra);
    }
}

fn required_children_margin_box_width(node: &LayoutNode) -> f32 {
    node.children
        .iter()
        .filter_map(LayoutChild::node)
        .filter_map(|child| {
            child.layout_box.iter().next().map(|model| {
                model.border_box.right() + fixed_nonnegative_px(&child.style.spacing.margin_right)
            })
        })
        .fold(0.0, f32::max)
}

fn grow_auto_layout_width(node: &mut LayoutNode, required_width: f32) -> bool {
    let Some(model) = node.layout_box.iter().next() else {
        return false;
    };
    let extra = required_width - model.content_box.width;
    if extra <= 0.0 {
        return false;
    }

    match &mut node.layout_box {
        LayoutBox::BlockBox(model) => {
            model.content_box.width += extra;
            model.padding_box.width += extra;
            model.border_box.width += extra;
            model.children_box.width = model.children_box.width.max(required_width);
        }
        LayoutBox::InlineBox(inline) => {
            inline.box_model.content_box.width += extra;
            inline.box_model.padding_box.width += extra;
            inline.box_model.border_box.width += extra;
            inline.box_model.children_box.width =
                inline.box_model.children_box.width.max(required_width);
            if let Some(last) = inline.line_spans.last_mut() {
                last.x_range.end += extra;
            }
        }
        LayoutBox::None => {}
    }
    true
}

fn grow_auto_layout_height(node: &mut LayoutNode, required_height: f32) {
    let Some(model) = node.layout_box.iter().next() else {
        return;
    };
    let extra = required_height - model.content_box.height;
    if extra <= 0.0 {
        return;
    }

    match &mut node.layout_box {
        LayoutBox::BlockBox(model) => {
            model.content_box.height += extra;
            model.padding_box.height += extra;
            model.border_box.height += extra;
            model.children_box.height = model.children_box.height.max(required_height);
        }
        LayoutBox::InlineBox(inline) => {
            inline.box_model.content_box.height += extra;
            inline.box_model.padding_box.height += extra;
            inline.box_model.border_box.height += extra;
            inline.box_model.children_box.height =
                inline.box_model.children_box.height.max(required_height);
        }
        LayoutBox::None => {}
    }
}

fn grow_layout_height(layout_box: &mut LayoutBox, extra: f32) {
    match layout_box {
        LayoutBox::BlockBox(model) => {
            model.content_box.height += extra;
            model.padding_box.height += extra;
            model.border_box.height += extra;
            model.children_box.height += extra;
        }
        LayoutBox::InlineBox(inline) => {
            inline.box_model.content_box.height += extra;
            inline.box_model.padding_box.height += extra;
            inline.box_model.border_box.height += extra;
            inline.box_model.children_box.height += extra;
        }
        LayoutBox::None => {}
    }
}

fn shift_layout_box_x(layout_box: &mut LayoutBox, shift_x: f32) {
    let shift_model = |model: &mut crate::BoxModel| {
        model.border_box.x += shift_x;
        model.padding_box.x += shift_x;
        model.content_box.x += shift_x;
        model.children_box.x += shift_x;
    };
    match layout_box {
        LayoutBox::None => {}
        LayoutBox::BlockBox(model) => shift_model(model),
        LayoutBox::InlineBox(inline) => {
            shift_model(&mut inline.box_model);
            for span in &mut inline.line_spans {
                span.line_pos.0 += shift_x;
            }
        }
    }
}

fn shift_layout_box_y(layout_box: &mut LayoutBox, shift_y: f32) {
    let shift_model = |model: &mut crate::BoxModel| {
        model.border_box.y += shift_y;
        model.padding_box.y += shift_y;
        model.content_box.y += shift_y;
        model.children_box.y += shift_y;
    };
    match layout_box {
        LayoutBox::None => {}
        LayoutBox::BlockBox(model) => shift_model(model),
        LayoutBox::InlineBox(inline) => {
            shift_model(&mut inline.box_model);
            for span in &mut inline.line_spans {
                span.line_pos.1 += shift_y;
            }
        }
    }
}

fn fixed_nonnegative_px(value: &LengthOrAuto) -> f32 {
    match value {
        LengthOrAuto::Length(Length::Px(value)) => value.max(0.0),
        _ => 0.0,
    }
}
