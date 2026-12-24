//! Octave-spaced peaking EQ and RBJ high-pass biquads.

use crate::math::{cos, ln, pow10, sin, sinh};

/// Default sample rate when a caller passes 0.
pub const DEFAULT_SR: u32 = 48_000;
/// Highest sample rate used after sanitizing.
pub const MAX_SR: u32 = 768_000;
/// Lowest configure sample rate where Nyquist headroom exceeds 10 Hz.
pub const MIN_SR: u32 = 23;
/// Number of peaking bands.
pub const EQ_BAND_COUNT: usize = 10;
/// Default high-pass cutoff in Hz.
pub const DEFAULT_HPF_HZ: f64 = 80.0;
/// Butterworth high-pass Q.
pub const DEFAULT_HPF_Q: f64 = core::f64::consts::FRAC_1_SQRT_2;
/// Fallback Q when the octave bandwidth is degenerate.
pub const FALLBACK_Q: f64 = core::f64::consts::SQRT_2;
/// Lowest allowed high-pass cutoff in Hz.
pub const HPF_HZ_MIN: f64 = 20.0;
/// Highest allowed high-pass cutoff in Hz.
pub const HPF_HZ_MAX: f64 = 400.0;
/// Lowest allowed band gain in dB.
pub const GAIN_DB_MIN: f64 = -12.0;
/// Highest allowed band gain in dB.
pub const GAIN_DB_MAX: f64 = 12.0;

/// Default octave-spaced band centres in Hz.
pub const BAND_FREQS: [f64; EQ_BAND_COUNT] = [
    31.5, 63.0, 125.0, 250.0, 500.0, 1000.0, 2000.0, 4000.0, 8000.0, 16000.0,
];

/// Manifest param names for the ten band gains, low to high.
pub const BAND_GAIN_PARAMS: [&str; EQ_BAND_COUNT] = [
    "gain_31_5_hz_db",
    "gain_63_hz_db",
    "gain_125_hz_db",
    "gain_250_hz_db",
    "gain_500_hz_db",
    "gain_1k_hz_db",
    "gain_2k_hz_db",
    "gain_4k_hz_db",
    "gain_8k_hz_db",
    "gain_16k_hz_db",
];

/// Every param name the filter reads, in manifest order.
pub const PARAM_NAMES: [&str; 13] = [
    "hpf_enabled",
    "hpf_hz",
    "eq_enabled",
    "gain_31_5_hz_db",
    "gain_63_hz_db",
    "gain_125_hz_db",
    "gain_250_hz_db",
    "gain_500_hz_db",
    "gain_1k_hz_db",
    "gain_2k_hz_db",
    "gain_4k_hz_db",
    "gain_8k_hz_db",
    "gain_16k_hz_db",
];

const TAU: f64 = core::f64::consts::TAU;

/// Why `configure` refused a setup.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ConfigError {
    /// `sample_rate` was below `MIN_SR`.
    SampleRate,
    /// `channels` was not 1 or 2.
    Channels,
    /// A numeric param was NaN or infinite.
    NonFinite,
}

impl ConfigError {
    /// A short message for the host.
    pub fn message(self, channels: u32) -> &'static str {
        match self {
            Self::SampleRate => "sample_rate must be at least 23 Hz",
            Self::Channels => {
                if channels == 0 {
                    "channels must be 1 or 2, got 0"
                } else {
                    "channels must be 1 or 2"
                }
            }
            Self::NonFinite => "numeric params must be finite",
        }
    }
}

/// Host-facing filter settings before clamping.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct ParametricEqParams {
    /// Run the high-pass before the bands.
    pub hpf_enabled: bool,
    /// High-pass cutoff in Hz.
    pub hpf_hz: f64,
    /// Run the ten peaking bands.
    pub eq_enabled: bool,
    /// Band gains in dB, low to high.
    pub gains_db: [f64; EQ_BAND_COUNT],
}

impl Default for ParametricEqParams {
    fn default() -> Self {
        Self {
            hpf_enabled: false,
            hpf_hz: DEFAULT_HPF_HZ,
            eq_enabled: true,
            gains_db: [0.0; EQ_BAND_COUNT],
        }
    }
}

