//! NAS fallback cutout. Same u2netp model and sticker look as the PWA
//! (`web-src/src/cutout.js`): food only, white outline, long side `MAX` px.

use std::path::Path;

use image::codecs::webp::WebPEncoder;
use image::imageops::FilterType;
use image::{ExtendedColorType, ImageFormat, RgbImage};
use tract_onnx::prelude::*;

const IN: usize = 320;
const EDGE: f32 = 0.35; // below this the sticker is fully transparent
const MAX: f32 = 512.0;
const MEAN: [f32; 3] = [0.485, 0.456, 0.406];
const STD: [f32; 3] = [0.229, 0.224, 0.225];

/// Loaded per cutout and dropped after: the fallback is rare, and keeping the
/// plan would hold ~40MB on the NAS for nothing.
fn model(path: &Path) -> Result<std::sync::Arc<TypedRunnableModel>, String> {
    tract_onnx::onnx()
        .model_for_path(path)
        .and_then(|m| m.with_input_fact(0, f32::fact([1, 3, IN, IN]).into()))
        .and_then(|m| m.into_optimized())
        .and_then(|m| m.into_runnable())
        .map_err(|e| format!("{}: {e}", path.display()))
}

/// 320x320 foreground probability (0..1).
fn mask(img: &RgbImage, model_path: &Path) -> Result<Vec<f32>, String> {
    let small = image::imageops::resize(img, IN as u32, IN as u32, FilterType::Triangle);
    let x = tract_ndarray::Array4::from_shape_fn((1, 3, IN, IN), |(_, c, y, x)| {
        (small.get_pixel(x as u32, y as u32)[c] as f32 / 255.0 - MEAN[c]) / STD[c]
    });
    let out = model(model_path)?.run(tvec!(Tensor::from(x).into())).map_err(|e| e.to_string())?;
    let m = out[0].clone().into_tensor();
    let m = m.to_plain_array_view::<f32>().map_err(|e| e.to_string())?;
    let m: Vec<f32> = m.iter().copied().collect();
    let (lo, hi) = m.iter().fold((f32::MAX, f32::MIN), |(lo, hi), &v| (lo.min(v), hi.max(v)));
    let span = if hi > lo { hi - lo } else { 1.0 };
    let mut m: Vec<f32> = m.iter().map(|v| (v - lo) / span).collect();
    drop_specks(&mut m);
    Ok(m)
}

/// Zeroes foreground pieces smaller than 15% of the largest one.
fn drop_specks(m: &mut [f32]) {
    let mut lab = vec![0u32; m.len()];
    let mut areas = vec![0usize];
    let mut stack = Vec::new();
    for s in 0..m.len() {
        if m[s] <= EDGE || lab[s] != 0 {
            continue;
        }
        let id = areas.len() as u32;
        let mut area = 0;
        lab[s] = id;
        stack.push(s);
        while let Some(p) = stack.pop() {
            area += 1;
            let x = p % IN;
            let n = [p.checked_sub(IN), Some(p + IN), (x > 0).then(|| p - 1), (x < IN - 1).then(|| p + 1)];
            for q in n.into_iter().flatten() {
                if q < m.len() && lab[q] == 0 && m[q] > EDGE {
                    lab[q] = id;
                    stack.push(q);
                }
            }
        }
        areas.push(area);
    }
    let min = *areas.iter().max().unwrap_or(&0) as f32 * 0.15;
    for i in 0..m.len() {
        if lab[i] != 0 && (areas[lab[i] as usize] as f32) < min {
            m[i] = 0.0;
        }
    }
}

/// Bilinear sample of the 320x320 mask at (x, y) in mask pixels.
fn sample(m: &[f32], x: f32, y: f32) -> f32 {
    let x = (x - 0.5).clamp(0.0, (IN - 1) as f32);
    let y = (y - 0.5).clamp(0.0, (IN - 1) as f32);
    let (x0, y0) = (x as usize, y as usize);
    let (x1, y1) = ((x0 + 1).min(IN - 1), (y0 + 1).min(IN - 1));
    let (fx, fy) = (x - x0 as f32, y - y0 as f32);
    let top = m[y0 * IN + x0] * (1.0 - fx) + m[y0 * IN + x1] * fx;
    let bot = m[y1 * IN + x0] * (1.0 - fx) + m[y1 * IN + x1] * fx;
    top * (1.0 - fy) + bot * fy
}

