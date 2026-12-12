use super::*;
use crate::engine::box_model::{
    create_box_model, resolve_content_size_with_box_sizing, resolve_min_max,
};
use crate::engine::types::{
    EMPTY_LINE_CONTEXT, GridItemSlot, InternalLayoutContext, LayoutItem, LineContext,
};
use crate::engine::util::clamp;
use crate::layout_node::{SpacingKey, SpacingResolution};
use crate::{
    BoxSizing, Display, Edge, EdgeOption, InnerDisplay, JustifyItems, LayoutBox, LayoutChild,
    LayoutNode, Length, LengthOrAuto, OuterDisplay, Position, Rect,
};

impl LayoutEngine {
    /// Internal method for layout a node.
    /// Layouts a single node and its descendants.
    #[must_use]
    pub(crate) fn layout_node(
        &self,
        node: &mut LayoutNode,
        ctx: &InternalLayoutContext,
        line_ctx: LineContext,
        intrinsic_pass: bool,
    ) -> LineContext {
        // Check cache before hashing so leaf nodes and cold slots pay no key cost.
        // A dirty node was touched since the last pass: skip the cache and
        // recompute.
        let slot_index = intrinsic_pass as usize;
        let key = crate::cache::make_layout_key(ctx, self);

        if !node.subtree_dirty {
            if let Some((cached_key, (cached_layout_box, cached_line_ctx))) =
                &node.layout_box_cache[slot_index]
            {
                if *cached_key == key {
                    #[cfg(feature = "layout-bench")]
                    self.layout_metrics.count_cache_match();
                    node.layout_box = cached_layout_box.clone();
                    return *cached_line_ctx;
                }
            }
        }

        #[cfg(feature = "layout-bench")]
        self.layout_metrics.count_cache_miss_match();
        #[cfg(feature = "layout-bench")]
        self.layout_metrics.count_layout_call();

        let out = self.layout_by_display(node, ctx, line_ctx, intrinsic_pass);

        // The subtree's version fold was already refreshed before layout ran,
        // so a node that had to be laid out only needs the flag cleared: the
        // next pass compares the same fold and reuses the box below.
        node.subtree_dirty = false;

        // Leaf nodes (those without children) are never re-referenced from the
        // cache within the same pass, and a second layout either reaches the root
        // hit or recomputes everything, so leaves need no cache entry. Skipping
        // the write clone (LayoutBox::clone) for leaves reduces the initial cost.
        if !node.children.is_empty() {
            node.layout_box_cache[slot_index] = Some((key, (node.layout_box.clone(), out)));
        }

        out
    }

    pub(crate) fn layout_by_display(
        &self,
        node: &mut LayoutNode,
        ctx: &InternalLayoutContext,
        line_ctx: LineContext,
        intrinsic_pass: bool,
    ) -> LineContext {
        match node.style.display {
            Display::None | Display::Contents => {
                // `display: contents` nodes are normally flattened away during
                // child collection, so they never reach here. As a safety net,
                // treat them like `display: none`: no layout box.
                node.layout_box = LayoutBox::None;
                line_ctx
            }
            Display::OutsideInner {
                outer: OuterDisplay::Block,
                ..
            } => self.layout_block_level(node, ctx, line_ctx, intrinsic_pass),
            Display::OutsideInner {
                outer: OuterDisplay::Inline,
                ..
            } => self.layout_inline_level(node, ctx, line_ctx, intrinsic_pass),
        }
    }

