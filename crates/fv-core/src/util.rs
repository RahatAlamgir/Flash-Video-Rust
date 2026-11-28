//! Small number helpers shared by the whole crate.

/// Tolerance for comparing times, so clips that touch are not treated as overlapping.
pub const EPS: f64 = 1e-4;

/// Keeps `v` between `lo` and `hi` (never panics, unlike `f64::clamp`).
pub fn clamp(v: f64, lo: f64, hi: f64) -> f64 {
    v.max(lo).min(hi)
}

/// Linear blend from `a` to `b`.
pub fn mix(a: f64, b: f64, p: f64) -> f64 {
    a + (b - a) * p
}
