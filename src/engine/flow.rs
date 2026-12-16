use super::*;
use crate::engine::box_model::{create_box_model, resolve_align_content, resolve_flow_margin_auto};
use crate::engine::float::{FloatBox, FloatSpaceState};
use crate::engine::types::{
    EMPTY_LINE_CONTEXT, FlowAccum, FlowCursor, FlowState, InternalLayoutContext, LayoutItem,
    LineContext,
};
use crate::{
    AlignContent, AutoSizeBehavior, BoxModel, BoxSizing, CustomObjectResult, Display, Edge,
    EdgeOption, InlineBox, InnerDisplay, LayoutBox, LayoutChild, LayoutNode, LengthOrAuto,
    LineSpan, OuterDisplay, Rect,
};
use std::rc::Rc;

impl LayoutEngine {
    /// TODO:
    /// Optimize for layout contexts.
    /// - Avoid allocate unnecessary.
    ///
    /// Fixes child height calculation.
    /// - Needs to account for the line layout algorithm.
    pub(crate) fn layout_flow(
        &self,
        node: &mut LayoutNode,
        ctx: &InternalLayoutContext,
        line_ctx: LineContext,
        content_size_opt: (Option<f32>, Option<f32>),
        border: Edge,
        padding: Edge,
        intrinsic_pass: bool,
    ) -> LineContext {
        let (mut content_width_opt, content_height_opt) = content_size_opt;

        let LineContext {
            end_pos: (_, end_y),
            current_x: parent_current_x,
            ..
        } = line_ctx;

        let line_height = node
            .style
            .line_height
            .resolve_with(None, self.viewport_width, self.viewport_height)
            .unwrap_or_default();

        // Auto-width inline formatting contexts (inline-block / flow-root) are
        // shrink-to-fit. CSS 2.1 §10.3.9 defines the used width as:
        //
        //     min(max(preferred minimum width, available width), preferred width)
        //
        // Measure the intrinsic widths before laying out the contents so the
        // inner flow is laid out against the final width from the start. The
        // previous approach re-ran the flow with the previously laid-out
        // content width, which does not converge for centered/right-aligned
        // content and can leave child boxes sized against an indefinite
        // containing block.
        let shrink_to_fit = node.style.display.outer() == Some(OuterDisplay::Inline)
            && node.style.display.inner() == Some(InnerDisplay::FlowRoot)
            && content_width_opt.is_none();

        if shrink_to_fit {
            let pb_w = padding.left + padding.right + border.left + border.right;
            let available_content = ctx.available_width.map(|width| (width - pb_w).max(0.0));
            let intrinsic = self.measure_flow_intrinsic_width(node, ctx);
            let preferred_min = intrinsic.min.max(0.0);
            let preferred = intrinsic.max.max(0.0);
            let used = match available_content {
                Some(available) => preferred.min(preferred_min.max(available)),
                None => preferred,
            };
            content_width_opt = Some(self.apply_size_constraints(
                used,
                &node.style.size,
                ctx,
                true,
                &node.style.box_sizing,
                pb_w,
            ));
        }

        let effective_available = ctx.available_width;
        let outbox_width = content_width_opt
            .or(effective_available)
            .or(ctx.containing_block_width)
            .unwrap_or(self.viewport_width);

        let state = {
            // The flow's block formatting context for floats. A `flow-root`
            // (including floats, which are blockified to flow-root) and any
            // out-of-flow box begin a fresh float list; plain `display: flow`
            // containers share the list of their parent formatting context
            // (whose `origin` was pointed at this flow before descending).
            let fresh_bfc = node.style.display.inner() == Some(InnerDisplay::FlowRoot)
                || node.style.position.kind.is_out_of_flow();
            let flow_space = match ctx.space.as_ref().filter(|_| !fresh_bfc) {
                Some(parent) => FloatSpaceState {
                    floats: parent.floats.as_ref().map(Rc::clone),
                    origin: parent.origin,
                    line_width: outbox_width,
                },
                None if self.has_floats => FloatSpaceState::fresh(outbox_width),
                None => FloatSpaceState::empty(outbox_width),
            };

            let base_ctx_for_child = InternalLayoutContext {
                containing_block_width: content_width_opt.or(ctx.containing_block_width),
                containing_block_height: content_height_opt,
                available_width: content_width_opt.or(effective_available),
                parent_assigned_border_width: None,
                parent_assigned_border_height: None,
                space: Some(flow_space.clone()),
                viewport_width: ctx.viewport_width,
                viewport_height: ctx.viewport_height,
                ..Default::default()
            };

            let mut state = FlowState {
                cursor: FlowCursor {
                    // An inline-level flow root (inline-block) establishes a new
                    // formatting context whose contents are laid out relative to
                    // its own content box, not relative to the position of the
                    // parent's line. Starting the cursor at the parent's line
                    // position would turn that position (a coordinate) into a
                    // width — e.g. `available_inline_size = outbox_width -
                    // cursor.x` would go negative and text would wrap every
                    // cluster. The absolute position is still carried by
                    // `start_x` (used for the atomic span's `line_pos`), and the
                    // parent re-applies its own line position when shifting the
                    // child box and its spans.
                    x: if node.style.display.inner() == Some(InnerDisplay::FlowRoot) {
                        0.0
                    } else {
                        line_ctx.end_pos.0
                    },
                    y: end_y,
                    current_x: 0.0,
                    line_index: 0,
                },
                accum: FlowAccum {
                    prev_child_margin: 0.0,
                    first_child_margin: 0.0,
                    pending_advance: 0.0,
                    line_empty: true,
                    children_width: 0.0,
                    children_height: 0.0,
                    max_inline_line_height: line_height,
                    first_block_child_processed: false,
                    line_span_buf: Vec::new(),
                },
                padding,
                border,
                start_x: line_ctx.end_pos.0,
                end_y,
                parent_current_x,
                content_width_opt,
                tightened_available: None,
                intrinsic_pass,
                // Only InnerDisplay::Flow collapses margins.
                // FlowRoot (flow-root / inline-block) establishes a new
                // Block Formatting Context, which isolates margin collapsing.
                collapse_margins: node.style.display.inner() == Some(InnerDisplay::Flow),
            };

            let mut items = std::mem::take(&mut node.items_buf);
            items.extend(LayoutItems::new(&node.children));
            for item in items.drain(..) {
                match item {
                    LayoutItem::Fragments(start, end) => {
                        let range = start..end;
                        self.process_flow_fragment_item(
                            node,
                            range,
                            outbox_width,
                            line_height,
                            &flow_space,
                            &mut state,
                        )
                    }
                    LayoutItem::Node(i) => self.process_flow_node_item(
                        node,
                        i,
                        ctx,
                        &base_ctx_for_child,
                        &flow_space,
                        &mut state,
                    ),
                    LayoutItem::Custom(i) => {
                        match node.children[i]
                            .custom_child()
                            .unwrap()
                            .style()
                            .display
                            .outer()
                        {
                            Some(OuterDisplay::Inline) => {
                                state.begin_inline_line();
                                let mut ctx_for_child =
                                    crate::LayoutContext::from(&base_ctx_for_child);
                                let cursor_pos = state.cursor.pos();
                                let (line_start, line_end) = flow_space.avail_at(cursor_pos.1);
                                let start_pos = (cursor_pos.0.max(line_start), cursor_pos.1);
                                ctx_for_child.start_pos = start_pos;
                                ctx_for_child.available_inline_size =
                                    (line_end - start_pos.0).max(0.0);
                                ctx_for_child.float_space = Some(flow_space.avoider_with_origin((
                                    flow_space.origin.0,
                                    flow_space.origin.1 + cursor_pos.1,
                                )));
                                ctx_for_child.line_height = line_height;
                                self.process_flow_custom_item(
                                    node,
                                    i,
                                    &ctx_for_child,
                                    outbox_width,
                                    &mut state,
                                );
                                state.accum.line_empty = false;
                            }
                            Some(OuterDisplay::Block) => {
                                let mut ctx_for_child =
                                    crate::LayoutContext::from(&base_ctx_for_child);
                                let child_position_y = state.cursor.y + state.accum.pending_advance;
                                ctx_for_child.float_space = Some(flow_space.avoider_with_origin((
                                    flow_space.origin.0,
                                    flow_space.origin.1 + child_position_y,
                                )));
                                self.process_flow_custom_block_item(
                                    node,
                                    i,
                                    &ctx_for_child,
                                    &mut state,
                                );
                            }
                            None => {}
                        }
                    }
                }
            }
            node.items_buf = items;

            state
        };

        self.finalize_flow_box(node, ctx, content_width_opt, content_height_opt, state)
    }

