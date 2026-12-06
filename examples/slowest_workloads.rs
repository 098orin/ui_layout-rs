use std::time::Instant;
use ui_layout::*;

fn px(v: f32) -> LengthOrAuto {
    LengthOrAuto::Length(Length::Px(v))
}

fn pct(v: f32) -> LengthOrAuto {
    LengthOrAuto::Length(Length::Percent(v))
}

fn root_styles() -> Style {
    Style {
        display: Display::OutsideInner {
            outer: OuterDisplay::Block,
            inner: InnerDisplay::Flex,
        },
        size: SizeStyle {
            width: px(1000.0),
            height: px(800.0),
            ..Default::default()
        },
        ..Default::default()
    }
}

/// fit_nesting: 深い入れ子 + Expand (101kノード相当)
fn fit_nesting_tree(depth: usize, remaining: &mut usize) -> LayoutNode {
    if depth == 0 || *remaining == 0 {
        return LayoutNode::new(Style {
            size: SizeStyle {
                width: px(10.0),
                height: px(10.0),
                ..Default::default()
            },
            ..Default::default()
        });
    }
    *remaining -= 1;
    let mut node = LayoutNode::new(Style {
        display: Display::OutsideInner {
            outer: OuterDisplay::Block,
            inner: InnerDisplay::Flex,
        },
        size: SizeStyle {
            width: LengthOrAuto::Auto,
            height: LengthOrAuto::Auto,
            ..Default::default()
        },
        flex_direction: FlexDirection::Row,
        ..Default::default()
    });
    let children_count = 4.min(*remaining);
    let mut children = Vec::with_capacity(children_count);
    for _ in 0..children_count {
        children.push(LayoutChild::Node(Box::new(fit_nesting_tree(
            depth - 1,
            remaining,
        ))));
    }
    node.children = children;
    node
}

/// wide_no_wrap_simple_many: 広い分岐 (100kノード相当)
fn wide_tree(fanout: usize, depth: usize) -> LayoutNode {
    let mut node = LayoutNode::new(root_styles());
    if depth == 0 {
        return node;
    }
    let mut children = Vec::with_capacity(fanout);
    for _ in 0..fanout {
        children.push(LayoutChild::Node(Box::new(wide_tree(fanout, depth - 1))));
    }
    node.children = children;
    node
}

/// flex_expand_weights: 重み付きFlex (15kノード相当)
/// 1つのコンテナに15kのFlexアイテム（幅広、重み付き）
fn flex_weights_tree(count: usize) -> LayoutNode {
    let mut root = LayoutNode::new(Style {
        display: Display::OutsideInner {
            outer: OuterDisplay::Block,
            inner: InnerDisplay::Flex,
        },
        size: SizeStyle {
            width: px(1000.0),
            height: LengthOrAuto::Auto,
            ..Default::default()
        },
        flex_direction: FlexDirection::Row,
        ..Default::default()
    });
    let mut children = Vec::with_capacity(count);
    for i in 0..count {
        children.push(LayoutChild::Node(Box::new(LayoutNode::new(Style {
            size: SizeStyle {
                width: px(10.0),
                height: px(10.0),
                ..Default::default()
            },
            item_style: ItemStyle {
                flex_grow: 1.0 + (i % 5) as f32,
                flex_shrink: 1.0,
                ..Default::default()
            },
            ..Default::default()
        }))));
    }
    root.children = children;
    root
}

/// nested_vertical_stack: 垂直スタック (10kノード相当)
/// 1つの垂直コンテナに10kの兄弟ノード（arewelayoutyet テンプレートと同構成）
fn vertical_stack(count: usize) -> LayoutNode {
    let mut root = LayoutNode::new(Style {
        display: Display::OutsideInner {
            outer: OuterDisplay::Block,
            inner: InnerDisplay::Flex,
        },
        size: SizeStyle {
            width: px(200.0),
            height: LengthOrAuto::Auto,
            ..Default::default()
        },
        flex_direction: FlexDirection::Column,
        ..Default::default()
    });
    let mut children = Vec::with_capacity(count);
    for _ in 0..count {
        children.push(LayoutChild::Node(Box::new(LayoutNode::new(Style {
            size: SizeStyle {
                width: LengthOrAuto::Auto,
                height: px(1.0),
                ..Default::default()
            },
            ..Default::default()
        }))));
    }
    root.children = children;
    root
}

