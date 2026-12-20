//! Segment durations by the Klatt (1979) / MITalk rules (Allen, Hunnicutt & Klatt 1987, ch. 9):
//!   DUR = MIN + (INH − MIN) · PRCNT
//! with PRCNT the product of context factors: phrase-final lengthening, non-final shortening,
//! non-word-final and polysyllabic shortening, unstressed shortening (MIN halved), the vowel
//! length cue of the following consonant (bat/bad), cluster shortening, and aspiration. A vowel and
//! the /ɹ/ after it in its syllable share the span Klatt gives the nucleus.
//! Inherent / minimum durations (ms) per phoneme follow Klatt's table.

use super::Segment;
use super::inventory::Manner;
use super::syllables::Lang;
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

/// Floor (ms) for an English unstressed vowel between a voiceless stop or affricate and
/// the next stop or affricate. The release and early closure both cut into the nucleus.
const BETWEEN_STOPS_MIN_MS: f64 = 100.0;

/// Klatt's inherent / minimum durations (ms).
fn table(ipa: &str, lang: Lang) -> Option<(f64, f64)> {
    if ipa == "oi" {
        // Spanish shortens its shared-IPA `oi`; Finnish and the other front ends keep 230/120.
        return Some(if lang == Lang::Es { (180.0, 80.0) } else { (230.0, 120.0) });
    }
    Some(match ipa {
        // vowels
        "i" => (155.0, 55.0),
        "ɪ" => (135.0, 40.0),
        "e" => (190.0, 70.0),
        "eɪ" => (190.0, 70.0),
        "ɛ" => (150.0, 70.0),
        "æ" => (230.0, 80.0),
        // Finnish open front ä (vowel_data.rs): as long as æ
        "æ̞" => (230.0, 80.0),
        "a" => (230.0, 80.0),
        "ɑ" | "ɑ̠" => (240.0, 100.0),
        "ɒ" => (240.0, 100.0),
        "ɔ" => (240.0, 100.0),
        "o" => (220.0, 80.0),
        "oʊ" => (220.0, 80.0),
        "ʊ" => (160.0, 60.0),
        // Mandarin's ʊ and ao (vowel_data.rs): as long as ʊ and aʊ
        "ʊ̠" => (160.0, 60.0),
        "aʊ̠" => (240.0, 100.0),
        "u" => (210.0, 70.0),
        // Mandarin's back u and Finnish's close back u (vowel_data.rs): as long as u
        "u̠" | "u̝" => (210.0, 70.0),
        "ʌ" => (140.0, 60.0),
        "ə" => (120.0, 60.0),
        "ɚ" => (180.0, 80.0),
        "ɝ" => (180.0, 80.0),
        "aɪ" => (250.0, 150.0),
        "aʊ" => (240.0, 100.0),
        "ɔɪ" => (280.0, 150.0),
        // Spanish falling diphthongs (shorter than their English counterparts)
        "ai" => (180.0, 80.0),
        "au" => (180.0, 80.0),
        "ei" => (180.0, 80.0),
        "eu" => (180.0, 80.0),
        "ou" => (180.0, 80.0),
        "ui" => (180.0, 80.0),
        "ɨ" => (110.0, 40.0),
        // Turkish vowels outside Klatt's table, by their nearest English kin: /y/ high like /i/,
        // /ø/ mid like /e/, /ɯ/ high and short like /ɪ/ (without them they fell back to 80 ms
        // inherent, and an unstressed /ɯ/ inside a word lasted ~40 ms)
        "y" => (155.0, 55.0),
        "ø" => (190.0, 70.0),
        "ɯ" => (135.0, 40.0),
        // Finnish diphthongs (shared duration before `plan_timed` splits them 55/45 in speech);
        // `oi` was handled per language above.
        "ie" | "ʊɔ" | "yœ" | "ɑ̠i" | "ɑ̠u̝" | "ou̝" | "æ̞i" | "œi" | "u̝i" | "yi" | "æ̞y" | "œy" | "eu̝" | "iu̝" | "ey" | "iy" => (230.0, 120.0),
        // consonants
        "p" => (85.0, 50.0),
        "t" | "t̪" => (75.0, 50.0),
        "k" => (80.0, 60.0),
        "b" => (85.0, 60.0),
        "d" => (75.0, 50.0),
        "g" => (80.0, 60.0),
        "ʔ" => (40.0, 30.0),
        // not Klatt's 70/50 and 50/30, which can't hold a closure and its frication (his /t/ alone is 75):
        // the TSP speakers' phones, /tʃ/ 125-140 ms and /dʒ/ 100-110, with Klatt's ratios of minimum to inherent
        "tʃ" => (125.0, 88.0),
        "dʒ" => (100.0, 60.0),
        "f" => (100.0, 80.0),
        "v" => (60.0, 40.0),
        "θ" => (90.0, 60.0),
        "ð" => (50.0, 30.0),
        "s" => (105.0, 60.0),
        "z" => (75.0, 40.0),
        "ʃ" => (105.0, 80.0),
        "ʒ" => (70.0, 40.0),
        "h" => (80.0, 20.0),
        "m" => (70.0, 60.0),
        "n" => (60.0, 50.0),
        "ŋ" => (95.0, 45.0),
        "l" => (80.0, 40.0),
        "l̪" => (80.0, 45.0),
        "ɫ" => (80.0, 40.0),
        "ɹ" => (80.0, 30.0),
        "w" => (80.0, 60.0),
        "j" => (80.0, 40.0),
        "ɾ" => (20.0, 20.0),
        _ => return None,
    })
}

