//! Lyrics → sung syllables, through language front ends (docs/language-front-ends.md). A front
//! end claims the words written in its script and turns each into syllables in IPA; the router
//! here walks the lyrics, sends each word to the front end that claims it, and handles what every
//! language shares: melisma marks, phrase punctuation and word ends.
//!
//! English words come from the pronouncing dictionary (unreduced: sung function words keep full
//! vowels), are split into syllables by the maximal-onset principle with English onset clusters,
//! and the spelling is split to match for display ("twin-kle"). Hangul words go to
//! [`super::korean`], one syllable per block, Cyrillic words to [`super::russian`], kana to
//! [`super::japanese`], one mora per note. Latin script is English unless the player chooses
//! Turkish or Spanish ([`Lang`], [`super::turkish`], [`super::spanish`]): the script can't tell
//! them apart. Typed hyphens force syllable breaks; a lone "-" (or "~") holds the previous vowel
//! onto the next note (melisma), as in vocaloid editors.

use crate::anatomy::human::BodyMix;
use super::english::js_is_space;
use super::japanese::Japanese;
use super::korean::Korean;
use super::mandarin::{Mandarin, MandarinLexicon, Pinyin};
use super::russian::Russian;
use super::finnish::Finnish;
use super::turkish::Turkish;
use super::planner::is_vowel;
use super::{Segment, Syllable};
use serde::{Deserialize, Serialize};

// English onsets (IPA), longest first matters only for the search below
#[rustfmt::skip]
pub(crate) const ONSETS_EN: &[&str] = &[
    "p", "b", "t", "d", "k", "g", "f", "v", "θ", "ð", "s", "z", "ʃ", "ʒ", "h", "m", "n", "l", "ɹ", "w", "j", "tʃ", "dʒ",
    "pl", "bl", "kl", "gl", "fl", "sl", "pɹ", "bɹ", "tɹ", "dɹ", "kɹ", "gɹ", "fɹ", "θɹ", "ʃɹ",
    "sp", "st", "sk", "sm", "sn", "sw", "sf", "tw", "kw", "dw", "gw", "θw",
    "pj", "bj", "kj", "gj", "mj", "nj", "fj", "vj", "hj", "lj",
    "spl", "spɹ", "stɹ", "skɹ", "skw", "skj", "spj",
];

/// Spanish onsets: any consonant alone, the C+l/r clusters, consonant–glide pairs (the rising
/// diphthongs: "cie-lo", "abue-lo"), and "ks" (written x: e-ksa-men).
#[rustfmt::skip]
pub(crate) const ONSETS_ES: &[&str] = &[
    "p", "b", "t", "d", "k", "g", "f", "s", "x", "θ", "ʃ", "ʒ", "ʝ", "m", "n", "ɲ", "l", "r", "ɾ", "w", "j", "tʃ", "h", "β", "ð", "ɣ",
    // the scanner emits the tap ɾ, not r, for a single r; rr is the trill r (kept above)
    "pl", "bl", "kl", "gl", "fl", "pɾ", "bɾ", "tɾ", "dɾ", "kɾ", "gɾ", "fɾ", "ks",
    // a voiced stop between vowels is its fricative allophone (β ð ɣ) before a glide or tap
    "βɾ", "ðɾ", "ɣɾ", "βj", "ðj", "ɣj", "βw", "ðw", "ɣw",
    "pj", "bj", "tj", "dj", "kj", "gj", "fj", "sj", "mj", "nj", "lj", "rj", "xj",
    "pw", "bw", "tw", "dw", "kw", "gw", "fw", "sw", "mw", "nw", "lw", "rw", "xw",
    "tʃj", "tʃw",
];

/// Which language's onset clusters and spelling digraphs a word's syllables follow.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum SyllableLang {
    English,
    Spanish,
}

/// The spelling digraphs that stay together on the right of a syllable break.
const DIGRAPHS_EN: &[&str] = &["th", "sh", "ch", "ph", "wh", "ck", "gh"];
const DIGRAPHS_ES: &[&str] = &["rr", "ll", "ch", "qu", "gu"];