    pub(crate) fn process_flow_fragment_item(
        &self,
        node: &mut LayoutNode,
        range: std::ops::Range<usize>,
        outbox_width: f32,
        line_height: f32,
        space: &FloatSpaceState,
        state: &mut FlowState,
    ) {
        let mut fragment_node_buffer = node.children[range.clone()]
            .iter_mut()
            .filter_map(|c| match c {
                LayoutChild::Fragment(f) => Some(f),
                _ => None,
            })
            .collect();

        state.begin_inline_line();
        let line_ctx_for_child = state.cursor.line_ctx();

        let (line_spans, updated_line_ctx, updated_line_index) = Self::flow_fragments(
            &mut fragment_node_buffer,
            line_ctx_for_child,
            state.cursor.line_index,
            line_height,
            state.accum.pending_advance,
            outbox_width,
            space,
        );

        let had_line_spans = !line_spans.is_empty();

        if had_line_spans {
            let max_span_width = line_spans
                .iter()
                .map(|s| s.width())
                .filter(|w| !w.is_nan())
                .max_by(f32::total_cmp)
                .unwrap_or(0.0);
            state.accum.children_width = state.accum.children_width.max(max_span_width);
            // `updated_line_ctx.end_pos.1` only advances past a line's strut when
            // that line ends with a wrap/line-break, so add the strut once here
            // to cover the final line's height (CSS 2.1 §10.8).
            state.accum.children_height = state
                .accum
                .children_height
                .max(updated_line_ctx.end_pos.1 + state.accum.max_inline_line_height);
        }

        state.cursor.update_from(&updated_line_ctx);
        state.cursor.line_index = updated_line_index;

        for span in line_spans {
            push_or_merge_line_span(&mut state.accum.line_span_buf, span);
        }

        state.accum.max_inline_line_height = state.accum.max_inline_line_height.max(line_height);
        if had_line_spans {
            state.accum.pending_advance = state.accum.max_inline_line_height;
        }
        // A trailing line break leaves the next line empty; otherwise the
        // fragments now occupy this line.
        state.accum.line_empty = updated_line_ctx.current_x == 0.0;
    }

