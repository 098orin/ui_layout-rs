use crate::{
    CustomChild, Edge, EdgeOption, LayoutBox, LayoutChild, LayoutItem, LineContext, Style,
};

/// Per-pass layout cache.
///
/// Index `0` is used for intrinsic passes (`intrinsic_pass == true`), index
/// `1` for final layout passes (`intrinsic_pass == false`). Keeping them
/// separate prevents intrinsic results from polluting the final-pass cache
/// slot, which would otherwise cause stale-entry collisions and incorrect
/// results (e.g. flex_grow expansion not applied because intrinsic result was
/// reused).
type LayoutCache = [Option<(u64, (LayoutBox, LineContext))>; 2];

/// A restore entry describing how to put a `display: contents` node's children
/// back after the layout tree has been temporarily flattened.
///
/// Used by the engine to preserve the original tree shape across layout: a
/// `display: contents` node is lifted out of its parent's `children` during
/// layout (its `layout_box` is `None`), and this record allows it to be
/// re-nested afterwards.
#[derive(Debug)]
pub(crate) enum RestoreEntry {
    Direct,
    Contents {
        shell: Box<LayoutNode>,
        child_count: usize,
    },
    CustomContents {
        shell: Box<CustomChild>,
    },
}

/// Key identifying the inputs a node's spacing was resolved against.
///
/// Resolving spacing depends only on the node's own style, on the containing
/// block width used for percentages, and on the viewport used for `vw`/`vh`.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub(crate) struct SpacingKey {
    /// The node's style version, so any style change re-resolves spacing.
    version: u64,
    containing_width: Option<u32>,
    viewport_width: u32,
    viewport_height: u32,
}

impl SpacingKey {
    #[inline]
    pub(crate) fn new(
        version: u64,
        containing_width: Option<f32>,
        viewport_width: f32,
        viewport_height: f32,
    ) -> Self {
        Self {
            version,
            containing_width: containing_width.map(f32::to_bits),
            viewport_width: viewport_width.to_bits(),
            viewport_height: viewport_height.to_bits(),
        }
    }
}

/// Memoized resolution of a node's padding, border and margins.
///
/// Resolving spacing walks twelve `Length` values per call, and the engine asks
/// for the same node's spacing several times per pass (base size, flex item
/// setup, flow placement, intrinsic widths). The result only depends on the
/// node's own style and the surrounding context captured in [`SpacingKey`], so
/// it is cached on the node instead of recomputed per query.
#[derive(Debug, Clone, Copy, Default)]
pub(crate) struct SpacingResolution {
    pub(crate) key: SpacingKey,
    pub(crate) padding: Edge,
    pub(crate) border: Edge,
    pub(crate) margin: EdgeOption,
}

/// A node in the layout tree.
#[derive(Debug)]
pub struct LayoutNode {
    /// The node's computed style.
    ///
    /// Read it through [`LayoutNode::style`] and change it through
    /// [`LayoutNode::style_mut`].
    pub(crate) style: Style,

    pub children: Vec<LayoutChild>,

    pub layout_box: LayoutBox,

    // --- cache ---
    pub(crate) layout_box_cache: LayoutCache,

    /// Reusable scratch buffer for layout item iteration.
    /// Avoids per-layout-pass heap allocations by preserving capacity across calls.
    pub(crate) items_buf: Vec<LayoutItem>,

    /// Whether [`items_buf`](Self::items_buf) holds the flex items of the
    /// current pass.
    ///
    /// The flex sizing pass already collects the participating children; the
    /// positioning pass that immediately follows reuses that list instead of
    /// walking every child through the participation check again. Set by the
    /// flex sizing pass only, and cleared when consumed, so every other user
    /// of `items_buf` (block, flow, grid) keeps re-collecting as before.
    pub(crate) items_buf_ready: std::cell::Cell<bool>,

    /// Scratch storage for restoring the original tree shape after the
    /// engine temporarily flattens `display: contents` nodes during layout.
    pub(crate) flatten_restore: Vec<RestoreEntry>,

    /// Per-node memo for [`SpacingResolution`]. Invalidated through
    /// [`SpacingKey`], which carries the node's style version.
    pub(crate) spacing_resolution: std::cell::Cell<Option<SpacingResolution>>,

    /// Whether this node or its subtree changed since the last layout pass.
    ///
    /// Set by [`crate::cache::prepare_pass`] when the version fold no longer
    /// matches the previous pass's. When `true`, the node's layout box cache
    /// is skipped and the node is relaid out; the engine clears it again after
    /// the node's box has been recomputed.
    pub(crate) subtree_dirty: bool,

