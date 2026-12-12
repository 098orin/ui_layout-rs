mod common;
use common::*;
use ui_layout::*;

// --- Flex grow ---

#[test]
fn flex_row_grow() {
    let child1 = LayoutNode::new(Style {
        item_style: ItemStyle {
            flex_grow: 1.0,
            ..Default::default()
        },
        ..Default::default()
    });

    let child2 = LayoutNode::new(Style {
        item_style: ItemStyle {
            flex_grow: 1.0,
            ..Default::default()
        },
        ..Default::default()
    });

    let mut root = LayoutNode::with_children(
        flex_container(300.0, 50.0, FlexDirection::Row),
        [child1, child2],
    );

    LayoutEngine::layout(&mut root, 800.0, 600.0);

    assert_eq!(block_box(node(&root, 0)).content_box.width, 150.0);
    assert_eq!(block_box(node(&root, 1)).content_box.width, 150.0);
}

#[test]
fn flex_grow_with_explicit_width() {
    let child1 = LayoutNode::new(Style {
        size: SizeStyle {
            width: LengthOrAuto::Length(Length::Px(100.0)),
            ..Default::default()
        },
        item_style: ItemStyle {
            flex_grow: 1.0,
            ..Default::default()
        },
        ..Default::default()
    });

    let child2 = LayoutNode::new(Style {
        size: SizeStyle {
            width: LengthOrAuto::Length(Length::Px(50.0)),
            ..Default::default()
        },
        item_style: ItemStyle {
            flex_grow: 1.0,
            ..Default::default()
        },
        ..Default::default()
    });

    let mut root = LayoutNode::with_children(
        flex_container(300.0, 50.0, FlexDirection::Row),
        [child1, child2],
    );

    LayoutEngine::layout(&mut root, 800.0, 600.0);

    assert!(approx_eq(
        block_box(node(&root, 0)).content_box.width,
        175.0
    ));
    assert!(approx_eq(
        block_box(node(&root, 1)).content_box.width,
        125.0
    ));
}

#[test]
fn flex_shrink_with_explicit_width() {
    let child1 = LayoutNode::new(Style {
        size: SizeStyle {
            width: LengthOrAuto::Length(Length::Px(200.0)),
            ..Default::default()
        },
        item_style: ItemStyle {
            flex_shrink: 1.0,
            ..Default::default()
        },
        ..Default::default()
    });

    let child2 = LayoutNode::new(Style {
        size: SizeStyle {
            width: LengthOrAuto::Length(Length::Px(150.0)),
            ..Default::default()
        },
        item_style: ItemStyle {
            flex_shrink: 1.0,
            ..Default::default()
        },
        ..Default::default()
    });

    let mut root = LayoutNode::with_children(
        flex_container(210.0, 50.0, FlexDirection::Row),
        [child1, child2],
    );

    LayoutEngine::layout(&mut root, 800.0, 600.0);

    assert!(approx_eq(
        block_box(node(&root, 0)).content_box.width,
        120.0
    ));
    assert!(approx_eq(block_box(node(&root, 1)).content_box.width, 90.0));
}

// --- Flex basis ---

#[test]
fn flex_basis_grow_simple() {
    let child = LayoutNode::new(Style {
        item_style: ItemStyle {
            flex_basis: LengthOrAuto::Length(Length::Px(100.0)),
            flex_grow: 1.0,
            ..Default::default()
        },
        ..Default::default()
    });

    let mut root =
        LayoutNode::with_children(flex_container(300.0, 50.0, FlexDirection::Row), [child]);

    LayoutEngine::layout(&mut root, 800.0, 600.0);

    assert_eq!(block_box(node(&root, 0)).border_box.width, 300.0);
}

#[test]
fn flex_with_percentage_basis() {
    let child1 = LayoutNode::new(Style {
        item_style: ItemStyle {
            flex_basis: LengthOrAuto::Length(Length::Percent(30.0)),
            flex_grow: 0.0,
            ..Default::default()
        },
        ..Default::default()
    });

    let child2 = LayoutNode::new(Style {
        item_style: ItemStyle {
            flex_basis: LengthOrAuto::Length(Length::Percent(20.0)),
            flex_grow: 0.0,
            ..Default::default()
        },
        ..Default::default()
    });

    let mut root = LayoutNode::with_children(
        flex_container(300.0, 50.0, FlexDirection::Row),
        [child1, child2],
    );

    LayoutEngine::layout(&mut root, 800.0, 600.0);

    assert_eq!(block_box(node(&root, 0)).content_box.width, 90.0);
    assert_eq!(block_box(node(&root, 1)).content_box.width, 60.0);
}

// --- Column direction ---

#[test]
fn flex_column_layout() {
    let child1 = LayoutNode::new(Style {
        size: SizeStyle {
            height: LengthOrAuto::Length(Length::Px(40.0)),
            ..Default::default()
        },
        ..Default::default()
    });

    let child2 = LayoutNode::new(Style {
        item_style: ItemStyle {
            flex_grow: 1.0,
            ..Default::default()
        },
        ..Default::default()
    });

    let child3 = LayoutNode::new(Style {
        size: SizeStyle {
            height: LengthOrAuto::Length(Length::Px(30.0)),
            ..Default::default()
        },
        ..Default::default()
    });

    let mut root = LayoutNode::with_children(
        flex_container(200.0, 150.0, FlexDirection::Column),
        [child1, child2, child3],
    );

    LayoutEngine::layout(&mut root, 800.0, 600.0);

    assert_eq!(block_box(node(&root, 0)).content_box.height, 40.0);
    assert_eq!(block_box(node(&root, 0)).content_box.width, 200.0);
    assert_eq!(block_box(node(&root, 1)).content_box.height, 80.0);
    assert_eq!(block_box(node(&root, 1)).content_box.width, 200.0);
    assert_eq!(block_box(node(&root, 2)).content_box.height, 30.0);
    assert_eq!(block_box(node(&root, 2)).content_box.width, 200.0);
}

#[test]
fn flex_column_grow_with_explicit_height() {
    let child1 = LayoutNode::new(Style {
        size: SizeStyle {
            height: LengthOrAuto::Length(Length::Px(30.0)),
            ..Default::default()
        },
        item_style: ItemStyle {
            flex_grow: 1.0,
            ..Default::default()
        },
        ..Default::default()
    });

    let child2 = LayoutNode::new(Style {
        size: SizeStyle {
            height: LengthOrAuto::Length(Length::Px(20.0)),
            ..Default::default()
        },
        item_style: ItemStyle {
            flex_grow: 2.0,
            ..Default::default()
        },
        ..Default::default()
    });

    let mut root = LayoutNode::with_children(
        flex_container(100.0, 200.0, FlexDirection::Column),
        [child1, child2],
    );

    LayoutEngine::layout(&mut root, 800.0, 600.0);

    assert!(approx_eq(
        block_box(node(&root, 0)).content_box.height,
        80.0
    ));
    assert!(approx_eq(
        block_box(node(&root, 1)).content_box.height,
        120.0
    ));
}

// --- Gap ---

#[test]
fn flex_gap_affects_children_box() {
    let child1 = LayoutNode::new(Style {
        size: SizeStyle {
            width: LengthOrAuto::Length(Length::Px(15.0)),
            height: LengthOrAuto::Length(Length::Px(50.0)),
            ..Default::default()
        },
        ..Default::default()
    });

    let child2 = LayoutNode::new(Style {
        size: SizeStyle {
            width: LengthOrAuto::Length(Length::Px(10.0)),
            height: LengthOrAuto::Length(Length::Px(30.0)),
            ..Default::default()
        },
        ..Default::default()
    });

    let mut root = LayoutNode::with_children(
        Style {
            display: Display::OutsideInner {
                outer: OuterDisplay::Block,
                inner: InnerDisplay::Flex,
            },
            size: SizeStyle {
                width: LengthOrAuto::Length(Length::Px(200.0)),
                height: LengthOrAuto::Length(Length::Px(50.0)),
                ..Default::default()
            },
            flex_direction: FlexDirection::Row,
            column_gap: LengthOrAuto::Length(Length::Px(20.0)),
            ..Default::default()
        },
        [child1, child2],
    );

    LayoutEngine::layout(&mut root, 800.0, 600.0);

    assert_eq!(block_box(&root).children_box.width, 15.0 + 10.0 + 20.0);
    assert_eq!(
        block_box(node(&root, 1)).border_box.x,
        block_box(node(&root, 0)).border_box.width + 20.0
    );
}

