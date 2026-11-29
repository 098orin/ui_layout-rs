mod common;
use common::*;
use ui_layout::*;

fn inline_block_style() -> Style {
    Style {
        display: Display::parse("inline-block").unwrap(),
        ..Default::default()
    }
}

// --- Parsing & formatting ---

#[test]
fn display_parsing() {
    let d = Display::parse("inline-block").unwrap();
    assert_eq!(d.outer(), Some(OuterDisplay::Inline));
    assert_eq!(d.inner(), Some(InnerDisplay::FlowRoot));

    let d2 = Display::parse("inline flow-root").unwrap();
    assert_eq!(d2.outer(), Some(OuterDisplay::Inline));
    assert_eq!(d2.inner(), Some(InnerDisplay::FlowRoot));
}

#[test]
fn display_formatting() {
    let d = Display::OutsideInner {
        outer: OuterDisplay::Inline,
        inner: InnerDisplay::FlowRoot,
    };
    assert_eq!(format!("{}", d), "inline-block");
}

// --- Basic layout: inline-block in block parent ---

#[test]
fn basic_block_children() {
    let inline_block = LayoutNode::with_children(
        inline_block_style(),
        vec![new_child(30.0, 0.0), new_child(40.0, 0.0)],
    );

    let mut root = LayoutNode::with_children(
        Style {
            size: SizeStyle {
                width: LengthOrAuto::Length(Length::Px(200.0)),
                ..Default::default()
            },
            ..Default::default()
        },
        vec![inline_block],
    );

    LayoutEngine::layout(&mut root, 800.0, 600.0);

    // The inline-block should be an InlineBox
    let ib = inline_box_model(node(&root, 0));
    // Children stack vertically: 30 + 40 = 70
    assert_eq!(ib.content_box.height, 70.0);
}

#[test]
fn multi_inline_block_with_block_children() {
    let first_inline_block = LayoutNode::with_children(
        Style {
            display: Display::parse("inline-block").unwrap(),
            ..Default::default()
        },
        vec![new_child(30.0, 200.0), new_child(40.0, 0.0)],
    );

    let second_inline_block = LayoutNode::with_children(
        Style {
            display: Display::parse("inline-block").unwrap(),
            ..Default::default()
        },
        vec![new_child(30.0, 200.0), new_child(40.0, 0.0)],
    );

    let mut root = LayoutNode::with_children(
        Style {
            size: SizeStyle {
                width: LengthOrAuto::Length(Length::Px(800.0)),
                ..Default::default()
            },
            ..Default::default()
        },
        vec![first_inline_block, second_inline_block],
    );

    LayoutEngine::layout(&mut root, 800.0, 600.0);

    // The inline-block should be an InlineBox
    let fib = inline_box_model(node(&root, 0));
    let sib = inline_box_model(node(&root, 1));
    // Children stack vertically: 30 + 40 = 70
    assert_eq!(fib.content_box.height, 70.0);
    assert_eq!(sib.content_box.height, 70.0);
    assert_eq!(fib.content_box.width, 200.0);
    assert_eq!(sib.content_box.width, 200.0);
    assert_eq!(fib.content_box.x, 0.0);
    assert_eq!(sib.content_box.x, 200.0);
    assert_eq!(fib.content_box.y, 0.0);
    assert_eq!(sib.content_box.y, 0.0);
}

// --- No margin collapsing (flow-root behavior) ---

struct InlineBlockMarginCase {
    name: &'static str,
    child_mt: f32,
    child_mb: f32,
    expected_height: f32,
}

#[test]
fn no_parent_child_margin_collapse() {
    let cases = [
        InlineBlockMarginCase {
            name: "mt only",
            child_mt: 20.0,
            child_mb: 0.0,
            expected_height: 20.0 + 50.0,
        },
        InlineBlockMarginCase {
            name: "mb only",
            child_mt: 0.0,
            child_mb: 20.0,
            expected_height: 50.0 + 20.0,
        },
        InlineBlockMarginCase {
            name: "mt + mb",
            child_mt: 10.0,
            child_mb: 15.0,
            expected_height: 10.0 + 50.0 + 15.0,
        },
    ];

    for case in &cases {
        let inline_block = LayoutNode::with_children(
            inline_block_style(),
            vec![block_child(50.0, case.child_mt, case.child_mb)],
        );

        let mut root = LayoutNode::with_children(
            Style {
                size: SizeStyle {
                    width: LengthOrAuto::Length(Length::Px(200.0)),
                    ..Default::default()
                },
                ..Default::default()
            },
            vec![inline_block],
        );

        LayoutEngine::layout(&mut root, 800.0, 600.0);

        let ib = inline_box_model(node(&root, 0));
        assert_eq!(
            ib.content_box.height, case.expected_height,
            "[{}] content height",
            case.name
        );
    }
}

