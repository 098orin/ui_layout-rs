/// Four-lane FNV-style hasher for the subtree digest.
///
/// The digest walks every node and hashes a whole `Style` for each one, so the
/// hash is a long serial chain of `wrapping_mul`s. Splitting the workload over
/// four independent accumulators shortens that dependency chain (letting the
/// multipliers issue in parallel) without changing what the digest covers.
struct LaneHasher {
    lanes: [u64; 4],
    words: u64,
}

impl Default for LaneHasher {
    fn default() -> Self {
        Self {
            lanes: [
                0xcbf2_9ce4_8422_2325,
                0x9e37_79b9_7f4a_7c15,
                0xff51_afd7_ed55_8ccd,
                0xc4ce_b9fe_1a85_ec53,
            ],
            words: 0,
        }
    }
}

const LANE_PRIME: u64 = 0x0000_0100_0000_01b3;

impl std::hash::Hasher for LaneHasher {
    #[inline]
    fn finish(&self) -> u64 {
        let mut hash = 0x9e37_79b9_7f4a_7c15u64 ^ self.words.wrapping_mul(LANE_PRIME);
        for lane in self.lanes {
            hash ^= lane;
            hash = hash.rotate_left(27).wrapping_mul(0x3c79_ac49_2ba7_b653);
            hash ^= hash >> 29;
        }
        hash
    }

    #[inline]
    fn write(&mut self, bytes: &[u8]) {
        // The length prefix keeps call boundaries part of the digest, so
        // `["ab", "c"]` and `["abc"]` cannot collide.
        self.write_u64(bytes.len() as u64);
        let mut chunks = bytes.chunks_exact(8);
        for chunk in &mut chunks {
            self.write_u64(u64::from_le_bytes(chunk.try_into().expect("8-byte chunk")));
        }
        let remainder = chunks.remainder();
        if !remainder.is_empty() {
            let mut tail = [0u8; 8];
            tail[..remainder.len()].copy_from_slice(remainder);
            self.write_u64(u64::from_le_bytes(tail));
        }
    }

    #[inline]
    fn write_u8(&mut self, value: u8) {
        self.write_u64(u64::from(value));
    }

    #[inline]
    fn write_u16(&mut self, value: u16) {
        self.write_u64(u64::from(value));
    }

    #[inline]
    fn write_u32(&mut self, value: u32) {
        self.write_u64(u64::from(value));
    }

    #[inline]
    fn write_u64(&mut self, value: u64) {
        let lane = (self.words & 3) as usize;
        self.lanes[lane] = (self.lanes[lane] ^ value).wrapping_mul(LANE_PRIME);
        self.words += 1;
    }

    #[inline]
    fn write_usize(&mut self, value: usize) {
        self.write_u64(value as u64);
    }
}

/// Folds a value into the digest unless it is left at its default.
///
/// A property that was never set costs no words, which is what keeps the
/// common style (no grid template, automatic placement, no ratio, zero
/// padding) cheap. The digest is only ever compared against the same node's
/// previous digest, so skipping a default value stays a function of the style.
#[inline]
fn non_default<S, T>(state: &mut S, value: &T)
where
    S: std::hash::Hasher,
    T: std::hash::Hash + PartialEq + Default,
{
    if *value != T::default() {
        std::hash::Hash::hash(value, state);
    }
}

