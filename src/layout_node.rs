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
type LayoutCache = [Option<(u32, (LayoutBox, LineContext))>; 2];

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
/// Resolving spacing depends on the node's own style (covered by
/// `subtree_hash`, which is refreshed before every pass), on the containing
/// block width used for percentages, and on the viewport used for `vw`/`vh`.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub(crate) struct SpacingKey {
    subtree_hash: u64,
    containing_width: Option<u32>,
    viewport_width: u32,
    viewport_height: u32,
}

impl SpacingKey {
    #[inline]
    pub(crate) fn new(
        subtree_hash: u64,
        containing_width: Option<f32>,
        viewport_width: f32,
        viewport_height: f32,
    ) -> Self {
        Self {
            subtree_hash,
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
    pub style: Style,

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
        }
    }
}
