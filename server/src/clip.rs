//! Dish recognition with Chinese-CLIP ViT-B/16 (int8 ONNX), the model the phone
//! runs too (`web-src/src/dish.ts`). The NAS uses it only while the laptop worker
//! is off. Its files are copied by hand into `data_dir/ai/` and are not in git:
//! `clip.onnx`, `text.bin` (f16 text features, one 512-row per label) and
//! `dishes.json` (`{ "labels": [{ "zh": "番茄炒蛋", "food": 1000001 }, ...] }`).

use std::path::Path;

use image::imageops::FilterType;
use image::{DynamicImage, RgbImage};
use serde::Deserialize;
use tract_onnx::prelude::*;

const IN: u32 = 224;
const DIM: usize = 512;
const MEAN: [f32; 3] = [0.481_454_66, 0.457_827_5, 0.408_210_73];
const STD: [f32; 3] = [0.268_629_54, 0.261_302_58, 0.275_777_1];

#[derive(Deserialize)]
pub(crate) struct Label {
    pub zh: String,
    pub food: i64,
}

#[derive(Deserialize)]
pub(crate) struct Dishes {
    pub labels: Vec<Label>,
}

pub(crate) fn dishes(dir: &Path) -> Result<Dishes, String> {
    let raw = std::fs::read(dir.join("dishes.json")).map_err(|e| format!("dishes.json: {e}"))?;
    serde_json::from_slice(&raw).map_err(|e| format!("dishes.json: {e}"))
}

/// The best label and its score (0..1), or None when nothing is in the photo.
/// The model is loaded per call and dropped after, like the cutout fallback.
pub(crate) fn recognise(jpeg: &[u8], dir: &Path) -> Result<Option<(Label, f32)>, String> {
    let dishes = dishes(dir)?;
    let raw = std::fs::read(dir.join("text.bin")).map_err(|e| format!("text.bin: {e}"))?;
    if raw.len() != dishes.labels.len() * DIM * 2 {
        return Err("text.bin does not match dishes.json".into());
    }
    let text: Vec<f32> = raw.chunks_exact(2).map(|b| f16(u16::from_le_bytes([b[0], b[1]]))).collect();
    let model = tract_onnx::onnx()
        .model_for_path(dir.join("clip.onnx"))
        .and_then(|m| m.into_optimized())
        .and_then(|m| m.into_runnable())
        .map_err(|e| format!("clip.onnx: {e}"))?;
    let img = image::load_from_memory(jpeg).map_err(|e| e.to_string())?.to_rgb8();
    let mut best = vec![0f32; dishes.labels.len()];
    for crop in crops(&img) {
        let x = tract_ndarray::Array4::from_shape_fn((1, 3, IN as usize, IN as usize), |(_, c, y, x)| {
            (crop.get_pixel(x as u32, y as u32)[c] as f32 / 255.0 - MEAN[c]) / STD[c]
        });
        let out = model.run(tvec!(Tensor::from(x).into())).map_err(|e| e.to_string())?;
        let f = out[0].clone().into_tensor();
        let f: Vec<f32> = f.to_plain_array_view::<f32>().map_err(|e| e.to_string())?.iter().copied().collect();
        for (b, p) in best.iter_mut().zip(softmax(&f, &text)) {
            *b = b.max(p);
        }
    }
    let Some((i, &p)) = best.iter().enumerate().max_by(|a, b| a.1.total_cmp(b.1)) else { return Ok(None) };
    Ok(Some((dishes.labels.into_iter().nth(i).ok_or("no labels")?, p)))
}

/// The whole photo and five 60% crops (corners and centre), squashed to 224², so
/// one dish of a table spread still gets a close look.
fn crops(img: &RgbImage) -> Vec<RgbImage> {
    let (w, h) = img.dimensions();
    let (cw, ch) = (w * 3 / 5, h * 3 / 5);
    let whole = DynamicImage::ImageRgb8(img.clone());
    let mut out = vec![whole.resize_exact(IN, IN, FilterType::CatmullRom).to_rgb8()];
    for (x, y) in [(0, 0), (w - cw, 0), (0, h - ch), (w - cw, h - ch), ((w - cw) / 2, (h - ch) / 2)] {
        out.push(whole.crop_imm(x, y, cw, ch).resize_exact(IN, IN, FilterType::CatmullRom).to_rgb8());
    }
    out
}

/// Softmax over labels of 100 · cosine(image, label).
fn softmax(f: &[f32], text: &[f32]) -> Vec<f32> {
    let n = f.iter().map(|v| v * v).sum::<f32>().sqrt().max(1e-6);
    let logits: Vec<f32> = text.chunks_exact(DIM).map(|t| 100.0 * t.iter().zip(f).map(|(a, b)| a * b).sum::<f32>() / n).collect();
    let max = logits.iter().copied().fold(f32::MIN, f32::max);
    let e: Vec<f32> = logits.iter().map(|l| (l - max).exp()).collect();
    let sum: f32 = e.iter().sum();
    e.iter().map(|v| v / sum).collect()
}

/// IEEE half → f32 (text.bin is f16 to halve the download).
fn f16(h: u16) -> f32 {
    let sign = if h & 0x8000 != 0 { -1.0 } else { 1.0 };
    let exp = (h >> 10) & 0x1f;
    let frac = (h & 0x3ff) as f32;
    match exp {
        0 => sign * frac * 2f32.powi(-24),
        31 => if frac == 0.0 { sign * f32::INFINITY } else { f32::NAN },
        e => sign * (1.0 + frac / 1024.0) * 2f32.powi(e as i32 - 15),
    }
}

#[cfg(test)]
mod tests {
    #[test]
    fn halves_decode() {
        assert_eq!(super::f16(0x3c00), 1.0);
        assert_eq!(super::f16(0xc000), -2.0);
        assert_eq!(super::f16(0x3555), 0.333_251_95);
    }
}