    pub(crate) fn process_flow_node_item(
        &self,
        node: &mut LayoutNode,
        i: usize,
        ctx: &InternalLayoutContext,
        base_ctx_for_child: &InternalLayoutContext,
        flow_space: &FloatSpaceState,
        state: &mut FlowState,
    ) {
        let outbox_width = flow_space.line_width;
        let child_node = match &mut node.children[i] {
            LayoutChild::Node(node) => node,
            _ => unreachable!(),
        };

        let child_display = child_node.style.display.outer();
        let child_is_block = child_display == Some(OuterDisplay::Block);
        let child_is_inline = child_display == Some(OuterDisplay::Inline);

        if child_node.style.position.kind.is_out_of_flow() {
            let _ = self.layout_node(
                child_node,
                base_ctx_for_child,
                EMPTY_LINE_CONTEXT,
                state.intrinsic_pass,
            );
            return;
        }

        // Floats are removed from the flow: they are placed against the edges
        // of the containing block and do not advance the vertical cursor.
        if child_node.style.float != crate::Float::None {
            self.process_flow_float_item(node, i, ctx, flow_space, outbox_width, state);
            return;
        }

        let child_margin = self.resolve_margin(child_node, ctx);
        let EdgeOption {
            left: ml_opt,
            top,
            right: mr_opt,
            bottom,
        } = child_margin;

        // A block-level box with `clear` is moved below the floats on the
        // requested side(s) before it is laid out.
        if child_is_block && child_node.style.clear != crate::Clear::None {
            let clear = child_node.style.clear;
            let target = match clear {
                crate::Clear::Left => flow_space.clear_bottom(crate::Float::Left),
                crate::Clear::Right => flow_space.clear_bottom(crate::Float::Right),
                crate::Clear::Both => flow_space
                    .clear_bottom(crate::Float::Left)
                    .max(flow_space.clear_bottom(crate::Float::Right)),
                crate::Clear::None => unreachable!(),
            };
            let shift = (target - (flow_space.origin.1 + state.cursor.y)).max(0.0);
            if shift > 0.0 {
                state.cursor.shift_y(shift);
            }
        }

        let available_for_child = state
            .tightened_available
            .or(state.content_width_opt)
            .or(ctx.available_width)
            .map(|width| width - ml_opt.unwrap_or_default() - mr_opt.unwrap_or_default());

        // The child's own float context. `flow-root` boxes (and the floats
        // themselves, which are blockified to flow-root) start a fresh float
        // list; plain `display: flow` blocks share the parent formatting
        // context's list, with the origin advanced to the child's content box
        // so its line boxes wrap around floats it overlaps after the CSS rule.
        let child_space = if child_node.style.display.inner() == Some(InnerDisplay::FlowRoot)
            || child_node.style.position.kind.is_out_of_flow()
        {
            let lw = available_for_child.unwrap_or(outbox_width);
            if self.has_floats {
                FloatSpaceState::fresh(lw)
            } else {
                FloatSpaceState::empty(lw)
            }
        } else if child_is_block {
            let c_border = self.resolve_border(child_node, ctx);
            let c_padding = self.resolve_padding(child_node, ctx);
            // The vertical origin is the child's content-box top in the shared
            // formatting context, so its line boxes wrap around any float they
            // overlap. It mirrors the margin-collapse logic applied when the
            // child is placed; only a first-child margin that collapses into
            // the child's own content (`updated_line_ctx.margin_start`) can
            // shift the real position slightly lower than this estimate.
            let top_collapses = state.collapse_margins
                && !state.accum.first_block_child_processed
                && state.border.top == 0.0
                && state.padding.top == 0.0;
            let estimated_margin_top = if state.collapse_margins {
                if top_collapses {
                    0.0
                } else {
                    state.accum.prev_child_margin.max(top.unwrap_or_default())
                }
            } else {
                state.accum.prev_child_margin + top.unwrap_or_default()
            };
            let origin_y = state.cursor.y
                + state.accum.pending_advance
                + estimated_margin_top
                + c_border.top
                + c_padding.top;
            FloatSpaceState {
                floats: flow_space.floats.as_ref().map(Rc::clone),
                origin: (
                    flow_space.origin.0
                        + ml_opt.unwrap_or_default()
                        + c_border.left
                        + c_padding.left,
                    flow_space.origin.1 + origin_y,
                ),
                line_width: outbox_width,
            }
        } else {
            // Inline-level: the line-space origin follows the current cursor.
            FloatSpaceState {
                floats: flow_space.floats.as_ref().map(Rc::clone),
                origin: (
                    flow_space.origin.0 + state.cursor.x,
                    flow_space.origin.1 + state.cursor.y,
                ),
                line_width: outbox_width,
            }
        };

        let ctx_for_child = InternalLayoutContext {
            available_width: available_for_child,
            space: Some(child_space),
            ..*base_ctx_for_child
        };
        if child_is_inline {
            state.begin_inline_line();
            let (line_start, _) = flow_space.avail_at(state.cursor.y);
            state.cursor.x = state.cursor.x.max(line_start);
        }

        let line_ctx_for_child = state.cursor.line_ctx();

        let layout_line_ctx = if child_is_block {
            EMPTY_LINE_CONTEXT
        } else {
            line_ctx_for_child
        };

        let updated_line_ctx = self.layout_node(
            child_node,
            &ctx_for_child,
            layout_line_ctx,
            state.intrinsic_pass,
        );

        let (child_position_x, child_position_y) = if child_is_block {
            (
                0.0,
                line_ctx_for_child.end_pos.1 + state.accum.pending_advance,
            )
        } else {
            line_ctx_for_child.end_pos
        };

        let (ml, mr) = resolve_flow_margin_auto(
            ml_opt,
            mr_opt,
            state.content_width_opt,
            child_node,
            child_is_block,
        );

        // How far the line advances past its origin. Atomic inline-blocks
        // grow the line by their vertical margins, so the following block
        // clears them.
        let mut line_advance = child_node.layout_box.height();

        let mut block_margin_top = 0.0;

        if child_is_block {
            // Block margin-left shifts the block within its containing block.
            child_node.layout_box.shift(ml, 0.0);

            let top_collapses = state.collapse_margins
                && !state.accum.first_block_child_processed
                && state.border.top == 0.0
                && state.padding.top == 0.0;

            let effective_top = top.unwrap_or_default().max(updated_line_ctx.margin_start);
            let effective_bottom = bottom.unwrap_or_default().max(updated_line_ctx.margin_end);

            if state.collapse_margins {
                if top_collapses {
                    // First block child with no border/padding above:
                    // store margin for potential collapse with parent.
                    state.accum.first_child_margin = effective_top;
                } else {
                    // Collapse the previous sibling's bottom margin with this child's top margin.
                    block_margin_top = state.accum.prev_child_margin.max(effective_top);

                    child_node.layout_box.shift(0.0, block_margin_top);
                    state.cursor.shift_y(block_margin_top);
                }
            } else {
                // Margins do not collapse inside a flow root.
                block_margin_top = state.accum.prev_child_margin + effective_top;

                child_node.layout_box.shift(0.0, block_margin_top);
                state.cursor.shift_y(block_margin_top);
            }

            state.accum.prev_child_margin = effective_bottom;
            state.accum.first_block_child_processed = true;
            state.accum.line_empty = true;

            state.cursor.set_pos(
                0.0,
                child_position_y + updated_line_ctx.end_pos.1 + block_margin_top,
            );

            child_node
                .layout_box
                .shift(child_position_x, child_position_y);
        } else {
            // Inline spans are positioned in the parent's line coordinates;
            // translate the child box from its local origin to the line start.
            child_node
                .layout_box
                .shift(child_position_x, child_position_y);

            // Inline-block (FlowRoot) is an atomic inline-level box but keeps
            // block-style vertical margins: shift down by margin_top.
            if child_node.style.display.inner() == Some(InnerDisplay::FlowRoot) {
                let effective_top = top.unwrap_or_default().max(updated_line_ctx.margin_start);
                let effective_bottom = bottom.unwrap_or_default().max(updated_line_ctx.margin_end);

                match &mut child_node.layout_box {
                    LayoutBox::InlineBox(inline) => {
                        inline.shift_with_spans(0.0, effective_top);
                    }
                    layout_box => layout_box.shift(0.0, effective_top),
                }

                // Apply left margin shift (same as inline-level processing below).
                match &mut child_node.layout_box {
                    LayoutBox::InlineBox(inline) => inline.shift_with_spans(ml, 0.0),
                    layout_box => layout_box.shift(ml, 0.0),
                }

                // Advance horizontal cursor for next sibling on the same line.
                let (child_right, border_bottom) = compute_child_layout_extent(child_node);
                state.cursor.x = child_right + mr;
                state.cursor.current_x = state.cursor.x;

                // Track children height for parent height calculation.
                // border_bottom already includes effective_top from the shift
                // above, so only effective_bottom needs to be added.
                let child_bottom = border_bottom + effective_bottom;
                state.accum.children_height = state.accum.children_height.max(child_bottom);
                line_advance = child_bottom - state.cursor.y;
                // FlowRoot establishes a new BFC: its bottom margin does not
                // collapse with the parent or following siblings.
                state.accum.prev_child_margin = 0.0;
            }

            if child_node.style.display.inner() != Some(InnerDisplay::FlowRoot) {
                // Inline-level margins consume inline space on both sides.
                state.cursor.update_from(&updated_line_ctx);

                state.cursor.x += ml + mr;
                state.cursor.current_x += ml + mr;

                // Inline children are laid out with `line_ctx_for_child`, so their
                // geometry is already positioned at the current inline cursor.
                // Apply the left margin once to both the box model and line spans;
                // shifting by `child_position_x` again would double-count the cursor offset.
                match &mut child_node.layout_box {
                    LayoutBox::InlineBox(inline) => inline.shift_with_spans(ml, 0.0),
                    layout_box => layout_box.shift(ml, 0.0),
                }
            }
        }

        if node.style.display.outer() == Some(OuterDisplay::Inline) && child_is_inline {
            collect_inline_spans_from_child(
                child_node,
                line_ctx_for_child,
                &mut state.accum.line_span_buf,
            );
        }

        // Only text-level inline boxes contribute to the line height here.
        // An atomic inline (an inline-block, for instance) affects the line
        // through `pending_advance`, and its full height must not be reused as
        // the height of the next text line.
        if child_is_inline && child_node.style.display.inner() == Some(InnerDisplay::Flow) {
            // Inline (non-atomic) elements contribute their line-height to the
            // line box, not their (possibly shrunk) box height.
            let child_line_height = child_node
                .style
                .line_height
                .resolve_with(None, self.viewport_width, self.viewport_height)
                .unwrap_or(child_node.style.font_size * 1.2);
            state.accum.max_inline_line_height =
                state.accum.max_inline_line_height.max(child_line_height);
        }

        let (child_right, child_bottom) = compute_child_layout_extent(child_node);

        state.accum.children_width = state.accum.children_width.max(child_right + mr);

        let inline_extent = compute_inline_extent(
            child_node,
            child_is_block,
            child_bottom,
            state.cursor.y,
            state.accum.prev_child_margin,
            state.accum.max_inline_line_height,
        );

        state.accum.children_height = state.accum.children_height.max(inline_extent);

        if child_is_inline {
            state.accum.pending_advance = state.accum.pending_advance.max(line_advance);
            state.accum.line_empty = false;
        } else {
            state.accum.pending_advance = 0.0;
        }
    }

