use crate::engine::types::LayoutItem;
use crate::{BoxSizing, Display, LayoutBox, LayoutChild, LayoutNode, Length, LengthOrAuto, Style};
use std::cell::RefCell;

pub(crate) fn take_scratch<T>(cell: &RefCell<Vec<T>>) -> Vec<T> {
    let mut b = cell.borrow_mut();
    let mut v = std::mem::take(&mut *b);
    v.clear();
    v
}

#[inline]
pub(crate) fn restore_scratch<T>(cell: &RefCell<Vec<T>>, mut v: Vec<T>) {
    v.clear();
    let mut b = cell.borrow_mut();
    if v.capacity() > b.capacity() {
        *b = v;
    }
}

pub(crate) fn restore_flattened_children(node: &mut LayoutNode) {
    use crate::RestoreEntry;

    let map = std::mem::take(&mut node.flatten_restore);

    if !map.is_empty() {
        let flat = std::mem::take(&mut node.children);
        let mut flat_iter = flat.into_iter();
        let mut new_children = Vec::with_capacity(map.len());

        for entry in map {
            match entry {
                RestoreEntry::Direct => {
                    new_children.push(flat_iter.next().expect("missing direct layout child"));
                }
                RestoreEntry::Contents {
                    mut shell,
                    child_count,
                } => {
                    for _ in 0..child_count {
                        shell
                            .children
                            .push(flat_iter.next().expect("missing contents grandchild"));
                    }
                    new_children.push(LayoutChild::Node(shell));
                }
                RestoreEntry::CustomContents { shell } => {
                    new_children.push(LayoutChild::Custom(shell));
                }
            }
        }

        node.children = new_children;
    }

    // This node may have no flattened children of its own while deeper nodes
    // do, so the walk continues even when the restore list was empty.
    for child in &mut node.children {
        if let LayoutChild::Node(child) = child {
            restore_flattened_children(child);
        }
    }
}

#[inline]
pub(crate) fn clamp(value: f32, min: Option<f32>, max: Option<f32>) -> f32 {
    let v = min.map_or(value, |m| value.max(m));
    max.map_or(v, |m| v.min(m))
}

/// Clamps a flex item's content size, accounting for box-sizing.
pub(crate) fn clamp_flex_main_size(
    main_size: f32,
    delta: f32,
    min: Option<f32>,
    max: Option<f32>,
    padding_border_main: f32,
    box_sizing: Option<BoxSizing>,
) -> f32 {
    let proposed_content = main_size + delta;
    match box_sizing {
        Some(BoxSizing::ContentBox) => clamp(proposed_content, min, max),
        Some(BoxSizing::BorderBox) => {
            let proposed_border = proposed_content + padding_border_main;
            let clamped_border = clamp(proposed_border, min, max);
            (clamped_border - padding_border_main).max(0.0)
        }
        None => clamp(proposed_content, min, max),
    }
}

pub(crate) fn item_participates_in_normal_flow(
    children: &[LayoutChild],
    item: &LayoutItem,
) -> bool {
    match item {
        LayoutItem::Node(index) => {
            let child = children[*index].node().unwrap();
            // `display: none` elements generate no box and must not take part
            // in flex/grid distribution (they would otherwise consume grow
            // space and gap slots as if they were visible).
            child.style.display != Display::None && !child.style.position.kind.is_out_of_flow()
        }
        LayoutItem::Fragments(..) => true,
        LayoutItem::Custom(index) => children[*index].custom_child().is_none_or(|object| {
            object.style().display != Display::None
                && !object.style().position.kind.is_out_of_flow()
        }),
    }
}