/// A final silent e ("like") is not a syllable in English; Spanish final e always is.
fn silent_e(lang: SyllableLang) -> bool {
    lang == SyllableLang::English
}

/// One syllable of a word, before it gets its text.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SyllableParts {
    pub onset: Vec<Segment>,
    pub nucleus: Segment,
    pub coda: Vec<Segment>,
}

/// Split one word's segments into onset / nucleus / coda syllables (English onsets).
pub fn syllabify_segments(segs: &[Segment]) -> Vec<SyllableParts> {
    syllabify_segments_lang(segs, SyllableLang::English)
}

/// A consonant cluster that can start an English syllable.
pub fn is_english_onset(cluster: &[Segment]) -> bool {
    let cluster: String = cluster.iter().map(|s| s.ipa.as_str()).collect();
    ONSETS_EN.contains(&cluster.as_str())
}

/// A consonant cluster that can start a Spanish syllable.
pub fn is_spanish_onset(cluster: &[Segment]) -> bool {
    let cluster: String = cluster.iter().map(|s| s.ipa.as_str()).collect();
    ONSETS_ES.contains(&cluster.as_str())
}

/// Split one word's segments with the selected language's legal onset clusters.
pub fn syllabify_segments_lang(segs: &[Segment], lang: SyllableLang) -> Vec<SyllableParts> {
    let is_onset: fn(&[Segment]) -> bool = match lang {
        SyllableLang::English => is_english_onset,
        SyllableLang::Spanish => is_spanish_onset,
    };
    syllabify_with(segs, is_onset)
}

/// Split segments by assigning the longest legal onset between two vowel nuclei.
pub fn syllabify_with(segs: &[Segment], is_onset: impl Fn(&[Segment]) -> bool) -> Vec<SyllableParts> {
    let vi: Vec<usize> = segs.iter().enumerate().filter(|(_, s)| is_vowel(&s.ipa, BodyMix::MALE)).map(|(i, _)| i).collect();
    if vi.is_empty() {
        return Vec::new();
    }
    let mut out = Vec::new();
    let mut start = 0;
    for (n, &v) in vi.iter().enumerate() {
        let mut end = segs.len(); // exclusive end of this syllable
        if let Some(&next) = vi.get(n + 1) {
            // consonants between this vowel and the next: the longest legal onset goes right
            let between = &segs[v + 1..next];
            let mut k = 0;
            for len in (1..=between.len()).rev() {
                if is_onset(&between[between.len() - len..]) {
                    k = len;
                    break;
                }
            }
            end = next - k;
        }
        out.push(SyllableParts { onset: segs[start..v].to_vec(), nucleus: segs[v].clone(), coda: segs[v + 1..end].to_vec() });
        start = end;
    }
    out
}

// The spelling is indexed in UTF-16 code units, as the JS string was.
/// Spanish vowels include their written accents ("camión" splits at the ió group).
fn is_spell_vowel(c: u16, lang: SyllableLang) -> bool {
    "aeiouy".bytes().any(|v| v as u16 == c)
        || (lang == SyllableLang::Spanish && matches!(c, 0xE1 | 0xE9 | 0xED | 0xF3 | 0xFA | 0xFC)) // á é í ó ú ü
}
fn is_spell_vowel_ci(c: u16) -> bool {
    "aeiouyAEIOUY".bytes().any(|v| v as u16 == c)
}

