//! The layout cache must never hide a change to a node's style or to the size
//! its parent assigns to it.

use ui_layout::*;

fn px(value: f32) -> LengthOrAuto {
    LengthOrAuto::Length(Length::Px(value))
}

#[test]
fn viewport_height_change_updates_percentage_height() {
    let make_root = || {
        LayoutNode::with_children(
            Style {
                size: SizeStyle {
                    width: px(200.0),
                    height: Length::Percent(50.0).into(),
                    ..Default::default()
                },
                ..Default::default()
            },
            [LayoutNode::new(sized(Some(10.0), Some(10.0)))],
        )
    };
    let mut root = make_root();
    LayoutEngine::layout(&mut root, 800.0, 600.0);
    assert_eq!(root.layout_box.height_box(), 300.0);
    LayoutEngine::layout(&mut root, 800.0, 400.0);
    let mut fresh = make_root();
    LayoutEngine::layout(&mut fresh, 800.0, 400.0);
    assert_eq!(fresh.layout_box.height_box(), 200.0);
    assert_eq!(root.layout_box.height_box(), fresh.layout_box.height_box());
}

#[test]
fn changing_a_fragment_invalidates_ancestor_caches() {
    let inner = LayoutNode::with_children(
        Style {
            line_height: Length::Px(20.0),
            ..sized(Some(200.0), None)
        },
        [
            ItemFragment::Fragment(Fragment {
                width: 20.0,
                height: 20.0,
            }),
            ItemFragment::Fragment(Fragment {
                width: 120.0,
                height: 20.0,
            }),
        ],
    );
    let mut root = LayoutNode::with_children(sized(Some(200.0), None), [inner]);
    LayoutEngine::layout(&mut root, 800.0, 600.0);
    LayoutEngine::layout(&mut root, 800.0, 600.0);
    let before = root.layout_box.height_box();
    child_mut(&mut root, 0).children[0]
        .fragment_mut()
        .unwrap()
        .node = ItemFragment::Fragment(Fragment {
        width: 120.0,
        height: 20.0,
    });
    LayoutEngine::layout(&mut root, 800.0, 600.0);
    assert!(root.layout_box.height_box() > before);
}

fn sized(width: Option<f32>, height: Option<f32>) -> Style {
    Style {
        size: SizeStyle {
            width: width.map(px).unwrap_or(LengthOrAuto::Auto),
            height: height.map(px).unwrap_or(LengthOrAuto::Auto),
            ..Default::default()
        },
        ..Default::default()
    }
}

fn child_mut(root: &mut LayoutNode, index: usize) -> &mut LayoutNode {
    root.children[index]
        .node_mut()
        .expect("expected node child")
}

#[test]
fn a_style_change_is_not_hidden_by_the_cache() {
    let child = LayoutNode::new(sized(Some(50.0), Some(20.0)));
    let mut root = LayoutNode::with_children(sized(Some(200.0), None), vec![child]);

    LayoutEngine::layout(&mut root, 800.0, 600.0);
    assert_eq!(root.layout_box.height_box(), 20.0);

    child_mut(&mut root, 0).style_mut().size.height = px(60.0);

    LayoutEngine::layout(&mut root, 800.0, 600.0);
    assert_eq!(root.layout_box.height_box(), 60.0);
}

#[test]
fn an_assigned_size_change_invalidates_the_cache() {
    let item = LayoutNode::new(sized(None, None));
    let mut root = LayoutNode::with_children(
        Style {
            display: Display::parse("flex").unwrap(),
            align_items: AlignItems::Stretch,
            size: SizeStyle {
                width: px(200.0),
                height: px(100.0),
                ..Default::default()
            },
            ..Default::default()
        },
        vec![item],
    );

    LayoutEngine::layout(&mut root, 800.0, 600.0);
    assert_eq!(child_mut(&mut root, 0).layout_box.height_box(), 100.0);

    // The same child is now laid out against a smaller assigned cross size.
    root.style_mut().size.height = px(40.0);

    LayoutEngine::layout(&mut root, 800.0, 600.0);
    assert_eq!(child_mut(&mut root, 0).layout_box.height_box(), 40.0);
}

fn collect_boxes(node: &LayoutNode, out: &mut Vec<(f32, f32, f32, f32)>) {
    for model in node.layout_box.iter() {
        let rect = model.border_box;
        out.push((rect.x, rect.y, rect.width, rect.height));
    }
    for child in &node.children {
        if let Some(node) = child.node() {
            collect_boxes(node, out);
        }
    }
}

#[test]
fn a_cached_layout_matches_a_fresh_one() {
    let item = LayoutNode::new(sized(Some(60.0), Some(30.0)));
    let inner = LayoutNode::with_children(
        Style {
            display: Display::parse("flex").unwrap(),
            flex_wrap: FlexWrap::Wrap,
            column_gap: px(5.0),
            row_gap: px(7.0),
            size: SizeStyle {
                width: px(100.0),
                ..Default::default()
            },
            ..Default::default()
        },
        vec![
            LayoutNode::new(sized(Some(60.0), Some(30.0))),
            LayoutNode::new(sized(Some(60.0), Some(30.0))),
            item,
        ],
    );
    let mut root = LayoutNode::with_children(sized(Some(300.0), None), vec![inner]);

    LayoutEngine::layout(&mut root, 800.0, 600.0);
    let mut first = Vec::new();
    collect_boxes(&root, &mut first);

    // The second pass reuses cached boxes; every geometry must be identical.
    LayoutEngine::layout(&mut root, 800.0, 600.0);
    let mut second = Vec::new();
    collect_boxes(&root, &mut second);

    assert_eq!(first, second);
    assert!(!first.is_empty());
}