// --- Align items ---

#[test]
fn flex_align_items_stretch() {
    let child = LayoutNode::new(Style {
        size: SizeStyle {
            height: LengthOrAuto::Auto,
            ..Default::default()
        },
        ..Default::default()
    });

    let mut root = LayoutNode::with_children(
        Style {
            display: Display::OutsideInner {
                outer: OuterDisplay::Block,
                inner: InnerDisplay::Flex,
            },
            size: SizeStyle {
                width: LengthOrAuto::Length(Length::Px(100.0)),
                height: LengthOrAuto::Length(Length::Px(80.0)),
                ..Default::default()
            },
            flex_direction: FlexDirection::Row,
            align_items: AlignItems::Stretch,
            ..Default::default()
        },
        [child],
    );

    LayoutEngine::layout(&mut root, 800.0, 600.0);

    assert_eq!(block_box(node(&root, 0)).content_box.height, 80.0);
}

#[test]
fn flex_align_self_start_and_end() {
    let child1 = LayoutNode::new(Style {
        size: SizeStyle {
            width: LengthOrAuto::Length(Length::Px(50.0)),
            height: LengthOrAuto::Length(Length::Px(30.0)),
            ..Default::default()
        },
        item_style: ItemStyle {
            align_self: Some(AlignItems::Start),
            ..Default::default()
        },
        ..Default::default()
    });

    let child2 = LayoutNode::new(Style {
        size: SizeStyle {
            width: LengthOrAuto::Length(Length::Px(40.0)),
            height: LengthOrAuto::Length(Length::Px(20.0)),
            ..Default::default()
        },
        item_style: ItemStyle {
            align_self: Some(AlignItems::End),
            ..Default::default()
        },
        ..Default::default()
    });

    let mut root = LayoutNode::with_children(
        Style {
            display: Display::OutsideInner {
                outer: OuterDisplay::Block,
                inner: InnerDisplay::Flex,
            },
            size: SizeStyle {
                width: LengthOrAuto::Length(Length::Px(300.0)),
                height: LengthOrAuto::Length(Length::Px(100.0)),
                ..Default::default()
            },
            flex_direction: FlexDirection::Row,
            ..Default::default()
        },
        [child1, child2],
    );

    LayoutEngine::layout(&mut root, 800.0, 600.0);

    assert_eq!(block_box(node(&root, 0)).border_box.y, 0.0);
    assert_eq!(block_box(node(&root, 1)).border_box.y, 80.0);
}

// --- Justify content ---

#[test]
fn flex_justify_content_space_evenly() {
    let child1 = LayoutNode::new(Style {
        size: SizeStyle {
            width: LengthOrAuto::Length(Length::Px(50.0)),
            ..Default::default()
        },
        ..Default::default()
    });

    let child2 = LayoutNode::new(Style {
        size: SizeStyle {
            width: LengthOrAuto::Length(Length::Px(60.0)),
            ..Default::default()
        },
        ..Default::default()
    });

    let child3 = LayoutNode::new(Style {
        size: SizeStyle {
            width: LengthOrAuto::Length(Length::Px(40.0)),
            ..Default::default()
        },
        ..Default::default()
    });

    let mut root = LayoutNode::with_children(
        Style {
            display: Display::OutsideInner {
                outer: OuterDisplay::Block,
                inner: InnerDisplay::Flex,
            },
            size: SizeStyle {
                width: LengthOrAuto::Length(Length::Px(300.0)),
                height: LengthOrAuto::Length(Length::Px(50.0)),
                ..Default::default()
            },
            justify_content: JustifyContent::SpaceEvenly,
            flex_direction: FlexDirection::Row,
            ..Default::default()
        },
        [child1, child2, child3],
    );

    LayoutEngine::layout(&mut root, 800.0, 600.0);

    assert!(approx_eq(block_box(node(&root, 0)).border_box.x, 37.5));
    assert!(approx_eq(block_box(node(&root, 1)).border_box.x, 125.0));
    assert!(approx_eq(block_box(node(&root, 2)).border_box.x, 222.5));
}

// --- Auto margins ---

#[test]
fn flex_auto_margins_override_justify_content() {
    let child1 = LayoutNode::new(Style {
        size: SizeStyle {
            width: LengthOrAuto::Length(Length::Px(50.0)),
            ..Default::default()
        },
        ..Default::default()
    });

    let child2 = LayoutNode::new(Style {
        size: SizeStyle {
            width: LengthOrAuto::Length(Length::Px(60.0)),
            ..Default::default()
        },
        spacing: Spacing {
            margin_left: LengthOrAuto::Auto,
            ..Default::default()
        },
        ..Default::default()
    });

    let mut root = LayoutNode::with_children(
        Style {
            display: Display::OutsideInner {
                outer: OuterDisplay::Block,
                inner: InnerDisplay::Flex,
            },
            size: SizeStyle {
                width: LengthOrAuto::Length(Length::Px(300.0)),
                height: LengthOrAuto::Length(Length::Px(50.0)),
                ..Default::default()
            },
            flex_direction: FlexDirection::Row,
            justify_content: JustifyContent::Center,
            ..Default::default()
        },
        [child1, child2],
    );

    LayoutEngine::layout(&mut root, 800.0, 600.0);

    assert_eq!(block_box(node(&root, 0)).border_box.x, 0.0);
}

// --- Nested flex ---

#[test]
fn nested_flex_containers() {
    let inner_flex = LayoutNode::with_children(
        Style {
            display: Display::OutsideInner {
                outer: OuterDisplay::Block,
                inner: InnerDisplay::Flex,
            },
            size: SizeStyle {
                width: LengthOrAuto::Length(Length::Px(120.0)),
                height: LengthOrAuto::Length(Length::Px(30.0)),
                ..Default::default()
            },
            flex_direction: FlexDirection::Row,
            ..Default::default()
        },
        [
            LayoutNode::new(Style {
                size: SizeStyle {
                    width: LengthOrAuto::Length(Length::Px(50.0)),
                    ..Default::default()
                },
                ..Default::default()
            }),
            LayoutNode::new(Style {
                size: SizeStyle {
                    width: LengthOrAuto::Length(Length::Px(70.0)),
                    ..Default::default()
                },
                ..Default::default()
            }),
        ],
    );

    let mut root = LayoutNode::with_children(
        Style {
            display: Display::OutsideInner {
                outer: OuterDisplay::Block,
                inner: InnerDisplay::Flex,
            },
            size: SizeStyle {
                width: LengthOrAuto::Length(Length::Px(250.0)),
                height: LengthOrAuto::Length(Length::Px(50.0)),
                ..Default::default()
            },
            flex_direction: FlexDirection::Row,
            ..Default::default()
        },
        [inner_flex],
    );

    LayoutEngine::layout(&mut root, 800.0, 600.0);

    assert_eq!(block_box(node(&root, 0)).border_box.x, 0.0);
    assert_eq!(block_box(node(&root, 0)).content_box.width, 120.0);
    assert_eq!(block_box(node(node(&root, 0), 0)).content_box.width, 50.0);
    assert_eq!(block_box(node(node(&root, 0), 1)).content_box.width, 70.0);
}

// --- Min / max constraints ---

