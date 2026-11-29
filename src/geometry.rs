//! Geometry-related types and implementations.

#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub struct Rect {
    pub x: f32,
    pub y: f32,
    pub width: f32,
    pub height: f32,
}

#[derive(Debug, Clone, Copy, Default)]
pub(crate) struct Edge {
    pub left: f32,
    pub top: f32,
    pub right: f32,
    pub bottom: f32,
}

#[derive(Debug, Clone, Copy, Default)]
pub struct EdgeOption {
    pub left: Option<f32>,
    pub top: Option<f32>,
    pub right: Option<f32>,
    pub bottom: Option<f32>,
}

impl EdgeOption {
    pub(crate) fn unwrap_or_default(self) -> Edge {
        Edge {
            left: self.left.unwrap_or_default(),
            top: self.top.unwrap_or_default(),
            right: self.right.unwrap_or_default(),
            bottom: self.bottom.unwrap_or_default(),
        }
    }
}

impl std::hash::Hash for Edge {
    fn hash<H: std::hash::Hasher>(&self, state: &mut H) {
        self.left.to_bits().hash(state);
        self.top.to_bits().hash(state);
        self.right.to_bits().hash(state);
        self.bottom.to_bits().hash(state);
    }
}

impl std::hash::Hash for EdgeOption {
    fn hash<H: std::hash::Hasher>(&self, state: &mut H) {
        self.left.map(|v| v.to_bits()).hash(state);
        self.top.map(|v| v.to_bits()).hash(state);
        self.right.map(|v| v.to_bits()).hash(state);
        self.bottom.map(|v| v.to_bits()).hash(state);
    }
}

/// Represents the layout box model of an element.
///
/// Each field is expressed in absolute coordinates relative to the
/// `border_box` origin.
#[derive(Debug, Clone, Default)]
pub struct BoxModel {
    /// x, y cordination for position: sticky.
    pub sticky_edges: Option<EdgeOption>,
    /// The outermost box including border.
    pub border_box: Rect,
    /// The box inside the border, including padding.
    pub padding_box: Rect,
    /// The innermost box where actual content is placed.
    pub content_box: Rect,
    /// The area covering all child content.
    pub children_box: Rect,
}

/// An inline box that may be split across multiple lines.
///
/// A single logical box is represented together with its per-line [`LineSpan`].
///
/// The first span's `line_pos` should match the position of the
/// `BoxModel`'s `border_box` (its `x` and `y` coordinates).
#[derive(Debug, Clone)]
pub struct InlineBox {
    /// The original (unsplit) box model.
    pub box_model: BoxModel,
    /// Span information of this box on each line.
    pub line_spans: Vec<LineSpan>,
}

impl InlineBox {
    /// Translates only the box model.
    ///
    /// Used in flow layout where the line spans are already positioned
    /// during layout via the propagated `LineContext`.
    pub(crate) fn shift(&mut self, dx: f32, dy: f32) {
        self.box_model.shift(dx, dy);
    }

    /// Translates the box model together with every line span.
    ///
    /// Used when a container moves an inline box atomically after it was
    /// laid out with an empty `LineContext` (e.g. grid/flex item placement).
    pub(crate) fn shift_with_spans(&mut self, dx: f32, dy: f32) {
        self.box_model.shift(dx, dy);
        for span in &mut self.line_spans {
            span.line_pos.0 += dx;
            span.line_pos.1 += dy;
        }
    }
}

/// A span of an inline box on a single line.
#[derive(Debug, Clone)]
pub struct LineSpan {
    /// X-axis range inside the flat inline box.
    /// This range is unaffected by line positioning.
    pub x_range: std::ops::Range<f32>,
    /// Line position.
    pub line_pos: (f32, f32),
    /// 0-based line index.
    pub line_index: usize,
}

impl LineSpan {
    pub fn width(&self) -> f32 {
        self.x_range.end - self.x_range.start
    }
}

/// Types of BoxModel.
///
/// All coordinates are relative to the parent.
#[derive(Debug, Clone, Default)]
pub enum LayoutBox {
    #[default]
    None,
    BlockBox(BoxModel),
    InlineBox(InlineBox),
}

#[derive(Debug, Clone, Copy)]
struct InlineBoxEdges {
    left_border: f32,
    right_border: f32,
    top_border: f32,
    bottom_border: f32,
    left_padding: f32,
    right_padding: f32,
    top_padding: f32,
    bottom_padding: f32,
}