#[test]
fn a_newly_built_child_invalidates_the_cache_without_an_explicit_mark() {
    let mut root = LayoutNode::with_children(
        sized(Some(200.0), None),
        vec![LayoutNode::new(sized(Some(50.0), Some(20.0)))],
    );

    LayoutEngine::layout(&mut root, 800.0, 600.0);
    assert_eq!(root.layout_box.height_box(), 20.0);

    // Appending a child changes the parent's subtree, which the version fold
    // picks up even though the parent's own style is untouched.
    root.children.push(LayoutChild::from(LayoutNode::new(sized(
        Some(50.0),
        Some(35.0),
    ))));

    LayoutEngine::layout(&mut root, 800.0, 600.0);
    assert_eq!(root.layout_box.height_box(), 55.0);
}

#[test]
fn a_style_change_after_a_cached_pass_is_not_hidden() {
    let mut root = LayoutNode::with_children(
        sized(Some(200.0), None),
        vec![
            LayoutNode::new(sized(Some(50.0), Some(20.0))),
            LayoutNode::new(sized(Some(50.0), Some(30.0))),
        ],
    );

    LayoutEngine::layout(&mut root, 800.0, 600.0);
    assert_eq!(root.layout_box.height_box(), 50.0);

    // A second pass with nothing changed is served from the cache; the change
    // below is the third pass, which a cache keyed on the previous pass's
    // state rather than on the node's state could miss.
    LayoutEngine::layout(&mut root, 800.0, 600.0);
    assert_eq!(root.layout_box.height_box(), 50.0);

    child_mut(&mut root, 1).style_mut().size.height = px(70.0);

    LayoutEngine::layout(&mut root, 800.0, 600.0);
    assert_eq!(root.layout_box.height_box(), 90.0);
    assert_eq!(child_mut(&mut root, 1).layout_box.height_box(), 70.0);
}

#[test]
fn a_deep_style_change_after_a_cached_pass_is_not_hidden() {
    let leaf = LayoutNode::new(sized(Some(40.0), Some(10.0)));
    let inner = LayoutNode::with_children(sized(None, None), vec![leaf]);
    let mut root = LayoutNode::with_children(sized(Some(200.0), None), vec![inner]);

    LayoutEngine::layout(&mut root, 800.0, 600.0);
    LayoutEngine::layout(&mut root, 800.0, 600.0);
    assert_eq!(root.layout_box.height_box(), 10.0);

    let leaf = root.children[0]
        .node_mut()
        .and_then(|inner| inner.children[0].node_mut())
        .expect("expected leaf");
    leaf.style_mut().size.height = px(25.0);

    LayoutEngine::layout(&mut root, 800.0, 600.0);
    assert_eq!(root.layout_box.height_box(), 25.0);
}

#[test]
fn removing_a_child_directly_invalidates_the_cache() {
    let mut root = LayoutNode::with_children(
        sized(Some(200.0), None),
        vec![
            LayoutNode::new(sized(Some(50.0), Some(20.0))),
            LayoutNode::new(sized(Some(50.0), Some(30.0))),
        ],
    );

    LayoutEngine::layout(&mut root, 800.0, 600.0);
    LayoutEngine::layout(&mut root, 800.0, 600.0);
    assert_eq!(root.layout_box.height_box(), 50.0);

    // Same parent style, same children: only the count and the fold change.
    root.children.remove(1);

    LayoutEngine::layout(&mut root, 800.0, 600.0);
    assert_eq!(root.layout_box.height_box(), 20.0);
}

#[test]
fn reordering_children_directly_invalidates_the_cache() {
    let mut root = LayoutNode::with_children(
        sized(Some(200.0), None),
        vec![
            LayoutNode::new(sized(Some(50.0), Some(20.0))),
            LayoutNode::new(sized(Some(50.0), Some(30.0))),
        ],
    );

    LayoutEngine::layout(&mut root, 800.0, 600.0);
    LayoutEngine::layout(&mut root, 800.0, 600.0);
    assert_eq!(child_mut(&mut root, 0).layout_box.height_box(), 20.0);

    // The parent's height is unchanged by a swap, so only the child order in
    // the fold reveals it.
    root.children.swap(0, 1);

    LayoutEngine::layout(&mut root, 800.0, 600.0);
    assert_eq!(child_mut(&mut root, 0).layout_box.height_box(), 30.0);
    assert_eq!(child_mut(&mut root, 1).layout_box.height_box(), 20.0);
    let second_y = child_mut(&mut root, 1)
        .layout_box
        .iter()
        .next()
        .expect("expected a box")
        .border_box
        .y;
    assert_eq!(second_y, 30.0);
}

#[test]
fn clearing_a_style_change_restores_the_cached_result() {
    let mut root = LayoutNode::with_children(
        sized(Some(200.0), None),
        vec![LayoutNode::new(sized(Some(50.0), Some(20.0)))],
    );

    LayoutEngine::layout(&mut root, 800.0, 600.0);
    let baseline = root.layout_box.height_box();

    child_mut(&mut root, 0).style_mut().size.height = px(70.0);
    LayoutEngine::layout(&mut root, 800.0, 600.0);
    assert_eq!(root.layout_box.height_box(), 70.0);

    // Back to the original style: the result must match the first pass again.
    child_mut(&mut root, 0).style_mut().size.height = px(20.0);
    LayoutEngine::layout(&mut root, 800.0, 600.0);
    assert_eq!(root.layout_box.height_box(), baseline);
}
