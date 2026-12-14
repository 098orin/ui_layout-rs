use super::*;
use crate::engine::types::{
    EMPTY_LINE_CONTEXT, GridItemSlot, InternalLayoutContext, LayoutItem, LineContext,
};
use crate::{
    AlignContent, AlignItems, CustomObjectResult, Edge, EdgeOption, GridPlacement,
    GridPlacementEnd, GridRepeat, GridTrack, JustifyItems, LayoutBox, LayoutNode, LengthOrAuto,
    OuterDisplay,
};

impl LayoutEngine {
    pub(crate) fn layout_grid(
        &self,
        node: &mut LayoutNode,
        ctx: &InternalLayoutContext,
        line_ctx: LineContext,
        content_size_opt: (Option<f32>, Option<f32>),
        _border: Edge,
        _padding: Edge,
        intrinsic_pass: bool,
    ) -> LineContext {
        let (content_width_opt, content_height_opt) = content_size_opt;
        let column_gap = node
            .style
            .column_gap
            .resolve_with(content_width_opt, self.viewport_width, self.viewport_height)
            .unwrap_or(0.0)
            .max(0.0);
        let row_gap = node
            .style
            .row_gap
            .resolve_with(
                content_height_opt,
                self.viewport_width,
                self.viewport_height,
            )
            .unwrap_or(0.0)
            .max(0.0);

        let base_ctx = InternalLayoutContext {
            containing_block_width: content_width_opt.or(ctx.containing_block_width),
            containing_block_height: content_height_opt,
            available_width: None,
            parent_assigned_border_width: None,
            parent_assigned_border_height: None,
            viewport_width: ctx.viewport_width,
            viewport_height: ctx.viewport_height,
            ..Default::default()
        };
        self.layout_out_of_flow_node_children(node, &base_ctx, intrinsic_pass);

        let mut items = std::mem::take(&mut node.items_buf);
        items.clear();
        items.extend(
            LayoutItems::new(&node.children)
                .filter(|item| item_participates_in_normal_flow(&node.children, item)),
        );
        let item_count = items.len();
        let columns = expand_grid_tracks(
            &node.style.grid_template_columns,
            content_width_opt,
            column_gap,
            item_count,
            self.viewport_width,
            self.viewport_height,
        );
        let rows = expand_grid_tracks(
            &node.style.grid_template_rows,
            content_height_opt,
            row_gap,
            item_count,
            self.viewport_width,
            self.viewport_height,
        );
        let area_column_count = node
            .style
            .grid_template_areas
            .iter()
            .map(Vec::len)
            .max()
            .unwrap_or(0);
        let mut occupied = self.grid_occupied.borrow_mut();
        let mut slots = build_grid_slots(
            node,
            &items,
            columns.len().max(area_column_count),
            &mut *occupied,
        );
        drop(occupied);
        node.items_buf = items;

        for slot in &mut slots {
            let mut measure_ctx = base_ctx.clone();
            // Measure grid items at their intrinsic (shrink-to-fit) width
            // rather than stretching to the container's content width.
            // Otherwise `auto` tracks inflate to the full container width
            // and starve `1fr` / `minmax(0px, 1fr)` tracks.
            measure_ctx.available_width = None;
            measure_ctx.containing_block_width = None;
            let (width, height) = self.measure_grid_item(node, &slot.item, &measure_ctx, true);
            let margins = match slot.item {
                LayoutItem::Node(index) => {
                    self.resolve_margin(node.children[index].node().unwrap(), &measure_ctx)
                }
                _ => EdgeOption::default(),
            }
            .unwrap_or_default();
            let margin_width = margins.left + margins.right;
            (slot.intrinsic_min_width, slot.intrinsic_width) = match slot.item {
                LayoutItem::Node(index) => {
                    let child = node.children[index].node().unwrap();
                    let widths = self.intrinsic_widths_for_node(child, &measure_ctx);
                    slot.intrinsic_min_content_width = widths.min;
                    slot.intrinsic_max_content_width = widths.max;
                    (widths.min + margin_width, widths.max + margin_width)
                }
                _ => (width + margin_width, width + margin_width),
            };
            slot.intrinsic_height = height;
        }

        let column_count = slots
            .iter()
            .map(|slot| slot.column + slot.column_span)
            .max()
            .unwrap_or(1)
            .max(columns.len())
            .max(area_column_count)
            .max(1);
        let row_count = slots
            .iter()
            .map(|slot| slot.row + slot.row_span)
            .max()
            .unwrap_or(1)
            .max(rows.len())
            .max(node.style.grid_template_areas.len())
            .max(1);

        let mut column_intrinsic_min = vec![0.0f32; column_count];
        let mut column_intrinsic_max = vec![0.0f32; column_count];
        let mut row_intrinsic = vec![0.0f32; row_count];
        for slot in &slots {
            if slot.column_span == 1 {
                column_intrinsic_min[slot.column] =
                    column_intrinsic_min[slot.column].max(slot.intrinsic_min_width);
                column_intrinsic_max[slot.column] =
                    column_intrinsic_max[slot.column].max(slot.intrinsic_width);
            }
            if slot.row_span == 1 {
                row_intrinsic[slot.row] = row_intrinsic[slot.row].max(slot.intrinsic_height);
            }
        }

        let columns = resolve_grid_tracks(
            &columns,
            column_count,
            if intrinsic_pass {
                content_width_opt.or(ctx.containing_block_width)
            } else {
                content_width_opt
                    .or(ctx.containing_block_width)
                    .or(Some(self.viewport_width))
            },
            column_gap,
            &column_intrinsic_min,
            &column_intrinsic_max,
            None,
            self.viewport_width,
            self.viewport_height,
        );

        // Only now are the columns definite, which is what an item's ratio
        // needs to transfer a height to its row.
        if !intrinsic_pass {
            self.apply_grid_aspect_ratios(
                node,
                &slots,
                &columns,
                column_gap,
                &mut row_intrinsic,
                &base_ctx,
            );
        }

        let rows = resolve_grid_tracks(
            &rows,
            row_count,
            content_height_opt,
            row_gap,
            &row_intrinsic,
            &row_intrinsic,
            if node.style.align_content == AlignContent::Stretch {
                content_height_opt
            } else {
                None
            },
            self.viewport_width,
            self.viewport_height,
        );

        let padding = self.resolve_padding(node, ctx);
        let border = self.resolve_border(node, ctx);

        let children_width =
            columns.iter().sum::<f32>() + column_gap * column_count.saturating_sub(1) as f32;
        let children_height =
            rows.iter().sum::<f32>() + row_gap * row_count.saturating_sub(1) as f32;

        let width_before_constraints = content_width_opt.unwrap_or(children_width);
        let height_before_constraints = content_height_opt.unwrap_or(children_height);
        let final_width = self.apply_size_constraints(
            width_before_constraints,
            &node.style.size,
            ctx,
            true,
            &node.style.box_sizing,
            padding.left + padding.right + border.left + border.right,
        );

        let final_height = self.apply_size_constraints(
            height_before_constraints,
            &node.style.size,
            ctx,
            false,
            &node.style.box_sizing,
            padding.top + padding.bottom + border.top + border.bottom,
        );

        node.layout_box = LayoutBox::BlockBox(create_box_model(
            final_width,
            final_height,
            children_width,
            children_height,
            padding,
            border,
        ));

        // Compute justify-content offset/gap for grid tracks along the inline axis.
        let content_width = content_width_opt
            .or(ctx.containing_block_width)
            .unwrap_or(children_width);
        let remaining = (content_width - children_width).max(0.0);
        let (justify_offset, justify_gap) =
            resolve_justify_content(node.style.justify_content, remaining, column_count);

        if !intrinsic_pass {
            self.place_grid_items(
                node,
                &slots,
                &columns,
                &rows,
                column_gap,
                row_gap,
                justify_offset,
                justify_gap,
                &base_ctx,
            );
        }

        enforce_fixed_layout_height(node);

        LineContext {
            end_pos: match node.style.display.outer() {
                Some(OuterDisplay::Block) => {
                    (0.0, line_ctx.end_pos.1 + node.layout_box.height_box())
                }
                _ => (
                    line_ctx.end_pos.0 + node.layout_box.width_box(),
                    line_ctx.end_pos.1,
                ),
            },
            current_x: line_ctx.current_x + node.layout_box.width_box(),
            margin_start: 0.0,
            margin_end: 0.0,
        }
    }

