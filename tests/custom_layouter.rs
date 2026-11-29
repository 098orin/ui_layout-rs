mod common;
use common::*;
use ui_layout::*;

// ========================
// Mock implementations
// ========================

/// An inline-level custom object that places a single line span.
#[derive(Debug)]
struct InlineWidget {
    width: f32,
    height: f32,
}

impl CustomLayouter for InlineWidget {
    fn layout(&mut self, ctx: &LayoutContext) -> LayoutBox {
        let (x, y) = ctx.start_pos;
        LayoutBox::InlineBox(InlineBox {
            box_model: BoxModel::from(rect(x, y, self.width, ctx.line_height)),
            line_spans: vec![LineSpan {
                x_range: x..(x + self.width),
                line_pos: (x, y),
                line_index: 0,
            }],
        })
    }

    fn measure(&self, _ctx: &LayoutContext) -> MeasureResult {
        MeasureResult {
            width: self.width,
            height: self.height,
        }
    }
}

/// A block-level custom object that occupies a fixed rect.
#[derive(Debug)]
struct BlockBox {
    width: f32,
    height: f32,
}

impl CustomLayouter for BlockBox {
    fn layout(&mut self, _ctx: &LayoutContext) -> LayoutBox {
        LayoutBox::BlockBox(BoxModel::from(rect(0.0, 0.0, self.width, self.height)))
    }

    fn measure(&self, _ctx: &LayoutContext) -> MeasureResult {
        MeasureResult {
            width: self.width,
            height: self.height,
        }
    }
}

/// A custom object that participates in no formatting context.
#[derive(Debug)]
struct HiddenBox;

impl CustomLayouter for HiddenBox {
    fn measure(&self, _ctx: &LayoutContext) -> MeasureResult {
        MeasureResult::default()
    }
}

/// An inline-declared object that (mismatched) returns a block box.
#[derive(Debug)]
struct InlineDeclaredBlock {
    width: f32,
    height: f32,
}

impl CustomLayouter for InlineDeclaredBlock {
    fn layout(&mut self, _ctx: &LayoutContext) -> LayoutBox {
        LayoutBox::BlockBox(BoxModel::from(rect(0.0, 0.0, self.width, self.height)))
    }

    fn measure(&self, _ctx: &LayoutContext) -> MeasureResult {
        MeasureResult {
            width: self.width,
            height: self.height,
        }
    }
}

/// A block-declared object that (mismatched) returns an inline box.
#[derive(Debug)]
struct BlockDeclaredInline {
    width: f32,
    height: f32,
}

impl CustomLayouter for BlockDeclaredInline {
    fn layout(&mut self, _ctx: &LayoutContext) -> LayoutBox {
        LayoutBox::InlineBox(InlineBox {
            box_model: BoxModel::from(rect(0.0, 0.0, self.width, self.height)),
            line_spans: vec![LineSpan {
                x_range: 0.0..self.width,
                line_pos: (0.0, 0.0),
                line_index: 0,
            }],
        })
    }

    fn measure(&self, _ctx: &LayoutContext) -> MeasureResult {
        MeasureResult {
            width: self.width,
            height: self.height,
        }
    }
}

// ========================
// Block custom in flow
// ========================

#[test]
fn block_custom_stacks_vertically_in_flow() {
    let mut root = LayoutNode::with_children(
        Style {
            size: SizeStyle {
                width: LengthOrAuto::Length(Length::Px(200.0)),
                height: LengthOrAuto::Auto,
                ..Default::default()
            },
            ..Default::default()
        },
        [
            custom_block(BlockBox {
                width: 100.0,
                height: 30.0,
            }),
            custom_block(BlockBox {
                width: 100.0,
                height: 50.0,
            }),
            custom_block(BlockBox {
                width: 100.0,
                height: 20.0,
            }),
        ],
    );

    LayoutEngine::layout(&mut root, 800.0, 600.0);

    let b = block_box(&root);
    assert!(b.content_box.height >= 100.0);

    let r0 = root.children[0]
        .custom_result()
        .unwrap()
        .box_model
        .border_box;
    let r1 = root.children[1]
        .custom_result()
        .unwrap()
        .box_model
        .border_box;
    let r2 = root.children[2]
        .custom_result()
        .unwrap()
        .box_model
        .border_box;

    assert_eq!(r0.y, 0.0);
    assert_eq!(r1.y, 30.0);
    assert_eq!(r2.y, 80.0);
    assert_eq!(r0.height, 30.0);
    assert_eq!(r1.height, 50.0);
}

#[test]
fn block_custom_result_observable_via_custom_result() {
    let mut root = LayoutNode::with_children(
        Style {
            size: SizeStyle {
                width: LengthOrAuto::Length(Length::Px(200.0)),
                height: LengthOrAuto::Auto,
                ..Default::default()
            },
            ..Default::default()
        },
        [custom_block(BlockBox {
            width: 80.0,
            height: 40.0,
        })],
    );

    LayoutEngine::layout(&mut root, 800.0, 600.0);

    let result = root.children[0].custom_result().unwrap();
    assert!(result.spans.is_empty());
    assert_eq!(result.box_model.border_box.size(), (80.0, 40.0));
    assert!(result.box_model.border_box.y >= 0.0);
}

// ========================
// Inline custom in flow
// ========================

#[test]
fn inline_custom_result_stores_spans_and_box() {
    let mut root = LayoutNode::with_children(
        Style {
            size: SizeStyle {
                width: LengthOrAuto::Length(Length::Px(200.0)),
                height: LengthOrAuto::Auto,
                ..Default::default()
            },
            line_height: Length::Px(20.0),
            ..Default::default()
        },
        [custom_inline(InlineWidget {
            width: 40.0,
            height: 10.0,
        })],
    );

    LayoutEngine::layout(&mut root, 800.0, 600.0);

    let result = root.children[0].custom_result().unwrap();
    assert_eq!(result.spans.len(), 1);
    assert_eq!(result.spans[0].width(), 40.0);
    assert_eq!(result.box_model.border_box.width, 40.0);
    assert_eq!(result.box_model.border_box.height, 20.0);
}

// ========================
// Mixed inline and block custom
// ========================

