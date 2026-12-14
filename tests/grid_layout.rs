mod common;
use common::*;
use ui_layout::*;

fn grid_container(width: f32, columns: Vec<GridTrack>) -> Style {
    Style {
        display: Display::OutsideInner {
            outer: OuterDisplay::Block,
            inner: InnerDisplay::Grid,
        },
        size: SizeStyle {
            width: LengthOrAuto::Length(Length::Px(width)),
            ..Default::default()
        },
        grid_template_columns: columns,
        ..Default::default()
    }
}

fn grid_container_row(height: f32, rows: Vec<GridTrack>) -> Style {
    Style {
        display: Display::OutsideInner {
            outer: OuterDisplay::Block,
            inner: InnerDisplay::Grid,
        },
        size: SizeStyle {
            height: LengthOrAuto::Length(Length::Px(height)),
            ..Default::default()
        },
        grid_template_rows: rows,
        ..Default::default()
    }
}

#[test]
fn fraction_tracks_share_remaining_width() {
    let mut style = grid_container(310.0, vec![GridTrack::Flex(1.0), GridTrack::Flex(2.0)]);
    style.column_gap = LengthOrAuto::Length(Length::Px(10.0));
    let mut root = LayoutNode::with_children(style, [new_child_auto(40.0), new_child_auto(20.0)]);

    LayoutEngine::layout(&mut root, 800.0, 600.0);

    let first = block_box(node(&root, 0));
    let second = block_box(node(&root, 1));
    assert_eq!(first.border_box, rect(0.0, 0.0, 100.0, 40.0));
    assert_eq!(second.border_box, rect(110.0, 0.0, 200.0, 20.0));
}

#[test]
fn auto_track_keeps_linked_japanese_welcome_text_at_intrinsic_width() {
    let style = grid_container(700.0, vec![GridTrack::default(), GridTrack::Flex(1.0)]);

    let linked_text = LayoutNode::with_children(
        Style {
            display: Display::parse("inline").unwrap(),
            line_height: Length::Px(36.0),
            ..Default::default()
        },
        [fragment(201.6, 36.0)],
    );
    let welcome = LayoutNode::with_children(
        Style::default(),
        vec![
            LayoutChild::from(linked_text),
            LayoutChild::from(fragment(172.8, 36.0)),
        ],
    );
    let mut root = LayoutNode::with_children(style, [welcome, new_child_auto(20.0)]);

    LayoutEngine::layout(&mut root, 700.0, 800.0);

    let welcome = node(&root, 0);
    assert!(
        approx_eq(block_box(welcome).content_box.width, 374.4),
        "welcome width should match linked text intrinsic width, got {}",
        block_box(welcome).content_box.width
    );
    assert!(approx_eq(block_box(welcome).border_box.x, 0.0));
    assert!(approx_eq(block_box(node(&root, 1)).border_box.x, 374.4));
    match &node(welcome, 0).layout_box {
        LayoutBox::InlineBox(inline) => assert_eq!(inline.line_spans.len(), 1),
        _ => panic!("linked heading text should remain an inline box"),
    }
    let trailing_text = welcome.children[1].fragment().unwrap();
    assert!(approx_eq(trailing_text.placement.offset.0, 201.6));
    assert!(approx_eq(trailing_text.placement.offset.1, 0.0));
}

#[test]
fn auto_track_shrinks_to_available_space_before_flexible_track() {
    let style = grid_container(300.0, vec![GridTrack::default(), GridTrack::Flex(1.0)]);
    let linked_text = LayoutNode::with_children(
        Style {
            display: Display::parse("inline").unwrap(),
            line_height: Length::Px(36.0),
            ..Default::default()
        },
        [fragment(201.6, 36.0)],
    );
    let welcome = LayoutNode::with_children(
        Style::default(),
        vec![
            LayoutChild::from(linked_text),
            LayoutChild::from(fragment(172.8, 36.0)),
        ],
    );
    let mut root = LayoutNode::with_children(style, [welcome, new_child_auto(20.0)]);

    LayoutEngine::layout(&mut root, 700.0, 800.0);

    assert!(approx_eq(block_box(node(&root, 0)).border_box.width, 300.0));
    assert!(approx_eq(block_box(node(&root, 1)).border_box.x, 300.0));
    assert!(approx_eq(block_box(node(&root, 1)).border_box.width, 0.0));
}