#[test]
fn flex_min_max_constraints() {
    let child1 = LayoutNode::new(Style {
        item_style: ItemStyle {
            flex_grow: 1.0,
            ..Default::default()
        },
        size: SizeStyle {
            min_width: LengthOrAuto::Length(Length::Px(80.0)),
            max_width: LengthOrAuto::Length(Length::Px(120.0)),
            ..Default::default()
        },
        ..Default::default()
    });

    let child2 = LayoutNode::new(Style {
        item_style: ItemStyle {
            flex_grow: 2.0,
            ..Default::default()
        },
        size: SizeStyle {
            min_width: LengthOrAuto::Length(Length::Px(60.0)),
            max_width: LengthOrAuto::Length(Length::Px(100.0)),
            ..Default::default()
        },
        ..Default::default()
    });

    let mut root = LayoutNode::with_children(
        flex_container(400.0, 50.0, FlexDirection::Row),
        [child1, child2],
    );

    LayoutEngine::layout(&mut root, 800.0, 600.0);

    let c1 = block_box(node(&root, 0));
    assert!(c1.content_box.width <= 120.0);
    assert!(c1.content_box.width >= 80.0);

    let c2 = block_box(node(&root, 1));
    assert!(c2.content_box.width <= 100.0);
    assert!(c2.content_box.width >= 60.0);
}

// --- Fragments in flex ---

#[test]
fn flex_row_places_fragments_and_nodes() {
    let trailing_node = LayoutNode::new(Style {
        size: SizeStyle {
            width: LengthOrAuto::Length(Length::Px(40.0)),
            height: LengthOrAuto::Length(Length::Px(20.0)),
            ..Default::default()
        },
        ..Default::default()
    });

    let mut root = LayoutNode::with_children(
        Style {
            display: Display::OutsideInner {
                outer: OuterDisplay::Block,
                inner: InnerDisplay::Flex,
            },
            size: SizeStyle {
                width: LengthOrAuto::Length(Length::Px(200.0)),
                height: LengthOrAuto::Length(Length::Px(40.0)),
                ..Default::default()
            },
            line_height: Length::Px(20.0),
            flex_direction: FlexDirection::Row,
            ..Default::default()
        },
        [
            LayoutChild::from(fragment(20.0, 10.0)),
            LayoutChild::from(fragment(30.0, 10.0)),
            LayoutChild::from(trailing_node),
        ],
    );

    LayoutEngine::layout(&mut root, 800.0, 600.0);

    assert_eq!(
        root.children[0].fragment().unwrap().placement.offset,
        (0.0, 0.0)
    );
    assert_eq!(
        root.children[1].fragment().unwrap().placement.offset,
        (20.0, 0.0)
    );
    assert_eq!(block_box(node(&root, 2)).border_box.x, 50.0);
}

#[test]
fn flex_row_with_only_fragments() {
    let mut root = LayoutNode::with_children(
        Style {
            display: Display::OutsideInner {
                outer: OuterDisplay::Block,
                inner: InnerDisplay::Flex,
            },
            size: SizeStyle {
                width: LengthOrAuto::Length(Length::Px(300.0)),
                height: LengthOrAuto::Length(Length::Px(50.0)),
                ..Default::default()
            },
            line_height: Length::Px(20.0),
            flex_direction: FlexDirection::Row,
            ..Default::default()
        },
        [
            LayoutChild::from(fragment(50.0, 10.0)),
            LayoutChild::from(fragment(70.0, 10.0)),
            LayoutChild::from(fragment(30.0, 10.0)),
        ],
    );

    LayoutEngine::layout(&mut root, 800.0, 600.0);

    assert_eq!(
        root.children[0].fragment().unwrap().placement.offset,
        (0.0, 0.0)
    );
    assert_eq!(
        root.children[1].fragment().unwrap().placement.offset,
        (50.0, 0.0)
    );
    assert_eq!(
        root.children[2].fragment().unwrap().placement.offset,
        (120.0, 0.0)
    );
}

#[test]
fn flex_column_with_only_fragments() {
    let mut root = LayoutNode::with_children(
        Style {
            display: Display::OutsideInner {
                outer: OuterDisplay::Block,
                inner: InnerDisplay::Flex,
            },
            size: SizeStyle {
                width: LengthOrAuto::Length(Length::Px(200.0)),
                height: LengthOrAuto::Length(Length::Px(200.0)),
                ..Default::default()
            },
            line_height: Length::Px(20.0),
            flex_direction: FlexDirection::Column,
            ..Default::default()
        },
        [
            LayoutChild::from(fragment(30.0, 40.0)),
            LayoutChild::from(fragment(30.0, 60.0)),
            LayoutChild::from(fragment(30.0, 30.0)),
        ],
    );

    LayoutEngine::layout(&mut root, 800.0, 600.0);

    // In a column, fragments within the single flex item flow left-to-right
    // since fragments are placed by flow_fragment_range (always horizontal).
    assert_eq!(
        root.children[0].fragment().unwrap().placement.offset,
        (0.0, 0.0)
    );
    assert_eq!(
        root.children[1].fragment().unwrap().placement.offset,
        (30.0, 0.0)
    );
    assert_eq!(
        root.children[2].fragment().unwrap().placement.offset,
        (60.0, 0.0)
    );
}

// --- Inline children in flex ---

#[test]
fn flex_row_with_inline_children() {
    let inline1 = LayoutNode::with_children(
        Style {
            display: Display::parse("inline").unwrap(),
            line_height: Length::Px(20.0),
            ..Default::default()
        },
        [fragment(40.0, 15.0)],
    );

    let inline2 = LayoutNode::with_children(
        Style {
            display: Display::parse("inline").unwrap(),
            line_height: Length::Px(20.0),
            ..Default::default()
        },
        [fragment(60.0, 15.0)],
    );

    let mut root = LayoutNode::with_children(
        Style {
            display: Display::OutsideInner {
                outer: OuterDisplay::Block,
                inner: InnerDisplay::Flex,
            },
            size: SizeStyle {
                width: LengthOrAuto::Length(Length::Px(300.0)),
                height: LengthOrAuto::Length(Length::Px(50.0)),
                ..Default::default()
            },
            flex_direction: FlexDirection::Row,
            ..Default::default()
        },
        [inline1, inline2],
    );

    LayoutEngine::layout(&mut root, 800.0, 600.0);

    assert_eq!(inline_box_model(node(&root, 0)).border_box.x, 0.0);
    assert_eq!(inline_box_model(node(&root, 1)).border_box.x, 40.0);
}

#[test]
fn flex_column_with_inline_children() {
    let inline1 = LayoutNode::with_children(
        Style {
            display: Display::parse("inline").unwrap(),
            line_height: Length::Px(20.0),
            ..Default::default()
        },
        [fragment(50.0, 30.0)],
    );

    let inline2 = LayoutNode::with_children(
        Style {
            display: Display::parse("inline").unwrap(),
            line_height: Length::Px(20.0),
            ..Default::default()
        },
        [fragment(50.0, 50.0)],
    );

    let mut root = LayoutNode::with_children(
        Style {
            display: Display::OutsideInner {
                outer: OuterDisplay::Block,
                inner: InnerDisplay::Flex,
            },
            size: SizeStyle {
                width: LengthOrAuto::Length(Length::Px(100.0)),
                height: LengthOrAuto::Length(Length::Px(200.0)),
                ..Default::default()
            },
            flex_direction: FlexDirection::Column,
            ..Default::default()
        },
        [inline1, inline2],
    );

    LayoutEngine::layout(&mut root, 800.0, 600.0);

    assert_eq!(inline_box_model(node(&root, 0)).border_box.y, 0.0);
    // Inline box height is determined by line_height (20px), not fragment height
    assert_eq!(inline_box_model(node(&root, 1)).border_box.y, 20.0);
}

// --- Mixed fragments and inline children ---