    /// Version of this node's own style.
    ///
    /// Bumped whenever the style changes, either through
    /// [`LayoutNode::style_mut`] or through an engine-side rewrite. Ancestors
    /// see the bump through [`subtree_version`](Self::subtree_version), so a
    /// style change anywhere invalidates exactly the boxes that depended on it
    /// without hashing anything.
    pub(crate) version: u64,

    /// Fold of this node's [`version`](Self::version) and its children's
    /// folds, recomputed at the start of every pass.
    ///
    /// Comparing it against the previous pass's fold is what detects a change
    /// to the node or to anything below it, including children replaced,
    /// reordered, added or removed through the public
    /// [`children`](Self::children) vector. When it differs, the node's cached
    /// box is not reused.
    pub(crate) subtree_version: u64,
}

/// Mutable access to a node's [`Style`], returned by
/// [`LayoutNode::style_mut`].
///
/// Dereferences to [`Style`], so properties are assigned as usual. Nothing has
/// to be committed or notified afterwards: dropping the guard bumps the node's
/// style version, and the next layout pass picks the new style up. A guard that
/// was only read (or dropped untouched) leaves the cache intact.
///
/// ```rust
/// # use ui_layout::*;
/// let mut node = LayoutNode::new(Style::default());
/// node.style_mut().display = Display::parse("flex").unwrap();
/// assert_eq!(node.style().display, Display::parse("flex").unwrap());
/// ```
#[derive(Debug)]
pub struct StyleMut<'a> {
    node: &'a mut LayoutNode,
    touched: bool,
}

impl std::ops::Deref for StyleMut<'_> {
    type Target = Style;

    fn deref(&self) -> &Style {
        &self.node.style
    }
}

impl std::ops::DerefMut for StyleMut<'_> {
    fn deref_mut(&mut self) -> &mut Style {
        self.touched = true;
        &mut self.node.style
    }
}

impl Drop for StyleMut<'_> {
    fn drop(&mut self) {
        if self.touched {
            // The version reaches this node's fold and every ancestor's, which
            // is what makes the next pass recompute the affected boxes.
            self.node.bump_style_version();
        }
    }
}

impl LayoutNode {
    pub fn new(style: Style) -> Self {
        Self {
            style,
            children: Vec::new(),
            layout_box: LayoutBox::default(),
            layout_box_cache: [None, None],
            items_buf: Vec::new(),
            items_buf_ready: std::cell::Cell::new(false),
            flatten_restore: Vec::new(),
            spacing_resolution: std::cell::Cell::new(None),
            subtree_dirty: true,
            version: 1,
            subtree_version: 0,
        }
    }

    /// Create a LayoutNode with arbitrary children.
    pub fn with_children<I, T>(style: Style, children: I) -> Self
    where
        I: IntoIterator<Item = T>,
        T: Into<LayoutChild>,
    {
        let children = children.into_iter().map(Into::into).collect();

        Self {
            style,
            children,
            layout_box: LayoutBox::default(),
            layout_box_cache: [None, None],
            items_buf: Vec::new(),
            items_buf_ready: std::cell::Cell::new(false),
            flatten_restore: Vec::new(),
            spacing_resolution: std::cell::Cell::new(None),
            subtree_dirty: true,
            version: 1,
            subtree_version: 0,
        }
    }

    /// Returns the node's style.
    pub fn style(&self) -> &Style {
        &self.style
    }

    /// Returns the version of the node's style.
    ///
    /// Changes whenever the style changes, which is what invalidates cached
    /// boxes and memoized spacing above and below the node.
    #[inline]
    pub(crate) fn style_version(&self) -> u64 {
        self.version
    }

    /// Records an engine-side rewrite of [`LayoutNode::style`].
    ///
    /// Call it only when a value actually changed: an unconditional bump would
    /// leave the subtree permanently dirty and defeat the cache.
    #[inline]
    pub(crate) fn bump_style_version(&mut self) {
        self.version = self.version.wrapping_add(1);
    }

    /// Returns the node's style for mutation.
    ///
    /// See [`StyleMut`]: the returned guard invalidates the node's cached
    /// style digest on drop, so the next layout pass sees the change. No
    /// explicit notification is needed.
    pub fn style_mut(&mut self) -> StyleMut<'_> {
        StyleMut {
            node: self,
            touched: false,
        }
    }
}
