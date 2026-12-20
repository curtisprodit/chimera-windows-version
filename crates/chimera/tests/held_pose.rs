//! A held pose reuses its geometry and series coefficients (`AirwayNetwork::geom_static`): bit for
//! bit what computing them every step gives, through held vowels, moves between them, closures and
//! the glottis's port, which changes every sample.

use chimera::anatomy::human::{BODY_CHILD, BODY_FEMALE, BODY_MALE};
use chimera::control::score::Gesture;
use chimera::voice::human_voice::{HumanVoice, SourcePatch};

fn render(body: chimera::anatomy::human::HumanBody, gestures: &[Gesture], reuse: bool) -> (Vec<f32>, u64) {
    let fs = 48000.0;
    let mut voice = HumanVoice::new(fs, body, 2);
    voice.airway.net.reuse_held_pose = reuse;
    voice.set_source(&SourcePatch::f0(150.0));
    voice.schedule(gestures);
    voice.set_gate(1.0);
    let mut out = vec![0.0f32; (fs * 3.0) as usize];
    for c in out.chunks_mut(100) {
        voice.render(c);
    }
    (out, voice.airway.net.reused_steps)
}

fn speech() -> Vec<Gesture> {
    let root = env!("CARGO_MANIFEST_DIR");
    let v: serde_json::Value = serde_json::from_str(&std::fs::read_to_string(format!("{root}/tests/golden/voice.json")).unwrap()).unwrap();
    let s = v.as_array().unwrap().iter().find(|s| s["name"] == "speech-male").unwrap();
    serde_json::from_value(s["ops"][0]["gestures"].clone()).unwrap()
}

#[test]
fn a_held_pose_sounds_the_same_reused_bit_for_bit() {
    for (name, body) in [("male", BODY_MALE), ("female", BODY_FEMALE), ("child", BODY_CHILD)] {
        // nothing scheduled: one vowel held throughout
        let (held, reused) = render(body, &[], true);
        let (full, none) = render(body, &[], false);
        assert_eq!(none, 0);
        assert!(reused > 100_000, "{name}: the held vowel reused only {reused} steps");
        assert!(held.iter().zip(&full).all(|(a, b)| a.to_bits() == b.to_bits()), "{name}: a held vowel differs when reused");
        assert!(held.iter().any(|x| x.abs() > 1e-3), "{name}: silent");

        // speech: moving most of the time, holding between, with closures
        let (moving, _) = render(body, &speech(), true);
        let (full, _) = render(body, &speech(), false);
        let first = moving.iter().zip(&full).position(|(a, b)| a.to_bits() != b.to_bits());
        assert_eq!(first, None, "{name}: speech differs when reused");
    }
}