/// The least left of a vowel in a vowel + /ɹ/ nucleus (s): Klatt's shortest vowel minimum, /ɪ/'s.
const NUCLEUS_VOWEL_MIN: f64 = 0.04;

/// Klatt's inherent and minimum duration (ms) of a phoneme, if the table has it.
pub fn inherent_ms(ipa: &str) -> Option<(f64, f64)> {
    table(ipa, Lang::En)
}

/// Klatt's inherent and minimum duration (ms) for `lang`, if the table has it.
pub fn inherent_ms_lang(ipa: &str, lang: Lang) -> Option<(f64, f64)> {
    table(ipa, lang)
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SegInfo {
    pub vowel: bool,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub manner: Option<Manner>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub voiced: Option<bool>,
    /// fallback inherent duration (s) for phonemes outside the table
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub dur: Option<f64>,
    /// the segment's aspiration as its front end decided it (None: the planner's English default)
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub aspirated: Option<bool>,
    /// voice-onset time; `Some(0.0)` marks an explicitly typed unaspirated IPA `˭` (distinct from a
    /// front end that is merely unaspirated, e.g. Spanish `aspirated == Some(false)` with no `vot`)
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub vot: Option<f64>,
}

/// Durations (s) for one phrase of segments (explicit `dur` values are kept).
pub fn klatt_durations(segs: &[Segment], info: impl Fn(&Segment) -> SegInfo) -> Vec<f64> {
    klatt_durations_lang(segs, info, Lang::En)
}

/// Durations (s), selecting language-specific entries such as shared-IPA `oi`.
pub fn klatt_durations_lang(segs: &[Segment], info: impl Fn(&Segment) -> SegInfo, lang: Lang) -> Vec<f64> {
    speech_durations(segs, info, false, lang)
}

pub(super) fn speech_durations(segs: &[Segment], info: impl Fn(&Segment) -> SegInfo, english_speech: bool, lang: Lang) -> Vec<f64> {
    let n = segs.len();
    let inf: Vec<SegInfo> = segs.iter().map(info).collect();
    // words: index ranges split after wordEnd
    let mut word = vec![0usize; n];
    let mut word_start: Vec<usize> = Vec::new();
    for i in 0..n {
        if i == 0 || segs[i - 1].word_end == Some(true) {
            word_start.push(i);
        }
        word[i] = word_start.len() - 1;
    }
    let mut vowels_in_word: BTreeMap<usize, usize> = BTreeMap::new();
    // each word's last vowel: a vowel before it isn't the word's final syllable (found once, not by
    // scanning to the word's end from every vowel, which made one long word quadratic, #244)
    let mut last_vowel_in_word = vec![usize::MAX; word_start.len()];
    for i in 0..n {
        if inf[i].vowel {
            *vowels_in_word.entry(word[i]).or_insert(0) += 1;
            last_vowel_in_word[word[i]] = i;
        }
    }
    let mut last_vowel: isize = -1;
    for i in 0..n {
        if inf[i].vowel {
            last_vowel = i as isize;
        }
    }

    let mut durs: Vec<f64> = segs
        .iter()
        .enumerate()
        .map(|(i, s)| {
            if let Some(d) = s.dur {
                return d;
            }
            let fallback = inf[i].dur.unwrap_or(0.08);
            let (inh0, min0) = table(&s.ipa, lang).unwrap_or((1000.0 * fallback, 600.0 * fallback));
            let (inh, mut min, mut p) = (inh0, min0, 1.0f64);
            if inf[i].vowel {
                let stress = s.stress.unwrap_or(0);
                let final_syl = i as isize == last_vowel;
                let word_final_syl = last_vowel_in_word[word[i]] == i;
                if final_syl {
                    p *= 1.4; // clause-final lengthening
                } else {
                    p *= 0.6; // non-phrase-final shortening
                }
                if !word_final_syl {
                    p *= 0.85; // non-word-final shortening
                }
                if vowels_in_word.get(&word[i]).copied().unwrap_or(1) > 1 {
                    p *= 0.8; // polysyllabic shortening
                }
                if stress == 0 {
                    min *= 0.5; // unstressed: minimum halved, shortened
                    p *= 0.7;
                }
                // the following consonant (same word): voiced fricatives lengthen, voiceless stops shorten
                let nx = if i + 1 < n && word[i + 1] == word[i] && !inf[i + 1].vowel { Some(inf[i + 1]) } else { None };
                if let Some(nx) = nx {
                    let voiced = nx.voiced == Some(true);
                    let mut f = 1.0;
                    if nx.manner == Some(Manner::Fricative) {
                        f = if voiced { 1.6 } else { 1.0 };
                    } else if nx.manner == Some(Manner::Stop) || nx.manner == Some(Manner::Affricate) {
                        f = if voiced { 1.2 } else { 0.7 };
                    } else if nx.manner == Some(Manner::Nasal) {
                        f = 0.85;
                    }
                    p *= if final_syl { f } else { 0.7 + 0.3 * f };
                }
                // vowel next to vowel
                if i + 1 < n && inf[i + 1].vowel {
                    p *= 1.2;
                }
                if i > 0 && inf[i - 1].vowel {
                    p *= 0.7;
                }
                let mut d = min + (inh - min) * p;
                // aspiration after a voiceless stop eats into a stressed vowel's onset: give it back
                let pv = if i > 0 { Some(inf[i - 1]) } else { None };
                // +20 ms repay after a voiceless stop, as main has. Spanish is its own path: a
                // Spanish-unaspirated stop (`aspirated == Some(false)`, no `vot`) takes nothing
                // and repays nothing, while an explicit IPA `˭` (`vot == Some(0.0)`) keeps main's
                // +20 ms. Every other language, and any JSON segment written before this rule
                // (English, Turkish, Finnish, Mandarin), keeps the unconditional repay.
                if stress > 0
                    && pv.is_some_and(|pv| pv.manner == Some(Manner::Stop)
                        && pv.voiced != Some(true)
                        && (lang != Lang::Es || pv.aspirated != Some(false) || pv.vot == Some(0.0)))
                {
                    d += 20.0;
                }
                // Leave a short English nucleus room to voice between the preceding release
                // and the early closure of the next stop.
                if english_speech && stress == 0
                    && pv.is_some_and(|pv| matches!(pv.manner, Some(Manner::Stop | Manner::Affricate)) && pv.voiced != Some(true))
                    && inf.get(i + 1).is_some_and(|nx| matches!(nx.manner, Some(Manner::Stop | Manner::Affricate)))
                {
                    d = d.max(BETWEEN_STOPS_MIN_MS);
                }
                return d / 1000.0;
            }
            // consonants
            let word_initial = i == word_start[word[i]];
            if i as isize > last_vowel && matches!(inf[i].manner, Some(Manner::Nasal | Manner::Lateral | Manner::Approximant)) {
                p *= 1.4;
            }
            if !word_initial {
                p *= 0.85;
            }
            let prev_c = i > 0 && !inf[i - 1].vowel;
            let next_c = i + 1 < n && !inf[i + 1].vowel;
            if prev_c && next_c {
                p *= 0.5;
            } else if prev_c || next_c {
                p *= 0.7;
            }
            (min + (inh - min) * p) / 1000.0
        })
        .collect();
    // Klatt transcribes a vowel and its /ɹ/ as one nucleus (/AR/ "bar", /OR/ "boar"...), where the
    // G2P gives two segments: without this the pair gets the vowel's whole span and the /ɹ/'s on top
    for i in 0..n.saturating_sub(1) {
        // (a vowel in the next word doesn't make it an onset: "car is" has "car"'s nucleus)
        let coda = i + 2 >= n || word[i + 2] != word[i + 1] || !inf[i + 2].vowel;
        if inf[i].vowel && segs[i + 1].ipa == "ɹ" && word[i + 1] == word[i] && coda && segs[i].dur.is_none() && segs[i + 1].dur.is_none() {
            durs[i] = (durs[i] - durs[i + 1]).max(NUCLEUS_VOWEL_MIN);
        }
    }
    // a long sound: the rules' duration, so many times over
    for (d, s) in durs.iter_mut().zip(segs) {
        if let (None, Some(k)) = (s.dur, s.length) {
            *d *= k;
        }
    }
    durs
}
