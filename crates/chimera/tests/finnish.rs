//! Finnish G2P: letters, diphthongs, long vowels, geminates, stress, numbers, phrases, and song planning.
use chimera::anatomy::human::BodyMix;
use chimera::phonetics::finnish::{lyrics_to_syllables, to_phrases, word};
use chimera::phonetics::planner::{PlanOptions, is_vowel, plan_phrases};
use chimera::phonetics::sing::{SongOptions, SungNote, plan_song};
use chimera::phonetics::syllables::{Lang, lyrics_in};
use chimera::phonetics::{Segment, inventory::phoneme};

fn ipa(segs: &[Segment]) -> String {
    segs.iter().map(|s| s.ipa.as_str()).collect()
}

#[test]
fn letters_diphthongs_and_unaspirated_stops() {
    let w = word("kierros");
    assert_eq!(ipa(&w), "kieros");
    assert_eq!(w[0].aspirated, Some(true));
    assert_eq!(w[0].vot, Some(0.012));
    assert_eq!(w[0].short_ramp, Some(true));
    assert_eq!(w[1].ipa, "ie");
    assert_eq!(w[1].stress, Some(1));
    assert_eq!(w[2].length, Some(2.2)); // geminate rr

    assert_eq!(ipa(&word("Suomi")), "sʊɔmi");
    assert_eq!(ipa(&word("yöllä")), "yœl̪æ̞");
    assert_eq!(ipa(&word("tähtönen")), "t̪æ̞ht̪œnen");
    assert_eq!(ipa(&word("pöytä")), "pœyt̪æ̞");
    assert_eq!(ipa(&word("Revontulet")), "revont̪u̝l̪et̪");
    assert_eq!(ipa(&word("kukka")), "ku̝kɑ̠");
    assert_eq!(ipa(&word("langat")), "l̪ɑ̠ŋɑ̠t̪");
    assert_eq!(ipa(&word("lanka")), "l̪ɑ̠ŋkɑ̠");
    assert_eq!(ipa(&word("yöhön")), "yœhœn");
    // Non-intervocalic `ng` (`englanti`) stays short [ŋ], not geminate
    let eng = word("englanti");
    assert_eq!(eng[1].ipa, "ŋ");
    assert_eq!(eng[1].length, None);
    // Apostrophe forces a syllable boundary (`ha'un`, `vaa'an`) without splitting into two words
    assert_eq!(lyrics_to_syllables("tähtien ha'un vaa'an").iter().map(|s| s.text.as_str()).collect::<Vec<_>>(), ["täh", "ti", "en", "ha", "'un", "vaa", "'an"]);
    let haun = to_phrases("ha'un");
    assert_eq!(haun[0].words, ["ha'un"]);
    assert_eq!(ipa(&haun[0].segments), "hɑ̠u̝n");
}

#[test]
fn long_vowels_and_geminates_keep_length_in_speech() {
    let maa = word("maa");
    assert_eq!(ipa(&maa), "mɑ̠");
    assert_eq!(maa[1].length, Some(1.40));
    let ma = word("ma");
    assert_eq!(ma[1].length, Some(0.55));

    let p = to_phrases("kierros Suomi yöllä");
    let plan = plan_phrases(
        &p.iter().map(|ph| chimera::phonetics::planner::PhraseInput { segments: ph.segments.clone(), intonation: Some(ph.intonation), pause: Some(ph.pause) }).collect::<Vec<_>>(),
        &PlanOptions { body: BodyMix::from("female"), t0: 0.0, ..Default::default() },
    );
    // Opening diphthongs expand to i+ɛ, u̝+ɔ, y+œ in speech
    let planned: Vec<&str> = plan.segments.iter().map(|s| s.ipa.as_str()).collect();
    assert!(planned.windows(2).any(|w| w == ["i", "ɛ"]), "{planned:?}");
    assert!(planned.windows(2).any(|w| w == ["u̝", "ɔ"]), "{planned:?}");
    assert!(planned.windows(2).any(|w| w == ["y", "œ"]), "{planned:?}");
}