#[test]
fn auto_placement_fills_rows_in_source_order() {
    let mut style = grid_container(
        200.0,
        vec![GridTrack::Breadth(LengthOrAuto::Length(Length::Px(100.0,))); 2],
    );
    style.grid_template_rows = vec![
        GridTrack::Breadth(LengthOrAuto::Length(Length::Px(30.0))),
        GridTrack::Breadth(LengthOrAuto::Length(Length::Px(40.0))),
    ];
    let mut root = LayoutNode::with_children(
        style,
        [
            new_child(10.0, 0.0),
            new_child(10.0, 0.0),
            new_child(10.0, 0.0),
        ],
    );

    LayoutEngine::layout(&mut root, 800.0, 600.0);

    assert_eq!(block_box(node(&root, 0)).border_box.x, 0.0);
    assert_eq!(block_box(node(&root, 0)).border_box.y, 0.0);
    assert_eq!(block_box(node(&root, 1)).border_box.x, 100.0);
    assert_eq!(block_box(node(&root, 1)).border_box.y, 0.0);
    assert_eq!(block_box(node(&root, 2)).border_box.x, 0.0);
    assert_eq!(block_box(node(&root, 2)).border_box.y, 30.0);
}

#[test]
fn explicit_item_can_span_tracks() {
    let style = grid_container(
        300.0,
        vec![
            GridTrack::Flex(1.0),
            GridTrack::Flex(1.0),
            GridTrack::Flex(1.0),
        ],
    );
    let child = LayoutNode::new(Style {
        grid_column: GridPlacement {
            start: Some(2),
            end: GridPlacementEnd::Span(2),
        },
        grid_row: GridPlacement {
            start: Some(1),
            end: GridPlacementEnd::Span(1),
        },
        size: SizeStyle {
            height: LengthOrAuto::Length(Length::Px(25.0)),
            ..Default::default()
        },
        ..Default::default()
    });
    let mut root = LayoutNode::with_children(style, [child]);

    LayoutEngine::layout(&mut root, 800.0, 600.0);

    assert_eq!(
        block_box(node(&root, 0)).border_box,
        rect(100.0, 0.0, 200.0, 25.0)
    );
}

#[test]
fn item_negative_end_spans_to_last_line() {
    let style = grid_container(
        300.0,
        vec![
            GridTrack::Flex(1.0),
            GridTrack::Flex(1.0),
            GridTrack::Flex(1.0),
        ],
    );
    let child = LayoutNode::new(Style {
        grid_column: GridPlacement {
            start: Some(1),
            end: GridPlacementEnd::NegativeLine(1),
        },
        size: SizeStyle {
            height: LengthOrAuto::Length(Length::Px(25.0)),
            ..Default::default()
        },
        ..Default::default()
    });
    let mut root = LayoutNode::with_children(style, [child]);

    LayoutEngine::layout(&mut root, 800.0, 600.0);

    assert_eq!(
        block_box(node(&root, 0)).border_box,
        rect(0.0, 0.0, 300.0, 25.0)
    );
}

#[test]
fn item_negative_end_counts_tracks_backwards() {
    let style = grid_container(
        300.0,
        vec![
            GridTrack::Flex(1.0),
            GridTrack::Flex(1.0),
            GridTrack::Flex(1.0),
        ],
    );
    let child = LayoutNode::new(Style {
        grid_column: GridPlacement {
            start: Some(1),
            end: GridPlacementEnd::NegativeLine(2),
        },
        size: SizeStyle {
            height: LengthOrAuto::Length(Length::Px(25.0)),
            ..Default::default()
        },
        ..Default::default()
    });
    let mut root = LayoutNode::with_children(style, [child]);

    LayoutEngine::layout(&mut root, 800.0, 600.0);

    assert_eq!(
        block_box(node(&root, 0)).border_box,
        rect(0.0, 0.0, 200.0, 25.0)
    );
}

