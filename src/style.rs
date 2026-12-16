/// Represents the outer display type of a box.
///
/// This corresponds to how the element participates in the parent formatting context.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Hash)]
pub enum OuterDisplay {
    #[default]
    Block,
    Inline,
}

/// Represents the inner display type of a box.
///
/// This defines how children are laid out inside the element.
/// In CSS terms, this is the "inner display type".
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Hash)]
pub enum InnerDisplay {
    #[default]
    Flow,
    FlowRoot,
    Flex,
    Grid,
}

// for future implementation:
// https://drafts.csswg.org/css-display/#the-display-properties

/// Full representation of the CSS `display` property.
///
/// This follows the modern CSS Display specification:
/// <https://www.w3.org/TR/css-display-3/>
///
/// # Variants
///
/// - `OutsideInner { outer, inner }` — the two-keyword form:
///   outer + inner display types.
/// - `None` — the element generates no box (`display: none`).
/// - `Contents` — the element generates no box but its children
///   are treated as direct children of the element's parent
///   (`display: contents`).
///
/// # Examples
///
/// ```rust
/// # use ui_layout::*;
/// // Single-keyword values parse into OutsideInner:
/// let d = Display::parse("block").unwrap();
/// assert!(matches!(d, Display::OutsideInner { outer: OuterDisplay::Block, inner: InnerDisplay::Flow }));
///
/// let d = Display::parse("none").unwrap();
/// assert!(matches!(d, Display::None));
///
/// let d = Display::parse("contents").unwrap();
/// assert!(matches!(d, Display::Contents));
/// ```
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Display {
    /// Two-keyword form: outer + inner display types.
    OutsideInner {
        outer: OuterDisplay,
        inner: InnerDisplay,
    },
    /// `display: none` — the element generates no box.
    None,
    /// `display: contents` — the element generates no box;
    /// children participate in the parent formatting context.
    Contents,
}

impl Default for Display {
    fn default() -> Self {
        Self::OutsideInner {
            outer: OuterDisplay::Block,
            inner: InnerDisplay::Flow,
        }
    }
}

impl Display {
    /// Parses a single-keyword CSS `display` value.
    ///
    /// This handles legacy single-keyword forms like:
    /// - `block`
    /// - `inline`
    /// - `flex`
    /// - `inline-flex`
    /// - `flow-root`
    /// - `inline-block`
    /// - `none`
    ///
    /// Returns `None` if the keyword is not recognized.
    ///
    /// Note:
    /// This function does NOT support multi-keyword syntax like
    /// `display: inline flex`. Use `from_css` for that.
    pub fn from_css_name(name: &str) -> Option<Self> {
        match name {
            "block" => Some(Self::OutsideInner {
                outer: OuterDisplay::Block,
                inner: InnerDisplay::Flow,
            }),
            "inline" => Some(Self::OutsideInner {
                outer: OuterDisplay::Inline,
                inner: InnerDisplay::Flow,
            }),
            "none" => Some(Self::None),
            "contents" => Some(Self::Contents),
            "flex" => Some(Self::OutsideInner {
                outer: OuterDisplay::Block,
                inner: InnerDisplay::Flex,
            }),
            "inline-flex" => Some(Self::OutsideInner {
                outer: OuterDisplay::Inline,
                inner: InnerDisplay::Flex,
            }),
            "grid" => Some(Self::OutsideInner {
                outer: OuterDisplay::Block,
                inner: InnerDisplay::Grid,
            }),
            "inline-grid" => Some(Self::OutsideInner {
                outer: OuterDisplay::Inline,
                inner: InnerDisplay::Grid,
            }),
            "flow-root" => Some(Self::OutsideInner {
                outer: OuterDisplay::Block,
                inner: InnerDisplay::FlowRoot,
            }),
            "inline-block" => Some(Self::OutsideInner {
                outer: OuterDisplay::Inline,
                inner: InnerDisplay::FlowRoot,
            }),
            _ => None,
        }
    }

