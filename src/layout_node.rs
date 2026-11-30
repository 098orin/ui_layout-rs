use crate::{CustomChild, LayoutBox, LayoutChild, LayoutItem, LineContext, Style};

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
        }
    }
}