    pub(crate) fn measure_grid_item(
        &self,
        node: &mut LayoutNode,
        item: &LayoutItem,
        ctx: &InternalLayoutContext,
        intrinsic_pass: bool,
    ) -> (f32, f32) {
        match *item {
            LayoutItem::Node(index) => {
                let child = node.children[index].node_mut().unwrap();
                let _ = self.layout_node(child, ctx, EMPTY_LINE_CONTEXT, intrinsic_pass);
                // A grid item contributes its outer (margin) size to track
                // sizing (CSS Grid §12.5), so the cell size it needs includes
                // its margins.
                let margins = self.resolve_margin(child, ctx).unwrap_or_default();
                (
                    child.layout_box.width_box() + margins.left + margins.right,
                    child.layout_box.height_box() + margins.top + margins.bottom,
                )
            }
            LayoutItem::Fragments(start, end) => {
                let range = start..end;
                let line_height = resolved_fragment_line_height(
                    &node.children,
                    range.clone(),
                    node.style.line_height.resolve_with(
                        None,
                        self.viewport_width,
                        self.viewport_height,
                    ),
                );
                let (width, height, _) = flow_fragment_range(
                    &mut node.children,
                    range.clone(),
                    EMPTY_LINE_CONTEXT,
                    0,
                    line_height,
                    ctx.available_width.unwrap_or(self.viewport_width),
                );
                (width, height)
            }
            LayoutItem::Custom(index) => {
                let object = node.children[index].custom_child().unwrap();
                let measured = object.layouter().measure(&crate::LayoutContext::from(ctx));
                (measured.width, measured.height)
            }
        }
    }