impl InlineBoxEdges {
    fn new(base: &BoxModel) -> Self {
        Self {
            left_border: base.padding_box.x - base.border_box.x,
            right_border: base.border_box.right() - base.padding_box.right(),
            top_border: base.padding_box.y - base.border_box.y,
            bottom_border: base.border_box.bottom() - base.padding_box.bottom(),
            left_padding: base.content_box.x - base.padding_box.x,
            right_padding: base.padding_box.right() - base.content_box.right(),
            top_padding: base.content_box.y - base.padding_box.y,
            bottom_padding: base.padding_box.bottom() - base.content_box.bottom(),
        }
    }
}

/// Iterator over the [`BoxModel`]s represented by a borrowed [`LayoutBox`].
///
/// Inline boxes are converted one line at a time, avoiding the intermediate
/// allocation that a collected `Vec<BoxModel>` would require.
#[derive(Debug)]
pub struct LayoutBoxIter<'a> {
    inner: LayoutBoxIterInner<'a>,
}

#[derive(Debug)]
enum LayoutBoxIterInner<'a> {
    Empty,
    Block(Option<&'a BoxModel>),
    Inline {
        base: &'a BoxModel,
        spans: std::slice::Iter<'a, LineSpan>,
        len: usize,
        edges: InlineBoxEdges,
    },
}

/// Iterator over the [`BoxModel`]s represented by an owned [`LayoutBox`].
///
/// This consumes inline line spans directly and yields each computed box lazily.
#[derive(Debug)]
pub struct LayoutBoxIntoIter {
    inner: LayoutBoxIntoIterInner,
}

#[derive(Debug)]
enum LayoutBoxIntoIterInner {
    Empty,
    Block(Option<BoxModel>),
    Inline {
        base: BoxModel,
        spans: std::vec::IntoIter<LineSpan>,
        len: usize,
        edges: InlineBoxEdges,
    },
}

impl Rect {
    pub fn right(&self) -> f32 {
        self.x + self.width
    }

    pub fn bottom(&self) -> f32 {
        self.y + self.height
    }

    pub fn size(&self) -> (f32, f32) {
        (self.width, self.height)
    }

    fn shift(&mut self, dx: f32, dy: f32) {
        self.x += dx;
        self.y += dy;
    }
}

/// Builds a borderless, paddingless box model where every box equals `rect`.
impl From<Rect> for BoxModel {
    fn from(rect: Rect) -> Self {
        Self {
            sticky_edges: None,
            border_box: rect,
            padding_box: rect,
            content_box: rect,
            children_box: rect,
        }
    }
}

impl BoxModel {
    /// Translates the entire box by the given offset.
    pub(crate) fn shift(&mut self, dx: f32, dy: f32) {
        self.border_box.shift(dx, dy);
        self.padding_box.shift(dx, dy);
        self.content_box.shift(dx, dy);
        self.children_box.shift(dx, dy);
    }

    /// Returns the width based on border-box dimensions.
    pub fn width(&self) -> f32 {
        self.border_box.width
    }

    /// Returns the height based on border-box dimensions.
    pub fn height(&self) -> f32 {
        self.border_box.height
    }
}

impl LayoutBox {
    pub(crate) fn shift(&mut self, dx: f32, dy: f32) {
        match self {
            LayoutBox::None => {}
            LayoutBox::BlockBox(b) => b.shift(dx, dy),
            LayoutBox::InlineBox(inline) => inline.shift(dx, dy),
        }
    }

    pub(crate) fn shift_with_spans(&mut self, dx: f32, dy: f32) {
        match self {
            LayoutBox::None => {}
            LayoutBox::BlockBox(b) => b.shift(dx, dy),
            LayoutBox::InlineBox(inline) => inline.shift_with_spans(dx, dy),
        }
    }

    pub(crate) fn set_sticky_edges(&mut self, edge: EdgeOption) {
        match self {
            LayoutBox::None => {}
            LayoutBox::BlockBox(b) => b.sticky_edges = Some(edge),
            LayoutBox::InlineBox(inline) => inline.box_model.sticky_edges = Some(edge),
        }
    }

    /// Returns the maximum width among all boxes via [`LineSpan::width`] or[`BoxModel::width`].
    /// For [`LayoutBox::InlineBox`], width is calculated via [`LineSpan::width`]
    pub fn width_box(&self) -> f32 {
        match self {
            LayoutBox::None => 0.0,
            LayoutBox::BlockBox(b) => b.width(),
            LayoutBox::InlineBox(l) => l
                .line_spans
                .iter()
                .map(|s| s.width())
                .filter(|v| !v.is_nan())
                .max_by(f32::total_cmp)
                .unwrap_or_else(|| l.box_model.width()),
        }
    }