#[test]
fn align_items_center_in_implicit_row() {
    let mut style = grid_container(200.0, vec![GridTrack::Flex(1.0)]);
    style.size.height = LengthOrAuto::Length(Length::Px(200.0));
    style.align_items = AlignItems::Center;

    let mut root = LayoutNode::with_children(style, [new_child(50.0, 50.0)]);

    LayoutEngine::layout(&mut root, 800.0, 600.0);

    assert_eq!(
        block_box(node(&root, 0)).border_box,
        rect(0.0, 75.0, 50.0, 50.0)
    );
}

#[test]
fn align_items_end_in_implicit_row() {
    let mut style = grid_container(200.0, vec![GridTrack::Flex(1.0)]);
    style.size.height = LengthOrAuto::Length(Length::Px(200.0));
    style.align_items = AlignItems::End;

    let mut root = LayoutNode::with_children(style, [new_child(50.0, 50.0)]);

    LayoutEngine::layout(&mut root, 800.0, 600.0);

    assert_eq!(
        block_box(node(&root, 0)).border_box,
        rect(0.0, 150.0, 50.0, 50.0)
    );
}

#[test]
fn align_items_center_in_implicit_column() {
    let mut style = grid_container_row(200.0, vec![GridTrack::Flex(1.0)]);
    style.size.width = LengthOrAuto::Length(Length::Px(200.0));
    style.align_items = AlignItems::Center;

    let mut root = LayoutNode::with_children(style, [new_child(50.0, 50.0)]);

    LayoutEngine::layout(&mut root, 800.0, 600.0);

    assert_eq!(
        block_box(node(&root, 0)).border_box,
        rect(0.0, 75.0, 50.0, 50.0)
    );
}

#[test]
fn auto_track_uses_item_intrinsic_width() {
    let style = grid_container(250.0, vec![GridTrack::default(), GridTrack::Flex(1.0)]);
    let fixed = LayoutNode::new(Style {
        size: SizeStyle {
            width: LengthOrAuto::Length(Length::Px(50.0)),
            height: LengthOrAuto::Length(Length::Px(20.0)),
            ..Default::default()
        },
        ..Default::default()
    });
    let mut root = LayoutNode::with_children(style, [fixed, new_child_auto(20.0)]);

    LayoutEngine::layout(&mut root, 800.0, 600.0);

    assert_eq!(block_box(node(&root, 0)).border_box.width, 50.0);
    assert_eq!(block_box(node(&root, 1)).border_box.x, 50.0);
    assert_eq!(block_box(node(&root, 1)).border_box.width, 200.0);
}

#[test]
fn fixed_repeat_expands_track_pattern() {
    let style = grid_container(
        300.0,
        vec![GridTrack::Repeat(
            GridRepeat::Count(3),
            vec![GridTrack::Flex(1.0)],
        )],
    );
    let mut root = LayoutNode::with_children(
        style,
        [
            new_child(10.0, 0.0),
            new_child(10.0, 0.0),
            new_child(10.0, 0.0),
        ],
    );

    LayoutEngine::layout(&mut root, 800.0, 600.0);

    assert_eq!(block_box(node(&root, 0)).border_box.x, 0.0);
    assert_eq!(block_box(node(&root, 1)).border_box.x, 100.0);
    assert_eq!(block_box(node(&root, 2)).border_box.x, 200.0);
}