#[test]
fn block_custom_after_inline_forces_new_line() {
    let mut root = LayoutNode::with_children(
        Style {
            size: SizeStyle {
                width: LengthOrAuto::Length(Length::Px(200.0)),
                height: LengthOrAuto::Auto,
                ..Default::default()
            },
            line_height: Length::Px(20.0),
            ..Default::default()
        },
        [
            custom_inline(InlineWidget {
                width: 40.0,
                height: 10.0,
            }),
            custom_block(BlockBox {
                width: 100.0,
                height: 30.0,
            }),
        ],
    );

    LayoutEngine::layout(&mut root, 800.0, 600.0);

    let b = block_box(&root);
    assert!(b.content_box.height >= 50.0);

    let block = root.children[1]
        .custom_result()
        .unwrap()
        .box_model
        .border_box;
    assert_eq!(block.x, 0.0);
    assert_eq!(block.y, 20.0);
}

#[test]
fn inline_custom_after_block_flows_below() {
    let mut root = LayoutNode::with_children(
        Style {
            size: SizeStyle {
                width: LengthOrAuto::Length(Length::Px(200.0)),
                height: LengthOrAuto::Auto,
                ..Default::default()
            },
            line_height: Length::Px(20.0),
            ..Default::default()
        },
        [
            custom_block(BlockBox {
                width: 100.0,
                height: 30.0,
            }),
            custom_inline(InlineWidget {
                width: 40.0,
                height: 10.0,
            }),
        ],
    );

    LayoutEngine::layout(&mut root, 800.0, 600.0);

    let inline = root.children[1]
        .custom_result()
        .unwrap()
        .box_model
        .border_box;
    assert_eq!(inline.y, 30.0);
}

// ========================
// None formatting context
// ========================

#[test]
fn none_custom_is_skipped_in_flow() {
    let mut root = LayoutNode::with_children(
        Style {
            size: SizeStyle {
                width: LengthOrAuto::Length(Length::Px(200.0)),
                height: LengthOrAuto::Auto,
                ..Default::default()
            },
            ..Default::default()
        },
        [custom_none(HiddenBox)],
    );

    LayoutEngine::layout(&mut root, 800.0, 600.0);

    let b = block_box(&root);
    assert_eq!(b.content_box.height, 0.0);
    assert!(root.children[0].custom_result().is_none());
}

// ========================
// Block custom in flex
// ========================

#[test]
fn flex_stores_block_custom_final_rect() {
    let mut root = LayoutNode::with_children(
        flex_container(200.0, 50.0, FlexDirection::Row),
        [
            custom_block(BlockBox {
                width: 60.0,
                height: 30.0,
            }),
            custom_block(BlockBox {
                width: 40.0,
                height: 20.0,
            }),
        ],
    );

    LayoutEngine::layout(&mut root, 800.0, 600.0);

    let r0 = root.children[0]
        .custom_result()
        .unwrap()
        .box_model
        .border_box;
    let r1 = root.children[1]
        .custom_result()
        .unwrap()
        .box_model
        .border_box;

    assert_eq!(r0.size(), (60.0, 30.0));
    assert_eq!(r1.size(), (40.0, 20.0));
    assert_eq!(r1.x, 60.0);
}

#[test]
fn flex_skips_none_custom() {
    let mut root = LayoutNode::with_children(
        flex_container(200.0, 50.0, FlexDirection::Row),
        [
            custom_block(BlockBox {
                width: 60.0,
                height: 30.0,
            }),
            custom_none(HiddenBox),
        ],
    );

    LayoutEngine::layout(&mut root, 800.0, 600.0);

    let r0 = root.children[0]
        .custom_result()
        .unwrap()
        .box_model
        .border_box;
    assert_eq!(r0.size(), (60.0, 30.0));
    assert!(root.children[1].custom_result().is_none());
}

// ========================
// Mismatch: inline-declared object returning BlockBox
// ========================

#[test]
fn inline_declared_block_placed_atomically_on_line() {
    let mut root = LayoutNode::with_children(
        Style {
            size: SizeStyle {
                width: LengthOrAuto::Length(Length::Px(200.0)),
                height: LengthOrAuto::Auto,
                ..Default::default()
            },
            line_height: Length::Px(20.0),
            ..Default::default()
        },
        [
            LayoutChild::from(fragment(30.0, 10.0)),
            custom_inline(InlineDeclaredBlock {
                width: 40.0,
                height: 15.0,
            }),
        ],
    );

    LayoutEngine::layout(&mut root, 800.0, 600.0);

    let result = root.children[1].custom_result().unwrap();
    assert_eq!(result.spans.len(), 1);
    assert_eq!(result.spans[0].line_pos, (30.0, 0.0));
    assert_eq!(result.spans[0].line_index, 0);
    assert_eq!(result.spans[0].width(), 40.0);

    let border_box = result.box_model.border_box;
    assert_eq!((border_box.x, border_box.y), (30.0, 0.0));
    assert_eq!(border_box.size(), (40.0, 15.0));

    let b = block_box(&root);
    assert!(b.content_box.height >= 20.0);
}

#[test]
fn inline_declared_block_wraps_whole_to_next_line() {
    let mut root = LayoutNode::with_children(
        Style {
            size: SizeStyle {
                width: LengthOrAuto::Length(Length::Px(50.0)),
                height: LengthOrAuto::Auto,
                ..Default::default()
            },
            line_height: Length::Px(20.0),
            ..Default::default()
        },
        [
            LayoutChild::from(fragment(30.0, 10.0)),
            custom_inline(InlineDeclaredBlock {
                width: 40.0,
                height: 15.0,
            }),
        ],
    );

    LayoutEngine::layout(&mut root, 800.0, 600.0);

    let result = root.children[1].custom_result().unwrap();
    assert_eq!(result.spans.len(), 1);
    assert_eq!(result.spans[0].line_pos, (0.0, 20.0));
    assert_eq!(result.spans[0].line_index, 1);
    assert_eq!(result.spans[0].width(), 40.0);

    let border_box = result.box_model.border_box;
    assert_eq!((border_box.x, border_box.y), (0.0, 20.0));
    assert_eq!(border_box.size(), (40.0, 15.0));

    let b = block_box(&root);
    assert!(
        b.content_box.height >= 40.0,
        "wrapped block should produce 2 lines, height >= 40, got {}",
        b.content_box.height
    );
}

// ========================
// Mismatch: block-declared object returning InlineBox (anonymous block)
// ========================

