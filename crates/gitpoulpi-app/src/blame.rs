//! The Blame view's neutral colour scale: the age heatmap.

use crate::diff::Rgb;

/// The age heatmap's colour: cold blue (old) through yellow to a warm
/// red-orange (recent). Explicit RGB, readable on every theme's background.
/// `heat` is 0.0 for the file's oldest line and 1.0 for its newest.
pub fn heat_rgb(heat: f32) -> Rgb {
    const STOPS: [(f32, f32, f32); 3] = [
        (60.0, 110.0, 220.0),
        (230.0, 200.0, 70.0),
        (240.0, 95.0, 60.0),
    ];
    let h = heat.clamp(0.0, 1.0) * 2.0;
    let (a, b, t) = if h < 1.0 {
        (STOPS[0], STOPS[1], h)
    } else {
        (STOPS[1], STOPS[2], h - 1.0)
    };
    let mix = |x: f32, y: f32| (x + (y - x) * t).round() as u8;
    Rgb(mix(a.0, b.0), mix(a.1, b.1), mix(a.2, b.2))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn old_is_cold_and_recent_is_warm() {
        let Rgb(ro, _, bo) = heat_rgb(0.0);
        let Rgb(rn, _, bn) = heat_rgb(1.0);
        assert!(bo > ro, "old is blue");
        assert!(rn > bn, "new is warm");
    }

    #[test]
    fn out_of_range_heat_is_clamped() {
        assert_eq!(heat_rgb(-3.0), heat_rgb(0.0));
        assert_eq!(heat_rgb(9.0), heat_rgb(1.0));
    }
}
