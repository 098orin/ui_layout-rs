use ui_layout::*;

#[test]
fn display_default_node() {
    let node = LayoutNode::new(Style::default());
    assert_eq!(format!("{}", node), "LayoutNode\n");

    let mut node2 = LayoutNode::new(Style::default());
    node2.layout_box = LayoutBox::BlockBox(BoxModel {
        sticky_edges: None,
        border_box: Rect {
            x: 10.0,
            y: 20.0,
            width: 100.0,
            height: 50.0,
        },
        padding_box: Rect {
            x: 12.0,
            y: 22.0,
            width: 96.0,
            height: 46.0,
        },
        content_box: Rect {
            x: 14.0,
            y: 24.0,
            width: 92.0,
            height: 42.0,
        },
        children_box: Rect {
            x: 14.0,
            y: 24.0,
            width: 92.0,
            height: 42.0,
        },
    });
    assert_eq!(format!("{}", node2), "LayoutNode\n");
    assert_eq!(format!("{:#}", node2), "LayoutNode block(100x50 @10,20)\n");
}

#[test]
fn display_node_with_style_properties() {
    let mut node = LayoutNode::new(Style::default());
    node.style_mut().display = Display::parse("flex").unwrap();
    assert_eq!(format!("{}", node), "LayoutNode [display: flex]\n");

    let mut node2 = LayoutNode::new(Style::default());
    node2.style_mut().size.width = LengthOrAuto::Length(Length::Px(100.0));
    node2.style_mut().size.height = LengthOrAuto::Length(Length::Px(200.0));
    assert_eq!(
        format!("{}", node2),
        "LayoutNode [width: 100px, height: 200px]\n"
    );
}

#[test]
fn display_tree_structure() {
    let child_a = LayoutNode::new(Style::default());
    let child_b = LayoutNode::new(Style {
        size: SizeStyle {
            height: LengthOrAuto::Length(Length::Px(100.0)),
            ..SizeStyle::default()
        },
        ..Style::default()
    });
    let root = LayoutNode::with_children(Style::default(), vec![child_a, child_b]);

    assert_eq!(
        format!("{}", root),
        "LayoutNode\n├── LayoutNode\n└── LayoutNode [height: 100px]\n"
    );
}

#[test]
fn display_style_formatting() {
    let default_style = Style::default();
    assert_eq!(format!("{}", default_style), "(default)");

    let styled = Style {
        display: Display::parse("flex").unwrap(),
        flex_direction: FlexDirection::Column,
        ..Style::default()
    };
    assert_eq!(
        format!("{}", styled),
        "display: flex, flex-direction: column"
    );
}

#[test]
fn display_margin_shorthand() {
    let uniform = Style {
        spacing: Spacing {
            margin_top: LengthOrAuto::Length(Length::Px(10.0)),
            margin_bottom: LengthOrAuto::Length(Length::Px(10.0)),
            margin_left: LengthOrAuto::Length(Length::Px(10.0)),
            margin_right: LengthOrAuto::Length(Length::Px(10.0)),
            ..Spacing::default()
        },
        ..Style::default()
    };
    assert_eq!(format!("{}", uniform), "margin: 10px");

    let partial = Style {
        spacing: Spacing {
            margin_top: LengthOrAuto::Length(Length::Px(10.0)),
            ..Spacing::default()
        },
        ..Style::default()
    };
    assert_eq!(format!("{}", partial), "margin-top: 10px");
}

#[test]
fn display_length_and_enum_variants() {
    assert_eq!(format!("{}", Length::Px(42.0)), "42px");
    assert_eq!(format!("{}", Length::Percent(50.0)), "50%");
    assert_eq!(format!("{}", Length::Vw(25.0)), "25vw");
    assert_eq!(format!("{}", Length::Vh(75.0)), "75vh");

    assert_eq!(format!("{}", OuterDisplay::Block), "block");
    assert_eq!(format!("{}", InnerDisplay::Flex), "flex");
    assert_eq!(format!("{}", InnerDisplay::Grid), "grid");
    assert_eq!(format!("{}", FlexDirection::Column), "column");
    assert_eq!(format!("{}", JustifyContent::Center), "center");
    assert_eq!(format!("{}", AlignItems::Stretch), "stretch");
    assert_eq!(format!("{}", BoxSizing::BorderBox), "border-box");
    assert_eq!(format!("{}", LengthOrAuto::Auto), "auto");
}