#[test]
fn auto_fit_minmax_collapses_empty_tracks() {
    let mut style = grid_container(
        550.0,
        vec![GridTrack::Repeat(
            GridRepeat::AutoFit,
            vec![GridTrack::MinMax(
                Box::new(GridTrack::Breadth(LengthOrAuto::Length(Length::Px(100.0)))),
                Box::new(GridTrack::Flex(1.0)),
            )],
        )],
    );
    style.column_gap = LengthOrAuto::Length(Length::Px(10.0));
    let mut root = LayoutNode::with_children(
        style,
        [
            new_child_auto(10.0),
            new_child_auto(10.0),
            new_child_auto(10.0),
        ],
    );

    LayoutEngine::layout(&mut root, 800.0, 600.0);

    assert!((block_box(node(&root, 0)).border_box.width - 176.66667).abs() < 0.01);
    assert!((block_box(node(&root, 1)).border_box.x - 186.66667).abs() < 0.01);
    assert!((block_box(node(&root, 2)).border_box.x - 373.33334).abs() < 0.01);
}

#[test]
fn named_areas_place_and_span_items() {
    let mut style = grid_container(300.0, vec![GridTrack::Flex(1.0), GridTrack::Flex(2.0)]);
    style.grid_template_areas = vec![
        vec!["header".into(), "header".into()],
        vec!["sidebar".into(), "main".into()],
        vec!["footer".into(), "footer".into()],
    ];
    let item = |area: &str| {
        LayoutNode::new(Style {
            grid_area: Some(area.into()),
            size: SizeStyle {
                height: LengthOrAuto::Length(Length::Px(20.0)),
                ..Default::default()
            },
            ..Default::default()
        })
    };
    let mut root = LayoutNode::with_children(
        style,
        [
            item("header"),
            item("sidebar"),
            item("main"),
            item("footer"),
        ],
    );

    LayoutEngine::layout(&mut root, 800.0, 600.0);

    assert_eq!(
        block_box(node(&root, 0)).border_box,
        rect(0.0, 0.0, 300.0, 20.0)
    );
    assert_eq!(
        block_box(node(&root, 1)).border_box,
        rect(0.0, 20.0, 100.0, 20.0)
    );
    assert_eq!(
        block_box(node(&root, 2)).border_box,
        rect(100.0, 20.0, 200.0, 20.0)
    );
    assert_eq!(
        block_box(node(&root, 3)).border_box,
        rect(0.0, 40.0, 300.0, 20.0)
    );
}

#[test]
fn grid_children_are_relative_to_padded_content_box() {
    let mut style = grid_container(300.0, vec![GridTrack::Flex(1.0), GridTrack::Flex(1.0)]);
    style.column_gap = LengthOrAuto::Length(Length::Px(10.0));
    style.spacing = Spacing {
        padding_left: Length::Px(10.0),
        padding_right: Length::Px(10.0),
        padding_top: Length::Px(10.0),
        padding_bottom: Length::Px(10.0),
        border_left: Length::Px(2.0),
        border_right: Length::Px(2.0),
        border_top: Length::Px(2.0),
        border_bottom: Length::Px(2.0),
        ..Default::default()
    };
    let mut root = LayoutNode::with_children(style, [new_child_auto(20.0), new_child_auto(20.0)]);

    LayoutEngine::layout(&mut root, 800.0, 600.0);

    let root_box = block_box(&root);
    assert_eq!(root_box.content_box.x, 12.0);
    assert_eq!(root_box.content_box.y, 12.0);
    assert_eq!(root_box.content_box.width, 300.0);
    assert_eq!(root_box.border_box.width, 324.0);
    assert_eq!(block_box(node(&root, 0)).border_box.x, 0.0);
    assert_eq!(block_box(node(&root, 0)).border_box.y, 0.0);
    assert_eq!(block_box(node(&root, 0)).border_box.width, 145.0);
    assert_eq!(block_box(node(&root, 1)).border_box.x, 155.0);
}

