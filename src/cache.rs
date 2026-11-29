#[inline]
pub(crate) fn make_layout_key(
    ctx: &crate::engine::InternalLayoutContext,
    engine: &crate::LayoutEngine,
    _style: &crate::Style,
) -> u32 {
    let mut key: u64 = 0xcbf29ce484222325;

    key ^= ctx.containing_block_width.map_or(0, f32::to_bits) as u64;
    key ^= ctx.containing_block_height.map_or(0, f32::to_bits) as u64;
    key ^= engine.viewport_width.to_bits() as u64;
    key ^= engine.viewport_height.to_bits() as u64;
    key = key.wrapping_mul(0x9E3779B97F4A7C15);

    key as u32
}