#[test]
fn display_node_with_position_properties() {
    let mut node = LayoutNode::new(Style::default());
    node.style_mut().position.kind = Position::Fixed;
    node.style_mut().position.top = LengthOrAuto::Length(Length::Px(10.0));
    node.style_mut().position.right = LengthOrAuto::Length(Length::Px(20.0));
    assert_eq!(
        format!("{}", node),
        "LayoutNode [position: fixed, top: 10px, right: 20px]\n"
    );
}

#[test]
fn display_style_position() {
    let style = Style {
        position: PositionStyle {
            kind: Position::Absolute,
            bottom: LengthOrAuto::Length(Length::Percent(5.0)),
            ..Default::default()
        },
        ..Style::default()
    };
    assert_eq!(format!("{}", style), "position: absolute, bottom: 5%");

    assert_eq!(format!("{}", Position::Static), "static");
    assert_eq!(format!("{}", Position::Relative), "relative");
    assert_eq!(format!("{}", Position::Absolute), "absolute");
    assert_eq!(format!("{}", Position::Fixed), "fixed");
}

#[test]
fn display_placement() {
    let p = Placement {
        offset: (42.5, 10.0),
        line_index: 2,
    };
    assert_eq!(format!("{}", p), "(42.5, 10) @line 2");

    let default_p = Placement::default();
    assert_eq!(format!("{}", default_p), "(0, 0) @line 0");
}

#[test]
fn display_alternate_with_style_and_box() {
    let mut node = LayoutNode::new(Style::default());
    node.style_mut().display = Display::parse("flex").unwrap();
    node.style_mut().flex_direction = FlexDirection::Row;
    node.layout_box = LayoutBox::BlockBox(BoxModel {
        sticky_edges: None,
        border_box: Rect {
            x: 0.0,
            y: 0.0,
            width: 800.0,
            height: 600.0,
        },
        padding_box: Rect {
            x: 0.0,
            y: 0.0,
            width: 800.0,
            height: 600.0,
        },
        content_box: Rect {
            x: 0.0,
            y: 0.0,
            width: 800.0,
            height: 600.0,
        },
        children_box: Rect {
            x: 0.0,
            y: 0.0,
            width: 800.0,
            height: 600.0,
        },
    });
    let s = format!("{:#}", node);
    assert_eq!(s, "LayoutNode [display: flex] block(800x600 @0,0)\n");
}

#[test]
fn display_alternate_inline_box() {
    let mut node = LayoutNode::new(Style::default());
    node.layout_box = LayoutBox::InlineBox(InlineBox {
        box_model: BoxModel {
            sticky_edges: None,
            border_box: Rect {
                x: 5.0,
                y: 10.0,
                width: 200.0,
                height: 30.0,
            },
            padding_box: Rect {
                x: 5.0,
                y: 10.0,
                width: 200.0,
                height: 30.0,
            },
            content_box: Rect {
                x: 5.0,
                y: 10.0,
                width: 200.0,
                height: 30.0,
            },
            children_box: Rect {
                x: 5.0,
                y: 10.0,
                width: 200.0,
                height: 30.0,
            },
        },
        line_spans: vec![
            LineSpan {
                x_range: 5.0..105.0,
                line_pos: (5.0, 10.0),
                line_index: 0,
            },
            LineSpan {
                x_range: 105.0..205.0,
                line_pos: (5.0, 40.0),
                line_index: 1,
            },
        ],
    });
    let s = format!("{:#}", node);
    assert_eq!(s, "LayoutNode inline(100x60 @5,10 [(5,10), (5,40)])\n");
}

// --- LengthOrAuto ---