#[test]
fn mulpiple_inline_in_a_grid_container() {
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
        grid_container(300.0, vec![GridTrack::Flex(1.0), GridTrack::Flex(1.0)]),
        [first, second],
    );

    LayoutEngine::layout(&mut root, 200.0, 100.0);

    assert_eq!(inline_box_model(node(&root, 0)).border_box.x, 0.0);
    assert_eq!(inline_box_model(node(&root, 1)).border_box.x, 150.0);

    let boxes: Vec<BoxModel> = node(&root, 1).layout_box.iter().collect();
    assert_eq!(boxes.len(), 1);
    assert_eq!(boxes[0].border_box.x, 150.0);

    match &node(&root, 1).layout_box {
        LayoutBox::InlineBox(inline) => {
            assert_eq!(inline.line_spans.len(), 1);
            assert_eq!(inline.line_spans[0].line_pos, (150.0, 0.0));
        }
        _ => panic!("expected inline box"),
    }
}

#[test]
fn justify_items_stretch_fills_grid_area() {
    let mut style = grid_container(
        200.0,
        vec![GridTrack::Breadth(LengthOrAuto::Length(Length::Px(100.0)))],
    );
    style.justify_items = JustifyItems::Stretch;

    let mut root = LayoutNode::with_children(style, [new_child_auto(20.0)]);

    LayoutEngine::layout(&mut root, 800.0, 600.0);

    assert_eq!(
        block_box(node(&root, 0)).border_box,
        rect(0.0, 0.0, 100.0, 20.0)
    );
}

#[test]
fn non_stretch_alignment_fit_sizes_auto_grid_item() {
    let mut style = grid_container(
        100.0,
        vec![GridTrack::Breadth(LengthOrAuto::Length(Length::Px(100.0)))],
    );
    style.size.height = LengthOrAuto::Length(Length::Px(100.0));
    style.grid_template_rows = vec![GridTrack::Breadth(LengthOrAuto::Length(Length::Px(100.0)))];
    style.justify_items = JustifyItems::Center;
    style.align_items = AlignItems::Center;

    let item = LayoutNode::with_children(
        Style {
            line_height: Length::Px(30.0),
            ..Default::default()
        },
        [fragment(40.0, 30.0)],
    );
    let mut root = LayoutNode::with_children(style, [item]);

    LayoutEngine::layout(&mut root, 800.0, 600.0);

    assert_eq!(
        block_box(node(&root, 0)).border_box,
        rect(30.0, 35.0, 40.0, 30.0)
    );
}

#[test]
fn justify_items_start_keeps_item_at_start_of_grid_area() {
    let mut style = grid_container(
        200.0,
        vec![GridTrack::Breadth(LengthOrAuto::Length(Length::Px(100.0)))],
    );
    style.justify_items = JustifyItems::Start;

    let mut root = LayoutNode::with_children(style, [new_child(30.0, 20.0)]);

    LayoutEngine::layout(&mut root, 800.0, 600.0);

    assert_eq!(
        block_box(node(&root, 0)).border_box,
        rect(0.0, 0.0, 20.0, 30.0)
    );
}

#[test]
fn justify_items_center_centers_item_in_grid_area() {
    let mut style = grid_container(
        200.0,
        vec![GridTrack::Breadth(LengthOrAuto::Length(Length::Px(100.0)))],
    );
    style.justify_items = JustifyItems::Center;

    let mut root = LayoutNode::with_children(style, [new_child(30.0, 20.0)]);

    LayoutEngine::layout(&mut root, 800.0, 600.0);

    assert_eq!(
        block_box(node(&root, 0)).border_box,
        rect(40.0, 0.0, 20.0, 30.0)
    );
}

#[test]
fn justify_items_end_places_item_at_end_of_grid_area() {
    let mut style = grid_container(
        200.0,
        vec![GridTrack::Breadth(LengthOrAuto::Length(Length::Px(100.0)))],
    );
    style.justify_items = JustifyItems::End;

    let mut root = LayoutNode::with_children(style, [new_child(30.0, 20.0)]);

    LayoutEngine::layout(&mut root, 800.0, 600.0);

    assert_eq!(
        block_box(node(&root, 0)).border_box,
        rect(80.0, 0.0, 20.0, 30.0)
    );
}