    /// Parses a CSS `display` value that may contain multiple tokens.
    ///
    /// This supports the modern syntax like:
    /// - `display: block flow`
    /// - `display: inline flex`
    /// - `display: block flow-root`
    /// - `display: inline flow-root`
    ///
    /// Returns a tuple:
    /// `(outer, inner)`
    ///
    /// Each component is optional because:
    /// - CSS allows partial specification
    /// - Missing parts are resolved later via defaults or cascading rules
    ///
    /// Example:
    /// ```
    /// # use ui_layout::{Display, OuterDisplay, InnerDisplay};
    ///
    /// let (outer, inner) = Display::from_css("inline flex");
    /// assert_eq!(outer, Some(OuterDisplay::Inline));
    /// assert_eq!(inner, Some(InnerDisplay::Flex));
    ///
    /// let (outer, inner) = Display::from_css("block flow-root");
    /// assert_eq!(outer, Some(OuterDisplay::Block));
    /// assert_eq!(inner, Some(InnerDisplay::FlowRoot));
    ///
    /// let (outer, inner) = Display::from_css("inline flow-root");
    /// assert_eq!(outer, Some(OuterDisplay::Inline));
    /// assert_eq!(inner, Some(InnerDisplay::FlowRoot));
    /// ```
    ///
    /// Unknown tokens are ignored.
    ///
    /// Note:
    /// This function does not resolve final computed values.
    /// It only performs syntactic parsing.
    pub fn from_css(input: &str) -> (Option<OuterDisplay>, Option<InnerDisplay>) {
        let mut outer = None;
        let mut inner = None;

        for token in input.split_whitespace() {
            match token {
                "block" => outer = Some(OuterDisplay::Block),
                "inline" => outer = Some(OuterDisplay::Inline),
                // "none" is handled by from_css_name before this fallback.
                "flow" => inner = Some(InnerDisplay::Flow),
                "flow-root" => inner = Some(InnerDisplay::FlowRoot),
                "flex" => inner = Some(InnerDisplay::Flex),
                "grid" => inner = Some(InnerDisplay::Grid),

                _ => {}
            }
        }

        (outer, inner)
    }