    pub(crate) fn layout_block_level(
        &self,
        node: &mut LayoutNode,
        ctx: &InternalLayoutContext,
        line_ctx: LineContext,
        intrinsic_pass: bool,
    ) -> LineContext {
        let ((mut content_width_opt, mut content_height_opt), border, padding) =
            self.resolve_base_content_size_and_spacing(node, ctx);

        // Out-of-flow boxes with an `auto` dimension bounded by both opposite
        // offsets stretch to fill the containing block between them.
        if node.style.position.kind.is_out_of_flow() {
            let margin = self.resolve_margin(node, ctx);
            let (stretch_width, stretch_height) =
                self.resolve_out_of_flow_stretch(node, ctx, &border, &padding, &margin);
            content_width_opt = content_width_opt.or(stretch_width);
            content_height_opt = content_height_opt.or(stretch_height);
        }

        // --- Intrinsic pass ---
        if intrinsic_pass && let (Some(cw), Some(ch)) = (content_width_opt, content_height_opt) {
            let box_model = create_box_model(cw, ch, 0.0, 0.0, padding, border);

            node.layout_box = LayoutBox::BlockBox(box_model);

            return LineContext {
                end_pos: (0.0, line_ctx.end_pos.1 + ch),
                ..line_ctx
            };
        }

        // In-flow block boxes with an `auto` width stretch to the available
        // width. Out-of-flow (absolute/fixed) boxes shrink-to-fit instead,
        // so keep `auto` as `None` to let the inner display shrink-wrap
        // around its content.
        let content_width_opt = if node.style.position.kind.is_out_of_flow() {
            content_width_opt
        } else {
            content_width_opt.or(ctx.available_width.map(|v| {
                let padding_border_edge = border.left + border.right + padding.left + padding.right;
                let value = v - padding_border_edge;

                self.apply_size_constraints(
                    value,
                    &node.style.size,
                    ctx,
                    true,
                    &node.style.box_sizing,
                    padding_border_edge,
                )
            }))
        };

        self.layout_by_inner_display(
            node,
            ctx,
            line_ctx,
            (content_width_opt, content_height_opt),
            border,
            padding,
            intrinsic_pass,
        )
    }

    pub(crate) fn layout_inline_level(
        &self,
        node: &mut LayoutNode,
        ctx: &InternalLayoutContext,
        line_ctx: LineContext,
        intrinsic_pass: bool,
    ) -> LineContext {
        let ((content_width_opt, content_height_opt), border, padding) =
            self.resolve_base_content_size_and_spacing(node, ctx);

        self.layout_by_inner_display(
            node,
            ctx,
            line_ctx,
            (content_width_opt, content_height_opt),
            border,
            padding,
            intrinsic_pass,
        )
    }

    pub(crate) fn layout_by_inner_display(
        &self,
        node: &mut LayoutNode,
        ctx: &InternalLayoutContext,
        line_ctx: LineContext,
        size_opt: (Option<f32>, Option<f32>),
        border: Edge,
        padding: Edge,
        intrinsic_pass: bool,
    ) -> LineContext {
        match node.style.display.inner() {
            Some(InnerDisplay::Flow | InnerDisplay::FlowRoot) => self.layout_flow(
                node,
                ctx,
                line_ctx,
                size_opt,
                border,
                padding,
                intrinsic_pass,
            ),
            Some(InnerDisplay::Flex) => self.layout_flex(
                node,
                ctx,
                line_ctx,
                size_opt,
                border,
                padding,
                intrinsic_pass,
            ),
            Some(InnerDisplay::Grid) => self.layout_grid(
                node,
                ctx,
                line_ctx,
                size_opt,
                border,
                padding,
                intrinsic_pass,
            ),
            None => self.layout_flow(
                node,
                ctx,
                line_ctx,
                size_opt,
                border,
                padding,
                intrinsic_pass,
            ),
        }
    }

    pub(crate) fn layout_out_of_flow_node_children(
        &self,
        node: &mut LayoutNode,
        ctx: &InternalLayoutContext,
        intrinsic_pass: bool,
    ) {
        for child in &mut node.children {
            let LayoutChild::Node(child) = child else {
                continue;
            };
            if child.style.position.kind.is_out_of_flow() {
                let _ = self.layout_node(child, ctx, EMPTY_LINE_CONTEXT, intrinsic_pass);
            }
        }
    }

