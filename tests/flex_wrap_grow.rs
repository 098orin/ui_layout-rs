mod common;
use common::*;
use ui_layout::*;

#[test]
fn flex_wrap_grow_item_fills_remaining_width() {
    // flex(width: 1400px, flex-wrap: wrap) { block(width: 220px), flex(grow: 1) }
    // flex > flex width should be 1400 - 220 = 1180px
    let block = LayoutNode::new(Style {
        size: SizeStyle {
            width: LengthOrAuto::Length(Length::Px(220.0)),
            height: LengthOrAuto::Length(Length::Px(50.0)),
            ..Default::default()
        },
        ..Default::default()
    });

    let inner_flex = LayoutNode::new(Style {
        item_style: ItemStyle {
            flex_grow: 1.0,
            ..Default::default()
        },
        size: SizeStyle {
            width: LengthOrAuto::Auto,
            height: LengthOrAuto::Length(Length::Px(50.0)),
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
                width: LengthOrAuto::Length(Length::Px(1400.0)),
                height: LengthOrAuto::Auto,
                ..Default::default()
            },
            flex_direction: FlexDirection::Row,
            flex_wrap: FlexWrap::Wrap,
            ..Default::default()
        },
        [block, inner_flex],
    );

    LayoutEngine::layout(&mut root, 800.0, 600.0);

    assert_eq!(block_box(node(&root, 0)).content_box.width, 220.0);
    assert_eq!(block_box(node(&root, 1)).content_box.width, 1180.0);
}

#[test]
fn flex_wrap_nested_grow_shrink_fills_remaining_width() {
    // flex(width: 1400px, wrap) {
    //   block(width: 220px),
    //   flex(grow: 1) {
    //     flex(grow: 1),
    //     flex(shrink: 1) { block(width: 300px) }
    //   }
    // }
    // Outer: block(220) + grow flex => grow flex = 1180px.
    // Inner (inside the 1180px grow flex): grow flex + shrink{block(300)}
    //   => grow flex = 1180 - 300 = 880px, shrink block = 300px.
    let outer_block = LayoutNode::new(Style {
        size: SizeStyle {
            width: LengthOrAuto::Length(Length::Px(220.0)),
            height: LengthOrAuto::Length(Length::Px(50.0)),
            ..Default::default()
        },
        ..Default::default()
    });

    let outer_grow = LayoutNode::with_children(
        Style {
            item_style: ItemStyle {
                flex_grow: 1.0,
                ..Default::default()
            },
            size: SizeStyle {
                width: LengthOrAuto::Auto,
                height: LengthOrAuto::Length(Length::Px(50.0)),
                ..Default::default()
            },
            display: Display::OutsideInner {
                outer: OuterDisplay::Block,
                inner: InnerDisplay::Flex,
            },
            flex_direction: FlexDirection::Row,
            flex_wrap: FlexWrap::Wrap,
            ..Default::default()
        },
        [
            // inner flex(grow: 1) - empty, will be stretched by grow
            LayoutNode::with_children::<Vec<LayoutChild>, LayoutChild>(
                Style {
                    item_style: ItemStyle {
                        flex_grow: 1.0,
                        ..Default::default()
                    },
                    size: SizeStyle {
                        width: LengthOrAuto::Auto,
                        height: LengthOrAuto::Length(Length::Px(50.0)),
                        ..Default::default()
                    },
                    display: Display::OutsideInner {
                        outer: OuterDisplay::Block,
                        inner: InnerDisplay::Flex,
                    },
                    flex_direction: FlexDirection::Row,
                    ..Default::default()
                },
                vec![],
            ),
            // inner flex(shrink: 1) { block(width: 300px) }
            LayoutNode::with_children(
                Style {
                    item_style: ItemStyle {
                        flex_shrink: 1.0,
                        ..Default::default()
                    },
                    size: SizeStyle {
                        width: LengthOrAuto::Auto,
                        height: LengthOrAuto::Length(Length::Px(50.0)),
                        ..Default::default()
                    },
                    display: Display::OutsideInner {
                        outer: OuterDisplay::Block,
                        inner: InnerDisplay::Flex,
                    },
                    flex_direction: FlexDirection::Row,
                    ..Default::default()
                },
                [LayoutNode::new(Style {
                    size: SizeStyle {
                        width: LengthOrAuto::Length(Length::Px(300.0)),
                        height: LengthOrAuto::Length(Length::Px(50.0)),
                        ..Default::default()
                    },
                    ..Default::default()
                })],
            ),
        ],
    );

    let mut root = LayoutNode::with_children(
        Style {
            display: Display::OutsideInner {
                outer: OuterDisplay::Block,
                inner: InnerDisplay::Flex,
            },
            size: SizeStyle {
                width: LengthOrAuto::Length(Length::Px(1400.0)),
                height: LengthOrAuto::Auto,
                ..Default::default()
            },
            flex_direction: FlexDirection::Row,
            flex_wrap: FlexWrap::Wrap,
            ..Default::default()
        },
        [outer_block, outer_grow],
    );

    LayoutEngine::layout(&mut root, 800.0, 600.0);

    assert_eq!(block_box(node(&root, 0)).content_box.width, 220.0);
    // outer grow flex fills the remaining 1400 - 220 = 1180px
    assert_eq!(block_box(node(&root, 1)).content_box.width, 1180.0);

    let inner_grow = node(node(&root, 1), 0);
    let inner_shrink = node(node(&root, 1), 1);
    // inner grow flex: 1180 - 300 = 880px
    assert_eq!(block_box(inner_grow).content_box.width, 880.0);
    // inner shrink flex keeps its block child at 300px
    assert_eq!(block_box(inner_shrink).content_box.width, 300.0);
    assert_eq!(block_box(node(inner_shrink, 0)).content_box.width, 300.0);
}

