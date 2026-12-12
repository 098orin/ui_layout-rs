use super::*;
use crate::engine::box_model::resolve_content_size_with_box_sizing;
use crate::engine::types::{InternalLayoutContext, LayoutItem};
use crate::{Display, FlexDirection, InnerDisplay, LayoutNode, OuterDisplay};

impl LayoutEngine {
    /// Computes the min-content and max-content widths of a flow container's
    /// contents, following the intrinsic sizing rules of CSS 2.1 §10.3.9.
    ///
    /// Inline-level content contributes to a line: its max-content width is
    /// the sum of the inline items and its min-content width is the widest
    /// item, since a line may break between items. Block-level content is
    /// stacked, so it contributes its own intrinsic widths directly. Forced
    /// line breaks end the current inline line.
    pub(crate) fn measure_flow_intrinsic_width(
        &self,
        node: &LayoutNode,
        ctx: &InternalLayoutContext,
    ) -> IntrinsicWidths {
        let mut result = IntrinsicWidths::default();
        let mut line_max = 0.0;
        let mut line_min = 0.0;
        let mut has_line = false;

        for item in LayoutItems::new(&node.children) {
            match item {
                LayoutItem::Fragments(start, end) => {
                    for child in &node.children[start..end] {
                        let Some(fragment) = child.fragment() else {
                            continue;
                        };
                        if fragment.node.is_line_break() {
                            flush_intrinsic_line(
                                &mut result,
                                &mut line_max,
                                &mut line_min,
                                &mut has_line,
                            );
                        } else {
                            let width = fragment.node.width().max(0.0);
                            line_max += width;
                            line_min = line_min.max(width);
                            has_line = true;
                        }
                    }
                }
                LayoutItem::Node(index) => {
                    let child = node.children[index].node().unwrap();
                    if child.style.display == Display::None
                        || child.style.position.kind.is_out_of_flow()
                    {
                        continue;
                    }

                    let widths = self.intrinsic_widths_for_node(child, ctx);
                    let margin = self.resolve_margin(child, ctx);
                    let margin_w = margin.left.unwrap_or(0.0) + margin.right.unwrap_or(0.0);
                    let outer_min = (widths.min + margin_w).max(0.0);
                    let outer_max = (widths.max + margin_w).max(0.0);

                    if child.style.display.outer() == Some(OuterDisplay::Inline) {
                        line_max += outer_max;
                        line_min = line_min.max(outer_min);
                        has_line = true;
                    } else {
                        flush_intrinsic_line(
                            &mut result,
                            &mut line_max,
                            &mut line_min,
                            &mut has_line,
                        );
                        result.min = result.min.max(outer_min);
                        result.max = result.max.max(outer_max);
                    }
                }
                LayoutItem::Custom(index) => {
                    let object = node.children[index].custom_child().unwrap();
                    let style = object.style();
                    if style.display == Display::None || style.position.kind.is_out_of_flow() {
                        continue;
                    }

                    let measured = object.layouter().measure(&crate::LayoutContext::from(ctx));
                    let width = measured.width.max(0.0);

                    if style.display.outer() == Some(OuterDisplay::Inline) {
                        line_max += width;
                        line_min = line_min.max(width);
                        has_line = true;
                    } else {
                        flush_intrinsic_line(
                            &mut result,
                            &mut line_max,
                            &mut line_min,
                            &mut has_line,
                        );
                        result.min = result.min.max(width);
                        result.max = result.max.max(width);
                    }
                }
            }
        }

        flush_intrinsic_line(&mut result, &mut line_max, &mut line_min, &mut has_line);
        result
    }

