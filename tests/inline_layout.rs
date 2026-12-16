mod common;
use common::*;
use ui_layout::*;

pub fn mock_inline_box() -> LayoutBox {
    LayoutBox::InlineBox(InlineBox {
        box_model: BoxModel {
            sticky_edges: None,
            border_box: rect(0.0, 0.0, 114.0, 20.0),
            padding_box: rect(2.0, 0.0, 110.0, 20.0),
            content_box: rect(6.0, 0.0, 100.0, 20.0),
            children_box: rect(6.0, 0.0, 100.0, 20.0),
        },
        line_spans: vec![
            LineSpan {
                x_range: 0.0..40.0,
                line_pos: (6.0, 0.0),
                line_index: 0,
            },
            LineSpan {
                x_range: 40.0..70.0,
                line_pos: (0.0, 20.0),
                line_index: 1,
            },
            LineSpan {
                x_range: 70.0..100.0,
                line_pos: (0.0, 40.0),
                line_index: 2,
            },
        ],
    })
}

#[test]
fn multiple_inline_flow() {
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
        Style {
            size: SizeStyle {
                width: Length::Px(200.0).into(),
                ..Default::default()
            },
            ..Default::default()
        },
        [first, second],
    );

    LayoutEngine::layout(&mut root, 200.0, 100.0);

    assert_eq!(inline_box_model(node(&root, 0)).border_box.x, 0.0);
    assert_eq!(inline_box_model(node(&root, 1)).border_box.x, 30.0);
}

