use super::*;
use crate::engine::float::FloatSpaceState;
use crate::engine::types::{
    Axis, EMPTY_LINE_CONTEXT, FlexItemState, FlexLinePlan, InternalLayoutContext, LayoutItem,
    LineContext,
};
use crate::engine::util::clamp_flex_main_size;
use crate::{
    AlignContent, AlignItems, BoxSizing, CustomObjectResult, Display, Edge, FlexDirection,
    FlexWrap, FragmentNode, ItemFragment, JustifyContent, LayoutBox, LayoutChild, LayoutNode,
    LengthOrAuto, LineSpan, OuterDisplay, Placement, Rect, Style,
};

impl LayoutEngine {
    pub(crate) fn layout_flex(
        &self,
        node: &mut LayoutNode,
        ctx: &InternalLayoutContext,
        line_ctx: LineContext,
        content_size_opt: (Option<f32>, Option<f32>),
        border: Edge,
        padding: Edge,
        intrinsic_pass: bool,
    ) -> LineContext {
        let (content_width_opt, content_height_opt) = content_size_opt;

        if node.children.is_empty() {
            let final_width = content_width_opt.unwrap_or_else(|| {
                let pb_w = padding.left + padding.right + border.left + border.right;
                self.apply_size_constraints(
                    0.0,
                    &node.style.size,
                    ctx,
                    true,
                    &node.style.box_sizing,
                    pb_w,
                )
            });
            let final_height = content_height_opt.unwrap_or_else(|| {
                let pb_h = padding.top + padding.bottom + border.top + border.bottom;
                self.apply_size_constraints(
                    0.0,
                    &node.style.size,
                    ctx,
                    false,
                    &node.style.box_sizing,
                    pb_h,
                )
            });
            node.layout_box = LayoutBox::BlockBox(create_box_model(
                final_width,
                final_height,
                0.0,
                0.0,
                padding,
                border,
            ));
            return LineContext {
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
            };
        }

        let axis = Axis::from_flex_direction(&node.style.flex_direction);

        let base_ctx_for_children = InternalLayoutContext {
            containing_block_width: content_width_opt,
            containing_block_height: content_height_opt,
            available_width: if intrinsic_pass {
                content_width_opt
            } else {
                None
            },
            parent_assigned_border_width: None,
            parent_assigned_border_height: None,
            viewport_width: ctx.viewport_width,
            viewport_height: ctx.viewport_height,
            ..Default::default()
        };
        let (children_main, children_cross) =
            self.layout_flex_children(node, axis, intrinsic_pass, &base_ctx_for_children);

        let (mut children_width, mut children_height) = match axis {
            Axis::Horizontal => (children_main, children_cross),
            Axis::Vertical => (children_cross, children_main),
        };

        // Fallback to children size, but respect a definite size from the
        // containing block even during intrinsic measurement: otherwise a
        // flex container with a declared height reports only its children's
        // height to intrinsic ancestors (e.g. an auto grid row), which then
        // sizes the row too short and clips/overflows the content.

        let final_width = content_width_opt.unwrap_or_else(|| {
            let pb_w = padding.left + padding.right + border.left + border.right;
            self.apply_size_constraints(
                children_width,
                &node.style.size,
                ctx,
                true,
                &node.style.box_sizing,
                pb_w,
            )
        });

        let final_height = content_height_opt.unwrap_or_else(|| {
            let pb_h = padding.top + padding.bottom + border.top + border.bottom;
            self.apply_size_constraints(
                children_height,
                &node.style.size,
                ctx,
                false,
                &node.style.box_sizing,
                pb_h,
            )
        });

        // Detect whether constraints changed size
        let relayout_needed = (Some(final_width) != content_width_opt
            || Some(final_height) != content_height_opt)
            && !intrinsic_pass;

        // Only relayout if children actually use percentage-based sizes
        // that would resolve differently with the actual containing block.
        let relayout_needed = relayout_needed
            && node
                .children
                .iter()
                .any(|c| c.node().is_some_and(|n| n.style.has_percentage_size()));

        if relayout_needed {
            // Invalidate children's layout cache so they are re-measured
            // against the new containing block on relayout (e.g. align-content
            // stretch changes the assigned cross size). Without this, stale
            // cached boxes would be reused and stretching would not apply.
            for child in &mut node.children {
                if let LayoutChild::Node(child_node) = child {
                    child_node.layout_box_cache[false as usize] = None;
                }
            }

            // Update context
            let base_ctx_for_children = InternalLayoutContext {
                containing_block_width: Some(final_width),
                containing_block_height: Some(final_height),
                available_width: None,
                parent_assigned_border_width: None,
                parent_assigned_border_height: None,
                viewport_width: ctx.viewport_width,
                viewport_height: ctx.viewport_height,
                ..Default::default()
            };

            let (new_main, new_cross) =
                self.layout_flex_children(node, axis, intrinsic_pass, &base_ctx_for_children);

            (children_width, children_height) = match axis {
                Axis::Horizontal => (new_main, new_cross),
                Axis::Vertical => (new_cross, new_main),
            };
        }

        // Create box model
        node.layout_box = LayoutBox::BlockBox(create_box_model(
            final_width,
            final_height,
            children_width,
            children_height,
            padding,
            border,
        ));

        if !intrinsic_pass {
            self.position_flex_children(node, axis, ctx);

            // --- Flex post-corrections ---
            // Expand auto-width flex items to their children's margin-box
            // width, then reposition subsequent items to eliminate overlap.
            // Only applies to Row (not RowReverse) flex containers.
            if matches!(axis, Axis::Horizontal) && node.style.flex_direction == FlexDirection::Row {
                let expanded = self.expand_auto_flex_item_widths(node);
                if expanded {
                    self.reposition_flex_items_after_expansion(node);
                }
            }
            // Expand auto-size flex containers to fit their children.
            if node.style.size.width == LengthOrAuto::Auto {
                let before_width = node
                    .layout_box
                    .iter()
                    .next()
                    .map(|m| m.content_box.width)
                    .unwrap_or(0.0);
                self.expand_auto_flex_width_to_children(node);
                let after_width = node
                    .layout_box
                    .iter()
                    .next()
                    .map(|m| m.content_box.width)
                    .unwrap_or(0.0);
                // If the container grew (e.g. shrink-to-fit wrapped around its
                // children), re-run flex child resolution so flex-grow items
                // can expand into the newly available space.
                if after_width > before_width {
                    let mut base_ctx = base_ctx_for_children.clone();
                    base_ctx.containing_block_width = Some(after_width);
                    self.layout_flex_children(node, axis, intrinsic_pass, &base_ctx);
                    self.position_flex_children(node, axis, ctx);
                }
            }
            if node.style.size.height == LengthOrAuto::Auto {
                self.expand_auto_flex_height_to_children(node);
            }
        }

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

    /// Expand auto-width flex items in a row flex container so they
    /// shrink-wrap to their children's margin-box width.
    pub(crate) fn expand_auto_flex_item_widths(&self, node: &mut LayoutNode) -> bool {
        let mut expanded = false;
        for child in &mut node.children {
            let LayoutChild::Node(child) = child else {
                continue;
            };
            if child.style.size.width != LengthOrAuto::Auto {
                continue;
            }
            let required_width = required_children_margin_box_width(child);
            if grow_auto_layout_width(child, required_width) {
                expanded = true;
            }
        }
        expanded
    }

    /// Reposition flex items on the same line after width expansion
    /// to eliminate overlap.
    pub(crate) fn reposition_flex_items_after_expansion(&self, node: &mut LayoutNode) {
        let snapshots: Vec<(f32, f32, f32)> = node
            .children
            .iter()
            .filter_map(LayoutChild::node)
            .filter(|child| !child.style.position.kind.is_out_of_flow())
            .map(|child| match child.layout_box.iter().next() {
                Some(m) => (m.border_box.x, m.border_box.width, m.border_box.y),
                None => (0.0, 0.0, 0.0),
            })
            .collect();

        let mut prev_margin_box_right = 0.0f32;
        let mut prev_y = f32::NAN;
        let mut snap_idx = 0;

        for child in &mut node.children {
            let LayoutChild::Node(child) = child else {
                continue;
            };
            if child.style.position.kind.is_out_of_flow() {
                continue;
            }
            if snap_idx >= snapshots.len() {
                break;
            }
            let (snap_x, snap_w, snap_y) = snapshots[snap_idx];
            snap_idx += 1;

            // Detect new flex line: reset when y changes.
            if !prev_y.is_nan() && (snap_y - prev_y).abs() > 1.0 {
                prev_margin_box_right = 0.0;
            }
            prev_y = snap_y;

            // On the same line, shift this item right to eliminate overlap.
            if prev_margin_box_right > 0.0 {
                let shift = (prev_margin_box_right - snap_x).max(0.0);
                if shift > 0.01 {
                    shift_layout_box_x(&mut child.layout_box, shift);
                }
            }

            // Update the right edge of this item's margin box.
            let mr = fixed_nonnegative_px(&child.style.spacing.margin_right);
            let actual_x = prev_margin_box_right.max(snap_x);
            prev_margin_box_right = actual_x + snap_w + mr;
        }
    }

    /// Expand an auto-width flex container to the widest child's
    /// margin-box width.
    pub(crate) fn expand_auto_flex_width_to_children(&self, node: &mut LayoutNode) {
        let required_width = required_children_margin_box_width(node);
        grow_auto_layout_width(node, required_width);
    }

    /// Expand an auto-height flex container to account for child bottom
    /// margins.
    pub(crate) fn expand_auto_flex_height_to_children(&self, node: &mut LayoutNode) {
        let required_height = node
            .children
            .iter()
            .filter_map(LayoutChild::node)
            .filter_map(|child| {
                child.layout_box.iter().next().map(|model| {
                    model.border_box.bottom()
                        + fixed_nonnegative_px(&child.style.spacing.margin_bottom)
                })
            })
            .fold(0.0, f32::max);
        grow_auto_layout_height(node, required_height);
    }

    /// Layout of Flex child elements
    /// Layouts flex children with flex algorithm.
    pub(crate) fn layout_flex_children(
        &self,
        node: &mut LayoutNode,
        axis: Axis,
        intrinsic_pass: bool,
        base_ctx_for_children: &InternalLayoutContext,
    ) -> (f32, f32) {
        self.layout_out_of_flow_node_children(node, base_ctx_for_children, intrinsic_pass);
        // A previous container's plan must not be reused if this pass returns
        // early (no items) or only measured intrinsically.
        self.flex_plan_ready.set(false);

        let mut flex_items = std::mem::take(&mut node.items_buf);
        flex_items.clear();
        flex_items.extend(
            LayoutItems::new(&node.children)
                .filter(|item| item_participates_in_normal_flow(&node.children, item)),
        );
        if flex_items.is_empty() {
            node.items_buf = flex_items;
            node.items_buf_ready.set(true);
            return (0.0, 0.0);
        }

        let cbm = base_ctx_for_children.containing_block_main(axis);
        let vw = self.viewport_width;

        let vh = self.viewport_height;

        let gap = axis
            .gap(&node.style)
            .resolve_with(cbm, vw, vh)
            .unwrap_or(0.0)
            .max(0.0);

        // Reuse scratch buffer to avoid per-flex-container heap allocations.
        // Take ownership of the Vec so the RefMut is released immediately,
        // preventing reentrant borrow panics in nested flex containers.
        let mut states = take_scratch(&self.flex_states);
        states.resize(flex_items.len(), FlexItemState::default());
        self.init_flex_item_states(node, axis, base_ctx_for_children, &flex_items, &mut states);

        let single_line = node.style.flex_wrap == FlexWrap::NoWrap || cbm.is_none();
        if single_line {
            self.resolve_flex_line(node, &flex_items, &mut states, gap, cbm);
            let line_cross = if node.style.flex_wrap == FlexWrap::NoWrap {
                base_ctx_for_children.containing_block_cross(axis)
            } else {
                None
            };
            let res = self.finalize_flex_children_layout(
                node,
                axis,
                base_ctx_for_children,
                intrinsic_pass,
                &flex_items,
                &states,
                line_cross,
                0.0,
            );
            // Only the no-wrap single-line path records a plan: it is the
            // path measurements showed it pays for, and keeping wrapped
            // containers on the direct computation avoids carrying a second
            // line-plan consumer for every wrap/align-content case.
            if !intrinsic_pass && node.style.flex_wrap == FlexWrap::NoWrap {
                self.store_flex_plan(
                    &states,
                    &[FlexLinePlan {
                        range: 0..states.len(),
                        cross: res.1,
                        main_total: res.0,
                    }],
                );
            }
            restore_scratch(&self.flex_states, states);
            node.items_buf = flex_items;
            node.items_buf_ready.set(true);
            return res;
        }

        let mut line_ranges = take_scratch(&self.flex_line_ranges);
        collect_flex_line_ranges_from_states_into(
            &states,
            gap,
            cbm,
            node.style.flex_wrap,
            &mut line_ranges,
        );
        let cross_gap = axis
            .cross_gap(&node.style)
            .resolve_with(base_ctx_for_children.containing_block_cross(axis), vw, vh)
            .unwrap_or(0.0)
            .max(0.0);

        let mut resolved_lines = take_scratch(&self.flex_resolved_lines);
        let mut max_main: f32 = 0.0;
        let mut total_cross: f32 = 0.0;

        for range in &line_ranges {
            let (start, end) = (range.start, range.end);
            let items = &flex_items[start..end];
            self.resolve_flex_line(node, items, &mut states[start..end], gap, cbm);
            let (main, cross) = self.finalize_flex_children_layout(
                node,
                axis,
                base_ctx_for_children,
                intrinsic_pass,
                items,
                &states[start..end],
                None,
                0.0,
            );
            max_main = max_main.max(main);
            total_cross += cross;
            resolved_lines.push(FlexLinePlan {
                range: range.clone(),
                cross,
                main_total: main,
            });
        }

        total_cross += cross_gap * resolved_lines.len().saturating_sub(1) as f32;

        if node.style.align_content == AlignContent::Stretch
            && let Some(container_cross) = base_ctx_for_children.containing_block_cross(axis)
        {
            let extra =
                (container_cross - total_cross).max(0.0) / resolved_lines.len().max(1) as f32;
            if extra > EPSILON {
                total_cross = cross_gap * resolved_lines.len().saturating_sub(1) as f32;
                for line in &mut resolved_lines {
                    let (start, end) = (line.range.start, line.range.end);
                    line.cross += extra;
                    let (main, final_cross) = self.finalize_flex_children_layout(
                        node,
                        axis,
                        base_ctx_for_children,
                        intrinsic_pass,
                        &flex_items[start..end],
                        &states[start..end],
                        Some(line.cross),
                        extra,
                    );
                    max_main = max_main.max(main);
                    line.cross = final_cross.max(line.cross);
                    line.main_total = main;
                    total_cross += line.cross;
                }
            }
        }

        restore_scratch(&self.flex_resolved_lines, resolved_lines);
        restore_scratch(&self.flex_line_ranges, line_ranges);
        restore_scratch(&self.flex_states, states);
        node.items_buf = flex_items;
        node.items_buf_ready.set(true);
        (max_main, total_cross)
    }

    /// Records the sizing pass's resolved items and lines so the positioning
    /// pass can reuse them.
    pub(crate) fn store_flex_plan(&self, states: &[FlexItemState], lines: &[FlexLinePlan]) {
        // Stored in place: `restore_scratch` clears what it is given, so
        // round-tripping the plan through it would leave an empty plan behind.
        let mut plan_states = self.flex_plan_states.borrow_mut();
        plan_states.clear();
        plan_states.extend_from_slice(states);
        let mut plan_lines = self.flex_plan_lines.borrow_mut();
        plan_lines.clear();
        plan_lines.extend_from_slice(lines);
        self.flex_plan_ready.set(true);
    }

    pub(crate) fn resolve_flex_line(
        &self,
        node: &LayoutNode,
        flex_items: &[LayoutItem],
        states: &mut [FlexItemState],
        gap: f32,
        containing_main: Option<f32>,
    ) {
        let item_len = flex_items.len();
        let mut total_grow = states
            .iter()
            .filter(|state| !state.frozen_grow)
            .map(|state| state.grow)
            .sum();
        let mut remaining = flex_remaining(containing_main, states, gap, item_len);

        loop {
            if remaining > EPSILON {
                if total_grow <= 0.0 {
                    break;
                }
                self.flex_grow_redistribution(
                    states,
                    flex_items,
                    &mut remaining,
                    item_len,
                    &mut total_grow,
                    node,
                );
                if remaining.abs() < EPSILON {
                    break;
                }
            } else if remaining < -EPSILON {
                let old_remaining = remaining;
                self.flex_shrink_redistribution(states, flex_items, &mut remaining, item_len, node);
                if (old_remaining - remaining).abs() < EPSILON {
                    break;
                }
            } else {
                break;
            }
        }
    }

    pub(crate) fn flex_children_main_total(
        &self,
        node: &mut LayoutNode,
        axis: Axis,
        ctx: &InternalLayoutContext,
        items: &[LayoutItem],
    ) -> f32 {
        let vw = self.viewport_width;
        let vh = self.viewport_height;
        items
            .iter()
            .map(|item| match *item {
                LayoutItem::Node(index) => {
                    let child = node.children[index].node().unwrap();
                    let tuple = (child.layout_box.width_box(), child.layout_box.height_box());
                    let margin = self.resolve_margin(child, ctx).unwrap_or_default();
                    let margin_main = axis.edge_main(&margin);
                    axis.tuple_main(tuple) + margin_main.0 + margin_main.1
                }
                LayoutItem::Fragments(start, end) => {
                    let range = start..end;
                    match axis {
                        Axis::Horizontal => node.children[range.clone()]
                            .iter()
                            .map(|f| f.fragment().unwrap().node.width())
                            .sum(),
                        Axis::Vertical => {
                            let line_height = resolved_fragment_line_height(
                                &node.children,
                                range.clone(),
                                node.style.line_height.resolve_with(None, vw, vh),
                            );
                            let line_count = node.children[range.clone()]
                                .iter()
                                .filter(|f| {
                                    f.fragment()
                                        .map(|fragment| fragment.node.is_line_break())
                                        .unwrap_or(false)
                                })
                                .count()
                                + 1;
                            line_height * line_count as f32
                        }
                    }
                }
                LayoutItem::Custom(index) => {
                    if let LayoutChild::Custom(child) = &mut node.children[index] {
                        if child.style().display == Display::None {
                            0.0
                        } else {
                            let measured = child
                                .layouter_mut()
                                .measure(&crate::LayoutContext::from(ctx));
                            let tuple = (measured.width, measured.height);
                            axis.tuple_main(tuple)
                        }
                    } else {
                        0.0
                    }
                }
            })
            .sum()
    }

    pub(crate) fn flex_children_cross_max(
        &self,
        node: &mut LayoutNode,
        axis: Axis,
        ctx: &InternalLayoutContext,
        items: &[LayoutItem],
    ) -> f32 {
        let vw = self.viewport_width;
        let vh = self.viewport_height;
        items.iter().fold(0.0_f32, |maximum, item| {
            let size = match *item {
                LayoutItem::Node(index) => {
                    let child = node.children[index].node().unwrap();
                    let tuple = (child.layout_box.width_box(), child.layout_box.height_box());
                    let margin = self.resolve_margin(child, ctx).unwrap_or_default();
                    let margin_cross = match axis {
                        Axis::Horizontal => margin.top + margin.bottom,
                        Axis::Vertical => margin.left + margin.right,
                    };
                    axis.tuple_cross(tuple) + margin_cross
                }
                LayoutItem::Fragments(start, end) => {
                    let range = start..end;
                    let line_height = resolved_fragment_line_height(
                        &node.children,
                        range.clone(),
                        node.style.line_height.resolve_with(None, vw, vh),
                    );
                    let line_count = node.children[range.clone()]
                        .iter()
                        .filter(|child| {
                            child
                                .fragment()
                                .is_some_and(|fragment| fragment.node.is_line_break())
                        })
                        .count()
                        + 1;
                    match axis {
                        Axis::Horizontal => line_height * line_count as f32,
                        Axis::Vertical => node.children[range.clone()]
                            .iter()
                            .map(|f| f.fragment().unwrap().node.width())
                            .sum(),
                    }
                }
                LayoutItem::Custom(index) => {
                    let object = node.children[index].custom_child().unwrap();
                    let measured = object.layouter().measure(&crate::LayoutContext::from(ctx));
                    axis.tuple_cross((measured.width, measured.height))
                }
            };
            maximum.max(size)
        })
    }

    pub(crate) fn count_main_axis_auto_margins(
        &self,
        node: &LayoutNode,
        axis: Axis,
        items: &[LayoutItem],
    ) -> usize {
        let mut count = 0usize;
        for item in items {
            if let LayoutItem::Node(index) = item
                && let crate::LayoutChild::Node(n) = &node.children[*index]
            {
                if n.style.position.kind.is_out_of_flow() {
                    continue;
                }
                let spacing = &n.style.spacing;
                match axis {
                    Axis::Horizontal => {
                        if spacing.margin_left == crate::LengthOrAuto::Auto {
                            count += 1;
                        }
                        if spacing.margin_right == crate::LengthOrAuto::Auto {
                            count += 1;
                        }
                    }
                    Axis::Vertical => {
                        if spacing.margin_top == crate::LengthOrAuto::Auto {
                            count += 1;
                        }
                        if spacing.margin_bottom == crate::LengthOrAuto::Auto {
                            count += 1;
                        }
                    }
                }
            }
        }
        count
    }

    pub(crate) fn position_flex_node_child(
        &self,
        node: &mut LayoutNode,
        axis: Axis,
        ctx: &InternalLayoutContext,
        index: usize,
        state: Option<&FlexItemState>,
        placement: &mut FlexPlacementCtx,
    ) {
        let child_node = node.children[index].node_mut().unwrap();

        // The sizing pass already resolved this item's margins; only the
        // fallback path has to consult the style.
        let resolved_margin = state
            .is_none()
            .then(|| self.resolve_margin(child_node, ctx).unwrap_or_default());
        let (margin_start_resolved, margin_end_resolved) = match state {
            Some(state) => state.main_margin,
            None => axis.edge_main(resolved_margin.as_ref().unwrap()),
        };

        let (margin_start_auto, margin_end_auto) = match state {
            Some(state) => (state.main_margin_start_auto, state.main_margin_end_auto),
            None => match axis {
                Axis::Horizontal => (
                    child_node.style.spacing.margin_left == crate::LengthOrAuto::Auto,
                    child_node.style.spacing.margin_right == crate::LengthOrAuto::Auto,
                ),
                Axis::Vertical => (
                    child_node.style.spacing.margin_top == crate::LengthOrAuto::Auto,
                    child_node.style.spacing.margin_bottom == crate::LengthOrAuto::Auto,
                ),
            },
        };

        let margin_start = if margin_start_auto {
            placement.auto_unit
        } else {
            margin_start_resolved
        };
        let margin_end = if margin_end_auto {
            placement.auto_unit
        } else {
            margin_end_resolved
        };

        let child_box_size = (
            child_node.layout_box.width_box(),
            child_node.layout_box.height_box(),
        );
        let child_main_size = axis.tuple_main(child_box_size);

        if placement.reversed {
            placement.cursor_main -= margin_end;
            placement.cursor_main -= child_main_size;
        } else {
            placement.cursor_main += margin_start;
        }

        let child_main_pos = match axis {
            Axis::Horizontal => placement.content_box.x + placement.cursor_main,
            Axis::Vertical => placement.content_box.y + placement.cursor_main,
        };

        let child_cross_size = axis.tuple_cross(child_box_size);
        let available_cross = axis.rect_cross(&placement.content_box);

        let (margin_cross_start_auto, margin_cross_end_auto) = match state {
            Some(state) => (state.cross_margin_start_auto, state.cross_margin_end_auto),
            None => (
                match axis {
                    Axis::Horizontal => {
                        child_node.style.spacing.margin_top == crate::LengthOrAuto::Auto
                    }
                    Axis::Vertical => {
                        child_node.style.spacing.margin_left == crate::LengthOrAuto::Auto
                    }
                },
                match axis {
                    Axis::Horizontal => {
                        child_node.style.spacing.margin_bottom == crate::LengthOrAuto::Auto
                    }
                    Axis::Vertical => {
                        child_node.style.spacing.margin_right == crate::LengthOrAuto::Auto
                    }
                },
            ),
        };
        let (margin_cross_start, margin_cross_end) = match state {
            Some(state) => state.cross_margin,
            None => {
                let margin = resolved_margin.as_ref().unwrap();
                match axis {
                    Axis::Horizontal => (margin.top, margin.bottom),
                    Axis::Vertical => (margin.left, margin.right),
                }
            }
        };

        let cross_offset = if margin_cross_start_auto || margin_cross_end_auto {
            let free_cross_space = (available_cross - child_cross_size).max(0.0);
            if margin_cross_start_auto && margin_cross_end_auto {
                free_cross_space / 2.0
            } else if margin_cross_start_auto {
                free_cross_space
            } else {
                0.0
            }
        } else {
            // Definite cross margins offset the item within the line and
            // reduce the space alignment distributes.
            margin_cross_start
                + resolve_align_position(
                    child_node
                        .style
                        .item_style
                        .align_self
                        .unwrap_or(node.style.align_items),
                    child_cross_size + margin_cross_start + margin_cross_end,
                    available_cross,
                )
        };

        let child_cross_pos = match axis {
            Axis::Horizontal => {
                placement.content_box.y + placement.line_cross_offset + cross_offset
            }
            Axis::Vertical => placement.content_box.x + placement.line_cross_offset + cross_offset,
        };

        let child_origin = match axis {
            Axis::Horizontal => (child_main_pos, child_cross_pos),
            Axis::Vertical => (child_cross_pos, child_main_pos),
        };

        let relative_x = child_origin.0 - placement.content_box.x;
        let relative_y = child_origin.1 - placement.content_box.y;
        child_node
            .layout_box
            .shift_with_spans(relative_x, relative_y);

        if placement.reversed {
            placement.cursor_main -= margin_start + placement.gap + placement.gap_between;
        } else {
            placement.cursor_main +=
                child_main_size + margin_end + placement.gap + placement.gap_between;
        }
    }

    pub(crate) fn position_flex_fragments(
        &self,
        node: &mut LayoutNode,
        axis: Axis,
        range: std::ops::Range<usize>,
        placement: &mut FlexPlacementCtx,
    ) {
        let vw = self.viewport_width;
        let vh = self.viewport_height;
        let line_height = resolved_fragment_line_height(
            &node.children,
            range.clone(),
            node.style.line_height.resolve_with(None, vw, vh),
        );
        let fragment_width: f32 = node.children[range.clone()]
            .iter()
            .map(|f| f.fragment().unwrap().node.width())
            .sum();
        let line_count = node.children[range.clone()]
            .iter()
            .filter(|f| {
                f.fragment()
                    .map(|fragment| fragment.node.is_line_break())
                    .unwrap_or(false)
            })
            .count()
            + 1;
        let fragment_height = line_height * line_count as f32;

        let item_main_size = match axis {
            Axis::Horizontal => fragment_width,
            Axis::Vertical => fragment_height,
        };

        let item_cross_size = match axis {
            Axis::Horizontal => fragment_height,
            Axis::Vertical => fragment_width,
        };

        let child_main_pos = if placement.reversed {
            placement.cursor_main -= item_main_size;
            match axis {
                Axis::Horizontal => placement.content_box.x + placement.cursor_main,
                Axis::Vertical => placement.content_box.y + placement.cursor_main,
            }
        } else {
            match axis {
                Axis::Horizontal => placement.content_box.x + placement.cursor_main,
                Axis::Vertical => placement.content_box.y + placement.cursor_main,
            }
        };

        let available_cross = axis.rect_cross(&placement.content_box);
        let cross_offset =
            resolve_align_position(node.style.align_items, item_cross_size, available_cross);

        let child_cross_pos = match axis {
            Axis::Horizontal => {
                placement.content_box.y + placement.line_cross_offset + cross_offset
            }
            Axis::Vertical => placement.content_box.x + placement.line_cross_offset + cross_offset,
        };

        let line_ctx = match axis {
            Axis::Horizontal => LineContext {
                end_pos: (child_main_pos, child_cross_pos),
                current_x: child_main_pos,
                margin_start: 0.0,
                margin_end: 0.0,
            },
            Axis::Vertical => LineContext {
                end_pos: (child_cross_pos, child_main_pos),
                current_x: child_cross_pos,
                margin_start: 0.0,
                margin_end: 0.0,
            },
        };

        let outbox_width = match axis {
            Axis::Horizontal => child_main_pos + item_main_size,
            Axis::Vertical => child_cross_pos + item_cross_size,
        };

        let _ = flow_fragment_range(
            &mut node.children,
            range,
            line_ctx,
            0,
            line_height,
            outbox_width,
        );

        if placement.reversed {
            placement.cursor_main -= placement.gap + placement.gap_between;
        } else {
            placement.cursor_main += item_main_size + placement.gap + placement.gap_between;
        }
    }

    pub(crate) fn position_flex_custom(
        &self,
        node: &mut LayoutNode,
        axis: Axis,
        ctx: &InternalLayoutContext,
        index: usize,
        placement: &mut FlexPlacementCtx,
    ) {
        let measured = {
            let object = node.children[index].custom_child().unwrap();
            if object.style().display == Display::None {
                return;
            }
            object.layouter().measure(&crate::LayoutContext::from(ctx))
        };
        let tuple = (measured.width, measured.height);
        let item_main_size = axis.tuple_main(tuple);
        let item_cross_size = axis.tuple_cross(tuple);

        if placement.reversed {
            placement.cursor_main -= item_main_size;
        }

        let item_main_pos = match axis {
            Axis::Horizontal => placement.content_box.x + placement.cursor_main,
            Axis::Vertical => placement.content_box.y + placement.cursor_main,
        };

        let available_cross = axis.rect_cross(&placement.content_box);
        let cross_offset =
            resolve_align_position(node.style.align_items, item_cross_size, available_cross);

        let item_cross_pos = match axis {
            Axis::Horizontal => {
                placement.content_box.y + placement.line_cross_offset + cross_offset
            }
            Axis::Vertical => placement.content_box.x + placement.line_cross_offset + cross_offset,
        };

        let (x, y) = match axis {
            Axis::Horizontal => (item_main_pos, item_cross_pos),
            Axis::Vertical => (item_cross_pos, item_main_pos),
        };
        let (box_w, box_h) = match axis {
            Axis::Horizontal => (item_main_size, item_cross_size),
            Axis::Vertical => (item_cross_size, item_main_size),
        };

        let mut box_model =
            create_box_model(box_w, box_h, box_w, box_h, Edge::default(), Edge::default());
        box_model.shift(x, y);

        if let LayoutChild::Custom(child) = &mut node.children[index] {
            child.set_result(CustomObjectResult {
                spans: Vec::new(),
                box_model,
            });
        }

        if placement.reversed {
            placement.cursor_main -= placement.gap + placement.gap_between;
        } else {
            placement.cursor_main += item_main_size + placement.gap + placement.gap_between;
        }
    }

    /// Set child positions.
    pub(crate) fn position_flex_children(
        &self,
        node: &mut LayoutNode,
        axis: Axis,
        ctx: &InternalLayoutContext,
    ) {
        if node.children.is_empty() {
            return;
        }

        let content_box = match &node.layout_box {
            LayoutBox::BlockBox(box_model) => box_model.content_box,
            _ => return,
        };

        let gap = axis
            .gap(&node.style)
            .resolve_with(
                ctx.containing_block_main(axis),
                self.viewport_width,
                self.viewport_height,
            )
            .unwrap_or(0.0)
            .max(0.0);

        let mut items = std::mem::take(&mut node.items_buf);
        // The sizing pass that just ran already collected the participating
        // children; walking every child again only repeats that check.
        if !node.items_buf_ready.replace(false) {
            items.clear();
            items.extend(
                LayoutItems::new(&node.children)
                    .filter(|item| item_participates_in_normal_flow(&node.children, item)),
            );
        }

        if items.is_empty() {
            node.items_buf = items;
            return;
        }

        let reversed_main = Axis::is_reversed(&node.style.flex_direction);

        // The sizing pass records the resolved item margins and the single
        // line's main total for no-wrap containers, so positioning reuses them
        // instead of re-resolving margins and rescanning the children.
        // Moved, not taken through `take_scratch`: the plan has to survive the
        // gap between the sizing pass that wrote it and this pass.
        let plan_states = std::mem::take(&mut *self.flex_plan_states.borrow_mut());
        let plan_lines = std::mem::take(&mut *self.flex_plan_lines.borrow_mut());
        let plan_ready = self.flex_plan_ready.replace(false);
        let plan_ok = plan_ready && plan_states.len() == items.len() && !plan_lines.is_empty();

        if node.style.flex_wrap == FlexWrap::NoWrap {
            let line_cross = axis.rect_cross(&content_box);
            // `FlexLinePlan::main_total` already includes the gaps between
            // items, so the fallback must include them too: positioning
            // consumes one total and must not count the gaps twice.
            let children_main_total = if plan_ok {
                plan_lines[0].main_total
            } else {
                self.flex_children_main_total(node, axis, ctx, &items)
                    + gap * items.len().saturating_sub(1) as f32
            };
            let line_states = plan_ok.then(|| plan_states.as_slice());
            self.position_flex_line(
                node,
                axis,
                ctx,
                content_box,
                gap,
                &items,
                line_states,
                children_main_total,
                line_cross,
                0.0,
                reversed_main,
            );
            restore_scratch(&self.flex_plan_lines, plan_lines);
            restore_scratch(&self.flex_plan_states, plan_states);
            node.items_buf = items;
            return;
        }

        let cross_gap = axis
            .cross_gap(&node.style)
            .resolve_with(
                Some(axis.rect_cross(&content_box)),
                self.viewport_width,
                self.viewport_height,
            )
            .unwrap_or(0.0)
            .max(0.0);

        // Wrapped containers recompute their lines here. The plan the sizing
        // pass keeps only describes the single line of a no-wrap container, so
        // there is nothing to reuse for them.
        let mut lines: Vec<FlexLinePlan> = Vec::new();
        let mut outer_main_sizes = take_scratch(&self.flex_outer_main_sizes);
        outer_main_sizes.reserve(items.len());
        for item in &items {
            outer_main_sizes.push(self.flex_children_main_total(
                node,
                axis,
                ctx,
                std::slice::from_ref(item),
            ));
        }

        let mut line_ranges = take_scratch(&self.flex_line_ranges);
        collect_flex_line_ranges_into(
            &outer_main_sizes,
            gap,
            Some(axis.rect_main(&content_box)),
            node.style.flex_wrap,
            &mut line_ranges,
        );
        lines.reserve(line_ranges.len());
        for range in &line_ranges {
            lines.push(FlexLinePlan {
                range: range.clone(),
                cross: self.flex_children_cross_max(node, axis, ctx, &items[range.clone()]),
                main_total: outer_main_sizes[range.clone()].iter().sum::<f32>()
                    + gap * range.len().saturating_sub(1) as f32,
            });
        }
        restore_scratch(&self.flex_line_ranges, line_ranges);
        restore_scratch(&self.flex_outer_main_sizes, outer_main_sizes);
        let cross_gaps_total = cross_gap * lines.len().saturating_sub(1) as f32;
        let mut line_cross_sizes = take_scratch(&self.flex_line_cross_sizes);
        line_cross_sizes.extend(lines.iter().map(|line| line.cross));
        let remaining_cross =
            axis.rect_cross(&content_box) - line_cross_sizes.iter().sum::<f32>() - cross_gaps_total;
        let (cross_start, cross_between, cross_stretch) =
            resolve_align_content(node.style.align_content, remaining_cross, lines.len());
        if cross_stretch > 0.0 {
            for size in &mut line_cross_sizes {
                *size += cross_stretch;
            }
        }

        let mut cross_cursor = if node.style.flex_wrap == FlexWrap::WrapReverse {
            axis.rect_cross(&content_box) - cross_start
        } else {
            cross_start
        };

        for (line_index, line) in lines.iter().enumerate() {
            let line_items = &items[line.range.clone()];
            let line_cross = line_cross_sizes[line_index];
            let line_cross_pos = if node.style.flex_wrap == FlexWrap::WrapReverse {
                cross_cursor -= line_cross;
                cross_cursor
            } else {
                cross_cursor
            };

            self.position_flex_line(
                node,
                axis,
                ctx,
                content_box,
                gap,
                line_items,
                None,
                line.main_total,
                line_cross,
                line_cross_pos,
                reversed_main,
            );

            if node.style.flex_wrap == FlexWrap::WrapReverse {
                cross_cursor -= cross_gap + cross_between;
            } else {
                cross_cursor += line_cross + cross_gap + cross_between;
            }
        }

        restore_scratch(&self.flex_line_cross_sizes, line_cross_sizes);
        restore_scratch(&self.flex_plan_lines, plan_lines);
        restore_scratch(&self.flex_plan_states, plan_states);
        node.items_buf = items;
    }

    #[allow(clippy::too_many_arguments)]
    pub(crate) fn position_flex_line(
        &self,
        node: &mut LayoutNode,
        axis: Axis,
        ctx: &InternalLayoutContext,
        content_box: Rect,
        gap: f32,
        line_items: &[LayoutItem],
        states: Option<&[FlexItemState]>,
        children_main_total: f32,
        line_cross: f32,
        line_cross_pos: f32,
        reversed_main: bool,
    ) {
        let line_box = match axis {
            Axis::Horizontal => Rect {
                x: content_box.x,
                y: content_box.y,
                width: content_box.width,
                height: line_cross,
            },
            Axis::Vertical => Rect {
                x: content_box.x,
                y: content_box.y,
                width: line_cross,
                height: content_box.height,
            },
        };

        // `children_main_total` is the sum of the items' outer main sizes and
        // the gaps between them, so do not subtract the gaps again. Doing so
        // made every `justify-content` offset start half the total gap width
        // too early, shifting centered flex items to the left.
        let remaining_space = axis.rect_main(&line_box) - children_main_total;
        let auto_margin_count = match states {
            Some(states) => states
                .iter()
                .map(|state| {
                    state.main_margin_start_auto as usize + state.main_margin_end_auto as usize
                })
                .sum(),
            None => self.count_main_axis_auto_margins(node, axis, line_items),
        };
        let has_auto_margins = auto_margin_count > 0;
        let auto_unit = if has_auto_margins {
            remaining_space.max(0.0) / auto_margin_count as f32
        } else {
            0.0
        };
        let (start_offset, gap_between) = if has_auto_margins {
            (0.0, 0.0)
        } else {
            resolve_justify_content(
                node.style.justify_content,
                remaining_space,
                line_items.len(),
            )
        };
        let use_reversed_alg =
            reversed_main && !matches!(node.style.justify_content, JustifyContent::End);
        let cursor_main = if use_reversed_alg {
            axis.rect_main(&line_box) - start_offset
        } else if reversed_main {
            0.0
        } else {
            start_offset
        };
        let mut placement = FlexPlacementCtx {
            content_box: line_box,
            line_cross_offset: line_cross_pos,
            cursor_main,
            auto_unit,
            gap_between,
            gap,
            reversed: use_reversed_alg,
        };

        for (item_index, item) in line_items.iter().cloned().enumerate() {
            match item {
                LayoutItem::Node(index) => self.position_flex_node_child(
                    node,
                    axis,
                    ctx,
                    index,
                    states.and_then(|states| states.get(item_index)),
                    &mut placement,
                ),
                LayoutItem::Fragments(start, end) => {
                    let range = start..end;
                    self.position_flex_fragments(node, axis, range, &mut placement)
                }
                LayoutItem::Custom(index) => {
                    self.position_flex_custom(node, axis, ctx, index, &mut placement)
                }
            }
        }
    }

    pub(crate) fn init_flex_item_states(
        &self,
        node: &mut LayoutNode,
        axis: Axis,
        base_ctx_for_children: &InternalLayoutContext,
        flex_items: &[LayoutItem],
        states: &mut [FlexItemState],
    ) -> f32 {
        let cbm = base_ctx_for_children.containing_block_main(axis);
        let cbc = base_ctx_for_children.containing_block_cross(axis);
        let vw = self.viewport_width;
        let vh = self.viewport_height;
        let mut total_grow = 0.0;

        let base_ctx_for_children_align_items = node.style.align_items;

        for (item, state) in flex_items.iter().zip(states.iter_mut()) {
            match *item {
                LayoutItem::Node(index) => {
                    let ctx = base_ctx_for_children;
                    let node = node.children.get_mut(index).unwrap().node_mut().unwrap();

                    // One memoized resolution serves padding, border and
                    // margin; asking for each separately would rebuild and
                    // compare the same key three times per item.
                    let spacing = self.resolve_spacing(node, ctx);
                    let padding = spacing.padding;
                    state.main_padding = axis.edge_main(&padding);

                    let border = spacing.border;
                    state.main_border = axis.edge_main(&border);

                    let margin = spacing.margin.unwrap_or_default();
                    state.main_margin = axis.edge_main(&margin);
                    let (main_start_auto, main_end_auto) = match axis {
                        Axis::Horizontal => (
                            node.style.spacing.margin_left == LengthOrAuto::Auto,
                            node.style.spacing.margin_right == LengthOrAuto::Auto,
                        ),
                        Axis::Vertical => (
                            node.style.spacing.margin_top == LengthOrAuto::Auto,
                            node.style.spacing.margin_bottom == LengthOrAuto::Auto,
                        ),
                    };
                    state.main_margin_start_auto = main_start_auto;
                    state.main_margin_end_auto = main_end_auto;
                    state.cross_margin = match axis {
                        Axis::Horizontal => (margin.top, margin.bottom),
                        Axis::Vertical => (margin.left, margin.right),
                    };
                    state.cross_margin_start_auto =
                        axis.margin_cross_start(&node.style.spacing) == &LengthOrAuto::Auto;
                    state.cross_margin_end_auto =
                        axis.margin_cross_end(&node.style.spacing) == &LengthOrAuto::Auto;

                    state.main_min = axis.min_main(&node.style.size).resolve_with(cbm, vw, vh);
                    state.main_max = axis.max_main(&node.style.size).resolve_with(cbm, vw, vh);

                    let basis = node.style.item_style.flex_basis.resolve_with(cbm, vw, vh);

                    // A stretched item is laid out at the line's cross size
                    // anyway, so measuring it against that size up front keeps
                    // the measurement from recursing into the subtree with an
                    // indefinite cross size.
                    let assigned_cross = cbc.and_then(|cross| {
                        let aligned = node
                            .style
                            .item_style
                            .align_self
                            .unwrap_or(base_ctx_for_children_align_items);
                        if aligned != AlignItems::Stretch
                            || axis.size_cross(&node.style.size) != &LengthOrAuto::Auto
                        {
                            return None;
                        }
                        let start = axis
                            .margin_cross_start(&node.style.spacing)
                            .resolve_with(cbc, vw, vh)?;
                        let end = axis
                            .margin_cross_end(&node.style.spacing)
                            .resolve_with(cbc, vw, vh)?;
                        Some((cross - start - end).max(0.0))
                    });
                    let measured_ctx = InternalLayoutContext {
                        space: base_ctx_for_children.space.clone(),
                        parent_assigned_border_width: match axis {
                            Axis::Horizontal => None,
                            Axis::Vertical => assigned_cross,
                        },
                        parent_assigned_border_height: match axis {
                            Axis::Horizontal => assigned_cross,
                            Axis::Vertical => None,
                        },
                        ..*base_ctx_for_children
                    };

                    let base_content_main = match basis {
                        Some(v) => {
                            let v = resolve_content_size_with_box_sizing(
                                &node.style.box_sizing,
                                v,
                                state.main_padding,
                                state.main_border,
                            );

                            // With an indefinite main-axis containing size, measure the item's content
                            // before flexing and use the larger of flex-basis and content size.
                            // This prevents nested growing flex items from collapsing below their
                            // content's required size.
                            if cbm.is_none() && node.style.item_style.flex_grow > 0.0 {
                                let content_size = self.measure_flex_content(
                                    node,
                                    &Self::indefinite_main_ctx(measured_ctx.clone(), axis),
                                );
                                let content_main = axis.tuple_main(content_size);
                                v.max(content_main)
                            } else {
                                v
                            }
                        }
                        None => {
                            let explicit = axis
                                .size_main(&node.style.size)
                                .resolve_with(cbm, vw, vh)
                                .map(|s| {
                                    resolve_content_size_with_box_sizing(
                                        &node.style.box_sizing,
                                        s,
                                        state.main_padding,
                                        state.main_border,
                                    )
                                });

                            match explicit {
                                None => {
                                    let content_size = self.measure_flex_content(
                                        node,
                                        &Self::indefinite_main_ctx(measured_ctx, axis),
                                    );
                                    axis.tuple_main(content_size)
                                }
                                Some(v) => v,
                            }
                        }
                    };

                    if !state.frozen_grow {
                        total_grow += node.style.item_style.flex_grow;
                        if node.style.item_style.flex_grow == 0.0 {
                            state.frozen_grow = true;
                        }
                    }

                    if node.style.item_style.flex_shrink == 0.0 {
                        state.frozen_shrink = true;
                    }

                    state.main_size = base_content_main;
                    state.grow = node.style.item_style.flex_grow;
                    state.shrink = node.style.item_style.flex_shrink;
                }
                LayoutItem::Fragments(start, end) => {
                    let range = start..end;
                    let line_height = resolved_fragment_line_height(
                        &node.children,
                        range.clone(),
                        node.style.line_height.resolve_with(None, vw, vh),
                    );
                    let (fragment_width, fragment_height, _) = flow_fragment_range(
                        &mut node.children,
                        range.clone(),
                        EMPTY_LINE_CONTEXT,
                        0,
                        line_height,
                        base_ctx_for_children.containing_block_width.unwrap_or(vw),
                    );

                    state.main_size = match axis {
                        Axis::Horizontal => fragment_width,
                        Axis::Vertical => fragment_height,
                    };
                }
                LayoutItem::Custom(index) => {
                    if let LayoutChild::Custom(child) = &mut node.children[index] {
                        if child.style().display == Display::None {
                            state.main_size = 0.0;
                        } else {
                            let measured = child
                                .layouter_mut()
                                .measure(&crate::LayoutContext::from(base_ctx_for_children));
                            let tuple = (measured.width, measured.height);
                            state.main_size = axis.tuple_main(tuple);
                        }
                    }
                }
            }
        }

        total_grow
    }

    /// Returns a measurement context whose main-axis containing block is
    /// indefinite, so that `flex-basis: auto` with `width: auto` is measured
    /// from the item's content instead of being stretched to the containing
    /// block's main size.
    pub(crate) fn indefinite_main_ctx(
        ctx: InternalLayoutContext,
        axis: Axis,
    ) -> InternalLayoutContext {
        match axis {
            Axis::Horizontal => InternalLayoutContext {
                containing_block_width: None,
                available_width: None,
                ..ctx
            },
            Axis::Vertical => InternalLayoutContext {
                containing_block_height: None,
                ..ctx
            },
        }
    }

    pub(crate) fn measure_flex_content(
        &self,
        node: &mut LayoutNode,
        ctx: &InternalLayoutContext,
    ) -> (f32, f32) {
        // A leaf has no recursive work to save; avoid a map lookup/allocation.
        if node.children.is_empty() {
            let _ = self.layout_node(node, ctx, EMPTY_LINE_CONTEXT, true);
            return layout_box_content_box(&node.layout_box).size();
        }
        let key = (
            node as *const LayoutNode as usize,
            crate::cache::make_layout_key(ctx, self),
            node.style_version(),
        );
        if let Some(size) = self.flex_measurements.borrow().get(&key).copied() {
            return size;
        }
        let _ = self.layout_node(node, ctx, EMPTY_LINE_CONTEXT, true);
        let size = layout_box_content_box(&node.layout_box).size();
        self.flex_measurements.borrow_mut().insert(key, size);
        size
    }

    pub(crate) fn flex_grow_redistribution(
        &self,
        states: &mut [FlexItemState],
        flex_items: &[LayoutItem],
        remaining: &mut f32,
        item_len: usize,
        total_grow: &mut f32,
        node: &LayoutNode,
    ) {
        let mut used = 0.0;

        for i in 0..item_len {
            if states[i].frozen_grow {
                continue;
            }

            let item = &flex_items[i];
            let grow = states[i].grow;
            let delta = *remaining * (grow / *total_grow);
            let min = states[i].main_min;
            let max = states[i].main_max;
            let old_size = states[i].main_size;

            let clamped_content = clamp_flex_main_size(
                old_size,
                delta,
                min,
                max,
                flex_padding_border(&states[i]),
                flex_item_box_sizing(item, node),
            );

            let actual = clamped_content - old_size;
            states[i].main_size = clamped_content;
            used += actual;

            if (old_size + delta - clamped_content).abs() > EPSILON {
                states[i].frozen_grow = true;
                *total_grow -= grow;
            }
        }

        *remaining -= used;
    }

    pub(crate) fn flex_shrink_redistribution(
        &self,
        states: &mut [FlexItemState],
        flex_items: &[LayoutItem],
        remaining: &mut f32,
        item_len: usize,
        node: &LayoutNode,
    ) {
        let mut total_shrink_factor = 0.0;

        for state in &mut *states {
            if state.frozen_shrink {
                continue;
            }
            total_shrink_factor += state.shrink * state.main_size;
        }

        if total_shrink_factor <= 0.0 {
            return;
        }

        let mut used = 0.0;

        for i in 0..item_len {
            if states[i].frozen_shrink {
                continue;
            }

            let item = &flex_items[i];
            let shrink = states[i].shrink;
            let basis = states[i].main_size;
            let ratio = (shrink * basis) / total_shrink_factor;
            let delta = *remaining * ratio;
            let new_size = states[i].main_size + delta;
            let min = states[i].main_min;
            let max = states[i].main_max;
            let old_size = states[i].main_size;

            let clamped_content = clamp_flex_main_size(
                old_size,
                delta,
                min,
                max,
                flex_padding_border(&states[i]),
                flex_item_box_sizing(item, node),
            );

            let actual = clamped_content - old_size;
            states[i].main_size = clamped_content;
            used += actual;

            if (clamped_content - new_size).abs() > EPSILON {
                states[i].frozen_shrink = true;
            }
        }

        *remaining -= used;
    }

    #[allow(clippy::too_many_arguments)]
    pub(crate) fn finalize_flex_children_layout(
        &self,
        node: &mut LayoutNode,
        axis: Axis,
        base_ctx_for_children: &InternalLayoutContext,
        intrinsic_pass: bool,
        flex_items: &[LayoutItem],
        states: &[FlexItemState],
        line_cross_size: Option<f32>,
        cross_stretch: f32,
    ) -> (f32, f32) {
        let vw = self.viewport_width;
        let vh = self.viewport_height;
        let gap = axis
            .gap(&node.style)
            .resolve_with(base_ctx_for_children.containing_block_main(axis), vw, vh)
            .unwrap_or(0.0)
            .max(0.0);
        let gaps = gap * flex_items.len().saturating_sub(1) as f32;
        let mut total_border_main: f32 = 0.0;
        let mut max_cross: f32 = 0.0;

        // On the final pass, invalidate children's layout cache only when
        // align-content stretch actually changed the assigned cross size.
        // Without invalidation, stale cached boxes would be reused and
        // stretching would not apply. When cross_stretch is 0 (e.g.
        // align-content: Start), children can safely reuse their cached
        // layout boxes.
        // Only this line's items need it: walking every child of the container
        // would repeat the same scan once per line, which is quadratic for a
        // wrapped container.
        if !intrinsic_pass && cross_stretch > EPSILON {
            for item in flex_items {
                if let LayoutItem::Node(index) = *item
                    && let LayoutChild::Node(child_node) = &mut node.children[index]
                {
                    child_node.layout_box_cache[false as usize] = None;
                }
            }
        }

        for (item, state) in flex_items.iter().zip(states) {
            match *item {
                LayoutItem::Node(index) => {
                    let child = node.children.get_mut(index).unwrap().node_mut().unwrap();

                    let stretched_cross = self.compute_stretched_cross(
                        child,
                        axis,
                        line_cross_size,
                        &node.style,
                        state.cross_margin_start_auto,
                        state.cross_margin_end_auto,
                        state.cross_margin,
                    );

                    let (parent_assigned_border_width, parent_assigned_border_height) = {
                        let main_bargin_box = state.main_size
                            + state.main_padding.0
                            + state.main_padding.1
                            + state.main_border.0
                            + state.main_border.1;
                        match axis {
                            Axis::Horizontal => (Some(main_bargin_box), stretched_cross),
                            Axis::Vertical => (stretched_cross, Some(main_bargin_box)),
                        }
                    };

                    let mut ctx_for_child: InternalLayoutContext = InternalLayoutContext {
                        parent_assigned_border_width,
                        parent_assigned_border_height,
                        space: None,
                        ..*base_ctx_for_children
                    };
                    ctx_for_child.containing_block_width =
                        if matches!(axis, Axis::Horizontal) && line_cross_size.is_none() {
                            Some(state.main_size)
                        } else {
                            base_ctx_for_children.containing_block_width
                        };
                    ctx_for_child.containing_block_height =
                        if matches!(axis, Axis::Vertical) && line_cross_size.is_none() {
                            Some(state.main_size)
                        } else {
                            base_ctx_for_children.containing_block_height
                        };

                    let _ =
                        self.layout_node(child, &ctx_for_child, EMPTY_LINE_CONTEXT, intrinsic_pass);

                    let (main_margin_start, main_margin_end) = state.main_margin;
                    let cross_margin = state.cross_margin.0 + state.cross_margin.1;
                    let tuple = (child.layout_box.width_box(), child.layout_box.height_box());
                    total_border_main +=
                        axis.tuple_main(tuple) + main_margin_start + main_margin_end;
                    max_cross = max_cross.max(axis.tuple_cross(tuple) + cross_margin);
                }
                LayoutItem::Fragments(start, end) => {
                    let range = start..end;
                    let line_height = resolved_fragment_line_height(
                        &node.children,
                        range.clone(),
                        node.style.line_height.resolve_with(None, vw, vh),
                    );
                    let (fragment_width, fragment_height, _) = flow_fragment_range(
                        &mut node.children,
                        range.clone(),
                        EMPTY_LINE_CONTEXT,
                        0,
                        line_height,
                        base_ctx_for_children.containing_block_width.unwrap_or(vw),
                    );

                    total_border_main += axis.tuple_main((fragment_width, fragment_height));
                    max_cross = max_cross.max(axis.tuple_cross((fragment_width, fragment_height)));
                }
                LayoutItem::Custom(index) => {
                    let object = node
                        .children
                        .get_mut(index)
                        .unwrap()
                        .custom_child()
                        .unwrap();
                    if object.style().display == Display::None {
                        continue;
                    }
                    let measured = object
                        .layouter()
                        .measure(&crate::LayoutContext::from(base_ctx_for_children));
                    let tuple = (measured.width, measured.height);
                    total_border_main += axis.tuple_main(tuple);
                    max_cross = max_cross.max(axis.tuple_cross(tuple));
                }
            }
        }

        (total_border_main + gaps, max_cross)
    }

    pub(crate) fn compute_stretched_cross(
        &self,
        child: &LayoutNode,
        axis: Axis,
        cbc: Option<f32>,
        parent_style: &Style,
        cross_margin_start_auto: bool,
        cross_margin_end_auto: bool,
        cross_margin: (f32, f32),
    ) -> Option<f32> {
        let is_auto_margin = cross_margin_start_auto || cross_margin_end_auto;

        let align = child
            .style
            .item_style
            .align_self
            .unwrap_or(parent_style.align_items);

        let is_auto_cross = axis.size_cross(&child.style.size) == &LengthOrAuto::Auto;

        if !is_auto_margin && matches!(align, AlignItems::Stretch) && is_auto_cross {
            cbc.map(|v| v - cross_margin.0 - cross_margin.1)
        } else {
            None
        }
    }

    /// Lays out inline fragments, wrapping and breaking lines.
    ///
    /// `line_used` is the height already taken by other inline-level content on
    /// the current line (an atomic inline-block, for instance). A line box is
    /// as tall as its tallest inline content (CSS 2.1 §10.8), so a line break
    /// advances past both `line_height` and `line_used`.
    pub(crate) fn flow_fragments(
        fragments: &mut Vec<&mut FragmentNode>,
        line_ctx: LineContext,
        line_index: usize,
        line_height: f32,
        line_used: f32,
        _outbox_width: f32,
        space: &FloatSpaceState,
    ) -> (Vec<LineSpan>, LineContext, usize) {
        let mut line_used = line_used;
        let mut cursor_x = line_ctx.end_pos.0;
        let mut cursor_y = line_ctx.end_pos.1;

        let mut current_x = line_ctx.current_x;

        let mut line_index = line_index;

        let mut if_first_of_line = true;

        // Line-wrap against floats: each line is confined to the horizontal
        // span its vertical position leaves free (`line_origin`..`line_end`),
        // rather than the full `outbox_width`. `line_origin` is the local x
        // where the current line visually begins; `line_start_x` is the flat
        // (accumulated) coordinate used for span extents.
        let (line_origin_start, line_end_first) = space.avail_at(cursor_y);
        let mut line_origin = line_origin_start;
        let mut line_end = line_end_first;
        current_x = current_x.max(line_origin);
        cursor_x = cursor_x.max(line_origin);
        let mut line_start_x = current_x;
        let mut visual_line_start_x = cursor_x;

        let mut line_span_buf = Vec::new();

        for fragment_node in fragments {
            match fragment_node.node {
                ItemFragment::LineBreak => {
                    let span = LineSpan {
                        x_range: line_start_x..current_x,
                        line_pos: (visual_line_start_x, cursor_y),
                        line_index,
                    };

                    if line_span_buf.is_empty() {
                        line_span_buf.push(span);
                    } else {
                        push_or_merge_line_span(&mut line_span_buf, span);
                    }

                    fragment_node.placement = Placement {
                        offset: (cursor_x, cursor_y),
                        line_index,
                    };

                    cursor_y += line_height.max(line_used);
                    line_used = 0.0;
                    line_index += 1;
                    let (start, end) = space.avail_at(cursor_y);
                    line_origin = start;
                    cursor_x = start;
                    current_x = start;
                    line_start_x = start;
                    visual_line_start_x = start;
                    line_end = end;
                    if_first_of_line = true;
                }

                ItemFragment::Fragment(fragment_item) => {
                    // Wrap if fragment doesn't fit the line's float-free span
                    // and the line isn't physically empty (cursor_x > line_origin
                    // catches inline child mid-line after previous siblings).
                    if cursor_x + fragment_item.width > line_end
                        && (!if_first_of_line || cursor_x > line_origin)
                    {
                        if line_start_x != current_x {
                            push_or_merge_line_span(
                                &mut line_span_buf,
                                LineSpan {
                                    x_range: line_start_x..current_x,
                                    line_pos: (visual_line_start_x, cursor_y),
                                    line_index,
                                },
                            );
                        }

                        cursor_y += line_height.max(line_used);
                        line_used = 0.0;
                        line_index += 1;
                        let (start, end) = space.avail_at(cursor_y);
                        line_origin = start;
                        cursor_x = start;
                        current_x = start;
                        line_start_x = start;
                        visual_line_start_x = start;
                        line_end = end;
                    }

                    fragment_node.placement = Placement {
                        offset: (cursor_x, cursor_y),
                        line_index,
                    };

                    cursor_x += fragment_item.width;
                    current_x += fragment_item.width;
                    line_used = line_used.max(fragment_item.height);
                    if_first_of_line = false;
                }
            }
        }

        if !if_first_of_line {
            push_or_merge_line_span(
                &mut line_span_buf,
                LineSpan {
                    x_range: line_start_x..current_x,
                    line_pos: (visual_line_start_x, cursor_y),
                    line_index,
                },
            );
        }

        (
            line_span_buf,
            LineContext {
                end_pos: (cursor_x, cursor_y),
                current_x,
                margin_start: 0.0,
                margin_end: 0.0,
            },
            line_index,
        )
    }
}

pub(crate) fn flex_state_outer_main_size(state: &FlexItemState) -> f32 {
    state.main_size
        + state.main_padding.0
        + state.main_padding.1
        + state.main_border.0
        + state.main_border.1
        + state.main_margin.0
        + state.main_margin.1
}

pub(crate) fn collect_flex_line_ranges_into(
    outer_main_sizes: &[f32],
    gap: f32,
    available_main: Option<f32>,
    flex_wrap: FlexWrap,
    lines: &mut Vec<std::ops::Range<usize>>,
) {
    lines.clear();
    if outer_main_sizes.is_empty() {
        return;
    }
    let Some(available_main) = available_main else {
        lines.push(0..outer_main_sizes.len());
        return;
    };
    if flex_wrap == FlexWrap::NoWrap {
        lines.push(0..outer_main_sizes.len());
        return;
    }

    let mut start = 0;
    let mut used = 0.0;
    for (index, size) in outer_main_sizes.iter().copied().enumerate() {
        let candidate = if index == start {
            size
        } else {
            used + gap + size
        };
        if index > start && candidate > available_main + EPSILON {
            lines.push(start..index);
            start = index;
            used = size;
        } else {
            used = candidate;
        }
    }
    lines.push(start..outer_main_sizes.len());
}

pub(crate) fn collect_flex_line_ranges_from_states_into(
    states: &[FlexItemState],
    gap: f32,
    available_main: Option<f32>,
    flex_wrap: FlexWrap,
    lines: &mut Vec<std::ops::Range<usize>>,
) {
    lines.clear();
    if states.is_empty() {
        return;
    }
    let Some(available_main) = available_main else {
        lines.push(0..states.len());
        return;
    };
    if flex_wrap == FlexWrap::NoWrap {
        lines.push(0..states.len());
        return;
    }

    let mut start = 0;
    let mut used = 0.0;
    for (index, state) in states.iter().enumerate() {
        let size = flex_state_outer_main_size(state);
        let candidate = if index == start {
            size
        } else {
            used + gap + size
        };
        if index > start && candidate > available_main + EPSILON {
            lines.push(start..index);
            start = index;
            used = size;
        } else {
            used = candidate;
        }
    }
    lines.push(start..states.len());
}

pub(crate) fn flex_remaining(
    cbm: Option<f32>,
    states: &[FlexItemState],
    gap: f32,
    item_len: usize,
) -> f32 {
    let total_base_main: f32 = states.iter().map(|i| i.main_size).sum();
    let total_main_padding: f32 = states
        .iter()
        .map(|i| i.main_padding.0 + i.main_padding.1)
        .sum();
    let total_main_border: f32 = states
        .iter()
        .map(|i| i.main_border.0 + i.main_border.1)
        .sum();
    let total_main_margin: f32 = states
        .iter()
        .map(|i| i.main_margin.0 + i.main_margin.1)
        .sum();
    let gaps = gap * item_len.saturating_sub(1) as f32;
    cbm.map(|m| {
        m - (total_base_main + gaps + total_main_padding + total_main_border + total_main_margin)
    })
    .unwrap_or(0.0)
}

pub(crate) fn flex_item_box_sizing(item: &LayoutItem, node: &LayoutNode) -> Option<BoxSizing> {
    if let LayoutItem::Node(index) = item {
        Some(node.children[*index].node().unwrap().style.box_sizing)
    } else {
        None
    }
}

pub(crate) fn flex_padding_border(state: &FlexItemState) -> f32 {
    state.main_padding.0 + state.main_padding.1 + state.main_border.0 + state.main_border.1
}