impl ParametricEqParams {
    /// True when every numeric field is finite.
    pub fn is_finite(self) -> bool {
        if !self.hpf_hz.is_finite() {
            return false;
        }
        let mut i = 0;
        while i < EQ_BAND_COUNT {
            if !self.gains_db[i].is_finite() {
                return false;
            }
            i += 1;
        }
        true
    }

    fn clamped(self) -> Self {
        let mut gains_db = self.gains_db;
        let mut i = 0;
        while i < EQ_BAND_COUNT {
            gains_db[i] = gains_db[i].clamp(GAIN_DB_MIN, GAIN_DB_MAX);
            i += 1;
        }
        Self {
            hpf_enabled: self.hpf_enabled,
            hpf_hz: self.hpf_hz.clamp(HPF_HZ_MIN, HPF_HZ_MAX),
            eq_enabled: self.eq_enabled,
            gains_db,
        }
    }
}

/// `48000` if `sr == 0`, `768000` if `sr > 768000`, else `sr`.
pub fn sanitize_sr(sr: u32) -> u32 {
    if sr == 0 {
        DEFAULT_SR
    } else if sr > MAX_SR {
        MAX_SR
    } else {
        sr
    }
}

/// Clamp `freq_hz` to `[10.0, sanitize_sr(sr) as f64 * 0.45]`.
pub fn nyquist_limit(freq_hz: f64, sr: u32) -> f64 {
    let hi = sanitize_sr(sr) as f64 * 0.45;
    let lo = 10.0_f64.min(hi);
    freq_hz.clamp(lo, hi)
}

/// Octave-band Q at `freq_hz` and sample rate `sr`.
pub fn octave_q(freq_hz: f64, sr: u32) -> f64 {
    let fc = nyquist_limit(freq_hz, sr);
    let w0 = TAU * fc / sanitize_sr(sr) as f64;
    let sinw = sin(w0);
    if sinw.abs() < 1e-12 {
        return FALLBACK_Q;
    }
    let shaped = sinh((ln(2.0) / 2.0) * w0 / sinw);
    if shaped <= 0.0 {
        FALLBACK_Q
    } else {
        1.0 / (2.0 * shaped)
    }
}

/// Transposed Direct Form II biquad.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Biquad {
    /// Feedforward 0.
    pub b0: f64,
    /// Feedforward 1.
    pub b1: f64,
    /// Feedforward 2.
    pub b2: f64,
    /// Feedback 1, already normalised by `a0`.
    pub a1: f64,
    /// Feedback 2, already normalised by `a0`.
    pub a2: f64,
    /// First delay state.
    pub z1: f64,
    /// Second delay state.
    pub z2: f64,
}

impl Default for Biquad {
    fn default() -> Self {
        Self::identity()
    }
}

impl Biquad {
    /// Pass-through coefficients with zero state.
    pub const fn identity() -> Self {
        Self {
            b0: 1.0,
            b1: 0.0,
            b2: 0.0,
            a1: 0.0,
            a2: 0.0,
            z1: 0.0,
            z2: 0.0,
        }
    }

    /// Replace coefficients and keep delay state.
    pub fn set_coeffs(&mut self, other: Self) {
        self.b0 = other.b0;
        self.b1 = other.b1;
        self.b2 = other.b2;
        self.a1 = other.a1;
        self.a2 = other.a2;
    }

    /// Zero the delay state.
    pub fn reset(&mut self) {
        self.z1 = 0.0;
        self.z2 = 0.0;
    }

    /// One sample. Non-finite input or output becomes 0 and clears state.
    pub fn step(&mut self, x: f64) -> f64 {
        let xin = if x.is_finite() { x } else { 0.0 };
        let y = self.b0 * xin + self.z1;
        self.z1 = self.b1 * xin - self.a1 * y + self.z2;
        self.z2 = self.b2 * xin - self.a2 * y;
        if y.is_finite() {
            y
        } else {
            self.z1 = 0.0;
            self.z2 = 0.0;
            0.0
        }
    }

    /// RBJ high-pass at `freq_hz`.
    pub fn highpass(freq_hz: f64, q: f64, sr: u32) -> Self {
        let fc = nyquist_limit(freq_hz, sr);
        let qq = if q > 0.05 { q } else { DEFAULT_HPF_Q };
        let w0 = TAU * fc / sanitize_sr(sr) as f64;
        let cosw = cos(w0);
        let alpha = sin(w0) / (2.0 * qq);
        let b0 = (1.0 + cosw) * 0.5;
        let b1 = -(1.0 + cosw);
        let b2 = (1.0 + cosw) * 0.5;
        let a0 = 1.0 + alpha;
        let a1 = -2.0 * cosw;
        let a2 = 1.0 - alpha;
        normalize_biquad(b0, b1, b2, a0, a1, a2)
    }