#[test]
fn justify_self_overrides_justify_items() {
    let mut style = grid_container(
        200.0,
        vec![GridTrack::Breadth(LengthOrAuto::Length(Length::Px(100.0)))],
    );
    style.justify_items = JustifyItems::Center;

    let child = LayoutNode::new(Style {
        item_style: ItemStyle {
            justify_self: Some(JustifyItems::End),
            ..Default::default()
        },
        size: SizeStyle {
            width: LengthOrAuto::Length(Length::Px(30.0)),
            height: LengthOrAuto::Length(Length::Px(20.0)),
            ..Default::default()
        },
        ..Default::default()
    });

    let mut root = LayoutNode::with_children(style, [child]);

    LayoutEngine::layout(&mut root, 800.0, 600.0);

    assert_eq!(
        block_box(node(&root, 0)).border_box,
        rect(70.0, 0.0, 30.0, 20.0)
    );
}

#[test]
fn justify_items_stretch_does_not_override_fixed_width() {
    let mut style = grid_container(
        200.0,
        vec![GridTrack::Breadth(LengthOrAuto::Length(Length::Px(100.0)))],
    );
    style.justify_items = JustifyItems::Stretch;

    let child = LayoutNode::new(Style {
        size: SizeStyle {
            width: LengthOrAuto::Length(Length::Px(30.0)),
            height: LengthOrAuto::Length(Length::Px(20.0)),
            ..Default::default()
        },
        ..Default::default()
    });

    let mut root = LayoutNode::with_children(style, [child]);

    LayoutEngine::layout(&mut root, 800.0, 600.0);

    assert_eq!(
        block_box(node(&root, 0)).border_box,
        rect(0.0, 0.0, 30.0, 20.0)
    );
}

#[test]
fn align_items_end_places_item_at_end_of_grid_area() {
    let mut style = grid_container_row(
        200.0,
        vec![GridTrack::Breadth(LengthOrAuto::Length(Length::Px(100.0)))],
    );
    style.align_items = AlignItems::End;

    let mut root = LayoutNode::with_children(style, [new_child(30.0, 20.0)]);

    LayoutEngine::layout(&mut root, 800.0, 600.0);

    assert_eq!(
        block_box(node(&root, 0)).border_box,
        rect(0.0, 70.0, 20.0, 30.0)
    );
}

#[test]
fn align_items_end_places_item_at_center_of_grid_area() {
    let mut style = grid_container_row(
        200.0,
        vec![GridTrack::Breadth(LengthOrAuto::Length(Length::Px(100.0)))],
    );
    style.align_items = AlignItems::Center;

    let mut root = LayoutNode::with_children(style, [new_child(30.0, 20.0)]);

    LayoutEngine::layout(&mut root, 800.0, 600.0);

    assert_eq!(
        block_box(node(&root, 0)).border_box,
        rect(0.0, 35.0, 20.0, 30.0)
    );
}

#[test]
fn align_self_overrides_align_items() {
    let mut style = grid_container_row(
        200.0,
        vec![GridTrack::Breadth(LengthOrAuto::Length(Length::Px(100.0)))],
    );
    style.align_items = AlignItems::Center;

    let child = LayoutNode::new(Style {
        item_style: ItemStyle {
            align_self: Some(AlignItems::End),
            ..Default::default()
        },
        size: SizeStyle {
            width: LengthOrAuto::Length(Length::Px(30.0)),
            height: LengthOrAuto::Length(Length::Px(20.0)),
            ..Default::default()
        },
        ..Default::default()
    });

    let mut root = LayoutNode::with_children(style, [child]);

    LayoutEngine::layout(&mut root, 800.0, 600.0);

    assert_eq!(
        block_box(node(&root, 0)).border_box,
        rect(0.0, 80.0, 30.0, 20.0)
    );
}

#[test]
fn align_items_stretch_does_not_override_fixed_height() {
    let mut style = grid_container_row(
        200.0,
        vec![GridTrack::Breadth(LengthOrAuto::Length(Length::Px(100.0)))],
    );
    style.align_items = AlignItems::Stretch;

    let child = LayoutNode::new(Style {
        size: SizeStyle {
            width: LengthOrAuto::Length(Length::Px(30.0)),
            height: LengthOrAuto::Length(Length::Px(20.0)),
            ..Default::default()
        },
        ..Default::default()
    });

    let mut root = LayoutNode::with_children(style, [child]);

    LayoutEngine::layout(&mut root, 800.0, 600.0);

    assert_eq!(
        block_box(node(&root, 0)).border_box,
        rect(0.0, 0.0, 30.0, 20.0)
    );
}