/// A Spanish vowel run breaks where the pronunciation has two nuclei — mirroring the G2P's
/// `merge_vowel_runs`: a written accent starts a nucleus ([pa-ís], [dí-a]) and so do two strong
/// vowels ([ca-e], [le-er]); a weak unstressed vowel glides into the next one and a strong + weak
/// pair is one diphthong ([pia-no], [ai-re], [ciu-dad]).
fn split_es_vowel_runs(lower: &[u16], runs: &[[usize; 2]]) -> Vec<[usize; 2]> {
    let acc = |c: u16| matches!(c, 0xE1 | 0xE9 | 0xED | 0xF3 | 0xFA); // á é í ó ú
    let weak = |c: u16| matches!(c, 0x69 | 0x75 | 0xED | 0xFA | 0xFC); // i u í ú ü
    let strong = |c: u16| matches!(c, 0x61 | 0x65 | 0x6F | 0xE1 | 0xE9 | 0xF3); // a e o á é ó
    let mut out = Vec::new();
    for &[s, e] in runs {
        let mut start = s;
        let mut i = s;
        while i < e {
            let v1 = lower[i];
            if i + 1 < e {
                let v2 = lower[i + 1];
                // one nucleus: the pair stays together (a glide, or a falling diphthong token)
                if weak(v1) && !acc(v1)
                    || (strong(v1) && weak(v2) && !acc(v2)
                        && matches!((v1, v2), (0x61, 0x69) | (0x61, 0x75) | (0x65, 0x69) | (0x65, 0x75) | (0x6F, 0x69) | (0x6F, 0x75)))
                {
                    i += 1;
                    continue;
                }
                // two nuclei: the run breaks here
                out.push([start, i + 1]);
                start = i + 1;
            }
            i += 1;
        }
        out.push([start, e]);
    }
    out
}

fn eq_ci(c: u16, lower: u8) -> bool {
    c == lower as u16 || c == lower.to_ascii_uppercase() as u16
}
/// `word.slice(a, b)` (indices clamped to the word)
fn slice(w: &[u16], a: usize, b: usize) -> String {
    let (a, b) = (a.min(w.len()), b.min(w.len()));
    if a >= b { String::new() } else { String::from_utf16_lossy(&w[a..b]) }
}

/// Split a written word into n chunks at its vowel groups (approximate hyphenation, English).
pub fn split_spelling(word: &str, n: usize) -> Vec<String> {
    split_spelling_lang(word, n, SyllableLang::English)
}

/// Split a written word into n chunks at its vowel groups (approximate hyphenation).
pub fn split_spelling_lang(word: &str, n: usize, lang: SyllableLang) -> Vec<String> {
    if n <= 1 {
        return vec![word.to_string()];
    }
    let w: Vec<u16> = word.encode_utf16().collect();
    let lower: Vec<u16> = word.to_lowercase().encode_utf16().collect();
    // /[aeiouyáéíóúü]+/g on the lowercased word
    let mut runs: Vec<[usize; 2]> = Vec::new();
    let mut i = 0;
    while i < lower.len() {
        if is_spell_vowel(lower[i], lang) {
            let s = i;
            while i < lower.len() && is_spell_vowel(lower[i], lang) {
                i += 1;
            }
            runs.push([s, i]);
        } else {
            i += 1;
        }
    }
    // Spanish: a run breaks where the pronunciation has two nuclei (mirroring
    // `merge_vowel_runs`: [pa-ís], [ca-e], [dí-a] split; [pia-no], [ai-re], [ciu-dad] don't)
    let mut groups: Vec<[usize; 2]> = match lang {
        SyllableLang::English => runs,
        SyllableLang::Spanish => split_es_vowel_runs(&lower, &runs),
    };
    let len = w.len();
    // /[^aeiouy]e$/i and /[^aeiouyl]le$/i (English: a final silent e is not a syllable; the
    // Spanish final e always is)
    let silent_e = silent_e(lang) && len >= 2 && eq_ci(w[len - 1], b'e') && !is_spell_vowel_ci(w[len - 2]);
    let le = silent_e && len >= 3 && eq_ci(w[len - 1], b'e') && eq_ci(w[len - 2], b'l') && !is_spell_vowel_ci(w[len - 3]) && !eq_ci(w[len - 3], b'l');
    // a final silent e ("like") is not a syllable, but consonant + "le" is ("twin-kle", "lit-tle")
    if groups.len() > 1 && silent_e && !le && groups[groups.len() - 1][0] + 1 == len {
        groups.pop();
    }
    if groups.len() < n {
        // fewer written vowels than sung syllables (e.g. "fire"): hold the word, then continue marks
        let mut out = vec![word.to_string()];
        out.extend(std::iter::repeat_n("~".to_string(), n - 1));
        return out;
    }
    let digraphs = match lang {
        SyllableLang::English => DIGRAPHS_EN,
        SyllableLang::Spanish => DIGRAPHS_ES,
    };
    while groups.len() > n {
        let last = groups.pop().unwrap();
        let k = groups.len() - 1;
        groups[k][1] = last[1];
    }
    let mut cuts: Vec<usize> = vec![0];
    for i in 0..groups.len() - 1 {
        let (a, b) = (groups[i][1], groups[i + 1][0]); // consonant letters a..b between vowel groups
        // a digraph stays together on the right ("any-where", "fa-ther", "gue-rra"); otherwise
        // one consonant goes right and longer runs split in the middle ("lit-tle", "won-der")
        let gap = b - a;
        let dig = gap >= 2 && {
            let d = [w.get(b - 2).copied(), w.get(b - 1).copied()];
            digraphs.iter().any(|p| {
                let p = p.as_bytes();
                d[0].is_some_and(|c| eq_ci(c, p[0])) && d[1].is_some_and(|c| eq_ci(c, p[1]))
            })
        };
        cuts.push(if dig { b - 2 } else { a + if gap <= 1 { 0 } else { gap / 2 } });
    }
    cuts.push(len);
    (0..cuts.len() - 1).map(|i| slice(&w, cuts[i], cuts[i + 1])).collect()
}