#[test]
fn flex_row_with_fragments_and_inline_children() {
    let inline_child = LayoutNode::with_children(
        Style {
            display: Display::parse("inline").unwrap(),
            line_height: Length::Px(20.0),
            ..Default::default()
        },
        [fragment(50.0, 15.0)],
    );

    let mut root = LayoutNode::with_children(
        Style {
            display: Display::OutsideInner {
                outer: OuterDisplay::Block,
                inner: InnerDisplay::Flex,
            },
            size: SizeStyle {
                width: LengthOrAuto::Length(Length::Px(300.0)),
                height: LengthOrAuto::Length(Length::Px(50.0)),
                ..Default::default()
            },
            line_height: Length::Px(20.0),
            flex_direction: FlexDirection::Row,
            ..Default::default()
        },
        [
            LayoutChild::from(fragment(30.0, 10.0)),
            LayoutChild::from(inline_child),
            LayoutChild::from(fragment(40.0, 10.0)),
        ],
    );

    LayoutEngine::layout(&mut root, 800.0, 600.0);

    assert_eq!(
        root.children[0].fragment().unwrap().placement.offset,
        (0.0, 0.0)
    );
    assert_eq!(inline_box_model(node(&root, 1)).border_box.x, 30.0);
    assert_eq!(
        root.children[2].fragment().unwrap().placement.offset,
        (80.0, 0.0)
    );
}

// --- Gap with fragments ---

#[test]
fn flex_gap_with_fragments() {
    let middle_node = LayoutNode::new(Style {
        size: SizeStyle {
            width: LengthOrAuto::Length(Length::Px(10.0)),
            height: LengthOrAuto::Length(Length::Px(20.0)),
            ..Default::default()
        },
        ..Default::default()
    });

    let mut root = LayoutNode::with_children(
        Style {
            display: Display::OutsideInner {
                outer: OuterDisplay::Block,
                inner: InnerDisplay::Flex,
            },
            size: SizeStyle {
                width: LengthOrAuto::Length(Length::Px(300.0)),
                height: LengthOrAuto::Length(Length::Px(40.0)),
                ..Default::default()
            },
            line_height: Length::Px(20.0),
            flex_direction: FlexDirection::Row,
            column_gap: LengthOrAuto::Length(Length::Px(15.0)),
            ..Default::default()
        },
        [
            LayoutChild::from(fragment(30.0, 10.0)),
            LayoutChild::from(fragment(20.0, 10.0)),
            LayoutChild::from(middle_node),
            LayoutChild::from(fragment(40.0, 10.0)),
        ],
    );

    LayoutEngine::layout(&mut root, 800.0, 600.0);

    assert_eq!(
        root.children[0].fragment().unwrap().placement.offset,
        (0.0, 0.0)
    );
    assert_eq!(
        root.children[1].fragment().unwrap().placement.offset,
        (30.0, 0.0)
    );
    // Gap of 15 between the fragment group and node
    assert_eq!(block_box(node(&root, 2)).border_box.x, 65.0);
    // Gap of 15 between node and second fragment group
    assert_eq!(
        root.children[3].fragment().unwrap().placement.offset,
        (90.0, 0.0)
    );
}

#[test]
fn flex_multiple_fragment_groups() {
    let middle_node = LayoutNode::new(Style {
        size: SizeStyle {
            width: LengthOrAuto::Length(Length::Px(50.0)),
            height: LengthOrAuto::Length(Length::Px(20.0)),
            ..Default::default()
        },
        ..Default::default()
    });

    let mut root = LayoutNode::with_children(
        Style {
            display: Display::OutsideInner {
                outer: OuterDisplay::Block,
                inner: InnerDisplay::Flex,
            },
            size: SizeStyle {
                width: LengthOrAuto::Length(Length::Px(300.0)),
                height: LengthOrAuto::Length(Length::Px(40.0)),
                ..Default::default()
            },
            line_height: Length::Px(20.0),
            flex_direction: FlexDirection::Row,
            ..Default::default()
        },
        [
            LayoutChild::from(fragment(20.0, 10.0)),
            LayoutChild::from(fragment(30.0, 10.0)),
            LayoutChild::from(middle_node),
            LayoutChild::from(fragment(40.0, 10.0)),
            LayoutChild::from(fragment(10.0, 10.0)),
        ],
    );

    LayoutEngine::layout(&mut root, 800.0, 600.0);

    // First fragment group (2 fragments)
    assert_eq!(
        root.children[0].fragment().unwrap().placement.offset,
        (0.0, 0.0)
    );
    assert_eq!(
        root.children[1].fragment().unwrap().placement.offset,
        (20.0, 0.0)
    );
    // Middle node
    assert_eq!(block_box(node(&root, 2)).border_box.x, 50.0);
    // Second fragment group (2 fragments)
    assert_eq!(
        root.children[3].fragment().unwrap().placement.offset,
        (100.0, 0.0)
    );
    assert_eq!(
        root.children[4].fragment().unwrap().placement.offset,
        (140.0, 0.0)
    );
}

// --- JustifyContent variants ---

#[test]
fn flex_justify_content_space_around() {
    let child1 = LayoutNode::new(Style {
        size: SizeStyle {
            width: LengthOrAuto::Length(Length::Px(50.0)),
            ..Default::default()
        },
        ..Default::default()
    });

    let child2 = LayoutNode::new(Style {
        size: SizeStyle {
            width: LengthOrAuto::Length(Length::Px(60.0)),
            ..Default::default()
        },
        ..Default::default()
    });

    let child3 = LayoutNode::new(Style {
        size: SizeStyle {
            width: LengthOrAuto::Length(Length::Px(40.0)),
            ..Default::default()
        },
        ..Default::default()
    });

    let mut root = LayoutNode::with_children(
        Style {
            display: Display::OutsideInner {
                outer: OuterDisplay::Block,
                inner: InnerDisplay::Flex,
            },
            size: SizeStyle {
                width: LengthOrAuto::Length(Length::Px(300.0)),
                height: LengthOrAuto::Length(Length::Px(50.0)),
                ..Default::default()
            },
            justify_content: JustifyContent::SpaceAround,
            flex_direction: FlexDirection::Row,
            ..Default::default()
        },
        [child1, child2, child3],
    );

    LayoutEngine::layout(&mut root, 800.0, 600.0);

    // remaining = 300 - (50 + 60 + 40) = 150, gap = 150/3 = 50, start_offset = 25, gap_between = 50
    assert!(approx_eq(block_box(node(&root, 0)).border_box.x, 25.0));
    assert!(approx_eq(block_box(node(&root, 1)).border_box.x, 125.0));
    assert!(approx_eq(block_box(node(&root, 2)).border_box.x, 235.0));
}

#[test]
fn flex_justify_content_end() {
    let child1 = LayoutNode::new(Style {
        size: SizeStyle {
            width: LengthOrAuto::Length(Length::Px(50.0)),
            ..Default::default()
        },
        ..Default::default()
    });

    let child2 = LayoutNode::new(Style {
        size: SizeStyle {
            width: LengthOrAuto::Length(Length::Px(60.0)),
            ..Default::default()
        },
        ..Default::default()
    });

    let mut root = LayoutNode::with_children(
        Style {
            display: Display::OutsideInner {
                outer: OuterDisplay::Block,
                inner: InnerDisplay::Flex,
            },
            size: SizeStyle {
                width: LengthOrAuto::Length(Length::Px(300.0)),
                height: LengthOrAuto::Length(Length::Px(50.0)),
                ..Default::default()
            },
            justify_content: JustifyContent::End,
            flex_direction: FlexDirection::Row,
            ..Default::default()
        },
        [child1, child2],
    );

    LayoutEngine::layout(&mut root, 800.0, 600.0);

    // remaining = 300 - (50 + 60) = 190, start_offset = 190
    assert_eq!(block_box(node(&root, 0)).border_box.x, 190.0);
    assert_eq!(block_box(node(&root, 1)).border_box.x, 240.0);
}