    /// Applies relative and out-of-flow offsets after normal sizing is complete.
    /// Coordinates passed to children are absolute solely for resolving a
    /// positioned descendant against an ancestor containing block; stored box
    /// coordinates remain relative to the direct parent's content box.
    pub(crate) fn apply_positioning(
        &self,
        node: &mut LayoutNode,
        parent_content_origin: (f32, f32),
        containing_block: Rect,
    ) {
        let Some(initial_box) = node.layout_box.iter().next() else {
            return;
        };
        let initial_border = initial_box.border_box;
        let border_size = initial_border.size();

        let offset_basis = if node.style.position.kind == Position::Fixed {
            (self.viewport_width, self.viewport_height)
        } else {
            (containing_block.width, containing_block.height)
        };
        let resolve_x = |value: &LengthOrAuto| {
            value.resolve_with(
                Some(offset_basis.0),
                self.viewport_width,
                self.viewport_height,
            )
        };
        let resolve_y = |value: &LengthOrAuto| {
            value.resolve_with(
                Some(offset_basis.1),
                self.viewport_width,
                self.viewport_height,
            )
        };

        let left = resolve_x(&node.style.position.left);
        let right = resolve_x(&node.style.position.right);
        let top = resolve_y(&node.style.position.top);
        let bottom = resolve_y(&node.style.position.bottom);

        if node.style.position.kind == Position::Sticky {
            node.layout_box.set_sticky_edges(EdgeOption {
                left,
                top,
                right,
                bottom,
            });
        } else {
            let (dx, dy) = match node.style.position.kind {
                Position::Static => (0.0, 0.0),
                Position::Relative => (
                    left.unwrap_or_else(|| -right.unwrap_or_default()),
                    top.unwrap_or_else(|| -bottom.unwrap_or_default()),
                ),
                Position::Absolute | Position::Fixed => {
                    let target = if node.style.position.kind == Position::Fixed {
                        Rect {
                            x: 0.0,
                            y: 0.0,
                            width: self.viewport_width,
                            height: self.viewport_height,
                        }
                    } else {
                        containing_block
                    };
                    // `left`/`top` place the *margin* box against the
                    // containing block, so the border box starts one margin
                    // further in. Resolving the margins needs a containing
                    // block for their percentages, which is the same one the
                    // offsets were resolved against.
                    let margin = self
                        .resolve_margin(
                            node,
                            &InternalLayoutContext {
                                containing_block_width: Some(offset_basis.0),
                                containing_block_height: Some(offset_basis.1),
                                viewport_width: self.viewport_width,
                                viewport_height: self.viewport_height,
                                ..Default::default()
                            },
                        )
                        .unwrap_or_default();
                    let target_x = if let Some(left) = left {
                        target.x + left + margin.left
                    } else if let Some(right) = right {
                        target.right() - right - margin.right - border_size.0
                    } else {
                        parent_content_origin.0 + initial_border.x
                    };
                    let target_y = if let Some(top) = top {
                        target.y + top + margin.top
                    } else if let Some(bottom) = bottom {
                        target.bottom() - bottom - margin.bottom - border_size.1
                    } else {
                        parent_content_origin.1 + initial_border.y
                    };
                    (
                        target_x - parent_content_origin.0 - initial_border.x,
                        target_y - parent_content_origin.1 - initial_border.y,
                    )
                }
                Position::Sticky => unreachable!(),
            };

            node.layout_box.shift(dx, dy);
        }

        let Some(positioned_box) = node.layout_box.iter().next() else {
            return;
        };
        let border = positioned_box.border_box;
        let border_origin = (
            parent_content_origin.0 + border.x,
            parent_content_origin.1 + border.y,
        );
        let content_origin = (
            border_origin.0 + positioned_box.content_box.x - border.x,
            border_origin.1 + positioned_box.content_box.y - border.y,
        );
        let child_containing_block = if node.style.position.kind == Position::Static {
            containing_block
        } else {
            Rect {
                x: border_origin.0 + positioned_box.padding_box.x - border.x,
                y: border_origin.1 + positioned_box.padding_box.y - border.y,
                width: positioned_box.padding_box.width,
                height: positioned_box.padding_box.height,
            }
        };

        for child in &mut node.children {
            if let LayoutChild::Node(child) = child {
                self.apply_positioning(child, content_origin, child_containing_block);
            }
        }
    }

