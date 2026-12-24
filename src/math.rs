//! Pure `core` `f64` math used by the EQ: `exp`, `ln`, `pow10`, `sin`,
//! `cos` and `sinh`, with no `std` dependency.

/// e^x, accurate to about 1e-16 relative.
pub fn exp(x: f64) -> f64 {
    if x.is_nan() {
        return x;
    }
    if x > 709.0 {
        return f64::INFINITY;
    }
    if x < -745.0 {
        return 0.0;
    }
    let k = (x * core::f64::consts::LOG2_E + if x < 0.0 { -0.5 } else { 0.5 }) as i64;
    let r = x - k as f64 * core::f64::consts::LN_2;
    let mut term = 1.0;
    let mut sum = 1.0;
    let mut n = 1;
    while n <= 18 {
        term *= r / n as f64;
        sum += term;
        n += 1;
    }
    scale(sum, k)
}

fn scale(x: f64, k: i64) -> f64 {
    let (mut x, mut k) = (x, k);
    while k > 1000 {
        x *= f64::from_bits(((1000 + 1023) as u64) << 52);
        k -= 1000;
    }
    while k < -1000 {
        x *= f64::from_bits(((-1000 + 1023) as u64) << 52);
        k += 1000;
    }
    x * f64::from_bits(((k + 1023) as u64) << 52)
}

/// The natural logarithm of x (> 0), accurate to about 1e-16 relative.
pub fn ln(x: f64) -> f64 {
    if x.is_nan() {
        return x;
    }
    if x <= 0.0 {
        return if x == 0.0 {
            f64::NEG_INFINITY
        } else {
            f64::NAN
        };
    }
    if x.is_infinite() {
        return x;
    }
    let bits = x.to_bits();
    let mut k = ((bits >> 52) & 0x7ff) as i64 - 1023;
    let mut m = f64::from_bits((bits & 0x000f_ffff_ffff_ffff) | (1023u64 << 52));
    if k == -1023 {
        let two_54 = f64::from_bits((1023u64 + 54) << 52);
        return ln(x * two_54) - 54.0 * core::f64::consts::LN_2;
    }
    if m > core::f64::consts::SQRT_2 {
        m /= 2.0;
        k += 1;
    }
    let s = (m - 1.0) / (m + 1.0);
    let s2 = s * s;
    let mut term = s;
    let mut sum = 0.0;
    let mut n = 0;
    while n < 20 {
        sum += term / (2 * n + 1) as f64;
        term *= s2;
        n += 1;
    }
    2.0 * sum + k as f64 * core::f64::consts::LN_2
}

/// 10^x.
pub fn pow10(x: f64) -> f64 {
    exp(x * core::f64::consts::LN_10)
}

const PIO2: f64 = core::f64::consts::FRAC_PI_2;
const PIO2_HI: f64 = core::f64::consts::FRAC_PI_2;
const PIO2_LO: f64 = 6.123_233_995_736_766e-17;
const TAU: f64 = core::f64::consts::TAU;
const TAU_HI: f64 = core::f64::consts::TAU;
const TAU_LO: f64 = 2.449_293_598_294_706_4e-16;

fn trunc_i64(x: f64) -> i64 {
    x as i64
}

fn round_i64(x: f64) -> i64 {
    if x >= 0.0 {
        (x + 0.5) as i64
    } else {
        (x - 0.5) as i64
    }
}

fn rem_pio2(x: f64) -> (i32, f64) {
    let mut y = x;
    if y.abs() > 1.0e6 {
        let k = trunc_i64(y / TAU) as f64;
        y = (y - k * TAU_HI) - k * TAU_LO;
    }
    let n = round_i64(y / PIO2);
    let r = (y - n as f64 * PIO2_HI) - n as f64 * PIO2_LO;
    (n as i32, r)
}

fn sin_kernel(x: f64) -> f64 {
    let z = x * x;
    let mut p = -1.0 / 121_645_100_408_832_000.0;
    p = 1.0 / 355_687_428_096_000.0 + z * p;
    p = -1.0 / 1_307_674_368_000.0 + z * p;
    p = 1.0 / 6_227_020_800.0 + z * p;
    p = -1.0 / 39_916_800.0 + z * p;
    p = 1.0 / 362_880.0 + z * p;
    p = -1.0 / 5040.0 + z * p;
    p = 1.0 / 120.0 + z * p;
    p = -1.0 / 6.0 + z * p;
    x * (1.0 + z * p)
}