#[test]
fn numbers_are_read_out_in_finnish() {
    let p = to_phrases("Kierros 14, arvo 3,05.");
    assert_eq!(p[0].words, ["kierros", "neljätoista"]);
    assert_eq!(p[1].words, ["arvo", "kolme", "pilkku", "nolla", "viisi"]);

    // Negative numbers (attached or spaced, ASCII hyphen & Unicode minus) and space-grouped thousands
    assert_eq!(to_phrases("-3")[0].words, ["miinus", "kolme"]);
    assert_eq!(to_phrases("−12,5")[0].words, ["miinus", "kaksitoista", "pilkku", "viisi"]);
    assert_eq!(to_phrases("sää on − 3")[0].words, ["sää", "on", "miinus", "kolme"]);
    assert_eq!(to_phrases("sää on - 3")[0].words, ["sää", "on", "miinus", "kolme"]);
    assert_eq!(to_phrases("sää on −\u{00A0}3,5")[0].words, ["sää", "on", "miinus", "kolme", "pilkku", "viisi"]);
    assert_eq!(to_phrases("sää on −\t3")[0].words, ["sää", "on", "miinus", "kolme"]);
    assert_eq!(to_phrases("sää on -\t 3")[0].words, ["sää", "on", "miinus", "kolme"]);
    assert_eq!(to_phrases("sää on −\n3")[0].words, ["sää", "on", "kolme"]);
    assert_eq!(to_phrases("1 000")[0].words, ["tuhat"]);
    assert_eq!(to_phrases("12 500")[0].words, ["kaksitoista", "tuhatta", "viisisataa"]);
    assert_eq!(to_phrases("1\u{00A0}000\u{00A0}000")[0].words, ["miljoona"]);
    // Ungrouped separate numbers stay separate
    assert_eq!(to_phrases("1 2")[0].words, ["yksi", "kaksi"]);
}

#[test]
fn decomposed_nfd_input_matches_precomposed_in_speak_and_sing() {
    // a + combining diaeresis, o + combining diaeresis
    assert_eq!(lyrics_to_syllables("a\u{0308}iti"), lyrics_to_syllables("äiti"));
    assert_eq!(lyrics_to_syllables("yo\u{0308}"), lyrics_to_syllables("yö"));
    assert_eq!(lyrics_to_syllables("A\u{0308}ITI YO\u{0308}"), lyrics_to_syllables("ÄITI YÖ"));
    assert_eq!(to_phrases("a\u{0308}iti yo\u{0308}lla\u{0308}"), to_phrases("äiti yöllä"));
}

#[test]
fn finnish_boundary_retiming_does_not_touch_other_scripts() {
    let ru_in_en = lyrics_in("кот лес", &|_: &str, _| Vec::new(), &Default::default(), Lang::En);
    let ru_in_fi = lyrics_in("кот лес", &|_: &str, _| Vec::new(), &Default::default(), Lang::Fi);
    assert_eq!(ru_in_fi, ru_in_en);
}

#[test]
fn melismas_preserve_diphthong_offglide_share() {
    let syls = lyrics_to_syllables("yö -");
    assert_eq!(syls.len(), 2);
    assert_eq!(syls[0].offglide_share, Some(0.60));
    assert_eq!(syls[1].offglide_share, Some(0.60));
    let notes: Vec<SungNote> = syls.iter().cloned().map(|syl| SungNote { midi: 64.0, beats: 1.0, syl }).collect();
    let plan = plan_song(&notes, &SongOptions { body: BodyMix::from("female"), bpm: 120.0, t0: 0.3, vibrato: 0.0, ..Default::default() });
    // Second note (melisma) carries the opening diphthong's 60% off-glide onto `œ`
    let y_seg = plan.segments.iter().filter(|s| s.ipa == "y").last().expect("y on second note");
    let oe_seg = plan.segments.iter().filter(|s| s.ipa == "œ").last().expect("œ on second note");
    let y_dur = y_seg.t1 - y_seg.t0;
    let oe_dur = oe_seg.t1 - oe_seg.t0;
    assert!(oe_dur > y_dur * 1.3, "expected 60/40 split on melisma, got y={y_dur:.3}s oe={oe_dur:.3}s");

    // Melisma split across a rest (`[[64,1],[0,1],[64,1]]` starts a new `plan_song` call with
    // the continuation syllable alone) must still keep the 60% off-glide share (~180 ms y / ~270 ms œ).
    let after_rest = plan_song(
        &[SungNote { midi: 64.0, beats: 1.0, syl: syls[1].clone() }],
        &SongOptions { body: BodyMix::from("female"), bpm: 120.0, t0: 1.3, vibrato: 0.0, ..Default::default() },
    );
    let ry = after_rest.segments.iter().find(|s| s.ipa == "y").expect("y after rest");
    let roe = after_rest.segments.iter().find(|s| s.ipa == "œ").expect("œ after rest");
    let ry_dur = ry.t1 - ry.t0;
    let roe_dur = roe.t1 - roe.t0;
    assert!(roe_dur > ry_dur * 1.3, "expected 60/40 split after rest, got y={ry_dur:.3}s oe={roe_dur:.3}s");
}