// Grow item is itself a flex container with children; grow should still apply.
#[test]
fn flex_wrap_grow_item_with_children_fills_remaining_width() {
    let block = LayoutNode::new(Style {
        size: SizeStyle {
            width: LengthOrAuto::Length(Length::Px(220.0)),
            height: LengthOrAuto::Length(Length::Px(50.0)),
            ..Default::default()
        },
        ..Default::default()
    });

    let inner_flex = LayoutNode::with_children(
        Style {
            item_style: ItemStyle {
                flex_grow: 1.0,
                ..Default::default()
            },
            size: SizeStyle {
                width: LengthOrAuto::Auto,
                height: LengthOrAuto::Length(Length::Px(50.0)),
                ..Default::default()
            },
            display: Display::OutsideInner {
                outer: OuterDisplay::Block,
                inner: InnerDisplay::Flex,
            },
            flex_direction: FlexDirection::Row,
            ..Default::default()
        },
        [LayoutNode::new(Style {
            size: SizeStyle {
                width: LengthOrAuto::Length(Length::Px(40.0)),
                height: LengthOrAuto::Length(Length::Px(50.0)),
                ..Default::default()
            },
            ..Default::default()
        })],
    );

    let mut root = LayoutNode::with_children(
        Style {
            display: Display::OutsideInner {
                outer: OuterDisplay::Block,
                inner: InnerDisplay::Flex,
            },
            size: SizeStyle {
                width: LengthOrAuto::Length(Length::Px(1400.0)),
                height: LengthOrAuto::Auto,
                ..Default::default()
            },
            flex_direction: FlexDirection::Row,
            flex_wrap: FlexWrap::Wrap,
            ..Default::default()
        },
        [block, inner_flex],
    );

    LayoutEngine::layout(&mut root, 800.0, 600.0);

    assert_eq!(block_box(node(&root, 0)).content_box.width, 220.0);
    assert_eq!(block_box(node(&root, 1)).content_box.width, 1180.0);
}

// --- Wrap + grow edge cases ---