#[test]
fn length_or_auto_length_extracts_length() {
    let l = LengthOrAuto::Length(Length::Px(42.0));
    assert_eq!(l.clone().length(), Some(Length::Px(42.0)));

    let auto = LengthOrAuto::Auto;
    assert_eq!(auto.length(), None);
}

#[test]
fn length_or_auto_resolve_with() {
    let l = LengthOrAuto::Length(Length::Px(100.0));
    assert_eq!(l.resolve_with(None, 800.0, 600.0), Some(100.0));

    let auto = LengthOrAuto::Auto;
    assert_eq!(auto.resolve_with(None, 800.0, 600.0), None);
}

// --- Display parsing utilities ---

#[test]
fn display_from_css_name_all_variants() {
    assert_eq!(
        Display::from_css_name("block").unwrap(),
        Display::OutsideInner {
            outer: OuterDisplay::Block,
            inner: InnerDisplay::Flow,
        }
    );
    assert_eq!(
        Display::from_css_name("inline").unwrap(),
        Display::OutsideInner {
            outer: OuterDisplay::Inline,
            inner: InnerDisplay::Flow,
        }
    );
    assert_eq!(
        Display::from_css_name("flex").unwrap(),
        Display::OutsideInner {
            outer: OuterDisplay::Block,
            inner: InnerDisplay::Flex,
        }
    );
    assert_eq!(
        Display::from_css_name("inline-flex").unwrap(),
        Display::OutsideInner {
            outer: OuterDisplay::Inline,
            inner: InnerDisplay::Flex,
        }
    );
    assert_eq!(
        Display::from_css_name("grid").unwrap(),
        Display::OutsideInner {
            outer: OuterDisplay::Block,
            inner: InnerDisplay::Grid,
        }
    );
    assert_eq!(
        Display::from_css_name("inline-grid").unwrap(),
        Display::OutsideInner {
            outer: OuterDisplay::Inline,
            inner: InnerDisplay::Grid,
        }
    );
    assert_eq!(Display::from_css_name("none").unwrap(), Display::None);
    assert!(Display::from_css_name("unknown").is_none());
}

#[test]
fn display_from_css_multi_token() {
    let (outer, inner) = Display::from_css("block flow");
    assert_eq!(outer, Some(OuterDisplay::Block));
    assert_eq!(inner, Some(InnerDisplay::Flow));

    let (outer, inner) = Display::from_css("inline flex");
    assert_eq!(outer, Some(OuterDisplay::Inline));
    assert_eq!(inner, Some(InnerDisplay::Flex));

    let (outer, inner) = Display::from_css("flex");
    assert_eq!(outer, None);
    assert_eq!(inner, Some(InnerDisplay::Flex));

    let (outer, inner) = Display::from_css("");
    assert_eq!(outer, None);
    assert_eq!(inner, None);

    let (outer, inner) = Display::from_css("garbage");
    assert_eq!(outer, None);
    assert_eq!(inner, None);
}

#[test]
fn display_from_str() {
    use std::str::FromStr;
    let d = Display::from_str("flex").unwrap();
    assert_eq!(d.outer(), Some(OuterDisplay::Block));
    assert_eq!(d.inner(), Some(InnerDisplay::Flex));

    assert!(Display::from_str("invalid").is_err());
}

// --- Length arithmetic ---

#[test]
fn length_add_sub() {
    let a = Length::Px(10.0);
    let b = Length::Px(20.0);
    assert_eq!((a + b).resolve_with(None, 800.0, 600.0), Some(30.0));

    let c = Length::Px(50.0);
    let d = Length::Px(15.0);
    assert_eq!((c - d).resolve_with(None, 800.0, 600.0), Some(35.0));
}