    #[allow(clippy::too_many_arguments)]
    pub(crate) fn place_grid_items(
        &self,
        node: &mut LayoutNode,
        slots: &[GridItemSlot],
        columns: &[f32],
        rows: &[f32],
        column_gap: f32,
        row_gap: f32,
        justify_offset: f32,
        justify_gap: f32,
        base_ctx: &InternalLayoutContext,
    ) {
        for slot in slots {
            let mut x = justify_offset;
            for col_idx in 0..slot.column {
                x += columns[col_idx] + column_gap + justify_gap;
            }
            let y = rows[..slot.row].iter().sum::<f32>() + row_gap * slot.row as f32;
            let width = columns[slot.column..slot.column + slot.column_span]
                .iter()
                .sum::<f32>()
                + column_gap * slot.column_span.saturating_sub(1) as f32
                + justify_gap * slot.column_span.saturating_sub(1) as f32;
            let height = rows[slot.row..slot.row + slot.row_span].iter().sum::<f32>()
                + row_gap * slot.row_span.saturating_sub(1) as f32;

            match slot.item {
                LayoutItem::Node(index) => {
                    let child = node.children[index].node_mut().unwrap();

                    let justify = child
                        .style
                        .item_style
                        .justify_self
                        .unwrap_or(node.style.justify_items);
                    let align = child
                        .style
                        .item_style
                        .align_self
                        .unwrap_or(node.style.align_items);
                    let margins = self.resolve_margin(child, base_ctx);
                    let resolved_margins = margins;
                    let justify_stretches = matches!(justify, JustifyItems::Stretch)
                        && resolved_margins.left.is_some()
                        && resolved_margins.right.is_some();
                    let align_stretches = matches!(align, AlignItems::Stretch)
                        && resolved_margins.top.is_some()
                        && resolved_margins.bottom.is_some();
                    // The item's margin box fills the grid area.
                    let margins = resolved_margins.unwrap_or_default();
                    let area_width = (width - margins.left - margins.right).max(0.0);
                    let area_height = (height - margins.top - margins.bottom).max(0.0);

                    let assigned_width = if matches!(child.style.size.width, LengthOrAuto::Auto) {
                        Some(if justify_stretches {
                            area_width
                        } else {
                            // パス1の intrinsic 測定結果を再利用し、
                            // intrinsic_widths_for_node の再計算を避ける。
                            let intrinsic_min = slot.intrinsic_min_content_width;
                            let intrinsic_max = slot.intrinsic_max_content_width;
                            intrinsic_max.min(intrinsic_min.max(area_width))
                        })
                    } else {
                        None
                    };
                    let assigned_height = (align_stretches
                        && matches!(child.style.size.height, LengthOrAuto::Auto))
                    .then_some(area_height);
                    let child_ctx = InternalLayoutContext {
                        containing_block_width: Some(area_width),
                        containing_block_height: Some(area_height),
                        available_width: Some(area_width),
                        parent_assigned_border_width: assigned_width,
                        parent_assigned_border_height: assigned_height,
                        space: None,
                        ..*base_ctx
                    };
                    let _ = self.layout_node(child, &child_ctx, EMPTY_LINE_CONTEXT, false);

                    let child_width = child.layout_box.width_box();
                    let child_height = child.layout_box.height_box();
                    let offset_x = resolve_justify_position(
                        justify,
                        child_width + margins.left + margins.right,
                        width,
                    ) + margins.left;
                    let offset_y = resolve_align_position(
                        align,
                        child_height + margins.top + margins.bottom,
                        height,
                    ) + margins.top;

                    child
                        .layout_box
                        .shift_with_spans(x + offset_x, y + offset_y);
                }
                LayoutItem::Fragments(start, end) => {
                    let range = start..end;
                    let line_height = resolved_fragment_line_height(
                        &node.children,
                        range.clone(),
                        node.style.line_height.resolve_with(
                            None,
                            self.viewport_width,
                            self.viewport_height,
                        ),
                    );
                    let _ = flow_fragment_range(
                        &mut node.children,
                        range.clone(),
                        LineContext {
                            end_pos: (x, y),
                            current_x: x,
                            margin_start: 0.0,
                            margin_end: 0.0,
                        },
                        0,
                        line_height,
                        x + width,
                    );
                }
                LayoutItem::Custom(index) => {
                    let object = node.children[index].custom_child_mut().unwrap();
                    let measured = object
                        .layouter()
                        .measure(&crate::LayoutContext::from(base_ctx));
                    let box_width = if node.style.align_items == AlignItems::Stretch {
                        width
                    } else {
                        measured.width
                    };
                    let box_height = if node.style.align_items == AlignItems::Stretch {
                        height
                    } else {
                        measured.height
                    };
                    let mut box_model = create_box_model(
                        box_width,
                        box_height,
                        box_width,
                        box_height,
                        Edge::default(),
                        Edge::default(),
                    );
                    box_model.shift(x, y);
                    object.set_result(CustomObjectResult {
                        spans: Vec::new(),
                        box_model,
                    });
                }
            }
        }
    }
}

