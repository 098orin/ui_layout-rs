use super::*;

pub(crate) fn resolve_min_max(
    size_style: &crate::SizeStyle,
    containing_size: Option<f32>,
    vw: f32,
    vh: f32,
    is_width: bool,
) -> (Option<f32>, Option<f32>) {
    if is_width {
        (
            size_style.min_width.resolve_with(containing_size, vw, vh),
            size_style.max_width.resolve_with(containing_size, vw, vh),
        )
    } else {
        (
            size_style.min_height.resolve_with(containing_size, vw, vh),
            size_style.max_height.resolve_with(containing_size, vw, vh),
        )
    }
}

pub(crate) fn resolve_content_size_with_box_sizing(
    box_sizing: &BoxSizing,
    size: f32,
    padding_edge: (f32, f32),
    border_edge: (f32, f32),
) -> f32 {
    match box_sizing {
        BoxSizing::ContentBox => size,
        BoxSizing::BorderBox => {
            size - padding_edge.0 - padding_edge.1 - border_edge.0 - border_edge.1
        }
    }
    .max(0.0)
}

pub(crate) fn layout_box_content_box(layout_box: &LayoutBox) -> Rect {
    match layout_box {
        LayoutBox::BlockBox(b) => b.content_box,
        LayoutBox::InlineBox(l) => l.box_model.content_box,
        LayoutBox::None => Rect::default(),
    }
}

pub(crate) fn resolve_justify_content(
    justify: JustifyContent,
    remaining_space: f32,
    items: usize,
) -> (f32, f32) {
    match justify {
        JustifyContent::Start => (0.0, 0.0),
        JustifyContent::Center => (remaining_space / 2.0, 0.0),
        JustifyContent::End => (remaining_space, 0.0),
        JustifyContent::SpaceBetween => {
            if items > 1 {
                (0.0, remaining_space / (items - 1) as f32)
            } else {
                (0.0, 0.0)
            }
        }
        JustifyContent::SpaceAround => {
            if items > 0 {
                let gap = remaining_space / items as f32;
                (gap / 2.0, gap)
            } else {
                (0.0, 0.0)
            }
        }
        JustifyContent::SpaceEvenly => {
            if items > 0 {
                let gap = remaining_space / (items + 1) as f32;
                (gap, gap)
            } else {
                (0.0, 0.0)
            }
        }
    }
}

pub(crate) fn resolve_align_content(
    align: AlignContent,
    remaining_space: f32,
    lines: usize,
) -> (f32, f32, f32) {
    match align {
        AlignContent::Start => (0.0, 0.0, 0.0),
        AlignContent::Center => (remaining_space / 2.0, 0.0, 0.0),
        AlignContent::End => (remaining_space, 0.0, 0.0),
        AlignContent::SpaceBetween if lines > 1 && remaining_space > 0.0 => {
            (0.0, remaining_space / (lines - 1) as f32, 0.0)
        }
        AlignContent::SpaceAround if lines > 0 && remaining_space > 0.0 => {
            let between = remaining_space / lines as f32;
            (between / 2.0, between, 0.0)
        }
        AlignContent::SpaceEvenly if lines > 0 && remaining_space > 0.0 => {
            let between = remaining_space / (lines + 1) as f32;
            (between, between, 0.0)
        }
        AlignContent::Stretch if lines > 0 && remaining_space > 0.0 => {
            (0.0, 0.0, remaining_space / lines as f32)
        }
        AlignContent::SpaceBetween
        | AlignContent::SpaceAround
        | AlignContent::SpaceEvenly
        | AlignContent::Stretch => (0.0, 0.0, 0.0),
    }
}

pub(crate) fn resolve_align_position(align: AlignItems, child_size: f32, available: f32) -> f32 {
    match align {
        AlignItems::Start => 0.0,
        AlignItems::Center => ((available - child_size) / 2.0).max(0.0),
        AlignItems::End => (available - child_size).max(0.0),
        AlignItems::Stretch => 0.0,
    }
}

pub(crate) fn resolve_justify_position(
    justify: JustifyItems,
    child_size: f32,
    available: f32,
) -> f32 {
    match justify {
        JustifyItems::Start => 0.0,
        JustifyItems::Center => ((available - child_size) / 2.0).max(0.0),
        JustifyItems::End => (available - child_size).max(0.0),
        JustifyItems::Stretch => 0.0,
    }
}

pub(crate) fn resolve_flow_margin_auto(
    ml_opt: Option<f32>,
    mr_opt: Option<f32>,
    content_width_opt: Option<f32>,
    child_node: &LayoutNode,
    child_is_block: bool,
) -> (f32, f32) {
    if child_is_block {
        let child_width = child_node.layout_box.width_box();
        match (ml_opt, mr_opt, content_width_opt) {
            (None, None, Some(cw)) => {
                let auto = ((cw - child_width) / 2.0).max(0.0);
                (auto, auto)
            }
            (None, Some(mr), Some(cw)) => {
                let auto = (cw - child_width - mr).max(0.0);
                (auto, mr)
            }
            (Some(ml), None, Some(cw)) => {
                let auto = (cw - child_width - ml).max(0.0);
                (ml, auto)
            }
            _ => (ml_opt.unwrap_or(0.0), mr_opt.unwrap_or(0.0)),
        }
    } else {
        (ml_opt.unwrap_or(0.0), mr_opt.unwrap_or(0.0))
    }
}

pub(crate) fn create_box_model(
    content_width: f32,
    content_height: f32,
    children_width: f32,
    children_height: f32,
    padding_edge: Edge,
    border_edge: Edge,
) -> BoxModel {
    let Edge {
        left: pl,
        top: pt,
        right: pr,
        bottom: pb,
    } = padding_edge;
    let Edge {
        left: bl,
        top: bt,
        right: br,
        bottom: bb,
    } = border_edge;

    let content_width = content_width.max(0.0);
    let content_height = content_height.max(0.0);

    let border_box = Rect {
        x: 0.0,
        y: 0.0,
        width: content_width + pl + pr + bl + br,
        height: content_height + pt + pb + bt + bb,
    };

    let padding_box = Rect {
        x: bl,
        y: bt,
        width: content_width + pl + pr,
        height: content_height + pt + pb,
    };

    let content_box = Rect {
        x: bl + pl,
        y: bt + pt,
        width: content_width,
        height: content_height,
    };

    let children_box = Rect {
        width: children_width,
        height: children_height,
        ..content_box
    };

    BoxModel {
        sticky_edges: None,
        content_box,
        padding_box,
        border_box,
        children_box,
    }
}