/// Where lyrics get their pronunciations: `EnglishG2P`, or any `Fn(&str, bool) -> Vec<Segment>`.
pub trait WordSource {
    fn word(&self, w: &str, reduce: bool) -> Vec<Segment>;
}

impl<F: Fn(&str, bool) -> Vec<Segment>> WordSource for F {
    fn word(&self, w: &str, reduce: bool) -> Vec<Segment> {
        self(w, reduce)
    }
}

fn is_lyric_punct(c: char) -> bool {
    // ASCII, the full-width forms Chinese and Japanese lyrics use, and the half-width ､ ｡ typed
    // with half-width katakana
    matches!(c, '.' | ',' | ';' | ':' | '!' | '?' | '\n' | '，' | '。' | '！' | '？' | '；' | '：' | '、' | '\u{FF64}' | '\u{FF61}')
}
/// A language front end: claims the words written in its script and turns each into sung syllables
/// (IPA onset, nucleus and coda; each syllable's text is its part of the word's spelling).
pub trait FrontEnd {
    /// A word this front end reads starts with `c`.
    fn starts(&self, c: char) -> bool;
    /// `c` continues a word this front end started.
    fn continues(&self, c: char) -> bool {
        self.starts(c)
    }
    /// Whether this front end reads the whole `word` it scanned (default: yes). A front end that
    /// shares a script with another says no to what isn't its own, and the next one gets the word
    /// (pinyin and English share the Latin alphabet).
    fn claims(&self, _word: &str) -> bool {
        true
    }
    /// Whether a word no front end claimed may retry without its trailing number ("Hola2" as
    /// "Hola", then skip the 2), Speak's numeric filtering. Spanish alone does this: English,
    /// Turkish and Finnish must read their text as they did before.
    fn digit_suffix_recovery(&self) -> bool {
        false
    }
    /// One word → its syllables (the router marks the last as the word's end).
    fn word(&self, word: &str) -> Vec<Syllable>;
    /// The same, knowing the word of this front end just before it in the phrase, for a language
    /// whose words lean on each other (a Russian preposition with no vowel has no note of its
    /// own: it returns no syllables and starts the next word's first one).
    fn word_after(&self, word: &str, _prev: Option<&str>) -> Vec<Syllable> {
        self.word(word)
    }
}

/// English, through a [`WordSource`] (the pronouncing dictionary, or letter-to-sound rules).
pub struct English<'a, W: WordSource>(pub &'a W);