pub(crate) fn build_grid_slots(
    node: &LayoutNode,
    items: &[LayoutItem],
    explicit_column_count: usize,
    occupied: &mut Vec<bool>,
) -> Vec<GridItemSlot> {
    let mut column_count = explicit_column_count.max(1);
    let mut row_count = 0usize;
    for item in items {
        let (column, row) = grid_item_placements(node, item);
        if let Some(start) = column.start
            && matches!(
                column.end,
                GridPlacementEnd::Span(_) | GridPlacementEnd::Line(_)
            )
        {
            let span = grid_placement_span(column, column_count);
            let end = start.saturating_sub(1).saturating_add(span);

            if end <= MAX_GRID_TRACKS {
                column_count = column_count.max(end);
            }
        }
        if let Some(start) = row.start
            && matches!(
                row.end,
                GridPlacementEnd::Span(_) | GridPlacementEnd::Line(_)
            )
        {
            let span = grid_placement_span(row, row_count);
            let end = start.saturating_sub(1).saturating_add(span);

            if end <= MAX_GRID_TRACKS {
                row_count = row_count.max(end);
            }
        }
    }

    // Ensure at least one row so the flattened occupancy grid is non-empty.
    row_count = row_count.max(1);

    occupied.clear();
    occupied.resize(column_count * row_count, false);
    let mut cursor = 0usize;
    let mut slots = Vec::with_capacity(items.len());
    for &item in items {
        let (column, row) = grid_item_placements(node, &item);
        let column_span = grid_placement_span(column, column_count).min(column_count);
        let row_span = grid_placement_span(row, row_count);
        let explicit_column = column.start.map(|line| line.saturating_sub(1));
        let explicit_row = row.start.map(|line| line.saturating_sub(1));

        let (placed_row, placed_column) = if let (Some(row), Some(column)) =
            (explicit_row, explicit_column)
        {
            (row, column.min(column_count.saturating_sub(column_span)))
        } else {
            let mut candidate = explicit_row
                .map(|row| row * column_count)
                .or_else(|| {
                    explicit_column.map(|column| cursor / column_count * column_count + column)
                })
                .unwrap_or(cursor);
            loop {
                let candidate_row = candidate / column_count;
                let candidate_column = explicit_column.unwrap_or(candidate % column_count);
                let row_matches = explicit_row.is_none_or(|row| row == candidate_row);
                if row_matches
                    && candidate_column + column_span <= column_count
                    && grid_cells_available(
                        &occupied,
                        column_count,
                        candidate_row,
                        candidate_column,
                        row_span,
                        column_span,
                    )
                {
                    break (candidate_row, candidate_column);
                }
                candidate = if explicit_column.is_some() {
                    (candidate_row + 1) * column_count + explicit_column.unwrap_or(0)
                } else {
                    candidate + 1
                };
                if explicit_row.is_some() && candidate / column_count > explicit_row.unwrap_or(0) {
                    break (
                        explicit_row.unwrap_or(0),
                        explicit_column
                            .unwrap_or(0)
                            .min(column_count.saturating_sub(column_span)),
                    );
                }
            }
        };

        occupied.resize((placed_row + row_span) * column_count, false);

        mark_grid_cells(
            occupied,
            column_count,
            placed_row,
            placed_column,
            row_span,
            column_span,
        );
        cursor = cursor.max(placed_row * column_count + placed_column + column_span);
        slots.push(GridItemSlot {
            item,
            column: placed_column,
            row: placed_row,
            column_span,
            row_span,
            intrinsic_min_width: 0.0,
            intrinsic_width: 0.0,
            intrinsic_height: 0.0,
            intrinsic_min_content_width: 0.0,
            intrinsic_max_content_width: 0.0,
        });
    }
    slots
}