#[test]
fn no_sibling_margin_collapse() {
    let inline_block = LayoutNode::with_children(
        inline_block_style(),
        vec![block_child(30.0, 0.0, 20.0), block_child(40.0, 15.0, 0.0)],
    );

    let mut root = LayoutNode::with_children(
        Style {
            size: SizeStyle {
                width: LengthOrAuto::Length(Length::Px(200.0)),
                ..Default::default()
            },
            ..Default::default()
        },
        vec![inline_block],
    );

    LayoutEngine::layout(&mut root, 800.0, 600.0);

    let ib = inline_box_model(node(&root, 0));
    // Both margins preserved: 30 + 20 + 15 + 40 = 105
    assert_eq!(ib.content_box.height, 30.0 + 20.0 + 15.0 + 40.0);
}

// --- Inline positioning within block ---

#[test]
fn sits_inline_in_text_flow() {
    let inline_block = LayoutNode::with_children(
        Style {
            display: Display::parse("inline-block").unwrap(),
            line_height: Length::Px(20.0),
            ..Default::default()
        },
        vec![new_child(30.0, 0.0)],
    );

    let frag_before = fragment(40.0, 10.0);

    let mut root = LayoutNode::with_children(
        Style {
            size: SizeStyle {
                width: LengthOrAuto::Length(Length::Px(200.0)),
                ..Default::default()
            },
            ..Default::default()
        },
        vec![
            LayoutChild::from(frag_before),
            LayoutChild::from(inline_block),
        ],
    );

    LayoutEngine::layout(&mut root, 800.0, 600.0);

    let ib = node(&root, 1);
    // Should be an InlineBox positioned after the fragment
    let boxes: Vec<BoxModel> = ib.layout_box.iter().collect();
    assert_eq!(boxes.len(), 1);
    assert_eq!(boxes[0].border_box.y, 0.0);
    assert_eq!(boxes[0].border_box.x, 40.0);
    assert_eq!(boxes[0].border_box.height, 30.0);
}

#[test]
fn inline_block_after_block_matches_its_first_line_position() {
    let inline_block = LayoutNode::new(Style {
        display: Display::parse("inline-block").unwrap(),
        size: SizeStyle {
            width: LengthOrAuto::Length(Length::Px(20.0)),
            height: LengthOrAuto::Length(Length::Px(10.0)),
            ..Default::default()
        },
        ..Default::default()
    });

    let mut root = LayoutNode::with_children(
        Style {
            size: SizeStyle {
                width: LengthOrAuto::Length(Length::Px(200.0)),
                ..Default::default()
            },
            ..Default::default()
        },
        [new_child(50.0, 100.0), inline_block],
    );

    LayoutEngine::layout(&mut root, 800.0, 600.0);

    let inline = inline_box_model(node(&root, 1));
    assert_eq!(inline.border_box.y, 50.0);
}

// --- Explicit sizing ---

#[test]
fn respects_explicit_width() {
    let inline_block = LayoutNode::with_children(
        Style {
            display: Display::parse("inline-block").unwrap(),
            size: SizeStyle {
                width: LengthOrAuto::Length(Length::Px(100.0)),
                ..Default::default()
            },
            ..Default::default()
        },
        vec![new_child(30.0, 0.0)],
    );

    let mut root = LayoutNode::with_children(
        Style {
            size: SizeStyle {
                width: LengthOrAuto::Length(Length::Px(300.0)),
                ..Default::default()
            },
            ..Default::default()
        },
        vec![inline_block],
    );

    LayoutEngine::layout(&mut root, 800.0, 600.0);

    let ib = inline_box_model(node(&root, 0));
    assert_eq!(ib.content_box.width, 100.0);
}

