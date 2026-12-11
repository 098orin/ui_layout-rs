/// What the pre-layout walk found, so the rest of the pass can skip walks that
/// would do nothing.
pub(crate) struct PassPrep {
    /// Whether a `display: contents` node was lifted this pass. Only then does
    /// the flattened tree have to be restored afterwards.
    pub(crate) flattened: bool,
    /// Whether any node uses a non-`static` position. When none does, the
    /// post-layout positioning walk can be skipped entirely.
    pub(crate) positioned: bool,
    /// Whether any node is floated. Without a float the engine can use the
    /// shared no-float fast path instead of allocating a float list per
    /// formatting context.
    pub(crate) has_floats: bool,
}

/// Prepares the tree for a layout pass in a single walk.
///
/// Both jobs have to visit every node before layout runs, so they share one
/// pass instead of two:
///
/// * [`crate::LayoutNode::subtree_version`] is refolded bottom-up and compared
///   with the previous pass's value, which is what tells the cache whether it
///   may answer for a node. A change anywhere below changes the ancestor's
///   fold too, so no separate upward propagation is needed.
/// * `display: contents` children are lifted into their grandparent (the walk
///   recurses first, so grandchildren are already flattened), which lets the
///   engine lay out a single box tree.
///
/// Children are visited before the node itself.
pub(crate) fn prepare_pass(node: &mut crate::LayoutNode) -> PassPrep {
    let mut prep = PassPrep {
        flattened: false,
        positioned: node.style.position.kind != crate::Position::Static,
        has_floats: node.style.float != crate::Float::None,
    };
    let mut has_contents_child = false;
    // Folded over the children as they are *before* any `display: contents`
    // node is lifted below, so that the value recomputed next pass (on the
    // restored tree) matches this one.
    let mut fold = mix(VERSION_SEED, node.style_version());

    for child in &mut node.children {
        match child {
            crate::LayoutChild::Node(child_node) => {
                let child_prep = prepare_pass(child_node);
                // The child's identity goes into the fold as well: two
                // siblings whose subtrees fold to the same value are only told
                // apart by which node they are, and swapping them does change
                // the parent's layout. A node keeps its address across passes,
                // and a replaced node has a different one, so this stays
                // stable for an untouched tree and never hides a replacement.
                let identity = child_node.as_ref() as *const crate::LayoutNode as u64;
                fold = mix(fold, child_node.subtree_version ^ identity);
                prep.flattened |= child_prep.flattened;
                prep.positioned |= child_prep.positioned;
                prep.has_floats |= child_prep.has_floats;
                has_contents_child |= child_node.style.display == crate::Display::Contents;
            }
            crate::LayoutChild::Custom(child) => {
                has_contents_child |= child.style().display == crate::Display::Contents;
                prep.has_floats |= child.style().float != crate::Float::None;
            }
            crate::LayoutChild::Fragment(fragment) => {
                // Hash inputs only: placement is an output of layout.
                match fragment.node {
                    crate::ItemFragment::Fragment(size) => {
                        fold = mix(fold, 0x4652_4147);
                        fold = mix(fold, size.width.to_bits() as u64);
                        fold = mix(fold, size.height.to_bits() as u64);
                    }
                    crate::ItemFragment::LineBreak => fold = mix(fold, 0x4252_4541_4b),
                }
            }
        }
    }

    // The fold covers this node's style version and every child's fold, so a
    // change anywhere below reaches this node. Direct edits of the public
    // `children` vector are covered too: adding, removing or reordering
    // children changes the fold even when no style was touched, and a node
    // that was never laid out carries the fold 0 that no live subtree produces
    // (`mix` is seeded with a constant and never returns 0 for it).
    node.subtree_dirty = fold != node.subtree_version;
    node.subtree_version = fold;

    if !has_contents_child {
        // Keep this node's children as-is; deeper nodes were handled by the
        // recursion above. Clears any stale entries from a previous pass.
        node.flatten_restore.clear();
        return prep;
    }

    let mut new_children = Vec::with_capacity(node.children.len());
    let mut restore = Vec::with_capacity(node.children.len());

    for child in std::mem::take(&mut node.children) {
        match child {
            crate::LayoutChild::Node(mut child) => {
                if child.style.display == crate::Display::Contents {
                    child.layout_box = crate::LayoutBox::None;
                    let child_count = child.children.len();
                    new_children.append(&mut child.children);
                    restore.push(crate::RestoreEntry::Contents {
                        shell: child,
                        child_count,
                    });
                } else {
                    new_children.push(crate::LayoutChild::Node(child));
                    restore.push(crate::RestoreEntry::Direct);
                }
            }
            crate::LayoutChild::Custom(c) if c.style().display == crate::Display::Contents => {
                restore.push(crate::RestoreEntry::CustomContents { shell: c });
            }
            other => {
                new_children.push(other);
                restore.push(crate::RestoreEntry::Direct);
            }
        }
    }

    node.children = new_children;
    node.flatten_restore = restore;
    prep.flattened = true;
    prep
}

/// Seed for the per-node fold that tracks changes through a subtree.
const VERSION_SEED: u64 = 0x9E37_79B9_7F4A_7C15;

/// Folds one value into a running per-node fold.
///
/// Order sensitive and cheap (one rotate, xor and multiply), which is all the
/// dirty tracking needs: it is never compared between different nodes, only
/// against the same node's previous fold.
#[inline]
fn mix(fold: u64, value: u64) -> u64 {
    (fold.rotate_left(5) ^ value).wrapping_mul(0x51_7c_c1_b7_27_22_0a_95)
}

// Preserve the distinction between an indefinite size and a definite zero.
fn optional_length_bits(value: Option<f32>) -> u64 {
    value.map_or(0, |value| (1_u64 << 32) | u64::from(value.to_bits()))
}

pub(crate) fn make_layout_key(
    ctx: &crate::engine::InternalLayoutContext,
    engine: &crate::LayoutEngine,
) -> u64 {
    let mut key: u64 = 0xcbf29ce484222325;

    // Mix each field before adding the next so equal inputs do not cancel
    // and swapping dimensions does not produce the same key.
    key = mix(key, optional_length_bits(ctx.containing_block_width));
    key = mix(key, optional_length_bits(ctx.containing_block_height));
    key = mix(key, optional_length_bits(ctx.available_width));
    // A border-box size assigned by the parent (flex sizing, stretch) is not
    // implied by the containing block, so it invalidates on its own.
    key = mix(key, optional_length_bits(ctx.parent_assigned_border_width));
    key = mix(key, optional_length_bits(ctx.parent_assigned_border_height));
    // Inline placement starts the box at the line's position, and the cached
    // box carries absolute coordinates.
    key = mix(key, ctx.start_pos.0.to_bits() as u64);
    key = mix(key, ctx.start_pos.1.to_bits() as u64);
    // Float-aware wrapping depends on the obstacle rectangles, which are not
    // part of the key; a box laid out beside floats is not reused for another
    // context.
    key = mix(key, ctx.space.is_some() as u64);
    key = mix(key, engine.viewport_width.to_bits() as u64);
    key = mix(key, engine.viewport_height.to_bits() as u64);
    key = key.wrapping_mul(0x9E3779B97F4A7C15);

    key
}
