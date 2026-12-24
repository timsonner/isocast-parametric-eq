# isocast-parametric-eq

A 10-band parametric EQ and high-pass audio filter plugin for Isocast, built as a `no_std` WebAssembly component (`wasm32-wasip2`, zero WASI imports).

Dual-licensed under `MIT OR Apache-2.0` to match `anomalyco/isocast`.

## Build

```sh
rustup target add wasm32-wasip2
./build.sh
```

`./build.sh` writes `parametric_eq.wasm` beside `isocast-plugin.toml`. Build output goes to `$CARGO_TARGET_DIR`, or `${TMPDIR:-/tmp}/isocast-parametric-eq` when that variable is unset.

## Install

```sh
isocast plugin add . --link
```

Use the filter on a source:

```toml
[[sources]]
id = "music"
kind = "tone"
audio_filters = [{ kind = "parametric-eq/parametric-eq" }]
```

## Parameters

| Name | Type | Default | Range | Meaning |
| --- | --- | --- | --- | --- |
| `hpf_enabled` | bool | `false` | | Enable the RBJ high-pass filter before the EQ bands. |
| `hpf_hz` | f32 | `80.0` | 20 to 400 | High-pass cutoff frequency in Hz. |
| `eq_enabled` | bool | `true` | | Enable the 10-band peaking EQ. |
| `gain_31_5_hz_db` | f32 | `0.0` | -12 to 12 | Gain of the 31.5 Hz peaking band in dB. |
| `gain_63_hz_db` | f32 | `0.0` | -12 to 12 | Gain of the 63 Hz peaking band in dB. |
| `gain_125_hz_db` | f32 | `0.0` | -12 to 12 | Gain of the 125 Hz peaking band in dB. |
| `gain_250_hz_db` | f32 | `0.0` | -12 to 12 | Gain of the 250 Hz peaking band in dB. |
| `gain_500_hz_db` | f32 | `0.0` | -12 to 12 | Gain of the 500 Hz peaking band in dB. |
| `gain_1k_hz_db` | f32 | `0.0` | -12 to 12 | Gain of the 1 kHz peaking band in dB. |
| `gain_2k_hz_db` | f32 | `0.0` | -12 to 12 | Gain of the 2 kHz peaking band in dB. |
| `gain_4k_hz_db` | f32 | `0.0` | -12 to 12 | Gain of the 4 kHz peaking band in dB. |
| `gain_8k_hz_db` | f32 | `0.0` | -12 to 12 | Gain of the 8 kHz peaking band in dB. |
| `gain_16k_hz_db` | f32 | `0.0` | -12 to 12 | Gain of the 16 kHz peaking band in dB. |

Bands are octave-spaced. Q is derived from the sample rate so each band is about one octave wide. At all `0.0` dB gains the EQ is transparent.

## Verification status

Host unit tests cover the DSP, math, clamping, and manifest schema. Live loading inside an actual Isocast binary is `UNVERIFIED` until this plugin is run on a machine with Isocast installed.