/// Digest of the parts of a [`crate::Style`] that can change layout.
///
/// Every property the engine reads participates, so a style change still
/// invalidates the cached boxes that depended on it; only properties left at
/// their default are skipped.
fn hash_layout_style<S: std::hash::Hasher>(style: &crate::Style, state: &mut S) {
    use std::hash::Hasher;

    // Destructured without `..`, so adding a field to any of these types fails
    // to compile here instead of silently dropping out of the digest.
    let crate::Style {
        display,
        float,
        clear,
        position,
        item_style,
        size,
        aspect_ratio,
        box_sizing,
        spacing,
        line_height,
        justify_items,
        justify_content,
        align_items,
        align_content,
        flex_direction,
        flex_wrap,
        column_gap,
        row_gap,
        grid_template_columns,
        grid_template_rows,
        grid_template_areas,
        grid_column,
        grid_row,
        grid_area,
    } = style;
    let crate::PositionStyle {
        kind,
        top,
        right,
        bottom,
        left,
    } = position;
    let crate::ItemStyle {
        flex_grow,
        flex_shrink,
        flex_basis,
        align_self,
        justify_self,
    } = item_style;
    let crate::SizeStyle {
        width,
        height,
        min_width,
        max_width,
        min_height,
        max_height,
        auto_behavior,
    } = size;
    let crate::Spacing {
        margin_top,
        margin_bottom,
        margin_left,
        margin_right,
        border_top,
        border_bottom,
        border_left,
        border_right,
        padding_top,
        padding_bottom,
        padding_left,
        padding_right,
    } = spacing;

    std::hash::Hash::hash(display, state);

    non_default(state, float);
    non_default(state, clear);
    non_default(state, kind);
    non_default(state, top);
    non_default(state, right);
    non_default(state, bottom);
    non_default(state, left);

    if *flex_grow != 0.0 {
        Hasher::write_u64(state, u64::from(flex_grow.to_bits()));
    }
    if *flex_shrink != 0.0 {
        Hasher::write_u64(state, u64::from(flex_shrink.to_bits()));
    }
    non_default(state, flex_basis);
    non_default(state, align_self);
    non_default(state, justify_self);

    non_default(state, width);
    non_default(state, height);
    non_default(state, min_width);
    non_default(state, max_width);
    non_default(state, min_height);
    non_default(state, max_height);
    non_default(state, auto_behavior);

    if let Some(ratio) = aspect_ratio {
        std::hash::Hash::hash(ratio, state);
    }
    non_default(state, box_sizing);

    non_default(state, margin_top);
    non_default(state, margin_bottom);
    non_default(state, margin_left);
    non_default(state, margin_right);
    non_default(state, border_top);
    non_default(state, border_bottom);
    non_default(state, border_left);
    non_default(state, border_right);
    non_default(state, padding_top);
    non_default(state, padding_bottom);
    non_default(state, padding_left);
    non_default(state, padding_right);

    non_default(state, line_height);
    non_default(state, justify_items);
    non_default(state, justify_content);
    non_default(state, align_items);
    non_default(state, align_content);
    non_default(state, flex_direction);
    non_default(state, flex_wrap);
    non_default(state, column_gap);
    non_default(state, row_gap);

    if !grid_template_columns.is_empty() {
        std::hash::Hash::hash(grid_template_columns, state);
    }
    if !grid_template_rows.is_empty() {
        std::hash::Hash::hash(grid_template_rows, state);
    }
    if !grid_template_areas.is_empty() {
        std::hash::Hash::hash(grid_template_areas, state);
    }
    non_default(state, grid_column);
    non_default(state, grid_row);
    if let Some(area) = grid_area {
        std::hash::Hash::hash(area, state);
    }
}

/// Digest of a single [`crate::Style`].
///
/// Nodes remember this digest, so a style that was not touched between two
/// layout passes is hashed once instead of on every pass.
#[inline]
pub(crate) fn style_digest(style: &crate::Style) -> u64 {
    use std::hash::Hasher;

    let mut hasher = LaneHasher::default();
    hash_layout_style(style, &mut hasher);
    hasher.finish()
}

/// What the whole-tree passes after sizing still have to do.
///
/// Collected by [`refresh_subtree_hash`], whose walk already visits every
/// node, so the passes do not need a traversal of their own just to find out
/// whether they have anything to do.
#[derive(Clone, Copy, Debug, Default)]
pub(crate) struct TreeFlags {
    /// Some node is offset from static flow, so positioning can move it.
    pub needs_positioning: bool,
    /// Some node is `display: contents` and has to be flattened out.
    pub has_contents: bool,
    /// Float-aware layout applies somewhere in the tree.
    pub has_floats: bool,
}

impl TreeFlags {
    #[inline]
    fn merge(&mut self, other: Self) {
        self.needs_positioning |= other.needs_positioning;
        self.has_contents |= other.has_contents;
        self.has_floats |= other.has_floats;
    }
}

