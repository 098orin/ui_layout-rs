//! `aspect-ratio` derives the axis a box leaves `auto`.

use ui_layout::*;

fn px(value: f32) -> LengthOrAuto {
    LengthOrAuto::Length(Length::Px(value))
}

fn styled(width: Option<f32>, height: Option<f32>, ratio: Option<f32>) -> Style {
    Style {
        size: SizeStyle {
            width: width.map(px).unwrap_or(LengthOrAuto::Auto),
            height: height.map(px).unwrap_or(LengthOrAuto::Auto),
            ..Default::default()
        },
        aspect_ratio: ratio.map(AspectRatio::new),
        ..Default::default()
    }
}

fn root_with(children: Vec<LayoutNode>) -> LayoutNode {
    LayoutNode::with_children(Style::default(), children)
}

fn flex_row(width: f32, height: f32, children: Vec<LayoutNode>) -> LayoutNode {
    LayoutNode::with_children(
        Style {
            display: Display::OutsideInner {
                outer: OuterDisplay::Block,
                inner: InnerDisplay::Flex,
            },
            size: SizeStyle {
                width: px(width),
                height: px(height),
                ..Default::default()
            },
            flex_direction: FlexDirection::Row,
            ..Default::default()
        },
        children,
    )
}

fn flex_column(width: f32, height: f32, children: Vec<LayoutNode>) -> LayoutNode {
    let mut root = flex_row(width, height, children);
    root.style_mut().flex_direction = FlexDirection::Column;
    root
}

fn grid(width: f32, columns: Vec<GridTrack>, children: Vec<LayoutNode>) -> LayoutNode {
    LayoutNode::with_children(
        Style {
            display: Display::OutsideInner {
                outer: OuterDisplay::Block,
                inner: InnerDisplay::Grid,
            },
            size: SizeStyle {
                width: px(width),
                ..Default::default()
            },
            grid_template_columns: columns,
            ..Default::default()
        },
        children,
    )
}

fn child(root: &LayoutNode, index: usize) -> &LayoutNode {
    root.children[index].node().expect("expected node child")
}

fn border_box(node: &LayoutNode) -> (f32, f32) {
    (node.layout_box.width_box(), node.layout_box.height_box())
}

#[test]
fn width_and_ratio_derive_height() {
    let mut root = root_with(vec![LayoutNode::new(styled(None, None, None))]);
    root.children[0].node_mut().unwrap().style_mut().size.width = px(100.0);
    root.children[0]
        .node_mut()
        .unwrap()
        .style_mut()
        .aspect_ratio = Some(AspectRatio::new(2.0));

    LayoutEngine::layout(&mut root, 400.0, 600.0);

    assert_eq!(border_box(child(&root, 0)), (100.0, 50.0));
    // `auto` height of the parent is driven by the derived child height.
    assert_eq!(border_box(&root).1, 50.0);
}

#[test]
fn height_and_ratio_derive_width_instead_of_stretching() {
    let mut root = root_with(vec![LayoutNode::new(styled(None, Some(40.0), Some(2.0)))]);

    LayoutEngine::layout(&mut root, 400.0, 600.0);

    // A block-level `auto` width would otherwise fill the 400px containing
    // block; the ratio wins over the stretch.
    assert_eq!(border_box(child(&root, 0)), (80.0, 40.0));
}

#[test]
fn two_specified_axes_ignore_the_ratio() {
    let mut root = root_with(vec![LayoutNode::new(styled(
        Some(100.0),
        Some(30.0),
        Some(2.0),
    ))]);

    LayoutEngine::layout(&mut root, 400.0, 600.0);

    assert_eq!(border_box(child(&root, 0)), (100.0, 30.0));
}

#[test]
fn an_auto_box_derives_its_height_from_the_stretched_width() {
    let mut root = root_with(vec![LayoutNode::new(styled(None, None, Some(2.0)))]);

    LayoutEngine::layout(&mut root, 400.0, 600.0);

    // A block-level `auto` width stretches to the containing block first, and
    // the ratio then determines the height (browsers render this box 400x200).
    assert_eq!(border_box(child(&root, 0)), (400.0, 200.0));
    assert_eq!(border_box(&root).1, 200.0);
}

#[test]
fn invalid_ratios_are_ignored() {
    for ratio in [0.0, -2.0, f32::INFINITY, f32::NAN] {
        let mut root = root_with(vec![LayoutNode::new(styled(
            Some(100.0),
            None,
            Some(ratio),
        ))]);

        LayoutEngine::layout(&mut root, 400.0, 600.0);

        assert_eq!(
            border_box(child(&root, 0)),
            (100.0, 0.0),
            "ratio {ratio} must not derive a height"
        );
    }
}

