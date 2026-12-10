use std::env;
use std::fs::File;
use std::io::Write;
use std::path::PathBuf;

fn rounded_box_sdf(px: f32, py: f32, cx: f32, cy: f32, hx: f32, hy: f32, r: f32) -> f32 {
    let qx = (px - cx).abs() - (hx - r);
    let qy = (py - cy).abs() - (hy - r);
    let out_dist = (qx.max(0.0).powi(2) + qy.max(0.0).powi(2)).sqrt();
    let in_dist = qx.max(qy).min(0.0);
    out_dist + in_dist - r
}

/// Evaluates the CURFEW S-01 icon at normalized coordinates (u, v) in [0, 1] x [0, 1] (top-down).
fn sample_icon(u: f32, v: f32) -> [f32; 4] {
    // Outer chassis fills 92% of the tile so it appears full-size on Desktop & Explorer
    let chassis_sdf = rounded_box_sdf(u, v, 0.5, 0.5, 0.46, 0.46, 0.14);
    if chassis_sdf > 0.0 {
        return [0.0, 0.0, 0.0, 0.0];
    }

    // Default obsidian chassis gradient
    let mut r = 0.12 - v * 0.03;
    let mut g = 0.11 - v * 0.028;
    let mut b = 0.10 - v * 0.025;

    // Metallic rim bevel
    if chassis_sdf > -0.032 {
        let rim_t = 1.0 - v * 0.45;
        r = 0.28 * rim_t;
        g = 0.255 * rim_t;
        b = 0.23 * rim_t;
    }

    // Inner recessed split-flap card
    let card_sdf = rounded_box_sdf(u, v, 0.5, 0.52, 0.31, 0.30, 0.065);
    if card_sdf <= 0.0 {
        let in_upper = v < 0.51;
        if in_upper {
            r = 0.21 - (v - 0.22) * 0.08;
            g = 0.195 - (v - 0.22) * 0.075;
            b = 0.178 - (v - 0.22) * 0.07;
        } else {
            r = 0.14 + (v - 0.52) * 0.07;
            g = 0.13 + (v - 0.52) * 0.065;
            b = 0.12 + (v - 0.52) * 0.06;
        }
        if card_sdf > -0.018 {
            r *= 1.25;
            g *= 1.25;
            b *= 1.25;
        }
    }

    // Crisp warm-bone "0" split-flap numeral
    let glyph_outer = rounded_box_sdf(u, v, 0.5, 0.52, 0.155, 0.20, 0.055);
    let glyph_inner = rounded_box_sdf(u, v, 0.5, 0.52, 0.075, 0.115, 0.025);
    if glyph_outer <= 0.0 && glyph_inner > 0.0 {
        r = 0.96;
        g = 0.935;
        b = 0.89;
    }

    // Horizontal mechanical split seam
    if (v - 0.52).abs() < 0.014 && card_sdf <= 0.0 {
        r = 0.03;
        g = 0.025;
        b = 0.025;
    }

    // Side brushed-metal hinge clips
    let left_hinge = rounded_box_sdf(u, v, 0.19, 0.52, 0.022, 0.048, 0.008);
    let right_hinge = rounded_box_sdf(u, v, 0.81, 0.52, 0.022, 0.048, 0.008);
    if left_hinge <= 0.0 || right_hinge <= 0.0 {
        r = 0.48;
        g = 0.45;
        b = 0.41;
    }

    // Braun signal-orange armed LED pill in top-right corner
    let led_sdf = rounded_box_sdf(u, v, 0.76, 0.15, 0.065, 0.026, 0.018);
    if led_sdf <= 0.0 {
        r = 0.95;
        g = 0.31;
        b = 0.11;
    }

    [r.clamp(0.0, 1.0), g.clamp(0.0, 1.0), b.clamp(0.0, 1.0), 1.0]
}