#[test]
fn empty_inline_blocks_keep_explicit_size_and_advance_inline_flow() {
    let inline_block = |width, height| {
        LayoutNode::new(Style {
            display: Display::parse("inline-block").unwrap(),
            size: SizeStyle {
                width: LengthOrAuto::Length(Length::Px(width)),
                height: LengthOrAuto::Length(Length::Px(height)),
                ..Default::default()
            },
            ..Default::default()
        })
    };

    let mut root = LayoutNode::with_children(
        Style {
            size: SizeStyle {
                width: LengthOrAuto::Length(Length::Px(300.0)),
                ..Default::default()
            },
            ..Default::default()
        },
        [inline_block(80.0, 24.0), inline_block(60.0, 32.0)],
    );

    LayoutEngine::layout(&mut root, 800.0, 600.0);

    let first: Vec<_> = node(&root, 0).layout_box.iter().collect();
    let second: Vec<_> = node(&root, 1).layout_box.iter().collect();
    assert_eq!(first[0].border_box.size(), (80.0, 24.0));
    assert_eq!(second[0].border_box.size(), (60.0, 32.0));
    assert_eq!(first[0].border_box.x, 0.0);
    assert_eq!(second[0].border_box.x, 80.0);
}

// --- Padding and border ---

#[test]
fn padding_and_border_applied() {
    let inline_block = LayoutNode::with_children(
        Style {
            display: Display::parse("inline-block").unwrap(),
            spacing: Spacing {
                padding_top: Length::Px(5.0),
                padding_bottom: Length::Px(5.0),
                border_top: Length::Px(2.0),
                border_bottom: Length::Px(2.0),
                ..Default::default()
            },
            ..Default::default()
        },
        vec![new_child(30.0, 0.0)],
    );

    let mut root = LayoutNode::with_children(
        Style {
            size: SizeStyle {
                width: LengthOrAuto::Length(Length::Px(200.0)),
                ..Default::default()
            },
            ..Default::default()
        },
        vec![inline_block],
    );

    LayoutEngine::layout(&mut root, 800.0, 600.0);

    let ib = inline_box_model(node(&root, 0));
    // border(2) + padding(5) + child(30) + padding(5) + border(2) = 44
    assert_eq!(ib.content_box.height, 30.0);
    assert_eq!(ib.border_box.height, 2.0 + 5.0 + 30.0 + 5.0 + 2.0);
}

// --- Multiple inline-block siblings flow inline ---

#[test]
fn multiple_inline_blocks_flow_inline() {
    let ib1 = LayoutNode::with_children(
        Style {
            display: Display::parse("inline-block").unwrap(),
            line_height: Length::Px(20.0),
            ..Default::default()
        },
        vec![new_child(30.0, 0.0)],
    );

    let ib2 = LayoutNode::with_children(
        Style {
            display: Display::parse("inline-block").unwrap(),
            line_height: Length::Px(20.0),
            ..Default::default()
        },
        vec![new_child(25.0, 0.0)],
    );

    let mut root = LayoutNode::with_children(
        Style {
            size: SizeStyle {
                width: LengthOrAuto::Length(Length::Px(400.0)),
                ..Default::default()
            },
            ..Default::default()
        },
        vec![ib1, ib2],
    );

    LayoutEngine::layout(&mut root, 800.0, 600.0);

    let boxes1: Vec<BoxModel> = node(&root, 0).layout_box.iter().collect();
    let boxes2: Vec<BoxModel> = node(&root, 1).layout_box.iter().collect();

    assert_eq!(boxes1.len(), 1);
    assert_eq!(boxes2.len(), 1);
    assert_eq!(boxes1[0].border_box.x, 0.0);
    assert_eq!(boxes2[0].border_box.x, boxes1[0].border_box.width);
    assert_eq!(boxes2[0].border_box.y, 0.0);
}

// --- Empty inline-block ---

#[test]
fn empty() {
    let mut root = LayoutNode::with_children(
        Style {
            size: SizeStyle {
                width: LengthOrAuto::Length(Length::Px(200.0)),
                ..Default::default()
            },
            ..Default::default()
        },
        vec![LayoutNode::new(inline_block_style())],
    );

    LayoutEngine::layout(&mut root, 800.0, 600.0);
    let ib = inline_box_model(node(&root, 0));
    assert_eq!(ib.content_box.height, 0.0);
}

// --- Comparison with inline (flow) ---