    /// RBJ peaking EQ at `freq_hz`. Near-zero gain is identity.
    pub fn peaking(freq_hz: f64, q: f64, gain_db: f64, sr: u32) -> Self {
        if gain_db.abs() < 1e-9 {
            return Self::identity();
        }
        let fc = nyquist_limit(freq_hz, sr);
        let qq = if q > 0.05 { q } else { 1.0 };
        let a = pow10(gain_db / 40.0);
        let w0 = TAU * fc / sanitize_sr(sr) as f64;
        let cosw = cos(w0);
        let alpha = sin(w0) / (2.0 * qq);
        let b0 = 1.0 + alpha * a;
        let b1 = -2.0 * cosw;
        let b2 = 1.0 - alpha * a;
        let a0 = 1.0 + alpha / a;
        let a1 = -2.0 * cosw;
        let a2 = 1.0 - alpha / a;
        normalize_biquad(b0, b1, b2, a0, a1, a2)
    }
}

/// Divide by `a0`, or identity when `a0` is tiny.
pub fn normalize_biquad(b0: f64, b1: f64, b2: f64, a0: f64, a1: f64, a2: f64) -> Biquad {
    if a0.abs() < 1e-18 {
        return Biquad::identity();
    }
    Biquad {
        b0: b0 / a0,
        b1: b1 / a0,
        b2: b2 / a0,
        a1: a1 / a0,
        a2: a2 / a0,
        z1: 0.0,
        z2: 0.0,
    }
}

/// Independent left and right biquads that share coefficients.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct StereoBiquad {
    /// Left channel.
    pub left: Biquad,
    /// Right channel.
    pub right: Biquad,
}

impl StereoBiquad {
    /// Pass-through pair.
    pub const fn identity() -> Self {
        Self {
            left: Biquad::identity(),
            right: Biquad::identity(),
        }
    }

    /// Copy coefficients onto both channels and keep delay state.
    pub fn set_coeffs(&mut self, coeffs: Biquad) {
        self.left.set_coeffs(coeffs);
        self.right.set_coeffs(coeffs);
    }

    /// Zero both channels.
    pub fn reset(&mut self) {
        self.left.reset();
        self.right.reset();
    }

    /// Filter one left sample.
    pub fn step_left(&mut self, x: f64) -> f64 {
        self.left.step(x)
    }

    /// Filter one right sample.
    pub fn step_right(&mut self, x: f64) -> f64 {
        self.right.step(x)
    }
}

/// Configured 10-band EQ with optional high-pass.
#[derive(Clone, Debug)]
pub struct ParametricEq {
    sample_rate: u32,
    channels: u32,
    configured: bool,
    params: ParametricEqParams,
    hpf: StereoBiquad,
    bands: [StereoBiquad; EQ_BAND_COUNT],
}

impl Default for ParametricEq {
    fn default() -> Self {
        Self::new()
    }
}

impl ParametricEq {
    /// Unconfigured filter that passes samples through after sanitizing.
    pub const fn new() -> Self {
        Self {
            sample_rate: DEFAULT_SR,
            channels: 1,
            configured: false,
            params: ParametricEqParams {
                hpf_enabled: false,
                hpf_hz: DEFAULT_HPF_HZ,
                eq_enabled: true,
                gains_db: [0.0; EQ_BAND_COUNT],
            },
            hpf: StereoBiquad::identity(),
            bands: [StereoBiquad::identity(); EQ_BAND_COUNT],
        }
    }

    /// Current clamped params.
    pub fn params(&self) -> ParametricEqParams {
        self.params
    }

    /// Sample rate from the last successful configure.
    pub fn sample_rate(&self) -> u32 {
        self.sample_rate
    }

    /// Channel count from the last successful configure.
    pub fn channels(&self) -> u32 {
        self.channels
    }

    /// High-pass coefficients (left channel).
    pub fn hpf_biquad(&self) -> Biquad {
        self.hpf.left
    }

    /// Band coefficients (left channel).
    pub fn band_biquad(&self, index: usize) -> Biquad {
        self.bands[index].left
    }