    /// Returns the width of a raw box.
    /// See [`BoxModel::width`].
    pub fn width(&self) -> f32 {
        match self {
            LayoutBox::None => 0.0,
            LayoutBox::BlockBox(b) => b.width(),
            LayoutBox::InlineBox(l) => l.box_model.width(),
        }
    }

    /// Returns the height covered by the represented box or split boxes.
    /// For [`LayoutBox::InlineBox`], height is calculated from the laid-out
    /// line positions so wrapped inline boxes include their border-box extent.
    pub fn height_box(&self) -> f32 {
        match self {
            LayoutBox::None => 0.0,
            LayoutBox::BlockBox(b) => b.height(),
            LayoutBox::InlineBox(l) => inline_box_height(l),
        }
    }

    /// Returns the height of a raw box.
    /// See [`BoxModel::height`].
    pub fn height(&self) -> f32 {
        match self {
            LayoutBox::None => 0.0,
            LayoutBox::BlockBox(b) => b.height(),
            LayoutBox::InlineBox(l) => l.box_model.height(),
        }
    }

    pub fn is_empty(&self) -> bool {
        match self {
            LayoutBox::None => true,
            LayoutBox::BlockBox(_) | LayoutBox::InlineBox(_) => false,
        }
    }

    pub fn len(&self) -> usize {
        match self {
            LayoutBox::None => 0,
            LayoutBox::BlockBox(_) => 1,
            LayoutBox::InlineBox(v) => {
                if v.line_spans.is_empty() {
                    1
                } else {
                    v.line_spans.len()
                }
            }
        }
    }

    /// Returns an iterator over references to the contained [`BoxModel`]s.
    ///
    /// The iteration order is:
    /// - empty for [`LayoutBox::None`]
    /// - a single element for [`LayoutBox::BlockBox`]
    /// - the order of elements in the inner vector for [`LayoutBox::InlineBox`]
    ///
    /// This method provides a convenient way to iterate over all boxes
    /// regardless of the internal representation.
    pub fn iter(&self) -> LayoutBoxIter<'_> {
        self.into_iter()
    }
}

fn inline_box_height(inline: &InlineBox) -> f32 {
    if let (Some(first), Some(last)) = (inline.line_spans.first(), inline.line_spans.last()) {
        last.line_pos.1 - first.line_pos.1 + inline.box_model.height()
    } else {
        // Fall back to box_model height when there are no line spans.
        inline.box_model.height()
    }
}

// =============================================
//   Implementing IntoIterator for LayoutBox
// =============================================

fn line_box(base: &BoxModel, span: &LineSpan, len: usize, edges: InlineBoxEdges) -> BoxModel {
    let mut b = base.clone();

    let new_content_width = span.width();
    let keep_left = span.line_index == 0;
    let keep_right = span.line_index == len - 1;

    let left_padding = if keep_left { edges.left_padding } else { 0.0 };
    let right_padding = if keep_right { edges.right_padding } else { 0.0 };
    let left_border = if keep_left { edges.left_border } else { 0.0 };
    let right_border = if keep_right { edges.right_border } else { 0.0 };

    b.border_box.x = span.line_pos.0;
    b.border_box.y = span.line_pos.1;
    b.content_box.width = new_content_width;
    b.content_box.x = b.border_box.x + left_border + left_padding;
    b.content_box.y = b.border_box.y + edges.top_border + edges.top_padding;

    b.padding_box.x = b.border_box.x + left_border;
    b.padding_box.y = b.border_box.y + edges.top_border;
    b.padding_box.width = new_content_width + left_padding + right_padding;
    b.padding_box.height = b.content_box.height + edges.top_padding + edges.bottom_padding;
    b.border_box.width = b.padding_box.width + left_border + right_border;
    b.border_box.height = b.padding_box.height + edges.top_border + edges.bottom_border;
    b.children_box = b.content_box;

    b
}

impl<'a> IntoIterator for &'a LayoutBox {
    type Item = BoxModel;
    type IntoIter = LayoutBoxIter<'a>;