#[test]
fn length_resolve_with_all_variants() {
    let vw = Length::Vw(50.0);
    assert_eq!(vw.resolve_with(None, 800.0, 600.0), Some(400.0));

    let vh = Length::Vh(25.0);
    assert_eq!(vh.resolve_with(None, 800.0, 600.0), Some(150.0));

    let pct = Length::Percent(30.0);
    assert_eq!(pct.resolve_with(Some(200.0), 800.0, 600.0), Some(60.0));
    assert_eq!(pct.resolve_with(None, 800.0, 600.0), None);

    let min = Length::Min(Box::new(Length::Px(10.0)), Box::new(Length::Px(30.0)));
    assert_eq!(min.resolve_with(None, 800.0, 600.0), Some(10.0));

    let max = Length::Max(Box::new(Length::Px(10.0)), Box::new(Length::Px(30.0)));
    assert_eq!(max.resolve_with(None, 800.0, 600.0), Some(30.0));

    let clamp = Length::Clamp {
        min: Box::new(Length::Px(5.0)),
        val: Box::new(Length::Px(50.0)),
        max: Box::new(Length::Px(20.0)),
    };
    assert_eq!(clamp.resolve_with(None, 800.0, 600.0), Some(20.0));

    let div = Length::Div(Box::new(Length::Px(100.0)), 0.0);
    assert_eq!(div.resolve_with(None, 800.0, 600.0), None);

    let mul = Length::Mul(Box::new(Length::Px(10.0)), 3.0);
    assert_eq!(mul.resolve_with(None, 800.0, 600.0), Some(30.0));
}

#[test]
fn length_round_strategies() {
    // `round(15px, 10px)` sits exactly between 10px and 20px: `nearest` must
    // pick the upper multiple while `down` picks the lower one.
    let r = |strategy, value: f32, step: f32| Length::Round {
        strategy,
        value: Box::new(Length::Px(value)),
        step: Box::new(Length::Px(step)),
    };

    // Cases mirrored from wpt css/css-values/round-function.html.
    let cases: &[(RoundingStrategy, f32, f32, f32)] = &[
        (RoundingStrategy::Nearest, 23.0, 10.0, 20.0),
        (RoundingStrategy::Nearest, 18.0, 10.0, 20.0),
        (RoundingStrategy::Nearest, 15.0, 10.0, 20.0),
        (RoundingStrategy::Nearest, 13.0, 10.0, 10.0),
        (RoundingStrategy::Nearest, -13.0, 10.0, -10.0),
        (RoundingStrategy::Nearest, -18.0, 10.0, -20.0),
        (RoundingStrategy::Down, 23.0, 10.0, 20.0),
        (RoundingStrategy::Down, 18.0, 10.0, 10.0),
        (RoundingStrategy::Down, 15.0, 10.0, 10.0),
        (RoundingStrategy::Down, -13.0, 10.0, -20.0),
        (RoundingStrategy::Down, -18.0, 10.0, -20.0),
        (RoundingStrategy::Up, 23.0, 10.0, 30.0),
        (RoundingStrategy::Up, 18.0, 10.0, 20.0),
        (RoundingStrategy::Up, 15.0, 10.0, 20.0),
        (RoundingStrategy::Up, 13.0, 10.0, 20.0),
        (RoundingStrategy::Up, -13.0, 10.0, -10.0),
        (RoundingStrategy::Up, -18.0, 10.0, -10.0),
        (RoundingStrategy::ToZero, 23.0, 10.0, 20.0),
        (RoundingStrategy::ToZero, 18.0, 10.0, 10.0),
        (RoundingStrategy::ToZero, 15.0, 10.0, 10.0),
        (RoundingStrategy::ToZero, 13.0, 10.0, 10.0),
        (RoundingStrategy::ToZero, -13.0, 10.0, -10.0),
        (RoundingStrategy::ToZero, -18.0, 10.0, -10.0),
    ];

    for (strategy, value, step, expected) in cases {
        assert_eq!(
            r(*strategy, *value, *step).resolve_with(None, 800.0, 600.0),
            Some(*expected),
            "round({:?}, {:?}px, {:?}px)",
            strategy,
            value,
            step
        );
    }
}

#[test]
fn length_round_default_strategy_is_nearest() {
    assert_eq!(RoundingStrategy::default(), RoundingStrategy::Nearest);
}