#[test]
fn inline_block_vs_inline_margin_difference() {
    // inline-block (flow-root): child margin stays inside, height = mt(20) + child(50) = 70
    let ib_parent = LayoutNode::with_children(
        Style {
            display: Display::parse("inline-block").unwrap(),
            line_height: Length::Px(20.0),
            ..Default::default()
        },
        vec![block_child(50.0, 20.0, 0.0)],
    );

    // flow-root (block): same behavior, child margin stays inside
    let fr_parent = LayoutNode::with_children(
        Style {
            display: Display::parse("flow-root").unwrap(),
            size: SizeStyle {
                width: LengthOrAuto::Length(Length::Px(200.0)),
                ..Default::default()
            },
            ..Default::default()
        },
        vec![block_child(50.0, 20.0, 0.0)],
    );

    let mut root = LayoutNode::with_children(
        Style {
            size: SizeStyle {
                width: LengthOrAuto::Length(Length::Px(400.0)),
                ..Default::default()
            },
            ..Default::default()
        },
        vec![ib_parent, fr_parent],
    );

    LayoutEngine::layout(&mut root, 800.0, 600.0);

    // inline-block: no collapse, height = 20 + 50 = 70
    let ib_boxes: Vec<BoxModel> = node(&root, 0).layout_box.iter().collect();
    assert_eq!(ib_boxes.len(), 1);
    assert_eq!(ib_boxes[0].border_box.height, 70.0);

    // flow-root (block): same, height = 20 + 50 = 70
    assert_eq!(block_box(node(&root, 1)).content_box.height, 70.0);
}

// --- Fragments inside inline-block ---

#[test]
fn with_fragments() {
    let inline_block = LayoutNode::with_children(
        Style {
            display: Display::parse("inline-block").unwrap(),
            line_height: Length::Px(20.0),
            ..Default::default()
        },
        vec![
            LayoutChild::from(fragment(50.0, 10.0)),
            LayoutChild::from(fragment(60.0, 10.0)),
        ],
    );

    let mut root = LayoutNode::with_children(
        Style {
            size: SizeStyle {
                width: LengthOrAuto::Length(Length::Px(200.0)),
                ..Default::default()
            },
            ..Default::default()
        },
        vec![inline_block],
    );

    LayoutEngine::layout(&mut root, 800.0, 600.0);

    let ib = inline_box_model(node(&root, 0));
    // Both on same line (50 + 60 = 110 < 200)
    assert_eq!(ib.content_box.height, 20.0);
}

#[test]
fn inline_block_respects_explicit_width_with_nested_inline_child() {
    // Outer inline-block: width 50px, height 50px
    // Inner inline-block: width auto, containing fragment of 160px
    let inner_inline_block = LayoutNode::with_children(
        Style {
            display: Display::parse("inline-block").unwrap(),
            ..Default::default()
        },
        vec![LayoutChild::from(fragment(160.0, 16.0))],
    );

    let outer_inline_block = LayoutNode::with_children(
        Style {
            display: Display::parse("inline-block").unwrap(),
            size: SizeStyle {
                width: LengthOrAuto::Length(Length::Px(50.0)),
                height: LengthOrAuto::Length(Length::Px(50.0)),
                ..Default::default()
            },
            ..Default::default()
        },
        vec![inner_inline_block],
    );

    let mut root = LayoutNode::with_children(
        Style {
            size: SizeStyle {
                width: LengthOrAuto::Length(Length::Px(624.0)),
                ..Default::default()
            },
            ..Default::default()
        },
        vec![outer_inline_block],
    );

    LayoutEngine::layout(&mut root, 800.0, 600.0);

    let outer_node = node(&root, 0);
    let ib = inline_box_model(outer_node);

    assert_eq!(ib.content_box.width, 50.0);
    assert_eq!(outer_node.layout_box.width_box(), 50.0);
    assert_eq!(
        format!("{}", outer_node.layout_box),
        "inline(50x50 @0,0 [(0,0)])"
    );
}

// --- Atomic inline vertical margins ---

fn atomic_inline(width: f32, height: f32, mt: f32, mb: f32) -> LayoutNode {
    LayoutNode::new(Style {
        display: Display::parse("inline-block").unwrap(),
        size: SizeStyle {
            width: LengthOrAuto::Length(Length::Px(width)),
            height: LengthOrAuto::Length(Length::Px(height)),
            ..Default::default()
        },
        spacing: Spacing {
            margin_top: LengthOrAuto::Length(Length::Px(mt)),
            margin_bottom: LengthOrAuto::Length(Length::Px(mb)),
            ..Default::default()
        },
        ..Default::default()
    })
}