/// Refreshes [`crate::LayoutNode::subtree_hash`] for a node and its subtree,
/// returning the [`TreeFlags`] of the subtree.
///
/// The digest covers the node's style, the shape of its children and every
/// descendant's digest, so a cached box can only be reused while nothing it
/// depends on has changed. Custom objects' internal state is opaque; only
/// their style participates.
///
/// A node whose [`dirty`] flag is `false` was not modified since the last
/// pass: its cached `subtree_hash` and [`cached_tree_flags`] are reused
/// without re-walking its subtree. This is the main win for repeated layouts
/// of an unchanged tree (e.g. the 2nd layout in a benchmark). Clean children
/// are still visited to propagate their cached flags and hashes up to the
/// parent, so whole-tree decisions (`has_contents`, `has_floats`) stay correct.
pub(crate) fn refresh_subtree_hash(node: &mut crate::LayoutNode) -> TreeFlags {
    use std::hash::{Hash, Hasher};

    let mut hasher = LaneHasher::default();
    // Only re-hashes the whole `Style` when the style was touched; otherwise
    // the cached digest is folded in as a single word.
    node.cached_style_hash().hash(&mut hasher);
    node.children.len().hash(&mut hasher);

    let mut flags = TreeFlags {
        needs_positioning: node.style.position.kind != crate::Position::Static,
        has_contents: node.style.display == crate::Display::Contents,
        has_floats: node.style.float != crate::Float::None,
    };

    for child in &mut node.children {
        match child {
            crate::LayoutChild::Node(child_node) => {
                0u8.hash(&mut hasher);
                if child_node.dirty {
                    // Child was modified: recurse to recompute its digest.
                    let child_flags = refresh_subtree_hash(child_node);
                    flags.merge(child_flags);
                } else {
                    // Clean child: reuse cached hash and flags, skip recursion.
                    flags.merge(child_node.cached_tree_flags.get().unwrap_or_default());
                }
                child_node.subtree_hash.hash(&mut hasher);
            }
            crate::LayoutChild::Fragment(fragment) => {
                1u8.hash(&mut hasher);
                match &fragment.node {
                    crate::ItemFragment::Fragment(item) => {
                        item.width.to_bits().hash(&mut hasher);
                        item.height.to_bits().hash(&mut hasher);
                    }
                    crate::ItemFragment::LineBreak => {}
                }
            }
            crate::LayoutChild::Custom(custom) => {
                2u8.hash(&mut hasher);
                let style = custom.style();
                style.hash(&mut hasher);
                flags.has_contents |= style.display == crate::Display::Contents;
            }
        }
    }

    let digest = hasher.finish();
    node.subtree_hash = digest;
    node.dirty = false;
    node.cached_tree_flags.set(Some(flags));
    flags
}

#[inline]
pub(crate) fn make_layout_key(
    ctx: &crate::engine::InternalLayoutContext,
    engine: &crate::LayoutEngine,
    subtree_hash: u64,
) -> u64 {
    let mut key: u64 = 0xcbf29ce484222325;

    key ^= ctx.containing_block_width.map_or(0, f32::to_bits) as u64;
    key ^= ctx.containing_block_height.map_or(0, f32::to_bits) as u64;
    key ^= ctx.available_width.map_or(0, f32::to_bits) as u64;
    // A border-box size assigned by the parent (flex sizing, stretch) is not
    // implied by the containing block, so it invalidates on its own.
    key ^= ctx.parent_assigned_border_width.map_or(0, f32::to_bits) as u64;
    key ^= ctx.parent_assigned_border_height.map_or(0, f32::to_bits) as u64;
    // Inline placement starts the box at the line's position, and the cached
    // box carries absolute coordinates.
    key ^= ctx.start_pos.0.to_bits() as u64;
    key ^= ctx.start_pos.1.to_bits() as u64;
    // Float-aware wrapping depends on the obstacle rectangles, which are not
    // part of the key; a box laid out beside floats is not reused for another
    // context.
    key ^= ctx.space.is_some() as u64;
    key ^= engine.viewport_width.to_bits() as u64;
    key ^= engine.viewport_height.to_bits() as u64;
    // A style or subtree change leaves the containing block unchanged, so the
    // node's digest is part of the key as well.
    key ^= subtree_hash;
    key = key.wrapping_mul(0x9E3779B97F4A7C15);

    key
}