#[test]
fn inline_margins_advance_the_following_inline_sibling() {
    let first = LayoutNode::with_children(
        Style {
            display: Display::parse("inline").unwrap(),
            spacing: Spacing {
                margin_left: Length::Px(5.0).into(),
                margin_right: Length::Px(7.0).into(),
                ..Default::default()
            },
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
        Style {
            size: SizeStyle {
                width: Length::Px(200.0).into(),
                ..Default::default()
            },
            ..Default::default()
        },
        [first, second],
    );

    LayoutEngine::layout(&mut root, 200.0, 100.0);

    assert_eq!(inline_box_model(node(&root, 0)).border_box.x, 5.0);
    assert_eq!(inline_box_model(node(&root, 1)).border_box.x, 42.0);
}

// --- ItemFragment API ---

#[test]
fn item_fragment_api_and_fragmentnode() {
    let frag = ItemFragment::Fragment(Fragment {
        width: 50.0,
        height: 20.0,
    });
    assert_eq!(frag.width(), 50.0);
    assert_eq!(frag.height(), 20.0);
    assert!(!frag.is_line_break());

    let lb = ItemFragment::LineBreak;
    assert_eq!(lb.width(), 0.0);
    assert_eq!(lb.height(), 0.0);
    assert!(lb.is_line_break());

    let fragment_node = FragmentNode {
        node: frag,
        placement: Placement {
            offset: (0.0, 0.0),
            line_index: 0,
        },
    };
    assert_eq!(fragment_node.node.width(), 50.0);
}

// --- Inline text wrapping ---

#[test]
fn inline_text_wraps_across_lines() {
    let block = LayoutNode::with_children(
        Style {
            size: SizeStyle {
                width: LengthOrAuto::Length(Length::Px(100.0)),
                height: LengthOrAuto::Auto,
                ..Default::default()
            },
            ..Default::default()
        },
        [LayoutNode::with_children(
            Style {
                display: Display::parse("inline").unwrap(),
                line_height: Length::Px(20.0),
                ..Default::default()
            },
            [
                fragment(28.0, 12.0),
                fragment(14.0, 12.0),
                fragment(7.0, 12.0),
                fragment(49.0, 12.0),
                fragment(77.0, 12.0),
                fragment(56.0, 12.0),
            ],
        )],
    );

    let mut root = LayoutNode::with_children(Style::default(), [block]);
    LayoutEngine::layout(&mut root, 800.0, 600.0);

    assert_eq!(block_box(&root).content_box.height, 60.0);

    let inline_node = node(node(&root, 0), 0);
    let boxes: Vec<BoxModel> = inline_node.layout_box.iter().collect();

    assert_eq!(boxes.len(), 3);
    assert_eq!(boxes[0].content_box.width, 98.0);
    assert_eq!(boxes[1].content_box.width, 77.0);
    assert_eq!(boxes[2].content_box.width, 56.0);
    for (i, b) in boxes.iter().enumerate() {
        assert_eq!(b.border_box.y, i as f32 * 20.0);
    }
}

// --- Line breaks ---

#[test]
fn inline_forced_line_break() {
    let block = LayoutNode::with_children(
        Style::default(),
        [LayoutNode::with_children(
            Style {
                display: Display::parse("inline").unwrap(),
                line_height: Length::Px(16.0),
                ..Default::default()
            },
            [
                fragment(30.0, 10.0),
                ItemFragment::LineBreak,
                fragment(40.0, 10.0),
            ],
        )],
    );

    let mut root = LayoutNode::with_children(Style::default(), [block]);
    LayoutEngine::layout(&mut root, 800.0, 600.0);

    let boxes: Vec<BoxModel> = node(node(&root, 0), 0).layout_box.iter().collect();
    assert_eq!(boxes.len(), 2);
    assert_eq!(boxes[0].content_box.width, 30.0);
    assert_eq!(boxes[0].border_box.y, 0.0);
    assert_eq!(boxes[1].content_box.width, 40.0);
    assert_eq!(boxes[1].border_box.x, 0.0);
    assert_eq!(boxes[1].border_box.y, 16.0);
}

#[test]
fn leading_linebreak_creates_empty_line_span() {
    let child = LayoutNode::with_children(
        Style {
            display: Display::parse("inline").unwrap(),
            line_height: Length::Px(16.0),
            ..Default::default()
        },
        [ItemFragment::LineBreak, fragment(40.0, 10.0)],
    );

    let mut root = LayoutNode::with_children(
        Style {
            size: SizeStyle {
                width: LengthOrAuto::Length(Length::Px(200.0)),
                ..Default::default()
            },
            ..Default::default()
        },
        [child],
    );

    LayoutEngine::layout(&mut root, 800.0, 600.0);

    let boxes: Vec<BoxModel> = node(&root, 0).layout_box.iter().collect();
    assert_eq!(boxes.len(), 2);
    assert_eq!(boxes[0].content_box.width, 0.0);
    assert_eq!(boxes[0].border_box.y, 0.0);
    assert_eq!(boxes[1].content_box.width, 40.0);
    assert_eq!(boxes[1].border_box.x, 0.0);
    assert_eq!(boxes[1].border_box.y, 16.0);
}

#[test]
fn trailing_linebreak_after_fragment() {
    let child = LayoutNode::with_children(
        Style {
            display: Display::parse("inline").unwrap(),
            line_height: Length::Px(16.0),
            ..Default::default()
        },
        [fragment(30.0, 10.0), ItemFragment::LineBreak],
    );

    let mut root = LayoutNode::with_children(
        Style {
            size: SizeStyle {
                width: LengthOrAuto::Length(Length::Px(200.0)),
                height: LengthOrAuto::Auto,
                ..Default::default()
            },
            ..Default::default()
        },
        [child],
    );

    LayoutEngine::layout(&mut root, 800.0, 600.0);

    let boxes: Vec<BoxModel> = node(&root, 0).layout_box.iter().collect();
    assert_eq!(boxes.len(), 1);
    assert_eq!(boxes[0].content_box.width, 30.0);
    assert_eq!(boxes[0].border_box.y, 0.0);

    let lb = node(&root, 0).children[1].fragment().unwrap();
    assert!(lb.node.is_line_break());
    assert_eq!(lb.placement.offset, (30.0, 0.0));
    assert_eq!(lb.placement.line_index, 0);
}

#[test]
fn multiple_consecutive_linebreaks() {
    let child = LayoutNode::with_children(
        Style {
            display: Display::parse("inline").unwrap(),
            line_height: Length::Px(16.0),
            ..Default::default()
        },
        [
            fragment(30.0, 10.0),
            ItemFragment::LineBreak,
            ItemFragment::LineBreak,
            fragment(40.0, 10.0),
        ],
    );

    let mut root = LayoutNode::with_children(
        Style {
            size: SizeStyle {
                width: LengthOrAuto::Length(Length::Px(200.0)),
                height: LengthOrAuto::Auto,
                ..Default::default()
            },
            ..Default::default()
        },
        [child],
    );

    LayoutEngine::layout(&mut root, 800.0, 600.0);

    let boxes: Vec<BoxModel> = node(&root, 0).layout_box.iter().collect();
    assert_eq!(boxes.len(), 3);
    assert_eq!(boxes[0].content_box.width, 30.0);
    assert_eq!(boxes[0].border_box.y, 0.0);
    assert_eq!(boxes[1].content_box.width, 0.0);
    assert_eq!(boxes[1].border_box.y, 16.0);
    assert_eq!(boxes[2].content_box.width, 40.0);
    assert_eq!(boxes[2].border_box.x, 0.0);
    assert_eq!(boxes[2].border_box.y, 32.0);
}

#[test]
fn linebreak_only() {
    let child = LayoutNode::with_children(
        Style {
            display: Display::parse("inline").unwrap(),
            line_height: Length::Px(16.0),
            ..Default::default()
        },
        [ItemFragment::LineBreak],
    );

    let mut root = LayoutNode::with_children(
        Style {
            size: SizeStyle {
                width: LengthOrAuto::Length(Length::Px(200.0)),
                height: LengthOrAuto::Auto,
                ..Default::default()
            },
            ..Default::default()
        },
        [child],
    );

    LayoutEngine::layout(&mut root, 800.0, 600.0);

    let boxes: Vec<BoxModel> = node(&root, 0).layout_box.iter().collect();
    assert_eq!(boxes.len(), 1);
    assert_eq!(boxes[0].content_box.width, 0.0);
}

// --- Nested block + inline ---

#[test]
fn nested_block_contains_inline_text() {
    let block = LayoutNode::with_children(
        Style {
            display: Display::parse("block").unwrap(),
            size: SizeStyle {
                width: LengthOrAuto::Length(Length::Px(200.0)),
                height: LengthOrAuto::Auto,
                ..Default::default()
            },
            spacing: Spacing {
                padding_left: Length::Px(16.0),
                padding_top: Length::Px(12.0),
                ..Default::default()
            },
            ..Default::default()
        },
        [LayoutNode::with_children(
            Style {
                display: Display::parse("block").unwrap(),
                size: SizeStyle {
                    width: LengthOrAuto::Length(Length::Px(150.0)),
                    height: LengthOrAuto::Auto,
                    ..Default::default()
                },
                spacing: Spacing {
                    padding_left: Length::Px(8.0),
                    ..Default::default()
                },
                ..Default::default()
            },
            [LayoutNode::with_children(
                Style {
                    display: Display::parse("inline").unwrap(),
                    line_height: Length::Px(20.0),
                    ..Default::default()
                },
                [fragment(35.0, 12.0)],
            )],
        )],
    );

    let mut root = LayoutNode::with_children(Style::default(), [block]);
    LayoutEngine::layout(&mut root, 800.0, 600.0);

    let inline_node = node(node(node(&root, 0), 0), 0);
    match &inline_node.layout_box {
        LayoutBox::InlineBox(inline) => {
            assert_eq!(inline.line_spans.len(), 1);
            assert_eq!(inline.line_spans[0].width(), 35.0);
        }
        _ => panic!("expected inline box"),
    }

    let outer = block_box(node(&root, 0));
    assert_eq!(outer.content_box.x, 16.0);
    assert_eq!(outer.content_box.y, 12.0);
}

#[test]
fn inline_contains_block_contains_inline() {
    let inner_inline = LayoutNode::with_children(
        Style {
            display: Display::parse("inline").unwrap(),
            line_height: Length::Px(20.0),
            ..Default::default()
        },
        [fragment(50.0, 15.0)],
    );

    let middle_block = LayoutNode::with_children(
        Style {
            display: Display::parse("block").unwrap(),
            size: SizeStyle {
                width: LengthOrAuto::Auto,
                height: LengthOrAuto::Auto,
                ..Default::default()
            },
            ..Default::default()
        },
        [inner_inline],
    );

    let outer_inline = LayoutNode::with_children(
        Style {
            display: Display::parse("inline").unwrap(),
            line_height: Length::Px(20.0),
            ..Default::default()
        },
        [middle_block],
    );

    let mut root = LayoutNode::with_children(
        Style {
            size: SizeStyle {
                width: LengthOrAuto::Length(Length::Px(200.0)),
                height: LengthOrAuto::Auto,
                ..Default::default()
            },
            ..Default::default()
        },
        [outer_inline],
    );

    LayoutEngine::layout(&mut root, 800.0, 600.0);

    assert_eq!(block_box(&root).content_box.height, 20.0);
}

// --- Multiple inline siblings ---

#[test]
fn multiple_inline_siblings_in_block() {
    let block = LayoutNode::with_children(
        Style {
            display: Display::parse("block").unwrap(),
            size: SizeStyle {
                width: LengthOrAuto::Length(Length::Px(200.0)),
                height: LengthOrAuto::Auto,
                ..Default::default()
            },
            ..Default::default()
        },
        [
            LayoutNode::with_children(
                Style {
                    display: Display::parse("inline").unwrap(),
                    line_height: Length::Px(20.0),
                    ..Default::default()
                },
                [fragment(35.0, 12.0)],
            ),
            LayoutNode::with_children(
                Style {
                    display: Display::parse("inline").unwrap(),
                    line_height: Length::Px(20.0),
                    ..Default::default()
                },
                [fragment(35.0, 12.0)],
            ),
        ],
    );

    let mut root = LayoutNode::with_children(Style::default(), [block]);
    LayoutEngine::layout(&mut root, 800.0, 600.0);

    let hello_boxes: Vec<BoxModel> = node(node(&root, 0), 0).layout_box.iter().collect();
    let world_boxes: Vec<BoxModel> = node(node(&root, 0), 1).layout_box.iter().collect();

    assert!(!hello_boxes.is_empty());
    assert_eq!(hello_boxes[0].border_box.x, 0.0);
    assert_eq!(hello_boxes[0].border_box.y, 0.0);
    assert_eq!(hello_boxes[0].content_box.width, 35.0);
    assert_eq!(world_boxes[0].border_box.x, 35.0);
    assert_eq!(world_boxes[0].border_box.y, 0.0);
    assert_eq!(world_boxes[0].content_box.width, 35.0);
}

#[test]
fn inline_sibling_wraps_to_next_line() {
    let inline1 = LayoutNode::with_children(
        Style {
            display: Display::parse("inline").unwrap(),
            line_height: Length::Px(20.0),
            ..Default::default()
        },
        [fragment(70.0, 15.0)],
    );

    let inline2 = LayoutNode::with_children(
        Style {
            display: Display::parse("inline").unwrap(),
            line_height: Length::Px(20.0),
            ..Default::default()
        },
        [fragment(50.0, 15.0)],
    );

    let mut root = LayoutNode::with_children(
        Style {
            size: SizeStyle {
                width: LengthOrAuto::Length(Length::Px(100.0)),
                height: LengthOrAuto::Auto,
                ..Default::default()
            },
            ..Default::default()
        },
        [inline1, inline2],
    );

    LayoutEngine::layout(&mut root, 800.0, 600.0);

    let c1: Vec<BoxModel> = node(&root, 0).layout_box.iter().collect();
    let c2: Vec<BoxModel> = node(&root, 1).layout_box.iter().collect();

    assert_eq!(c1.len(), 1);
    assert_eq!(c1[0].border_box.y, 0.0);
    assert_eq!(c2.len(), 1);
    assert_eq!(c2[0].border_box.x, 0.0);
    assert_eq!(c2[0].border_box.y, 20.0);
    assert_eq!(block_box(&root).content_box.height, 40.0);
}

// --- Single-line inline ---

#[test]
fn inline_fragments_on_single_line() {
    let child = LayoutNode::with_children(
        Style {
            display: Display::parse("inline").unwrap(),
            spacing: Spacing {
                padding_left: Length::Px(5.0),
                padding_right: Length::Px(5.0),
                border_left: Length::Px(2.0),
                border_right: Length::Px(2.0),
                ..Default::default()
            },
            ..Default::default()
        },
        [
            fragment(30.0, 20.0),
            fragment(40.0, 25.0),
            fragment(35.0, 15.0),
        ],
    );

    let mut root = LayoutNode::with_children(Style::default(), [child]);
    LayoutEngine::layout(&mut root, 800.0, 600.0);

    let boxes: Vec<BoxModel> = root.children[0].node().unwrap().layout_box.iter().collect();
    assert_eq!(boxes.len(), 1);
    assert_eq!(boxes[0].content_box.width, 105.0);
    assert_eq!(boxes[0].border_box.width, 105.0 + 14.0);
}

// --- Multi-line inline wrapping ---

#[test]
fn inline_fragments_wrap_into_line_boxes_with_max_line_width() {
    let child = LayoutNode::with_children(
        Style {
            display: Display::parse("inline").unwrap(),
            line_height: Length::Px(20.0),
            ..Default::default()
        },
        [
            fragment(60.0, 10.0),
            fragment(50.0, 10.0),
            fragment(30.0, 10.0),
        ],
    );

    let mut root = LayoutNode::with_children(
        Style {
            size: SizeStyle {
                width: LengthOrAuto::Length(Length::Px(100.0)),
                ..Default::default()
            },
            ..Default::default()
        },
        [child],
    );

    LayoutEngine::layout(&mut root, 800.0, 600.0);

    let child = node(&root, 0);
    assert_eq!(child.layout_box.width_box(), 80.0);
    assert_eq!(child.layout_box.height_box(), 40.0);

    let boxes: Vec<BoxModel> = child.layout_box.iter().collect();
    assert_eq!(boxes.len(), 2);
    assert_eq!(boxes[0].content_box.width, 60.0);
    assert_eq!(boxes[0].border_box.y, 0.0);
    assert_eq!(boxes[1].content_box.width, 80.0);
    assert_eq!(boxes[1].border_box.y, 20.0);
}

// --- Inline padding / border ---

#[test]
fn inline_padding_and_border_are_applied_only_to_outer_edges_when_split() {
    let child = LayoutNode::with_children(
        Style {
            display: Display::parse("inline").unwrap(),
            line_height: Length::Px(20.0),
            spacing: Spacing {
                padding_left: Length::Px(4.0),
                padding_right: Length::Px(6.0),
                border_left: Length::Px(2.0),
                border_right: Length::Px(3.0),
                ..Default::default()
            },
            ..Default::default()
        },
        [fragment(70.0, 10.0), fragment(50.0, 10.0)],
    );

    let mut root = LayoutNode::with_children(
        Style {
            size: SizeStyle {
                width: LengthOrAuto::Length(Length::Px(100.0)),
                ..Default::default()
            },
            ..Default::default()
        },
        [child],
    );

    LayoutEngine::layout(&mut root, 800.0, 600.0);

    let boxes: Vec<BoxModel> = node(&root, 0).layout_box.iter().collect();
    assert_eq!(boxes.len(), 2);
    assert_eq!(boxes[0].content_box.width, 70.0);
    assert_eq!(boxes[0].border_box.width, 76.0);
    assert_eq!(boxes[1].content_box.width, 50.0);
    assert_eq!(boxes[1].border_box.width, 59.0);
}

// --- Inline height in block parent ---

#[test]
fn inline_multi_line_height_reflected_in_block_parent() {
    let inline = LayoutNode::with_children(
        Style {
            display: Display::parse("inline").unwrap(),
            line_height: Length::Px(20.0),
            ..Default::default()
        },
        [
            fragment(28.0, 12.0),
            fragment(14.0, 12.0),
            fragment(7.0, 12.0),
            fragment(49.0, 12.0),
            fragment(77.0, 12.0),
            fragment(56.0, 12.0),
        ],
    );

    let mut root = LayoutNode::with_children(
        Style {
            size: SizeStyle {
                width: LengthOrAuto::Length(Length::Px(100.0)),
                height: LengthOrAuto::Auto,
                ..Default::default()
            },
            ..Default::default()
        },
        [inline],
    );

    LayoutEngine::layout(&mut root, 800.0, 600.0);

    assert_eq!(block_box(&root).content_box.height, 60.0);

    let inline_boxes: Vec<BoxModel> = node(&root, 0).layout_box.iter().collect();
    assert_eq!(inline_boxes.len(), 3);
    for (i, b) in inline_boxes.iter().enumerate() {
        assert_eq!(b.border_box.y, i as f32 * 20.0);
    }
}

#[test]
fn block_with_multiline_inline_then_block_node() {
    let inline = LayoutNode::with_children(
        Style {
            display: Display::parse("inline").unwrap(),
            line_height: Length::Px(20.0),
            ..Default::default()
        },
        [
            fragment(60.0, 10.0),
            fragment(50.0, 10.0),
            fragment(30.0, 10.0),
        ],
    );

    let block_child = LayoutNode::new(Style {
        display: Display::parse("block").unwrap(),
        size: SizeStyle {
            width: LengthOrAuto::Length(Length::Px(100.0)),
            height: LengthOrAuto::Length(Length::Px(100.0)),
            ..Default::default()
        },
        ..Default::default()
    });

    let mut root = LayoutNode::with_children(
        Style {
            size: SizeStyle {
                width: LengthOrAuto::Length(Length::Px(100.0)),
                height: LengthOrAuto::Auto,
                ..Default::default()
            },
            ..Default::default()
        },
        [inline, block_child],
    );

    LayoutEngine::layout(&mut root, 800.0, 600.0);

    assert_eq!(root.layout_box.height_box(), 140.0);
    assert_eq!(block_box(node(&root, 1)).border_box.y, 40.0);
}

// --- Inline with block child ---

#[test]
fn inline_with_block_child_height_reflected() {
    let inner_block = LayoutNode::new(Style {
        size: SizeStyle {
            width: LengthOrAuto::Length(Length::Px(100.0)),
            height: LengthOrAuto::Length(Length::Px(40.0)),
            ..Default::default()
        },
        ..Default::default()
    });

    let inline_wrapper = LayoutNode::with_children(
        Style {
            display: Display::parse("inline").unwrap(),
            line_height: Length::Px(20.0),
            ..Default::default()
        },
        [inner_block],
    );

    let mut root = LayoutNode::with_children(
        Style {
            size: SizeStyle {
                width: LengthOrAuto::Length(Length::Px(200.0)),
                height: LengthOrAuto::Auto,
                ..Default::default()
            },
            ..Default::default()
        },
        [inline_wrapper],
    );

    LayoutEngine::layout(&mut root, 800.0, 600.0);

    assert_eq!(block_box(&root).content_box.height, 40.0);

    let inline_boxes: Vec<BoxModel> = node(&root, 0).layout_box.iter().collect();
    assert_eq!(inline_boxes.len(), 1);
    assert_eq!(inline_boxes[0].border_box.height, 40.0);
}

#[test]
fn inline_with_fragment_then_block_node() {
    let inner_block = LayoutNode::new(Style {
        display: Display::parse("block").unwrap(),
        size: SizeStyle {
            width: LengthOrAuto::Length(Length::Px(80.0)),
            height: LengthOrAuto::Length(Length::Px(30.0)),
            ..Default::default()
        },
        ..Default::default()
    });

    let inline_wrapper = LayoutNode::with_children(
        Style {
            display: Display::parse("inline").unwrap(),
            line_height: Length::Px(20.0),
            ..Default::default()
        },
        [
            LayoutChild::from(fragment(40.0, 15.0)),
            LayoutChild::from(inner_block),
        ],
    );

    let mut root = LayoutNode::with_children(
        Style {
            size: SizeStyle {
                width: LengthOrAuto::Length(Length::Px(200.0)),
                height: LengthOrAuto::Auto,
                ..Default::default()
            },
            ..Default::default()
        },
        [inline_wrapper],
    );

    LayoutEngine::layout(&mut root, 800.0, 600.0);

    assert_eq!(block_box(&root).content_box.height, 50.0);
}

// --- Merge scenarios ---

#[test]
fn push_or_merge_merges_continuation_spans_from_child_inline() {
    let inline1 = LayoutNode::with_children(
        Style {
            display: Display::parse("inline").unwrap(),
            line_height: Length::Px(20.0),
            ..Default::default()
        },
        [fragment(30.0, 10.0)],
    );
    let inline2 = LayoutNode::with_children(
        Style {
            display: Display::parse("inline").unwrap(),
            line_height: Length::Px(20.0),
            ..Default::default()
        },
        [fragment(40.0, 10.0)],
    );

    let parent = LayoutNode::with_children(
        Style {
            display: Display::parse("inline").unwrap(),
            line_height: Length::Px(20.0),
            ..Default::default()
        },
        [LayoutChild::from(inline1), LayoutChild::from(inline2)],
    );

    let mut root = LayoutNode::with_children(
        Style {
            size: SizeStyle {
                width: LengthOrAuto::Length(Length::Px(200.0)),
                ..Default::default()
            },
            ..Default::default()
        },
        [parent],
    );

    LayoutEngine::layout(&mut root, 800.0, 600.0);

    let pboxes: Vec<BoxModel> = node(&root, 0).layout_box.iter().collect();
    assert_eq!(pboxes.len(), 1);
    assert_eq!(pboxes[0].content_box.width, 70.0);
    assert_eq!(pboxes[0].border_box.y, 0.0);
}

#[test]
fn push_or_merge_does_not_merge_spans_on_different_lines() {
    let inline1 = LayoutNode::with_children(
        Style {
            display: Display::parse("inline").unwrap(),
            line_height: Length::Px(20.0),
            ..Default::default()
        },
        [fragment(70.0, 10.0)],
    );
    let inline2 = LayoutNode::with_children(
        Style {
            display: Display::parse("inline").unwrap(),
            line_height: Length::Px(20.0),
            ..Default::default()
        },
        [fragment(50.0, 10.0)],
    );
    let inline3 = LayoutNode::with_children(
        Style {
            display: Display::parse("inline").unwrap(),
            line_height: Length::Px(20.0),
            ..Default::default()
        },
        [fragment(40.0, 10.0)],
    );

    let parent = LayoutNode::with_children(
        Style {
            display: Display::parse("inline").unwrap(),
            line_height: Length::Px(20.0),
            ..Default::default()
        },
        [inline1, inline2, inline3],
    );

    let mut root = LayoutNode::with_children(
        Style {
            size: SizeStyle {
                width: LengthOrAuto::Length(Length::Px(100.0)),
                ..Default::default()
            },
            ..Default::default()
        },
        [parent],
    );

    LayoutEngine::layout(&mut root, 800.0, 600.0);

    let pboxes: Vec<BoxModel> = node(&root, 0).layout_box.iter().collect();

    assert_eq!(pboxes.len(), 2);
    assert_eq!(pboxes[0].content_box.width, 70.0);
    assert_eq!(pboxes[0].border_box.y, 0.0);
    assert_eq!(pboxes[1].content_box.width, 90.0);
    assert_eq!(pboxes[1].border_box.y, 20.0);
}

// --- Line index ---

#[test]
fn line_index_is_local_within_each_inline_box() {
    let nested = LayoutNode::with_children(
        Style {
            display: Display::parse("inline").unwrap(),
            line_height: Length::Px(20.0),
            ..Default::default()
        },
        [fragment(30.0, 10.0), fragment(50.0, 10.0)],
    );

    let parent = LayoutNode::with_children(
        Style {
            display: Display::parse("inline").unwrap(),
            line_height: Length::Px(20.0),
            ..Default::default()
        },
        [
            LayoutChild::from(fragment(40.0, 10.0)),
            LayoutChild::from(nested),
        ],
    );

    let mut root = LayoutNode::with_children(
        Style {
            size: SizeStyle {
                width: LengthOrAuto::Length(Length::Px(100.0)),
                ..Default::default()
            },
            ..Default::default()
        },
        [parent],
    );

    LayoutEngine::layout(&mut root, 800.0, 600.0);

    let pboxes: Vec<BoxModel> = node(&root, 0).layout_box.iter().collect();
    assert_eq!(pboxes.len(), 2);
    let nboxes: Vec<BoxModel> = node(node(&root, 0), 1).layout_box.iter().collect();
    assert_eq!(nboxes.len(), 2);

    assert_eq!(pboxes[0].content_box.width, 70.0);
    assert_eq!(pboxes[0].border_box.y, 0.0);
    assert_eq!(pboxes[1].content_box.width, 50.0);
    assert_eq!(pboxes[1].border_box.y, 20.0);

    assert_eq!(nboxes[0].content_box.width, 30.0);
    assert_eq!(nboxes[0].border_box.y, 0.0);
    assert_eq!(nboxes[1].content_box.width, 50.0);
    assert_eq!(nboxes[1].border_box.y, 20.0);
}

#[test]
fn inline_with_mixed_fragments_and_inline_node_line_index() {
    let inline_span = LayoutNode::with_children(
        Style {
            display: Display::parse("inline").unwrap(),
            line_height: Length::Px(20.0),
            ..Default::default()
        },
        [fragment(30.0, 15.0)],
    );

    let mut root = LayoutNode::with_children(
        Style {
            size: SizeStyle {
                width: LengthOrAuto::Length(Length::Px(800.0)),
                height: LengthOrAuto::Auto,
                ..Default::default()
            },
            ..Default::default()
        },
        [LayoutNode::with_children(
            Style {
                display: Display::parse("block").unwrap(),
                size: SizeStyle {
                    width: LengthOrAuto::Auto,
                    height: LengthOrAuto::Auto,
                    ..Default::default()
                },
                ..Default::default()
            },
            [
                LayoutChild::from(fragment(50.0, 15.0)),
                LayoutChild::from(fragment(30.0, 15.0)),
                LayoutChild::from(inline_span),
                LayoutChild::from(fragment(40.0, 15.0)),
                LayoutChild::from(fragment(20.0, 15.0)),
            ],
        )],
    );

    LayoutEngine::layout(&mut root, 800.0, 600.0);

    let block = node(&root, 0);
    assert_eq!(block_box(block).content_box.height, 20.0);

    let frag3 = block.children[3].fragment().unwrap();
    let frag4 = block.children[4].fragment().unwrap();

    assert_eq!(
        frag3.placement.line_index, 0,
        "fragment after inline node should be on line 0"
    );
    assert_eq!(
        frag4.placement.line_index, 0,
        "second after-inline fragment should also be on line 0"
    );
    assert_eq!(frag3.placement.offset.1, 0.0);
    assert_eq!(frag4.placement.offset.1, 0.0);
}

// --- LayoutBox iterator ---

#[test]
fn borrowed_layout_box_iter_tracks_remaining_len() {
    let layout_box = mock_inline_box();
    let mut iter = layout_box.iter();

    assert_eq!(iter.len(), 3);
    assert_eq!(iter.size_hint(), (3, Some(3)));

    let first = iter.next().unwrap();
    assert_eq!(first.content_box.width, 40.0);
    assert_eq!(iter.len(), 2);

    let last = iter.next_back().unwrap();
    assert_eq!(last.content_box.width, 30.0);
    assert_eq!(iter.len(), 1);

    let middle = iter.next().unwrap();
    assert_eq!(middle.content_box.width, 30.0);
    assert_eq!(iter.len(), 0);
    assert!(iter.next().is_none());
}

// --- LayoutBox helper methods ---

#[test]
fn layout_box_width_height_variants() {
    let none = LayoutBox::None;
    assert_eq!(none.width(), 0.0);
    assert_eq!(none.height(), 0.0);

    let block = LayoutBox::BlockBox(BoxModel {
        sticky_edges: None,
        border_box: rect(0.0, 0.0, 100.0, 50.0),
        padding_box: rect(0.0, 0.0, 100.0, 50.0),
        content_box: rect(0.0, 0.0, 100.0, 50.0),
        children_box: rect(0.0, 0.0, 100.0, 50.0),
    });
    assert_eq!(block.width(), 100.0);
    assert_eq!(block.height(), 50.0);
    assert_eq!(block.width_box(), 100.0);
    assert_eq!(block.height_box(), 50.0);

    let inline = mock_inline_box();
    // width/height return raw box_model border_box dimensions
    assert_eq!(inline.width(), 114.0);
    assert_eq!(inline.height(), 20.0);
    // width_box/height_box account for line spans
    assert_eq!(inline.width_box(), 40.0);
    assert_eq!(inline.height_box(), 60.0);
}

#[test]
fn layout_box_is_empty_and_len() {
    assert!(LayoutBox::None.is_empty());
    assert_eq!(LayoutBox::None.len(), 0);

    let block = LayoutBox::BlockBox(BoxModel {
        sticky_edges: None,
        border_box: rect(0.0, 0.0, 100.0, 50.0),
        padding_box: rect(0.0, 0.0, 100.0, 50.0),
        content_box: rect(0.0, 0.0, 100.0, 50.0),
        children_box: rect(0.0, 0.0, 100.0, 50.0),
    });
    assert!(!block.is_empty());
    assert_eq!(block.len(), 1);

    let inline = mock_inline_box();
    assert!(!inline.is_empty());
    assert_eq!(inline.len(), 3);

    let inline_empty = LayoutBox::InlineBox(InlineBox {
        box_model: BoxModel {
            sticky_edges: None,
            border_box: rect(0.0, 0.0, 50.0, 20.0),
            padding_box: rect(0.0, 0.0, 50.0, 20.0),
            content_box: rect(0.0, 0.0, 50.0, 20.0),
            children_box: rect(0.0, 0.0, 50.0, 20.0),
        },
        line_spans: vec![],
    });
    assert!(!inline_empty.is_empty());
    assert_eq!(inline_empty.len(), 1);
}

// --- FragmentNode helpers ---

#[test]
fn fragment_node_new_creates_with_default_placement() {
    let frag = ItemFragment::Fragment(Fragment {
        width: 30.0,
        height: 15.0,
    });
    let node = FragmentNode::new(frag);
    assert_eq!(node.node.width(), 30.0);
    assert_eq!(node.node.height(), 15.0);
    assert_eq!(node.placement, Placement::default());
}

#[test]
fn fragment_node_from_item_fragment() {
    let frag = ItemFragment::Fragment(Fragment {
        width: 20.0,
        height: 10.0,
    });
    let node: FragmentNode = frag.into();
    assert_eq!(node.node.width(), 20.0);
}

#[test]
fn line_span_width() {
    let span = LineSpan {
        x_range: 10.0..50.0,
        line_pos: (10.0, 0.0),
        line_index: 0,
    };
    assert_eq!(span.width(), 40.0);

    let zero = LineSpan {
        x_range: 10.0..10.0,
        line_pos: (10.0, 0.0),
        line_index: 0,
    };
    assert_eq!(zero.width(), 0.0);
}

#[test]
fn owned_layout_box_into_iter_yields_line_boxes_lazily() {
    let mut iter = mock_inline_box().into_iter();

    assert_eq!(iter.len(), 3);

    let first = iter.next().unwrap();
    assert_eq!(first.border_box.y, 0.0);
    assert_eq!(first.content_box.width, 40.0);

    let second = iter.next().unwrap();
    assert_eq!(second.border_box.y, 20.0);
    assert_eq!(second.content_box.width, 30.0);

    let third = iter.next().unwrap();
    assert_eq!(third.border_box.y, 40.0);
    assert_eq!(third.content_box.width, 30.0);

    assert_eq!(iter.len(), 0);
    assert!(iter.next().is_none());
}

// --- Line break inside nested inline child ---

#[test]
fn nested_inline_child_with_linebreak() {
    let child_inline = LayoutNode::with_children(
        Style {
            display: Display::parse("inline").unwrap(),
            line_height: Length::Px(16.0),
            ..Default::default()
        },
        [
            fragment(30.0, 10.0),
            ItemFragment::LineBreak,
            fragment(40.0, 10.0),
        ],
    );

    let parent_inline = LayoutNode::with_children(
        Style {
            display: Display::parse("inline").unwrap(),
            line_height: Length::Px(16.0),
            ..Default::default()
        },
        [
            LayoutChild::from(child_inline),
            LayoutChild::from(fragment(50.0, 10.0)),
        ],
    );

    let mut root = LayoutNode::with_children(
        Style {
            size: SizeStyle {
                width: LengthOrAuto::Length(Length::Px(200.0)),
                height: LengthOrAuto::Auto,
                ..Default::default()
            },
            ..Default::default()
        },
        [parent_inline],
    );

    LayoutEngine::layout(&mut root, 800.0, 600.0);

    let boxes: Vec<BoxModel> = node(&root, 0).layout_box.iter().collect();
    assert_eq!(boxes.len(), 2);
    assert_eq!(boxes[0].content_box.width, 30.0);
    assert_eq!(boxes[0].border_box.y, 0.0);
    assert_eq!(boxes[1].content_box.width, 90.0);
    assert_eq!(boxes[1].border_box.x, 0.0);
    assert_eq!(boxes[1].border_box.y, 16.0);
}

#[test]
fn nested_inline_child_with_trailing_linebreak() {
    let child_inline = LayoutNode::with_children(
        Style {
            display: Display::parse("inline").unwrap(),
            line_height: Length::Px(16.0),
            ..Default::default()
        },
        [fragment(30.0, 10.0), ItemFragment::LineBreak],
    );

    let parent_inline = LayoutNode::with_children(
        Style {
            display: Display::parse("inline").unwrap(),
            line_height: Length::Px(16.0),
            ..Default::default()
        },
        [
            LayoutChild::from(child_inline),
            LayoutChild::from(fragment(50.0, 10.0)),
        ],
    );

    let mut root = LayoutNode::with_children(
        Style {
            size: SizeStyle {
                width: LengthOrAuto::Length(Length::Px(200.0)),
                height: LengthOrAuto::Auto,
                ..Default::default()
            },
            ..Default::default()
        },
        [parent_inline],
    );

    LayoutEngine::layout(&mut root, 800.0, 600.0);

    let boxes: Vec<BoxModel> = node(&root, 0).layout_box.iter().collect();
    assert_eq!(boxes.len(), 2);
    assert_eq!(boxes[0].content_box.width, 30.0);
    assert_eq!(boxes[0].border_box.y, 0.0);
    assert_eq!(boxes[1].content_box.width, 50.0);
    assert_eq!(boxes[1].border_box.x, 0.0);
    assert_eq!(boxes[1].border_box.y, 16.0);
}

#[test]
fn nested_inline_child_linebreak_only() {
    let child_inline = LayoutNode::with_children(
        Style {
            display: Display::parse("inline").unwrap(),
            line_height: Length::Px(16.0),
            ..Default::default()
        },
        [ItemFragment::LineBreak],
    );

    let parent_inline = LayoutNode::with_children(
        Style {
            display: Display::parse("inline").unwrap(),
            line_height: Length::Px(16.0),
            ..Default::default()
        },
        [
            LayoutChild::from(child_inline),
            LayoutChild::from(fragment(50.0, 10.0)),
        ],
    );

    let mut root = LayoutNode::with_children(
        Style {
            size: SizeStyle {
                width: LengthOrAuto::Length(Length::Px(200.0)),
                height: LengthOrAuto::Auto,
                ..Default::default()
            },
            ..Default::default()
        },
        [parent_inline],
    );

    LayoutEngine::layout(&mut root, 800.0, 600.0);

    let boxes: Vec<BoxModel> = node(&root, 0).layout_box.iter().collect();
    assert_eq!(boxes.len(), 2);
    assert_eq!(boxes[0].content_box.width, 0.0);
    assert_eq!(boxes[0].border_box.y, 0.0);
    assert_eq!(boxes[1].content_box.width, 50.0);
    assert_eq!(boxes[1].border_box.y, 16.0);
}

// --- Deeply nested LineBreak propagation ---

#[test]
fn nested_inline_grandchild_with_linebreak() {
    let l2 = LayoutNode::with_children(
        Style {
            display: Display::parse("inline").unwrap(),
            line_height: Length::Px(16.0),
            ..Default::default()
        },
        [
            fragment(30.0, 10.0),
            ItemFragment::LineBreak,
            fragment(40.0, 10.0),
        ],
    );

    let l1 = LayoutNode::with_children(
        Style {
            display: Display::parse("inline").unwrap(),
            line_height: Length::Px(16.0),
            ..Default::default()
        },
        [LayoutChild::from(l2)],
    );

    let mut root = LayoutNode::with_children(
        Style {
            size: SizeStyle {
                width: LengthOrAuto::Length(Length::Px(200.0)),
                height: LengthOrAuto::Auto,
                ..Default::default()
            },
            ..Default::default()
        },
        [l1],
    );

    LayoutEngine::layout(&mut root, 800.0, 600.0);

    let boxes: Vec<BoxModel> = node(&root, 0).layout_box.iter().collect();
    assert_eq!(boxes.len(), 2, "L1 should have 2 line boxes");
    assert_eq!(boxes[0].content_box.width, 30.0);
    assert_eq!(boxes[0].border_box.y, 0.0);
    assert_eq!(boxes[1].content_box.width, 40.0);
    assert_eq!(boxes[1].border_box.x, 0.0);
    assert_eq!(boxes[1].border_box.y, 16.0);
    assert_eq!(block_box(&root).content_box.height, 32.0);
}

#[test]
fn nested_inline_grandchild_linebreak_with_sibling_at_parent() {
    let l2 = LayoutNode::with_children(
        Style {
            display: Display::parse("inline").unwrap(),
            line_height: Length::Px(16.0),
            ..Default::default()
        },
        [fragment(30.0, 10.0), ItemFragment::LineBreak],
    );

    let l1 = LayoutNode::with_children(
        Style {
            display: Display::parse("inline").unwrap(),
            line_height: Length::Px(16.0),
            ..Default::default()
        },
        [
            LayoutChild::from(l2),
            LayoutChild::from(fragment(50.0, 10.0)),
        ],
    );

    let mut root = LayoutNode::with_children(
        Style {
            size: SizeStyle {
                width: LengthOrAuto::Length(Length::Px(200.0)),
                height: LengthOrAuto::Auto,
                ..Default::default()
            },
            ..Default::default()
        },
        [l1],
    );

    LayoutEngine::layout(&mut root, 800.0, 600.0);

    let boxes: Vec<BoxModel> = node(&root, 0).layout_box.iter().collect();
    assert_eq!(boxes.len(), 2, "L1 should have 2 line boxes");
    assert_eq!(boxes[0].content_box.width, 30.0);
    assert_eq!(boxes[0].border_box.y, 0.0);
    assert_eq!(boxes[1].content_box.width, 50.0);
    assert_eq!(boxes[1].border_box.x, 0.0);
    assert_eq!(boxes[1].border_box.y, 16.0);
    assert_eq!(block_box(&root).content_box.height, 32.0);
}

#[test]
fn nested_inline_grandchild_linebreak_with_preceding_sibling() {
    let l2 = LayoutNode::with_children(
        Style {
            display: Display::parse("inline").unwrap(),
            line_height: Length::Px(16.0),
            ..Default::default()
        },
        [
            fragment(30.0, 10.0),
            ItemFragment::LineBreak,
            fragment(40.0, 10.0),
        ],
    );

    let l1 = LayoutNode::with_children(
        Style {
            display: Display::parse("inline").unwrap(),
            line_height: Length::Px(16.0),
            ..Default::default()
        },
        [
            LayoutChild::from(fragment(20.0, 10.0)),
            LayoutChild::from(l2),
        ],
    );

    let mut root = LayoutNode::with_children(
        Style {
            size: SizeStyle {
                width: LengthOrAuto::Length(Length::Px(200.0)),
                height: LengthOrAuto::Auto,
                ..Default::default()
            },
            ..Default::default()
        },
        [l1],
    );

    LayoutEngine::layout(&mut root, 800.0, 600.0);

    let boxes: Vec<BoxModel> = node(&root, 0).layout_box.iter().collect();
    assert_eq!(boxes.len(), 2, "L1 should have 2 line boxes");
    assert_eq!(boxes[0].content_box.width, 50.0);
    assert_eq!(boxes[0].border_box.y, 0.0);
    assert_eq!(boxes[1].content_box.width, 40.0);
    assert_eq!(boxes[1].border_box.x, 20.0);
    assert_eq!(boxes[1].border_box.y, 16.0);
    assert_eq!(block_box(&root).content_box.height, 32.0);
}

#[test]
fn deeply_nested_linebreak_should_propagate_to_parent() {
    // Verifies that a trailing LineBreak inside a deeply nested inline (4 levels)
    // propagates its line advance to the block parent's height.
    //
    // Structure:
    //   block > L1(inline) > [frag(30), L2(inline) > [L3(inline) > [frag(40), L4(inline) > [LineBreak]]]]
    //
    // The LineBreak in L4 advances the cursor to a new (empty) line.  The block
    // parent must account for this extra line height (32px = 2 lines x 16px).
    // L1's line boxes remain unchanged (1 merged span) because the trailing
    // LineBreak creates no new line span.

    let l4 = LayoutNode::with_children(
        Style {
            display: Display::parse("inline").unwrap(),
            line_height: Length::Px(16.0),
            ..Default::default()
        },
        [ItemFragment::LineBreak],
    );

    let l3 = LayoutNode::with_children(
        Style {
            display: Display::parse("inline").unwrap(),
            line_height: Length::Px(16.0),
            ..Default::default()
        },
        [
            LayoutChild::from(fragment(40.0, 10.0)),
            LayoutChild::from(l4),
        ],
    );

    let l2 = LayoutNode::with_children(
        Style {
            display: Display::parse("inline").unwrap(),
            line_height: Length::Px(16.0),
            ..Default::default()
        },
        [LayoutChild::from(l3)],
    );

    let l1 = LayoutNode::with_children(
        Style {
            display: Display::parse("inline").unwrap(),
            line_height: Length::Px(16.0),
            ..Default::default()
        },
        [
            LayoutChild::from(fragment(30.0, 10.0)),
            LayoutChild::from(l2),
        ],
    );

    let mut root = LayoutNode::with_children(
        Style {
            size: SizeStyle {
                width: LengthOrAuto::Length(Length::Px(200.0)),
                height: LengthOrAuto::Auto,
                ..Default::default()
            },
            ..Default::default()
        },
        [l1],
    );

    LayoutEngine::layout(&mut root, 800.0, 600.0);

    let boxes: Vec<BoxModel> = node(&root, 0).layout_box.iter().collect();
    // Only 1 merged line box (trailing LineBreak creates no new line span).
    assert_eq!(boxes.len(), 1);
    assert_eq!(boxes[0].content_box.width, 70.0);
    assert_eq!(boxes[0].border_box.y, 0.0);
    // Block height includes the trailing LineBreak's empty line.
    assert_eq!(block_box(&root).content_box.height, 32.0);
}

#[test]
fn none_and_block_iterators_report_len_and_end_correctly() {
    let mut none_iter = LayoutBox::None.iter();
    assert_eq!(none_iter.len(), 0);
    assert!(none_iter.next().is_none());

    let block = LayoutBox::BlockBox(BoxModel {
        sticky_edges: None,
        border_box: rect(1.0, 2.0, 30.0, 40.0),
        padding_box: rect(1.0, 2.0, 30.0, 40.0),
        content_box: rect(1.0, 2.0, 30.0, 40.0),
        children_box: rect(1.0, 2.0, 30.0, 40.0),
    });

    let mut iter = block.iter();
    assert_eq!(iter.len(), 1);
    assert_eq!(
        iter.next_back().unwrap().content_box,
        rect(1.0, 2.0, 30.0, 40.0)
    );
    assert_eq!(iter.len(), 0);
    assert!(iter.next().is_none());
}

#[test]
fn inline_padding_does_not_inflate_line_height() {
    let inline = LayoutNode::with_children(
        Style {
            display: Display::parse("inline").unwrap(),
            line_height: Length::Px(20.0),
            spacing: Spacing {
                padding_top: Length::Px(5.0),
                padding_bottom: Length::Px(5.0),
                padding_left: Length::Px(4.0),
                padding_right: Length::Px(4.0),
                ..Default::default()
            },
            ..Default::default()
        },
        [fragment(30.0, 20.0)],
    );
    let mut root = LayoutNode::with_children(
        Style {
            size: SizeStyle {
                width: Length::Px(200.0).into(),
                ..Default::default()
            },
            ..Default::default()
        },
        [inline],
    );
    LayoutEngine::layout(&mut root, 800.0, 600.0);
    let inline_node = node(&root, 0);
    let spans: Vec<BoxModel> = inline_node.layout_box.iter().collect();
    assert!(!spans.is_empty());
    assert_eq!(spans[0].content_box.height, 20.0);
    assert!(spans[0].border_box.height > spans[0].content_box.height);
    assert!(spans[0].border_box.x < spans[0].content_box.x);

    let a = LayoutNode::with_children(
        Style {
            display: Display::parse("inline").unwrap(),
            ..Default::default()
        },
        [fragment(10.0, 10.0)],
    );
    let b = LayoutNode::with_children(
        Style {
            display: Display::parse("inline").unwrap(),
            ..Default::default()
        },
        [fragment(10.0, 10.0)],
    );
    let mut root2 = LayoutNode::with_children(
        Style {
            size: SizeStyle {
                width: Length::Px(200.0).into(),
                ..Default::default()
            },
            ..Default::default()
        },
        [a, b],
    );
    LayoutEngine::layout(&mut root2, 800.0, 600.0);
    let xs: Vec<f32> = root2
        .children
        .iter()
        .filter_map(|c| c.node())
        .flat_map(|n| n.layout_box.iter())
        .map(|bm| bm.content_box.x)
        .collect();
    for w in xs.windows(2) {
        assert!(w[1] > w[0]);
    }
}

#[test]
fn inline_box_height_uses_font_size_not_line_height() {
    let inline = LayoutNode::with_children(
        Style {
            display: Display::parse("inline").unwrap(),
            line_height: Length::Px(32.0),
            font_size: 16.0,
            ..Default::default()
        },
        [fragment(30.0, 12.0)],
    );
    let mut root = LayoutNode::with_children(
        Style {
            size: SizeStyle {
                width: Length::Px(200.0).into(),
                ..Default::default()
            },
            ..Default::default()
        },
        [inline],
    );
    LayoutEngine::layout(&mut root, 800.0, 600.0);
    let inline_node = node(&root, 0);
    let bm = inline_node.layout_box.iter().next().unwrap();
    assert_eq!(bm.border_box.height, 16.0);
    assert_eq!(block_box(&root).content_box.height, 32.0);
}

#[test]
fn two_inline_boxes_same_line_both_use_font_size() {
    let a = LayoutNode::with_children(
        Style {
            display: Display::parse("inline").unwrap(),
            line_height: Length::Px(32.0),
            font_size: 16.0,
            ..Default::default()
        },
        [fragment(30.0, 12.0)],
    );
    let b = LayoutNode::with_children(
        Style {
            display: Display::parse("inline").unwrap(),
            line_height: Length::Px(32.0),
            font_size: 16.0,
            ..Default::default()
        },
        [fragment(20.0, 12.0)],
    );
    let mut root = LayoutNode::with_children(
        Style {
            size: SizeStyle {
                width: Length::Px(200.0).into(),
                ..Default::default()
            },
            ..Default::default()
        },
        [a, b],
    );
    LayoutEngine::layout(&mut root, 800.0, 600.0);
    for n in root.children.iter().filter_map(|c| c.node()) {
        let bm = n.layout_box.iter().next().unwrap();
        assert_eq!(bm.border_box.height, 16.0);
    }
    assert_eq!(block_box(&root).content_box.height, 32.0);
}

#[test]
fn inline_wrap_line_height_unchanged() {
    let block = LayoutNode::with_children(
        Style {
            size: SizeStyle {
                width: LengthOrAuto::Length(Length::Px(100.0)),
                ..Default::default()
            },
            ..Default::default()
        },
        [LayoutNode::with_children(
            Style {
                display: Display::parse("inline").unwrap(),
                line_height: Length::Px(20.0),
                font_size: 12.0,
                ..Default::default()
            },
            [
                fragment(28.0, 12.0),
                fragment(14.0, 12.0),
                fragment(7.0, 12.0),
                fragment(49.0, 12.0),
                fragment(77.0, 12.0),
                fragment(56.0, 12.0),
            ],
        )],
    );
    let mut root = LayoutNode::with_children(Style::default(), [block]);
    LayoutEngine::layout(&mut root, 800.0, 600.0);
    assert_eq!(block_box(&root).content_box.height, 60.0);
}