#[test]
fn flex_justify_content_center_with_gap_centers_items() {
    // Four auto-width items each wrap a 50px child, so their intrinsic width
    // is 50px. Together with a 20px gap they need 4 * 50 + 3 * 20 = 260px.
    // Centering them in 300px leaves 20px on each side. Counting the gaps
    // twice used to move the first item to -10px.
    let children: Vec<LayoutNode> = (0..4)
        .map(|_| {
            LayoutNode::with_children(
                Style {
                    size: SizeStyle {
                        height: LengthOrAuto::Length(Length::Px(30.0)),
                        ..Default::default()
                    },
                    ..Default::default()
                },
                [new_child(30.0, 50.0)],
            )
        })
        .collect();

    let mut root = LayoutNode::with_children(
        Style {
            display: Display::OutsideInner {
                outer: OuterDisplay::Block,
                inner: InnerDisplay::Flex,
            },
            size: SizeStyle {
                width: LengthOrAuto::Length(Length::Px(300.0)),
                height: LengthOrAuto::Length(Length::Px(50.0)),
                ..Default::default()
            },
            flex_direction: FlexDirection::Row,
            justify_content: JustifyContent::Center,
            column_gap: LengthOrAuto::Length(Length::Px(20.0)),
            ..Default::default()
        },
        children,
    );

    LayoutEngine::layout(&mut root, 800.0, 600.0);

    let xs: Vec<f32> = (0..4)
        .map(|i| block_box(node(&root, i)).border_box.x)
        .collect();
    assert!(approx_eq(xs[0], 20.0), "first item x = {}", xs[0]);
    assert!(approx_eq(xs[1], 90.0), "second item x = {}", xs[1]);
    assert!(approx_eq(xs[2], 160.0), "third item x = {}", xs[2]);
    assert!(approx_eq(xs[3], 230.0), "fourth item x = {}", xs[3]);
}

// --- AlignItems variants ---

#[test]
fn flex_align_items_center() {
    let child = LayoutNode::new(Style {
        size: SizeStyle {
            width: LengthOrAuto::Length(Length::Px(50.0)),
            height: LengthOrAuto::Length(Length::Px(30.0)),
            ..Default::default()
        },
        ..Default::default()
    });

    let mut root = LayoutNode::with_children(
        Style {
            display: Display::OutsideInner {
                outer: OuterDisplay::Block,
                inner: InnerDisplay::Flex,
            },
            size: SizeStyle {
                width: LengthOrAuto::Length(Length::Px(200.0)),
                height: LengthOrAuto::Length(Length::Px(100.0)),
                ..Default::default()
            },
            flex_direction: FlexDirection::Row,
            align_items: AlignItems::Center,
            ..Default::default()
        },
        [child],
    );

    LayoutEngine::layout(&mut root, 800.0, 600.0);

    // cross offset = (100 - 30) / 2 = 35
    assert_eq!(block_box(node(&root, 0)).border_box.y, 35.0);
}

#[test]
fn flex_align_items_end() {
    let child = LayoutNode::new(Style {
        size: SizeStyle {
            width: LengthOrAuto::Length(Length::Px(50.0)),
            height: LengthOrAuto::Length(Length::Px(30.0)),
            ..Default::default()
        },
        ..Default::default()
    });

    let mut root = LayoutNode::with_children(
        Style {
            display: Display::OutsideInner {
                outer: OuterDisplay::Block,
                inner: InnerDisplay::Flex,
            },
            size: SizeStyle {
                width: LengthOrAuto::Length(Length::Px(200.0)),
                height: LengthOrAuto::Length(Length::Px(100.0)),
                ..Default::default()
            },
            flex_direction: FlexDirection::Row,
            align_items: AlignItems::End,
            ..Default::default()
        },
        [child],
    );

    LayoutEngine::layout(&mut root, 800.0, 600.0);

    // cross offset = 100 - 30 = 70
    assert_eq!(block_box(node(&root, 0)).border_box.y, 70.0);
}

// --- Row gap in column ---

#[test]
fn flex_column_row_gap() {
    let child1 = LayoutNode::new(Style {
        size: SizeStyle {
            width: LengthOrAuto::Length(Length::Px(100.0)),
            height: LengthOrAuto::Length(Length::Px(30.0)),
            ..Default::default()
        },
        ..Default::default()
    });

    let child2 = LayoutNode::new(Style {
        size: SizeStyle {
            width: LengthOrAuto::Length(Length::Px(100.0)),
            height: LengthOrAuto::Length(Length::Px(40.0)),
            ..Default::default()
        },
        ..Default::default()
    });

    let mut root = LayoutNode::with_children(
        Style {
            display: Display::OutsideInner {
                outer: OuterDisplay::Block,
                inner: InnerDisplay::Flex,
            },
            size: SizeStyle {
                width: LengthOrAuto::Length(Length::Px(200.0)),
                height: LengthOrAuto::Length(Length::Px(200.0)),
                ..Default::default()
            },
            flex_direction: FlexDirection::Column,
            row_gap: LengthOrAuto::Length(Length::Px(20.0)),
            ..Default::default()
        },
        [child1, child2],
    );

    LayoutEngine::layout(&mut root, 800.0, 600.0);

    assert_eq!(block_box(node(&root, 0)).border_box.y, 0.0);
    assert_eq!(block_box(node(&root, 1)).border_box.y, 50.0);
}

// --- Min/max height constraints ---

#[test]
fn auto_sized_flex_row_uses_flow_child_min_height() {
    let child = LayoutNode::new(Style {
        item_style: ItemStyle {
            flex_grow: 1.0,
            flex_basis: LengthOrAuto::Length(Length::Px(80.0)),
            ..Default::default()
        },
        size: SizeStyle {
            min_height: LengthOrAuto::Length(Length::Px(70.0)),
            ..Default::default()
        },
        spacing: Spacing {
            padding_top: Length::Px(8.0),
            padding_bottom: Length::Px(8.0),
            ..Default::default()
        },
        ..Default::default()
    });

    let mut root = LayoutNode::with_children(
        Style {
            display: Display::OutsideInner {
                outer: OuterDisplay::Block,
                inner: InnerDisplay::Flex,
            },
            ..Default::default()
        },
        [child],
    );

    LayoutEngine::layout(&mut root, 300.0, 200.0);

    assert_eq!(block_box(node(&root, 0)).content_box.height, 70.0);
    assert_eq!(block_box(&root).content_box.height, 86.0);
}

#[test]
fn flex_min_height_constraint() {
    let child = LayoutNode::new(Style {
        item_style: ItemStyle {
            flex_grow: 1.0,
            ..Default::default()
        },
        size: SizeStyle {
            min_height: LengthOrAuto::Length(Length::Px(60.0)),
            ..Default::default()
        },
        ..Default::default()
    });

    let mut root =
        LayoutNode::with_children(flex_container(200.0, 100.0, FlexDirection::Column), [child]);

    LayoutEngine::layout(&mut root, 800.0, 600.0);

    assert!(block_box(node(&root, 0)).content_box.height >= 60.0);
}

#[test]
fn flex_max_height_constraint() {
    let child = LayoutNode::new(Style {
        item_style: ItemStyle {
            flex_grow: 1.0,
            ..Default::default()
        },
        size: SizeStyle {
            max_height: LengthOrAuto::Length(Length::Px(30.0)),
            ..Default::default()
        },
        ..Default::default()
    });

    let mut root =
        LayoutNode::with_children(flex_container(200.0, 200.0, FlexDirection::Column), [child]);

    LayoutEngine::layout(&mut root, 800.0, 600.0);

    assert!(block_box(node(&root, 0)).content_box.height <= 30.0);
}

// --- Empty container ---

#[test]
fn flex_empty_container() {
    let mut root = LayoutNode::new(flex_container(200.0, 100.0, FlexDirection::Row));

    LayoutEngine::layout(&mut root, 800.0, 600.0);

    let b = block_box(&root);
    assert_eq!(b.content_box.width, 200.0);
    assert_eq!(b.content_box.height, 100.0);
}

// --- Display none child ---

#[test]
fn flex_display_none_child() {
    let visible = LayoutNode::new(Style {
        size: SizeStyle {
            width: LengthOrAuto::Length(Length::Px(50.0)),
            height: LengthOrAuto::Length(Length::Px(30.0)),
            ..Default::default()
        },
        ..Default::default()
    });

    let hidden = LayoutNode::new(Style {
        display: Display::None,
        ..Default::default()
    });

    let mut root = LayoutNode::with_children(
        flex_container(300.0, 50.0, FlexDirection::Row),
        [visible, hidden],
    );

    LayoutEngine::layout(&mut root, 800.0, 600.0);

    assert_eq!(block_box(node(&root, 0)).border_box.x, 0.0);
    assert_eq!(node(&root, 0).layout_box.width(), 50.0);
    assert!(node(&root, 1).layout_box.is_empty());
}