    /// ((content_width_opt, content_height_opt), border, padding)
    pub(crate) fn resolve_base_content_size_and_spacing(
        &self,
        node: &LayoutNode,
        ctx: &InternalLayoutContext,
    ) -> ((Option<f32>, Option<f32>), Edge, Edge) {
        let size_style = &node.style.size;
        let box_sizing = &node.style.box_sizing;
        let SpacingResolution {
            border, padding, ..
        } = self.resolve_spacing(node, ctx);

        let vw = self.viewport_width;
        let vh = self.viewport_height;

        // --- width ---
        // Parent-assigned (flex) size takes priority over explicit size
        let content_width = ctx
            .parent_assigned_border_width
            .map(|v| (v - (padding.left + padding.right) - (border.left + border.right)).max(0.0))
            .or(size_style
                .width
                .resolve_with(ctx.containing_block_width, vw, vh)
                .map(|width| {
                    let padding_edge = (padding.left, padding.right);
                    let border_edge = (border.left, border.right);
                    resolve_content_size_with_box_sizing(
                        box_sizing,
                        width,
                        padding_edge,
                        border_edge,
                    )
                }))
            .map(|width| {
                self.apply_size_constraints(
                    width,
                    size_style,
                    ctx,
                    true,
                    box_sizing,
                    padding.left + padding.right + border.left + border.right,
                )
            });

        // --- height ---
        // Parent-assigned (flex) size takes priority over explicit size
        let content_height = ctx
            .parent_assigned_border_height
            .map(|v| (v - (padding.top + padding.bottom) - (border.top + border.bottom)).max(0.0))
            .or(size_style
                .height
                .resolve_with(ctx.containing_block_height, vw, vh)
                .map(|height| {
                    let padding_edge = (padding.top, padding.bottom);
                    let border_edge = (border.top, border.bottom);
                    resolve_content_size_with_box_sizing(
                        box_sizing,
                        height,
                        padding_edge,
                        border_edge,
                    )
                }))
            .map(|height| {
                self.apply_size_constraints(
                    height,
                    size_style,
                    ctx,
                    false,
                    box_sizing,
                    padding.top + padding.bottom + border.top + border.bottom,
                )
            });

        // Deriving here, before block-level `auto` widths stretch, lets a
        // definite height win over the stretch.
        let size =
            self.apply_aspect_ratio(node, ctx, (content_width, content_height), border, padding);

        (size, border, padding)
    }

    /// Raises each row's base size to the height that `aspect-ratio` transfers
    /// from the column tracks.
    ///
    /// Only items whose inline size comes from the track (`auto` width,
    /// `justify-self: stretch`) and whose height is `auto` transfer anything;
    /// for any other item the height was already known when the rows were
    /// first sized.
    pub(crate) fn apply_grid_aspect_ratios(
        &self,
        node: &LayoutNode,
        slots: &[GridItemSlot],
        columns: &[f32],
        column_gap: f32,
        row_intrinsic: &mut [f32],
        ctx: &InternalLayoutContext,
    ) {
        for slot in slots {
            let LayoutItem::Node(index) = slot.item else {
                continue;
            };
            let child = node.children[index].node().unwrap();
            let justify = child
                .style
                .item_style
                .justify_self
                .unwrap_or(node.style.justify_items);
            if !matches!(child.style.size.width, LengthOrAuto::Auto)
                || !matches!(child.style.size.height, LengthOrAuto::Auto)
                || !matches!(justify, JustifyItems::Stretch)
            {
                continue;
            }

            let span = slot.column_span.max(1);
            let track_width = columns.iter().skip(slot.column).take(span).sum::<f32>()
                + column_gap * span.saturating_sub(1) as f32;
            let padding = self.resolve_padding(child, ctx);
            let border = self.resolve_border(child, ctx);
            let horizontal = padding.left + padding.right + border.left + border.right;
            let vertical = padding.top + padding.bottom + border.top + border.bottom;
            let (_, content_height) = self.apply_aspect_ratio(
                child,
                ctx,
                (Some((track_width - horizontal).max(0.0)), None),
                border,
                padding,
            );
            let Some(content_height) = content_height else {
                continue;
            };
            row_intrinsic[slot.row] = row_intrinsic[slot.row].max(content_height + vertical);
        }
    }

