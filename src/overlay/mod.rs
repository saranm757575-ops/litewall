pub mod font;

use std::fmt::Write as FmtWrite;

use bytemuck::{Pod, Zeroable};

use crate::config::OverlayPosition;
use crate::overlay::font::FontAtlas;
use crate::stats::StatsSnapshot;

/// Pre-allocated upper bound of text vertices (enough for ~340 characters including shadows).
pub const MAX_TEXT_VERTICES: usize = 4096;

#[repr(C)]
#[derive(Clone, Copy, Debug, Pod, Zeroable)]
pub struct TextVertex {
    pub pos: [f32; 2],
    pub uv: [f32; 2],
    pub color: [f32; 4],
}

/// Builds clean, floating text-only left-side system metrics (no background panel or card).
/// All formatting uses reusable String buffers to avoid steady-state heap allocations.
pub struct OverlayBuilder {
    vertices: Vec<TextVertex>,
    fps_buf: String,
    ram_buf: String,
    ram_sub_buf: String,
    temp_buf: String,
}

impl OverlayBuilder {
    pub fn new() -> Self {
        Self {
            vertices: Vec::with_capacity(MAX_TEXT_VERTICES),
            fps_buf: String::with_capacity(16),
            ram_buf: String::with_capacity(24),
            ram_sub_buf: String::with_capacity(16),
            temp_buf: String::with_capacity(16),
        }
    }

    pub fn build(
        &mut self,
        atlas: &FontAtlas,
        stats: StatsSnapshot,
        _viewport_w: f32,
        viewport_h: f32,
        position: OverlayPosition,
        margin_x: f32,
        margin_y: f32,
        scale: f32,
    ) -> &[TextVertex] {
        self.vertices.clear();

        // Format compact readable values into reused buffers.
        self.fps_buf.clear();
        let _ = write!(&mut self.fps_buf, "{:.0}", stats.fps.max(0.0));

        self.ram_buf.clear();
        if stats.ram_total_gib > 0.01 {
            let _ = write!(
                &mut self.ram_buf,
                "{:.1} / {:.1}G",
                stats.ram_used_gib, stats.ram_total_gib
            );
        } else {
            let _ = write!(&mut self.ram_buf, "--");
        }

        self.ram_sub_buf.clear();
        if stats.ram_total_gib > 0.01 {
            let _ = write!(&mut self.ram_sub_buf, "{}%", stats.ram_percent);
        }

        self.temp_buf.clear();
        if let Some(c) = stats.temp_celsius {
            let _ = write!(&mut self.temp_buf, "{c:.0}°C");
        } else {
            let _ = write!(&mut self.temp_buf, "--°C");
        }

        // Responsive sizing so it looks refined on 720p, 1080p, 1440p, and 4K.
        let dpi_factor = (viewport_h / 860.0).clamp(0.88, 1.95) * scale;
        let label_px = 12.0 * dpi_factor;
        let value_px = 27.0 * dpi_factor;
        let ram_val_px = 20.5 * dpi_factor;
        let row_gap = 26.0 * dpi_factor;
        let label_to_value = 5.0 * dpi_factor;
        let label_tracking = 2.6 * dpi_factor;

        // Total block height for clean vertical anchoring along the left edge.
        let block_h = (label_px + label_to_value + value_px) * 3.0 + row_gap * 2.0;
        let start_y = match position {
            OverlayPosition::TopLeft => margin_y * dpi_factor,
            OverlayPosition::CenterLeft => ((viewport_h - block_h) * 0.5).max(margin_y),
            OverlayPosition::BottomLeft => {
                (viewport_h - block_h - margin_y * dpi_factor).max(margin_y)
            }
        };
        let x = margin_x * dpi_factor;

        let label_color = [0.74, 0.83, 0.91, 0.62];
        let value_color = [0.96, 0.98, 1.00, 0.94];
        let accent_temp_color = match stats.temp_celsius {
            Some(c) if c >= 85.0 => [0.98, 0.48, 0.44, 0.95],
            Some(c) if c >= 72.0 => [0.97, 0.78, 0.42, 0.94],
            _ => value_color,
        };
        let muted_sub_color = [0.76, 0.84, 0.92, 0.66];

        let mut y = start_y;

        // FPS block
        push_text(
            &mut self.vertices,
            atlas,
            "FPS",
            x,
            y + label_px,
            label_px,
            label_tracking,
            label_color,
        );
        y += label_px + label_to_value;
        push_text(
            &mut self.vertices,
            atlas,
            &self.fps_buf,
            x,
            y + value_px,
            value_px,
            0.4 * dpi_factor,
            value_color,
        );
        y += value_px + row_gap;

        // RAM block
        push_text(
            &mut self.vertices,
            atlas,
            "RAM",
            x,
            y + label_px,
            label_px,
            label_tracking,
            label_color,
        );
        y += label_px + label_to_value;
        let ram_end_x = push_text(
            &mut self.vertices,
            atlas,
            &self.ram_buf,
            x,
            y + value_px * 0.92,
            ram_val_px,
            0.2 * dpi_factor,
            value_color,
        );
        if !self.ram_sub_buf.is_empty() {
            push_text(
                &mut self.vertices,
                atlas,
                &self.ram_sub_buf,
                ram_end_x + 10.0 * dpi_factor,
                y + value_px * 0.90,
                12.5 * dpi_factor,
                0.3 * dpi_factor,
                muted_sub_color,
            );
        }
        y += value_px + row_gap;

        // TEMP block
        push_text(
            &mut self.vertices,
            atlas,
            "TEMP",
            x,
            y + label_px,
            label_px,
            label_tracking,
            label_color,
        );
        y += label_px + label_to_value;
        push_text(
            &mut self.vertices,
            atlas,
            &self.temp_buf,
            x,
            y + value_px,
            value_px,
            0.3 * dpi_factor,
            accent_temp_color,
        );

        &self.vertices
    }
}