#[test]
fn short_ramp_is_finnish_opt_in_and_ipa_oe_duration_is_unchanged() {
    // 1. Fast Mandarin `mā pà` at 120 BPM (two 1/8-beat notes) scales VOT below 30 ms,
    //    but must keep the standard 45 ms aspiration ramp-out (not Finnish's short ramp).
    let zh = lyrics_in("mā pà", &|_: &str, _| Vec::new(), &Default::default(), Lang::En);
    let notes: Vec<SungNote> = zh.into_iter().map(|syl| SungNote { midi: 64.0, beats: 0.125, syl }).collect();
    let plan = plan_song(&notes, &SongOptions { body: BodyMix::from("male"), bpm: 120.0, t0: 0.3, vibrato: 0.0, ..Default::default() });
    let asp = plan.gestures.iter().find(|g| g.label.as_ref().map(|l| l.as_str()) == Some("aspiration")).expect("Mandarin aspiration");
    assert!((asp.ramp_out - 0.045).abs() < 1e-6, "Mandarin ramp_out changed: {}", asp.ramp_out);

    // 1b. Finnish stop with short_ramp: Some(true) DOES use the tighter ramp-out (Speak & Sing).
    let fi_inputs: Vec<_> = to_phrases("tuli").into_iter().map(|p| chimera::phonetics::planner::PhraseInput {
        segments: p.segments,
        intonation: Some(p.intonation),
        pause: Some(p.pause),
    }).collect();
    let fi_plan = plan_phrases(&fi_inputs, &PlanOptions { body: BodyMix::from("male"), t0: 0.0, ..Default::default() });
    let fi_asp = fi_plan.gestures.iter().find(|g| g.label.as_ref().map(|l| l.as_str()) == Some("aspiration")).expect("Finnish aspiration");
    assert!(fi_asp.ramp_out < 0.025, "expected Finnish short aspiration ramp_out, got {}", fi_asp.ramp_out);

    let fi_notes: Vec<SungNote> = lyrics_to_syllables("tuli").into_iter().map(|syl| SungNote { midi: 64.0, beats: 0.5, syl }).collect();
    let fi_sing = plan_song(&fi_notes, &SongOptions { body: BodyMix::from("male"), bpm: 120.0, t0: 0.3, vibrato: 0.0, ..Default::default() });
    let fi_sing_asp = fi_sing.gestures.iter().find(|g| g.label.as_ref().map(|l| l.as_str()) == Some("aspiration")).expect("Finnish sung aspiration");
    assert!(fi_sing_asp.ramp_out < 0.025, "expected Finnish sung short aspiration ramp_out, got {}", fi_sing_asp.ramp_out);

    // 2. Stressed plain IPA `ˈœ` stays at Klatt's fallback duration (~92.8 ms), not 210 ms.
    let ipa_plan = plan_phrases(
        &[chimera::phonetics::planner::PhraseInput {
            segments: vec![Segment { ipa: "œ".into(), stress: Some(1), word_end: Some(true), ..Default::default() }],
            intonation: Some(chimera::phonetics::Intonation::Statement),
            pause: Some(0.3),
        }],
        &PlanOptions { body: BodyMix::from("male"), t0: 0.0, ..Default::default() },
    );
    let oe = &ipa_plan.segments[0];
    let dur = oe.t1 - oe.t0;
    assert!((dur - 0.0928).abs() < 0.002, "IPA ˈœ duration changed: {dur:.4}s");

    // 3. Phrase-final short unstressed vowels: heavy `kettu` stays crisp (~45 ms) while light `CVCV` `talo` stays fuller (~65 ms).
    let final_dur = |text: &str| {
        let inputs: Vec<_> = to_phrases(text).into_iter().map(|p| chimera::phonetics::planner::PhraseInput {
            segments: p.segments,
            intonation: Some(p.intonation),
            pause: Some(p.pause),
        }).collect();
        let plan = plan_phrases(&inputs, &PlanOptions { body: BodyMix::from("female"), t0: 0.0, ..Default::default() });
        let last = plan.segments.last().expect("final segment");
        last.t1 - last.t0
    };
    let kettu_u = final_dur("kettu");
    let talo_o = final_dur("talo");
    assert!((kettu_u - 0.045).abs() < 0.002, "expected crisp phrase-final short u in kettu, got {kettu_u:.4}s");
    assert!((talo_o - 0.065).abs() < 0.002, "expected half-long phrase-final o in talo, got {talo_o:.4}s");
}