pub fn resolve_custom_box_size(
    style: &Style,
    intrinsic_width: f32,
    intrinsic_height: f32,
    aspect_ratio: Option<f32>,
    containing_block_width: Option<f32>,
    containing_block_height: Option<f32>,
    viewport_width: f32,
    viewport_height: f32,
) -> (f32, f32) {
    // Resolve CSS width/height
    let resolved_width =
        style
            .size
            .width
            .resolve_with(containing_block_width, viewport_width, viewport_height);
    let resolved_height =
        style
            .size
            .height
            .resolve_with(containing_block_height, viewport_width, viewport_height);
    // Whether each axis was given an explicit CSS size (before any
    // aspect-ratio derivation). An axis left `auto` is flexible and must
    // absorb min/max clamping so the aspect ratio survives.
    let width_specified = resolved_width.is_some();
    let height_specified = resolved_height.is_some();

    // Convert to content-box based on box-sizing
    let pb_h = style
        .spacing
        .padding_left
        .resolve_with(containing_block_width, viewport_width, viewport_height)
        .unwrap_or(0.0)
        + style
            .spacing
            .padding_right
            .resolve_with(containing_block_width, viewport_width, viewport_height)
            .unwrap_or(0.0)
        + style
            .spacing
            .border_left
            .resolve_with(containing_block_width, viewport_width, viewport_height)
            .unwrap_or(0.0)
        + style
            .spacing
            .border_right
            .resolve_with(containing_block_width, viewport_width, viewport_height)
            .unwrap_or(0.0);

    let pb_v = style
        .spacing
        .padding_top
        .resolve_with(containing_block_height, viewport_width, viewport_height)
        .unwrap_or(0.0)
        + style
            .spacing
            .padding_bottom
            .resolve_with(containing_block_height, viewport_width, viewport_height)
            .unwrap_or(0.0)
        + style
            .spacing
            .border_top
            .resolve_with(containing_block_height, viewport_width, viewport_height)
            .unwrap_or(0.0)
        + style
            .spacing
            .border_bottom
            .resolve_with(containing_block_height, viewport_width, viewport_height)
            .unwrap_or(0.0);

    let content_width = resolved_width.map(|w| match style.box_sizing {
        BoxSizing::ContentBox => w,
        BoxSizing::BorderBox => (w - pb_h).max(0.0),
    });
    let content_height = resolved_height.map(|h| match style.box_sizing {
        BoxSizing::ContentBox => h,
        BoxSizing::BorderBox => (h - pb_v).max(0.0),
    });

    // Apply aspect ratio (ratio = width / height). Derives the missing axis
    // when exactly one of width / height is specified.
    let (content_width, content_height) = if let Some(ratio) = aspect_ratio {
        if ratio > 0.0 {
            match (content_width, content_height) {
                (Some(w), None) => (Some(w), Some(w / ratio)),
                (None, Some(h)) => (Some(h * ratio), Some(h)),
                _ => (content_width, content_height),
            }
        } else {
            (content_width, content_height)
        }
    } else {
        (content_width, content_height)
    };

    // Fall back to intrinsic size
    let (mut width, mut height) = (
        content_width.unwrap_or(intrinsic_width),
        content_height.unwrap_or(intrinsic_height),
    );

    // Apply min/max constraints.
    //
    // When the element has an aspect ratio and at least one axis is
    // flexible (`auto`), the constraints are solved while preserving the
    // ratio (CSS 2.1 §10.4): clamping one axis re-derives the other, so
    // `img { max-width: 100% }` keeps its proportions. When both axes are
    // explicitly sized, constraints apply independently and the user's
    // dimensions win (matching browsers).
    let preserves_ratio =
        aspect_ratio.is_some_and(|r| r > 0.0) && (!width_specified || !height_specified);

    if preserves_ratio {
        let ratio = aspect_ratio.unwrap();

        let min_width = style.size.min_width.resolve_with(
            containing_block_width,
            viewport_width,
            viewport_height,
        );

        let max_width = style.size.max_width.resolve_with(
            containing_block_width,
            viewport_width,
            viewport_height,
        );

        let min_height = style.size.min_height.resolve_with(
            containing_block_height,
            viewport_width,
            viewport_height,
        );

        let max_height = style.size.max_height.resolve_with(
            containing_block_height,
            viewport_width,
            viewport_height,
        );

        // Convert all constraints into a valid height interval while
        // preserving the aspect ratio.
        let lower_height = min_height
            .into_iter()
            .chain(min_width.map(|w| w / ratio))
            .fold(0.0, f32::max);

        let upper_height = max_height
            .into_iter()
            .chain(max_width.map(|w| w / ratio))
            .fold(f32::INFINITY, f32::min);

        // Clamp the candidate height to the constraint interval.
        height = height.clamp(lower_height, upper_height);
        width = height * ratio;
    } else {
        // Independent min/max constraints.
        if let Some(min_w) = style.size.min_width.resolve_with(
            containing_block_width,
            viewport_width,
            viewport_height,
        ) {
            width = width.max(min_w);
        }

        if let Some(max_w) = style.size.max_width.resolve_with(
            containing_block_width,
            viewport_width,
            viewport_height,
        ) {
            width = width.min(max_w);
        }

        if let Some(min_h) = style.size.min_height.resolve_with(
            containing_block_height,
            viewport_width,
            viewport_height,
        ) {
            height = height.max(min_h);
        }

        if let Some(max_h) = style.size.max_height.resolve_with(
            containing_block_height,
            viewport_width,
            viewport_height,
        ) {
            height = height.min(max_h);
        }
    }

    (width, height)
}

// ---------------------------------------------------------------------------
// Post-layout utilities
// ---------------------------------------------------------------------------

/// Enforce declared height/min-height and shift bottom-anchored
/// out-of-flow elements upward so the bottom edge stays in place.
pub(crate) fn enforce_fixed_layout_height(node: &mut LayoutNode) {
    let declared = match (&node.style.size.height, &node.style.size.min_height) {
        (LengthOrAuto::Length(Length::Px(height)), LengthOrAuto::Length(Length::Px(minimum))) => {
            Some(height.max(*minimum))
        }
        (LengthOrAuto::Length(Length::Px(height)), _) => Some(*height),
        (_, LengthOrAuto::Length(Length::Px(minimum))) => Some(*minimum),
        _ => None,
    };
    let Some(declared) = declared else {
        return;
    };
    let Some(model) = node.layout_box.iter().next() else {
        return;
    };
    let current = if node.style.box_sizing == BoxSizing::BorderBox {
        model.border_box.height
    } else {
        model.content_box.height
    };
    let extra = declared - current;
    if extra <= 0.0 {
        return;
    }

    grow_layout_height(&mut node.layout_box, extra);
    if node.style.position.kind.is_out_of_flow()
        && node.style.position.top == LengthOrAuto::Auto
        && node.style.position.bottom != LengthOrAuto::Auto
    {
        shift_layout_box_y(&mut node.layout_box, -extra);
    }
}