    /// Lays out a float's contents against `avail_w`, using `outbox_width` as
    /// the containing-block width. A float's interior is its own block
    /// formatting context, so it gets a fresh [`FloatSpaceState`].
    pub(crate) fn layout_float_child(
        &self,
        child_node: &mut LayoutNode,
        ctx: &InternalLayoutContext,
        outbox_width: f32,
        avail_w: f32,
        intrinsic_pass: bool,
    ) {
        let ctx_for_child = InternalLayoutContext {
            containing_block_width: Some(outbox_width.max(0.0)),
            containing_block_height: None,
            available_width: Some(avail_w),
            parent_assigned_border_width: None,
            parent_assigned_border_height: None,
            space: Some(if self.has_floats {
                FloatSpaceState::fresh(avail_w)
            } else {
                FloatSpaceState::empty(avail_w)
            }),
            viewport_width: ctx.viewport_width,
            viewport_height: ctx.viewport_height,
            ..Default::default()
        };
        let _ = self.layout_node(
            child_node,
            &ctx_for_child,
            EMPTY_LINE_CONTEXT,
            intrinsic_pass,
        );
    }

    /// Lays out a floated child and parks it against the left or right edge of
    /// the containing block.
    ///
    /// Floats are removed from the flow: the vertical cursor is not advanced
    /// (later siblings and line boxes flow around it), gaps left by floats are
    /// tracked in [`FloatSpaceState`] so in-line content wraps around them, and
    /// the float always contributes to the parent's content height.
    ///
    /// `clear` on the float forces it below earlier floats on that side.
    ///
    /// Placement follows CSS 2.1 9.5.1: as high as possible, then as far to the
    /// requested side as possible, shifting down past obstructing floats (and
    /// never above a preceding float). Documented simplification: a float's
    /// height is measured once per candidate slot, and an auto width is
    /// shrink-to-fit against the free slot it finally lands in.
    pub(crate) fn process_flow_float_item(
        &self,
        node: &mut LayoutNode,
        i: usize,
        ctx: &InternalLayoutContext,
        flow_space: &FloatSpaceState,
        outbox_width: f32,
        state: &mut FlowState,
    ) {
        let child_node = match &mut node.children[i] {
            LayoutChild::Node(node) => node,
            _ => unreachable!(),
        };

        // A float is blockified but its auto width shrinks to fit instead of
        // stretching. For ordinary flow boxes reuse the inline flow-root shrink
        // machinery by treating them as inline flow-roots; boxes with a
        // different inner display (flex/grid) keep their layout mode and are
        // merely flagged shrink-to-fit.
        // Only bump the style version when a value actually changes; an
        // unconditional bump would keep the float's subtree permanently
        // dirty, because this rewrite runs again on every pass.
        if child_node.style.size.auto_behavior != AutoSizeBehavior::ShrinkToFit {
            child_node.style.size.auto_behavior = AutoSizeBehavior::ShrinkToFit;
            child_node.bump_style_version();
        }
        if matches!(
            child_node.style.display.inner(),
            Some(InnerDisplay::Flow) | Some(InnerDisplay::FlowRoot)
        ) {
            child_node.style.display = Display::OutsideInner {
                outer: OuterDisplay::Inline,
                inner: InnerDisplay::FlowRoot,
            };
            child_node.bump_style_version();
        }

        let child_margin = self.resolve_margin(child_node, ctx);
        let ml = child_margin.left.unwrap_or_default();
        let mr = child_margin.right.unwrap_or_default();
        let mt = child_margin.top.unwrap_or_default();
        let mb = child_margin.bottom.unwrap_or_default();

        let side = child_node.style.float;
        debug_assert!(matches!(side, crate::Float::Left | crate::Float::Right));

        // Rule 5 of CSS 2.1 9.5.1: a float may not be placed higher than a
        // float that precedes it in source order.
        let floor_y = flow_space
            .latest_top()
            .map(|top| top - flow_space.origin.1)
            .unwrap_or(f32::NEG_INFINITY);

        // `clear` first moves the float below the floats on the given side.
        let clear_target = match child_node.style.clear {
            crate::Clear::None => f32::NEG_INFINITY,
            crate::Clear::Left => flow_space.clear_bottom(crate::Float::Left),
            crate::Clear::Right => flow_space.clear_bottom(crate::Float::Right),
            crate::Clear::Both => flow_space
                .clear_bottom(crate::Float::Left)
                .max(flow_space.clear_bottom(crate::Float::Right)),
        };
        let start_y = state
            .cursor
            .y
            .max(clear_target - flow_space.origin.1)
            .max(floor_y);

        // A float's auto width is shrink-to-fit against its containing block
        // (CSS 2.1 10.3.5), not the narrow free slot. Whether the resulting
        // margin box fits the current line is decided by `place_float_slot`,
        // which drops the float below obstructing floats when it does not.
        let content_available = (outbox_width - ml - mr).max(0.0);
        self.layout_float_child(
            child_node,
            ctx,
            outbox_width,
            content_available,
            state.intrinsic_pass,
        );

        let bw = child_node.layout_box.width();
        let bh = child_node.layout_box.height();
        let margin_w = ml + bw + mr;
        let margin_h = mt + bh + mb;

        let (margin_x_flow, float_y_local) = flow_space.place_float_slot(side, margin_w, start_y);

        let border_x = margin_x_flow + ml;
        let border_y = float_y_local + mt;

        // Park the box.
        let current = child_node
            .layout_box
            .iter()
            .next()
            .map(|m| m.border_box)
            .unwrap_or_default();
        child_node
            .layout_box
            .shift_with_spans(border_x - current.x, border_y - current.y);

        flow_space.place(FloatBox {
            side,
            x: flow_space.origin.0 + margin_x_flow,
            y: flow_space.origin.1 + float_y_local,
            w: margin_w,
            h: margin_h,
        });

        state.accum.children_width = state.accum.children_width.max(margin_x_flow + margin_w);
        state.accum.children_height = state.accum.children_height.max(float_y_local + margin_h);
    }