    /// Fills in the axis a node leaves `auto` from its `aspect-ratio`.
    ///
    /// `size` is the already-resolved content-box `(width, height)`; the ratio
    /// (`width / height`) only applies when exactly one of them is definite.
    /// The derived axis is clamped by its own min/max constraints and is never
    /// fed back into the other axis, matching `resolve_custom_box_size`.
    ///
    /// Callers control which axis is definite first: a block-level box derives
    /// from its stretched `auto` width, a flex or grid item from the size its
    /// parent assigned, and a grid row from its track width.
    #[inline]
    pub(crate) fn apply_aspect_ratio(
        &self,
        node: &LayoutNode,
        ctx: &InternalLayoutContext,
        (width, height): (Option<f32>, Option<f32>),
        border: Edge,
        padding: Edge,
    ) -> (Option<f32>, Option<f32>) {
        let Some(ratio) = node.style.aspect_ratio.filter(|ratio| ratio.is_valid()) else {
            return (width, height);
        };
        let ratio = ratio.get();

        match (width, height) {
            (Some(width), None) => {
                let height = self.apply_size_constraints(
                    width / ratio,
                    &node.style.size,
                    ctx,
                    false,
                    &node.style.box_sizing,
                    padding.top + padding.bottom + border.top + border.bottom,
                );
                (Some(width), Some(height))
            }
            (None, Some(height)) => {
                let width = self.apply_size_constraints(
                    height * ratio,
                    &node.style.size,
                    ctx,
                    true,
                    &node.style.box_sizing,
                    padding.left + padding.right + border.left + border.right,
                );
                (Some(width), Some(height))
            }
            (None, None) => {
                let Some(containing_width) = ctx.containing_block_width else {
                    return (None, None);
                };
                let width = self.apply_size_constraints(
                    containing_width,
                    &node.style.size,
                    ctx,
                    true,
                    &node.style.box_sizing,
                    padding.left + padding.right + border.left + border.right,
                );
                let height = self.apply_size_constraints(
                    width / ratio,
                    &node.style.size,
                    ctx,
                    false,
                    &node.style.box_sizing,
                    padding.top + padding.bottom + border.top + border.bottom,
                );
                (Some(width), Some(height))
            }
            size => size,
        }
    }

    /// Applies min/max size constraints to a dimension value.
    #[inline]
    pub(crate) fn apply_size_constraints(
        &self,
        value: f32,
        size_style: &crate::SizeStyle,
        ctx: &InternalLayoutContext,
        is_width: bool,
        box_sizing: &BoxSizing,
        padding_border_edge: f32,
    ) -> f32 {
        let containing_size = if is_width {
            ctx.containing_block_width
        } else {
            ctx.containing_block_height
        };

        let (min_constraint, max_constraint) = resolve_min_max(
            size_style,
            containing_size,
            self.viewport_width,
            self.viewport_height,
            is_width,
        );

        let (min_constraint, max_constraint) = match box_sizing {
            BoxSizing::BorderBox => (
                min_constraint.map(|m| (m - padding_border_edge).max(0.0)),
                max_constraint.map(|m| (m - padding_border_edge).max(0.0)),
            ),
            _ => (min_constraint, max_constraint),
        };

        clamp(value, min_constraint, max_constraint)
    }

    /// Resolves a node's padding, border and margins, memoized on the node.
    ///
    /// A node's spacing is queried several times per pass (base size, flex
    /// item setup, flow placement, intrinsic widths), and every query walks
    /// twelve `Length` values. The resolved edges only depend on the node's own
    /// style and on the containing block and viewport captured in
    /// [`SpacingKey`], so the result is computed once and reused.
    #[inline]
    pub(crate) fn resolve_spacing(
        &self,
        node: &LayoutNode,
        ctx: &InternalLayoutContext,
    ) -> SpacingResolution {
        let key = SpacingKey::new(
            node.style_version(),
            ctx.containing_block_width,
            self.viewport_width,
            self.viewport_height,
        );

        if let Some(cached) = node.spacing_resolution.get() {
            if cached.key == key {
                return cached;
            }
        }

        let spacing = &node.style.spacing;
        let percentage_base = ctx.containing_block_width;
        let vw = self.viewport_width;
        let vh = self.viewport_height;
        let resolve_len = |length: &Length| -> f32 {
            length.resolve_with(percentage_base, vw, vh).unwrap_or(0.0)
        };

        let resolution = SpacingResolution {
            key,
            padding: Edge {
                left: resolve_len(&spacing.padding_left),
                top: resolve_len(&spacing.padding_top),
                right: resolve_len(&spacing.padding_right),
                bottom: resolve_len(&spacing.padding_bottom),
            },
            border: Edge {
                left: resolve_len(&spacing.border_left),
                top: resolve_len(&spacing.border_top),
                right: resolve_len(&spacing.border_right),
                bottom: resolve_len(&spacing.border_bottom),
            },
            margin: EdgeOption {
                left: spacing.margin_left.resolve_with(percentage_base, vw, vh),
                top: spacing.margin_top.resolve_with(percentage_base, vw, vh),
                right: spacing.margin_right.resolve_with(percentage_base, vw, vh),
                bottom: spacing.margin_bottom.resolve_with(percentage_base, vw, vh),
            },
        };

        node.spacing_resolution.set(Some(resolution));

        resolution
    }

