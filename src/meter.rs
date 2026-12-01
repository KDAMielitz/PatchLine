//! Meter maths, kept separate from drawing so it can be tested.

pub const FLOOR_DB: f32 = -60.0;

/// Linear peak (0..1+) to dBFS, floored at -60.
pub fn peak_to_db(peak: f32) -> f32 {
    if peak <= 0.001 {
        FLOOR_DB
    } else {
        (20.0 * peak.log10()).max(FLOOR_DB)
    }
}

/// Fill 0..1 for a dB value on a -60..0 scale.
pub fn db_to_fill(db: f32) -> f32 {
    ((db - FLOOR_DB) / -FLOOR_DB).clamp(0.0, 1.0)
}

/// Rise instantly, fall at a fixed rate in dB per tick.
pub fn decay(prev_db: f32, next_db: f32, fall_db: f32) -> f32 {
    if next_db >= prev_db {
        next_db
    } else {
        next_db.max(prev_db - fall_db)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn full_scale_and_silence() {
        assert!(peak_to_db(1.0).abs() < 1e-5);
        assert_eq!(peak_to_db(0.0), FLOOR_DB);
    }

    #[test]
    fn fill_scale() {
        assert_eq!(db_to_fill(-60.0), 0.0);
        assert_eq!(db_to_fill(0.0), 1.0);
        assert_eq!(db_to_fill(6.0), 1.0);
        assert!((db_to_fill(-30.0) - 0.5).abs() < 1e-6);
    }

    #[test]
    fn rises_instantly_falls_slowly() {
        assert_eq!(decay(-40.0, -10.0, 3.0), -10.0);
        assert_eq!(decay(-10.0, -60.0, 3.0), -13.0);
        assert_eq!(decay(-58.0, -60.0, 3.0), -60.0);
    }
}