    /// Unified parser for CSS `display`.
    ///
    /// Internally:
    /// 1. Try single-keyword parsing (`from_css_name`)
    /// 2. Fallback to multi-token parsing (`from_css`)
    /// 3. Resolve defaults
    ///
    /// Returns `None` if nothing could be parsed.
    ///
    ///
    /// # Examples
    ///
    /// Basic single-keyword values:
    ///
    /// ```
    /// # use ui_layout::*;
    /// let d = Display::parse("block").unwrap();
    /// assert_eq!(d.outer(), Some(OuterDisplay::Block));
    /// assert_eq!(d.inner(), Some(InnerDisplay::Flow));
    ///
    /// let d = Display::parse("inline").unwrap();
    /// assert_eq!(d.outer(), Some(OuterDisplay::Inline));
    /// assert_eq!(d.inner(), Some(InnerDisplay::Flow));
    /// ```
    ///
    /// Flex values:
    ///
    /// ```
    /// # use ui_layout::*;
    /// let d = Display::parse("flex").unwrap();
    /// assert_eq!(d.outer(), Some(OuterDisplay::Block));
    /// assert_eq!(d.inner(), Some(InnerDisplay::Flex));
    ///
    /// let d = Display::parse("inline-flex").unwrap();
    /// assert_eq!(d.outer(), Some(OuterDisplay::Inline));
    /// assert_eq!(d.inner(), Some(InnerDisplay::Flex));
    /// ```
    ///
    /// Flow-root values:
    ///
    /// ```
    /// # use ui_layout::*;
    /// let d = Display::parse("flow-root").unwrap();
    /// assert_eq!(d.outer(), Some(OuterDisplay::Block));
    /// assert_eq!(d.inner(), Some(InnerDisplay::FlowRoot));
    ///
    /// let d = Display::parse("inline-block").unwrap();
    /// assert_eq!(d.outer(), Some(OuterDisplay::Inline));
    /// assert_eq!(d.inner(), Some(InnerDisplay::FlowRoot));
    /// ```
    ///
    /// Multi-keyword syntax:
    ///
    /// ```
    /// # use ui_layout::*;
    /// let d = Display::parse("inline flex").unwrap();
    /// assert_eq!(d.outer(), Some(OuterDisplay::Inline));
    /// assert_eq!(d.inner(), Some(InnerDisplay::Flex));
    ///
    /// let d = Display::parse("block flow").unwrap();
    /// assert_eq!(d.outer(), Some(OuterDisplay::Block));
    /// assert_eq!(d.inner(), Some(InnerDisplay::Flow));
    ///
    /// let d = Display::parse("block flow-root").unwrap();
    /// assert_eq!(d.outer(), Some(OuterDisplay::Block));
    /// assert_eq!(d.inner(), Some(InnerDisplay::FlowRoot));
    ///
    /// let d = Display::parse("inline flow-root").unwrap();
    /// assert_eq!(d.outer(), Some(OuterDisplay::Inline));
    /// assert_eq!(d.inner(), Some(InnerDisplay::FlowRoot));
    /// ```
    ///
    /// Missing parts are filled with defaults:
    ///
    /// ```
    /// # use ui_layout::*;
    /// let d = Display::parse("flex").unwrap();
    /// // outer defaults to Block
    /// assert_eq!(d.outer(), Some(OuterDisplay::Block));
    ///
    /// let d = Display::parse("inline").unwrap();
    /// // inner defaults to Flow
    /// assert_eq!(d.inner(), Some(InnerDisplay::Flow));
    /// ```
    ///
    /// Special case: `none`
    ///
    /// ```
    /// # use ui_layout::*;
    /// let d = Display::parse("none").unwrap();
    /// assert!(matches!(d, Display::None));
    /// ```
    ///
    /// Special case: `contents`
    ///
    /// ```
    /// # use ui_layout::*;
    /// let d = Display::parse("contents").unwrap();
    /// assert!(matches!(d, Display::Contents));
    /// ```
    ///
    /// Invalid input:
    ///
    /// ```
    /// # use ui_layout::*;
    /// assert!(Display::parse("unknown").is_none());
    /// assert!(Display::parse("").is_none());
    /// ```
    pub fn parse(input: &str) -> Option<Self> {
        // Fast path: single keyword (also handles inline-flex etc.)
        if let Some(display) = Self::from_css_name(input.trim()) {
            return Some(display);
        }

        // Fallback: multi-token parsing
        let (outer, inner) = Self::from_css(input);

        // Nothing recognized
        if outer.is_none() && inner.is_none() {
            return None;
        }

        // Resolve defaults
        let outer = outer.unwrap_or(OuterDisplay::Block);
        let inner = inner.unwrap_or(InnerDisplay::Flow);

        Some(Self::OutsideInner { outer, inner })
    }

    /// Returns the outer display type, or `None` for `display: none` /
    /// `display: contents` (which generate no box).
    pub fn outer(&self) -> Option<OuterDisplay> {
        match self {
            Display::OutsideInner { outer, .. } => Some(*outer),
            Display::None | Display::Contents => None,
        }
    }

    /// Returns the inner display type for a box, or `None` for
    /// `display: none` / `display: contents` (which generate no box).
    pub fn inner(&self) -> Option<InnerDisplay> {
        match self {
            Display::OutsideInner { inner, .. } => Some(*inner),
            Display::None | Display::Contents => None,
        }
    }
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Hash)]
pub enum FlexDirection {
    #[default]
    Row,
    Column,
    RowReverse,
    ColumnReverse,
}

/// Controls whether flex items are forced onto one line or may wrap.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Hash)]
pub enum FlexWrap {
    #[default]
    NoWrap,
    Wrap,
    WrapReverse,
}

/// CSS `<rounding-strategy>` keyword of the `round()` function.
///
/// Selects how [`Length::Round`] chooses between the two multiples of the
/// rounding step that bracket the value.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Hash)]
pub enum RoundingStrategy {
    /// Picks the multiple of the step closest to the value. Ties go to the
    /// upper multiple, i.e. the one closer to `+∞`.
    ///
    /// This is the CSS initial value.
    #[default]
    Nearest,
    /// Picks the multiple of the step closer to `+∞`.
    Up,
    /// Picks the multiple of the step closer to `-∞`.
    Down,
    /// Picks the multiple of the step closer to zero.
    ToZero,
}

#[derive(Debug, Clone, PartialEq)]
pub enum Length {
    Px(f32),
    Percent(f32),
    Vw(f32),
    Vh(f32),
    // calc
    Add(Box<Length>, Box<Length>),
    Sub(Box<Length>, Box<Length>),
    Mul(Box<Length>, f32),
    Div(Box<Length>, f32),