    #[inline]
    pub(crate) fn resolve_padding(&self, node: &LayoutNode, ctx: &InternalLayoutContext) -> Edge {
        self.resolve_spacing(node, ctx).padding
    }

    #[inline]
    pub(crate) fn resolve_border(&self, node: &LayoutNode, ctx: &InternalLayoutContext) -> Edge {
        self.resolve_spacing(node, ctx).border
    }

    #[inline]
    pub(crate) fn resolve_margin(
        &self,
        node: &LayoutNode,
        ctx: &InternalLayoutContext,
    ) -> EdgeOption {
        self.resolve_spacing(node, ctx).margin
    }

    /// Resolves the used content size of an out-of-flow box whose `auto`
    /// dimension is bounded by both opposite offsets.
    ///
    /// CSS 2.1 §10.3.7 / §10.6.4: when `width` is `auto` and both `left` and
    /// `right` are non-`auto`, the used border-box width is
    /// `containing-block width − margins − left − right` (and likewise for
    /// `height` with `top`/`bottom`). The containing block is the viewport for
    /// `position: fixed` and the ancestor padding box otherwise. This lets
    /// full-viewport overlays (`position: fixed; inset: 0`) fill the viewport
    /// instead of shrink-wrapping their content.
    pub(crate) fn resolve_out_of_flow_stretch(
        &self,
        node: &LayoutNode,
        ctx: &InternalLayoutContext,
        border: &Edge,
        padding: &Edge,
        margin: &EdgeOption,
    ) -> (Option<f32>, Option<f32>) {
        let position = &node.style.position;
        if !position.kind.is_out_of_flow() {
            return (None, None);
        }

        let fixed = position.kind == Position::Fixed;
        let cb_width = if fixed {
            Some(self.viewport_width)
        } else {
            ctx.containing_block_width
        };
        let cb_height = if fixed {
            Some(self.viewport_height)
        } else {
            ctx.containing_block_height
        };

        let resolve = |value: &LengthOrAuto, basis: f32| {
            value.resolve_with(Some(basis), self.viewport_width, self.viewport_height)
        };

        let pb_w = border.left + border.right + padding.left + padding.right;
        let pb_h = border.top + border.bottom + padding.top + padding.bottom;

        let mut width = None;
        if matches!(node.style.size.width, LengthOrAuto::Auto)
            && let Some(cb_width) = cb_width
            && let (Some(left), Some(right)) = (
                resolve(&position.left, cb_width),
                resolve(&position.right, cb_width),
            )
        {
            let border_box_width = (cb_width
                - left
                - right
                - margin.left.unwrap_or(0.0)
                - margin.right.unwrap_or(0.0))
            .max(0.0);
            width = Some(self.apply_size_constraints(
                (border_box_width - pb_w).max(0.0),
                &node.style.size,
                ctx,
                true,
                &node.style.box_sizing,
                pb_w,
            ));
        }

        let mut height = None;
        if matches!(node.style.size.height, LengthOrAuto::Auto)
            && let Some(cb_height) = cb_height
            && let (Some(top), Some(bottom)) = (
                resolve(&position.top, cb_height),
                resolve(&position.bottom, cb_height),
            )
        {
            let border_box_height = (cb_height
                - top
                - bottom
                - margin.top.unwrap_or(0.0)
                - margin.bottom.unwrap_or(0.0))
            .max(0.0);
            height = Some(self.apply_size_constraints(
                (border_box_height - pb_h).max(0.0),
                &node.style.size,
                ctx,
                false,
                &node.style.box_sizing,
                pb_h,
            ));
        }

        (width, height)
    }
}