    fn into_iter(self) -> Self::IntoIter {
        LayoutBoxIter {
            inner: match self {
                LayoutBox::None => LayoutBoxIterInner::Empty,
                LayoutBox::BlockBox(b) => LayoutBoxIterInner::Block(Some(b)),
                LayoutBox::InlineBox(inline) => {
                    if inline.line_spans.is_empty() {
                        // No line spans: yield base box model once.
                        LayoutBoxIterInner::Block(Some(&inline.box_model))
                    } else {
                        LayoutBoxIterInner::Inline {
                            base: &inline.box_model,
                            spans: inline.line_spans.iter(),
                            len: inline.line_spans.len(),
                            edges: InlineBoxEdges::new(&inline.box_model),
                        }
                    }
                }
            },
        }
    }
}

impl Iterator for LayoutBoxIter<'_> {
    type Item = BoxModel;

    fn next(&mut self) -> Option<Self::Item> {
        match &mut self.inner {
            LayoutBoxIterInner::Empty => None,
            LayoutBoxIterInner::Block(b) => b.take().cloned(),
            LayoutBoxIterInner::Inline {
                base,
                spans,
                len,
                edges,
            } => spans.next().map(|span| line_box(base, span, *len, *edges)),
        }
    }

    fn size_hint(&self) -> (usize, Option<usize>) {
        let len = self.len();
        (len, Some(len))
    }
}

impl DoubleEndedIterator for LayoutBoxIter<'_> {
    fn next_back(&mut self) -> Option<Self::Item> {
        match &mut self.inner {
            LayoutBoxIterInner::Empty => None,
            LayoutBoxIterInner::Block(b) => b.take().cloned(),
            LayoutBoxIterInner::Inline {
                base,
                spans,
                len,
                edges,
            } => spans
                .next_back()
                .map(|span| line_box(base, span, *len, *edges)),
        }
    }
}

impl ExactSizeIterator for LayoutBoxIter<'_> {
    fn len(&self) -> usize {
        match &self.inner {
            LayoutBoxIterInner::Empty => 0,
            LayoutBoxIterInner::Block(b) => usize::from(b.is_some()),
            LayoutBoxIterInner::Inline { spans, .. } => spans.len(),
        }
    }
}

impl std::iter::FusedIterator for LayoutBoxIter<'_> {}

impl IntoIterator for LayoutBox {
    type Item = BoxModel;
    type IntoIter = LayoutBoxIntoIter;

    fn into_iter(self) -> Self::IntoIter {
        LayoutBoxIntoIter {
            inner: match self {
                LayoutBox::None => LayoutBoxIntoIterInner::Empty,
                LayoutBox::BlockBox(b) => LayoutBoxIntoIterInner::Block(Some(b)),
                LayoutBox::InlineBox(inline) => {
                    if inline.line_spans.is_empty() {
                        // No line spans: yield base box model once.
                        LayoutBoxIntoIterInner::Block(Some(inline.box_model))
                    } else {
                        let edges = InlineBoxEdges::new(&inline.box_model);
                        LayoutBoxIntoIterInner::Inline {
                            base: inline.box_model,
                            len: inline.line_spans.len(),
                            spans: inline.line_spans.into_iter(),
                            edges,
                        }
                    }
                }
            },
        }
    }
}

impl Iterator for LayoutBoxIntoIter {
    type Item = BoxModel;

    fn next(&mut self) -> Option<Self::Item> {
        match &mut self.inner {
            LayoutBoxIntoIterInner::Empty => None,
            LayoutBoxIntoIterInner::Block(b) => b.take(),
            LayoutBoxIntoIterInner::Inline {
                base,
                spans,
                len,
                edges,
            } => spans.next().map(|span| line_box(base, &span, *len, *edges)),
        }
    }

    fn size_hint(&self) -> (usize, Option<usize>) {
        let len = self.len();
        (len, Some(len))
    }
}

impl DoubleEndedIterator for LayoutBoxIntoIter {
    fn next_back(&mut self) -> Option<Self::Item> {
        match &mut self.inner {
            LayoutBoxIntoIterInner::Empty => None,
            LayoutBoxIntoIterInner::Block(b) => b.take(),
            LayoutBoxIntoIterInner::Inline {
                base,
                spans,
                len,
                edges,
            } => spans
                .next_back()
                .map(|span| line_box(base, &span, *len, *edges)),
        }
    }
}

impl ExactSizeIterator for LayoutBoxIntoIter {
    fn len(&self) -> usize {
        match &self.inner {
            LayoutBoxIntoIterInner::Empty => 0,
            LayoutBoxIntoIterInner::Block(b) => usize::from(b.is_some()),
            LayoutBoxIntoIterInner::Inline { spans, .. } => spans.len(),
        }
    }
}

impl std::iter::FusedIterator for LayoutBoxIntoIter {}