fn fixed_width_root(width: f32, children: Vec<LayoutNode>) -> LayoutNode {
    LayoutNode::with_children(
        Style {
            size: SizeStyle {
                width: LengthOrAuto::Length(Length::Px(width)),
                ..Default::default()
            },
            ..Default::default()
        },
        children,
    )
}

#[test]
fn atomic_inline_vertical_margins_advance_line_and_parent_height() {
    let mut root = fixed_width_root(200.0, vec![atomic_inline(100.0, 40.0, 5.0, 7.0)]);

    LayoutEngine::layout(&mut root, 800.0, 600.0);

    let ib = inline_box_model(node(&root, 0));
    assert_eq!(
        ib.border_box.y, 5.0,
        "top margin offsets the atomic inline inside the line"
    );
    assert_eq!(ib.border_box.height, 40.0);
    assert_eq!(
        block_box(&root).content_box.height,
        5.0 + 40.0 + 7.0,
        "parent height includes both vertical margins"
    );
}

#[test]
fn atomic_inline_after_block_starts_below_block_bottom_margin() {
    let mut root = fixed_width_root(
        200.0,
        vec![
            block_child(50.0, 0.0, 10.0),
            atomic_inline(40.0, 20.0, 3.0, 4.0),
        ],
    );

    LayoutEngine::layout(&mut root, 800.0, 600.0);

    let ib = inline_box_model(node(&root, 1));
    assert_eq!(
        ib.border_box.y,
        50.0 + 10.0 + 3.0,
        "the preceding block's bottom margin separates the line"
    );
    assert_eq!(
        block_box(&root).content_box.height,
        50.0 + 10.0 + 3.0 + 20.0 + 4.0
    );
}

#[test]
fn multiple_atomic_inlines_advance_by_tallest_margin_box() {
    let mut root = fixed_width_root(
        400.0,
        vec![
            atomic_inline(50.0, 30.0, 2.0, 4.0),
            atomic_inline(50.0, 20.0, 1.0, 1.0),
        ],
    );

    LayoutEngine::layout(&mut root, 800.0, 600.0);

    let first = inline_box_model(node(&root, 0));
    let second = inline_box_model(node(&root, 1));
    assert_eq!(first.border_box.y, 2.0);
    assert_eq!(second.border_box.y, 1.0);
    assert_eq!(second.border_box.x, 50.0);
    assert_eq!(
        block_box(&root).content_box.height,
        (2.0 + 30.0 + 4.0_f32).max(1.0 + 20.0 + 1.0),
        "the line advances by the tallest margin box, not the last one"
    );
}

#[test]
fn non_replaced_inline_vertical_margins_do_not_affect_line() {
    let build = |mt: f32, mb: f32| {
        let inline = LayoutNode::with_children(
            Style {
                display: Display::parse("inline").unwrap(),
                spacing: Spacing {
                    margin_top: LengthOrAuto::Length(Length::Px(mt)),
                    margin_bottom: LengthOrAuto::Length(Length::Px(mb)),
                    ..Default::default()
                },
                ..Default::default()
            },
            vec![LayoutChild::from(fragment(50.0, 16.0))],
        );
        let mut root = fixed_width_root(200.0, vec![inline]);
        LayoutEngine::layout(&mut root, 800.0, 600.0);
        (
            block_box(&root).content_box.height,
            inline_box_model(node(&root, 0)).border_box.y,
        )
    };

    let without = build(0.0, 0.0);
    let with = build(10.0, 10.0);
    assert_eq!(
        with, without,
        "vertical margins do not apply to non-replaced inline boxes"
    );
}

fn children_root(width: f32, children: Vec<LayoutChild>) -> LayoutNode {
    LayoutNode::with_children(
        Style {
            size: SizeStyle {
                width: LengthOrAuto::Length(Length::Px(width)),
                ..Default::default()
            },
            ..Default::default()
        },
        children,
    )
}