// --- inline-flex display ---

#[test]
fn flex_inline_flex_layout() {
    let child = LayoutNode::new(Style {
        size: SizeStyle {
            width: LengthOrAuto::Length(Length::Px(50.0)),
            height: LengthOrAuto::Length(Length::Px(30.0)),
            ..Default::default()
        },
        ..Default::default()
    });

    let mut root = LayoutNode::with_children(
        Style {
            display: Display::OutsideInner {
                outer: OuterDisplay::Inline,
                inner: InnerDisplay::Flex,
            },
            size: SizeStyle {
                width: LengthOrAuto::Length(Length::Px(200.0)),
                height: LengthOrAuto::Length(Length::Px(50.0)),
                ..Default::default()
            },
            flex_direction: FlexDirection::Row,
            ..Default::default()
        },
        [child],
    );

    LayoutEngine::layout(&mut root, 800.0, 600.0);

    let b = block_box(&root);
    assert_eq!(b.content_box.width, 200.0);
    assert_eq!(b.content_box.height, 50.0);
    assert_eq!(block_box(node(&root, 0)).border_box.x, 0.0);
}

// --- Nested flex stress ---

fn block_flex() -> Display {
    Display::OutsideInner {
        outer: OuterDisplay::Block,
        inner: InnerDisplay::Flex,
    }
}

fn panel(width_scale: f32, w: f32, h: f32) -> LayoutNode {
    let width = if width_scale > 0.0 {
        LengthOrAuto::Length(Length::Percent(width_scale * 100.0))
    } else {
        LengthOrAuto::Length(Length::Px(w))
    };
    LayoutNode::new(Style {
        size: SizeStyle {
            width,
            height: LengthOrAuto::Length(Length::Px(h)),
            ..Default::default()
        },
        ..Default::default()
    })
}

fn branch(depth: usize, max_depth: usize) -> LayoutNode {
    if depth == max_depth {
        return panel(0.0, 40.0, 28.0 + depth as f32 * 4.0);
    }
    LayoutNode::with_children(
        Style {
            display: block_flex(),
            flex_direction: if depth.is_multiple_of(2) {
                FlexDirection::Row
            } else {
                FlexDirection::Column
            },
            row_gap: Length::Px(6.0).into(),
            column_gap: Length::Px(6.0).into(),
            item_style: ItemStyle {
                flex_grow: 1.0,
                flex_basis: Length::Px(60.0).into(),
                ..Default::default()
            },
            spacing: Spacing {
                padding_top: Length::Px(6.0),
                padding_bottom: Length::Px(6.0),
                padding_left: Length::Px(6.0),
                padding_right: Length::Px(6.0),
                ..Default::default()
            },
            ..Default::default()
        },
        vec![
            branch(depth + 1, max_depth),
            branch(depth + 1, max_depth),
            panel(0.5, 50.0, 36.0),
        ],
    )
}

fn complex_nested_stress() -> LayoutNode {
    branch(0, 4)
}

#[test]
fn nested_stress_leaf_panels_have_full_size() {
    let mut root = complex_nested_stress();
    LayoutEngine::layout(&mut root, 800.0, 600.0);

    fn check_leaf_heights(node: &LayoutNode, depth: usize, max_depth: usize) {
        if depth == max_depth {
            let h = block_box(node).content_box.height;
            assert!(
                h >= 35.0,
                "Leaf panel at depth {} has content height {}, expected >= 35.0",
                depth,
                h
            );
            return;
        }
        for child in &node.children {
            if let LayoutChild::Node(n) = child {
                check_leaf_heights(n, depth + 1, max_depth);
            }
        }
    }

    check_leaf_heights(&root, 0, 4);

    let root_box = block_box(&root);
    assert!(
        root_box.content_box.height >= 350.0,
        "Root Row content height should be large enough for nested content, got {}",
        root_box.content_box.height
    );

    for i in 0..3 {
        let d1 = node(&root, i);
        if d1.children.len() >= 2 {
            let d2_0 = node(d1, 0);
            let h0 = block_box(d2_0).content_box.height;
            assert!(
                h0 >= 100.0,
                "depth-2 child[{}] should have content height >= 100, got {}",
                i,
                h0
            );
        }
    }
}

#[test]
fn nested_stress_alternating_directions() {
    let mut root = complex_nested_stress();
    LayoutEngine::layout(&mut root, 800.0, 600.0);

    assert!(block_box(&root).content_box.width > 0.0);
    assert!(block_box(&root).content_box.height > 0.0);

    assert_eq!(block_box(&root).border_box.x, 0.0);
    assert_eq!(block_box(&root).border_box.y, 0.0);
}

fn fixed_flex_child(width: f32, height: f32) -> LayoutNode {
    LayoutNode::new(Style {
        size: SizeStyle {
            width: Length::Px(width).into(),
            height: Length::Px(height).into(),
            ..Default::default()
        },
        ..Default::default()
    })
}

#[test]
fn flex_wrap_creates_multiple_rows_with_cross_gap() {
    let children = [
        fixed_flex_child(60.0, 20.0),
        fixed_flex_child(60.0, 20.0),
        fixed_flex_child(60.0, 20.0),
    ];
    let mut root = LayoutNode::with_children(
        Style {
            display: Display::OutsideInner {
                outer: OuterDisplay::Block,
                inner: InnerDisplay::Flex,
            },
            size: SizeStyle {
                width: Length::Px(100.0).into(),
                ..Default::default()
            },
            flex_wrap: FlexWrap::Wrap,
            align_content: AlignContent::Start,
            row_gap: Length::Px(10.0).into(),
            ..Default::default()
        },
        children,
    );

    LayoutEngine::layout(&mut root, 800.0, 600.0);

    assert_eq!(block_box(node(&root, 0)).border_box.y, 0.0);
    assert_eq!(block_box(node(&root, 1)).border_box.y, 30.0);
    assert_eq!(block_box(node(&root, 2)).border_box.y, 60.0);
    assert_eq!(block_box(&root).content_box.height, 80.0);
}

#[test]
fn flex_grow_is_resolved_per_wrapped_line() {
    let child = || {
        LayoutNode::new(Style {
            item_style: ItemStyle {
                flex_grow: 1.0,
                flex_basis: Length::Px(80.0).into(),
                ..Default::default()
            },
            size: SizeStyle {
                height: Length::Px(20.0).into(),
                ..Default::default()
            },
            ..Default::default()
        })
    };
    let mut root = LayoutNode::with_children(
        Style {
            display: Display::OutsideInner {
                outer: OuterDisplay::Block,
                inner: InnerDisplay::Flex,
            },
            size: SizeStyle {
                width: Length::Px(200.0).into(),
                ..Default::default()
            },
            flex_wrap: FlexWrap::Wrap,
            align_content: AlignContent::Start,
            ..Default::default()
        },
        [child(), child(), child()],
    );

    LayoutEngine::layout(&mut root, 800.0, 600.0);

    assert_eq!(block_box(node(&root, 0)).content_box.width, 100.0);
    assert_eq!(block_box(node(&root, 1)).content_box.width, 100.0);
    assert_eq!(block_box(node(&root, 2)).content_box.width, 200.0);
    assert_eq!(block_box(node(&root, 2)).border_box.y, 20.0);
}

#[test]
fn align_content_centers_flex_lines() {
    let mut root = LayoutNode::with_children(
        Style {
            display: Display::OutsideInner {
                outer: OuterDisplay::Block,
                inner: InnerDisplay::Flex,
            },
            size: SizeStyle {
                width: Length::Px(100.0).into(),
                height: Length::Px(100.0).into(),
                ..Default::default()
            },
            flex_wrap: FlexWrap::Wrap,
            align_content: AlignContent::Center,
            ..Default::default()
        },
        [fixed_flex_child(60.0, 20.0), fixed_flex_child(60.0, 20.0)],
    );

    LayoutEngine::layout(&mut root, 800.0, 600.0);

    assert_eq!(block_box(node(&root, 0)).border_box.y, 30.0);
    assert_eq!(block_box(node(&root, 1)).border_box.y, 50.0);
}