    /// Apply settings. Keeps delay state when rate and channels stay the same.
    pub fn configure(
        &mut self,
        sample_rate: u32,
        channels: u32,
        params: ParametricEqParams,
    ) -> Result<(), ConfigError> {
        if sample_rate < MIN_SR {
            return Err(ConfigError::SampleRate);
        }
        if channels != 1 && channels != 2 {
            return Err(ConfigError::Channels);
        }
        if !params.is_finite() {
            return Err(ConfigError::NonFinite);
        }
        let sr = sanitize_sr(sample_rate);
        let reset = !self.configured || self.sample_rate != sr || self.channels != channels;
        self.sample_rate = sr;
        self.channels = channels;
        self.configured = true;
        self.params = params.clamped();
        self.rebuild(reset);
        Ok(())
    }

    fn rebuild(&mut self, reset: bool) {
        let sr = self.sample_rate;
        let hpf = Biquad::highpass(self.params.hpf_hz, DEFAULT_HPF_Q, sr);
        self.hpf.set_coeffs(hpf);
        let mut i = 0;
        while i < EQ_BAND_COUNT {
            let q = octave_q(BAND_FREQS[i], sr);
            let band = Biquad::peaking(BAND_FREQS[i], q, self.params.gains_db[i], sr);
            self.bands[i].set_coeffs(band);
            i += 1;
        }
        if reset {
            self.reset();
        }
    }

    /// Zero every biquad delay.
    pub fn reset(&mut self) {
        self.hpf.reset();
        let mut i = 0;
        while i < EQ_BAND_COUNT {
            self.bands[i].reset();
            i += 1;
        }
    }

    /// Filter interleaved samples in place.
    pub fn process(&mut self, samples: &mut [f32]) {
        if !self.configured {
            sanitize_passthrough(samples);
            return;
        }
        if self.channels == 1 {
            for sample in samples.iter_mut() {
                *sample = self.step_channel(*sample, true) as f32;
            }
            return;
        }
        let frames = samples.len() / 2;
        let mut i = 0;
        while i < frames {
            let left = samples[i * 2];
            let right = samples[i * 2 + 1];
            samples[i * 2] = self.step_channel(left, true) as f32;
            samples[i * 2 + 1] = self.step_channel(right, false) as f32;
            i += 1;
        }
        if samples.len() % 2 == 1 {
            let last = samples.len() - 1;
            let x = samples[last];
            samples[last] = if x.is_finite() { x } else { 0.0 };
        }
    }

    fn step_channel(&mut self, x: f32, left: bool) -> f64 {
        if !x.is_finite() {
            return 0.0;
        }
        let mut y = f64::from(x);
        if self.params.hpf_enabled {
            y = if left {
                self.hpf.step_left(y)
            } else {
                self.hpf.step_right(y)
            };
        }
        if self.params.eq_enabled {
            let mut i = 0;
            while i < EQ_BAND_COUNT {
                y = if left {
                    self.bands[i].step_left(y)
                } else {
                    self.bands[i].step_right(y)
                };
                i += 1;
            }
        }
        if y.is_finite() { y } else { 0.0 }
    }
}

