//! Drawing the picture area of a media card: the thumbnail, a waveform for sounds, or a plain label.

use crate::media_store::Visuals;
use crate::theme::colors::*;
use eframe::egui::{Align2, Color32, CornerRadius, FontId, Painter, Pos2, Rect, Stroke, pos2};
use fv_core::model::asset::{AssetKind, MediaAsset};

const SOUND_COLOR: Color32 = Color32::from_rgb(0x3f, 0xa8, 0x6b);

pub fn paint(painter: &Painter, rect: Rect, asset: &MediaAsset, visuals: Option<&Visuals>) {
    painter.rect_filled(rect, CornerRadius::same(5), BG_0);

    if let Some(texture) = visuals.and_then(|v| v.thumbnail.as_ref()) {
        // Keep the picture's own shape, centred in the box.
        let size = texture.size_vec2();
        let scale = (rect.width() / size.x).min(rect.height() / size.y);
        let fitted = Rect::from_center_size(rect.center(), size * scale);
        painter.image(texture.id(), fitted, Rect::from_min_max(pos2(0.0, 0.0), pos2(1.0, 1.0)), Color32::WHITE);
        return;
    }

    match (asset.kind, visuals.and_then(|v| v.waveform.as_ref())) {
        (AssetKind::Audio, Some(wave)) => paint_waveform(painter, rect.shrink(6.0), &wave.peaks),
        (kind, _) => {
            let label = match kind {
                AssetKind::Video => "Video",
                AssetKind::Audio => "Sound",
                AssetKind::Image => "Picture",
            };
            painter.text(rect.center(), Align2::CENTER_CENTER, label, FontId::proportional(12.0), TEXT_FAINT);
        }
    }
}

/// Vertical bars, one for each slice of the sound.
fn paint_waveform(painter: &Painter, rect: Rect, peaks: &[u8]) {
    if peaks.is_empty() || rect.width() < 2.0 {
        return;
    }
    let bars = (rect.width() / 2.0).floor().max(1.0) as usize;
    let per_bar = (peaks.len() as f32 / bars as f32).max(1.0);
    for i in 0..bars {
        let from = (i as f32 * per_bar) as usize;
        let to = (((i + 1) as f32 * per_bar) as usize).clamp(from + 1, peaks.len());
        let peak = peaks[from.min(peaks.len() - 1)..to].iter().copied().max().unwrap_or(0);
        // Quiet sounds still show: scale up so the loudest part fills about the box.
        let height = (f32::from(peak) / 255.0 * 3.0).clamp(0.04, 1.0) * rect.height();
        let x = rect.left() + i as f32 * 2.0 + 1.0;
        let mid = rect.center().y;
        painter.line_segment([Pos2::new(x, mid - height / 2.0), Pos2::new(x, mid + height / 2.0)], Stroke::new(1.5, SOUND_COLOR));
    }
}