fn cos_kernel(x: f64) -> f64 {
    let z = x * x;
    let mut p = 1.0 / 2_432_902_008_176_640_000.0;
    p = -1.0 / 6_402_373_705_728_000.0 + z * p;
    p = 1.0 / 20_922_789_888_000.0 + z * p;
    p = -1.0 / 87_178_291_200.0 + z * p;
    p = 1.0 / 479_001_600.0 + z * p;
    p = -1.0 / 3_628_800.0 + z * p;
    p = 1.0 / 40320.0 + z * p;
    p = -1.0 / 720.0 + z * p;
    p = 1.0 / 24.0 + z * p;
    p = -0.5 + z * p;
    1.0 + z * p
}

/// Sine of x in radians.
pub fn sin(x: f64) -> f64 {
    if !x.is_finite() {
        return f64::NAN;
    }
    let (n, r) = rem_pio2(x);
    match n & 3 {
        0 => sin_kernel(r),
        1 => cos_kernel(r),
        2 => -sin_kernel(r),
        _ => -cos_kernel(r),
    }
}

/// Cosine of x in radians.
pub fn cos(x: f64) -> f64 {
    if !x.is_finite() {
        return f64::NAN;
    }
    let (n, r) = rem_pio2(x);
    match n & 3 {
        0 => cos_kernel(r),
        1 => -sin_kernel(r),
        2 => -cos_kernel(r),
        _ => sin_kernel(r),
    }
}

/// Hyperbolic sine of x.
pub fn sinh(x: f64) -> f64 {
    if !x.is_finite() {
        return x;
    }
    let ax = x.abs();
    if ax < 1.0e-8 {
        return x;
    }
    if ax < 0.5 {
        let z = x * x;
        let mut p = 1.0 / 6_227_020_800.0;
        p = 1.0 / 39_916_800.0 + z * p;
        p = 1.0 / 362_880.0 + z * p;
        p = 1.0 / 5040.0 + z * p;
        p = 1.0 / 120.0 + z * p;
        p = 1.0 / 6.0 + z * p;
        return x * (1.0 + z * p);
    }
    if ax > 20.0 {
        let e = exp(ax);
        let s = 0.5 * e;
        return if x < 0.0 { -s } else { s };
    }
    let e = exp(x);
    0.5 * (e - 1.0 / e)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn close(got: f64, expected: f64) {
        let abs = (got - expected).abs();
        let scale = expected.abs().max(1.0);
        assert!(
            abs < 1e-12 || abs / scale < 1e-12,
            "got {got} expected {expected} abs {abs}"
        );
        if expected.abs() > 1e-8 {
            let rel = abs / expected.abs();
            assert!(rel < 1e-12, "got {got} expected {expected} rel {rel}");
        } else {
            assert!(abs < 1e-12, "got {got} expected {expected} abs {abs}");
        }
    }

    #[test]
    fn exp_matches_std() {
        let mut x = -20.0;
        while x <= 20.0 {
            close(exp(x), x.exp());
            x += 0.05;
        }
        close(exp(0.0), 1.0);
        close(exp(1.0), std::f64::consts::E);
    }

    #[test]
    fn ln_matches_std() {
        let mut x = 1.0e-6;
        while x <= 1.0e6 {
            close(ln(x), x.ln());
            x *= 1.07;
        }
        close(ln(1.0), 0.0);
        close(ln(std::f64::consts::E), 1.0);
    }

    #[test]
    fn pow10_matches_std() {
        let mut x = -4.0;
        while x <= 4.0 {
            close(pow10(x), 10f64.powf(x));
            x += 0.05;
        }
        close(pow10(0.0), 1.0);
        close(pow10(1.0), 10.0);
        close(pow10(-12.0 / 40.0), 10f64.powf(-12.0 / 40.0));
        close(pow10(12.0 / 40.0), 10f64.powf(12.0 / 40.0));
    }

    #[test]
    fn sin_cos_match_std() {
        let mut x = -8.0;
        while x <= 8.0 {
            close(sin(x), x.sin());
            close(cos(x), x.cos());
            x += 0.001;
        }
        for sr in [44100.0, 48000.0, 96000.0, 768000.0] {
            for freq in [10.0, 20.0, 31.5, 80.0, 1000.0, 16000.0, sr * 0.45] {
                let w0 = TAU * freq / sr;
                close(sin(w0), w0.sin());
                close(cos(w0), w0.cos());
            }
        }
        close(sin(0.0), 0.0);
        close(cos(0.0), 1.0);
    }

    #[test]
    fn sinh_matches_std() {
        let mut x = -8.0;
        while x <= 8.0 {
            close(sinh(x), x.sinh());
            x += 0.01;
        }
        close(sinh(0.0), 0.0);
        close(sinh(0.34657359027997264), 0.34657359027997264_f64.sinh());
    }
}