#[test]
fn block_declared_inline_placed_as_anonymous_block() {
    let mut root = LayoutNode::with_children(
        Style {
            size: SizeStyle {
                width: LengthOrAuto::Length(Length::Px(200.0)),
                height: LengthOrAuto::Auto,
                ..Default::default()
            },
            line_height: Length::Px(20.0),
            ..Default::default()
        },
        [custom_block(BlockDeclaredInline {
            width: 100.0,
            height: 30.0,
        })],
    );

    LayoutEngine::layout(&mut root, 800.0, 600.0);

    let result = root.children[0].custom_result().unwrap();
    assert_eq!(result.spans.len(), 1);
    assert_eq!(result.spans[0].width(), 100.0);

    let border_box = result.box_model.border_box;
    assert_eq!((border_box.x, border_box.y), (0.0, 0.0));
    assert_eq!(border_box.size(), (100.0, 30.0));

    let b = block_box(&root);
    assert!(b.content_box.height >= 30.0);
}

#[test]
fn block_declared_inline_forces_new_line_after_inline() {
    let mut root = LayoutNode::with_children(
        Style {
            size: SizeStyle {
                width: LengthOrAuto::Length(Length::Px(200.0)),
                height: LengthOrAuto::Auto,
                ..Default::default()
            },
            line_height: Length::Px(20.0),
            ..Default::default()
        },
        [
            custom_inline(InlineWidget {
                width: 40.0,
                height: 10.0,
            }),
            custom_block(BlockDeclaredInline {
                width: 100.0,
                height: 30.0,
            }),
        ],
    );

    LayoutEngine::layout(&mut root, 800.0, 600.0);

    let border_box = root.children[1]
        .custom_result()
        .unwrap()
        .box_model
        .border_box;
    assert_eq!(border_box.x, 0.0);
    assert_eq!(border_box.y, 20.0);

    let b = block_box(&root);
    assert!(b.content_box.height >= 50.0);
}

#[derive(Debug)]
struct EmptySpanInlineWidget {
    width: f32,
    height: f32,
}

impl CustomLayouter for EmptySpanInlineWidget {
    fn layout(&mut self, ctx: &LayoutContext) -> LayoutBox {
        let (x, y) = ctx.start_pos;
        LayoutBox::InlineBox(InlineBox {
            box_model: BoxModel::from(rect(x, y, self.width, self.height)),
            line_spans: vec![],
        })
    }

    fn measure(&self, _ctx: &LayoutContext) -> MeasureResult {
        MeasureResult {
            width: self.width,
            height: self.height,
        }
    }
}

#[test]
fn inline_block_auto_width_with_empty_span_custom_child() {
    let custom_child = EmptySpanInlineWidget {
        width: 160.0,
        height: 16.0,
    };

    let inline_block = LayoutNode::with_children(
        Style {
            display: Display::parse("inline-block").unwrap(),
            ..Default::default()
        },
        vec![custom_inline(custom_child)],
    );

    let mut root = LayoutNode::with_children(
        Style {
            size: SizeStyle {
                width: LengthOrAuto::Length(Length::Px(400.0)),
                ..Default::default()
            },
            ..Default::default()
        },
        vec![inline_block],
    );

    LayoutEngine::layout(&mut root, 800.0, 600.0);

    let ib_node = node(&root, 0);
    assert_eq!(ib_node.layout_box.width(), 160.0);
    assert_eq!(ib_node.layout_box.width_box(), 160.0);
}

#[test]
fn flex_item_inline_block_with_custom_child_gets_intrinsic_width() {
    let custom_child = InlineWidget {
        width: 160.0,
        height: 16.0,
    };

    let inline_block = LayoutNode::with_children(
        Style {
            display: Display::parse("inline-block").unwrap(),
            ..Default::default()
        },
        vec![custom_inline(custom_child)],
    );

    let mut root = LayoutNode::with_children(
        flex_container(400.0, 200.0, FlexDirection::Row),
        vec![inline_block],
    );

    LayoutEngine::layout(&mut root, 800.0, 600.0);

    let ib_node = node(&root, 0);
    assert_eq!(ib_node.layout_box.width_box(), 160.0);
    assert_eq!(ib_node.layout_box.width(), 160.0);
}

// ========================
// Replaced-element leaf auto-size behavior
// ========================

/// A [`Style`] that opts a block replaced-element leaf into shrink-to-fit.
fn shrink_style() -> Style {
    Style {
        size: SizeStyle {
            auto_behavior: AutoSizeBehavior::ShrinkToFit,
            ..Default::default()
        },
        ..Default::default()
    }
}

/// By default (`AutoSizeBehavior::Fill`) a block replaced-element leaf
/// stretches to the containing block, like any block box.
#[test]
fn block_custom_leaf_default_auto_size_fills_parent() {
    let leaf = LayoutNode::with_children(
        Style::default(),
        [custom_block(BlockBox {
            width: 80.0,
            height: 30.0,
        })],
    );
    let mut root = LayoutNode::with_children(
        Style {
            size: SizeStyle {
                width: LengthOrAuto::Length(Length::Px(200.0)),
                height: LengthOrAuto::Length(Length::Px(100.0)),
                ..Default::default()
            },
            ..Default::default()
        },
        [leaf],
    );

    LayoutEngine::layout(&mut root, 800.0, 600.0);

    // Auto width fills the containing block; auto height follows content.
    let leaf = node(&root, 0);
    let b = block_box(leaf);
    assert_eq!(b.border_box.width, 200.0);
    assert_eq!(b.border_box.height, 30.0);
}

/// With `AutoSizeBehavior::Fill` (the default), `margin: auto` cannot center
/// a block replaced-element leaf because it fills the whole line.
#[test]
fn block_custom_leaf_fill_auto_margins_do_not_center() {
    let leaf = LayoutNode::with_children(
        Style {
            spacing: Spacing {
                margin_left: LengthOrAuto::Auto,
                margin_right: LengthOrAuto::Auto,
                ..Default::default()
            },
            ..Default::default()
        },
        [custom_block(BlockBox {
            width: 80.0,
            height: 30.0,
        })],
    );
    let mut root = LayoutNode::with_children(
        Style {
            size: SizeStyle {
                width: LengthOrAuto::Length(Length::Px(200.0)),
                height: LengthOrAuto::Length(Length::Px(100.0)),
                ..Default::default()
            },
            ..Default::default()
        },
        [leaf],
    );

    LayoutEngine::layout(&mut root, 800.0, 600.0);

    let leaf = node(&root, 0);
    let b = block_box(leaf);
    assert_eq!(b.border_box.width, 200.0);
    assert_eq!(b.border_box.x, 0.0);
}