#[test]
fn implicit_row_does_not_stretch_to_container_when_align_content_start() {
    let mut style = grid_container(200.0, vec![GridTrack::Flex(1.0)]);
    style.size.height = LengthOrAuto::Length(Length::Px(200.0));
    style.align_content = AlignContent::Start;

    let mut root = LayoutNode::with_children(style, [new_child(50.0, 50.0)]);

    LayoutEngine::layout(&mut root, 800.0, 600.0);

    assert_eq!(
        block_box(node(&root, 0)).border_box,
        rect(0.0, 0.0, 50.0, 50.0)
    );
}

#[test]
fn item_margins_size_auto_tracks_and_offset_placement() {
    fn margined_item(width: f32, margin: f32) -> LayoutNode {
        LayoutNode::new(Style {
            size: SizeStyle {
                width: LengthOrAuto::Length(Length::Px(width)),
                height: LengthOrAuto::Length(Length::Px(20.0)),
                ..Default::default()
            },
            spacing: Spacing {
                margin_left: LengthOrAuto::Length(Length::Px(margin)),
                margin_top: LengthOrAuto::Length(Length::Px(margin)),
                margin_right: LengthOrAuto::Length(Length::Px(margin)),
                margin_bottom: LengthOrAuto::Length(Length::Px(margin)),
                ..Default::default()
            },
            ..Default::default()
        })
    }

    let mut root = LayoutNode::with_children(
        grid_container(
            400.0,
            vec![GridTrack::Breadth(LengthOrAuto::Auto), GridTrack::Flex(1.0)],
        ),
        [margined_item(100.0, 5.0), new_child_auto(20.0)],
    );

    LayoutEngine::layout(&mut root, 800.0, 600.0);

    let first = block_box(node(&root, 0)).border_box;
    let second = block_box(node(&root, 1)).border_box;
    assert_eq!(first.x, 5.0, "the margin offsets the item in its grid area");
    assert_eq!(first.width, 100.0);
    assert_eq!(
        second.x, 110.0,
        "an auto track is sized by the item's margin box"
    );
    assert_eq!(second.width, 290.0, "the 1fr track keeps the rest");
    assert_eq!(
        block_box(&root).content_box.height,
        30.0,
        "an auto row includes the item's vertical margins"
    );
}

#[test]
fn justify_content_start_keeps_tracks_at_container_start() {
    let mut style = grid_container(
        400.0,
        vec![
            GridTrack::Breadth(LengthOrAuto::Length(Length::Px(100.0))),
            GridTrack::Breadth(LengthOrAuto::Length(Length::Px(50.0))),
        ],
    );
    style.justify_content = JustifyContent::Start;
    let mut root = LayoutNode::with_children(
        style,
        [new_child_auto(20.0), new_child_auto(20.0)],
    );

    LayoutEngine::layout(&mut root, 800.0, 600.0);

    assert_eq!(block_box(node(&root, 0)).border_box.x, 0.0);
    assert_eq!(block_box(node(&root, 1)).border_box.x, 100.0);
}

#[test]
fn justify_content_center_centers_tracks_in_container() {
    let mut style = grid_container(
        400.0,
        vec![
            GridTrack::Breadth(LengthOrAuto::Length(Length::Px(100.0))),
            GridTrack::Breadth(LengthOrAuto::Length(Length::Px(50.0))),
        ],
    );
    style.justify_content = JustifyContent::Center;
    let mut root = LayoutNode::with_children(
        style,
        [new_child_auto(20.0), new_child_auto(20.0)],
    );

    LayoutEngine::layout(&mut root, 800.0, 600.0);

    // Tracks total width = 150px, remaining = 250px, center offset = 125px
    assert!((block_box(node(&root, 0)).border_box.x - 125.0).abs() < 0.01);
    assert!((block_box(node(&root, 1)).border_box.x - 225.0).abs() < 0.01);
}