#[test]
fn line_break_after_atomic_inline_starts_below_its_margin_box() {
    let mut root = children_root(
        200.0,
        vec![
            atomic_inline(40.0, 20.0, 3.0, 4.0).into(),
            LayoutChild::Fragment(FragmentNode::new(ItemFragment::LineBreak)),
            LayoutChild::from(fragment(30.0, 16.0)),
        ],
    );

    LayoutEngine::layout(&mut root, 800.0, 600.0);

    // The line box is as tall as its tallest inline content (CSS 2.1 §10.8),
    // so the next line starts below the atomic inline's margin box.
    let margin_box_bottom = 3.0 + 20.0 + 4.0;
    let text = root.children[2].fragment().unwrap();
    assert_eq!(text.placement.offset, (0.0, margin_box_bottom));

    let mut control = children_root(200.0, vec![LayoutChild::from(fragment(30.0, 16.0))]);
    LayoutEngine::layout(&mut control, 800.0, 600.0);
    let text_line_height = block_box(&control).content_box.height;
    assert_eq!(
        block_box(&root).content_box.height,
        margin_box_bottom + text_line_height
    );
}

// --- Strut regression tests (CSS 2.1 §10.8) ---

#[test]
fn atomic_inline_shorter_than_strut_gets_strut_height() {
    // An atomic inline shorter than line-height still produces a line-height-tall
    // line box: the block container's strut is included even though the atomic
    // inline carries no line spans.
    let mut root = fixed_width_root(
        200.0,
        vec![atomic_inline(16.0, 10.0, 0.0, 0.0)],
    );
    root.style.line_height = Length::Px(40.0);
    LayoutEngine::layout(&mut root, 800.0, 600.0);

    assert_eq!(block_box(&root).content_box.height, 40.0);
}

#[test]
fn atomic_inline_taller_than_strut_gets_own_height() {
    // When the atomic inline is taller than the strut, its own height wins.
    let mut root = fixed_width_root(
        200.0,
        vec![atomic_inline(16.0, 60.0, 0.0, 0.0)],
    );
    root.style.line_height = Length::Px(40.0);
    LayoutEngine::layout(&mut root, 800.0, 600.0);

    assert_eq!(block_box(&root).content_box.height, 60.0);
}

#[test]
fn inline_wrapper_with_short_atomic_inline_gets_strut_height() {
    // An inline wrapper whose only child is a short atomic inline must still
    // be strut-tall. The atomic inline contributes no line spans, so the
    // strut cannot come from spans; it comes from the container itself.
    let mut root = LayoutNode::with_children(
        Style {
            size: SizeStyle {
                width: LengthOrAuto::Length(Length::Px(200.0)),
                height: LengthOrAuto::Auto,
                ..Default::default()
            },
            line_height: Length::Px(40.0),
            ..Default::default()
        },
        vec![LayoutNode::with_children(
            Style {
                display: Display::parse("inline").unwrap(),
                line_height: Length::Px(40.0),
                ..Default::default()
            },
            vec![atomic_inline(16.0, 10.0, 0.0, 0.0)],
        )],
    );
    LayoutEngine::layout(&mut root, 800.0, 600.0);

    assert_eq!(block_box(&root).content_box.height, 40.0);
}

/// An inline-level custom object that returns an inline box with no line
/// spans (like a replaced element / CustomNodeBridge).
#[derive(Debug)]
struct ShortCustomWidget;

impl CustomLayouter for ShortCustomWidget {
    fn layout(&mut self, ctx: &LayoutContext) -> LayoutBox {
        let (x, y) = ctx.start_pos;
        LayoutBox::InlineBox(InlineBox {
            box_model: BoxModel::from(rect(x, y, 16.0, 10.0)),
            line_spans: vec![],
        })
    }

    fn measure(&self, _ctx: &LayoutContext) -> MeasureResult {
        MeasureResult {
            width: 16.0,
            height: 10.0,
        }
    }
}

#[test]
fn custom_node_shorter_than_strut_gets_strut_height() {
    // A replaced element (custom node) shorter than line-height must not
    // collapse the line box to its own content height.
    let mut root = LayoutNode::with_children(
        Style {
            size: SizeStyle {
                width: LengthOrAuto::Length(Length::Px(200.0)),
                height: LengthOrAuto::Auto,
                ..Default::default()
            },
            line_height: Length::Px(40.0),
            ..Default::default()
        },
        vec![custom_inline(ShortCustomWidget)],
    );
    LayoutEngine::layout(&mut root, 800.0, 600.0);

    assert_eq!(block_box(&root).content_box.height, 40.0);
}
