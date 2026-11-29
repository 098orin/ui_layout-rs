#![allow(dead_code)]
use ui_layout::*;

pub fn node(n: &LayoutNode, idx: usize) -> &LayoutNode {
    n.children[idx].node().expect("expected node child")
}

pub fn block_box(n: &LayoutNode) -> &BoxModel {
    match &n.layout_box {
        LayoutBox::BlockBox(b) => b,
        _ => panic!("expected block box"),
    }
}

pub fn inline_box_model(n: &LayoutNode) -> &BoxModel {
    match &n.layout_box {
        LayoutBox::InlineBox(inline) => {
            if let Some(span) = inline.line_spans.get(0) {
                assert_eq!(
                    (inline.box_model.border_box.x, inline.box_model.border_box.y),
                    span.line_pos
                );
            }

            &inline.box_model
        }
        _ => panic!("expected inline box"),
    }
}

pub fn fragment(width: f32, height: f32) -> ItemFragment {
    ItemFragment::Fragment(Fragment { width, height })
}

pub fn new_child(height: f32, width: f32) -> LayoutNode {
    LayoutNode::new(Style {
        size: SizeStyle {
            width: LengthOrAuto::Length(Length::Px(width)),
            height: LengthOrAuto::Length(Length::Px(height)),
            ..Default::default()
        },
        ..Default::default()
    })
}

pub fn new_child_auto(height: f32) -> LayoutNode {
    LayoutNode::new(Style {
        size: SizeStyle {
            height: LengthOrAuto::Length(Length::Px(height)),
            ..Default::default()
        },
        ..Default::default()
    })
}

pub fn block_child(height: f32, mt: f32, mb: f32) -> LayoutNode {
    LayoutNode::new(Style {
        size: SizeStyle {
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

pub fn flex_container(width: f32, height: f32, direction: FlexDirection) -> Style {
    Style {
        display: Display::OutsideInner {
            outer: OuterDisplay::Block,
            inner: InnerDisplay::Flex,
        },
        size: SizeStyle {
            width: LengthOrAuto::Length(Length::Px(width)),
            height: LengthOrAuto::Length(Length::Px(height)),
            ..Default::default()
        },
        flex_direction: direction,
        ..Default::default()
    }
}

pub fn rect(x: f32, y: f32, width: f32, height: f32) -> Rect {
    Rect {
        x,
        y,
        width,
        height,
    }
}

fn style_with_outer(outer: OuterDisplay) -> Style {
    Style {
        display: Display::OutsideInner {
            outer,
            inner: InnerDisplay::Flow,
        },
        ..Default::default()
    }
}

/// Wraps an inline-level [`CustomLayouter`] object as a [`LayoutChild::Custom`].
pub fn custom_inline(obj: impl CustomLayouter + 'static) -> LayoutChild {
    LayoutChild::from((style_with_outer(OuterDisplay::Inline), obj))
}

/// Wraps a block-level [`CustomLayouter`] object as a [`LayoutChild::Custom`].
pub fn custom_block(obj: impl CustomLayouter + 'static) -> LayoutChild {
    LayoutChild::from((style_with_outer(OuterDisplay::Block), obj))
}

/// Wraps a hidden (display: none) [`CustomLayouter`] object as a
/// [`LayoutChild::Custom`].
pub fn custom_none(obj: impl CustomLayouter + 'static) -> LayoutChild {
    LayoutChild::from((
        Style {
            display: Display::None,
            ..Style::default()
        },
        obj,
    ))
}

pub fn approx_eq(a: f32, b: f32) -> bool {
    (a - b).abs() < 0.01
}

/// Builds a floated leaf node with the given size and side.
pub fn floated(width: f32, height: f32, side: Float) -> LayoutNode {
    LayoutNode::new(Style {
        float: side,
        size: SizeStyle {
            width: Length::Px(width).into(),
            height: Length::Px(height).into(),
            ..Default::default()
        },
        ..Default::default()
    })
}

/// Builds a block leaf node with the given size and clear property.
pub fn fixed_block(width: f32, height: f32, clear: Clear) -> LayoutNode {
    LayoutNode::new(Style {
        clear,
        size: SizeStyle {
            width: Length::Px(width).into(),
            height: Length::Px(height).into(),
            ..Default::default()
        },
        ..Default::default()
    })
}

/// Returns the border box of a block or inline layout result.
pub fn border_box_of(n: &LayoutNode) -> Rect {
    match &n.layout_box {
        LayoutBox::BlockBox(b) => b.border_box,
        LayoutBox::InlineBox(b) => b.box_model.border_box,
        _ => panic!("expected a block or inline box"),
    }
}