pub(crate) fn grid_placement_span(placement: GridPlacement, line_count: usize) -> usize {
    match (placement.start, placement.end) {
        (_, GridPlacementEnd::Span(span)) => span.max(1),
        (Some(start), end) => resolve_grid_end_line(end, line_count)
            .map(|end_line| end_line.saturating_sub(start).max(1))
            .unwrap_or(1),
        (None, _) => 1,
    }
}

pub(crate) fn resolve_grid_end_line(end: GridPlacementEnd, line_count: usize) -> Option<usize> {
    match end {
        GridPlacementEnd::Span(_) => None,
        GridPlacementEnd::Line(line) => Some(line),
        GridPlacementEnd::NegativeLine(n) => {
            let n = n.max(1);
            let last = line_count.saturating_add(1);
            Some(last.saturating_sub(n - 1).max(1))
        }
    }
}

pub(crate) fn grid_item_placements(
    node: &LayoutNode,
    item: &LayoutItem,
) -> (GridPlacement, GridPlacement) {
    let style = match item {
        LayoutItem::Node(index) => node.children[*index].node().map(|child| &child.style),
        LayoutItem::Custom(index) => node.children[*index]
            .custom_child()
            .map(|child| child.style()),
        LayoutItem::Fragments(..) => None,
    };
    let Some(style) = style else {
        return Default::default();
    };
    if let Some(area) = style.grid_area.as_deref()
        && let Some(placement) = named_grid_area(&node.style.grid_template_areas, area)
    {
        return placement;
    }
    (style.grid_column, style.grid_row)
}