#[test]
fn every_sound_is_one_the_voice_can_make() {
    let body = BodyMix::from("female");
    for phrase in to_phrases("Revontulet leiskuvat yöllä. Kierros 14, Suomi soi hiljaa. Ystäväiseni, kuule ikuinen laulu!") {
        for s in &phrase.segments {
            assert!(is_vowel(&s.ipa, body) || phoneme(&s.ipa, body).is_some(), "unknown sound {:?}", s.ipa);
        }
    }
}

#[test]
fn latin_script_is_finnish_only_when_chosen() {
    let text = |lang| {
        lyrics_in("kierros yöllä", &|w: &str, _| vec![Segment::new(w)], &Default::default(), lang)
            .into_iter()
            .map(|s| s.text)
            .collect::<Vec<_>>()
    };
    assert_eq!(text(Lang::Fi), ["kier", "ros", "yöl", "lä"]);
}

#[test]
fn finnish_lyrics_plan_as_a_song_with_balanced_opening_diphthongs() {
    let syls = lyrics_to_syllables("Revontulet leiskuvat, kierros neljätoista");
    assert_eq!(syls.iter().map(|s| s.text.as_str()).collect::<Vec<_>>(), ["Re", "von", "tu", "let", "leis", "ku", "vat", "kier", "ros", "nel", "jä", "tois", "ta"]);
    // `let` (coda t) -> `leis` (onset l boosted to 88ms)
    assert_eq!(syls[4].onset[0].dur, Some(0.088));
    // `kier` -> opening diphthong `ie` with 60% offglide share, geminate `r` consolidated to `ros` onset (165ms)
    assert_eq!(syls[7].nucleus.ipa, "ie");
    assert_eq!(syls[7].offglide_share, Some(0.60));
    assert!(syls[7].coda.is_empty());
    assert_eq!(syls[8].onset[0].dur, Some(0.165));

    let notes: Vec<SungNote> = syls.into_iter().map(|syl| SungNote { midi: 64.0, beats: 0.5, syl }).collect();
    let plan = plan_song(&notes, &SongOptions { body: BodyMix::from("female"), bpm: 80.0, t0: 0.25, vibrato: 30.0, ..Default::default() });
    // `kier` planned as i (~104ms) + ɛ (~156ms), both well above MIN_VOWEL!
    let pair = plan.segments.windows(2).find(|w| w[0].ipa == "i" && w[1].ipa == "ɛ").expect("ie diphthong");
    assert!(pair[0].t1 - pair[0].t0 > 0.08);
    assert!(pair[1].t1 - pair[1].t0 > 0.12);
}

#[test]
fn weight_sensitive_secondary_stress_and_duration() {
    let stresses = |w: &str| -> Vec<u8> { word(w).into_iter().filter_map(|s| s.stress).collect() };
    // Light 3rd (`na`) before heavy non-final 4th (`nam`) shifts secondary stress onto 4th
    assert_eq!(stresses("omenanamme"), [1, 0, 0, 2, 0]);
    assert_eq!(stresses("puhelimessa"), [1, 0, 0, 2, 0]);
    // Light 3rd before light 4th stays on 3rd
    assert_eq!(stresses("omenanani"), [1, 0, 2, 0, 0]);
    // Word-final heavy 4th (`let`) never takes secondary stress
    assert_eq!(stresses("Revontulet"), [1, 0, 2, 0]);
    // Sung syllables carry the same stress pattern
    let sung: Vec<Option<u8>> = lyrics_to_syllables("omenanamme").into_iter().map(|s| s.nucleus.stress).collect();
    assert_eq!(sung, [Some(1), Some(0), Some(0), Some(2), Some(0)]);

    // Secondary-stressed short vowels use SHORT_VOWEL_STRESSED (0.55), not 1.00 (~155 ms)
    let om = word("omenanamme");
    let stressed_a = om.iter().find(|s| s.stress == Some(2)).expect("secondary-stressed vowel");
    assert_eq!(stressed_a.length, Some(0.55));
    let inputs: Vec<_> = to_phrases("omenanamme").into_iter().map(|p| chimera::phonetics::planner::PhraseInput {
        segments: p.segments,
        intonation: Some(p.intonation),
        pause: Some(p.pause),
    }).collect();
    let plan = plan_phrases(&inputs, &PlanOptions { body: BodyMix::from("female"), t0: 0.0, ..Default::default() });
    for seg in &plan.segments {
        if seg.ipa == "ɑ̠" {
            let dur = seg.t1 - seg.t0;
            assert!(dur < 0.115, "short ɑ̠ in omenanamme stretched to {dur:.3}s: {:?}", plan.segments);
        }
    }
}