/// wide_wrapping: 折り返し (10kノード相当)
fn wrapping_tree(count: usize) -> LayoutNode {
    let mut root = LayoutNode::new(Style {
        display: Display::OutsideInner {
            outer: OuterDisplay::Block,
            inner: InnerDisplay::Flex,
        },
        size: SizeStyle {
            width: px(100.0),
            height: LengthOrAuto::Auto,
            ..Default::default()
        },
        flex_direction: FlexDirection::Row,
        flex_wrap: FlexWrap::Wrap,
        ..Default::default()
    });
    let mut children = Vec::with_capacity(count);
    for _ in 0..count {
        children.push(LayoutChild::Node(Box::new(LayoutNode::new(Style {
            size: SizeStyle {
                width: px(10.0),
                height: px(10.0),
                ..Default::default()
            },
            ..Default::default()
        }))));
    }
    root.children = children;
    root
}

/// expand_with_max_constraint: 百分比 + Max (3kノード相当)
fn expand_max_constraint(count: usize) -> LayoutNode {
    let mut root = LayoutNode::new(Style {
        display: Display::OutsideInner {
            outer: OuterDisplay::Block,
            inner: InnerDisplay::Flex,
        },
        size: SizeStyle {
            width: px(100.0),
            height: LengthOrAuto::Auto,
            ..Default::default()
        },
        flex_direction: FlexDirection::Row,
        ..Default::default()
    });
    let mut children = Vec::with_capacity(count);
    for _ in 0..count {
        children.push(LayoutChild::Node(Box::new(LayoutNode::new(Style {
            size: SizeStyle {
                width: pct(0.5),
                height: px(10.0),
                max_width: px(60.0),
                ..Default::default()
            },
            ..Default::default()
        }))));
    }
    root.children = children;
    root
}

fn measure(name: &str, root: &mut LayoutNode, width: f32, height: f32) {
    // 1回目（キャッシュクリア）
    let t1 = {
        let start = Instant::now();
        LayoutEngine::layout(root, width, height);
        start.elapsed()
    };
    // 2回目（キャッシュ効き）
    let t2 = {
        let start = Instant::now();
        LayoutEngine::layout(root, width, height);
        start.elapsed()
    };
    println!("{name}:");
    println!("  1st layout: {t1:?}");
    println!("  2nd layout: {t2:?}");
}

fn main() {
    println!("ui_layout slowest-workload benchmarks (1st vs 2nd layout)");
    println!("========================================================");

    // fit_nesting (deep nesting + Expand)
    {
        let mut remaining = 100_000usize;
        let mut root = LayoutNode::new(root_styles());
        root.children = vec![LayoutChild::Node(Box::new(fit_nesting_tree(
            12,
            &mut remaining,
        )))];
        measure(
            "fit_nesting (~100k nodes, deep+expand)",
            &mut root,
            1000.0,
            800.0,
        );
    }

    // wide_no_wrap_simple_many (wide branch)
    {
        // fanout 10, depth 5 = ~111,111 nodes
        let mut root = wide_tree(10, 5);
        measure(
            "wide_no_wrap_simple_many (~111k nodes, wide)",
            &mut root,
            1000.0,
            800.0,
        );
    }

    // flex_expand_weights (weighted flex)
    {
        let mut root = flex_weights_tree(15_000);
        measure(
            "flex_expand_weights (15k nodes, weighted flex)",
            &mut root,
            1000.0,
            800.0,
        );
    }

    // nested_vertical_stack (vertical stack)
    {
        let mut root = vertical_stack(10_000);
        measure(
            "nested_vertical_stack (10k nodes, vertical)",
            &mut root,
            200.0,
            800.0,
        );
    }

    // wide_wrapping
    {
        let mut root = wrapping_tree(10_000);
        measure(
            "wide_wrapping (10k nodes, wrapping)",
            &mut root,
            100.0,
            800.0,
        );
    }

    // expand_with_max_constraint
    {
        let mut root = expand_max_constraint(3_000);
        measure(
            "expand_with_max_constraint (3k nodes, pct+max)",
            &mut root,
            100.0,
            800.0,
        );
    }

    println!();
    println!("All benchmarks complete.");
}