    Min(Box<Length>, Box<Length>),
    Max(Box<Length>, Box<Length>),
    Clamp {
        min: Box<Length>,
        val: Box<Length>,
        max: Box<Length>,
    },
    /// `round()`: the value snapped to a multiple of `step`.
    Round {
        strategy: RoundingStrategy,
        value: Box<Length>,
        step: Box<Length>,
    },
}

impl std::hash::Hash for Length {
    fn hash<H: std::hash::Hasher>(&self, state: &mut H) {
        match self {
            Length::Px(v) => {
                0u8.hash(state);
                v.to_bits().hash(state);
            }
            Length::Percent(v) => {
                1u8.hash(state);
                v.to_bits().hash(state);
            }
            Length::Vw(v) => {
                2u8.hash(state);
                v.to_bits().hash(state);
            }
            Length::Vh(v) => {
                3u8.hash(state);
                v.to_bits().hash(state);
            }
            Length::Add(a, b) => {
                4u8.hash(state);
                a.hash(state);
                b.hash(state);
            }
            Length::Sub(a, b) => {
                5u8.hash(state);
                a.hash(state);
                b.hash(state);
            }
            Length::Mul(a, n) => {
                6u8.hash(state);
                a.hash(state);
                n.to_bits().hash(state);
            }
            Length::Div(a, n) => {
                7u8.hash(state);
                a.hash(state);
                n.to_bits().hash(state);
            }
            Length::Min(a, b) => {
                8u8.hash(state);
                a.hash(state);
                b.hash(state);
            }
            Length::Max(a, b) => {
                9u8.hash(state);
                a.hash(state);
                b.hash(state);
            }
            Length::Clamp { min, val, max } => {
                10u8.hash(state);
                min.hash(state);
                val.hash(state);
                max.hash(state);
            }
            Length::Round {
                strategy,
                value,
                step,
            } => {
                11u8.hash(state);
                strategy.hash(state);
                value.hash(state);
                step.hash(state);
            }
        }
    }
}

impl Default for Length {
    fn default() -> Self {
        Length::Px(0.0)
    }
}

impl Length {
    /// Resolves a length value to pixels.
    ///
    /// Unresolvable values will be [`Option::None`].
    #[inline(always)]
    pub fn resolve_with(
        &self,
        percentage_base: Option<f32>,
        viewport_width: f32,
        viewport_height: f32,
    ) -> Option<f32> {
        match self {
            Length::Px(v) => Some(*v),
            Length::Percent(p) => percentage_base.map(|cb| cb * *p / 100.0),
            Length::Vw(v) => Some(viewport_width * *v / 100.0),
            Length::Vh(v) => Some(viewport_height * *v / 100.0),
            _ => self.resolve_complex(percentage_base, viewport_width, viewport_height),
        }
    }

    #[cold]
    fn resolve_complex(
        &self,
        percentage_base: Option<f32>,
        viewport_width: f32,
        viewport_height: f32,
    ) -> Option<f32> {
        match self {
            Length::Px(v) => Some(*v),
            Length::Percent(p) => percentage_base.map(|cb| cb * *p / 100.0),
            Length::Vw(v) => Some(viewport_width * *v / 100.0),
            Length::Vh(v) => Some(viewport_height * *v / 100.0),
            Length::Add(a, b) => Some(
                a.resolve_with(percentage_base, viewport_width, viewport_height)?
                    + b.resolve_with(percentage_base, viewport_width, viewport_height)?,
            ),
            Length::Sub(a, b) => Some(
                a.resolve_with(percentage_base, viewport_width, viewport_height)?
                    - b.resolve_with(percentage_base, viewport_width, viewport_height)?,
            ),
            Length::Mul(a, n) => {
                Some(a.resolve_with(percentage_base, viewport_width, viewport_height)? * n)
            }
            Length::Div(a, n) => {
                if *n == 0.0 {
                    None
                } else {
                    Some(a.resolve_with(percentage_base, viewport_width, viewport_height)? / n)
                }
            }
            Length::Min(a, b) => Some(
                a.resolve_with(percentage_base, viewport_width, viewport_height)?
                    .min(b.resolve_with(percentage_base, viewport_width, viewport_height)?),
            ),
            Length::Max(a, b) => Some(
                a.resolve_with(percentage_base, viewport_width, viewport_height)?
                    .max(b.resolve_with(percentage_base, viewport_width, viewport_height)?),
            ),
            Length::Clamp { min, val, max } => {
                let v = val.resolve_with(percentage_base, viewport_width, viewport_height)?;
                let min_v = min.resolve_with(percentage_base, viewport_width, viewport_height)?;
                let max_v = max.resolve_with(percentage_base, viewport_width, viewport_height)?;

                Some(v.clamp(min_v, max_v))
            }
            Length::Round {
                strategy,
                value,
                step,
            } => {
                let value = value.resolve_with(percentage_base, viewport_width, viewport_height)?;
                let step = step.resolve_with(percentage_base, viewport_width, viewport_height)?;

                if step == 0.0 {
                    None
                } else {
                    Some(round_to_step(*strategy, value, step))
                }
            }
        }
    }
}

