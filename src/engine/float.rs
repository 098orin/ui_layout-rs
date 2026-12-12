use std::cell::RefCell;
use std::rc::Rc;

#[derive(Debug, Clone, Copy)]
pub(crate) struct FloatBox {
    pub(crate) side: crate::Float,
    /// Left edge of the margin box, in formatting-context coordinates.
    pub(crate) x: f32,
    /// Top edge of the margin box, in formatting-context coordinates.
    pub(crate) y: f32,
    /// Width of the margin box.
    pub(crate) w: f32,
    /// Height of the margin box.
    pub(crate) h: f32,
}

pub(crate) fn floats_avail_at(
    floats: &[FloatBox],
    origin: (f32, f32),
    line_y: f32,
    line_width: f32,
) -> (f32, f32) {
    let y = origin.1 + line_y;
    let mut start = 0.0_f32;
    let mut end = line_width;
    for f in floats {
        if f.h <= 0.0 {
            continue;
        }
        if !(y >= f.y && y < f.y + f.h) {
            continue;
        }
        let rel = f.x - origin.0;
        match f.side {
            crate::Float::Left => start = start.max(rel + f.w),
            crate::Float::Right => end = end.min(rel),
            crate::Float::None => {}
        }
    }
    if end < start {
        // Floats from both sides collide on this line: nothing is usable.
        end = start;
    }
    (start.max(0.0), end)
}

#[derive(Debug, Clone)]
pub(crate) struct FloatSpaceState {
    pub(crate) floats: Option<Rc<RefCell<Vec<FloatBox>>>>,
    pub(crate) origin: (f32, f32),
    pub(crate) line_width: f32,
}

impl FloatSpaceState {
    #[inline]
    pub(crate) fn empty(line_width: f32) -> Self {
        Self {
            floats: None,
            origin: (0.0, 0.0),
            line_width,
        }
    }

    pub(crate) fn fresh(line_width: f32) -> Self {
        Self {
            floats: Some(Rc::new(RefCell::new(Vec::new()))),
            origin: (0.0, 0.0),
            line_width,
        }
    }

    /// Usable `(start, end)` horizontal span at flow-local line `y`.
    #[inline]
    pub(crate) fn avail_at(&self, line_y: f32) -> (f32, f32) {
        match &self.floats {
            Some(floats) => floats_avail_at(&floats.borrow(), self.origin, line_y, self.line_width),
            None => (0.0, self.line_width),
        }
    }

    pub(crate) fn place(&self, f: FloatBox) {
        if let Some(floats) = &self.floats {
            floats.borrow_mut().push(f);
        }
    }

    /// Bottom of the tallest `float: {side}` box in formatting-context
    /// coordinates, or `0.0` when there is none. Used for `clear:`.
    pub(crate) fn clear_bottom(&self, side: crate::Float) -> f32 {
        let Some(floats) = &self.floats else {
            return 0.0;
        };
        floats
            .borrow()
            .iter()
            .filter(|f| f.side == side && f.h > 0.0)
            .map(|f| f.y + f.h)
            .max_by(f32::total_cmp)
            .unwrap_or(0.0)
    }

    /// The greatest outer-top of any float currently in this formatting
    /// context, in formatting-context coordinates, or `None` when empty.
    ///
    /// CSS 2.1 9.5.1 rule 5: a floating box may not be placed higher than any
    /// floated (or block) box that precedes it in the source. Since floats are
    /// placed in source order, clamping a new float's top to this value
    /// enforces that rule.
    pub(crate) fn latest_top(&self) -> Option<f32> {
        let floats = self.floats.as_ref()?;
        floats
            .borrow()
            .iter()
            .filter(|f| f.h > 0.0)
            .map(|f| f.y)
            .max_by(f32::total_cmp)
    }

    /// Places a float of margin-box width `margin_w` on `side`, returning the
    /// flow-local `(margin_x, y)` of its margin box.
    ///
    /// Implements the CSS 2.1 9.5.1 placement order: the float is put as high
    /// as possible and then as far to `side` as possible. When it does not fit
    /// beside the floats already on its tentative line, it is shifted downward
    /// past obstructing floats until it fits (or no candidate helps, in which
    /// case it is placed in the lowest, widest slot). Candidate heights are the
    /// starting line plus every existing float's bottom below it; between those
    /// events the available span is constant, so testing them is sufficient.
    pub(crate) fn place_float_slot(
        &self,
        side: crate::Float,
        margin_w: f32,
        start_y: f32,
    ) -> (f32, f32) {
        let Some(floats_rc) = &self.floats else {
            let x = match side {
                crate::Float::Right => self.line_width - margin_w,
                _ => 0.0,
            };
            return (x, start_y);
        };
        let floats = floats_rc.borrow();
        let start_bfc = self.origin.1 + start_y;

        let mut candidates: Vec<f32> = Vec::with_capacity(floats.len() + 1);
        candidates.push(start_y);
        for f in floats.iter() {
            if f.h > 0.0 && f.y + f.h > start_bfc {
                candidates.push(f.y + f.h - self.origin.1);
            }
        }
        candidates.sort_by(f32::total_cmp);
        candidates.dedup_by(|a, b| (*a - *b).abs() <= 0.01);

        let x_for = |begin: f32, end: f32| match side {
            crate::Float::Right => end - margin_w,
            _ => begin,
        };

        for y in candidates.iter().copied() {
            let (begin, end) = floats_avail_at(&floats, self.origin, y, self.line_width);
            if (end - begin).max(0.0) >= margin_w {
                return (x_for(begin, end), y);
            }
        }

        let y = candidates.last().copied().unwrap_or(start_y);
        let (begin, end) = floats_avail_at(&floats, self.origin, y, self.line_width);
        (x_for(begin, end).max(begin), y)
    }

    /// Exposes this space to a custom layouter with a caller-supplied origin.
    pub(crate) fn avoider_with_origin(&self, origin: (f32, f32)) -> crate::FloatAvoider {
        crate::FloatAvoider {
            floats: self.floats.as_ref().map(Rc::clone),
            origin,
            line_width: self.line_width,
        }
    }
}
