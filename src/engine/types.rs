use super::float::FloatSpaceState;
pub(crate) use crate::{
    AlignContent, AlignItems, BoxModel, BoxSizing, Edge, FlexDirection, JustifyContent,
    JustifyItems, LayoutChild, LengthOrAuto, LineSpan, Rect, Spacing, Style,
};

#[cfg(feature = "layout-bench")]
use std::sync::atomic::{AtomicUsize, Ordering};

pub(crate) const EPSILON: f32 = 0.001;
pub(crate) const MAX_GRID_TRACKS: usize = 10_000;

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

#[derive(Debug, Clone, Copy)]
pub enum LayoutItem {
    Node(usize),
    Fragments(usize, usize),
    Custom(usize),
}

pub(crate) struct GridItemSlot {
    pub(crate) item: LayoutItem,
    pub(crate) column: usize,
    pub(crate) row: usize,
    pub(crate) column_span: usize,
    pub(crate) row_span: usize,
    pub(crate) intrinsic_min_width: f32,
    pub(crate) intrinsic_width: f32,
    pub(crate) intrinsic_height: f32,
    /// パス1（intrinsic 測定）で求めた content-box の min/max 幅（マージン抜き）。
    /// パス2（配置）で `intrinsic_widths_for_node` の再計算を避けるために再利用する。
    pub(crate) intrinsic_min_content_width: f32,
    pub(crate) intrinsic_max_content_width: f32,
}

#[derive(Clone, Copy)]
pub(crate) struct FlexItemState {
    pub(crate) frozen_grow: bool,
    pub(crate) frozen_shrink: bool,

    // content-box main size (base or current)
    pub(crate) main_size: f32,

    pub(crate) main_padding: (f32, f32),
    pub(crate) main_border: (f32, f32),
    pub(crate) main_margin: (f32, f32),

    /// Whether the main-axis margins resolve to `auto`, so the positioning
    /// pass can count them without inspecting the style again.
    pub(crate) main_margin_start_auto: bool,
    pub(crate) main_margin_end_auto: bool,
    /// Resolved cross-axis margins (start, end) and whether they are `auto`.
    pub(crate) cross_margin: (f32, f32),
    pub(crate) cross_margin_start_auto: bool,
    pub(crate) cross_margin_end_auto: bool,

    pub(crate) main_min: Option<f32>,
    pub(crate) main_max: Option<f32>,

    pub(crate) grow: f32,
    pub(crate) shrink: f32,
}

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

pub(crate) struct FlowCursor {
    pub(crate) x: f32,
    pub(crate) y: f32,
    pub(crate) current_x: f32,
    pub(crate) line_index: usize,
}

impl FlowCursor {
    pub(crate) fn pos(&self) -> (f32, f32) {
        (self.x, self.y)
    }

    pub(crate) fn line_ctx(&self) -> LineContext {
        LineContext {
            end_pos: self.pos(),
            current_x: self.current_x,
            margin_start: 0.0,
            margin_end: 0.0,
        }
    }

    pub(crate) fn update_from(&mut self, ctx: &LineContext) {
        self.x = ctx.end_pos.0;
        self.y = ctx.end_pos.1;
        self.current_x = ctx.current_x;
    }

    pub(crate) fn set_pos(&mut self, x: f32, y: f32) {
        self.x = x;
        self.y = y;
    }

    pub(crate) fn shift_y(&mut self, dy: f32) {
        self.y += dy;
    }
}

pub(crate) struct FlowAccum {
    pub(crate) prev_child_margin: f32,
    pub(crate) first_child_margin: f32,
    pub(crate) pending_advance: f32,
    /// True while no inline content has been placed on the current line.
    pub(crate) line_empty: bool,
    pub(crate) children_width: f32,
    pub(crate) children_height: f32,
    pub(crate) max_inline_line_height: f32,
    pub(crate) first_block_child_processed: bool,
    pub(crate) line_span_buf: Vec<LineSpan>,
}

pub(crate) struct FlowState {
    pub(crate) cursor: FlowCursor,
    pub(crate) accum: FlowAccum,
    pub(crate) padding: Edge,
    pub(crate) border: Edge,
    pub(crate) start_x: f32,
    pub(crate) end_y: f32,
    pub(crate) parent_current_x: f32,
    pub(crate) content_width_opt: Option<f32>,
    /// While an auto-width inline formatting context shrink-fits its content,
    /// the available width handed to children is progressively tightened to the
    /// computed content width (instead of the parent's raw available).
    pub(crate) tightened_available: Option<f32>,
    pub(crate) intrinsic_pass: bool,
    /// Whether sibling and parent-child margins should collapse.
    ///
    /// - `true`:  `InnerDisplay::Flow` — vertical margins collapse (CSS normal flow)
    /// - `false`: `InnerDisplay::FlowRoot` — margins are additive (new BFC)
    ///
    /// See: <https://www.w3.org/TR/CSS2/box.html#collapsing-margins>
    pub(crate) collapse_margins: bool,
}