#[test]
fn wrap_reverse_starts_lines_at_cross_end() {
    let mut root = LayoutNode::with_children(
        Style {
            display: Display::OutsideInner {
                outer: OuterDisplay::Block,
                inner: InnerDisplay::Flex,
            },
            size: SizeStyle {
                width: Length::Px(100.0).into(),
                height: Length::Px(100.0).into(),
                ..Default::default()
            },
            flex_wrap: FlexWrap::WrapReverse,
            align_content: AlignContent::Start,
            ..Default::default()
        },
        [fixed_flex_child(60.0, 20.0), fixed_flex_child(60.0, 20.0)],
    );

    LayoutEngine::layout(&mut root, 800.0, 600.0);

    assert_eq!(block_box(node(&root, 0)).border_box.y, 80.0);
    assert_eq!(block_box(node(&root, 1)).border_box.y, 60.0);
}

#[test]
fn flex_column_wrap_creates_multiple_columns() {
    let mut root = LayoutNode::with_children(
        Style {
            display: Display::OutsideInner {
                outer: OuterDisplay::Block,
                inner: InnerDisplay::Flex,
            },
            size: SizeStyle {
                width: Length::Px(100.0).into(),
                height: Length::Px(100.0).into(),
                ..Default::default()
            },
            flex_direction: FlexDirection::Column,
            flex_wrap: FlexWrap::Wrap,
            align_content: AlignContent::Start,
            column_gap: Length::Px(10.0).into(),
            ..Default::default()
        },
        [fixed_flex_child(20.0, 60.0), fixed_flex_child(20.0, 60.0)],
    );

    LayoutEngine::layout(&mut root, 800.0, 600.0);

    assert_eq!(block_box(node(&root, 0)).border_box.x, 0.0);
    assert_eq!(block_box(node(&root, 1)).border_box.x, 30.0);
}

#[test]
fn align_content_stretch_expands_lines_and_auto_cross_items() {
    let child = || {
        LayoutNode::new(Style {
            size: SizeStyle {
                width: Length::Px(60.0).into(),
                ..Default::default()
            },
            ..Default::default()
        })
    };
    let mut root = LayoutNode::with_children(
        Style {
            display: Display::OutsideInner {
                outer: OuterDisplay::Block,
                inner: InnerDisplay::Flex,
            },
            size: SizeStyle {
                width: Length::Px(100.0).into(),
                height: Length::Px(100.0).into(),
                ..Default::default()
            },
            flex_wrap: FlexWrap::Wrap,
            ..Default::default()
        },
        [child(), child()],
    );

    LayoutEngine::layout(&mut root, 800.0, 600.0);

    assert_eq!(block_box(node(&root, 0)).content_box.height, 50.0);
    assert_eq!(block_box(node(&root, 1)).content_box.height, 50.0);
    assert_eq!(block_box(node(&root, 1)).border_box.y, 50.0);
}

// --- Inline children placement ---

#[test]
fn inline_children_in_flex_row_move_line_spans_with_their_box() {
    let first = LayoutNode::with_children(
        Style {
            display: Display::parse("inline").unwrap(),
            ..Default::default()
        },
        [fragment(30.0, 10.0)],
    );
    let second = LayoutNode::with_children(
        Style {
            display: Display::parse("inline").unwrap(),
            ..Default::default()
        },
        [fragment(20.0, 10.0)],
    );
    let mut root = LayoutNode::with_children(
        flex_container(300.0, 50.0, FlexDirection::Row),
        [first, second],
    );

    LayoutEngine::layout(&mut root, 800.0, 600.0);

    assert_eq!(inline_box_model(node(&root, 0)).border_box.x, 0.0);
    assert_eq!(inline_box_model(node(&root, 1)).border_box.x, 30.0);

    let boxes: Vec<BoxModel> = node(&root, 1).layout_box.iter().collect();
    assert_eq!(boxes.len(), 1);
    assert_eq!(boxes[0].border_box.x, 30.0);

    match &node(&root, 1).layout_box {
        LayoutBox::InlineBox(inline) => {
            assert_eq!(inline.line_spans.len(), 1);
            assert_eq!(inline.line_spans[0].line_pos, (30.0, 0.0));
        }
        _ => panic!("expected inline box"),
    }
}

// ---------------------------------------------------------------------------
// Post-layout correction tests
// ---------------------------------------------------------------------------

/// Auto-width flex item in a row flex container should shrink-wrap to its
/// children's margin-box width.
#[test]
fn flex_row_auto_width_item_shrink_wraps_to_child_margin_box() {
    let child = LayoutNode::new(Style {
        size: SizeStyle {
            width: LengthOrAuto::Length(Length::Px(40.0)),
            height: LengthOrAuto::Length(Length::Px(20.0)),
            ..Default::default()
        },
        spacing: Spacing {
            margin_right: LengthOrAuto::Length(Length::Px(10.0)),
            ..Default::default()
        },
        ..Default::default()
    });

    // auto-width item: should expand to child's margin-box width (40 + 10 = 50)
    let item = LayoutNode::with_children(
        Style {
            display: Display::OutsideInner {
                outer: OuterDisplay::Block,
                inner: InnerDisplay::Flow,
            },
            ..Default::default()
        },
        [child],
    );

    let fixed_sibling = new_child(20.0, 30.0);

    let mut root = LayoutNode::with_children(
        Style {
            display: Display::OutsideInner {
                outer: OuterDisplay::Block,
                inner: InnerDisplay::Flex,
            },
            size: SizeStyle {
                width: LengthOrAuto::Length(Length::Px(300.0)),
                height: LengthOrAuto::Length(Length::Px(50.0)),
                ..Default::default()
            },
            flex_direction: FlexDirection::Row,
            ..Default::default()
        },
        [item, fixed_sibling],
    );

    LayoutEngine::layout(&mut root, 800.0, 600.0);

    let item_box = block_box(node(&root, 0));
    assert_eq!(
        item_box.border_box.width, 50.0,
        "auto-width flex item should shrink-wrap to child margin-box width"
    );
}

/// After auto-width expansion, flex items on the same line must be
/// repositioned so they do not overlap.
#[test]
fn flex_row_reposition_after_auto_width_expansion() {
    let item1 = LayoutNode::with_children(
        Style {
            display: Display::OutsideInner {
                outer: OuterDisplay::Block,
                inner: InnerDisplay::Flow,
            },
            ..Default::default()
        },
        [new_child(10.0, 80.0)], // auto width → will expand to 80
    );
    let item2 = new_child(10.0, 40.0); // fixed width 40

    let mut root = LayoutNode::with_children(
        Style {
            display: Display::OutsideInner {
                outer: OuterDisplay::Block,
                inner: InnerDisplay::Flex,
            },
            size: SizeStyle {
                width: LengthOrAuto::Length(Length::Px(300.0)),
                height: LengthOrAuto::Length(Length::Px(30.0)),
                ..Default::default()
            },
            flex_direction: FlexDirection::Row,
            ..Default::default()
        },
        [item1, item2],
    );

    LayoutEngine::layout(&mut root, 800.0, 600.0);

    let box1 = block_box(node(&root, 0));
    let box2 = block_box(node(&root, 1));

    assert_eq!(box1.border_box.width, 80.0, "item1 should expand");
    assert_eq!(box2.border_box.x, 80.0, "item2 must not overlap item1");
}

/// An auto-width flex container should expand to the widest child's
/// margin-box width.
#[test]
fn flex_row_auto_width_container_expands_to_widest_child() {
    let wide_child = new_child(10.0, 120.0);
    let narrow_child = new_child(10.0, 40.0);

    let mut root = LayoutNode::with_children(
        Style {
            display: Display::OutsideInner {
                outer: OuterDisplay::Block,
                inner: InnerDisplay::Flex,
            },
            size: SizeStyle {
                height: LengthOrAuto::Length(Length::Px(30.0)),
                ..Default::default()
            },
            flex_direction: FlexDirection::Row,
            ..Default::default()
        },
        [wide_child, narrow_child],
    );

    LayoutEngine::layout(&mut root, 800.0, 600.0);

    // The auto-width container should be at least as wide as the widest child.
    let container_box = block_box(&root);
    assert!(
        container_box.border_box.width >= 120.0,
        "auto-width flex container should expand to widest child, got {}",
        container_box.border_box.width
    );
}