    /// Returns the min-content and max-content border-box widths of `node`.
    pub(crate) fn intrinsic_widths_for_node(
        &self,
        node: &LayoutNode,
        ctx: &InternalLayoutContext,
    ) -> IntrinsicWidths {
        let style = &node.style;
        if style.display == Display::None {
            return IntrinsicWidths::default();
        }

        let padding = self.resolve_padding(node, ctx);
        let border = self.resolve_border(node, ctx);
        let pb_w = padding.left + padding.right + border.left + border.right;

        let mut content = match style.size.width.resolve_with(
            ctx.containing_block_width,
            self.viewport_width,
            self.viewport_height,
        ) {
            Some(width) => {
                let width = resolve_content_size_with_box_sizing(
                    &style.box_sizing,
                    width,
                    (padding.left, padding.right),
                    (border.left, border.right),
                );
                IntrinsicWidths {
                    min: width,
                    max: width,
                }
            }
            None => match style.display.inner() {
                Some(InnerDisplay::Flow) | Some(InnerDisplay::FlowRoot) => {
                    self.measure_flow_intrinsic_width(node, ctx)
                }
                Some(InnerDisplay::Flex) => self.measure_flex_intrinsic_width(node, ctx),
                Some(InnerDisplay::Grid) => self.measure_grid_intrinsic_width(node, ctx),
                None => IntrinsicWidths::default(),
            },
        };

        content.min = self
            .apply_size_constraints(content.min, &style.size, ctx, true, &style.box_sizing, pb_w)
            .max(0.0);
        content.max = self
            .apply_size_constraints(content.max, &style.size, ctx, true, &style.box_sizing, pb_w)
            .max(0.0)
            .max(content.min);

        IntrinsicWidths {
            min: content.min + pb_w,
            max: content.max + pb_w,
        }
    }

    pub(crate) fn measure_flex_intrinsic_width(
        &self,
        node: &LayoutNode,
        ctx: &InternalLayoutContext,
    ) -> IntrinsicWidths {
        let is_row = matches!(
            node.style.flex_direction,
            FlexDirection::Row | FlexDirection::RowReverse
        );
        let gap = if is_row {
            &node.style.column_gap
        } else {
            &node.style.row_gap
        }
        .resolve_with(
            ctx.containing_block_width,
            self.viewport_width,
            self.viewport_height,
        )
        .unwrap_or(0.0)
        .max(0.0);

        let mut min = 0.0_f32;
        let mut max = 0.0_f32;
        let mut item_count = 0usize;

        for item in LayoutItems::new(&node.children) {
            let width = match item {
                LayoutItem::Fragments(start, end) => node.children[start..end]
                    .iter()
                    .filter_map(|child| child.fragment())
                    .map(|fragment| fragment.node.width().max(0.0))
                    .sum::<f32>(),
                LayoutItem::Node(index) => {
                    let child = node.children[index].node().unwrap();
                    if child.style.display == Display::None
                        || child.style.position.kind.is_out_of_flow()
                    {
                        continue;
                    }
                    let widths = self.intrinsic_widths_for_node(child, ctx);
                    let margin = self.resolve_margin(child, ctx);
                    widths.max + margin.left.unwrap_or(0.0) + margin.right.unwrap_or(0.0)
                }
                LayoutItem::Custom(index) => {
                    let object = node.children[index].custom_child().unwrap();
                    let style = object.style();
                    if style.display == Display::None || style.position.kind.is_out_of_flow() {
                        continue;
                    }
                    let measured = object.layouter().measure(&crate::LayoutContext::from(ctx));
                    measured.width.max(0.0)
                }
            };

            if is_row {
                max += width;
                min = min.max(width);
                item_count += 1;
            } else {
                max = max.max(width);
                min = min.max(width);
            }
        }

        if is_row && item_count > 1 {
            max += gap * (item_count - 1) as f32;
        }

        IntrinsicWidths { min, max }
    }

    pub(crate) fn measure_grid_intrinsic_width(
        &self,
        node: &LayoutNode,
        ctx: &InternalLayoutContext,
    ) -> IntrinsicWidths {
        let mut min = 0.0_f32;
        let mut max = 0.0_f32;

        for item in LayoutItems::new(&node.children) {
            let width = match item {
                LayoutItem::Fragments(start, end) => node.children[start..end]
                    .iter()
                    .filter_map(|child| child.fragment())
                    .map(|fragment| fragment.node.width().max(0.0))
                    .sum::<f32>(),
                LayoutItem::Node(index) => {
                    let child = node.children[index].node().unwrap();
                    if child.style.display == Display::None
                        || child.style.position.kind.is_out_of_flow()
                    {
                        continue;
                    }
                    let widths = self.intrinsic_widths_for_node(child, ctx);
                    let margin = self.resolve_margin(child, ctx);
                    widths.max + margin.left.unwrap_or(0.0) + margin.right.unwrap_or(0.0)
                }
                LayoutItem::Custom(index) => {
                    let object = node.children[index].custom_child().unwrap();
                    let style = object.style();
                    if style.display == Display::None || style.position.kind.is_out_of_flow() {
                        continue;
                    }
                    let measured = object.layouter().measure(&crate::LayoutContext::from(ctx));
                    measured.width.max(0.0)
                }
            };

            min = min.max(width);
            max = max.max(width);
        }

        IntrinsicWidths { min, max }
    }
}