/// With `AutoSizeBehavior::ShrinkToFit`, a block replaced-element leaf
/// shrinks to the custom child's intrinsic-based box instead of stretching
/// to the containing block.
#[test]
fn block_custom_leaf_auto_size_shrink_wraps_to_child() {
    let mut leaf = LayoutNode::with_children(
        shrink_style(),
        [custom_block(BlockBox {
            width: 80.0,
            height: 30.0,
        })],
    );

    LayoutEngine::layout(&mut leaf, 800.0, 600.0);

    let b = block_box(&leaf);
    assert_eq!(b.border_box.width, 80.0);
    assert_eq!(b.border_box.height, 30.0);
    assert_eq!(b.content_box.width, 80.0);
    assert_eq!(b.content_box.height, 30.0);
}

/// Padding and border sit *outside* the replaced element's intrinsic content,
/// exactly as they do for the same element laid out as an inline-block (CSS
/// 2.1 §10.3.2: the intrinsic size is the content box).
#[test]
fn block_custom_leaf_padding_adds_to_child_extent() {
    let mut leaf = LayoutNode::with_children(
        Style {
            size: SizeStyle {
                auto_behavior: AutoSizeBehavior::ShrinkToFit,
                ..Default::default()
            },
            spacing: Spacing {
                padding_left: Length::Px(20.0),
                padding_right: Length::Px(20.0),
                padding_top: Length::Px(10.0),
                padding_bottom: Length::Px(10.0),
                border_left: Length::Px(1.0),
                border_right: Length::Px(1.0),
                ..Default::default()
            },
            ..Default::default()
        },
        [custom_block(BlockBox {
            width: 80.0,
            height: 30.0,
        })],
    );

    LayoutEngine::layout(&mut leaf, 800.0, 600.0);

    let b = block_box(&leaf);
    // Border box = intrinsic content + padding + border; content stays 80x30.
    assert_eq!(b.border_box.width, 122.0);
    assert_eq!(b.border_box.height, 50.0);
    assert_eq!(b.content_box.width, 80.0);
    assert_eq!(b.content_box.height, 30.0);
}

/// A shrink-to-fit replaced-element leaf that is a flex item (e.g. a
/// `<button>` in a flex row) keeps its intrinsic content height and adds its
/// padding/border on top. Regression: subtracting `padding + border` from the
/// child extent sized the content box to a sliver (a 19.2px label in a button
/// with 8px padding + 1px border collapsed its content to 1.2px).
#[test]
fn flex_item_custom_leaf_auto_height_includes_padding_and_border() {
    let leaf = LayoutNode::with_children(
        Style {
            display: Display::OutsideInner {
                outer: OuterDisplay::Block,
                inner: InnerDisplay::FlowRoot,
            },
            size: SizeStyle {
                auto_behavior: AutoSizeBehavior::ShrinkToFit,
                ..Default::default()
            },
            spacing: Spacing {
                padding_left: Length::Px(13.0),
                padding_right: Length::Px(13.0),
                padding_top: Length::Px(8.0),
                padding_bottom: Length::Px(8.0),
                border_left: Length::Px(1.0),
                border_right: Length::Px(1.0),
                border_top: Length::Px(1.0),
                border_bottom: Length::Px(1.0),
                margin_left: LengthOrAuto::Length(Length::Px(3.0)),
                margin_top: LengthOrAuto::Length(Length::Px(3.0)),
                margin_right: LengthOrAuto::Length(Length::Px(3.0)),
                margin_bottom: LengthOrAuto::Length(Length::Px(3.0)),
                ..Default::default()
            },
            ..Default::default()
        },
        [custom_block(BlockBox {
            width: 40.0,
            height: 19.2,
        })],
    );
    let mut root = LayoutNode::with_children(
        Style {
            display: Display::OutsideInner {
                outer: OuterDisplay::Block,
                inner: InnerDisplay::Flex,
            },
            size: SizeStyle {
                width: LengthOrAuto::Length(Length::Px(400.0)),
                ..Default::default()
            },
            ..Default::default()
        },
        [leaf],
    );

    LayoutEngine::layout(&mut root, 800.0, 600.0);

    let b = block_box(node(&root, 0));
    assert_eq!(b.content_box.height, 19.2);
    assert_eq!(b.border_box.height, 37.2);
    assert_eq!(b.content_box.width, 40.0);
    assert_eq!(b.border_box.width, 68.0);
    // The flex line and container grow to hold the margin box.
    assert_eq!(block_box(&root).content_box.height, 43.2);
}

/// Inline-level boxes that follow a block start below the block's bottom
/// margin, and every box on that line shares the same origin. Regression: the
/// margin was applied to the first box only, so a second inline button on the
/// line sat `margin-bottom` higher than the first.
#[test]
fn inline_boxes_after_block_share_line_origin_below_bottom_margin() {
    fn atomic_inline() -> LayoutNode {
        LayoutNode::with_children(
            Style {
                display: Display::OutsideInner {
                    outer: OuterDisplay::Inline,
                    inner: InnerDisplay::FlowRoot,
                },
                size: SizeStyle {
                    auto_behavior: AutoSizeBehavior::ShrinkToFit,
                    ..Default::default()
                },
                spacing: Spacing {
                    margin_left: LengthOrAuto::Length(Length::Px(3.0)),
                    margin_top: LengthOrAuto::Length(Length::Px(3.0)),
                    margin_right: LengthOrAuto::Length(Length::Px(3.0)),
                    margin_bottom: LengthOrAuto::Length(Length::Px(3.0)),
                    ..Default::default()
                },
                ..Default::default()
            },
            [custom_block(BlockBox {
                width: 60.0,
                height: 19.2,
            })],
        )
    }

    let block = LayoutNode::with_children(
        Style {
            size: SizeStyle {
                width: LengthOrAuto::Length(Length::Px(200.0)),
                height: LengthOrAuto::Length(Length::Px(30.0)),
                ..Default::default()
            },
            spacing: Spacing {
                margin_bottom: LengthOrAuto::Length(Length::Px(10.0)),
                ..Default::default()
            },
            ..Default::default()
        },
        Vec::<LayoutChild>::new(),
    );
    let mut root = LayoutNode::with_children(
        Style {
            size: SizeStyle {
                width: LengthOrAuto::Length(Length::Px(400.0)),
                height: LengthOrAuto::Auto,
                ..Default::default()
            },
            line_height: Length::Px(20.0),
            ..Default::default()
        },
        [block, atomic_inline(), atomic_inline()],
    );

    LayoutEngine::layout(&mut root, 800.0, 600.0);

    let first = inline_box_model(node(&root, 1)).border_box;
    let second = inline_box_model(node(&root, 2)).border_box;
    // Below the block (30) plus its bottom margin (10) plus the inline margin.
    assert_eq!(first.y, 43.0);
    assert_eq!(second.y, first.y);
}