/// An auto-height flex container should account for child bottom margins.
#[test]
fn flex_row_auto_height_accounts_for_child_bottom_margins() {
    let child1 = new_child(10.0, 40.0);
    let child2 = LayoutNode::new(Style {
        size: SizeStyle {
            width: LengthOrAuto::Length(Length::Px(40.0)),
            height: LengthOrAuto::Length(Length::Px(30.0)),
            ..Default::default()
        },
        spacing: Spacing {
            margin_bottom: LengthOrAuto::Length(Length::Px(15.0)),
            ..Default::default()
        },
        ..Default::default()
    });

    let mut root = LayoutNode::with_children(
        Style {
            display: Display::OutsideInner {
                outer: OuterDisplay::Block,
                inner: InnerDisplay::Flex,
            },
            size: SizeStyle {
                width: LengthOrAuto::Length(Length::Px(200.0)),
                ..Default::default()
            },
            flex_direction: FlexDirection::Row,
            ..Default::default()
        },
        [child1, child2],
    );

    LayoutEngine::layout(&mut root, 800.0, 600.0);

    let container_height = block_box(&root).border_box.height;
    // Tallest child is 30, plus 15 bottom margin = 45
    assert!(
        container_height >= 45.0,
        "auto-height flex container should account for child bottom margins, got {}",
        container_height
    );
}

/// enforce_fixed_layout_height: a block with min-height must be at least
/// that tall even when content is shorter.
#[test]
fn block_min_height_enforced_by_post_layout() {
    let mut root = LayoutNode::with_children(
        Style {
            size: SizeStyle {
                min_height: LengthOrAuto::Length(Length::Px(200.0)),
                ..Default::default()
            },
            ..Default::default()
        },
        [new_child(10.0, 50.0)], // short child
    );

    LayoutEngine::layout(&mut root, 300.0, 400.0);

    assert_eq!(
        block_box(&root).border_box.height,
        200.0,
        "min-height should be enforced"
    );
}

/// enforce_fixed_layout_height: a bottom-anchored out-of-flow element must
/// shift upward when the layout box grows to meet min-height.
#[test]
fn bottom_anchored_out_of_flow_shifts_up_for_min_height() {
    let anchor = LayoutNode::new(Style {
        position: PositionStyle {
            kind: Position::Absolute,
            bottom: LengthOrAuto::Length(Length::Px(0.0)),
            ..Default::default()
        },
        size: SizeStyle {
            width: LengthOrAuto::Length(Length::Px(30.0)),
            height: LengthOrAuto::Length(Length::Px(40.0)),
            ..Default::default()
        },
        ..Default::default()
    });

    // Root must be positioned so that absolute children use it as
    // their containing block rather than the viewport.
    let mut root = LayoutNode::with_children(
        Style {
            position: PositionStyle {
                kind: Position::Relative,
                ..Default::default()
            },
            size: SizeStyle {
                height: LengthOrAuto::Length(Length::Px(100.0)),
                min_height: LengthOrAuto::Length(Length::Px(200.0)),
                ..Default::default()
            },
            ..Default::default()
        },
        [anchor],
    );

    LayoutEngine::layout(&mut root, 300.0, 400.0);

    let root_h = block_box(&root).border_box.height;
    assert_eq!(root_h, 200.0, "min-height should be enforced");

    // The anchor has bottom=0 and height=40 inside a 200-tall container,
    // so its bottom edge should be at y=200 and top at y=160.
    let anchor_box = block_box(node(&root, 0));
    let anchor_bottom = anchor_box.border_box.y + anchor_box.border_box.height;
    assert!(
        (anchor_bottom - 200.0).abs() < 1.0,
        "bottom-anchored element's bottom should be near container bottom (200), got {}",
        anchor_bottom
    );
}

/// An item whose main size is `auto` and whose `flex-basis` is `auto` takes
/// its max-content size, not the width it would stretch to in the containing
/// block.
///
/// GitHub's SplitPageLayout relies on this: its right-hand pane is an
/// `auto`-width flex item (its content is a fixed 320px column), and the
/// content region is `flex: 1 1 0` with `min-width: 1px`. Measuring the pane
/// against the whole line made it fill the container, so a wrapping line held
/// the pane alone at the full width and the growing region collapsed to its
/// 1px minimum.
#[test]
fn auto_width_item_uses_max_content_size_not_the_whole_line() {
    let content = LayoutNode::new(Style {
        size: SizeStyle {
            width: LengthOrAuto::Length(Length::Percent(100.0)),
            min_width: LengthOrAuto::Length(Length::Px(1.0)),
            ..Default::default()
        },
        item_style: ItemStyle {
            flex_grow: 1.0,
            flex_shrink: 1.0,
            flex_basis: LengthOrAuto::Length(Length::Px(0.0)),
            ..Default::default()
        },
        display: Display::OutsideInner {
            outer: OuterDisplay::Block,
            inner: InnerDisplay::Flex,
        },
        flex_direction: FlexDirection::Column,
        ..Default::default()
    });

    let pane_content = LayoutNode::new(Style {
        size: SizeStyle {
            width: LengthOrAuto::Length(Length::Px(320.0)),
            ..Default::default()
        },
        ..Default::default()
    });
    let pane = LayoutNode::with_children(
        Style {
            item_style: ItemStyle {
                flex_shrink: 0.0,
                ..Default::default()
            },
            ..Default::default()
        },
        [pane_content],
    );

    let mut root = LayoutNode::with_children(
        Style {
            flex_wrap: FlexWrap::Wrap,
            ..flex_container(1440.0, 600.0, FlexDirection::Row)
        },
        [content, pane],
    );

    LayoutEngine::layout(&mut root, 1440.0, 600.0);

    assert!(
        approx_eq(block_box(node(&root, 0)).content_box.width, 1120.0),
        "the growing region should take the space the pane leaves, got {}",
        block_box(node(&root, 0)).content_box.width
    );
    assert!(
        approx_eq(block_box(node(&root, 1)).content_box.width, 320.0),
        "the auto-width pane should keep its max-content width, got {}",
        block_box(node(&root, 1)).content_box.width
    );
}

/// `flex-basis: auto` with `width: auto` must be measured from the item's
/// content, not stretched to the containing block's width. A percentage-width
/// child inside the item must resolve against an indefinite containing block
/// during the basis measurement.
#[test]
fn auto_basis_auto_width_item_measures_content_not_container_width() {
    let inner = LayoutNode::new(Style {
        size: SizeStyle {
            width: LengthOrAuto::Length(Length::Px(320.0)),
            height: LengthOrAuto::Length(Length::Px(40.0)),
            ..Default::default()
        },
        ..Default::default()
    });
    let pane_content = LayoutNode::with_children(
        Style {
            size: SizeStyle {
                width: LengthOrAuto::Length(Length::Percent(100.0)),
                height: LengthOrAuto::Length(Length::Px(40.0)),
                ..Default::default()
            },
            ..Default::default()
        },
        [inner],
    );

    let pane = LayoutNode::with_children(
        Style {
            item_style: ItemStyle {
                flex_shrink: 0.0,
                ..Default::default()
            },
            ..Default::default()
        },
        [pane_content],
    );

    let mut root = LayoutNode::with_children(
        Style {
            ..flex_container(800.0, 200.0, FlexDirection::Row)
        },
        [pane],
    );

    LayoutEngine::layout(&mut root, 800.0, 200.0);

    assert!(
        approx_eq(block_box(node(&root, 0)).content_box.width, 320.0),
        "the auto-basis/auto-width item should measure its content (320), got {}",
        block_box(node(&root, 0)).content_box.width
    );
}