#[allow(clippy::too_many_arguments)]
fn push_text(
    vertices: &mut Vec<TextVertex>,
    atlas: &FontAtlas,
    text: &str,
    start_x: f32,
    baseline_y: f32,
    size_px: f32,
    tracking: f32,
    color: [f32; 4],
) -> f32 {
    let ratio = size_px / atlas.base_px;
    let shadow_color = [0.0, 0.0, 0.0, color[3] * 0.52];
    let shadow_off = (size_px * 0.055).clamp(1.0, 2.5);

    let mut cursor_x = start_x;
    for ch in text.chars() {
        let Some(g) = atlas
            .glyph(ch)
            .or_else(|| atlas.glyph(ch.to_ascii_uppercase()))
        else {
            cursor_x += size_px * 0.5 + tracking;
            continue;
        };

        if g.width_px > 0.0 && g.height_px > 0.0 && vertices.len() + 12 <= MAX_TEXT_VERTICES {
            let w = g.width_px * ratio;
            let h = g.height_px * ratio;
            let gx = cursor_x + g.bearing_x * ratio;
            let gy = baseline_y - g.bearing_y * ratio - h;

            // Subtle drop shadow pass for legibility over bright spots with zero background box.
            push_quad(
                vertices,
                gx + shadow_off,
                gy + shadow_off,
                w,
                h,
                g.uv_min,
                g.uv_max,
                shadow_color,
            );
            push_quad(vertices, gx, gy, w, h, g.uv_min, g.uv_max, color);
        }

        cursor_x += g.advance * ratio + tracking;
    }
    cursor_x
}

#[allow(clippy::too_many_arguments)]
fn push_quad(
    vertices: &mut Vec<TextVertex>,
    x: f32,
    y: f32,
    w: f32,
    h: f32,
    uv_min: [f32; 2],
    uv_max: [f32; 2],
    color: [f32; 4],
) {
    let x1 = x + w;
    let y1 = y + h;
    let u0 = uv_min[0];
    let v0 = uv_min[1];
    let u1 = uv_max[0];
    let v1 = uv_max[1];

    vertices.push(TextVertex { pos: [x, y], uv: [u0, v0], color });
    vertices.push(TextVertex { pos: [x1, y], uv: [u1, v0], color });
    vertices.push(TextVertex { pos: [x1, y1], uv: [u1, v1], color });

    vertices.push(TextVertex { pos: [x, y], uv: [u0, v0], color });
    vertices.push(TextVertex { pos: [x1, y1], uv: [u1, v1], color });
    vertices.push(TextVertex { pos: [x, y1], uv: [u0, v1], color });
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn builds_vertices_for_left_side_overlay() {
        let atlas = FontAtlas::build(None);
        let mut builder = OverlayBuilder::new();
        let stats = StatsSnapshot {
            fps: 60.0,
            ram_used_gib: 4.2,
            ram_total_gib: 16.0,
            ram_percent: 26,
            temp_celsius: Some(48.0),
        };
        let verts = builder.build(
            &atlas,
            stats,
            1280.0,
            720.0,
            OverlayPosition::CenterLeft,
            36.0,
            36.0,
            1.0,
        );
        assert!(!verts.is_empty());
        assert_eq!(verts.len() % 6, 0);
        // Ensure all text stays comfortably on the left side.
        let max_x = verts.iter().map(|v| v.pos[0]).fold(0.0f32, f32::max);
        assert!(max_x < 420.0, "overlay extended too far right: {max_x}");
    }
}
