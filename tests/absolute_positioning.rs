//! Absolutely positioned boxes place their margin box against the containing
//! block, and resolve `left`/`right`/`top`/`bottom` against its padding box.
//!
//! Coordinates asserted here are the ones the engine stores (relative to the
//! parent's content box); the absolute value is noted where it matters, because
//! the padding-box origin sits `padding` inside the content-box origin.

use ui_layout::*;

fn px(value: f32) -> LengthOrAuto {
    LengthOrAuto::Length(Length::Px(value))
}

fn pct(value: f32) -> LengthOrAuto {
    LengthOrAuto::Length(Length::Percent(value))
}

fn len(value: f32) -> Length {
    Length::Px(value)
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

fn bordered_padded(style: Style, border: f32, padding: f32) -> Style {
    Style {
        spacing: Spacing {
            border_left: len(border),
            border_right: len(border),
            border_top: len(border),
            border_bottom: len(border),
            padding_left: len(padding),
            padding_right: len(padding),
            padding_top: len(padding),
            padding_bottom: len(padding),
            ..style.spacing
        },
        ..style
    }
}

fn relative(style: Style) -> Style {
    Style {
        position: PositionStyle {
            kind: Position::Relative,
            ..Default::default()
        },
        ..style
    }
}

fn absolute(style: Style, position: PositionStyle) -> Style {
    Style { position, ..style }
}

fn margin_box(left: f32, top: f32) -> Spacing {
    Spacing {
        margin_left: px(left).into(),
        margin_top: px(top).into(),
        ..Default::default()
    }
}

fn border_box(node: &LayoutNode) -> Rect {
    node.layout_box
        .iter()
        .next()
        .expect("expected a layout box")
        .border_box
}

fn child(node: &LayoutNode, index: usize) -> &LayoutNode {
    node.children[index].node().expect("expected node child")
}

/// The Speedometer `section#home` shape: `left: 50%; top: 50%` with
/// `margin: calc(...-421px) 0 0 calc(...-421px)`. The offsets select the top
/// left of the *margin* box, so the border box lands half a box minus the
/// margin inside the containing block.
#[test]
fn absolute_offsets_place_the_margin_box() {
    let section = LayoutNode::new(absolute(
        bordered_padded(
            Style {
                spacing: margin_box(-421.0, -321.0),
                ..sized(Some(800.0), Some(600.0))
            },
            6.0,
            15.0,
        ),
        PositionStyle {
            kind: Position::Absolute,
            left: pct(50.0),
            top: pct(50.0),
            right: LengthOrAuto::Auto,
            bottom: LengthOrAuto::Auto,
        },
    ));
    let parent =
        LayoutNode::with_children(relative(sized(Some(1424.0), Some(584.0))), vec![section]);
    let mut root = LayoutNode::with_children(sized(None, None), vec![parent]);
    LayoutEngine::layout(&mut root, 1440.0, 600.0);

    let box_model = child(child(&root, 0), 0).layout_box.iter().next().unwrap();
    // 50% of 1424 - 421, 50% of 584 - 321.
    assert_eq!(box_model.border_box.x, 291.0);
    assert_eq!(box_model.border_box.y, -29.0);
    // The border box keeps its own size: 800 content + 2 * (15 + 6).
    assert_eq!(box_model.border_box.width, 842.0);
    assert_eq!(box_model.border_box.height, 642.0);
}

/// `right`/`bottom` place the margin box against the opposite padding edge.
#[test]
fn right_and_bottom_offsets_place_the_margin_box() {
    let item = LayoutNode::new(absolute(
        Style {
            spacing: Spacing {
                margin_right: px(10.0).into(),
                margin_bottom: px(4.0).into(),
                ..Default::default()
            },
            ..sized(Some(65.0), Some(20.0))
        },
        PositionStyle {
            kind: Position::Absolute,
            left: LengthOrAuto::Auto,
            top: LengthOrAuto::Auto,
            right: px(0.0),
            bottom: px(0.0),
        },
    ));
    let parent = LayoutNode::with_children(
        bordered_padded(relative(sized(Some(800.0), Some(200.0))), 6.0, 15.0),
        vec![item],
    );
    let mut root = LayoutNode::with_children(sized(None, None), vec![parent]);
    LayoutEngine::layout(&mut root, 1440.0, 600.0);

    // Padding box: x 6..836 (width 830), y 6..236 (height 230) in absolute
    // coordinates; the parent's content origin is (21, 21).
    let model = child(child(&root, 0), 0).layout_box.iter().next().unwrap();
    assert_eq!(model.border_box.x, 836.0 - 10.0 - 65.0 - 21.0);
    assert_eq!(model.border_box.y, 236.0 - 4.0 - 20.0 - 21.0);
}

/// Offsets of an absolutely positioned box resolve against the padding box of
/// its containing block, which is the parent's content box grown by the
/// parent's padding — the reported `left: -70` becomes `-85` relative to the
/// content box because the containing block starts 15px further left.
#[test]
fn absolute_offsets_resolve_against_the_containing_block_padding_box() {
    let logo = LayoutNode::new(absolute(
        sized(Some(75.0), Some(406.0)),
        PositionStyle {
            kind: Position::Absolute,
            left: px(-70.0),
            top: px(155.0),
            right: LengthOrAuto::Auto,
            bottom: LengthOrAuto::Auto,
        },
    ));
    let section = LayoutNode::with_children(
        bordered_padded(relative(sized(Some(800.0), None)), 6.0, 15.0),
        vec![logo],
    );
    let mut root = LayoutNode::with_children(sized(None, None), vec![section]);
    LayoutEngine::layout(&mut root, 1440.0, 600.0);

    let model = child(child(&root, 0), 0).layout_box.iter().next().unwrap();
    // The section's content origin is (21, 21) and its padding edge (6, 6).
    assert_eq!(model.border_box.x, 6.0 - 70.0 - 21.0);
    assert_eq!(model.border_box.y, 6.0 + 155.0 - 21.0);
}

/// A positioned box is the containing block for its own absolute children, so
/// `right: 0` inside the 75px-wide logo sits at the logo's right padding edge.
#[test]
fn absolute_child_of_a_positioned_box_uses_that_box_as_containing_block() {
    let version = LayoutNode::new(absolute(
        sized(Some(65.0), None),
        PositionStyle {
            kind: Position::Absolute,
            left: LengthOrAuto::Auto,
            top: px(-105.0),
            right: px(0.0),
            bottom: LengthOrAuto::Auto,
        },
    ));
    let logo = LayoutNode::with_children(
        absolute(
            sized(Some(75.0), Some(406.0)),
            PositionStyle {
                kind: Position::Absolute,
                left: px(-70.0),
                top: px(155.0),
                right: LengthOrAuto::Auto,
                bottom: LengthOrAuto::Auto,
            },
        ),
        vec![version],
    );
    let section = LayoutNode::with_children(
        bordered_padded(relative(sized(Some(800.0), None)), 6.0, 15.0),
        vec![logo],
    );
    let mut root = LayoutNode::with_children(sized(None, None), vec![section]);
    LayoutEngine::layout(&mut root, 1440.0, 600.0);

    let logo = child(child(&root, 0), 0);
    let version = child(logo, 0);
    assert_eq!(border_box(version).x, 75.0 - 65.0);
    assert_eq!(border_box(version).y, -105.0);
}