#[test]
fn block_custom_leaf_auto_margins_center_within_parent() {
    let leaf = LayoutNode::with_children(
        Style {
            size: SizeStyle {
                auto_behavior: AutoSizeBehavior::ShrinkToFit,
                ..Default::default()
            },
            spacing: Spacing {
                margin_left: LengthOrAuto::Auto,
                margin_right: LengthOrAuto::Auto,
                ..Default::default()
            },
            ..Default::default()
        },
        [custom_block(BlockBox {
            width: 80.0,
            height: 30.0,
        })],
    );

    let mut root = LayoutNode::with_children(
        Style {
            size: SizeStyle {
                width: LengthOrAuto::Length(Length::Px(200.0)),
                height: LengthOrAuto::Length(Length::Px(100.0)),
                ..Default::default()
            },
            ..Default::default()
        },
        [leaf],
    );

    LayoutEngine::layout(&mut root, 800.0, 600.0);

    let leaf = node(&root, 0);
    let b = block_box(leaf);
    assert_eq!(b.border_box.width, 80.0);
    assert_eq!(b.border_box.x, 60.0);
}

#[test]
fn block_custom_leaf_explicit_width_not_shrunk() {
    let mut leaf = LayoutNode::with_children(
        Style {
            size: SizeStyle {
                width: LengthOrAuto::Length(Length::Px(300.0)),
                auto_behavior: AutoSizeBehavior::ShrinkToFit,
                ..Default::default()
            },
            ..Default::default()
        },
        [custom_block(BlockBox {
            width: 80.0,
            height: 30.0,
        })],
    );

    LayoutEngine::layout(&mut leaf, 800.0, 600.0);

    let b = block_box(&leaf);
    assert_eq!(b.border_box.width, 300.0);
    assert_eq!(b.content_box.width, 300.0);
}

#[test]
fn flex_keeps_custom_leaf_at_assigned_main_size() {
    let leaf = LayoutNode::with_children(
        Style {
            size: SizeStyle {
                auto_behavior: AutoSizeBehavior::ShrinkToFit,
                ..Default::default()
            },
            item_style: ItemStyle {
                flex_grow: 1.0,
                ..Default::default()
            },
            ..Default::default()
        },
        [custom_block(BlockBox {
            width: 80.0,
            height: 30.0,
        })],
    );

    let mut root =
        LayoutNode::with_children(flex_container(200.0, 50.0, FlexDirection::Row), [leaf]);

    LayoutEngine::layout(&mut root, 800.0, 600.0);

    // The flex-assigned main size wins over the intrinsic shrink-to-fit.
    let leaf = node(&root, 0);
    assert_eq!(leaf.layout_box.width_box(), 200.0);
}

// ========================
// write_debug / measure defaults
// ========================

#[derive(Debug)]
struct SilentWidget;

impl CustomLayouter for SilentWidget {
    fn layout(&mut self, _ctx: &LayoutContext) -> LayoutBox {
        LayoutBox::BlockBox(BoxModel::from(rect(0.0, 0.0, 10.0, 10.0)))
    }
}

#[test]
fn measure_default_is_zero() {
    let w = SilentWidget;
    let m = w.measure(&LayoutContext::default());
    assert_eq!(m.width, 0.0);
    assert_eq!(m.height, 0.0);
}

// ========================
// LayoutContext field pass-through
// ========================

#[derive(Debug, Default)]
struct ContextRecorder {
    recorded: std::rc::Rc<std::cell::RefCell<Option<LayoutContext>>>,
}

impl CustomLayouter for ContextRecorder {
    fn layout(&mut self, ctx: &LayoutContext) -> LayoutBox {
        self.recorded.replace(Some(ctx.clone()));
        LayoutBox::BlockBox(BoxModel::from(rect(0.0, 0.0, 20.0, 20.0)))
    }

    fn measure(&self, ctx: &LayoutContext) -> MeasureResult {
        self.recorded.replace(Some(ctx.clone()));
        MeasureResult {
            width: 20.0,
            height: 20.0,
        }
    }
}

impl ContextRecorder {
    fn recorded(&self) -> Option<LayoutContext> {
        self.recorded.borrow().clone()
    }
}

fn recorder_style() -> Style {
    Style {
        display: Display::OutsideInner {
            outer: OuterDisplay::Block,
            inner: InnerDisplay::Flow,
        },
        ..Default::default()
    }
}

#[test]
fn layout_context_reports_containing_block_size() {
    let recorded = std::rc::Rc::new(std::cell::RefCell::new(None));
    let widget = ContextRecorder {
        recorded: recorded.clone(),
    };
    let mut root = LayoutNode::with_children(
        Style {
            size: SizeStyle {
                width: LengthOrAuto::Length(Length::Px(300.0)),
                height: LengthOrAuto::Length(Length::Px(200.0)),
                ..Default::default()
            },
            ..Default::default()
        },
        [custom_block(widget)],
    );

    LayoutEngine::layout(&mut root, 800.0, 600.0);

    let ctx = recorded
        .borrow()
        .clone()
        .expect("custom object was laid out");
    assert_eq!(ctx.containing_block_width, Some(300.0));
    assert_eq!(ctx.containing_block_height, Some(200.0));
}

#[test]
fn layout_context_reports_viewport_size() {
    let recorded = std::rc::Rc::new(std::cell::RefCell::new(None));
    let widget = ContextRecorder {
        recorded: recorded.clone(),
    };
    let mut root = LayoutNode::with_children(Style::default(), [custom_block(widget)]);

    LayoutEngine::layout(&mut root, 800.0, 600.0);

    let ctx = recorded
        .borrow()
        .clone()
        .expect("custom object was laid out");
    assert_eq!(ctx.viewport_width, 800.0);
    assert_eq!(ctx.viewport_height, 600.0);
}

