use ui_layout::*;

fn tree(depth: usize, seed: usize) -> LayoutNode {
    if depth == 0 {
        return LayoutNode::new(Style {
            size: SizeStyle {
                width: Length::Px(12.0 + (seed % 9) as f32).into(),
                height: Length::Px(8.0 + (seed % 7) as f32).into(),
                ..Default::default()
            },
            ..Default::default()
        });
    }
    LayoutNode::with_children(
        Style {
            display: Display::parse("flex").unwrap(),
            flex_direction: match seed % 4 {
                0 => FlexDirection::Row,
                1 => FlexDirection::Column,
                2 => FlexDirection::RowReverse,
                _ => FlexDirection::ColumnReverse,
            },
            align_items: if seed % 3 == 0 {
                AlignItems::Start
            } else {
                AlignItems::Stretch
            },
            item_style: ItemStyle {
                flex_grow: (seed % 3) as f32,
                ..Default::default()
            },
            size: SizeStyle {
                max_width: Length::Px(300.0).into(),
                ..Default::default()
            },
            spacing: Spacing {
                padding_left: Length::Px(2.0),
                padding_top: Length::Px(1.0),
                ..Default::default()
            },
            column_gap: Length::Px(3.0).into(),
            row_gap: Length::Px(2.0).into(),
            ..Default::default()
        },
        (0..if depth % 3 == 0 { 2 } else { 1 }).map(|i| tree(depth - 1, seed + i + 1)),
    )
}

fn snapshot(node: &LayoutNode, out: &mut String) {
    out.push_str(&format!("{:?}\n", node.layout_box));
    for child in &node.children {
        if let Some(child) = child.node() {
            snapshot(child, out);
        }
    }
}

#[test]
fn deep_flex_measurements_preserve_geometry_across_resize_and_style_changes() {
    for seed in 0..32 {
        let mut root = tree(7, seed);
        LayoutEngine::layout(&mut root, 800.0, 600.0);
        LayoutEngine::layout(&mut root, 800.0, 600.0);
        root.style_mut().size.width = Length::Px(240.0).into();
        LayoutEngine::layout(&mut root, 640.0, 480.0);

        let mut fresh = tree(7, seed);
        fresh.style_mut().size.width = Length::Px(240.0).into();
        LayoutEngine::layout(&mut fresh, 640.0, 480.0);
        let (mut actual, mut expected) = (String::new(), String::new());
        snapshot(&root, &mut actual);
        snapshot(&fresh, &mut expected);
        assert_eq!(actual, expected, "seed {seed}");
    }
}