    pub(crate) fn process_flow_custom_item(
        &self,
        node: &mut LayoutNode,
        i: usize,
        ctx_for_child: &crate::LayoutContext,
        outbox_width: f32,
        state: &mut FlowState,
    ) {
        let child = match &mut node.children[i] {
            LayoutChild::Custom(c) => c,
            _ => unreachable!(),
        };

        let layout_box = child.layouter_mut().layout(ctx_for_child);
        let is_none = matches!(layout_box, LayoutBox::None);

        let line_height = ctx_for_child.line_height;

        let (line_spans, box_model) = match layout_box {
            LayoutBox::InlineBox(inline) => {
                if inline.line_spans.is_empty() {
                    let mut bm = inline.box_model;
                    let width = bm.border_box.width;
                    let height = bm.border_box.height;

                    let (mut x, mut y) = state.cursor.pos();
                    let mut line_index = state.cursor.line_index;

                    if x + width > outbox_width && x > 0.0 {
                        x = 0.0;
                        y += line_height;
                        line_index += 1;
                    }

                    let span = LineSpan {
                        x_range: x..(x + width),
                        line_pos: (x, y),
                        line_index,
                    };

                    bm.shift(x - bm.border_box.x, y - bm.border_box.y);

                    state.accum.max_inline_line_height =
                        state.accum.max_inline_line_height.max(height);
                    state.accum.children_height = state.accum.children_height.max(y + height);

                    (vec![span], bm)
                } else {
                    let mut line_spans = inline.line_spans;
                    for span in &mut line_spans {
                        span.line_index += state.cursor.line_index;
                    }
                    (line_spans, inline.box_model)
                }
            }
            LayoutBox::BlockBox(mut bm) => {
                // The object declared an inline formatting context but
                // produced a block box. Place it atomically like a fragment:
                // the box is never split, so when it does not fit on a
                // non-empty line the whole box wraps to the next line.
                let width = bm.border_box.width;
                let height = bm.border_box.height;

                let (mut x, mut y) = state.cursor.pos();
                let mut line_index = state.cursor.line_index;

                if x + width > outbox_width && x > 0.0 {
                    x = 0.0;
                    y += line_height;
                    line_index += 1;
                }

                let span = LineSpan {
                    x_range: x..(x + width),
                    line_pos: (x, y),
                    line_index,
                };

                bm.shift(x - bm.border_box.x, y - bm.border_box.y);

                state.accum.max_inline_line_height = state.accum.max_inline_line_height.max(height);
                state.accum.children_height = state.accum.children_height.max(y + height);

                (vec![span], bm)
            }
            LayoutBox::None => (Vec::new(), BoxModel::default()),
        };

        let had_line_spans = !line_spans.is_empty();

        if had_line_spans {
            let max_span_width = line_spans
                .iter()
                .map(LineSpan::width)
                .filter(|w| !w.is_nan())
                .max_by(f32::total_cmp)
                .unwrap_or(0.0);

            state.accum.children_width = state.accum.children_width.max(max_span_width);

            if let Some(last_span) = line_spans.last() {
                state.accum.children_height = state
                    .accum
                    .children_height
                    .max(last_span.line_pos.1 + line_height);
            }
        }

        if let Some(last_span) = line_spans.last() {
            state.cursor.set_pos(
                last_span.line_pos.0 + last_span.width(),
                last_span.line_pos.1,
            );
            state.cursor.current_x = state.cursor.x;

            state.cursor.line_index = last_span.line_index;
        }

        for span in &line_spans {
            push_or_merge_line_span(&mut state.accum.line_span_buf, span.clone());
        }

        state.accum.max_inline_line_height = state.accum.max_inline_line_height.max(line_height);

        if had_line_spans {
            state.accum.pending_advance = state.accum.max_inline_line_height;
        }

        if !is_none {
            child.set_result(CustomObjectResult {
                spans: line_spans,
                box_model,
            });
        }
    }