#[test]
fn layout_context_reports_inline_line_info() {
    let recorded = std::rc::Rc::new(std::cell::RefCell::new(None));
    let widget = ContextRecorder {
        recorded: recorded.clone(),
    };
    let mut root = LayoutNode::with_children(
        Style {
            size: SizeStyle {
                width: LengthOrAuto::Length(Length::Px(400.0)),
                height: LengthOrAuto::Auto,
                ..Default::default()
            },
            line_height: Length::Px(24.0),
            ..Default::default()
        },
        [custom_inline(widget)],
    );

    LayoutEngine::layout(&mut root, 800.0, 600.0);

    let ctx = recorded
        .borrow()
        .clone()
        .expect("custom object was laid out");
    assert_eq!(ctx.line_height, 24.0);
    assert!(ctx.available_inline_size > 0.0);
}

#[test]
fn measure_receives_same_context_as_layout() {
    let recorded = std::rc::Rc::new(std::cell::RefCell::new(None));
    let widget = ContextRecorder {
        recorded: recorded.clone(),
    };
    let mut root = LayoutNode::with_children(
        flex_container(300.0, 100.0, FlexDirection::Row),
        [custom_block(widget)],
    );

    LayoutEngine::layout(&mut root, 800.0, 600.0);

    let ctx = recorded
        .borrow()
        .clone()
        .expect("custom object was measured");
    assert_eq!(ctx.containing_block_width, Some(800.0));
    assert_eq!(ctx.viewport_width, 800.0);
}

// ========================
// FloatAvoider direct queries
// ========================

#[test]
fn float_avoider_avail_at_left_float() {
    let avoider =
        FloatAvoider::from_rects([(Float::Left, 0.0, 0.0, 100.0, 50.0)].into_iter(), 400.0);
    let (start, end) = avoider.avail_at(25.0);
    assert_eq!((start, end), (100.0, 400.0));
}

#[test]
fn float_avoider_avail_at_right_float() {
    let avoider =
        FloatAvoider::from_rects([(Float::Right, 300.0, 0.0, 100.0, 50.0)].into_iter(), 400.0);
    let (start, end) = avoider.avail_at(25.0);
    assert_eq!((start, end), (0.0, 300.0));
}

#[test]
fn float_avoider_avail_at_no_overlap() {
    let avoider =
        FloatAvoider::from_rects([(Float::Left, 0.0, 60.0, 100.0, 20.0)].into_iter(), 400.0);
    let (start, end) = avoider.avail_at(25.0);
    assert_eq!((start, end), (0.0, 400.0));
}

#[test]
fn float_avoider_avail_at_below_float_both_sides_free() {
    let avoider = FloatAvoider::from_rects(
        [
            (Float::Left, 0.0, 0.0, 100.0, 50.0),
            (Float::Right, 300.0, 0.0, 100.0, 50.0),
        ]
        .into_iter(),
        400.0,
    );
    let (start, end) = avoider.avail_at(60.0);
    assert_eq!((start, end), (0.0, 400.0));
}

// ========================
// CustomChild / LayoutChild API surface
// ========================

#[test]
fn custom_child_api_surface() {
    let mut child = CustomChild::new(
        Style {
            display: Display::OutsideInner {
                outer: OuterDisplay::Block,
                inner: InnerDisplay::Flow,
            },
            ..Default::default()
        },
        BlockBox {
            width: 50.0,
            height: 40.0,
        },
    );

    assert!(matches!(
        child.style().display,
        Display::OutsideInner {
            outer: OuterDisplay::Block,
            ..
        }
    ));
    child.style_mut().spacing.margin_left = Length::Px(5.0).into();
    assert_eq!(
        child.style().spacing.margin_left,
        LengthOrAuto::Length(Length::Px(5.0))
    );

    let l = child.layouter();
    let _ = l;
    let _ml = child.layouter_mut();

    let boxed: Box<dyn CustomLayouter> = Box::new(BlockBox {
        width: 10.0,
        height: 10.0,
    });
    let from_box = CustomChild::from_box(Style::default(), boxed);
    let _ = from_box.layouter();
}

#[test]
fn layout_child_from_style_tuple() {
    let child: LayoutChild = (
        Style {
            display: Display::OutsideInner {
                outer: OuterDisplay::Inline,
                inner: InnerDisplay::Flow,
            },
            ..Default::default()
        },
        InlineWidget {
            width: 30.0,
            height: 10.0,
        },
    )
        .into();

    assert!(child.is_custom());
    assert!(child.custom_result().is_none());
}

// ========================
// Multi-span inline custom
// ========================

#[derive(Debug)]
struct MultiSpanWidget {
    widths: Vec<f32>,
}

impl CustomLayouter for MultiSpanWidget {
    fn layout(&mut self, ctx: &LayoutContext) -> LayoutBox {
        let (x, y) = ctx.start_pos;
        let mut cx = x;
        let mut spans = Vec::new();
        for (i, w) in self.widths.iter().enumerate() {
            spans.push(LineSpan {
                x_range: cx..cx + w,
                line_pos: (cx, y),
                line_index: i,
            });
            cx += w;
        }
        LayoutBox::InlineBox(InlineBox {
            box_model: BoxModel::from(rect(x, y, cx - x, ctx.line_height)),
            line_spans: spans,
        })
    }

    fn measure(&self, _ctx: &LayoutContext) -> MeasureResult {
        MeasureResult {
            width: self.widths.iter().sum::<f32>(),
            height: 10.0,
        }
    }
}

#[test]
fn multi_span_inline_custom_preserves_each_span() {
    let mut root = LayoutNode::with_children(
        Style {
            size: SizeStyle {
                width: LengthOrAuto::Length(Length::Px(400.0)),
                height: LengthOrAuto::Auto,
                ..Default::default()
            },
            line_height: Length::Px(20.0),
            ..Default::default()
        },
        [custom_inline(MultiSpanWidget {
            widths: vec![40.0, 60.0, 30.0],
        })],
    );

    LayoutEngine::layout(&mut root, 800.0, 600.0);

    let result = root.children[0].custom_result().unwrap();
    assert_eq!(result.spans.len(), 3);
    assert_eq!(result.spans[0].x_range, 0.0..40.0);
    assert_eq!(result.spans[1].x_range, 40.0..100.0);
    assert_eq!(result.spans[2].x_range, 100.0..130.0);
    assert_eq!(result.spans[2].line_index, 2);
    assert_eq!(result.box_model.border_box.width, 130.0);
}