#[test]
fn compound_numbers_stress_each_component() {
    let stresses = |s: &str| -> Vec<u8> {
        to_phrases(s)[0].segments.iter().filter_map(|seg| seg.stress).collect()
    };
    assert_eq!(to_phrases("32")[0].words, ["kolmekymmentäkaksi"]);
    assert_eq!(stresses("32"), [1, 0, 2, 0, 0, 2, 0]);
    assert_eq!(stresses("kolmekymmentäkaksi"), [1, 0, 2, 0, 0, 2, 0]);
    assert_eq!(stresses("75"), [1, 0, 0, 2, 0, 0, 2, 0]);
    // Cross-component n+k assimilation survives compound splitting (`seitsemän` + `kymmentä`)
    assert!(ipa(&to_phrases("75")[0].segments).contains("ŋk"));
    assert_eq!(stresses("17"), [1, 0, 0, 2, 0]);
    assert_eq!(stresses("232"), [1, 0, 2, 0, 2, 0, 2, 0, 0, 2, 0]);
    // Non-number words starting with `sata` stay normal words
    assert_eq!(stresses("sataa"), [1, 0]);
    assert_eq!(stresses("satama"), [1, 0, 0]);
    // Short -tä in 32 is no longer stretched to ~156 ms
    let inputs: Vec<_> = to_phrases("32").into_iter().map(|p| chimera::phonetics::planner::PhraseInput {
        segments: p.segments,
        intonation: Some(p.intonation),
        pause: Some(p.pause),
    }).collect();
    let plan = plan_phrases(&inputs, &PlanOptions { body: BodyMix::from("female"), t0: 0.0, ..Default::default() });
    let ae = plan.segments.iter().find(|s| s.ipa == "æ̞").expect("-tä vowel");
    assert!(ae.t1 - ae.t0 < 0.115, "short -tä in 32 stretched to {:.3}s", ae.t1 - ae.t0);
}

#[test]
fn labial_nasal_and_gn_assimilation() {
    // n + p/b → m + p/b
    assert_eq!(ipa(&word("menenpä")), "menempæ̞");
    assert_eq!(ipa(&word("onpa")), "ompɑ̠");
    // n + m → geminate mː
    let ahv = word("Ahvenanmaa");
    assert_eq!(ipa(&ahv), "ɑ̠hvenɑ̠mɑ̠");
    let m = ahv.iter().find(|s| s.ipa == "m").expect("assimilated geminate m");
    assert_eq!(m.length, Some(2.2));
    // Medial gn → ŋn, word-initial gn stays gn
    assert_eq!(ipa(&word("magneetti")), "mɑ̠ŋnet̪i");
    assert_eq!(ipa(&word("gneissi")), "gneɪsi");
    // Sing applies the same assimilations
    let sung_ahv = lyrics_to_syllables("Ahvenanmaa");
    assert!(sung_ahv[2].coda.is_empty());
    assert_eq!(sung_ahv[3].onset[0].ipa, "m");
    assert_eq!(sung_ahv[3].onset[0].dur, Some(0.155));
    let sung_men = lyrics_to_syllables("menenpä");
    assert_eq!(sung_men[1].coda.last().map(|s| s.ipa.as_str()), Some("m"));
    let sung_mag = lyrics_to_syllables("magneetti");
    assert_eq!(sung_mag[0].coda.last().map(|s| s.ipa.as_str()), Some("ŋ"));
}