impl<W: WordSource> FrontEnd for English<'_, W> {
    fn starts(&self, c: char) -> bool {
        c.is_ascii_alphabetic() || c == '\''
    }
    fn continues(&self, c: char) -> bool {
        self.starts(c) || c == '-'
    }
    fn word(&self, tok: &str) -> Vec<Syllable> {
        // typed hyphens split syllables explicitly ("ti-ger"); otherwise the dictionary decides
        let parts: Vec<&str> = tok.split('-').filter(|p| !p.is_empty()).collect();
        let mut syls: Vec<Syllable> = Vec::new();
        for part in &parts {
            let sy = syllabify_segments(&self.0.word(&part.to_lowercase(), false));
            let spell: Vec<String> = if parts.len() > 1 {
                let mut v = vec![part.to_string()];
                v.extend(std::iter::repeat_n("~".to_string(), sy.len().saturating_sub(1)));
                v
            } else {
                split_spelling(part, sy.len())
            };
            for (i, s) in sy.into_iter().enumerate() {
                syls.push(Syllable { text: spell.get(i).cloned().unwrap_or_else(|| "~".into()), onset: s.onset, nucleus: s.nucleus, coda: s.coda, melisma: None, word_end: false, phrase_end: false, ..Default::default() });
            }
        }
        syls
    }
}

/// Pinyin tone marks and tone digits that Spanish does not use: a word carrying one is pinyin's,
/// even when Spanish is the selected Latin-script language. The router scans through them so the
/// whole pinyin word is offered to `Pinyin` instead of Spanish claiming a prefix ("n" of "nǐhǎo").
fn is_pinyin_only(c: char) -> bool {
    matches!(c,
        // lowercase pinyin tone marks that are not also Spanish accents
        'ā' | 'ē' | 'ī' | 'ō' | 'ū' | 'ǖ'
        | 'ǎ' | 'ě' | 'ǐ' | 'ǒ' | 'ǔ' | 'ǚ' | 'ǘ'
        | 'à' | 'è' | 'ì' | 'ò' | 'ù' | 'ǜ'
        // uppercase pinyin-only counterparts; shared accents (Á É Í Ó Ú …) stay Spanish's
        | 'Ā' | 'Ē' | 'Ī' | 'Ō' | 'Ū' | 'Ǖ'
        | 'Ǎ' | 'Ě' | 'Ǐ' | 'Ǒ' | 'Ǔ' | 'Ǚ' | 'Ǘ'
        | 'À' | 'È' | 'Ì' | 'Ò' | 'Ù' | 'Ǜ')
}

/// Spanish, through a [`WordSource`] (the Spanish G2P and its dialects). Words are made of ASCII
/// letters and the Spanish written accents; syllables follow the Spanish onsets and the written
/// accents split the spelling ([pa-ís], [dí-a]).
pub struct Spanish<'a, W: WordSource>(pub &'a W);

impl<W: WordSource> FrontEnd for Spanish<'_, W> {
    fn starts(&self, c: char) -> bool {
        c.is_ascii_alphabetic() || c == '\'' || matches!(c, 'á' | 'é' | 'í' | 'ó' | 'ú' | 'ü' | 'ñ' | 'Á' | 'É' | 'Í' | 'Ó' | 'Ú' | 'Ü' | 'Ñ')
    }
    fn continues(&self, c: char) -> bool {
        self.starts(c) || c == '-' || is_pinyin_only(c) || c.is_ascii_digit()
    }
    fn claims(&self, word: &str) -> bool {
        !word.chars().any(|c| is_pinyin_only(c) || c.is_ascii_digit())
    }
    /// Speak filters digits after Spanish words ("Hola2"); this front end alone retries without
    /// them, so English, Turkish and Finnish keep main's reading of "ǎn6".
    fn digit_suffix_recovery(&self) -> bool {
        true
    }
    fn word(&self, tok: &str) -> Vec<Syllable> {
        // typed hyphens split syllables explicitly ("gra-cias"); otherwise the G2P decides
        let parts: Vec<&str> = tok.split('-').filter(|p| !p.is_empty()).collect();
        let mut syls: Vec<Syllable> = Vec::new();
        for part in &parts {
            let sy = syllabify_segments_lang(&self.0.word(&part.to_lowercase(), false), SyllableLang::Spanish);
            let spell: Vec<String> = if parts.len() > 1 {
                let mut v = vec![part.to_string()];
                v.extend(std::iter::repeat_n("~".to_string(), sy.len().saturating_sub(1)));
                v
            } else {
                split_spelling_lang(part, sy.len(), SyllableLang::Spanish)
            };
            for (i, s) in sy.into_iter().enumerate() {
                syls.push(Syllable { text: spell.get(i).cloned().unwrap_or_else(|| "~".into()), onset: s.onset, nucleus: s.nucleus, coda: s.coda, melisma: None, word_end: false, phrase_end: false, ..Default::default() });
            }
        }
        syls
    }
}