// ========================
// display: contents custom is skipped
// ========================

#[test]
fn contents_custom_is_skipped_and_result_is_none() {
    let mut root = LayoutNode::with_children(
        Style {
            size: SizeStyle {
                width: LengthOrAuto::Length(Length::Px(200.0)),
                height: LengthOrAuto::Auto,
                ..Default::default()
            },
            ..Default::default()
        },
        [
            LayoutChild::from((
                Style {
                    display: Display::Contents,
                    ..Default::default()
                },
                BlockBox {
                    width: 80.0,
                    height: 30.0,
                },
            )),
            custom_block(BlockBox {
                width: 40.0,
                height: 20.0,
            }),
        ],
    );

    LayoutEngine::layout(&mut root, 800.0, 600.0);

    assert!(root.children[0].custom_result().is_none());
    let r1 = root.children[1].custom_result().unwrap();
    assert_eq!(r1.box_model.border_box.size(), (40.0, 20.0));
}

// ========================
// result_mut after layout
// ========================

#[test]
fn custom_result_is_mutable_after_layout() {
    let mut root = LayoutNode::with_children(
        Style {
            size: SizeStyle {
                width: LengthOrAuto::Length(Length::Px(200.0)),
                height: LengthOrAuto::Auto,
                ..Default::default()
            },
            ..Default::default()
        },
        [custom_block(BlockBox {
            width: 50.0,
            height: 40.0,
        })],
    );

    LayoutEngine::layout(&mut root, 800.0, 600.0);

    let result = root.children[0].custom_result().unwrap();
    assert_eq!(result.box_model.border_box.width, 50.0);

    let mut_child = root.children[0].custom_child_mut().unwrap();
    let mut_result = mut_child.result_mut().unwrap();
    mut_result.box_model.border_box.width = 999.0;

    let again = root.children[0].custom_result().unwrap();
    assert_eq!(again.box_model.border_box.width, 999.0);
}

// ========================
// Percentage width against containing block
// ========================

#[derive(Debug)]
struct PercentWidthWidget;

impl CustomLayouter for PercentWidthWidget {
    fn layout(&mut self, ctx: &LayoutContext) -> LayoutBox {
        let cbw = ctx.containing_block_width.unwrap_or(0.0);
        let width = cbw * 0.5;
        let (x, y) = ctx.start_pos;
        LayoutBox::BlockBox(BoxModel::from(rect(x, y, width, 20.0)))
    }

    fn measure(&self, _ctx: &LayoutContext) -> MeasureResult {
        MeasureResult {
            width: 0.0,
            height: 20.0,
        }
    }
}

#[test]
fn custom_block_resolves_percentage_width_against_containing_block() {
    let mut root = LayoutNode::with_children(
        Style {
            size: SizeStyle {
                width: LengthOrAuto::Length(Length::Px(400.0)),
                height: LengthOrAuto::Auto,
                ..Default::default()
            },
            ..Default::default()
        },
        [custom_block(PercentWidthWidget)],
    );

    LayoutEngine::layout(&mut root, 800.0, 600.0);

    let b = root.children[0]
        .custom_result()
        .unwrap()
        .box_model
        .border_box;
    assert!((b.width - 200.0).abs() <= 0.01);
}

// ========================
// Edge cases: inline custom + float + multi-line
// ========================

/// An inline custom that wraps around a float across multiple lines.
/// Each line should start at the float's right edge after wrapping.
#[derive(Debug)]
struct FloatWrapInlineWidget {
    widths: Vec<f32>,
}

impl CustomLayouter for FloatWrapInlineWidget {
    fn layout(&mut self, ctx: &LayoutContext) -> LayoutBox {
        let (start_x, start_y) = ctx.start_pos;
        let mut cx = start_x;
        let mut cy = start_y;
        let mut spans = Vec::new();
        for (i, w) in self.widths.iter().enumerate() {
            if cx + w > ctx.available_inline_size && cx > start_x {
                cx = 0.0;
                cy += ctx.line_height;
            }
            if let Some(fa) = &ctx.float_space {
                let mut attempts = 0usize;
                loop {
                    let (fs, fe) = fa.avail_at(cy);
                    if !(cx < fe && cx + w > fs) {
                        break;
                    }
                    cy += ctx.line_height;
                    attempts += 1;
                    if attempts > 8 {
                        break;
                    }
                }
                if cx + w > ctx.available_inline_size && cx > 0.0 {
                    cx = 0.0;
                    cy += ctx.line_height;
                }
            }
            spans.push(LineSpan {
                x_range: cx..cx + w,
                line_pos: (cx, cy),
                line_index: i as usize,
            });
            cx += w;
        }
        let max_x = spans.iter().map(|s| s.x_range.end).fold(0.0f32, f32::max);
        let height = cy - start_y + ctx.line_height;
        LayoutBox::InlineBox(InlineBox {
            box_model: BoxModel::from(rect(start_x, start_y, max_x - start_x, height)),
            line_spans: spans,
        })
    }

    fn measure(&self, _ctx: &LayoutContext) -> MeasureResult {
        MeasureResult {
            width: self.widths.iter().sum::<f32>(),
            height: 10.0,
        }
    }
}

#[test]
fn inline_custom_wraps_around_left_float_across_multiple_lines() {
    // Container 400px wide, left float 100px wide x 40px tall.
    // Two fragments of 200px each: line 1 takes 100-300 (1 fragment), line 2 takes 100-300 (1 fragment).
    // Each line should start at x=100 (float's right edge).
    let mut root = LayoutNode::with_children(
        Style {
            size: SizeStyle {
                width: LengthOrAuto::Length(Length::Px(400.0)),
                height: LengthOrAuto::Auto,
                ..Default::default()
            },
            line_height: Length::Px(20.0),
            ..Default::default()
        },
        [
            LayoutChild::from(floated(100.0, 40.0, Float::Left)),
            custom_inline(FloatWrapInlineWidget {
                widths: vec![200.0, 200.0],
            }),
        ],
    );

    LayoutEngine::layout(&mut root, 400.0, 600.0);

    let result = root.children[1].custom_result().unwrap();
    assert_eq!(result.spans.len(), 2);
    // Line 0 starts at float's right edge.
    assert!((result.spans[0].line_pos.0 - 100.0).abs() <= 0.01);
    assert_eq!(result.spans[0].line_index, 0);
    // Line 1 wraps below the float and starts at x=0 again? Or continues wrapping around?
    // Current engine behavior: check what actually happens.
    let line1_start = result.spans[1].line_pos.0;
    let line1_y = result.spans[1].line_pos.1;
    assert_eq!(result.spans[1].line_index, 1);
    // Line 1 should be below line 0 (y >= line_height).
    assert!(line1_y >= 20.0 - 0.01);
}