#[test]
fn length_round_negative_step() {
    // With a negative step, `nearest` ties still resolve to the numerically
    // larger multiple: 15px is between 10px and 20px, so it rounds to 20px.
    // Rounding the quotient instead would yield 10px here.
    let r = |value: f32| Length::Round {
        strategy: RoundingStrategy::Nearest,
        value: Box::new(Length::Px(value)),
        step: Box::new(Length::Px(-10.0)),
    };

    assert_eq!(r(23.0).resolve_with(None, 800.0, 600.0), Some(20.0));
    assert_eq!(r(18.0).resolve_with(None, 800.0, 600.0), Some(20.0));
    assert_eq!(r(15.0).resolve_with(None, 800.0, 600.0), Some(20.0));
    assert_eq!(r(13.0).resolve_with(None, 800.0, 600.0), Some(10.0));
    assert_eq!(r(-13.0).resolve_with(None, 800.0, 600.0), Some(-10.0));
    assert_eq!(r(-18.0).resolve_with(None, 800.0, 600.0), Some(-20.0));
}

#[test]
fn length_round_exact_multiple() {
    // A value that is already a multiple of the step resolves to itself under
    // every strategy, including `up` and `to-zero`.
    for strategy in [
        RoundingStrategy::Nearest,
        RoundingStrategy::Up,
        RoundingStrategy::Down,
        RoundingStrategy::ToZero,
    ] {
        let r = |value: f32| Length::Round {
            strategy,
            value: Box::new(Length::Px(value)),
            step: Box::new(Length::Px(5.0)),
        };

        assert_eq!(r(10.0).resolve_with(None, 800.0, 600.0), Some(10.0));
        assert_eq!(r(-10.0).resolve_with(None, 800.0, 600.0), Some(-10.0));
        assert_eq!(r(0.0).resolve_with(None, 800.0, 600.0), Some(0.0));
    }
}

#[test]
fn length_round_invalid_step() {
    let zero_step = Length::Round {
        strategy: RoundingStrategy::Nearest,
        value: Box::new(Length::Px(10.4)),
        step: Box::new(Length::Px(0.0)),
    };
    assert_eq!(zero_step.resolve_with(None, 800.0, 600.0), None);
}

#[test]
fn length_round_unresolvable_operand() {
    // An unresolvable sub-expression propagates `None`, as with every other
    // variant.
    let no_base = Length::Round {
        strategy: RoundingStrategy::Nearest,
        value: Box::new(Length::Percent(50.0)),
        step: Box::new(Length::Px(1.0)),
    };
    assert_eq!(no_base.resolve_with(None, 800.0, 600.0), None);
    assert_eq!(no_base.resolve_with(Some(200.0), 800.0, 600.0), Some(100.0));

    let no_step = Length::Round {
        strategy: RoundingStrategy::Nearest,
        value: Box::new(Length::Px(10.0)),
        step: Box::new(Length::Percent(50.0)),
    };
    assert_eq!(no_step.resolve_with(None, 800.0, 600.0), None);
}

#[test]
fn length_round_nested_in_calc() {
    // `round()` is a `<calc-sum>`, so it composes with the arithmetic variants.
    let value = Length::Add(
        Box::new(Length::Round {
            strategy: RoundingStrategy::Nearest,
            value: Box::new(Length::Px(10.6)),
            step: Box::new(Length::Px(1.0)),
        }),
        Box::new(Length::Px(5.0)),
    );
    assert_eq!(value.resolve_with(None, 800.0, 600.0), Some(16.0));
}

#[test]
fn length_round_display() {
    let r = Length::Round {
        strategy: RoundingStrategy::ToZero,
        value: Box::new(Length::Px(10.4)),
        step: Box::new(Length::Px(1.0)),
    };
    assert_eq!(format!("{}", r), "round(to-zero, 10.4px, 1px)");

    let r = Length::Round {
        strategy: RoundingStrategy::Up,
        value: Box::new(Length::Percent(33.0)),
        step: Box::new(Length::Percent(1.0)),
    };
    assert_eq!(format!("{}", r), "round(up, 33%, 1%)");

    assert_eq!(format!("{}", RoundingStrategy::Nearest), "nearest");
    assert_eq!(format!("{}", RoundingStrategy::Down), "down");
    assert_eq!(format!("{}", RoundingStrategy::ToZero), "to-zero");
}