fn sanitize_passthrough(samples: &mut [f32]) {
    for sample in samples.iter_mut() {
        if !sample.is_finite() {
            *sample = 0.0;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn configured(params: ParametricEqParams, sr: u32, channels: u32) -> ParametricEq {
        let mut eq = ParametricEq::new();
        eq.configure(sr, channels, params).unwrap();
        eq
    }

    fn process_all(eq: &mut ParametricEq, input: &[f32]) -> Vec<f32> {
        let mut out = input.to_vec();
        eq.process(&mut out);
        out
    }

    fn max_abs_err(a: &[f32], b: &[f32]) -> f32 {
        a.iter()
            .zip(b.iter())
            .map(|(x, y)| (x - y).abs())
            .fold(0.0, f32::max)
    }

    fn sine(freq: f64, sr: u32, n: usize, amp: f32) -> Vec<f32> {
        (0..n)
            .map(|i| {
                let t = i as f64 / sr as f64;
                (amp as f64 * (core::f64::consts::TAU * freq * t).sin()) as f32
            })
            .collect()
    }

    fn rms(samples: &[f32]) -> f64 {
        let mut sum = 0.0;
        for s in samples {
            sum += f64::from(*s) * f64::from(*s);
        }
        (sum / samples.len() as f64).sqrt()
    }

    fn gain_db(eq: &mut ParametricEq, freq: f64, sr: u32) -> f64 {
        let n = sr as usize;
        let skip = sr as usize / 5;
        let input = sine(freq, sr, n, 0.25);
        let output = process_all(eq, &input);
        let gin = rms(&input[skip..]);
        let gout = rms(&output[skip..]);
        20.0 * (gout / gin).log10()
    }

    fn ref_octave_q(freq_hz: f64, sr: u32) -> f64 {
        let fc = nyquist_limit(freq_hz, sr);
        let w0 = core::f64::consts::TAU * fc / sanitize_sr(sr) as f64;
        let sinw = w0.sin();
        if sinw.abs() < 1e-12 {
            return FALLBACK_Q;
        }
        let shaped = ((2.0_f64.ln() / 2.0) * w0 / sinw).sinh();
        if shaped <= 0.0 {
            FALLBACK_Q
        } else {
            1.0 / (2.0 * shaped)
        }
    }

    fn ref_normalize(b0: f64, b1: f64, b2: f64, a0: f64, a1: f64, a2: f64) -> Biquad {
        if a0.abs() < 1e-18 {
            return Biquad::identity();
        }
        Biquad {
            b0: b0 / a0,
            b1: b1 / a0,
            b2: b2 / a0,
            a1: a1 / a0,
            a2: a2 / a0,
            z1: 0.0,
            z2: 0.0,
        }
    }

    fn ref_peaking(freq_hz: f64, q: f64, gain_db: f64, sr: u32) -> Biquad {
        if gain_db.abs() < 1e-9 {
            return Biquad::identity();
        }
        let fc = nyquist_limit(freq_hz, sr);
        let qq = if q > 0.05 { q } else { 1.0 };
        let a = 10f64.powf(gain_db / 40.0);
        let w0 = core::f64::consts::TAU * fc / sr as f64;
        let cosw = w0.cos();
        let alpha = w0.sin() / (2.0 * qq);
        ref_normalize(
            1.0 + alpha * a,
            -2.0 * cosw,
            1.0 - alpha * a,
            1.0 + alpha / a,
            -2.0 * cosw,
            1.0 - alpha / a,
        )
    }

    fn assert_coeffs(got: Biquad, expected: Biquad) {
        let pairs = [
            (got.b0, expected.b0),
            (got.b1, expected.b1),
            (got.b2, expected.b2),
            (got.a1, expected.a1),
            (got.a2, expected.a2),
        ];
        for (g, e) in pairs {
            assert!((g - e).abs() < 1e-10, "coeff {g} vs {e}");
        }
    }

    #[test]
    fn octave_q_matches_reference() {
        for sr in [44100, 48000, 96000] {
            for freq in BAND_FREQS {
                let got = octave_q(freq, sr);
                let expected = ref_octave_q(freq, sr);
                assert!(
                    (got - expected).abs() < 1e-12,
                    "octave_q({freq}, {sr}) {got} vs {expected}"
                );
            }
        }
    }

    #[test]
    fn identity_bypass_leaves_impulse_and_sine() {
        let params = ParametricEqParams {
            hpf_enabled: false,
            eq_enabled: true,
            ..ParametricEqParams::default()
        };
        let mut eq = configured(params, 48000, 1);
        let mut impulse = vec![0.0f32; 64];
        impulse[0] = 1.0;
        let out = process_all(&mut eq, &impulse);
        assert!(max_abs_err(&out, &impulse) < 1e-6);

        eq.reset();
        let input = sine(1000.0, 48000, 4800, 0.5);
        let out = process_all(&mut eq, &input);
        assert!(max_abs_err(&out, &input) < 1e-6);
    }

    #[test]
    fn highpass_80hz_response() {
        let params = ParametricEqParams {
            hpf_enabled: true,
            hpf_hz: 80.0,
            eq_enabled: false,
            ..ParametricEqParams::default()
        };
        let mut eq = configured(params, 48000, 1);
        let g20 = gain_db(&mut eq, 20.0, 48000);
        eq.reset();
        let g80 = gain_db(&mut eq, 80.0, 48000);
        eq.reset();
        let g1k = gain_db(&mut eq, 1000.0, 48000);
        assert!(g20 < -20.0, "20 Hz gain {g20}");
        assert!((g80 + 3.0).abs() < 0.25, "80 Hz gain {g80}");
        assert!(g1k.abs() < 0.1, "1 kHz gain {g1k}");
    }

    #[test]
    fn peaking_1k_matches_reference() {
        for gain in [6.0, -6.0] {
            let q = octave_q(1000.0, 48000);
            let got = Biquad::peaking(1000.0, q, gain, 48000);
            let expected = ref_peaking(1000.0, q, gain, 48000);
            assert_coeffs(got, expected);

            let mut params = ParametricEqParams {
                hpf_enabled: false,
                eq_enabled: true,
                ..ParametricEqParams::default()
            };
            params.gains_db[5] = gain;
            let mut eq = configured(params, 48000, 1);
            assert_coeffs(eq.band_biquad(5), expected);
            let measured = gain_db(&mut eq, 1000.0, 48000);
            assert!(
                (measured - gain).abs() < 0.1,
                "gain {gain} measured {measured}"
            );
        }
    }

    #[test]
    fn clamps_hpf_and_gains() {
        let mut params = ParametricEqParams {
            hpf_hz: 5.0,
            ..ParametricEqParams::default()
        };
        params.gains_db[0] = -20.0;
        params.gains_db[1] = 20.0;
        let mut eq = ParametricEq::new();
        eq.configure(48000, 1, params).unwrap();
        assert_eq!(eq.params().hpf_hz, 20.0);
        assert_eq!(eq.params().gains_db[0], -12.0);
        assert_eq!(eq.params().gains_db[1], 12.0);

        params.hpf_hz = 1000.0;
        eq.configure(48000, 1, params).unwrap();
        assert_eq!(eq.params().hpf_hz, 400.0);
    }

    #[test]
    fn rejects_invalid_config() {
        let mut eq = ParametricEq::new();
        let params = ParametricEqParams::default();
        assert_eq!(eq.configure(0, 1, params), Err(ConfigError::SampleRate));
        assert_eq!(eq.configure(48000, 0, params), Err(ConfigError::Channels));
        assert_eq!(eq.configure(48000, 3, params), Err(ConfigError::Channels));
        let mut nan = params;
        nan.hpf_hz = f64::NAN;
        assert_eq!(eq.configure(48000, 1, nan), Err(ConfigError::NonFinite));
        nan = params;
        nan.gains_db[3] = f64::INFINITY;
        assert_eq!(eq.configure(48000, 2, nan), Err(ConfigError::NonFinite));
    }

    #[test]
    fn nan_inf_samples_do_not_poison() {
        let params = ParametricEqParams {
            hpf_enabled: true,
            hpf_hz: 80.0,
            eq_enabled: true,
            ..ParametricEqParams::default()
        };
        let mut eq = configured(params, 48000, 1);
        let mut block = vec![0.1f32; 32];
        block[4] = f32::NAN;
        block[5] = f32::INFINITY;
        block[6] = f32::NEG_INFINITY;
        eq.process(&mut block);
        assert_eq!(block[4], 0.0);
        assert_eq!(block[5], 0.0);
        assert_eq!(block[6], 0.0);
        let mut later = sine(1000.0, 48000, 256, 0.2);
        eq.process(&mut later);
        assert!(later.iter().all(|s| s.is_finite()));
        assert!(later.iter().any(|s| s.abs() > 0.01));
    }

    #[test]
    fn reset_restores_zero_state_impulse() {
        let mut params = ParametricEqParams {
            hpf_enabled: true,
            eq_enabled: true,
            ..ParametricEqParams::default()
        };
        params.gains_db[5] = 6.0;
        let mut eq = configured(params, 48000, 1);
        let mut impulse = vec![0.0f32; 128];
        impulse[0] = 1.0;
        let first = process_all(&mut eq, &impulse);
        eq.reset();
        let second = process_all(&mut eq, &impulse);
        assert_eq!(first, second);
        let mut dirty = vec![0.3f32; 64];
        eq.process(&mut dirty);
        eq.reset();
        let third = process_all(&mut eq, &impulse);
        assert_eq!(first, third);
    }

    #[test]
    fn stereo_channels_are_independent() {
        let mut params = ParametricEqParams {
            hpf_enabled: true,
            eq_enabled: true,
            ..ParametricEqParams::default()
        };
        params.gains_db[5] = 6.0;
        let mut eq = configured(params, 48000, 2);
        let mut impulse = vec![0.0f32; 64];
        impulse[0] = 1.0;
        eq.process(&mut impulse);
        for i in 0..32 {
            assert_eq!(impulse[i * 2 + 1], 0.0, "right leaked at frame {i}");
        }
        assert!(impulse[0].abs() > 0.0);
    }

    #[test]
    fn odd_length_stereo_does_not_panic() {
        let mut eq = configured(ParametricEqParams::default(), 48000, 2);
        let mut samples = vec![0.1f32, -0.2, 0.3, f32::NAN, 0.5];
        eq.process(&mut samples);
        assert_eq!(samples.len(), 5);
        assert_eq!(samples[4], 0.5);
        samples[4] = f32::INFINITY;
        eq.process(&mut samples);
        assert_eq!(samples[4], 0.0);
    }

    #[test]
    fn reconfigure_same_rate_keeps_state() {
        let mut params = ParametricEqParams {
            hpf_enabled: true,
            eq_enabled: true,
            ..ParametricEqParams::default()
        };
        params.gains_db[4] = 3.0;
        let mut kept = configured(params, 48000, 1);
        let mut fresh = configured(params, 48000, 1);
        let warmup = sine(200.0, 48000, 512, 0.4);
        process_all(&mut kept, &warmup);
        process_all(&mut fresh, &warmup);
        kept.configure(48000, 1, params).unwrap();
        let tail = sine(200.0, 48000, 256, 0.4);
        let a = process_all(&mut kept, &tail);
        let b = process_all(&mut fresh, &tail);
        assert!(max_abs_err(&a, &b) < 1e-6);

        kept.configure(96000, 1, params).unwrap();
        let mut reset_ref = configured(params, 96000, 1);
        let hi = sine(200.0, 96000, 256, 0.4);
        let c = process_all(&mut kept, &hi);
        let d = process_all(&mut reset_ref, &hi);
        assert!(max_abs_err(&c, &d) < 1e-6);
    }

    #[test]
    fn sanitize_sr_and_nyquist() {
        assert_eq!(sanitize_sr(0), 48000);
        assert_eq!(sanitize_sr(800_000), 768_000);
        assert_eq!(sanitize_sr(44100), 44100);
        assert_eq!(nyquist_limit(1.0, 48000), 10.0);
        assert_eq!(nyquist_limit(30_000.0, 48000), 48000.0 * 0.45);
    }

    #[test]
    fn configure_sample_rate_bounds() {
        let mut eq = ParametricEq::new();
        let params = ParametricEqParams::default();
        for sr in [0_u32, 1, 22] {
            assert_eq!(eq.configure(sr, 1, params), Err(ConfigError::SampleRate));
        }
        for sr in [23_u32, 48_000, 1_000_000] {
            eq.configure(sr, 1, params).unwrap();
            assert_eq!(eq.sample_rate(), sanitize_sr(sr));
        }
    }

    #[test]
    fn nyquist_limit_low_rates_do_not_panic() {
        for sr in 1..=22_u32 {
            let fc = nyquist_limit(1000.0, sr);
            let hi = sanitize_sr(sr) as f64 * 0.45;
            assert!(fc.is_finite());
            assert!(fc <= hi + 1e-12);
        }
    }

    #[test]
    fn biquad_uses_sanitize_sr() {
        let hp0 = Biquad::highpass(80.0, DEFAULT_HPF_Q, 0);
        let hp48 = Biquad::highpass(80.0, DEFAULT_HPF_Q, 48_000);
        assert_eq!(hp0, hp48);
        let pk0 = Biquad::peaking(1000.0, 1.0, 6.0, 0);
        let pk48 = Biquad::peaking(1000.0, 1.0, 6.0, 48_000);
        assert_eq!(pk0, pk48);
        let hp1m = Biquad::highpass(80.0, DEFAULT_HPF_Q, 1_000_000);
        let hp768 = Biquad::highpass(80.0, DEFAULT_HPF_Q, 768_000);
        assert_eq!(hp1m, hp768);
        let pk1m = Biquad::peaking(1000.0, 1.0, 6.0, 1_000_000);
        let pk768 = Biquad::peaking(1000.0, 1.0, 6.0, 768_000);
        assert_eq!(pk1m, pk768);
    }
}