pub(crate) fn required_children_margin_box_width(node: &LayoutNode) -> f32 {
    node.children
        .iter()
        .filter_map(LayoutChild::node)
        .filter_map(|child| {
            child.layout_box.iter().next().map(|model| {
                model.border_box.right() + fixed_nonnegative_px(&child.style.spacing.margin_right)
            })
        })
        .fold(0.0, f32::max)
}

pub(crate) fn grow_auto_layout_width(node: &mut LayoutNode, required_width: f32) -> bool {
    let Some(model) = node.layout_box.iter().next() else {
        return false;
    };
    let extra = required_width - model.content_box.width;
    if extra <= 0.0 {
        return false;
    }

    match &mut node.layout_box {
        LayoutBox::BlockBox(model) => {
            model.content_box.width += extra;
            model.padding_box.width += extra;
            model.border_box.width += extra;
            model.children_box.width = model.children_box.width.max(required_width);
        }
        LayoutBox::InlineBox(inline) => {
            inline.box_model.content_box.width += extra;
            inline.box_model.padding_box.width += extra;
            inline.box_model.border_box.width += extra;
            inline.box_model.children_box.width =
                inline.box_model.children_box.width.max(required_width);
            if let Some(last) = inline.line_spans.last_mut() {
                last.x_range.end += extra;
            }
        }
        LayoutBox::None => {}
    }
    true
}

pub(crate) fn grow_auto_layout_height(node: &mut LayoutNode, required_height: f32) {
    let Some(model) = node.layout_box.iter().next() else {
        return;
    };
    let extra = required_height - model.content_box.height;
    if extra <= 0.0 {
        return;
    }

    match &mut node.layout_box {
        LayoutBox::BlockBox(model) => {
            model.content_box.height += extra;
            model.padding_box.height += extra;
            model.border_box.height += extra;
            model.children_box.height = model.children_box.height.max(required_height);
        }
        LayoutBox::InlineBox(inline) => {
            inline.box_model.content_box.height += extra;
            inline.box_model.padding_box.height += extra;
            inline.box_model.border_box.height += extra;
            inline.box_model.children_box.height =
                inline.box_model.children_box.height.max(required_height);
        }
        LayoutBox::None => {}
    }
}

pub(crate) fn grow_layout_height(layout_box: &mut LayoutBox, extra: f32) {
    match layout_box {
        LayoutBox::BlockBox(model) => {
            model.content_box.height += extra;
            model.padding_box.height += extra;
            model.border_box.height += extra;
            model.children_box.height += extra;
        }
        LayoutBox::InlineBox(inline) => {
            inline.box_model.content_box.height += extra;
            inline.box_model.padding_box.height += extra;
            inline.box_model.border_box.height += extra;
            inline.box_model.children_box.height += extra;
        }
        LayoutBox::None => {}
    }
}

pub(crate) fn shift_layout_box_x(layout_box: &mut LayoutBox, shift_x: f32) {
    let shift_model = |model: &mut crate::BoxModel| {
        model.border_box.x += shift_x;
        model.padding_box.x += shift_x;
        model.content_box.x += shift_x;
        model.children_box.x += shift_x;
    };
    match layout_box {
        LayoutBox::None => {}
        LayoutBox::BlockBox(model) => shift_model(model),
        LayoutBox::InlineBox(inline) => {
            shift_model(&mut inline.box_model);
            for span in &mut inline.line_spans {
                span.line_pos.0 += shift_x;
            }
        }
    }
}

pub(crate) fn shift_layout_box_y(layout_box: &mut LayoutBox, shift_y: f32) {
    let shift_model = |model: &mut crate::BoxModel| {
        model.border_box.y += shift_y;
        model.padding_box.y += shift_y;
        model.content_box.y += shift_y;
        model.children_box.y += shift_y;
    };
    match layout_box {
        LayoutBox::None => {}
        LayoutBox::BlockBox(model) => shift_model(model),
        LayoutBox::InlineBox(inline) => {
            shift_model(&mut inline.box_model);
            for span in &mut inline.line_spans {
                span.line_pos.1 += shift_y;
            }
        }
    }
}

pub(crate) fn fixed_nonnegative_px(value: &LengthOrAuto) -> f32 {
    match value {
        LengthOrAuto::Length(Length::Px(value)) => value.max(0.0),
        _ => 0.0,
    }
}