pub(crate) fn named_grid_area(
    areas: &[Vec<String>],
    name: &str,
) -> Option<(GridPlacement, GridPlacement)> {
    let mut min_column: Option<usize> = None;
    let mut max_column: Option<usize> = None;
    let mut min_row: Option<usize> = None;
    let mut max_row: Option<usize> = None;

    for (row, names) in areas.iter().enumerate() {
        for (column, area) in names.iter().enumerate() {
            if area == name {
                min_column = Some(min_column.map_or(column, |v| v.min(column)));
                max_column = Some(max_column.map_or(column, |v| v.max(column)));
                min_row = Some(min_row.map_or(row, |v| v.min(row)));
                max_row = Some(max_row.map_or(row, |v| v.max(row)));
            }
        }
    }

    let (Some(min_column), Some(max_column), Some(min_row), Some(max_row)) =
        (min_column, max_column, min_row, max_row)
    else {
        return None;
    };

    Some((
        GridPlacement {
            start: Some(min_column + 1),
            end: GridPlacementEnd::Line(max_column + 2),
        },
        GridPlacement {
            start: Some(min_row + 1),
            end: GridPlacementEnd::Line(max_row + 2),
        },
    ))
}

pub(crate) fn grid_cells_available(
    occupied: &[bool],
    column_count: usize,
    row: usize,
    column: usize,
    row_span: usize,
    column_span: usize,
) -> bool {
    (row..row + row_span).all(|r| {
        let base = r * column_count;
        (column..column + column_span).all(|c| !occupied.get(base + c).copied().unwrap_or(false))
    })
}

pub(crate) fn mark_grid_cells(
    occupied: &mut [bool],
    column_count: usize,
    row: usize,
    column: usize,
    row_span: usize,
    column_span: usize,
) {
    for r in row..row + row_span {
        let base = r * column_count;
        for c in column..column + column_span {
            occupied[base + c] = true;
        }
    }
}

pub(crate) fn expand_grid_tracks(
    tracks: &[GridTrack],
    available: Option<f32>,
    gap: f32,
    item_count: usize,
    viewport_width: f32,
    viewport_height: f32,
) -> Vec<GridTrack> {
    let mut expanded = Vec::new();
    for track in tracks {
        let GridTrack::Repeat(repeat, pattern) = track else {
            expanded.push(track.clone());
            continue;
        };
        if pattern.is_empty() {
            continue;
        }
        let count = match repeat {
            GridRepeat::Count(count) => *count,
            GridRepeat::AutoFit | GridRepeat::AutoFill => {
                let pattern_width = pattern
                    .iter()
                    .map(|track| {
                        grid_track_minimum(track, available, viewport_width, viewport_height)
                    })
                    .sum::<f32>()
                    + gap * pattern.len().saturating_sub(1) as f32;
                let fit = if pattern_width <= EPSILON {
                    1
                } else {
                    available
                        .map(|available| {
                            ((available + gap) / (pattern_width + gap)).floor() as usize
                        })
                        .unwrap_or(1)
                        .max(1)
                };
                match repeat {
                    GridRepeat::AutoFit => fit.min(item_count.div_ceil(pattern.len()).max(1)),
                    GridRepeat::AutoFill => fit,
                    GridRepeat::Count(_) => unreachable!(),
                }
            }
        }
        .min(MAX_GRID_TRACKS / pattern.len());
        for _ in 0..count {
            expanded.extend(pattern.iter().cloned());
        }
    }
    expanded
}

pub(crate) fn grid_track_minimum(
    track: &GridTrack,
    available: Option<f32>,
    viewport_width: f32,
    viewport_height: f32,
) -> f32 {
    match track {
        GridTrack::Breadth(breadth) => breadth
            .resolve_with(available, viewport_width, viewport_height)
            .unwrap_or(0.0)
            .max(0.0),
        GridTrack::Flex(_) => 0.0,
        GridTrack::MinMax(minimum, _) => {
            grid_track_minimum(minimum, available, viewport_width, viewport_height)
        }
        GridTrack::Repeat(_, pattern) => pattern
            .iter()
            .map(|track| grid_track_minimum(track, available, viewport_width, viewport_height))
            .sum(),
    }
}

pub(crate) fn grid_track_flex_factor(track: &GridTrack) -> f32 {
    match track {
        GridTrack::Flex(factor) => factor.max(0.0),
        GridTrack::MinMax(_, maximum) => grid_track_flex_factor(maximum),
        _ => 0.0,
    }
}