enum Token {
    Word(usize, String),
    Mark(char),
}

/// Words (with the index of the front end that claims them), melisma marks and phrase punctuation,
/// in order. For English and precomposed Hangul this is the TypeScript engine's
/// `text.match(/[A-Za-z'][A-Za-z'\-]*|[가-힣]+|(?<=\s|^)[~-](?=\s|$)|[.,;:!?\n]/g)`, except that
/// a lone mark may also be followed by punctuation (`(?=\s|$|[.,;:!?…])`, any of
/// [`is_lyric_punct`]): TypeScript dropped "star ~, how"'s hold, and its fixture has no such case.
fn lyric_tokens(text: &str, front_ends: &[&dyn FrontEnd]) -> Vec<Token> {
    let s: Vec<char> = text.chars().collect();
    let mut out = Vec::new();
    let mut i = 0;
    // where each front end may claim again after declining a word (the end of that word)
    let mut barred = vec![0usize; front_ends.len()];
    while i < s.len() {
        let c = s[i];
        // the first front end that starts here and claims the word it scans. A front end that
        // declines a word (pinyin and English share the Latin alphabet) can't claim a piece of it
        // either: the others read that span as they would without it ("café" stays English's "caf",
        // not "caf" and a pinyin "é"), and nothing in it is lost ("Zürich" is "Z" "rich", as on main)
        let mut word = None;
        let mut token_end = i + 1;
        for (k, f) in front_ends.iter().enumerate() {
            if !f.starts(c) || barred[k] > i {
                continue;
            }
            let mut j = i + 1;
            while j < s.len() && f.continues(s[j]) {
                j += 1;
            }
            token_end = j;
            let w: String = s[i..j].iter().collect();
            if f.claims(&w) {
                word = Some((k, j, w));
                break;
            }
            barred[k] = j;
        }
        if let Some((k, j, w)) = word {
            out.push(Token::Word(k, w));
            i = j;
            continue;
        }
        // A trailing number must not poison a word the Spanish front end can claim. The Spanish
        // front end alone retries a shorter word ending just before the first digit ("Hola2" →
        // Spanish "Hola", then skip 2), matching Speak's numeric filtering. Other languages do
        // not: "ǎn6" is English's "n" and nothing in Turkish or Finnish, as on main. Valid pinyin
        // numbers never reach here: `Pinyin` claims them first. No backtracking is offered for
        // words without digits (MIXed stays English).
        if let Some(first_digit) = (i..token_end).find(|&k| s[k].is_ascii_digit())
            && first_digit > i
        {
            let shorter: String = s[i..first_digit].iter().collect();
            for (k, f) in front_ends.iter().enumerate() {
                if f.starts(c) && f.digit_suffix_recovery() && f.claims(&shorter) {
                    out.push(Token::Word(k, shorter));
                    // the front end declined the whole token only because of its digits, so the
                    // retry releases it from the digit on: "hola2mundo" is "hola" + "mundo", not
                    // "hola" and the rest of the token swallowed by the bar set above
                    barred[k] = first_digit;
                    i = first_digit;
                    break;
                }
            }
            if i == first_digit {
                continue;
            }
        }
        // a "-" or "~" standing alone, though punctuation may follow it ("star ~,": dropped before,
        // and the song came out a syllable short). On a word's edge ("~f", "g~") it holds nothing
        let melisma = (c == '~' || c == '-') && (i == 0 || js_is_space(s[i - 1]))
            && (i + 1 == s.len() || js_is_space(s[i + 1]) || is_lyric_punct(s[i + 1]));
        if melisma || is_lyric_punct(c) {
            out.push(Token::Mark(c));
        }
        i += 1;
    }
    out
}