/// JPEG in, lossless WebP sticker out. `None` when no food was found.
pub fn make_sticker(jpeg: &[u8], model_path: &Path) -> Result<Option<Vec<u8>>, String> {
    let img = image::load_from_memory_with_format(jpeg, ImageFormat::Jpeg).map_err(|e| e.to_string())?.to_rgb8();
    let m = mask(&img, model_path)?;

    let (mut x0, mut y0, mut x1, mut y1) = (IN, IN, 0, 0);
    let mut any = false;
    for y in 0..IN {
        for x in 0..IN {
            if m[y * IN + x] > EDGE {
                any = true;
                (x0, y0, x1, y1) = (x0.min(x), y0.min(y), x1.max(x), y1.max(y));
            }
        }
    }
    if !any {
        return Ok(None);
    }
    let (w, h) = (img.width() as f32, img.height() as f32);
    let (sx, sy) = (w / IN as f32, h / IN as f32);
    let pad = 2.0;
    let cx = ((x0 as f32 - pad) * sx).max(0.0);
    let cy = ((y0 as f32 - pad) * sy).max(0.0);
    let cw = ((x1 as f32 + 1.0 + pad) * sx).min(w) - cx;
    let ch = ((y1 as f32 + 1.0 + pad) * sy).min(h) - cy;

    let ring = (cw.max(ch) * 0.035).round();
    let scale = ((MAX - 4.0) / (cw.max(ch) + 2.0 * ring)).min(1.0);
    let (ow, oh) = (((cw + 2.0 * ring) * scale).round() as usize, ((ch + 2.0 * ring) * scale).round() as usize);
    let r = ring * scale;
    let (fw, fh) = ((cw * scale).round().max(1.0) as u32, (ch * scale).round().max(1.0) as u32);

    let crop = image::imageops::crop_imm(&img, cx as u32, cy as u32, cw as u32, ch as u32).to_image();
    let food = image::imageops::resize(&crop, fw, fh, FilterType::CatmullRom);

    // Food alpha on the output canvas.
    let off = r.round() as usize;
    let mut a = vec![0f32; ow * oh];
    for y in 0..fh as usize {
        for x in 0..fw as usize {
            let (ox, oy) = (x + off, y + off);
            if ox >= ow || oy >= oh {
                continue;
            }
            let mx = (cx + (x as f32 + 0.5) / scale) / sx;
            let my = (cy + (y as f32 + 0.5) / scale) / sy;
            a[oy * ow + ox] = ((sample(&m, mx, my) - EDGE) / 0.3).clamp(0.0, 1.0);
        }
    }
    // White outline: the silhouette stamped around a circle of radius r.
    let mut o = a.clone();
    for k in 0..24 {
        let t = k as f32 / 24.0 * std::f32::consts::TAU;
        let (dx, dy) = ((t.cos() * r).round() as isize, (t.sin() * r).round() as isize);
        for y in 0..oh as isize {
            let sy = y - dy;
            if sy < 0 || sy >= oh as isize {
                continue;
            }
            for x in 0..ow as isize {
                let sx = x - dx;
                if sx >= 0 && sx < ow as isize {
                    let v = a[sy as usize * ow + sx as usize];
                    let d = &mut o[y as usize * ow + x as usize];
                    *d = d.max(v);
                }
            }
        }
    }
    // Food over white outline.
    let mut px = vec![0u8; ow * oh * 4];
    for y in 0..oh {
        for x in 0..ow {
            let i = y * ow + x;
            let (fa, wa) = (a[i], o[i]);
            let out_a = fa + wa * (1.0 - fa);
            if out_a <= 0.0 {
                continue;
            }
            let c = if fa > 0.0 { food.get_pixel((x - off) as u32, (y - off) as u32).0 } else { [255; 3] };
            for k in 0..3 {
                px[i * 4 + k] = ((c[k] as f32 * fa + 255.0 * wa * (1.0 - fa)) / out_a).round() as u8;
            }
            px[i * 4 + 3] = (out_a * 255.0).round() as u8;
        }
    }
    let mut buf = Vec::new();
    WebPEncoder::new_lossless(&mut buf)
        .encode(&px, ow as u32, oh as u32, ExtendedColorType::Rgba8)
        .map_err(|e| e.to_string())?;
    Ok(Some(buf))
}