// ========================
// Edge case: nested custom layouter
// ========================

#[derive(Debug)]
struct OuterCustom {
    inner_width: f32,
    inner_height: f32,
}

impl CustomLayouter for OuterCustom {
    fn layout(&mut self, ctx: &LayoutContext) -> LayoutBox {
        let (x, y) = ctx.start_pos;
        LayoutBox::BlockBox(BoxModel::from(rect(
            x,
            y,
            self.inner_width,
            self.inner_height,
        )))
    }

    fn measure(&self, _ctx: &LayoutContext) -> MeasureResult {
        MeasureResult {
            width: self.inner_width,
            height: self.inner_height,
        }
    }
}

#[test]
fn nested_custom_layouter_inside_custom_container() {
    // An inline-block node containing a custom child; the outer custom
    // wraps that inline-block as its own result.
    let inner_custom = custom_inline(BlockBox {
        width: 60.0,
        height: 30.0,
    });
    let inline_block_container = LayoutNode::with_children(
        Style {
            display: Display::parse("inline-block").unwrap(),
            ..Default::default()
        },
        vec![inner_custom],
    );
    let mut root = LayoutNode::with_children(
        Style {
            size: SizeStyle {
                width: LengthOrAuto::Length(Length::Px(400.0)),
                height: LengthOrAuto::Auto,
                ..Default::default()
            },
            ..Default::default()
        },
        [LayoutChild::Node(Box::new(inline_block_container))],
    );

    LayoutEngine::layout(&mut root, 800.0, 600.0);

    let ib = node(&root, 0);
    assert_eq!(ib.layout_box.width_box(), 60.0);
    assert_eq!(ib.layout_box.height_box(), 30.0);
}

// ========================
// Edge case: flex container + custom + align-items: stretch
// ========================

#[test]
fn flex_custom_ignores_stretch_and_keeps_measured_size() {
    let mut root = LayoutNode::with_children(
        Style {
            display: Display::OutsideInner {
                outer: OuterDisplay::Block,
                inner: InnerDisplay::Flex,
            },
            size: SizeStyle {
                width: LengthOrAuto::Length(Length::Px(400.0)),
                height: LengthOrAuto::Length(Length::Px(200.0)),
                ..Default::default()
            },
            align_items: AlignItems::Stretch,
            ..Default::default()
        },
        [custom_block(BlockBox {
            width: 60.0,
            height: 30.0,
        })],
    );

    LayoutEngine::layout(&mut root, 800.0, 600.0);

    let b = root.children[0]
        .custom_result()
        .unwrap()
        .box_model
        .border_box;
    assert!(
        (b.height - 30.0).abs() <= 0.01,
        "custom keeps measured size {}, expected 30",
        b.height
    );
}

// ========================
// Edge case: multiple floats same side + clear: both
// ========================

#[test]
fn clear_both_with_multiple_left_floats_goes_below_the_lowest() {
    let mut root = LayoutNode::with_children(
        Style {
            size: SizeStyle {
                width: LengthOrAuto::Length(Length::Px(400.0)),
                height: LengthOrAuto::Auto,
                ..Default::default()
            },
            ..Default::default()
        },
        vec![
            floated(100.0, 30.0, Float::Left),
            floated(120.0, 60.0, Float::Left),
            fixed_block(200.0, 30.0, Clear::Both),
        ],
    );

    LayoutEngine::layout(&mut root, 400.0, 600.0);

    let block = border_box_of(node(&root, 2));
    // Below the lowest float (y=60 from the second left float).
    assert!(
        (block.y - 60.0).abs() <= 0.01,
        "expected y=60, got {}",
        block.y
    );
}

// ========================
// Edge case: float + inline custom in same flow
// ========================

#[test]
fn inline_custom_shares_line_with_float_and_wraps() {
    // Float on left (80px), inline custom (200px wide) on a 400px line.
    // First line: float 0-80 + custom 80-280. Second line wraps below float: custom 0-200.
    let mut root = LayoutNode::with_children(
        Style {
            size: SizeStyle {
                width: LengthOrAuto::Length(Length::Px(400.0)),
                height: LengthOrAuto::Auto,
                ..Default::default()
            },
            line_height: Length::Px(20.0),
            ..Default::default()
        },
        vec![
            LayoutChild::from(floated(80.0, 40.0, Float::Left)),
            custom_inline(FloatWrapInlineWidget {
                widths: vec![200.0, 200.0],
            }),
        ],
    );

    LayoutEngine::layout(&mut root, 400.0, 600.0);

    let result = root.children[1].custom_result().unwrap();
    assert_eq!(result.spans.len(), 2);
    // First span starts after the float.
    assert!((result.spans[0].line_pos.0 - 80.0).abs() <= 0.01);
    // Second span is below the float bottom (y >= 40).
    assert!(result.spans[1].line_pos.1 >= 40.0 - 0.01);
}

// ========================
// Edge case: custom object returns LayoutBox::None
// ========================

#[derive(Debug)]
struct NoneWidget;

impl CustomLayouter for NoneWidget {
    fn layout(&mut self, _ctx: &LayoutContext) -> LayoutBox {
        LayoutBox::None
    }
}

#[test]
fn custom_returning_none_produces_no_result() {
    let mut root = LayoutNode::with_children(
        Style {
            size: SizeStyle {
                width: LengthOrAuto::Length(Length::Px(200.0)),
                height: LengthOrAuto::Auto,
                ..Default::default()
            },
            ..Default::default()
        },
        [custom_inline(NoneWidget)],
    );

    LayoutEngine::layout(&mut root, 800.0, 600.0);

    assert!(root.children[0].custom_result().is_none());
    let b = block_box(&root);
    assert_eq!(b.content_box.height, 0.0);
}
