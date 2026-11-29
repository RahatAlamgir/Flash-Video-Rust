//! Products and objects: U²-Net. It finds the most eye-catching object in a picture, whatever it is. It looks at
//! pictures one at a time, so for video the answer is blended a little with the previous frame to stop flicker.

use ort::inputs;
use ort::session::Session;
use ort::value::Tensor;

use super::matter::{resize_plane, to_bytes, Matter};

/// The model's fixed picture size.
const SIZE: usize = 320;
const MEAN: [f32; 3] = [0.485, 0.456, 0.406];
const STD: [f32; 3] = [0.229, 0.224, 0.225];
/// How much of the new frame goes into the answer (the rest is the previous frame's), 1 = no smoothing.
const NEW_FRAME_SHARE: f32 = 0.6;

pub struct ProductMatter {
    session: Session,
    /// The previous frame's answer at the model's size.
    previous: Option<Vec<f32>>,
}

impl ProductMatter {
    pub fn new(session: Session) -> Self {
        ProductMatter { session, previous: None }
    }
}

impl Matter for ProductMatter {
    fn matte(&mut self, rgb: &[u8], width: usize, height: usize) -> Result<Vec<u8>, String> {
        let err = |e: ort::Error| format!("The product model failed ({e}).");

        // The picture at the model's size, as three planes of numbers (colour range stretched like the model was trained).
        let planes: Vec<Vec<f32>> = (0..3)
            .map(|c| {
                let plane: Vec<f32> = rgb.as_chunks::<3>().0.iter().map(|px| f32::from(px[c])).collect();
                resize_plane(&plane, width, height, SIZE, SIZE)
            })
            .collect();
        let top = planes.iter().flatten().copied().fold(1.0f32, f32::max);
        let mut input = Vec::with_capacity(3 * SIZE * SIZE);
        for (c, plane) in planes.iter().enumerate() {
            input.extend(plane.iter().map(|v| (v / top - MEAN[c]) / STD[c]));
        }

        let outputs = self
            .session
            .run(inputs!["input.1" => Tensor::from_array((vec![1i64, 3, SIZE as i64, SIZE as i64], input)).map_err(err)?])
            .map_err(err)?;
        // The first output is the model's best (finished) answer.
        let (_, first) = outputs[0].try_extract_tensor::<f32>().map_err(err)?;
        if first.len() != SIZE * SIZE {
            return Err("The product model gave an unexpected result.".into());
        }

        // Stretch the answer to 0..1 (the lowest value is "surely background", the highest "surely the product").
        let (low, high) = first.iter().fold((f32::MAX, f32::MIN), |(lo, hi), v| (lo.min(*v), hi.max(*v)));
        let range = (high - low).max(1e-6);
        let mut answer: Vec<f32> = first.iter().map(|v| (v - low) / range).collect();
        if let Some(before) = &self.previous {
            for (now, old) in answer.iter_mut().zip(before) {
                *now = *now * NEW_FRAME_SHARE + old * (1.0 - NEW_FRAME_SHARE);
            }
        }
        self.previous = Some(answer.clone());

        Ok(to_bytes(&resize_plane(&answer, SIZE, SIZE, width, height)))
    }
}
