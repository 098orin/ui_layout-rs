use crate::{LayoutBox, LayoutNode, Rect};

mod box_model;
mod flex;
mod float;
mod flow;
mod grid;
mod intrinsic;
mod iter;
mod layout_engine;
mod types;
mod util;

pub(crate) use self::box_model::*;
pub(crate) use self::float::*;
pub(crate) use self::flow::*;
pub(crate) use self::iter::*;
pub(crate) use self::types::*;
pub use self::util::resolve_custom_box_size;
pub(crate) use self::util::*;

use std::cell::{Cell, RefCell};
use std::collections::HashMap;

pub struct LayoutEngine {
    /// Flex measurements for this invocation only. Final layout must still run:
    /// these entries describe content sizes, not descendant placement.
    flex_measurements: RefCell<HashMap<(usize, u64, u64), (f32, f32)>>,
    pub(crate) viewport_width: f32,
    pub(crate) viewport_height: f32,
    /// Whether the tree contains a float. Keeps the common no-float case on
    /// [`FloatSpaceState::empty`], which never allocates.
    pub(crate) has_floats: bool,
    /// Scratch buffer for flex item state, reused across layout passes to
    /// avoid per-flex-container heap allocations.
    pub(crate) flex_states: RefCell<Vec<FlexItemState>>,
    pub(crate) flex_line_ranges: RefCell<Vec<std::ops::Range<usize>>>,
    pub(crate) flex_resolved_lines: RefCell<Vec<FlexLinePlan>>,
    pub(crate) flex_outer_main_sizes: RefCell<Vec<f32>>,
    pub(crate) flex_line_cross_sizes: RefCell<Vec<f32>>,
    /// Item state and line plan from the flex sizing pass, consumed by the
    /// positioning pass that follows it.
    pub(crate) flex_plan_states: RefCell<Vec<FlexItemState>>,
    pub(crate) flex_plan_lines: RefCell<Vec<FlexLinePlan>>,
    pub(crate) flex_plan_ready: Cell<bool>,
    /// Scratch buffer for grid slot construction (flattened `column_count *
    /// row_count` occupancy grid), reused across layout passes.
    pub(crate) grid_occupied: RefCell<Vec<bool>>,
    #[cfg(feature = "layout-bench")]
    layout_metrics: LayoutMetrics,
}

impl LayoutEngine {
    /// Main layout entry point.
    /// Initiates layout computation from the root node with specified viewport dimensions.
    pub fn layout(root: &mut LayoutNode, width: f32, height: f32) {
        let ctx = InternalLayoutContext {
            containing_block_width: Some(width),
            containing_block_height: Some(height),
            available_width: Some(width),
            parent_assigned_border_width: None,
            parent_assigned_border_height: None,
            viewport_width: width,
            viewport_height: height,
            ..Default::default()
        };

        // One walk refreshes the dirty flags, flattens `display: contents`
        // nodes and reports whether the whole-tree walks after layout have
        // anything to do at all, which they usually do not.
        let prep = crate::cache::prepare_pass(root);

        // A cached box may only be reused while the containing block and
        // viewport are unchanged, so cached boxes survive across passes and
        // repeated layouts of an unchanged tree stay cheap.
        let engine = LayoutEngine {
            flex_measurements: RefCell::new(HashMap::new()),
            viewport_width: width,
            viewport_height: height,
            has_floats: prep.has_floats,
            flex_states: RefCell::new(Vec::new()),
            flex_line_ranges: RefCell::new(Vec::new()),
            flex_resolved_lines: RefCell::new(Vec::new()),
            flex_outer_main_sizes: RefCell::new(Vec::new()),
            flex_line_cross_sizes: RefCell::new(Vec::new()),
            flex_plan_states: RefCell::new(Vec::new()),
            flex_plan_lines: RefCell::new(Vec::new()),
            flex_plan_ready: Cell::new(false),
            grid_occupied: RefCell::new(Vec::new()),
            #[cfg(feature = "layout-bench")]
            layout_metrics: LayoutMetrics::new(),
        };

        // Layouts every nodes.
        let root_ctx = engine.layout_node(root, &ctx, EMPTY_LINE_CONTEXT, false);

        // The collapsed bottom margin (propagated via LineContext.margin_end)
        // extends below the document's content box. Since the document has no
        // parent to collapse with, include it in the document's border box
        // height so the scrollable area covers the full margin
        // (CSS 2.1 §8.3.1). Only border_box.height is adjusted; content_box
        // and padding_box are unchanged, matching the CSS box model where
        // margins sit outside the border box.
        if root_ctx.margin_end > 0.0 {
            if let LayoutBox::BlockBox(model) = &mut root.layout_box {
                model.border_box.height += root_ctx.margin_end;
                model.children_box.height += root_ctx.margin_end;
            }
        }
        // Every offset this walk applies comes from a non-`static` position,
        // so a wholly static tree (the common case) needs no walk at all.
        if prep.positioned {
            engine.apply_positioning(
                root,
                (0.0, 0.0),
                Rect {
                    x: 0.0,
                    y: 0.0,
                    width,
                    height,
                },
            );
        }

        // Only a pass that lifted a `display: contents` node left a restore
        // list behind.
        if prep.flattened {
            restore_flattened_children(root);
        }

        #[cfg(feature = "layout-bench")]
        println!(
            "layout calls    : {}",
            engine.layout_metrics.layout_call_count()
        );
        #[cfg(feature = "layout-bench")]
        println!(
            "cache match     : {}",
            engine.layout_metrics.cache_match_count()
        );
        #[cfg(feature = "layout-bench")]
        println!(
            "cache miss match: {}",
            engine.layout_metrics.cache_miss_match_count()
        );
    }
}