fn render_dib_frame(size: usize) -> Vec<u8> {
    let mut pixels = vec![0u8; size * size * 4];
    let sub = 2usize; // 2x2 supersampling for crisp anti-aliased edges
    let inv = 1.0 / (sub * sub) as f32;

    for y in 0..size {
        let ty = size - 1 - y; // BMP bottom-up row order
        for x in 0..size {
            let mut acc = [0.0f32; 4];
            for sy in 0..sub {
                for sx in 0..sub {
                    let u = (x as f32 + (sx as f32 + 0.5) / sub as f32) / size as f32;
                    let v = (ty as f32 + (sy as f32 + 0.5) / sub as f32) / size as f32;
                    let s = sample_icon(u, v);
                    acc[0] += s[0] * s[3];
                    acc[1] += s[1] * s[3];
                    acc[2] += s[2] * s[3];
                    acc[3] += s[3];
                }
            }

            let a = acc[3] * inv;
            let (r, g, b) = if a > 0.001 {
                ((acc[0] * inv / a), (acc[1] * inv / a), (acc[2] * inv / a))
            } else {
                (0.0, 0.0, 0.0)
            };

            let idx = (y * size + x) * 4;
            pixels[idx] = (b * 255.0).round() as u8;
            pixels[idx + 1] = (g * 255.0).round() as u8;
            pixels[idx + 2] = (r * 255.0).round() as u8;
            pixels[idx + 3] = (a * 255.0).round() as u8;
        }
    }

    // AND mask row stride is padded to 4 bytes
    let and_row_bytes = ((size + 31) / 32) * 4;
    let and_mask_size = and_row_bytes * size;

    let mut frame = Vec::with_capacity(40 + pixels.len() + and_mask_size);
    frame.extend_from_slice(&40u32.to_le_bytes());
    frame.extend_from_slice(&(size as i32).to_le_bytes());
    frame.extend_from_slice(&((size * 2) as i32).to_le_bytes());
    frame.extend_from_slice(&1u16.to_le_bytes());
    frame.extend_from_slice(&32u16.to_le_bytes());
    frame.extend_from_slice(&0u32.to_le_bytes());
    frame.extend_from_slice(&(pixels.len() as u32).to_le_bytes());
    frame.extend_from_slice(&0i32.to_le_bytes());
    frame.extend_from_slice(&0i32.to_le_bytes());
    frame.extend_from_slice(&0u32.to_le_bytes());
    frame.extend_from_slice(&0u32.to_le_bytes());
    frame.extend_from_slice(&pixels);
    frame.resize(frame.len() + and_mask_size, 0);
    frame
}

fn write_curfew_ico(path: &PathBuf) {
    // Multi-resolution ICO including 256x256 (0 in ICONDIRENTRY) for large Desktop/Explorer previews
    const SIZES: [usize; 6] = [16, 32, 48, 64, 128, 256];
    let frames: Vec<(usize, Vec<u8>)> = SIZES.iter().map(|&s| (s, render_dib_frame(s))).collect();

    let header_size = 6 + frames.len() * 16;
    let mut out = Vec::new();

    // ICONDIR
    out.extend_from_slice(&0u16.to_le_bytes());
    out.extend_from_slice(&1u16.to_le_bytes());
    out.extend_from_slice(&(frames.len() as u16).to_le_bytes());

    let mut offset = header_size as u32;
    for (size, data) in &frames {
        let dim = if *size >= 256 { 0u8 } else { *size as u8 };
        out.push(dim);
        out.push(dim);
        out.push(0);
        out.push(0);
        out.extend_from_slice(&1u16.to_le_bytes());
        out.extend_from_slice(&32u16.to_le_bytes());
        out.extend_from_slice(&(data.len() as u32).to_le_bytes());
        out.extend_from_slice(&offset.to_le_bytes());
        offset += data.len() as u32;
    }

    for (_, data) in frames {
        out.extend_from_slice(&data);
    }

    let mut file = File::create(path).expect("failed to create curfew.ico");
    file.write_all(&out).expect("failed to write curfew.ico");
}

fn main() {
    println!("cargo:rerun-if-changed=build.rs");

    let out_dir = PathBuf::from(env::var("OUT_DIR").expect("OUT_DIR missing"));
    let ico_path = out_dir.join("curfew.ico");
    write_curfew_ico(&ico_path);

    let mut res = winres::WindowsResource::new();
    res.set_icon(ico_path.to_str().expect("invalid ico path"));
    res.set("ProductName", "CURFEW // S-01");
    res.set("FileDescription", "CURFEW — Split-Flap PC Shutdown Timer");
    res.set("LegalCopyright", "CURFEW S-01");
    res.compile().expect("failed to compile Windows resources");
}