/// Snaps `value` to a multiple of `step` following the CSS `round()` definition.
///
/// The two multiples of `abs(step)` that bracket `value` are computed directly
/// rather than rounding `value / step`. The two are not equivalent for a
/// negative step: `nearest` ties resolve to the numerically larger multiple, so
/// `round(15px, -10px)` is `20px` and not the `10px` that rounding the quotient
/// would produce.
fn round_to_step(strategy: RoundingStrategy, value: f32, step: f32) -> f32 {
    let magnitude = step.abs();
    let lower = (value / magnitude).floor() * magnitude;

    // A value that is already an exact multiple of the step resolves to itself
    // under every strategy, so `up` and `to-zero` must not nudge it off.
    if value == lower {
        return value;
    }

    let upper = lower + magnitude;
    match strategy {
        RoundingStrategy::Nearest => {
            if value - lower < upper - value {
                lower
            } else {
                upper
            }
        }
        RoundingStrategy::Up => upper,
        RoundingStrategy::Down => lower,
        RoundingStrategy::ToZero => {
            if value > 0.0 {
                lower
            } else {
                upper
            }
        }
    }
}

#[derive(Debug, Clone, PartialEq, Default)]
pub enum LengthOrAuto {
    Length(Length),
    #[default]
    Auto,
}

impl std::hash::Hash for LengthOrAuto {
    fn hash<H: std::hash::Hasher>(&self, state: &mut H) {
        match self {
            LengthOrAuto::Length(l) => {
                0u8.hash(state);
                l.hash(state);
            }
            LengthOrAuto::Auto => {
                1u8.hash(state);
            }
        }
    }
}

impl LengthOrAuto {
    /// Resolves a length value to pixels.
    ///
    /// Unresolvable values will be [`Option::None`].
    #[inline(always)]
    pub fn resolve_with(
        &self,
        percentage_base: Option<f32>,
        viewport_width: f32,
        viewport_height: f32,
    ) -> Option<f32> {
        match self {
            LengthOrAuto::Length(l) => {
                l.resolve_with(percentage_base, viewport_width, viewport_height)
            }
            LengthOrAuto::Auto => None,
        }
    }

