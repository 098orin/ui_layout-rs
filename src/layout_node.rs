use crate::{
    CustomChild, Edge, EdgeOption, LayoutBox, LayoutChild, LayoutItem, LineContext, Style,
};
use crate::cache::TreeFlags;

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
/// Resolving spacing depends only on the node's own style (covered by
/// `style_hash`), on the containing block width used for percentages, and on
/// the viewport used for `vw`/`vh`.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub(crate) struct SpacingKey {
    style_hash: u64,
    containing_width: Option<u32>,
    viewport_width: u32,
    viewport_height: u32,
}

impl SpacingKey {
    #[inline]
    pub(crate) fn new(
        style_hash: u64,
        containing_width: Option<f32>,
        viewport_width: f32,
        viewport_height: f32,
    ) -> Self {
        Self {
            style_hash,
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
    /// [`LayoutNode::style_mut`]. Keeping the field private is what lets the
    /// engine notice a change: the mutation API invalidates the cached style
    /// digest on drop, so a later layout pass recomputes exactly the nodes
    /// whose style was touched.
    pub(crate) style: Style,

    pub children: Vec<LayoutChild>,

    pub layout_box: LayoutBox,

    // --- cache ---
    pub(crate) layout_box_cache: LayoutCache,

    /// Reusable scratch buffer for layout item iteration.
    /// Avoids per-layout-pass heap allocations by preserving capacity across calls.
    pub(crate) items_buf: Vec<LayoutItem>,

    /// Scratch storage for restoring the original tree shape after the
    /// engine temporarily flattens `display: contents` nodes during layout.
    pub(crate) flatten_restore: Vec<RestoreEntry>,

    /// Digest of this node's style and of its whole subtree, refreshed at the
    /// start of every layout pass. A cached box is only reused when the digest
    /// still matches, so style or subtree changes cannot hit stale entries.
    pub(crate) subtree_hash: u64,

    /// Per-node memo for [`SpacingResolution`]. Invalidated through
    /// [`SpacingKey`], which carries the style digest.
    pub(crate) spacing_resolution: std::cell::Cell<Option<SpacingResolution>>,

    /// Digest of this node's style alone, remembered across layout passes.
    ///
    /// `None` means stale: the style was changed through
    /// [`LayoutNode::style_mut`] since the digest was taken. A clean node skips
    /// re-hashing its whole `Style` during the per-pass digest refresh, which
    /// is most of the work when nothing was touched between passes.
    pub(crate) style_hash: Option<u64>,

    /// Whether this node or its subtree changed since the last layout pass.
    ///
    /// Set by [`StyleMut`] on drop when the style was touched, and by
    /// [`LayoutNode::push_child`]/[`LayoutNode::pop_child`] when children
    /// change. When `false` at pass start, `refresh_subtree_hash` skips
    /// re-hashing this subtree and reuses the cached `subtree_hash` and
    /// [`cached_tree_flags`].
    pub(crate) dirty: bool,

    /// Cached [`TreeFlags`] from the last successful subtree hash refresh.
    /// Only valid when `dirty` is `false`.
    pub(crate) cached_tree_flags: std::cell::Cell<Option<TreeFlags>>,
}

/// Mutable access to a node's [`Style`], returned by
/// [`LayoutNode::style_mut`].
///
/// Dereferences to [`Style`], so properties are assigned as usual. Nothing has
/// to be committed or notified afterwards: dropping the guard invalidates the
/// node's cached style digest, and the next layout pass picks the new style up.
/// A guard that was only read (or dropped untouched) leaves the cache intact.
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
            self.node.mark_style_dirty();
            self.node.dirty = true;
            self.node.cached_tree_flags.set(None);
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
            flatten_restore: Vec::new(),
            subtree_hash: 0,
            spacing_resolution: std::cell::Cell::new(None),
            style_hash: None,
            dirty: true,
            cached_tree_flags: std::cell::Cell::new(None),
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
            flatten_restore: Vec::new(),
            subtree_hash: 0,
            spacing_resolution: std::cell::Cell::new(None),
            style_hash: None,
            dirty: true,
            cached_tree_flags: std::cell::Cell::new(None),
        }
    }

    /// Returns the node's style.
    pub fn style(&self) -> &Style {
        &self.style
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

    /// Returns the digest of the node's own style, re-hashing it only when it
    /// changed since the last call.
    pub(crate) fn cached_style_hash(&mut self) -> u64 {
        let hash = self.current_style_hash();
        self.style_hash = Some(hash);
        hash
    }

    /// Returns the digest of the node's own style, hashing it only when the
    /// cached digest is stale.
    ///
    /// The pass-start digest refresh leaves every node clean, so the fallback
    /// only runs for a node the engine rewrote itself after that refresh.
    pub(crate) fn current_style_hash(&self) -> u64 {
        match self.style_hash {
            Some(hash) => hash,
            None => crate::cache::style_digest(&self.style),
        }
    }

    /// Marks the cached style digest as stale.
    pub(crate) fn mark_style_dirty(&mut self) {
        self.style_hash = None;
    }
}
