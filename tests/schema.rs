use std::fs;
use std::path::PathBuf;

use parametric_eq::dsp::PARAM_NAMES;

fn manifest_path() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("isocast-plugin.toml")
}

fn source_path(name: &str) -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("src")
        .join(name)
}

fn manifest_param_names(text: &str) -> Vec<String> {
    let mut names = Vec::new();
    for line in text.lines() {
        let trimmed = line.trim();
        if let Some(rest) = trimmed.strip_prefix("params.")
            && let Some(name) = rest.split('=').next()
        {
            names.push(name.trim().to_string());
        }
    }
    names
}

#[test]
fn manifest_params_match_sources() {
    let manifest = fs::read_to_string(manifest_path()).expect("read isocast-plugin.toml");
    let names = manifest_param_names(&manifest);
    let expected: Vec<String> = PARAM_NAMES.iter().map(|name| (*name).to_string()).collect();
    assert_eq!(names, expected);

    let lib = fs::read_to_string(source_path("lib.rs")).expect("read src/lib.rs");
    let dsp = fs::read_to_string(source_path("dsp.rs")).expect("read src/dsp.rs");
    for name in PARAM_NAMES {
        assert!(
            dsp.contains(name),
            "src/dsp.rs is missing param name {name}"
        );
        if *name == *"hpf_enabled" || *name == *"hpf_hz" || *name == *"eq_enabled" {
            assert!(
                lib.contains(name),
                "src/lib.rs is missing param name {name}"
            );
        }
    }
    assert!(lib.contains("BAND_GAIN_PARAMS"));
    for name in parametric_eq::dsp::BAND_GAIN_PARAMS {
        assert!(
            dsp.contains(name),
            "src/dsp.rs is missing band param {name}"
        );
    }
}