pub(crate) fn resolve_grid_tracks(
    explicit: &[GridTrack],
    count: usize,
    available: Option<f32>,
    gap: f32,
    intrinsic_min: &[f32],
    intrinsic_max: &[f32],
    implicit_fallback: Option<f32>,
    viewport_width: f32,
    viewport_height: f32,
) -> Vec<f32> {
    let mut sizes = vec![0.0; count];
    let mut flex_total = 0.0;
    for index in 0..count {
        let is_implicit = index >= explicit.len();
        match explicit.get(index).cloned().unwrap_or_default() {
            GridTrack::Breadth(breadth) => {
                sizes[index] = breadth
                    .resolve_with(available, viewport_width, viewport_height)
                    .unwrap_or_else(|| {
                        if matches!(breadth, LengthOrAuto::Auto) && available.is_some() {
                            if is_implicit {
                                implicit_fallback.unwrap_or(intrinsic_min[index])
                            } else {
                                intrinsic_min[index]
                            }
                        } else if is_implicit {
                            implicit_fallback.unwrap_or(intrinsic_max[index])
                        } else {
                            intrinsic_max[index]
                        }
                    })
                    .max(0.0);
            }
            GridTrack::Flex(factor) => {
                flex_total += factor.max(0.0);
                if available.is_none() {
                    sizes[index] = if is_implicit {
                        implicit_fallback.unwrap_or(intrinsic_max[index])
                    } else {
                        intrinsic_max[index]
                    };
                }
            }
            GridTrack::MinMax(minimum, maximum) => {
                let minimum =
                    grid_track_minimum(&minimum, available, viewport_width, viewport_height);
                let factor = grid_track_flex_factor(&maximum);
                flex_total += factor;
                sizes[index] = minimum.max(if available.is_none() {
                    if is_implicit {
                        implicit_fallback.unwrap_or(intrinsic_max[index])
                    } else {
                        intrinsic_max[index]
                    }
                } else {
                    0.0
                });
                if factor == 0.0 {
                    sizes[index] = match maximum.as_ref() {
                        GridTrack::Breadth(breadth) => breadth
                            .resolve_with(available, viewport_width, viewport_height)
                            .unwrap_or(if is_implicit {
                                implicit_fallback.unwrap_or(intrinsic_max[index])
                            } else {
                                intrinsic_max[index]
                            }),
                        _ => {
                            if is_implicit {
                                implicit_fallback.unwrap_or(intrinsic_max[index])
                            } else {
                                intrinsic_max[index]
                            }
                        }
                    }
                    .max(minimum);
                }
            }
            GridTrack::Repeat(_, _) => unreachable!("grid repeats must be expanded first"),
        }
    }

    // Grow auto tracks from their minimum contribution toward max-content,
    // without consuming more than the definite space left in the grid.
    if let Some(available) = available {
        let gaps = gap * count.saturating_sub(1) as f32;
        let mut remaining = (available - gaps - sizes.iter().sum::<f32>()).max(0.0);
        let mut auto_tracks = (0..count)
            .filter(|index| {
                matches!(
                    explicit.get(*index).cloned().unwrap_or_default(),
                    GridTrack::Breadth(LengthOrAuto::Auto)
                )
            })
            .collect::<Vec<_>>();

        while remaining > f32::EPSILON && !auto_tracks.is_empty() {
            let share = remaining / auto_tracks.len() as f32;
            let mut used = 0.0;
            auto_tracks.retain(|index| {
                let growth = (intrinsic_max[*index] - sizes[*index]).max(0.0).min(share);
                sizes[*index] += growth;
                used += growth;
                intrinsic_max[*index] - sizes[*index] > f32::EPSILON
            });
            if used <= f32::EPSILON {
                break;
            }
            remaining -= used;
        }
    }

    if let Some(available) = available
        && flex_total > 0.0
    {
        let gaps = gap * count.saturating_sub(1) as f32;
        let remaining = (available - gaps - sizes.iter().sum::<f32>()).max(0.0);
        for (index, size) in sizes.iter_mut().enumerate() {
            if let Some(track) = explicit.get(index) {
                let factor = grid_track_flex_factor(track);
                if factor > 0.0 {
                    *size += remaining * factor / flex_total;
                }
            }
        }
    }
    sizes
}
