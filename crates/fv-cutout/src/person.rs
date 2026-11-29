//! People: Robust Video Matting (MobileNetV3). It carries a memory from frame to frame, so the edge around hair and
//! shoulders stays steady instead of flickering. Input: the frame as 0..1 floats; output: how "person" each pixel is.

use ort::inputs;
use ort::session::Session;
use ort::value::Tensor;

use super::matter::{to_bytes, Matter};

/// The model's memory between frames: its shape and numbers (four of them).
type Memory = (Vec<i64>, Vec<f32>);

pub struct PersonMatter {
    session: Session,
    memory: [Memory; 4],
}

/// The model wants the frame it works on to be about this many pixels on its long side (it refines the edges
/// at full size afterwards).
const WORKING_SIZE: f32 = 512.0;

impl PersonMatter {
    pub fn new(session: Session) -> Self {
        let empty = || (vec![1i64, 1, 1, 1], vec![0f32]);
        PersonMatter { session, memory: [empty(), empty(), empty(), empty()] }
    }
}

impl Matter for PersonMatter {
    fn matte(&mut self, rgb: &[u8], width: usize, height: usize) -> Result<Vec<u8>, String> {
        let pixels = width * height;
        // Red, green and blue as separate planes of 0..1 numbers.
        let mut source = vec![0f32; pixels * 3];
        for (i, px) in rgb.as_chunks::<3>().0.iter().enumerate() {
            source[i] = f32::from(px[0]) / 255.0;
            source[pixels + i] = f32::from(px[1]) / 255.0;
            source[2 * pixels + i] = f32::from(px[2]) / 255.0;
        }
        let ratio = (WORKING_SIZE / width.max(height) as f32).min(1.0);
        let err = |e: ort::Error| format!("The person model failed ({e}).");

        let tensor = |shape: &[i64], data: &[f32]| Tensor::from_array((shape.to_vec(), data.to_vec())).map_err(err);
        let outputs = self
            .session
            .run(inputs![
                "src" => tensor(&[1, 3, height as i64, width as i64], &source)?,
                "r1i" => tensor(&self.memory[0].0, &self.memory[0].1)?,
                "r2i" => tensor(&self.memory[1].0, &self.memory[1].1)?,
                "r3i" => tensor(&self.memory[2].0, &self.memory[2].1)?,
                "r4i" => tensor(&self.memory[3].0, &self.memory[3].1)?,
                "downsample_ratio" => tensor(&[1], &[ratio])?,
            ])
            .map_err(err)?;

        let (_, alpha) = outputs["pha"].try_extract_tensor::<f32>().map_err(err)?;
        if alpha.len() != pixels {
            return Err("The person model gave an unexpected result.".into());
        }
        let matte = to_bytes(alpha);

        for (slot, name) in self.memory.iter_mut().zip(["r1o", "r2o", "r3o", "r4o"]) {
            let (shape, data) = outputs[name].try_extract_tensor::<f32>().map_err(err)?;
            *slot = (shape.iter().copied().collect(), data.to_vec());
        }
        Ok(matte)
    }
}