    pub fn length(self) -> Option<Length> {
        match self {
            LengthOrAuto::Length(l) => Some(l),
            LengthOrAuto::Auto => None,
        }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct ItemStyle {
    pub flex_grow: f32,
    pub flex_shrink: f32,
    pub flex_basis: LengthOrAuto,
    pub align_self: Option<AlignItems>,
    pub justify_self: Option<JustifyItems>,
}

impl std::hash::Hash for ItemStyle {
    fn hash<H: std::hash::Hasher>(&self, state: &mut H) {
        self.flex_grow.to_bits().hash(state);
        self.flex_shrink.to_bits().hash(state);
        self.flex_basis.hash(state);
        self.align_self.hash(state);
        self.justify_self.hash(state);
    }
}

impl Default for ItemStyle {
    fn default() -> Self {
        ItemStyle {
            flex_grow: 0.0,
            flex_shrink: 1.0,
            flex_basis: LengthOrAuto::Auto,
            align_self: None,
            justify_self: None,
        }
    }
}

/// How a block-level replaced element (a node wrapping exactly one
/// [`LayoutChild::Custom`], e.g. `<button>/<img>/<input>`) resolves an
/// `auto` width/height.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Hash)]
pub enum AutoSizeBehavior {
    /// Stretch to the containing block and fill the available space.
    #[default]
    Fill,
    /// Shrink to the custom child's intrinsic-based box.
    ShrinkToFit,
}

#[derive(Debug, Clone, PartialEq, Default, Hash)]
pub struct SizeStyle {
    pub width: LengthOrAuto,
    pub height: LengthOrAuto,
    pub min_width: LengthOrAuto,
    pub max_width: LengthOrAuto,
    pub min_height: LengthOrAuto,
    pub max_height: LengthOrAuto,
    /// How `auto` width/height resolve for a block replaced-element leaf.
    pub auto_behavior: AutoSizeBehavior,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Hash)]
pub enum BoxSizing {
    #[default]
    ContentBox,
    BorderBox,
}

#[derive(Debug, Clone, PartialEq, Hash)]
pub struct Spacing {
    pub margin_top: LengthOrAuto,
    pub margin_bottom: LengthOrAuto,
    pub margin_left: LengthOrAuto,
    pub margin_right: LengthOrAuto,

    pub border_top: Length,
    pub border_bottom: Length,
    pub border_left: Length,
    pub border_right: Length,

    pub padding_top: Length,
    pub padding_bottom: Length,
    pub padding_left: Length,
    pub padding_right: Length,
}

impl Default for Spacing {
    fn default() -> Self {
        Spacing {
            margin_top: LengthOrAuto::Length(Length::default()),
            margin_bottom: LengthOrAuto::Length(Length::default()),
            margin_left: LengthOrAuto::Length(Length::default()),
            margin_right: LengthOrAuto::Length(Length::default()),
            border_top: Length::default(),
            border_bottom: Length::default(),
            border_left: Length::default(),
            border_right: Length::default(),
            padding_top: Length::default(),
            padding_bottom: Length::default(),
            padding_left: Length::default(),
            padding_right: Length::default(),
        }
    }
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Hash)]
pub enum JustifyContent {
    #[default]
    Start,
    Center,
    End,
    SpaceBetween,
    SpaceAround,
    SpaceEvenly,
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Hash)]
pub enum AlignItems {
    Start,
    Center,
    End,
    #[default]
    Stretch,
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Hash)]
pub enum JustifyItems {
    Start,
    Center,
    End,
    #[default]
    Stretch,
}

/// Distributes flex lines along the cross axis of a multi-line container.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Hash)]
pub enum AlignContent {
    Start,
    Center,
    End,
    SpaceBetween,
    SpaceAround,
    SpaceEvenly,
    #[default]
    Stretch,
}

/// A single explicit or implicit CSS Grid track.
#[derive(Debug, Clone, PartialEq)]
pub enum GridTrack {
    /// A fixed, percentage, or content-sized track breadth.
    Breadth(LengthOrAuto),
    /// A fraction of the remaining grid container space.
    Flex(f32),
    /// A track clamped between a minimum and maximum breadth.
    MinMax(Box<GridTrack>, Box<GridTrack>),
    /// A repeated track list. Auto repeats are expanded from the available size.
    Repeat(GridRepeat, Vec<GridTrack>),
}

impl Default for GridTrack {
    fn default() -> Self {
        Self::Breadth(LengthOrAuto::Auto)
    }
}