#[test]
fn justify_content_end_puts_tracks_at_container_end() {
    let mut style = grid_container(
        400.0,
        vec![
            GridTrack::Breadth(LengthOrAuto::Length(Length::Px(100.0))),
            GridTrack::Breadth(LengthOrAuto::Length(Length::Px(50.0))),
        ],
    );
    style.justify_content = JustifyContent::End;
    let mut root = LayoutNode::with_children(
        style,
        [new_child_auto(20.0), new_child_auto(20.0)],
    );

    LayoutEngine::layout(&mut root, 800.0, 600.0);

    // Tracks total width = 150px, remaining = 250px, end offset = 250px
    assert!((block_box(node(&root, 0)).border_box.x - 250.0).abs() < 0.01);
    assert!((block_box(node(&root, 1)).border_box.x - 350.0).abs() < 0.01);
}

#[test]
fn justify_content_space_between_distributes_space_between_tracks() {
    let mut style = grid_container(
        400.0,
        vec![
            GridTrack::Breadth(LengthOrAuto::Length(Length::Px(100.0))),
            GridTrack::Breadth(LengthOrAuto::Length(Length::Px(50.0))),
            GridTrack::Breadth(LengthOrAuto::Length(Length::Px(50.0))),
        ],
    );
    style.justify_content = JustifyContent::SpaceBetween;
    let mut root = LayoutNode::with_children(
        style,
        [
            new_child_auto(20.0),
            new_child_auto(20.0),
            new_child_auto(20.0),
        ],
    );

    LayoutEngine::layout(&mut root, 800.0, 600.0);

    // Tracks total = 200px, remaining = 200px, gap = 200 / (3-1) = 100px
    assert!((block_box(node(&root, 0)).border_box.x - 0.0).abs() < 0.01);
    assert!((block_box(node(&root, 1)).border_box.x - 200.0).abs() < 0.01);
    assert!((block_box(node(&root, 2)).border_box.x - 350.0).abs() < 0.01);
}

#[test]
fn justify_content_space_around_distributes_space_around_tracks() {
    let mut style = grid_container(
        400.0,
        vec![
            GridTrack::Breadth(LengthOrAuto::Length(Length::Px(100.0))),
            GridTrack::Breadth(LengthOrAuto::Length(Length::Px(50.0))),
        ],
    );
    style.justify_content = JustifyContent::SpaceAround;
    let mut root = LayoutNode::with_children(
        style,
        [new_child_auto(20.0), new_child_auto(20.0)],
    );

    LayoutEngine::layout(&mut root, 800.0, 600.0);

    // Tracks total = 150px, remaining = 250px, gap = 125px, offset = 62.5px
    assert!((block_box(node(&root, 0)).border_box.x - 62.5).abs() < 0.01);
    assert!((block_box(node(&root, 1)).border_box.x - 287.5).abs() < 0.01);
}

#[test]
fn justify_content_space_evenly_distributes_space_evenly() {
    let mut style = grid_container(
        400.0,
        vec![
            GridTrack::Breadth(LengthOrAuto::Length(Length::Px(100.0))),
            GridTrack::Breadth(LengthOrAuto::Length(Length::Px(50.0))),
        ],
    );
    style.justify_content = JustifyContent::SpaceEvenly;
    let mut root = LayoutNode::with_children(
        style,
        [new_child_auto(20.0), new_child_auto(20.0)],
    );

    LayoutEngine::layout(&mut root, 800.0, 600.0);

    // Tracks total = 150px, remaining = 250px, gap = 250/3 ≈ 83.33px
    assert!((block_box(node(&root, 0)).border_box.x - 83.3333).abs() < 0.01);
    assert!((block_box(node(&root, 1)).border_box.x - 266.6667).abs() < 0.01);
}
