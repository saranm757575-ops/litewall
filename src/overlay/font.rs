use std::collections::HashMap;
use std::fs;
use std::path::{Path, PathBuf};

#[derive(Debug, Clone, Copy)]
pub struct GlyphInfo {
    pub uv_min: [f32; 2],
    pub uv_max: [f32; 2],
    pub width_px: f32,
    pub height_px: f32,
    pub bearing_x: f32,
    pub bearing_y: f32,
    pub advance: f32,
}

/// Compact single-channel (R8) glyph atlas generated once at startup.
/// Raw font file bytes are dropped immediately after baking to minimize RAM usage.
pub struct FontAtlas {
    pub width: u32,
    pub height: u32,
    pub pixels: Vec<u8>,
    pub base_px: f32,
    glyphs: HashMap<char, GlyphInfo>,
}

const ATLAS_W: u32 = 512;
const ATLAS_H: u32 = 512;
const BASE_FONT_PX: f32 = 34.0;
const PADDING: u32 = 3;

impl FontAtlas {
    pub fn build(custom_path: Option<&Path>) -> Self {
        let candidates = candidate_font_paths(custom_path);
        for path in candidates {
            if let Ok(bytes) = fs::read(&path) {
                if let Some(atlas) = Self::from_ttf_bytes(&bytes) {
                    return atlas;
                }
            }
        }
        Self::fallback_bitmap()
    }

    pub fn glyph(&self, ch: char) -> Option<GlyphInfo> {
        self.glyphs.get(&ch).copied()
    }

    fn from_ttf_bytes(bytes: &[u8]) -> Option<Self> {
        let settings = fontdue::FontSettings {
            scale: BASE_FONT_PX,
            ..Default::default()
        };
        let font = fontdue::Font::from_bytes(bytes, settings).ok()?;

        let mut pixels = vec![0u8; (ATLAS_W * ATLAS_H) as usize];
        let mut glyphs = HashMap::with_capacity(98);

        let mut cursor_x = PADDING;
        let mut cursor_y = PADDING;
        let mut row_h = 0u32;

        // Only bake printable ASCII + degree symbol (°) and middle dot (·) to keep atlas tiny.
        let mut chars: Vec<char> = (32u8..=126u8).map(|b| b as char).collect();
        chars.push('°');
        chars.push('·');

        for ch in chars {
            let (metrics, bitmap) = font.rasterize(ch, BASE_FONT_PX);
            let gw = metrics.width as u32;
            let gh = metrics.height as u32;

            if gw > 0 && gh > 0 {
                if cursor_x + gw + PADDING >= ATLAS_W {
                    cursor_x = PADDING;
                    cursor_y += row_h + PADDING;
                    row_h = 0;
                }
                if cursor_y + gh + PADDING >= ATLAS_H {
                    break;
                }

                for y in 0..gh {
                    let dst_row = ((cursor_y + y) * ATLAS_W + cursor_x) as usize;
                    let src_row = (y * gw) as usize;
                    pixels[dst_row..dst_row + gw as usize]
                        .copy_from_slice(&bitmap[src_row..src_row + gw as usize]);
                }

                let uv_min = [
                    cursor_x as f32 / ATLAS_W as f32,
                    cursor_y as f32 / ATLAS_H as f32,
                ];
                let uv_max = [
                    (cursor_x + gw) as f32 / ATLAS_W as f32,
                    (cursor_y + gh) as f32 / ATLAS_H as f32,
                ];

                glyphs.insert(
                    ch,
                    GlyphInfo {
                        uv_min,
                        uv_max,
                        width_px: gw as f32,
                        height_px: gh as f32,
                        bearing_x: metrics.xmin as f32,
                        bearing_y: metrics.ymin as f32,
                        advance: metrics.advance_width,
                    },
                );

                cursor_x += gw + PADDING;
                row_h = row_h.max(gh);
            } else {
                glyphs.insert(
                    ch,
                    GlyphInfo {
                        uv_min: [0.0, 0.0],
                        uv_max: [0.0, 0.0],
                        width_px: 0.0,
                        height_px: 0.0,
                        bearing_x: 0.0,
                        bearing_y: 0.0,
                        advance: metrics.advance_width,
                    },
                );
            }
        }

        Some(Self {
            width: ATLAS_W,
            height: ATLAS_H,
            pixels,
            base_px: BASE_FONT_PX,
            glyphs,
        })
    }