    /// Lays out a block-level [`LayoutChild::Custom`] child in flow.
    ///
    /// Mirrors the block branch of [`Self::process_flow_node_item`]: the object
    /// forces a new line, is placed below the current block content, and its
    /// border-box [`BoxModel`] is stored in the child's
    /// [`CustomObjectResult::box_model`].
    pub(crate) fn process_flow_custom_block_item(
        &self,
        node: &mut LayoutNode,
        i: usize,
        ctx_for_child: &crate::LayoutContext,
        state: &mut FlowState,
    ) {
        let layout_box = match &mut node.children[i] {
            LayoutChild::Custom(c) => c.layouter_mut().layout(ctx_for_child),
            _ => unreachable!(),
        };
        let is_none = matches!(layout_box, LayoutBox::None);

        let (mut box_model, mut rect, spans) = match layout_box {
            LayoutBox::BlockBox(bm) => {
                let rect = bm.border_box;
                (bm, rect, Vec::new())
            }
            // The object declared a block formatting context but produced
            // an inline box. Wrap it in an anonymous block box: its box
            // model becomes the block (placed below on its own line) and
            // its spans are preserved for the result.
            LayoutBox::InlineBox(inline) => {
                let rect = inline.box_model.border_box;
                (inline.box_model, rect, inline.line_spans)
            }
            LayoutBox::None => (BoxModel::default(), Rect::default(), Vec::new()),
        };

        let child_position_x = 0.0;
        let child_position_y = state.cursor.y + state.accum.pending_advance;

        box_model.shift(child_position_x - rect.x, child_position_y - rect.y);
        rect = box_model.border_box;

        state.cursor.set_pos(0.0, child_position_y + rect.height);
        state.accum.children_width = state.accum.children_width.max(rect.width);
        state.accum.children_height = state
            .accum
            .children_height
            .max(child_position_y + rect.height);
        state.accum.first_block_child_processed = true;
        state.accum.prev_child_margin = 0.0;
        state.accum.pending_advance = 0.0;
        state.accum.line_empty = true;

        if !is_none && let LayoutChild::Custom(child) = &mut node.children[i] {
            child.set_result(CustomObjectResult { spans, box_model });
        }
    }

