//! 10-band octave-spaced parametric EQ and optional high-pass filter.
//! Host builds keep `std` so unit tests can run without a Wasm runtime.
//! The `wasm32` component is `no_std` and imports only `isocast:plugin/host`.

#![cfg_attr(target_arch = "wasm32", no_std)]

#[cfg(target_arch = "wasm32")]
extern crate alloc;

pub mod dsp;
pub mod math;

#[cfg(target_arch = "wasm32")]
mod support;

#[cfg(target_arch = "wasm32")]
wit_bindgen::generate!({
    world: "audio-filter",
    path: "wit",
});

#[cfg(target_arch = "wasm32")]
use alloc::string::String;
#[cfg(target_arch = "wasm32")]
use alloc::vec::Vec;
#[cfg(target_arch = "wasm32")]
use dsp::{BAND_GAIN_PARAMS, ConfigError, ParametricEq, ParametricEqParams};
#[cfg(target_arch = "wasm32")]
use isocast::plugin::types::Value;
#[cfg(target_arch = "wasm32")]
use support::Global;

#[cfg(target_arch = "wasm32")]
struct Component;

#[cfg(target_arch = "wasm32")]
static STATE: Global<ParametricEq> = Global::new(ParametricEq::new());

#[cfg(target_arch = "wasm32")]
fn read_flag(params: &[Param], name: &str, default: bool) -> Result<bool, String> {
    match params.iter().find(|p| p.name == name) {
        None => Ok(default),
        Some(param) => match param.value {
            Value::Flag(value) => Ok(value),
            _ => Err(alloc::format!("param {name} must be a bool")),
        },
    }
}

#[cfg(target_arch = "wasm32")]
fn read_number(params: &[Param], name: &str, default: f64) -> Result<f64, String> {
    match params.iter().find(|p| p.name == name) {
        None => Ok(default),
        Some(param) => {
            let value = match param.value {
                Value::Number(n) => n,
                Value::Integer(n) => n as f64,
                _ => return Err(alloc::format!("param {name} must be a number")),
            };
            if value.is_finite() {
                Ok(value)
            } else {
                Err(alloc::format!("param {name} must be a finite number"))
            }
        }
    }
}

#[cfg(target_arch = "wasm32")]
fn read_params(params: &[Param]) -> Result<ParametricEqParams, String> {
    let defaults = ParametricEqParams::default();
    let mut gains_db = defaults.gains_db;
    let mut i = 0;
    while i < BAND_GAIN_PARAMS.len() {
        gains_db[i] = read_number(params, BAND_GAIN_PARAMS[i], 0.0)?;
        i += 1;
    }
    Ok(ParametricEqParams {
        hpf_enabled: read_flag(params, "hpf_enabled", defaults.hpf_enabled)?,
        hpf_hz: read_number(params, "hpf_hz", defaults.hpf_hz)?,
        eq_enabled: read_flag(params, "eq_enabled", defaults.eq_enabled)?,
        gains_db,
    })
}

#[cfg(target_arch = "wasm32")]
impl Guest for Component {
    fn configure(sample_rate: u32, channels: u32, params: Vec<Param>) -> Result<(), String> {
        let parsed = read_params(&params)?;
        STATE
            .get()
            .configure(sample_rate, channels, parsed)
            .map_err(|err| match err {
                ConfigError::Channels => {
                    alloc::format!("channels must be 1 or 2, got {channels}")
                }
                other => String::from(other.message(channels)),
            })?;
        isocast::plugin::host::log(
            2,
            &alloc::format!("configured: {sample_rate} Hz, {channels} channels"),
        );
        Ok(())
    }

    fn latency() -> u32 {
        0
    }

    fn process(mut samples: Vec<f32>, _sidechain: Option<Vec<f32>>) -> Vec<f32> {
        STATE.get().process(&mut samples);
        samples
    }

    fn reset() {
        STATE.get().reset();
    }
}

#[cfg(target_arch = "wasm32")]
export!(Component);