/// Lyrics text → syllables, each word read by the first front end that claims it. Characters no
/// front end claims (other scripts, symbols) are skipped.
pub fn read_lyrics(text: &str, front_ends: &[&dyn FrontEnd]) -> Vec<Syllable> {
    let mut out: Vec<Syllable> = Vec::new();
    // the word before this one and its front end, within a phrase
    let mut prev: Option<(usize, String)> = None;
    for tok in lyric_tokens(&super::english::normalize_apostrophes(text), front_ends) {
        match tok {
            Token::Mark(c) if is_lyric_punct(c) => {
                prev = None;
                if let Some(last) = out.last_mut() {
                    last.phrase_end = true;
                }
            }
            Token::Mark(_) => {
                if let Some(prev) = out.last() {
                    let s = Syllable { text: "~".into(), onset: vec![], nucleus: prev.nucleus.clone(), coda: vec![], melisma: Some(true), word_end: prev.word_end, phrase_end: false, offglide_share: prev.offglide_share, ..Default::default() };
                    out.push(s);
                }
            }
            Token::Word(k, w) => {
                let before = prev.as_ref().filter(|(pk, _)| *pk == k).map(|(_, p)| p.as_str());
                let mut syls = front_ends[k].word_after(&w, before);
                if let Some(last) = syls.last_mut() {
                    last.word_end = true;
                }
                out.append(&mut syls);
                prev = Some((k, w));
            }
        }
    }
    out
}

/// Lyrics text → syllables through the built-in front ends that need no data beyond the English
/// dictionary: every built-in front end but Mandarin's characters (they need its lexicon; see
/// [`lyrics_to_syllables_with`]).
pub fn lyrics_to_syllables(text: &str, g2p: &impl WordSource) -> Vec<Syllable> {
    lyrics_to_syllables_with(text, g2p, &MandarinLexicon::new())
}

/// Lyrics → sung syllables through every built-in front end: pinyin (only words with tones; before
/// the Latin-script language, which shares its alphabet), English (`g2p`), Turkish or Spanish,
/// Korean, Russian, Japanese kana, and Mandarin with its lexicon (empty: Han characters are
/// skipped). The one list the app, the wasm engine and the CLI all read lyrics through, so a new
/// front end can't be missing from one of them.
pub fn lyrics_to_syllables_with(text: &str, g2p: &impl WordSource, zh: &MandarinLexicon) -> Vec<Syllable> {
    lyrics_in(text, g2p, zh, Lang::En)
}

/// The language selected for Latin-script text in Speak and Sing.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Lang {
    #[default]
    En,
    Tr,
    Es,
    Fi,
}

/// Lyrics → sung syllables through every built-in front end, with Latin script read as `lang`:
/// pinyin (only words with tones; before the Latin-script language, which shares its alphabet),
/// English (`g2p`), Turkish, Spanish or Finnish, Korean, Russian, Japanese kana, and Mandarin with
/// its lexicon (empty: Han characters are skipped). The one list the app, the wasm engine and the
/// CLI all read lyrics through, so a new front end can't be missing from one of them.
pub fn lyrics_in(text: &str, g2p: &impl WordSource, zh: &MandarinLexicon, lang: Lang) -> Vec<Syllable> {
    match lang {
        Lang::En => read_lyrics(text, &[&Pinyin, &English(g2p), &Korean, &Russian, &Japanese, &Mandarin(zh)]),
        Lang::Tr => read_lyrics(text, &[&Pinyin, &Turkish, &Korean, &Russian, &Japanese, &Mandarin(zh)]),
        // Spanish before pinyin: "tú", "sí", "té" are both, and the selected language wins. A word
        // carrying a pinyin-only tone mark or digit is declined by Spanish, so "nǐhǎo"/"ni3" stay pinyin.
        Lang::Es => {
            let nfc = super::spanish::normalize_spanish(text);
            read_lyrics(&nfc, &[&Spanish(g2p), &Pinyin, &Korean, &Russian, &Japanese, &Mandarin(zh)])
        }
        Lang::Fi => {
            let nfc = super::finnish::normalize_nfc(text);
            let mut out = read_lyrics(&nfc, &[&Pinyin, &Finnish, &Korean, &Russian, &Japanese, &Mandarin(zh)]);
            super::finnish::adjust_boundaries(&mut out);
            out
        }
    }
}