// Two grow items that must wrap onto separate lines: each line's grow item
// should fill that entire line's width.
#[test]
fn flex_wrap_two_grow_items_separate_lines_each_fill_line() {
    let grow_item = || {
        LayoutNode::new(Style {
            item_style: ItemStyle {
                flex_grow: 1.0,
                flex_basis: LengthOrAuto::Length(Length::Px(300.0)),
                ..Default::default()
            },
            size: SizeStyle {
                height: LengthOrAuto::Length(Length::Px(20.0)),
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
                width: LengthOrAuto::Length(Length::Px(500.0)),
                height: LengthOrAuto::Auto,
                ..Default::default()
            },
            flex_direction: FlexDirection::Row,
            flex_wrap: FlexWrap::Wrap,
            ..Default::default()
        },
        [grow_item(), grow_item()],
    );

    LayoutEngine::layout(&mut root, 800.0, 600.0);

    assert_eq!(block_box(node(&root, 0)).content_box.width, 500.0);
    assert_eq!(block_box(node(&root, 1)).content_box.width, 500.0);
}

// Grow item wrapped alone after a fixed item: should fill remaining line width.
#[test]
fn flex_wrap_grow_item_alone_on_line_fills_line() {
    let fixed = LayoutNode::new(Style {
        size: SizeStyle {
            width: LengthOrAuto::Length(Length::Px(300.0)),
            height: LengthOrAuto::Length(Length::Px(20.0)),
            ..Default::default()
        },
        ..Default::default()
    });

    let grow = LayoutNode::new(Style {
        item_style: ItemStyle {
            flex_grow: 1.0,
            flex_basis: LengthOrAuto::Length(Length::Px(400.0)),
            ..Default::default()
        },
        size: SizeStyle {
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
                width: LengthOrAuto::Length(Length::Px(500.0)),
                height: LengthOrAuto::Auto,
                ..Default::default()
            },
            flex_direction: FlexDirection::Row,
            flex_wrap: FlexWrap::Wrap,
            ..Default::default()
        },
        [fixed, grow],
    );

    LayoutEngine::layout(&mut root, 800.0, 600.0);

    assert_eq!(block_box(node(&root, 0)).content_box.width, 300.0);
    assert_eq!(block_box(node(&root, 1)).content_box.width, 500.0);
}

// Multiple grow items on one line share remaining space proportionally.
#[test]
fn flex_wrap_multiple_grow_share_remaining_on_line() {
    let fixed = LayoutNode::new(Style {
        size: SizeStyle {
            width: LengthOrAuto::Length(Length::Px(100.0)),
            height: LengthOrAuto::Length(Length::Px(20.0)),
            ..Default::default()
        },
        ..Default::default()
    });

    let grow1 = LayoutNode::new(Style {
        item_style: ItemStyle {
            flex_grow: 1.0,
            flex_basis: LengthOrAuto::Length(Length::Px(50.0)),
            ..Default::default()
        },
        size: SizeStyle {
            height: LengthOrAuto::Length(Length::Px(20.0)),
            ..Default::default()
        },
        ..Default::default()
    });

    let grow2 = LayoutNode::new(Style {
        item_style: ItemStyle {
            flex_grow: 2.0,
            flex_basis: LengthOrAuto::Length(Length::Px(50.0)),
            ..Default::default()
        },
        size: SizeStyle {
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
                width: LengthOrAuto::Length(Length::Px(500.0)),
                height: LengthOrAuto::Auto,
                ..Default::default()
            },
            flex_direction: FlexDirection::Row,
            flex_wrap: FlexWrap::Wrap,
            ..Default::default()
        },
        [fixed, grow1, grow2],
    );

    LayoutEngine::layout(&mut root, 800.0, 600.0);

    assert_eq!(block_box(node(&root, 0)).content_box.width, 100.0);
    assert_eq!(block_box(node(&root, 1)).content_box.width, 150.0);
    assert_eq!(block_box(node(&root, 2)).content_box.width, 250.0);
}

// Grow + min_width constraint on wrap: grow item clamped by min_width.
#[test]
fn flex_wrap_grow_with_min_width_constraint() {
    let grow = LayoutNode::new(Style {
        item_style: ItemStyle {
            flex_grow: 1.0,
            flex_basis: LengthOrAuto::Length(Length::Px(50.0)),
            ..Default::default()
        },
        size: SizeStyle {
            min_width: LengthOrAuto::Length(Length::Px(200.0)),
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
                height: LengthOrAuto::Auto,
                ..Default::default()
            },
            flex_direction: FlexDirection::Row,
            flex_wrap: FlexWrap::Wrap,
            ..Default::default()
        },
        [grow],
    );

    LayoutEngine::layout(&mut root, 800.0, 600.0);

    assert_eq!(block_box(node(&root, 0)).content_box.width, 300.0);
}

// Nested: outer grow flex contains inner grow + fixed shrink block, wrapped.
#[test]
fn flex_wrap_nested_outer_grow_inner_mixed() {
    let outer_block = LayoutNode::new(Style {
        size: SizeStyle {
            width: LengthOrAuto::Length(Length::Px(100.0)),
            height: LengthOrAuto::Length(Length::Px(30.0)),
            ..Default::default()
        },
        ..Default::default()
    });

    let outer_grow = LayoutNode::with_children(
        Style {
            item_style: ItemStyle {
                flex_grow: 1.0,
                ..Default::default()
            },
            size: SizeStyle {
                width: LengthOrAuto::Auto,
                height: LengthOrAuto::Length(Length::Px(30.0)),
                ..Default::default()
            },
            display: Display::OutsideInner {
                outer: OuterDisplay::Block,
                inner: InnerDisplay::Flex,
            },
            flex_direction: FlexDirection::Row,
            flex_wrap: FlexWrap::Wrap,
            ..Default::default()
        },
        [
            LayoutNode::with_children::<Vec<LayoutChild>, LayoutChild>(
                Style {
                    item_style: ItemStyle {
                        flex_grow: 1.0,
                        ..Default::default()
                    },
                    size: SizeStyle {
                        width: LengthOrAuto::Auto,
                        height: LengthOrAuto::Length(Length::Px(30.0)),
                        ..Default::default()
                    },
                    display: Display::OutsideInner {
                        outer: OuterDisplay::Block,
                        inner: InnerDisplay::Flex,
                    },
                    flex_direction: FlexDirection::Row,
                    ..Default::default()
                },
                vec![],
            ),
            LayoutNode::new(Style {
                size: SizeStyle {
                    width: LengthOrAuto::Length(Length::Px(200.0)),
                    height: LengthOrAuto::Length(Length::Px(30.0)),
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
                width: LengthOrAuto::Length(Length::Px(600.0)),
                height: LengthOrAuto::Auto,
                ..Default::default()
            },
            flex_direction: FlexDirection::Row,
            flex_wrap: FlexWrap::Wrap,
            ..Default::default()
        },
        [outer_block, outer_grow],
    );

    LayoutEngine::layout(&mut root, 800.0, 600.0);

    assert_eq!(block_box(node(&root, 0)).content_box.width, 100.0);
    assert_eq!(block_box(node(&root, 1)).content_box.width, 500.0);

    let inner_grow = node(node(&root, 1), 0);
    let fixed_child = node(node(&root, 1), 1);
    assert_eq!(block_box(inner_grow).content_box.width, 300.0);
    assert_eq!(block_box(fixed_child).content_box.width, 200.0);
}

// --- Deeper nested / column / shrink edge cases ---

// Column-direction wrap + grow: grow item fills remaining cross-axis space.
#[test]
fn flex_wrap_column_grow_fills_remaining_height() {
    // container 100x400, column wrap: fixed(100x100) + grow
    // grow fills 400 - 100 = 300 height
    let fixed = LayoutNode::new(Style {
        size: SizeStyle {
            width: LengthOrAuto::Length(Length::Px(100.0)),
            height: LengthOrAuto::Length(Length::Px(100.0)),
            ..Default::default()
        },
        ..Default::default()
    });

    let grow = LayoutNode::new(Style {
        item_style: ItemStyle {
            flex_grow: 1.0,
            ..Default::default()
        },
        size: SizeStyle {
            width: LengthOrAuto::Length(Length::Px(100.0)),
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
                height: LengthOrAuto::Length(Length::Px(400.0)),
                ..Default::default()
            },
            flex_direction: FlexDirection::Column,
            flex_wrap: FlexWrap::Wrap,
            ..Default::default()
        },
        [fixed, grow],
    );

    LayoutEngine::layout(&mut root, 800.0, 600.0);

    assert_eq!(block_box(node(&root, 0)).content_box.height, 100.0);
    assert_eq!(block_box(node(&root, 1)).content_box.height, 300.0);
}

// Shrink items wrap: fixed items that overflow wrap to next line.
#[test]
fn flex_wrap_shrink_items_wrap_to_next_line() {
    // container 300px: fixed(200) + fixed(200) -> second wraps
    let a = LayoutNode::new(Style {
        size: SizeStyle {
            width: LengthOrAuto::Length(Length::Px(200.0)),
            height: LengthOrAuto::Length(Length::Px(20.0)),
            ..Default::default()
        },
        ..Default::default()
    });
    let b = LayoutNode::new(Style {
        size: SizeStyle {
            width: LengthOrAuto::Length(Length::Px(200.0)),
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
                height: LengthOrAuto::Auto,
                ..Default::default()
            },
            flex_direction: FlexDirection::Row,
            flex_wrap: FlexWrap::Wrap,
            ..Default::default()
        },
        [a, b],
    );

    LayoutEngine::layout(&mut root, 800.0, 600.0);

    assert_eq!(block_box(node(&root, 0)).content_box.width, 200.0);
    assert_eq!(block_box(node(&root, 1)).content_box.width, 200.0);
    assert_eq!(block_box(node(&root, 1)).border_box.x, 0.0); // wraps to line 2 at x=0
}

// Grow item with basis auto (content-sized) wraps alone and fills line.
#[test]
fn flex_wrap_grow_basis_auto_wraps_and_fills_line() {
    // container 300px: fixed(250) + grow(basis auto, content 100px)
    // 250 + 100 = 350 > 300, so grow wraps to line 2 and fills 300px
    let fixed = LayoutNode::new(Style {
        size: SizeStyle {
            width: LengthOrAuto::Length(Length::Px(250.0)),
            height: LengthOrAuto::Length(Length::Px(20.0)),
            ..Default::default()
        },
        ..Default::default()
    });

    let grow = LayoutNode::with_children(
        Style {
            item_style: ItemStyle {
                flex_grow: 1.0,
                flex_basis: LengthOrAuto::Auto,
                ..Default::default()
            },
            size: SizeStyle {
                height: LengthOrAuto::Length(Length::Px(20.0)),
                ..Default::default()
            },
            display: Display::OutsideInner {
                outer: OuterDisplay::Block,
                inner: InnerDisplay::Flex,
            },
            flex_direction: FlexDirection::Row,
            ..Default::default()
        },
        [LayoutNode::new(Style {
            size: SizeStyle {
                width: LengthOrAuto::Length(Length::Px(100.0)),
                height: LengthOrAuto::Length(Length::Px(20.0)),
                ..Default::default()
            },
            ..Default::default()
        })],
    );

    let mut root = LayoutNode::with_children(
        Style {
            display: Display::OutsideInner {
                outer: OuterDisplay::Block,
                inner: InnerDisplay::Flex,
            },
            size: SizeStyle {
                width: LengthOrAuto::Length(Length::Px(300.0)),
                height: LengthOrAuto::Auto,
                ..Default::default()
            },
            flex_direction: FlexDirection::Row,
            flex_wrap: FlexWrap::Wrap,
            ..Default::default()
        },
        [fixed, grow],
    );

    LayoutEngine::layout(&mut root, 800.0, 600.0);

    assert_eq!(block_box(node(&root, 0)).content_box.width, 250.0);
    // grow item wraps to line 2 alone, fills 300px
    assert_eq!(block_box(node(&root, 1)).content_box.width, 300.0);
}

// --- Bug repro: nested grow(basis auto) does not propagate shrink/grow ---

// 3-level nesting with flex_basis:auto grow items.
// outer 900px: block(100) + outer_grow(grow:1, basis auto) => outer_grow = 800
//   outer_grow inner: middle_grow(grow:1, basis auto) + fixed(200)
//     => outer_grow の残り 300 => middle_grow = 800
//   middle_grow inner: inner_grow(grow:1, basis auto) + fixed_inner(300)
//     => middle_grow の残り 300 => inner_grow = 600
//
// BUG: outer_grow expands to full container width 900 instead of 800,
// because flex_basis:auto grow items don't respect the parent's remaining
// width propagation down the nesting.
#[test]
fn flex_wrap_nested_grow_basis_auto_propagates() {
    let outer_block = LayoutNode::new(Style {
        size: SizeStyle {
            width: LengthOrAuto::Length(Length::Px(100.0)),
            height: LengthOrAuto::Length(Length::Px(30.0)),
            ..Default::default()
        },
        ..Default::default()
    });

    let outer_grow = LayoutNode::with_children(
        Style {
            item_style: ItemStyle {
                flex_grow: 1.0,
                flex_basis: LengthOrAuto::Auto,
                ..Default::default()
            },
            size: SizeStyle {
                width: LengthOrAuto::Auto,
                height: LengthOrAuto::Length(Length::Px(30.0)),
                ..Default::default()
            },
            display: Display::OutsideInner {
                outer: OuterDisplay::Block,
                inner: InnerDisplay::Flex,
            },
            flex_direction: FlexDirection::Row,
            flex_wrap: FlexWrap::Wrap,
            ..Default::default()
        },
        [LayoutNode::with_children(
            Style {
                item_style: ItemStyle {
                    flex_grow: 1.0,
                    flex_basis: LengthOrAuto::Auto,
                    ..Default::default()
                },
                size: SizeStyle {
                    width: LengthOrAuto::Auto,
                    height: LengthOrAuto::Length(Length::Px(30.0)),
                    ..Default::default()
                },
                display: Display::OutsideInner {
                    outer: OuterDisplay::Block,
                    inner: InnerDisplay::Flex,
                },
                flex_direction: FlexDirection::Row,
                flex_wrap: FlexWrap::Wrap,
                ..Default::default()
            },
            [
                LayoutNode::with_children(
                    Style {
                        item_style: ItemStyle {
                            flex_grow: 1.0,
                            flex_basis: LengthOrAuto::Auto,
                            ..Default::default()
                        },
                        size: SizeStyle {
                            width: LengthOrAuto::Auto,
                            height: LengthOrAuto::Length(Length::Px(30.0)),
                            ..Default::default()
                        },
                        display: Display::OutsideInner {
                            outer: OuterDisplay::Block,
                            inner: InnerDisplay::Flex,
                        },
                        flex_direction: FlexDirection::Row,
                        ..Default::default()
                    },
                    [LayoutNode::new(Style {
                        size: SizeStyle {
                            width: LengthOrAuto::Length(Length::Px(300.0)),
                            height: LengthOrAuto::Length(Length::Px(30.0)),
                            ..Default::default()
                        },
                        ..Default::default()
                    })],
                ),
                LayoutNode::new(Style {
                    size: SizeStyle {
                        width: LengthOrAuto::Length(Length::Px(200.0)),
                        height: LengthOrAuto::Length(Length::Px(30.0)),
                        ..Default::default()
                    },
                    ..Default::default()
                }),
            ],
        )],
    );

    let mut root = LayoutNode::with_children(
        Style {
            display: Display::OutsideInner {
                outer: OuterDisplay::Block,
                inner: InnerDisplay::Flex,
            },
            size: SizeStyle {
                width: LengthOrAuto::Length(Length::Px(900.0)),
                height: LengthOrAuto::Auto,
                ..Default::default()
            },
            flex_direction: FlexDirection::Row,
            flex_wrap: FlexWrap::Wrap,
            ..Default::default()
        },
        [outer_block, outer_grow],
    );

    LayoutEngine::layout(&mut root, 800.0, 600.0);

    assert_eq!(block_box(node(&root, 0)).content_box.width, 100.0);
    assert_eq!(block_box(node(&root, 1)).content_box.width, 800.0);

    let middle = node(node(&root, 1), 0);
    let middle_fixed = node(middle, 1);
    assert_eq!(block_box(middle).content_box.width, 800.0);
    assert_eq!(block_box(middle_fixed).content_box.width, 200.0);

    let inner = node(middle, 0);
    let inner_fixed = node(inner, 0);
    assert_eq!(block_box(inner).content_box.width, 600.0);
    assert_eq!(block_box(inner_fixed).content_box.width, 300.0);
}