#[test]
fn border_box_sizes_derive_from_the_content_box() {
    let style = Style {
        size: SizeStyle {
            width: px(100.0),
            ..Default::default()
        },
        box_sizing: BoxSizing::BorderBox,
        spacing: Spacing {
            padding_left: Length::Px(10.0),
            padding_right: Length::Px(10.0),
            padding_top: Length::Px(10.0),
            padding_bottom: Length::Px(10.0),
            ..Default::default()
        },
        aspect_ratio: Some(AspectRatio::new(2.0)),
        ..Default::default()
    };
    let mut root = root_with(vec![LayoutNode::new(style)]);

    LayoutEngine::layout(&mut root, 400.0, 600.0);

    // Content box 80x40, plus 10px of padding on each side.
    assert_eq!(border_box(child(&root, 0)), (100.0, 60.0));
}

#[test]
fn max_height_clamps_the_derived_height() {
    let style = Style {
        size: SizeStyle {
            width: px(100.0),
            max_height: px(30.0),
            ..Default::default()
        },
        aspect_ratio: Some(AspectRatio::new(2.0)),
        ..Default::default()
    };
    let mut root = root_with(vec![LayoutNode::new(style)]);

    LayoutEngine::layout(&mut root, 400.0, 600.0);

    assert_eq!(border_box(child(&root, 0)), (100.0, 30.0));
}

// --- sizes assigned by a flex / grid parent ---

#[test]
fn flex_row_stretch_wins_over_the_ratio() {
    let mut root = flex_row(
        400.0,
        300.0,
        vec![LayoutNode::new(styled(Some(100.0), None, Some(2.0)))],
    );

    LayoutEngine::layout(&mut root, 800.0, 600.0);

    // The default `align-self: stretch` gives the item a definite 300px cross
    // size, so the ratio (which would derive 50px) does not apply.
    assert_eq!(border_box(child(&root, 0)), (100.0, 300.0));
}

#[test]
fn flex_column_derives_the_cross_size_from_the_flexed_main_size() {
    let mut item = styled(None, Some(100.0), Some(2.0));
    item.item_style.align_self = Some(AlignItems::Start);
    let mut root = flex_column(400.0, 300.0, vec![LayoutNode::new(item)]);

    LayoutEngine::layout(&mut root, 800.0, 600.0);

    assert_eq!(border_box(child(&root, 0)), (200.0, 100.0));
}

#[test]
fn grid_derives_the_inline_size_from_the_track_width() {
    let mut item = styled(None, None, Some(2.0));
    item.item_style.align_self = Some(AlignItems::Start);
    let mut root = grid(
        300.0,
        vec![GridTrack::Breadth(px(120.0))],
        vec![LayoutNode::new(item)],
    );

    LayoutEngine::layout(&mut root, 800.0, 600.0);

    // The item stretches to the 120px track (the default `justify-self`), so
    // the ratio derives 60px of height, which also sizes the auto row.
    assert_eq!(border_box(child(&root, 0)), (120.0, 60.0));
    assert_eq!(border_box(&root).1, 60.0);
}

#[test]
fn grid_stretch_wins_over_the_ratio() {
    let mut root = grid(
        300.0,
        vec![GridTrack::Breadth(px(120.0))],
        vec![LayoutNode::new(styled(None, None, Some(2.0)))],
    );
    root.style_mut().grid_template_rows = vec![GridTrack::Breadth(px(50.0))];

    LayoutEngine::layout(&mut root, 800.0, 600.0);

    // Stretched on both axes: 120x50, not the 120x60 the ratio implies.
    assert_eq!(border_box(child(&root, 0)), (120.0, 50.0));
}

#[test]
fn a_size_assigned_by_the_parent_rederives_the_ratio() {
    let mut item = styled(None, None, Some(2.0));
    item.item_style.flex_grow = 1.0;
    item.item_style.align_self = Some(AlignItems::Start);
    let mut root = flex_row(400.0, 300.0, vec![LayoutNode::new(item)]);

    LayoutEngine::layout(&mut root, 800.0, 600.0);
    assert_eq!(border_box(child(&root, 0)), (400.0, 200.0));

    // The parent hands the item a different main size, so the derived cross
    // size must follow even though the item's own style did not change.
    root.style_mut().size.width = px(200.0);

    LayoutEngine::layout(&mut root, 800.0, 600.0);
    assert_eq!(border_box(child(&root, 0)), (200.0, 100.0));
}

#[test]
fn changing_the_ratio_relayouts() {
    let mut root = root_with(vec![LayoutNode::new(styled(Some(100.0), None, None))]);

    LayoutEngine::layout(&mut root, 400.0, 600.0);
    assert_eq!(border_box(child(&root, 0)), (100.0, 0.0));

    root.children[0]
        .node_mut()
        .unwrap()
        .style_mut()
        .aspect_ratio = Some(AspectRatio::new(2.0));

    LayoutEngine::layout(&mut root, 400.0, 600.0);
    assert_eq!(border_box(child(&root, 0)), (100.0, 50.0));
}