// --- LayoutChild accessors ---

#[test]
fn layout_child_node_mut_modifies_child() {
    let mut child = LayoutChild::from(LayoutNode::new(Style::default()));
    assert!(child.node().is_some());
    assert!(child.fragment().is_none());

    if let Some(n) = child.node_mut() {
        n.style_mut().size.width = LengthOrAuto::Length(Length::Px(100.0));
    }
    assert_eq!(
        child.node().unwrap().style().size.width,
        LengthOrAuto::Length(Length::Px(100.0))
    );
}

#[test]
fn layout_child_fragment_mut_modifies_fragment() {
    let mut child = LayoutChild::from(ItemFragment::Fragment(Fragment {
        width: 10.0,
        height: 5.0,
    }));
    assert!(child.fragment().is_some());
    assert!(child.node().is_none());

    if let Some(f) = child.fragment_mut() {
        f.placement.offset = (42.0, 10.0);
    }
    assert_eq!(child.fragment().unwrap().placement.offset, (42.0, 10.0));
}

// --- FlexDirection defaults ---

#[test]
fn flex_direction_default_is_row() {
    assert_eq!(FlexDirection::default(), FlexDirection::Row);
}

// --- ContentBox variant display ---

#[test]
fn display_content_box_variant() {
    assert_eq!(format!("{}", BoxSizing::ContentBox), "content-box");
    assert_eq!(format!("{}", BoxSizing::BorderBox), "border-box");
}

#[test]
fn display_layout_box_variants() {
    let none = LayoutBox::None;
    assert_eq!(format!("{}", none), "none");
    assert_eq!(format!("{:#}", none), "none");

    let b = LayoutBox::BlockBox(BoxModel {
        sticky_edges: None,
        border_box: Rect {
            x: 10.0,
            y: 20.0,
            width: 100.0,
            height: 50.0,
        },
        padding_box: Rect {
            x: 12.0,
            y: 22.0,
            width: 96.0,
            height: 46.0,
        },
        content_box: Rect {
            x: 14.0,
            y: 24.0,
            width: 92.0,
            height: 42.0,
        },
        children_box: Rect {
            x: 14.0,
            y: 24.0,
            width: 92.0,
            height: 42.0,
        },
    });
    assert_eq!(format!("{}", b), "block(100x50 @10,20)");
    assert_eq!(format!("{:#}", b), "block(100x50 @10,20)");
}

#[test]
fn display_inline_box_full_variant() {
    let inline = LayoutBox::InlineBox(InlineBox {
        box_model: BoxModel {
            sticky_edges: None,
            border_box: Rect {
                x: 5.0,
                y: 10.0,
                width: 200.0,
                height: 30.0,
            },
            padding_box: Rect {
                x: 5.0,
                y: 10.0,
                width: 200.0,
                height: 30.0,
            },
            content_box: Rect {
                x: 5.0,
                y: 10.0,
                width: 200.0,
                height: 30.0,
            },
            children_box: Rect {
                x: 5.0,
                y: 10.0,
                width: 200.0,
                height: 30.0,
            },
        },
        line_spans: vec![LineSpan {
            x_range: 5.0..105.0,
            line_pos: (5.0, 10.0),
            line_index: 0,
        }],
    });
    assert_eq!(format!("{}", inline), "inline(100x30 @5,10 [(5,10)])");
}

// --- Owned LayoutBox into_iter ---

#[test]
fn owned_layout_box_into_iter_block() {
    let block = LayoutBox::BlockBox(BoxModel {
        sticky_edges: None,
        border_box: rect(0.0, 0.0, 100.0, 50.0),
        padding_box: rect(0.0, 0.0, 100.0, 50.0),
        content_box: rect(0.0, 0.0, 100.0, 50.0),
        children_box: rect(0.0, 0.0, 100.0, 50.0),
    });
    let boxes: Vec<BoxModel> = block.into_iter().collect();
    assert_eq!(boxes.len(), 1);
    assert_eq!(boxes[0].content_box.width, 100.0);
}