    /// Minimal built-in 5x7 fallback atlas so overlay text still works even if no system fonts exist.
    fn fallback_bitmap() -> Self {
        const FW: u32 = 128;
        const FH: u32 = 64;
        let mut pixels = vec![0u8; (FW * FH) as usize];
        let mut glyphs = HashMap::new();

        let entries: &[(char, [u8; 7])] = &[
            (' ', [0, 0, 0, 0, 0, 0, 0]),
            ('0', [0x0E, 0x11, 0x13, 0x15, 0x19, 0x11, 0x0E]),
            ('1', [0x04, 0x0C, 0x04, 0x04, 0x04, 0x04, 0x0E]),
            ('2', [0x0E, 0x11, 0x01, 0x02, 0x04, 0x08, 0x1F]),
            ('3', [0x1F, 0x02, 0x04, 0x02, 0x01, 0x11, 0x0E]),
            ('4', [0x02, 0x06, 0x0A, 0x12, 0x1F, 0x02, 0x02]),
            ('5', [0x1F, 0x10, 0x1E, 0x01, 0x01, 0x11, 0x0E]),
            ('6', [0x06, 0x08, 0x10, 0x1E, 0x11, 0x11, 0x0E]),
            ('7', [0x1F, 0x01, 0x02, 0x04, 0x08, 0x08, 0x08]),
            ('8', [0x0E, 0x11, 0x11, 0x0E, 0x11, 0x11, 0x0E]),
            ('9', [0x0E, 0x11, 0x11, 0x0F, 0x01, 0x02, 0x0C]),
            ('A', [0x0E, 0x11, 0x11, 0x1F, 0x11, 0x11, 0x11]),
            ('B', [0x1E, 0x11, 0x11, 0x1E, 0x11, 0x11, 0x1E]),
            ('C', [0x0E, 0x11, 0x10, 0x10, 0x10, 0x11, 0x0E]),
            ('E', [0x1F, 0x10, 0x10, 0x1E, 0x10, 0x10, 0x1F]),
            ('F', [0x1F, 0x10, 0x10, 0x1E, 0x10, 0x10, 0x10]),
            ('G', [0x0E, 0x11, 0x10, 0x17, 0x11, 0x11, 0x0F]),
            ('M', [0x11, 0x1B, 0x15, 0x15, 0x11, 0x11, 0x11]),
            ('P', [0x1E, 0x11, 0x11, 0x1E, 0x10, 0x10, 0x10]),
            ('R', [0x1E, 0x11, 0x11, 0x1E, 0x14, 0x12, 0x11]),
            ('S', [0x0F, 0x10, 0x10, 0x0E, 0x01, 0x01, 0x1E]),
            ('T', [0x1F, 0x04, 0x04, 0x04, 0x04, 0x04, 0x04]),
            ('.', [0x00, 0x00, 0x00, 0x00, 0x00, 0x0C, 0x0C]),
            ('/', [0x01, 0x01, 0x02, 0x04, 0x08, 0x10, 0x10]),
            ('-', [0x00, 0x00, 0x00, 0x1F, 0x00, 0x00, 0x00]),
            ('%', [0x19, 0x19, 0x02, 0x04, 0x08, 0x13, 0x13]),
            ('°', [0x06, 0x09, 0x09, 0x06, 0x00, 0x00, 0x00]),
        ];

        let mut cx = 2u32;
        let mut cy = 2u32;
        for (ch, rows) in entries {
            if cx + 8 >= FW {
                cx = 2;
                cy += 10;
            }
            for (ry, bits) in rows.iter().enumerate() {
                for rx in 0..5u32 {
                    if (bits >> (4 - rx)) & 1 == 1 {
                        pixels[((cy + ry as u32) * FW + (cx + rx)) as usize] = 255;
                    }
                }
            }
            glyphs.insert(
                *ch,
                GlyphInfo {
                    uv_min: [cx as f32 / FW as f32, cy as f32 / FH as f32],
                    uv_max: [(cx + 5) as f32 / FW as f32, (cy + 7) as f32 / FH as f32],
                    width_px: 5.0 * 3.0,
                    height_px: 7.0 * 3.0,
                    bearing_x: 0.0,
                    bearing_y: 0.0,
                    advance: 6.0 * 3.0,
                },
            );
            cx += 8;
        }

        Self {
            width: FW,
            height: FH,
            pixels,
            base_px: 24.0,
            glyphs,
        }
    }
}

fn candidate_font_paths(custom_path: Option<&Path>) -> Vec<PathBuf> {
    let mut paths = Vec::new();
    if let Some(p) = custom_path {
        paths.push(p.to_path_buf());
    }

    #[cfg(target_os = "linux")]
    {
        for p in [
            "/usr/share/fonts/truetype/jetbrains-mono/JetBrainsMono-Regular.ttf",
            "/usr/share/fonts/TTF/JetBrainsMono-Regular.ttf",
            "/usr/share/fonts/truetype/cascadia-code/CascadiaMono.ttf",
            "/usr/share/fonts/truetype/liberation/LiberationMono-Regular.ttf",
            "/usr/share/fonts/truetype/dejavu/DejaVuSansMono.ttf",
            "/usr/share/fonts/TTF/DejaVuSansMono.ttf",
            "/usr/share/fonts/truetype/noto/NotoSansMono-Regular.ttf",
            "/usr/share/fonts/truetype/ubuntu/UbuntuMono-R.ttf",
            "/usr/share/fonts/truetype/dejavu/DejaVuSans.ttf",
        ] {
            paths.push(PathBuf::from(p));
        }
    }

    #[cfg(target_os = "windows")]
    {
        let windir = std::env::var_os("WINDIR")
            .map(PathBuf::from)
            .unwrap_or_else(|| PathBuf::from(r"C:\Windows"));
        let fonts = windir.join("Fonts");
        for name in ["CascadiaMono.ttf", "consola.ttf", "segoeui.ttf", "lucon.ttf"] {
            paths.push(fonts.join(name));
        }
    }

    paths
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn builds_atlas_with_required_glyphs() {
        let atlas = FontAtlas::build(None);
        assert!(atlas.width > 0 && atlas.height > 0);
        for ch in ['F', 'P', 'S', 'R', 'A', 'M', 'T', 'E', '0', '9', '%', '°', '/'] {
            assert!(atlas.glyph(ch).is_some(), "missing glyph '{ch}'");
        }
    }
}