impl std::hash::Hash for GridTrack {
    fn hash<H: std::hash::Hasher>(&self, state: &mut H) {
        match self {
            GridTrack::Breadth(b) => {
                0u8.hash(state);
                b.hash(state);
            }
            GridTrack::Flex(f) => {
                1u8.hash(state);
                f.to_bits().hash(state);
            }
            GridTrack::MinMax(min, max) => {
                2u8.hash(state);
                min.hash(state);
                max.hash(state);
            }
            GridTrack::Repeat(r, pattern) => {
                3u8.hash(state);
                r.hash(state);
                pattern.hash(state);
            }
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum GridRepeat {
    Count(usize),
    AutoFit,
    AutoFill,
}

/// Placement of a grid item on one axis.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Hash)]
pub struct GridPlacement {
    /// One-based start line, or `None` for automatic placement.
    pub start: Option<usize>,
    /// How the end of the placement is specified.
    pub end: GridPlacementEnd,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum GridPlacementEnd {
    /// Span a number of tracks.
    Span(usize),
    /// End at a one-based grid line.
    Line(usize),
    /// End at a line counted backwards from the last grid line (`1` is the
    /// last line).
    NegativeLine(usize),
}

impl Default for GridPlacementEnd {
    fn default() -> Self {
        Self::Span(1)
    }
}

/// Controls whether a box participates in normal flow and establishes a
/// containing block for positioned descendants.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Hash)]
pub enum Position {
    #[default]
    Static,
    Relative,
    Absolute,
    Fixed,
    Sticky,
}

impl Position {
    /// Returns whether the box is removed from normal flow.
    pub fn is_out_of_flow(self) -> bool {
        matches!(self, Self::Absolute | Self::Fixed)
    }
}

/// Positioning mode and offsets used to place a box.
#[derive(Debug, Clone, PartialEq, Default, Hash)]
pub struct PositionStyle {
    pub kind: Position,
    pub top: LengthOrAuto,
    pub right: LengthOrAuto,
    pub bottom: LengthOrAuto,
    pub left: LengthOrAuto,
}

trait PercentCheck {
    fn is_pct(&self) -> bool;
}

impl PercentCheck for Length {
    fn is_pct(&self) -> bool {
        match self {
            Length::Percent(_) => true,
            // Recurse into every compound variant: a percentage nested in a
            // `calc()`-style expression still resolves against the containing
            // block, so it must trigger a relayout just like a bare one.
            Length::Add(a, b) | Length::Sub(a, b) | Length::Min(a, b) | Length::Max(a, b) => {
                a.is_pct() || b.is_pct()
            }
            Length::Mul(a, _) | Length::Div(a, _) => a.is_pct(),
            Length::Clamp { min, val, max } => min.is_pct() || val.is_pct() || max.is_pct(),
            Length::Round { value, step, .. } => value.is_pct() || step.is_pct(),
            Length::Px(_) | Length::Vw(_) | Length::Vh(_) => false,
        }
    }
}

impl PercentCheck for LengthOrAuto {
    fn is_pct(&self) -> bool {
        match self {
            LengthOrAuto::Length(l) => l.is_pct(),
            LengthOrAuto::Auto => false,
        }
    }
}

/// CSS `float` property, controlling whether a box is floated out of the
/// normal flow to the left or right edge of its containing block.
///
/// Floats take the box out of the vertical flow of its parent (later siblings
/// and line boxes are laid out as if the box were not there, though line boxes
/// are shortened to avoid it), while the box itself is shifted to the
/// requested edge of the containing block.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Hash)]
pub enum Float {
    /// The box is not floated (`float: none`).
    #[default]
    None,
    /// The box is floated to the left edge (`float: left`).
    Left,
    /// The box is floated to the right edge (`float: right`).
    Right,
}

/// CSS `clear` property, forcing a block-level box to be placed below any
/// floats on the requested side(s).
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Hash)]
pub enum Clear {
    /// No clearance is requested (`clear: none`).
    #[default]
    None,
    /// The box (or float) is placed below all earlier `float: left` boxes.
    Left,
    /// The box (or float) is placed below all earlier `float: right` boxes.
    Right,
    /// The box (or float) is placed below all earlier floats.
    Both,
}

/// A width / height ratio, as used by the CSS `aspect-ratio` property.
///
/// The ratio is `width / height`: [`AspectRatio::new(2.0)`](AspectRatio::new)
/// describes a box twice as wide as it is tall.
///
/// Ratios are compared and hashed by their bit pattern (rather than through
/// `f32`'s own `PartialEq`/`Hash`), so a [`Style`] stays hashable and two
/// styles with the same ratio always produce the same layout digest.
///
/// ```rust
/// # use ui_layout::AspectRatio;
/// let ratio: AspectRatio = 1.5.into();
/// assert_eq!(ratio.get(), 1.5);
/// ```
#[derive(Debug, Clone, Copy, Default)]
pub struct AspectRatio(f32);

impl AspectRatio {
    /// Creates a ratio of `width / height`.
    pub const fn new(ratio: f32) -> Self {
        Self(ratio)
    }

    /// Returns the ratio (`width / height`).
    pub const fn get(self) -> f32 {
        self.0
    }

    /// Whether the ratio can derive a size: it must be finite and positive.
    /// Any other value is ignored by the engine, like `auto`.
    pub(crate) fn is_valid(self) -> bool {
        self.0.is_finite() && self.0 > 0.0
    }
}

impl From<f32> for AspectRatio {
    fn from(ratio: f32) -> Self {
        Self(ratio)
    }
}

impl PartialEq for AspectRatio {
    fn eq(&self, other: &Self) -> bool {
        self.0.to_bits() == other.0.to_bits()
    }
}

impl Eq for AspectRatio {}

impl std::hash::Hash for AspectRatio {
    fn hash<H: std::hash::Hasher>(&self, state: &mut H) {
        std::hash::Hash::hash(&self.0.to_bits(), state)
    }
}

#[derive(Debug, Clone, Default, PartialEq)]
pub struct Style {
    pub display: Display,

    /// Whether the box is floated to the left or right edge of its
    /// containing block.
    pub float: Float,

    /// Which side(s) must be free of floats before this box is placed.
    pub clear: Clear,

    pub position: PositionStyle,

    pub item_style: ItemStyle,
    pub size: SizeStyle,

    /// CSS `aspect-ratio`: derives the axis left `auto` when exactly one of
    /// `width` / `height` is specified. The ratio applies to the content box,
    /// matching [`crate::resolve_custom_box_size`].
    pub aspect_ratio: Option<AspectRatio>,

    pub box_sizing: BoxSizing,
    pub spacing: Spacing,

    pub line_height: Length,
    pub font_size: f32,

    pub justify_items: JustifyItems,
    pub justify_content: JustifyContent,
    pub align_items: AlignItems,
    pub align_content: AlignContent,

    pub flex_direction: FlexDirection,
    pub flex_wrap: FlexWrap,

    pub column_gap: LengthOrAuto,
    pub row_gap: LengthOrAuto,

    pub grid_template_columns: Vec<GridTrack>,
    pub grid_template_rows: Vec<GridTrack>,
    pub grid_template_areas: Vec<Vec<String>>,
    pub grid_column: GridPlacement,
    pub grid_row: GridPlacement,
    pub grid_area: Option<String>,
}

impl Style {
    pub(crate) fn has_percentage_size(&self) -> bool {
        self.size.width.is_pct()
            || self.size.height.is_pct()
            || self.size.min_width.is_pct()
            || self.size.max_width.is_pct()
            || self.size.min_height.is_pct()
            || self.size.max_height.is_pct()
            || self.spacing.margin_top.is_pct()
            || self.spacing.margin_bottom.is_pct()
            || self.spacing.margin_left.is_pct()
            || self.spacing.margin_right.is_pct()
            || self.spacing.padding_top.is_pct()
            || self.spacing.padding_bottom.is_pct()
            || self.spacing.padding_left.is_pct()
            || self.spacing.padding_right.is_pct()
            || self.spacing.border_top.is_pct()
            || self.spacing.border_bottom.is_pct()
            || self.spacing.border_left.is_pct()
            || self.spacing.border_right.is_pct()
            || self.item_style.flex_basis.is_pct()
            || self.column_gap.is_pct()
            || self.row_gap.is_pct()
            || self.line_height.is_pct()
            || self.position.top.is_pct()
            || self.position.right.is_pct()
            || self.position.bottom.is_pct()
            || self.position.left.is_pct()
    }
}

// =======================

use std::str::FromStr;

impl FromStr for Display {
    type Err = ();

    fn from_str(input: &str) -> Result<Self, Self::Err> {
        Self::parse(input).ok_or(())
    }
}

impl From<Length> for LengthOrAuto {
    fn from(value: Length) -> Self {
        Self::Length(value)
    }
}

use std::ops::{Add, Sub};

impl Add for Length {
    type Output = Length;

    fn add(self, rhs: Length) -> Length {
        Length::Add(Box::new(self), Box::new(rhs))
    }
}

impl Sub for Length {
    type Output = Length;

    fn sub(self, rhs: Length) -> Length {
        Length::Sub(Box::new(self), Box::new(rhs))
    }
}
