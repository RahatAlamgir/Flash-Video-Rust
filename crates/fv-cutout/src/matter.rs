//! What a cut-out model does: look at a picture and say, for every pixel, how much of it is the thing to keep.

use super::engine::{model_path, Target};
use super::person::PersonMatter;
use super::product::ProductMatter;
use super::runtime::open_model;

/// One model, fed one frame after another. `rgb` is `width * height * 3` bytes (red, green, blue per pixel);
/// the answer is `width * height` bytes: 0 = background, 255 = keep.
pub trait Matter {
    fn matte(&mut self, rgb: &[u8], width: usize, height: usize) -> Result<Vec<u8>, String>;
}

fn open_on(target: Target, gpu: bool) -> Result<Box<dyn Matter>, String> {
    let session = open_model(&model_path(target), gpu)?;
    Ok(match target {
        Target::Person => Box::new(PersonMatter::new(session)),
        Target::Product => Box::new(ProductMatter::new(session)),
    })
}

/// Runs on the graphics card when it can, and quietly switches to the CPU if the card can't open the model or
/// fails on a frame (the answer is the same, only slower).
struct GpuWithFallback {
    target: Target,
    gpu: Option<Box<dyn Matter>>,
    cpu: Option<Box<dyn Matter>>,
}

impl Matter for GpuWithFallback {
    fn matte(&mut self, rgb: &[u8], width: usize, height: usize) -> Result<Vec<u8>, String> {
        if let Some(gpu) = self.gpu.as_mut() {
            match gpu.matte(rgb, width, height) {
                Ok(out) => return Ok(out),
                Err(e) => {
                    eprintln!("cut-out: the graphics card failed ({e}); using the CPU instead");
                    self.gpu = None;
                }
            }
        }
        if self.cpu.is_none() {
            self.cpu = Some(open_on(self.target, false)?);
        }
        self.cpu.as_mut().expect("just opened").matte(rgb, width, height)
    }
}

/// Open the model for the target: on the graphics card if possible, else on the CPU.
pub fn open(target: Target) -> Result<Box<dyn Matter>, String> {
    if std::env::var("FLASH_CUTOUT_CPU").is_ok() {
        return open_on(target, false);
    }
    match open_on(target, true) {
        Ok(gpu) => Ok(Box::new(GpuWithFallback { target, gpu: Some(gpu), cpu: None })),
        Err(e) => {
            eprintln!("cut-out: no usable graphics card ({e}); using the CPU");
            open_on(target, false)
        }
    }
}

/// Resize one plane of floats (`src_w` x `src_h`) to `dst_w` x `dst_h`, smoothly (bilinear).
pub fn resize_plane(src: &[f32], src_w: usize, src_h: usize, dst_w: usize, dst_h: usize) -> Vec<f32> {
    let mut out = vec![0f32; dst_w * dst_h];
    let (sx, sy) = (src_w as f32 / dst_w as f32, src_h as f32 / dst_h as f32);
    for y in 0..dst_h {
        let fy = ((y as f32 + 0.5) * sy - 0.5).clamp(0.0, (src_h - 1) as f32);
        let (y0, wy) = (fy.floor() as usize, fy.fract());
        let y1 = (y0 + 1).min(src_h - 1);
        for x in 0..dst_w {
            let fx = ((x as f32 + 0.5) * sx - 0.5).clamp(0.0, (src_w - 1) as f32);
            let (x0, wx) = (fx.floor() as usize, fx.fract());
            let x1 = (x0 + 1).min(src_w - 1);
            let top = src[y0 * src_w + x0] * (1.0 - wx) + src[y0 * src_w + x1] * wx;
            let bottom = src[y1 * src_w + x0] * (1.0 - wx) + src[y1 * src_w + x1] * wx;
            out[y * dst_w + x] = top * (1.0 - wy) + bottom * wy;
        }
    }
    out
}

/// 0.0..1.0 floats to bytes.
pub fn to_bytes(plane: &[f32]) -> Vec<u8> {
    plane.iter().map(|v| (v.clamp(0.0, 1.0) * 255.0 + 0.5) as u8).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn resizing_keeps_a_flat_plane_flat_and_a_ramp_a_ramp() {
        let flat = resize_plane(&[0.5; 16], 4, 4, 9, 7);
        assert!(flat.iter().all(|v| (v - 0.5).abs() < 1e-6));
        let ramp: Vec<f32> = (0..4).flat_map(|_| [0.0, 0.33, 0.66, 1.0]).collect();
        let big = resize_plane(&ramp, 4, 4, 8, 4);
        assert!(big[0] < 0.1 && big[7] > 0.9 && big.windows(2).take(7).all(|w| w[1] >= w[0]));
    }

    #[test]
    fn floats_become_bytes_within_range() {
        assert_eq!(to_bytes(&[-1.0, 0.0, 0.5, 1.0, 2.0]), [0, 0, 128, 255, 255]);
    }
}