    pub(crate) fn finalize_flow_box(
        &self,
        node: &mut LayoutNode,
        ctx: &InternalLayoutContext,
        content_width_opt: Option<f32>,
        content_height_opt: Option<f32>,
        state: FlowState,
    ) -> LineContext {
        let FlowState {
            cursor:
                FlowCursor {
                    x: cursor_x,
                    y: cursor_y,
                    current_x,
                    ..
                },
            accum:
                FlowAccum {
                    children_width,
                    children_height,
                    max_inline_line_height,
                    prev_child_margin,
                    first_child_margin,
                    mut line_span_buf,
                    ..
                },
            padding,
            border,
            start_x,
            end_y,
            parent_current_x,
            collapse_margins,
            ..
        } = state;

        let pb_w = padding.left + padding.right + border.left + border.right;
        let pb_h = padding.top + padding.bottom + border.top + border.bottom;

        if node.style.display.outer() == Some(OuterDisplay::Inline) {
            let has_only_blocks = line_span_buf.is_empty();
            let content_w = children_width.max(current_x);
            let content_h = if has_only_blocks {
                children_height.max(max_inline_line_height)
            } else if node.style.display.inner() == Some(InnerDisplay::FlowRoot) {
                max_inline_line_height
            } else {
                // Non-replaced inline boxes use the font content area for their
                // own height. The line height still drives the line box via
                // max_inline_line_height of the parent.
                if node.style.font_size > 0.0 {
                    node.style.font_size
                } else {
                    max_inline_line_height
                }
            };

            // An inline-block is an atomic inline-level flow root. Unlike a
            // normal inline box (which shrink-wraps), its explicit dimensions
            // (width/height, min/max constraints) are always applied — even
            // when the box has no children.
            let (content_w, content_h) =
                if node.style.display.inner() == Some(InnerDisplay::FlowRoot) {
                    (
                        self.apply_size_constraints(
                            content_width_opt.unwrap_or(content_w),
                            &node.style.size,
                            ctx,
                            true,
                            &node.style.box_sizing,
                            pb_w,
                        ),
                        self.apply_size_constraints(
                            content_height_opt.unwrap_or(content_h),
                            &node.style.size,
                            ctx,
                            false,
                            &node.style.box_sizing,
                            pb_h,
                        ),
                    )
                } else {
                    (content_w, content_h)
                };

            let mut box_model = create_box_model(
                content_w,
                content_h,
                children_width,
                children_height,
                padding,
                border,
            );

            // For inline boxes, shift the box model so that the content
            // origin is at (0, 0). Inline-block (FlowRoot) is an atomic box
            // and keeps its border/padding origin unshifted — its content
            // area remains inset relative to the border box, as browsers do.
            if node.style.display.inner() != Some(InnerDisplay::FlowRoot) {
                box_model.shift(-(border.left + padding.left), -(border.top + padding.top));
            }

            let line_spans = if node.style.display.inner() == Some(InnerDisplay::FlowRoot) {
                vec![LineSpan {
                    x_range: 0.0..content_w,
                    line_pos: (start_x, end_y),
                    line_index: 0,
                }]
            } else {
                for (i, span) in line_span_buf.iter_mut().enumerate() {
                    span.line_index = i;
                }
                line_span_buf
            };

            node.layout_box = LayoutBox::InlineBox(InlineBox {
                box_model,
                line_spans,
            });

            if node.style.display.inner() == Some(InnerDisplay::FlowRoot) && has_only_blocks {
                let content_height = if let LayoutBox::InlineBox(inline) = &node.layout_box {
                    inline.box_model.content_box.height
                } else {
                    0.0
                };
                Self::apply_block_align_content(node, content_height, children_height);
            }

            // Inline-block advances the inline cursor by its full width (it is
            // an atomic inline-level box).  Normal inline boxes only advance
            // by the placed current_x (the line-end position within the line).
            let (end_pos, current_x) = if node.style.display.inner() == Some(InnerDisplay::FlowRoot)
            {
                let width = node.layout_box.width();
                ((start_x + width, end_y), parent_current_x + width)
            } else {
                ((cursor_x, cursor_y), parent_current_x + current_x)
            };

            LineContext {
                end_pos,
                current_x,
                margin_start: 0.0,
                margin_end: 0.0,
            }
        } else {
            // A block-level node wrapping exactly one custom child behaves as
            // a replaced element (e.g. <button>/<img>/<input>). When
            // `SizeStyle::auto_behavior` is `AutoSizeBehavior::ShrinkToFit`,
            // an `auto` width/height shrink-wraps to the custom child's
            // intrinsic-based box instead of stretching to the containing
            // block (which also lets `margin: auto` center such elements).
            // The default is `AutoSizeBehavior::Fill`, i.e. stretch.
            // `content_width_opt` may already be Some(available_width) for an
            // `auto` size, so the explicit-ness is read from the style and the
            // parent assignment (flex) instead.
            let is_custom_leaf = node.style.display.outer() == Some(OuterDisplay::Block)
                && matches!(&node.children[..], [LayoutChild::Custom(_)]);
            let shrink_to_fit =
                is_custom_leaf && node.style.size.auto_behavior == AutoSizeBehavior::ShrinkToFit;
            let width_auto = matches!(node.style.size.width, LengthOrAuto::Auto);
            let height_auto = matches!(node.style.size.height, LengthOrAuto::Auto);

            // The custom child reports its own content-box extent; the
            // element's padding and border are added by `create_box_model`.
            // Subtracting `pb_*` here would size the content box to the child
            // extent minus the element's own spacing (e.g. a blockified
            // `<button>` flex item collapsing to 1.2px tall).
            let content_width =
                if shrink_to_fit && width_auto && ctx.parent_assigned_border_width.is_none() {
                    children_width.max(0.0)
                } else {
                    content_width_opt.unwrap_or(children_width)
                };

            // Margin collapsing only applies to InnerDisplay::Flow.
            // For FlowRoot the flags stay false so children_height is used as-is.
            let top_collapses = collapse_margins && border.top == 0.0 && padding.top == 0.0;
            let bottom_collapses =
                collapse_margins && border.bottom == 0.0 && padding.bottom == 0.0;

            let content_height =
                if shrink_to_fit && height_auto && ctx.parent_assigned_border_height.is_none() {
                    children_height.max(0.0)
                } else {
                    content_height_opt.unwrap_or(if bottom_collapses {
                        children_height - prev_child_margin
                    } else {
                        children_height
                    })
                };
            let children_h = if bottom_collapses {
                (children_height - prev_child_margin).max(0.0)
            } else {
                children_height
            };

            let content_width = self.apply_size_constraints(
                content_width,
                &node.style.size,
                ctx,
                true,
                &node.style.box_sizing,
                pb_w,
            );
            let content_height = self.apply_size_constraints(
                content_height,
                &node.style.size,
                ctx,
                false,
                &node.style.box_sizing,
                pb_h,
            );

            let mut box_model = create_box_model(
                content_width,
                content_height,
                children_width,
                children_h,
                padding,
                border,
            );

            // When box-sizing is border-box and padding+border exceeds the
            // specified size, the border box must equal the specified size
            // (content is clamped to 0 and padding/border are compressed).
            if node.style.box_sizing == BoxSizing::BorderBox {
                if let Some(specified_w) = node.style.size.width.resolve_with(
                    ctx.containing_block_width,
                    self.viewport_width,
                    self.viewport_height,
                ) && box_model.border_box.width > specified_w
                {
                    let excess = box_model.border_box.width - specified_w;
                    box_model.border_box.width = specified_w;
                    box_model.padding_box.width = (box_model.padding_box.width - excess).max(0.0);
                    box_model.content_box.width = (box_model.content_box.width - excess).max(0.0);
                }
                if let Some(specified_h) = node.style.size.height.resolve_with(
                    ctx.containing_block_height,
                    self.viewport_width,
                    self.viewport_height,
                ) && box_model.border_box.height > specified_h
                {
                    let excess = box_model.border_box.height - specified_h;
                    box_model.border_box.height = specified_h;
                    box_model.padding_box.height = (box_model.padding_box.height - excess).max(0.0);
                    box_model.content_box.height = (box_model.content_box.height - excess).max(0.0);
                }
            }

            node.layout_box = LayoutBox::BlockBox(box_model);
            enforce_fixed_layout_height(node);
            let block_height = node.layout_box.height_box();

            let content_height = if let LayoutBox::BlockBox(model) = &node.layout_box {
                model.content_box.height
            } else {
                block_height
            };
            Self::apply_block_align_content(node, content_height, children_h);

            LineContext {
                end_pos: (0.0, end_y + block_height),
                current_x: parent_current_x + current_x,
                // Propagate collapsed margins upward for the parent chain.
                // FlowRoot always yields 0.0 here, stopping the chain.
                margin_start: if top_collapses {
                    first_child_margin
                } else {
                    0.0
                },
                margin_end: if bottom_collapses {
                    prev_child_margin
                } else {
                    0.0
                },
            }
        }
    }