#[test]
fn owned_layout_box_into_iter_none() {
    let none = LayoutBox::None;
    let boxes: Vec<BoxModel> = none.into_iter().collect();
    assert!(boxes.is_empty());
}

#[test]
fn owned_layout_box_into_iter_empty_inline() {
    let inline = LayoutBox::InlineBox(InlineBox {
        box_model: BoxModel {
            sticky_edges: None,
            border_box: rect(0.0, 0.0, 50.0, 20.0),
            padding_box: rect(0.0, 0.0, 50.0, 20.0),
            content_box: rect(0.0, 0.0, 50.0, 20.0),
            children_box: rect(0.0, 0.0, 50.0, 20.0),
        },
        line_spans: vec![],
    });
    let boxes: Vec<BoxModel> = inline.into_iter().collect();
    assert_eq!(boxes.len(), 1);
}

// --- EdgeOption and sticky edge formatting ---

#[test]
fn display_edge_option_none_when_empty() {
    assert_eq!(format!("{}", EdgeOption::default()), "none");
}

#[test]
fn display_edge_option_single_edge() {
    let edges = EdgeOption {
        top: Some(5.0),
        ..Default::default()
    };
    assert_eq!(format!("{}", edges), "top: 5");
}

#[test]
fn display_edge_option_all_edges_in_css_order() {
    let edges = EdgeOption {
        left: Some(1.0),
        top: Some(2.0),
        right: Some(3.0),
        bottom: Some(4.0),
    };
    assert_eq!(format!("{}", edges), "left: 1, top: 2, right: 3, bottom: 4");
}

#[test]
fn display_block_box_with_sticky_edges() {
    let b = LayoutBox::BlockBox(BoxModel {
        sticky_edges: Some(EdgeOption {
            left: Some(0.0),
            top: Some(8.0),
            right: Some(0.0),
            bottom: Some(0.0),
        }),
        border_box: rect(10.0, 20.0, 100.0, 50.0),
        padding_box: rect(10.0, 20.0, 100.0, 50.0),
        content_box: rect(10.0, 20.0, 100.0, 50.0),
        children_box: rect(10.0, 20.0, 100.0, 50.0),
    });

    assert_eq!(
        format!("{}", b),
        "block(100x50 @10,20 sticky(left: 0, top: 8, right: 0, bottom: 0))"
    );
}

#[test]
fn display_inline_box_with_sticky_edges() {
    let inline = LayoutBox::InlineBox(InlineBox {
        box_model: BoxModel {
            sticky_edges: Some(EdgeOption {
                top: Some(4.0),
                ..Default::default()
            }),
            border_box: rect(5.0, 10.0, 200.0, 30.0),
            padding_box: rect(5.0, 10.0, 200.0, 30.0),
            content_box: rect(5.0, 10.0, 200.0, 30.0),
            children_box: rect(5.0, 10.0, 200.0, 30.0),
        },
        line_spans: vec![LineSpan {
            x_range: 5.0..105.0,
            line_pos: (5.0, 10.0),
            line_index: 0,
        }],
    });

    assert_eq!(
        format!("{}", inline),
        "inline(100x30 @5,10 [(5,10)] sticky(top: 4))"
    );
}

#[test]
fn display_node_alternate_includes_sticky_edges() {
    let mut node = LayoutNode::new(Style::default());
    node.layout_box = LayoutBox::BlockBox(BoxModel {
        sticky_edges: Some(EdgeOption {
            left: Some(2.0),
            ..Default::default()
        }),
        border_box: rect(0.0, 0.0, 80.0, 40.0),
        padding_box: rect(0.0, 0.0, 80.0, 40.0),
        content_box: rect(0.0, 0.0, 80.0, 40.0),
        children_box: rect(0.0, 0.0, 80.0, 40.0),
    });

    assert_eq!(
        format!("{:#}", node),
        "LayoutNode block(80x40 @0,0 sticky(left: 2))\n"
    );
}

fn rect(x: f32, y: f32, width: f32, height: f32) -> Rect {
    Rect {
        x,
        y,
        width,
        height,
    }
}