impl FlowState {
    /// Starts a new line of inline content.
    ///
    /// A block child leaves its bottom margin in `prev_child_margin` so it can
    /// collapse with a following block. When inline content follows instead,
    /// that margin belongs above the line box: move the line cursor down by it
    /// once, so every inline box on the line shares the same origin.
    pub(crate) fn begin_inline_line(&mut self) {
        if self.accum.line_empty && self.accum.prev_child_margin > 0.0 {
            self.cursor.shift_y(self.accum.prev_child_margin);
            self.accum.prev_child_margin = 0.0;
        }
    }
}

pub(crate) struct FlexPlacementCtx {
    pub(crate) content_box: Rect,
    pub(crate) line_cross_offset: f32,
    pub(crate) cursor_main: f32,
    pub(crate) auto_unit: f32,
    pub(crate) gap_between: f32,
    pub(crate) gap: f32,
    pub(crate) reversed: bool,
}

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
    pub(crate) fn containing_block_main(&self, axis: Axis) -> Option<f32> {
        match axis {
            Axis::Horizontal => self.containing_block_width,
            Axis::Vertical => self.containing_block_height,
        }
    }

    /// Returns the containing-block size along the cross axis.
    pub(crate) fn containing_block_cross(&self, axis: Axis) -> Option<f32> {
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

#[derive(Debug, Clone, Copy)]
pub enum Axis {
    Horizontal,
    Vertical,
}

impl Axis {
    #[inline]
    pub(crate) fn from_flex_direction(value: &FlexDirection) -> Axis {
        match value {
            FlexDirection::Row | FlexDirection::RowReverse => Axis::Horizontal,
            FlexDirection::Column | FlexDirection::ColumnReverse => Axis::Vertical,
        }
    }

    #[inline]
    pub(crate) fn is_reversed(value: &FlexDirection) -> bool {
        matches!(
            value,
            FlexDirection::RowReverse | FlexDirection::ColumnReverse
        )
    }

    #[inline]
    pub(crate) fn edge_main(&self, edge: &Edge) -> (f32, f32) {
        match self {
            Self::Horizontal => (edge.left, edge.right),
            Self::Vertical => (edge.top, edge.bottom),
        }
    }

    #[inline]
    pub(crate) fn rect_main(&self, rect: &Rect) -> f32 {
        match self {
            Axis::Horizontal => rect.width,
            Axis::Vertical => rect.height,
        }
    }

    #[inline]
    pub(crate) fn rect_cross(&self, rect: &Rect) -> f32 {
        match self {
            Axis::Horizontal => rect.height,
            Axis::Vertical => rect.width,
        }
    }

    #[inline]
    pub(crate) fn tuple_main(&self, (width, height): (f32, f32)) -> f32 {
        match self {
            Axis::Horizontal => width,
            Axis::Vertical => height,
        }
    }

    #[inline]
    pub(crate) fn tuple_cross(&self, (width, height): (f32, f32)) -> f32 {
        match self {
            Axis::Horizontal => height,
            Axis::Vertical => width,
        }
    }

    #[inline]
    pub(crate) fn size_main<'a>(&self, size: &'a crate::SizeStyle) -> &'a LengthOrAuto {
        match self {
            Axis::Horizontal => &size.width,
            Axis::Vertical => &size.height,
        }
    }

    #[inline]
    pub(crate) fn size_cross<'a>(&self, size: &'a crate::SizeStyle) -> &'a LengthOrAuto {
        match self {
            Axis::Horizontal => &size.height,
            Axis::Vertical => &size.width,
        }
    }

    #[inline]
    pub(crate) fn min_main<'a>(&self, size: &'a crate::SizeStyle) -> &'a LengthOrAuto {
        match self {
            Axis::Horizontal => &size.min_width,
            Axis::Vertical => &size.min_height,
        }
    }

    #[inline]
    pub(crate) fn max_main<'a>(&self, size: &'a crate::SizeStyle) -> &'a LengthOrAuto {
        match self {
            Axis::Horizontal => &size.max_width,
            Axis::Vertical => &size.max_height,
        }
    }

    #[inline]
    pub(crate) fn margin_cross_start<'a>(&self, s: &'a Spacing) -> &'a LengthOrAuto {
        match self {
            Axis::Horizontal => &s.margin_top,
            Axis::Vertical => &s.margin_left,
        }
    }

    #[inline]
    pub(crate) fn margin_cross_end<'a>(&self, s: &'a Spacing) -> &'a LengthOrAuto {
        match self {
            Axis::Horizontal => &s.margin_bottom,
            Axis::Vertical => &s.margin_right,
        }
    }

    #[inline]
    pub(crate) fn gap<'a>(&self, style: &'a Style) -> &'a LengthOrAuto {
        match self {
            Axis::Horizontal => &style.column_gap,
            Axis::Vertical => &style.row_gap,
        }
    }

    #[inline]
    pub(crate) fn cross_gap<'a>(&self, style: &'a Style) -> &'a LengthOrAuto {
        match self {
            Axis::Horizontal => &style.row_gap,
            Axis::Vertical => &style.column_gap,
        }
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

#[derive(Clone, Copy, Default)]
pub(crate) struct IntrinsicWidths {
    pub(crate) min: f32,
    pub(crate) max: f32,
}
