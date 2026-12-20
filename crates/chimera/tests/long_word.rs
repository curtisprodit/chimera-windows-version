//! One very long word gets its durations in linear time (#244). The Klatt durations scanned to the
//! word's end from every vowel to learn whether it was the word's last, so a word of n vowels cost
//! n²/2 steps: "ba" × 50 000 typed into Speak froze the page. The 200 000 letters here took 4.7 s
//! before the fix and 0.01 s after (one desktop core, the test profile).
use chimera::phonetics::Segment;
use chimera::phonetics::durations::{SegInfo, klatt_durations};
use std::time::Instant;

#[test]
fn a_200k_letter_word_gets_its_durations_in_well_under_a_second() {
    let mut segs: Vec<Segment> = (0..200_000).map(|i| Segment { ipa: if i % 2 == 0 { "b" } else { "a" }.into(), ..Default::default() }).collect();
    segs.last_mut().unwrap().word_end = Some(true);
    let t = Instant::now();
    let durs = klatt_durations(&segs, |s| SegInfo { vowel: s.ipa == "a", ..Default::default() });
    let took = t.elapsed().as_secs_f64();
    eprintln!("durations for {} segments in {:.3} s", durs.len(), took);
    assert_eq!(durs.len(), segs.len());
    assert!(took < 1.0, "a 200 000-letter word took {took:.2} s");
}
