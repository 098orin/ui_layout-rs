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

/// Digest of a single [`crate::Style`].
///
/// Nodes remember this digest, so a style that was not touched between two
/// layout passes is hashed once instead of on every pass.
#[inline]
pub(crate) fn style_digest(style: &crate::Style) -> u64 {
    use std::hash::{Hash, Hasher};

    let mut hasher = LaneHasher::default();
    style.hash(&mut hasher);
    hasher.finish()
}

/// Refreshes [`crate::LayoutNode::subtree_hash`] for a node and its subtree,
/// returning the node's digest.
///
/// The digest covers the node's style, the shape of its children and every
/// descendant's digest, so a cached box can only be reused while nothing it
/// depends on has changed. Custom objects' internal state is opaque; only
/// their style participates.
pub(crate) fn refresh_subtree_hash(node: &mut crate::LayoutNode) -> u64 {
    use std::hash::{Hash, Hasher};

    let mut hasher = LaneHasher::default();
    // Only re-hashes the whole `Style` when the style was touched; otherwise
    // the cached digest is folded in as a single word.
    node.cached_style_hash().hash(&mut hasher);
    node.children.len().hash(&mut hasher);

    for child in &mut node.children {
        match child {
            crate::LayoutChild::Node(child_node) => {
                0u8.hash(&mut hasher);
                refresh_subtree_hash(child_node).hash(&mut hasher);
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
                custom.style().hash(&mut hasher);
            }
        }
    }

    let digest = hasher.finish();
    node.subtree_hash = digest;
    digest
}

#[inline]
pub(crate) fn make_layout_key(
    ctx: &crate::engine::InternalLayoutContext,
    engine: &crate::LayoutEngine,
    subtree_hash: u64,
) -> u32 {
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

    key as u32
}