    pub(crate) fn apply_block_align_content(
        node: &mut LayoutNode,
        content_height: f32,
        children_h: f32,
    ) {
        let free_space = (content_height - children_h).max(0.0);
        if free_space <= 0.0 {
            return;
        }
        let align = node.style.align_content;
        let align = if align == AlignContent::Stretch {
            AlignContent::Start
        } else {
            align
        };
        let (offset, _, _) = resolve_align_content(align, free_space, 1);
        if offset.abs() <= f32::EPSILON {
            return;
        }
        let mut shifted = false;
        for child in &mut node.children {
            match child {
                LayoutChild::Node(child_node) => {
                    if child_node.style.position.kind.is_out_of_flow()
                        || child_node.style.float != crate::Float::None
                    {
                        continue;
                    }
                    child_node.layout_box.shift_with_spans(0.0, offset);
                    shifted = true;
                }
                LayoutChild::Fragment(fragment) => {
                    fragment.placement.offset.1 += offset;
                    shifted = true;
                }
                LayoutChild::Custom(custom) => {
                    if custom.style().position.kind.is_out_of_flow()
                        || custom.style().float != crate::Float::None
                    {
                        continue;
                    }
                    if let Some(result) = custom.result_mut() {
                        result.box_model.shift(0.0, offset);
                        for span in &mut result.spans {
                            span.line_pos.1 += offset;
                        }
                    }
                    shifted = true;
                }
            }
        }
        if shifted {
            match &mut node.layout_box {
                LayoutBox::BlockBox(model) => model.children_box.y += offset,
                LayoutBox::InlineBox(inline) => inline.box_model.children_box.y += offset,
                LayoutBox::None => {}
            }
        }
    }
}

pub(crate) fn flush_intrinsic_line(
    result: &mut IntrinsicWidths,
    line_max: &mut f32,
    line_min: &mut f32,
    has_line: &mut bool,
) {
    if *has_line {
        result.max = result.max.max(*line_max);
        result.min = result.min.max(*line_min);
        *line_max = 0.0;
        *line_min = 0.0;
        *has_line = false;
    }
}

pub(crate) fn resolved_fragment_line_height(
    children: &[LayoutChild],
    range: std::ops::Range<usize>,
    line_height: Option<f32>,
) -> f32 {
    line_height.unwrap_or_else(|| {
        children[range]
            .iter()
            .filter_map(|child| child.fragment())
            .map(|fragment| fragment.node.height())
            .fold(0.0_f32, f32::max)
    })
}

pub(crate) fn flow_fragment_range(
    children: &mut [LayoutChild],
    range: std::ops::Range<usize>,
    line_ctx: LineContext,
    line_index: usize,
    line_height: f32,
    outbox_width: f32,
) -> (f32, f32, LineContext) {
    let mut fragment_node_buffer = children[range]
        .iter_mut()
        .filter_map(|child| child.fragment_mut())
        .collect();

    let (line_spans, line_ctx, _) = LayoutEngine::flow_fragments(
        &mut fragment_node_buffer,
        line_ctx,
        line_index,
        line_height,
        0.0,
        outbox_width,
        &FloatSpaceState::empty(outbox_width),
    );

    let width = line_spans
        .iter()
        .map(|span| span.width())
        .filter(|width| !width.is_nan())
        .max_by(f32::total_cmp)
        .unwrap_or(0.0);

    let height = if line_spans.is_empty() {
        0.0
    } else {
        line_height * line_spans.len() as f32
    };

    (width, height, line_ctx)
}

pub(crate) fn push_or_merge_line_span(spans: &mut Vec<LineSpan>, span: LineSpan) {
    if let Some(last) = spans.last_mut()
        && last.line_pos.1 == span.line_pos.1
        && last.x_range.end >= span.x_range.start
    {
        last.x_range.end = last.x_range.end.max(span.x_range.end);
        last.x_range.start = last.x_range.start.min(span.x_range.start);
        last.line_pos.0 = last.line_pos.0.min(span.line_pos.0);
        return;
    }

    spans.push(span);
}

pub(crate) fn collect_inline_spans_from_child(
    child_node: &LayoutNode,
    line_ctx_for_child: LineContext,
    line_span_buf: &mut Vec<LineSpan>,
) {
    if let LayoutBox::InlineBox(child_inline) = &child_node.layout_box {
        // Atomic inlines (FlowRoot: inline-block, replaced elements) carry no
        // text line spans; their line span is a synthetic full-width span created
        // for layout bookkeeping, not actual text content. Collecting it would
        // make the parent appear to have text content and suppress the strut.
        if child_node.style.display.inner() == Some(InnerDisplay::FlowRoot) {
            return;
        }
        let x_offset = line_ctx_for_child.current_x;

        for child_span in &child_inline.line_spans {
            push_or_merge_line_span(
                line_span_buf,
                LineSpan {
                    x_range: (child_span.x_range.start + x_offset)
                        ..(child_span.x_range.end + x_offset),
                    line_pos: (child_span.line_pos.0 + x_offset, child_span.line_pos.1),
                    line_index: child_span.line_index,
                },
            );
        }
    }
}

pub(crate) fn compute_child_layout_extent(child_node: &LayoutNode) -> (f32, f32) {
    child_node
        .layout_box
        .iter()
        .map(|box_model| (box_model.border_box.right(), box_model.border_box.bottom()))
        .fold((0.0_f32, 0.0_f32), |acc, extent| {
            (acc.0.max(extent.0), acc.1.max(extent.1))
        })
}

pub(crate) fn compute_inline_extent(
    child_node: &LayoutNode,
    child_is_block: bool,
    child_bottom: f32,
    cursor_y: f32,
    previous_child_margin: f32,
    max_inline_line_height: f32,
) -> f32 {
    if child_is_block {
        child_bottom + previous_child_margin
    } else if cursor_y > child_bottom {
        cursor_y
    } else if cursor_y == child_bottom {
        // HEAD behavior: a line box carries the strut only when the child
        // contributes line spans; an atomic inline carries none, so the strut
        // cannot come from its spans here.
        let has_line_spans = match &child_node.layout_box {
            LayoutBox::InlineBox(b) => !b.line_spans.is_empty(),
            _ => false,
        };
        if has_line_spans {
            cursor_y + max_inline_line_height
        } else {
            child_bottom
        }
    } else {
        // cursor_y < child_bottom: the line's top is above the child's bottom,
        // so the line box must still be at least `cursor_y + strut` tall even
        // when the only content is an atomic inline with no line spans
        // (CSS 2.1 §10.8).
        child_bottom.max(cursor_y + max_inline_line_height)
    }
}
