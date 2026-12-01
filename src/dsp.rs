//! Pure DSP helpers. No I/O, no allocation, safe to call on the audio thread.

pub const GAIN_MIN_DB: f32 = -60.0;
pub const GAIN_MAX_DB: f32 = 12.0;

/// dB to linear gain. At or below the floor is treated as silence.
pub fn db_to_lin(db: f32) -> f32 {
    if db <= GAIN_MIN_DB {
        0.0
    } else {
        10f32.powf(db.min(GAIN_MAX_DB) / 20.0)
    }
}

/// Convert one interleaved input frame to a stereo pair.
/// Mono is duplicated, stereo passes through, wider layouts use channels 0 and 1.
pub fn frame_to_stereo(frame: &[f32]) -> (f32, f32) {
    match frame.len() {
        0 => (0.0, 0.0),
        1 => (frame[0], frame[0]),
        _ => (frame[0], frame[1]),
    }
}

/// Write a stereo pair into one interleaved output frame.
/// Mono outputs get the average. Extra channels are silent.
pub fn stereo_to_frame(l: f32, r: f32, out: &mut [f32]) {
    match out.len() {
        0 => {}
        1 => out[0] = 0.5 * (l + r),
        _ => {
            out[0] = l;
            out[1] = r;
            for s in &mut out[2..] {
                *s = 0.0;
            }
        }
    }
}

/// Smoothed gain, one-pole, so fader moves do not click.
pub struct Smoother {
    current: f32,
    coeff: f32,
}

impl Smoother {
    pub fn new(initial: f32, coeff: f32) -> Self {
        Self { current: initial, coeff }
    }
    #[inline]
    pub fn next(&mut self, target: f32) -> f32 {
        self.current += (target - self.current) * self.coeff;
        self.current
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn db_conversion() {
        assert!((db_to_lin(0.0) - 1.0).abs() < 1e-6);
        assert!((db_to_lin(-6.0) - 0.501_187).abs() < 1e-4);
        assert!((db_to_lin(6.0) - 1.995_262).abs() < 1e-4);
        assert_eq!(db_to_lin(-60.0), 0.0);
        assert_eq!(db_to_lin(-100.0), 0.0);
        // clamped at the ceiling
        assert!((db_to_lin(40.0) - db_to_lin(GAIN_MAX_DB)).abs() < 1e-6);
    }

    #[test]
    fn mono_is_duplicated_and_stereo_passes() {
        assert_eq!(frame_to_stereo(&[0.5]), (0.5, 0.5));
        assert_eq!(frame_to_stereo(&[0.1, 0.2]), (0.1, 0.2));
        assert_eq!(frame_to_stereo(&[0.1, 0.2, 0.9, 0.9]), (0.1, 0.2));
        assert_eq!(frame_to_stereo(&[]), (0.0, 0.0));
    }

    #[test]
    fn output_mapping() {
        let mut mono = [9.0];
        stereo_to_frame(0.2, 0.4, &mut mono);
        assert!((mono[0] - 0.3).abs() < 1e-6);

        let mut six = [9.0; 6];
        stereo_to_frame(0.2, 0.4, &mut six);
        assert_eq!(six, [0.2, 0.4, 0.0, 0.0, 0.0, 0.0]);
    }

    #[test]
    fn smoother_converges_without_overshoot() {
        let mut s = Smoother::new(0.0, 0.2);
        let mut last = 0.0;
        for _ in 0..200 {
            let v = s.next(1.0);
            assert!(v >= last && v <= 1.0);
            last = v;
        }
        assert!((last - 1.0).abs() < 1e-3);
    }
}
