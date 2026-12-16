#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum LayoutMode {
    Grid,
    RiverH,
    RiverV,
    Wave,
}

impl LayoutMode {
    pub fn from_digit(n: u8) -> Option<Self> {
        match n {
            1 => Some(Self::Grid),
            2 => Some(Self::RiverH),
            3 => Some(Self::RiverV),
            4 => Some(Self::Wave),
            _ => None,
        }
    }

    pub fn label(self) -> &'static str {
        match self {
            Self::Grid => "Grid",
            Self::RiverH => "H-River",
            Self::RiverV => "V-River",
            Self::Wave => "Wave",
        }
    }

    pub fn next(self) -> Self {
        match self {
            Self::Grid => Self::RiverH,
            Self::RiverH => Self::RiverV,
            Self::RiverV => Self::Wave,
            Self::Wave => Self::Grid,
        }
    }
}

#[derive(Debug, Clone, Copy, Default)]
pub struct Rect {
    pub x: f32,
    pub y: f32,
    pub w: f32,
    pub h: f32,
}

impl Rect {
    pub fn contains(self, px: f32, py: f32) -> bool {
        px >= self.x && px <= self.x + self.w && py >= self.y && py <= self.y + self.h
    }

    pub fn intersects_viewport(self, sw: f32, sh: f32, margin: f32) -> bool {
        self.x + self.w >= -margin
            && self.y + self.h >= -margin
            && self.x <= sw + margin
            && self.y <= sh + margin
    }
}

pub fn grid_columns(sw: f32, base_thumb: f32, base_padding: f32, scale: f32) -> usize {
    let cell = (base_thumb + base_padding) * scale;
    if cell <= 1.0 {
        return 1;
    }
    ((sw / cell).floor() as usize).max(1)
}

#[allow(clippy::too_many_arguments)]
pub fn compute_target_rect(
    mode: LayoutMode,
    index: usize,
    sw: f32,
    sh: f32,
    base_thumb: f32,
    base_padding: f32,
    scale: f32,
    scroll_x: f32,
    scroll_y: f32,
    time: f32,
) -> Rect {
    let j = index as f32;
    let ts = base_thumb * scale;
    let p = base_padding * scale;

    match mode {
        LayoutMode::Grid => {
            let cols = grid_columns(sw, base_thumb, base_padding, scale);
            let col = (index % cols) as f32;
            let row = (index / cols) as f32;
            let total_w = cols as f32 * ts + (cols as f32 + 1.0) * p;
            let x_offset = ((sw - total_w) * 0.5).max(0.0);
            Rect {
                x: x_offset + col * (ts + p) + p,
                y: row * (ts + p) + p + 48.0 - scroll_y,
                w: ts,
                h: ts,
            }
        }
        LayoutMode::RiverH => {
            let x = j * (base_thumb * 0.78 * scale) + p - scroll_x;
            let d = (x - (sw * 0.5 - base_thumb * 0.5)).abs();
            let t = (1.0 - (d / (sw * 0.5).max(1.0))).clamp(0.0, 1.0);
            let s = (0.6 + t * 0.9) * scale;
            let size = base_thumb * s;
            Rect {
                x,
                y: sh * 0.5 - size * 0.5,
                w: size,
                h: size,
            }
        }
        LayoutMode::RiverV => {
            let y = j * (base_thumb * 0.78 * scale) + p + 48.0 - scroll_y;
            let d = (y - (sh * 0.5 - base_thumb * 0.5)).abs();
            let t = (1.0 - (d / (sh * 0.5).max(1.0))).clamp(0.0, 1.0);
            let s = (0.6 + t * 0.9) * scale;
            let size = base_thumb * s;
            Rect {
                x: sw * 0.5 - size * 0.5,
                y,
                w: size,
                h: size,
            }
        }
        LayoutMode::Wave => {
            let x = j * (base_thumb * 0.85 * scale) + p - scroll_x;
            let y_off = (j * 0.35 + time * 2.0).sin() * 75.0 * scale;
            Rect {
                x,
                y: sh * 0.5 + y_off - ts * 0.5,
                w: ts,
                h: ts,
            }
        }
    }
}

pub fn compute_max_scroll(
    mode: LayoutMode,
    count: usize,
    sw: f32,
    sh: f32,
    base_thumb: f32,
    base_padding: f32,
    scale: f32,
) -> (f32, f32) {
    let ts = base_thumb * scale;
    let p = base_padding * scale;
    match mode {
        LayoutMode::Grid => {
            let cols = grid_columns(sw, base_thumb, base_padding, scale);
            let rows = count.div_ceil(cols);
            let max_y = (rows as f32 * (ts + p) + p + 72.0 - sh).max(0.0);
            (0.0, max_y)
        }
        LayoutMode::RiverV => {
            let max_y = (count as f32 * (base_thumb * 0.78 * scale) + ts - sh + 72.0).max(0.0);
            (0.0, max_y)
        }
        LayoutMode::RiverH | LayoutMode::Wave => {
            let step = if mode == LayoutMode::Wave { 0.85 } else { 0.78 };
            let max_x = (count as f32 * (base_thumb * step * scale) + ts - sw + p).max(0.0);
            (max_x, 0.0)
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn grid_layout_places_items_in_rows() {
        let r0 = compute_target_rect(
            LayoutMode::Grid,
            0,
            1280.0,
            720.0,
            200.0,
            16.0,
            1.0,
            0.0,
            0.0,
            0.0,
        );
        let r1 = compute_target_rect(
            LayoutMode::Grid,
            1,
            1280.0,
            720.0,
            200.0,
            16.0,
            1.0,
            0.0,
            0.0,
            0.0,
        );
        assert!(r1.x > r0.x);
        assert!((r1.y - r0.y).abs() < 0.01);
    }
}
