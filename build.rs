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
    let chassis_sdf = rounded_box_sdf(u, v, 0.5, 0.5, 0.46, 0.46, 0.14);
    if chassis_sdf > 0.0 {
        return [0.0, 0.0, 0.0, 0.0];
    }

    let mut r = 0.12 - v * 0.03;
    let mut g = 0.11 - v * 0.028;
    let mut b = 0.10 - v * 0.025;

    if chassis_sdf > -0.032 {
        let rim_t = 1.0 - v * 0.45;
        r = 0.28 * rim_t;
        g = 0.255 * rim_t;
        b = 0.23 * rim_t;
    }

    let card_sdf = rounded_box_sdf(u, v, 0.5, 0.52, 0.31, 0.30, 0.065);
    if card_sdf <= 0.0 {
        if v < 0.51 {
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

    let glyph_outer = rounded_box_sdf(u, v, 0.5, 0.52, 0.155, 0.20, 0.055);
    let glyph_inner = rounded_box_sdf(u, v, 0.5, 0.52, 0.075, 0.115, 0.025);
    if glyph_outer <= 0.0 && glyph_inner > 0.0 {
        r = 0.96;
        g = 0.935;
        b = 0.89;
    }

    if (v - 0.52).abs() < 0.014 && card_sdf <= 0.0 {
        r = 0.03;
        g = 0.025;
        b = 0.025;
    }

    let left_hinge = rounded_box_sdf(u, v, 0.19, 0.52, 0.022, 0.048, 0.008);
    let right_hinge = rounded_box_sdf(u, v, 0.81, 0.52, 0.022, 0.048, 0.008);
    if left_hinge <= 0.0 || right_hinge <= 0.0 {
        r = 0.48;
        g = 0.45;
        b = 0.41;
    }

    let led_sdf = rounded_box_sdf(u, v, 0.76, 0.15, 0.065, 0.026, 0.018);
    if led_sdf <= 0.0 {
        r = 0.95;
        g = 0.31;
        b = 0.11;
    }

    [r.clamp(0.0, 1.0), g.clamp(0.0, 1.0), b.clamp(0.0, 1.0), 1.0]
}

/// Renders top-down RGBA pixels with 2x2 supersampling.
fn render_rgba_top_down(size: usize) -> Vec<u8> {
    let mut rgba = vec![0u8; size * size * 4];
    let sub = 2usize;
    let inv = 1.0 / (sub * sub) as f32;

    for y in 0..size {
        for x in 0..size {
            let mut acc = [0.0f32; 4];
            for sy in 0..sub {
                for sx in 0..sub {
                    let u = (x as f32 + (sx as f32 + 0.5) / sub as f32) / size as f32;
                    let v = (y as f32 + (sy as f32 + 0.5) / sub as f32) / size as f32;
                    let s = sample_icon(u, v);
                    acc[0] += s[0] * s[3];
                    acc[1] += s[1] * s[3];
                    acc[2] += s[2] * s[3];
                    acc[3] += s[3];
                }
            }

            let a = acc[3] * inv;
            let (r, g, b) = if a > 0.001 {
                (acc[0] * inv / a, acc[1] * inv / a, acc[2] * inv / a)
            } else {
                (0.0, 0.0, 0.0)
            };

            let idx = (y * size + x) * 4;
            rgba[idx] = (r * 255.0).round() as u8;
            rgba[idx + 1] = (g * 255.0).round() as u8;
            rgba[idx + 2] = (b * 255.0).round() as u8;
            rgba[idx + 3] = (a * 255.0).round() as u8;
        }
    }
    rgba
}

fn render_dib_frame(size: usize) -> Vec<u8> {
    let rgba = render_rgba_top_down(size);
    let mut bgra_bottom_up = vec![0u8; size * size * 4];

    for y in 0..size {
        let ty = size - 1 - y;
        for x in 0..size {
            let src = (ty * size + x) * 4;
            let dst = (y * size + x) * 4;
            bgra_bottom_up[dst] = rgba[src + 2];
            bgra_bottom_up[dst + 1] = rgba[src + 1];
            bgra_bottom_up[dst + 2] = rgba[src];
            bgra_bottom_up[dst + 3] = rgba[src + 3];
        }
    }

    let and_row_bytes = size.div_ceil(32) * 4;
    let and_mask_size = and_row_bytes * size;

    let mut frame = Vec::with_capacity(40 + bgra_bottom_up.len() + and_mask_size);
    frame.extend_from_slice(&40u32.to_le_bytes());
    frame.extend_from_slice(&(size as i32).to_le_bytes());
    frame.extend_from_slice(&((size * 2) as i32).to_le_bytes());
    frame.extend_from_slice(&1u16.to_le_bytes());
    frame.extend_from_slice(&32u16.to_le_bytes());
    frame.extend_from_slice(&0u32.to_le_bytes());
    frame.extend_from_slice(&(bgra_bottom_up.len() as u32).to_le_bytes());
    frame.extend_from_slice(&0i32.to_le_bytes());
    frame.extend_from_slice(&0i32.to_le_bytes());
    frame.extend_from_slice(&0u32.to_le_bytes());
    frame.extend_from_slice(&0u32.to_le_bytes());
    frame.extend_from_slice(&bgra_bottom_up);
    frame.resize(frame.len() + and_mask_size, 0);
    frame
}

fn crc32(bytes: &[u8]) -> u32 {
    let mut crc = 0xFFFF_FFFFu32;
    for &b in bytes {
        crc ^= b as u32;
        for _ in 0..8 {
            let mask = (crc & 1).wrapping_neg();
            crc = (crc >> 1) ^ (0xEDB8_8320 & mask);
        }
    }
    !crc
}

fn adler32(bytes: &[u8]) -> u32 {
    let mut s1 = 1u32;
    let mut s2 = 0u32;
    for &b in bytes {
        s1 = (s1 + b as u32) % 65521;
        s2 = (s2 + s1) % 65521;
    }
    (s2 << 16) | s1
}

fn push_png_chunk(out: &mut Vec<u8>, tag: &[u8; 4], data: &[u8]) {
    out.extend_from_slice(&(data.len() as u32).to_be_bytes());
    out.extend_from_slice(tag);
    out.extend_from_slice(data);
    let mut crc_buf = Vec::with_capacity(4 + data.len());
    crc_buf.extend_from_slice(tag);
    crc_buf.extend_from_slice(data);
    out.extend_from_slice(&crc32(&crc_buf).to_be_bytes());
}

/// Encodes a 256x256 RGBA image as a spec-compliant PNG (required by Windows Shell for 256px icons).
fn render_png_frame(size: usize) -> Vec<u8> {
    let rgba = render_rgba_top_down(size);
    let stride = size * 4;
    let mut raw = Vec::with_capacity(size * (1 + stride));
    for y in 0..size {
        raw.push(0); // Filter type 0 (None)
        raw.extend_from_slice(&rgba[y * stride..(y + 1) * stride]);
    }

    let mut zlib = Vec::with_capacity(raw.len() + 64);
    zlib.push(0x78); // CMF
    zlib.push(0x01); // FLG ((0x78*256 + 0x01) % 31 == 0)

    const MAX_BLOCK: usize = 65535;
    let mut pos = 0;
    while pos < raw.len() {
        let end = (pos + MAX_BLOCK).min(raw.len());
        let is_last = end == raw.len();
        let len = (end - pos) as u16;
        zlib.push(if is_last { 0x01 } else { 0x00 });
        zlib.extend_from_slice(&len.to_le_bytes());
        zlib.extend_from_slice(&(!len).to_le_bytes());
        zlib.extend_from_slice(&raw[pos..end]);
        pos = end;
    }
    zlib.extend_from_slice(&adler32(&raw).to_be_bytes());

    let mut png = Vec::with_capacity(zlib.len() + 64);
    png.extend_from_slice(&[137, 80, 78, 71, 13, 10, 26, 10]);

    let mut ihdr = Vec::with_capacity(13);
    ihdr.extend_from_slice(&(size as u32).to_be_bytes());
    ihdr.extend_from_slice(&(size as u32).to_be_bytes());
    ihdr.push(8); // bit depth
    ihdr.push(6); // RGBA
    ihdr.push(0); // compression
    ihdr.push(0); // filter
    ihdr.push(0); // interlace
    push_png_chunk(&mut png, b"IHDR", &ihdr);
    push_png_chunk(&mut png, b"IDAT", &zlib);
    push_png_chunk(&mut png, b"IEND", &[]);
    png
}

fn write_curfew_ico(path: &PathBuf) {
    let frames: Vec<(usize, Vec<u8>)> = vec![
        (16, render_dib_frame(16)),
        (32, render_dib_frame(32)),
        (48, render_dib_frame(48)),
        (64, render_dib_frame(64)),
        (128, render_dib_frame(128)),
        (256, render_png_frame(256)),
    ];

    let header_size = 6 + frames.len() * 16;
    let mut out = Vec::new();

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
