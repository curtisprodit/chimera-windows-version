//! The Spanish G2P, one test per rule: digraphs and silent h, soft/hard c and g, v→b, the r
//! tap/trill rules, diphthongs and hiatus, the written-accent stress rules, function words,
//! allophones (β ð ɣ, s voicing, n velarisation), the dialect switches, Spanish syllabification
//! and the singing path. `say` runs the word through the real phrase path; the stress mark ˈ
//! sits directly on the stressed segment (the syllable's vowel), as `Segment.stress` carries it.

use chimera::phonetics::spanish::{CASTELLANO, Dialect, Ll, NEUTRO, RIOPLATENSE, SpanishG2P};
use chimera::phonetics::mandarin::MandarinLexicon;
use chimera::phonetics::syllables::{Lang, SyllableLang, lyrics_in, split_spelling, split_spelling_lang, syllabify_segments_lang};
use chimera::phonetics::Segment;

fn lyrics_es(text: &str, g: &SpanishG2P) -> Vec<chimera::phonetics::Syllable> {
    lyrics_in(text, g, &MandarinLexicon::new(), Lang::Es)
}

/// one word through the real phrase path (word-level allophones included), IPA with stress marks
fn say(g: &SpanishG2P, w: &str) -> String {
    g.to_phrases(w)[0].segments.iter().map(|s| {
        let mut out = String::new();
        match s.stress {
            Some(1) => out.push('ˈ'),
            Some(2) => out.push('ˌ'),
            _ => {}
        }
        out.push_str(&s.ipa);
        out
    }).collect()
}

fn g2p() -> SpanishG2P {
    SpanishG2P::new()
}

/// the words of a phrase and their IPA, comma-joined for readability
fn phrase(g: &SpanishG2P, text: &str) -> String {
    g.to_phrases(text).iter().map(|p| {
        let ipa = p.segments.iter().map(|s| s.ipa.as_str()).collect::<Vec<_>>().join("");
        format!("{}({})", p.words.join(" "), ipa)
    }).collect::<Vec<_>>().join(" || ")
}

#[test]
fn digraphs_and_silent_h() {
    let g = g2p();
    assert_eq!(say(&g, "chico"), "tʃˈiko");
    assert_eq!(say(&g, "llave"), "ʝˈaβe");
    assert_eq!(say(&g, "perro"), "pˈero");
    assert_eq!(say(&g, "guerra"), "gˈera");
    assert_eq!(say(&g, "guitarra"), "gitˈara");
    assert_eq!(say(&g, "hueso"), "wˈeso");
    assert_eq!(say(&g, "hola"), "ˈola");
    assert_eq!(say(&g, "pingüino"), "piŋgwˈino");
    assert_eq!(say(&g, "vergüenza"), "beɾɣwˈensa");
}

#[test]
fn soft_and_hard_c_and_g() {
    let g = g2p();
    // soft c → [s] (seseo); hard c → [k]; "cc" = [ks]
    assert_eq!(say(&g, "cine"), "sˈine");
    // accented front vowels still make c/g soft (the user's Speak report: crecí → kreki)
    assert_eq!(say(&g, "crecí"), "kɾesˈi");
    assert_eq!(say(&g, "césped"), "sˈespeð");
    assert_eq!(say(&g, "gélido"), "xˈeliðo");
    assert_eq!(say(&g, "régimen"), "rˈeximen");
    assert_eq!(say(&g, "casa"), "kˈasa");
    assert_eq!(say(&g, "cocción"), "koksjˈon");
    assert_eq!(say(&g, "química"), "kˈimika");
    assert_eq!(say(&g, "queso"), "kˈeso");
    assert_eq!(say(&g, "quota"), "kwˈota");
    // soft g → [x]; hard g → [g]
    assert_eq!(say(&g, "gente"), "xˈente");
    assert_eq!(say(&g, "jamón"), "xamˈon");
    assert_eq!(say(&g, "mango"), "mˈaŋgo");
    assert_eq!(say(&g, "agenda"), "axˈenda");
    // x = [ks]
    assert_eq!(say(&g, "examen"), "eksˈamen");
    assert_eq!(say(&g, "taxi"), "tˈaksi");
    // x retains its historical [x] in México and its derivatives
    assert_eq!(say(&g, "México"), "mˈexiko");
    assert_eq!(say(&g, "mexicano"), "mexikˈano");
    // word-initial x is [s], not [ks]
    assert_eq!(say(&g, "xilófono"), "silˈofono");

    let word = |w: &str| g.word(w, false);
    let phone = |w: &str, ipa: &str| word(w).into_iter().find(|s| s.ipa == ipa).unwrap();
    assert_eq!(phone("chico", "tʃ").length, Some(1.2));
    assert_eq!(phone("hacha", "tʃ").length, Some(1.2));
    assert_eq!(phone("ancho", "tʃ").length, Some(1.2));
    assert_eq!(phone("leche", "tʃ").length, None);
    assert_eq!(phone("noche", "tʃ").length, None);
    assert_eq!(word("país").last().unwrap().length, Some(1.25));
    assert_eq!(word("más").last().unwrap().length, None);

    // The rule is shared by all three presets; Castellano changes soft c to [θ].
    for (dialect, expected) in [(NEUTRO, "kɾesˈi"), (RIOPLATENSE, "kɾesˈi"), (CASTELLANO, "kɾeθˈi")] {
        let mut dialect_g2p = SpanishG2P::new();
        dialect_g2p.set_dialect(dialect);
        assert_eq!(say(&dialect_g2p, "crecí"), expected);
    }
}

#[test]
fn v_is_b_and_the_stops_fricativise() {
    let g = g2p();
    assert_eq!(say(&g, "vaso"), "bˈaso");
    // intervocalic (and after a continuant) b d g are fricatives
    assert_eq!(say(&g, "lobo"), "lˈoβo");
    assert_eq!(say(&g, "dedo"), "dˈeðo");
    assert_eq!(say(&g, "verde"), "bˈeɾðe");
    assert_eq!(say(&g, "algo"), "ˈalɣo");
    // after /l/ the d stays a stop
    assert_eq!(say(&g, "caldo"), "kˈaldo");
    // after a pause or a nasal they are stops
    assert_eq!(say(&g, "tengo"), "tˈeŋgo");
    assert_eq!(say(&g, "guapo"), "gwˈapo");
    assert_eq!(say(&g, "agua"), "ˈaɣwa");
}

#[test]
fn tap_and_trill_rules() {
    let g = g2p();
    // rr = trill; single r between vowels = tap
    assert_eq!(say(&g, "carro"), "kˈaro");
    assert_eq!(say(&g, "caro"), "kˈaɾo");
    // trill at word start and after n, l, s
    assert_eq!(say(&g, "rey"), "rˈei");
    assert_eq!(say(&g, "enredo"), "enrˈeðo");
    assert_eq!(say(&g, "alrededor"), "alreðeðˈoɾ");
    assert_eq!(say(&g, "Israel"), "izraˈel");
    let trill = g.word("guerra", false).into_iter().find(|s| s.ipa == "r").unwrap();
    let initial_trill = g.word("régimen", false).into_iter().find(|s| s.ipa == "r").unwrap();
    let tap = g.word("caro", false).into_iter().find(|s| s.ipa == "ɾ").unwrap();
    let cluster_tap = g.word("crecí", false).into_iter().find(|s| s.ipa == "ɾ").unwrap();
    assert_eq!(trill.length, Some(1.4));
    assert_eq!(initial_trill.length, None);
    assert_eq!(tap.length, None);
    assert_eq!(cluster_tap.length, Some(1.4));
}

#[test]
fn diphthongs_and_hiatus() {
    let g = g2p();
    // falling diphthongs are one token (the planner glides them)
    assert_eq!(say(&g, "aire"), "ˈaiɾe");
    assert_eq!(say(&g, "seis"), "sˈeis");
    assert_eq!(say(&g, "auto"), "ˈauto");
    assert_eq!(say(&g, "soy"), "sˈoi");
    // rising diphthongs are a glide + nucleus
    assert_eq!(say(&g, "tierra"), "tjˈera");
    assert_eq!(say(&g, "piano"), "pjˈano");
    assert_eq!(say(&g, "cuento"), "kwˈento");
    assert_eq!(say(&g, "ciudad"), "sjuðˈað");
    assert_eq!(say(&g, "cuidado"), "kwiðˈaðo");
    // accented weak vowels and strong+strong break the hiatus
    assert_eq!(say(&g, "país"), "paˈis");
    assert_eq!(say(&g, "púa"), "pˈua");
    assert_eq!(say(&g, "día"), "dˈia");
    assert_eq!(say(&g, "leer"), "leˈeɾ");
    assert_eq!(say(&g, "cae"), "kˈae");
    // the y of "muy" is the offglide [j], not a glide before a nucleus
    assert_eq!(say(&g, "muy"), "mˈui");
}

#[test]
fn written_accent_stress_rules() {
    let g = g2p();
    // the accent wins (agudas, llanas, esdrújulas alike)
    assert_eq!(say(&g, "camión"), "kamjˈon");
    assert_eq!(say(&g, "árbol"), "ˈaɾβol");
    assert_eq!(say(&g, "rápido"), "rˈapiðo");
    assert_eq!(say(&g, "azúcar"), "asˈukaɾ");
    assert_eq!(say(&g, "cómpramelo"), "kˈompɾamelo");
    // no accent: ends in vowel/n/s → penult, else last
    assert_eq!(say(&g, "casa"), "kˈasa");
    assert_eq!(say(&g, "cantan"), "kˈantan");
    assert_eq!(say(&g, "amores"), "amˈoɾes");
    assert_eq!(say(&g, "papel"), "papˈel");
    assert_eq!(say(&g, "raíz"), "raˈis");
    assert_eq!(say(&g, "reloj"), "relˈox");
    // a final s after a consonant does not open the word: robots and mamuts are aguda
    assert_eq!(say(&g, "robots"), "roβˈots");
    assert_eq!(say(&g, "mamuts"), "mamˈuts");
    // monosyllabic content words are stressed, function words are not
    assert_eq!(say(&g, "sol"), "sˈol");
    assert_eq!(say(&g, "el"), "el");
    assert_eq!(say(&g, "de"), "de");
    assert_eq!(say(&g, "que"), "ke");
    assert_eq!(say(&g, "y"), "i");
    // accented function words stay stressed
    assert_eq!(say(&g, "sí"), "sˈi");
    assert_eq!(say(&g, "mí"), "mˈi");
    assert_eq!(say(&g, "qué"), "kˈe");
}

#[test]
fn allophones_in_phrases() {
    let g = g2p();
    // /s/ voices before a voiced consonant (and then fricativises the next stop too)
    assert!(phrase(&g, "mismo").contains("(mizmo)"));
    assert!(phrase(&g, "desde").contains("(dezðe)"));
    // /n/ velarises before k, g, x
    assert!(phrase(&g, "banco").contains("(baŋko)"));
    // cross-word b/d/g after a vowel are fricatives, after a nasal they are stops
    assert!(phrase(&g, "la boca").contains("(laβoka)"));
    assert!(phrase(&g, "en boca").contains("(enboka)"));
}

#[test]
fn phrases_and_intonation() {
    let g = g2p();
    let ps = g.to_phrases("Hola. ¿Cómo estás?");
    assert_eq!(ps.len(), 2);
    assert_eq!(ps[0].intonation, chimera::phonetics::Intonation::Statement);
    assert_eq!(ps[1].intonation, chimera::phonetics::Intonation::Question);
    assert_eq!(ps[0].words, vec!["hola".to_string()]);
    assert_eq!(ps[1].words, vec!["cómo".to_string(), "estás".to_string()]);
    // accented letters hold words together ("cami-ón" would be two words)
    assert_eq!(g.to_phrases("Camión").len(), 1);
    // digits say nothing yet (number words are a later step): "hola" survives, "3" is dropped
    assert_eq!(g.to_phrases("Hola 3")[0].words, vec!["hola".to_string()]);
}

#[test]
fn dialect_switches() {
    let g2p = |d: Dialect| {
        let mut g = SpanishG2P::new();
        g.set_dialect(d);
        g
    };
    // distinción: z and soft c say [θ]
    assert_eq!(say(&g2p(CASTELLANO), "caza"), "kˈaθa");
    assert_eq!(say(&g2p(CASTELLANO), "zapato"), "θapˈato");
    // sheísmo: ll and consonantal y say [ʃ]
    assert_eq!(say(&g2p(RIOPLATENSE), "lluvia"), "ʃˈuβja");
    assert_eq!(say(&g2p(RIOPLATENSE), "mayo"), "mˈaʃo");
    // zheísmo and lleísta variants
    assert_eq!(say(&g2p(Dialect { seseo: true, ll: Ll::Zheismo, aspirated_s: false }), "llave"), "ʒˈaβe");
    assert_eq!(say(&g2p(Dialect { seseo: true, ll: Ll::Lleista, aspirated_s: false }), "llave"), "ʎˈaβe");
    // Rioplatense /s/ weakens before a consonant, while word-final /s/ remains audible
    assert_eq!(say(&g2p(RIOPLATENSE), "mismo"), "mˈihmo");
    assert_eq!(say(&g2p(RIOPLATENSE), "más"), "mˈas");
    assert_eq!(say(&g2p(RIOPLATENSE), "país"), "paˈis");
    assert_eq!(say(&g2p(RIOPLATENSE), "casa"), "kˈasa");
    // the default is neutro: seseo, jeísmo, s kept
    assert_eq!(say(&g2p(NEUTRO), "llave"), "ʝˈaβe");
    assert_eq!(say(&g2p(NEUTRO), "caza"), "kˈasa");
    // the dialect round-trips through its JSON (what the wasm call passes)
    let d: Dialect = serde_json::from_str(r#"{"seseo": false, "ll": "lleista", "aspiratedS": true}"#).unwrap();
    assert_eq!(d, Dialect { seseo: false, ll: Ll::Lleista, aspirated_s: true });
}

#[test]
fn spanish_syllables_for_singing() {
    let g = g2p();
    // consonant–glide onsets and digraph codas split the Spanish way
    let parts = syllabify_segments_lang(&g.word("tierra", false), SyllableLang::Spanish);
    let nuclei: Vec<String> = parts.iter().map(|p| p.nucleus.ipa.clone()).collect();
    assert_eq!(nuclei, vec!["e".to_string(), "a".to_string()]); // tje-rra: two nuclei
    let onsets: Vec<String> = parts.iter().map(|p| p.onset.iter().map(|s| s.ipa.as_str()).collect()).collect();
    assert_eq!(onsets, vec!["tj".to_string(), "r".to_string()]);
    // the hiatus keeps two nuclei ("pa-ís")
    assert_eq!(syllabify_segments_lang(&g.word("país", false), SyllableLang::Spanish).len(), 2);
    // spelling splits keep the digraph right ("gue-rra") and "qu" whole ("que-so")
    assert_eq!(split_spelling_lang("guerra", 2, SyllableLang::Spanish), vec!["gue", "rra"]);
    assert_eq!(split_spelling_lang("queso", 2, SyllableLang::Spanish), vec!["que", "so"]);
    assert_eq!(split_spelling_lang("camión", 2, SyllableLang::Spanish), vec!["ca", "mión"]);
    assert_eq!(split_spelling_lang("tierra", 2, SyllableLang::Spanish), vec!["tie", "rra"]);
    // a hiatus breaks the written run too ([pa-ís], [le-er], [ca-e]); the diphthong stays whole
    assert_eq!(split_spelling_lang("país", 2, SyllableLang::Spanish), vec!["pa", "ís"]);
    assert_eq!(split_spelling_lang("leer", 2, SyllableLang::Spanish), vec!["le", "er"]);
    assert_eq!(split_spelling_lang("cae", 2, SyllableLang::Spanish), vec!["ca", "e"]);
    assert_eq!(split_spelling_lang("ruido", 2, SyllableLang::Spanish), vec!["rui", "do"]);
    // "güi" stays whole (the ü is a glide): pin-güi-no
    assert_eq!(split_spelling_lang("pingüino", 3, SyllableLang::Spanish), vec!["pin", "güi", "no"]);
    // English spelling is untouched (its final e is silent; the Spanish final e never is)
    assert_eq!(split_spelling("little", 2), vec!["lit", "tle"]);
    assert_eq!(split_spelling_lang("café", 2, SyllableLang::Spanish), vec!["ca", "fé"]);
}

#[test]
fn spanish_lyrics_to_syllables() {
    let g = g2p();
    // one syllable per note; the display text keeps its spelling (and its case)
    let syls = lyrics_es("La luna llena", &g);
    let texts: Vec<&str> = syls.iter().map(|s| s.text.as_str()).collect();
    assert_eq!(texts, vec!["La", "lu", "na", "lle", "na"]);
    // the hiatus "país" gives two notes
    let syls = lyrics_es("país", &g);
    assert_eq!(syls.len(), 2);
    assert_eq!(syls[0].text, "pa");
    assert_eq!(syls[1].text, "ís");
    // accented letters are word characters in lyrics
    assert!(lyrics_es("camión", &g).len() >= 2);
    // the sung split keeps the diphthong on one note's text
    assert_eq!(lyrics_es("pingüino", &g).iter().map(|s| s.text.as_str()).collect::<Vec<_>>(), vec!["pin", "güi", "no"]);
    // a phrase break still ends the word before it
    let syls = lyrics_es("corazón, corazón", &g);
    assert!(syls[2].phrase_end);
    // the scanner's tap ɾ and the voiced-stop allophones are legal onsets, so these stay together
    let onset = |w: &str| lyrics_es(w, &g)[1].onset.iter().map(|c| c.ipa.as_str()).collect::<String>();
    assert_eq!(lyrics_es("abrazo", &g).len(), 3);
    assert_eq!(onset("abrazo"), "βɾ");
    assert_eq!(lyrics_es("agua", &g).len(), 2);
    assert_eq!(onset("agua"), "ɣw");
    assert_eq!(onset("padre"), "ðɾ");
}

#[test]
fn decomposed_accents_are_read_as_composed() {
    let g = g2p();
    // NFD input: the mark comes after its letter. Speak and Sing must see the composed letter.
    assert_eq!(say(&g, "PAI\u{0301}S"), say(&g, "PAÍS"));
    assert_eq!(say(&g, "MAN\u{0303}ANA"), say(&g, "MAÑANA"));
    assert_eq!(say(&g, "PINGU\u{0308}INO"), say(&g, "PINGÜINO"));
    // the three reported failures: país loses its second note and /s/, mañana its /ɲ/,
    // pingüino gains a note
    let pais = lyrics_es("PAI\u{0301}S", &g);
    assert_eq!(pais.len(), 2);
    assert_eq!(pais[1].coda.iter().map(|c| c.ipa.as_str()).collect::<Vec<_>>(), vec!["s"]);
    assert!(lyrics_es("MAN\u{0303}ANA", &g).iter().any(|s| s.onset.iter().any(|c| c.ipa == "ɲ")));
    assert_eq!(lyrics_es("PINGU\u{0308}INO", &g).len(), 3);
}

#[test]
fn spanish_stops_are_not_aspirated() {
    use chimera::control::score::ControlKey;
    use chimera::phonetics::planner::{PlanOptions, plan_utterance};

    // a syllable-initial /p/ before a vowel: the planner's default is English's rule (folds wide
    // open, 0.36); the Spanish front end marks its stops `aspirated: false`, and the planner
    // barely parts them (0.22)
    let aspiration = |segs: &[Segment]| {
        let plan = plan_utterance(segs, &PlanOptions { body: "male".into(), t0: 0.05, ..Default::default() });
        plan.gestures.iter().find(|g| g.label.as_ref().is_some_and(|label| label.as_str() == "aspiration")).map(|g| g.targets.get(ControlKey::ABDUCTION).unwrap_or(0.0))
    };
    let english = vec![Segment::new("p"), Segment::new("a")];
    assert_eq!(aspiration(&english), Some(0.36));
    let spanish = g2p().word("paso", false);
    assert_eq!(spanish[0].aspirated, Some(false));
    assert_eq!(aspiration(&spanish[..2]), Some(0.22));
    // the durations repay a real aspiration only: the English rule gives the stressed vowel back
    // the +20 ms after any voiceless stop; the Spanish path withholds it after its unaspirated one
    let aspirated_pair = vec![Segment::new("p"), Segment { stress: Some(1), ..Segment::new("a") }];
    let end = |segs: &[Segment], lang: Lang| plan_utterance(segs, &PlanOptions { body: "male".into(), t0: 0.05, lang, ..Default::default() }).end;
    assert!((end(&aspirated_pair, Lang::En) - end(&spanish[..2], Lang::Es) - 0.02).abs() < 1e-9);
}

#[test]
fn spanish_oi_is_180_80_not_a_global_change() {
    use chimera::phonetics::durations::{SegInfo, inherent_ms_lang, klatt_durations_lang};

    // Spanish `oi` (o+i diphthong) is shorter than English's `ɔɪ`/Finnish `oi`; it is not globalized.
    let segs = g2p().word("oigo", false);
    assert!(segs.iter().any(|s| s.ipa == "oi"), "{segs:?}");
    let durs = klatt_durations_lang(&segs, |_| SegInfo::default(), Lang::Es);
    let d = durs[segs.iter().position(|s| s.ipa == "oi").unwrap()];
    // inherent 180 ms; not Finnish's 230 ms; `oi` per-language in `durations::table`, not shadowed/global
    assert!(d < 0.23 && d > 0.10, "oi dur {d}");
    assert_eq!(inherent_ms_lang("oi", Lang::Es), Some((180.0, 80.0)));
    // Finnish `oi` must keep main's shared 230/120 timing; `Soi!` must not inherit Spanish `oi`.
    assert_eq!(inherent_ms_lang("oi", Lang::Fi), Some((230.0, 120.0)));
    assert_eq!(inherent_ms_lang("oi", Lang::En), Some((230.0, 120.0)));
}

#[test]
fn es_sing_keeps_pinyin_only_marks_and_digit_suffix_spanish_fallback() {
    let g = g2p();

    let nihao = lyrics_es("NǏHǍO", &g);
    assert_eq!(nihao.len(), 2, "{nihao:?}");
    assert_eq!(nihao[0].text, "NǏ");
    assert_eq!(nihao[0].nucleus.ipa, "i");
    assert_eq!(nihao[1].text, "HǍO");
    assert_eq!(nihao[1].nucleus.ipa, "aʊ̠");
    // Selected Spanish does not take Mandarin pinyin back because `o`/`a` are Spanish letters.
    assert!(!nihao.iter().any(|s| s.nucleus.ipa == "o" && s.nucleus.stress == Some(1) && s.text == "O"));

    let lv = lyrics_es("lǘ", &g);
    assert_eq!(lv.len(), 1, "{lv:?}");
    assert_eq!(lv[0].nucleus.ipa, "y");
    assert_eq!(lv[0].onset.iter().map(|s| s.ipa.as_str()).collect::<Vec<_>>(), ["l"]);

    let hola2 = lyrics_es("Hola2", &g);
    assert_eq!(hola2.len(), 2, "{hola2:?}");
    assert_eq!(hola2[0].nucleus.ipa, "o");
    assert_eq!(hola2[1].nucleus.ipa, "a");
    assert_eq!(hola2[1].onset.iter().map(|s| s.ipa.as_str()).collect::<Vec<_>>(), ["l"]);

    // Do not break numeric pinyin or Spanish accents while widening Spanish's rejection check.
    for (text, expected) in [("ni3", 1), ("ni3hao3", 2), ("de5", 1), ("Xī'ān", 2), ("Nǚ", 1)] {
        let got = lyrics_es(text, &g);
        assert_eq!(got.len(), expected, "{text}: {got:?}");
    }
    for text in ["PAÍS", "MAÑANA", "PINGÜINO", "tú", "sí", "té", "Córdoba", "Hola"] {
        assert!(!lyrics_es(text, &g).is_empty(), "{text}");
    }
}

#[test]
fn explicit_ipa_unaspirated_keeps_mains_vowel_compensation() {
    use chimera::phonetics::ipa::tokenize_ipa;
    use chimera::phonetics::planner::{PlanOptions, plan_utterance};

    let vowel_dur = |text: &str| {
        let segs = tokenize_ipa(text);
        let plan = plan_utterance(&segs, &PlanOptions { body: "male".into(), t0: 0.05, ..Default::default() });
        let a = plan.segments.iter().find(|s| s.ipa == "a").expect("a");
        a.t1 - a.t0
    };
    // explicit IPA ˭: `aspirated == Some(false)` + `vot == Some(0.0)` → +20 ms, like main;
    let unaspirated = tokenize_ipa("p˭ˈa");
    assert_eq!(unaspirated[0].aspirated, Some(false));
    assert_eq!(unaspirated[0].vot, Some(0.0));
    assert!((vowel_dur("p˭ˈa") - vowel_dur("pˈa")).abs() < 1e-9); // keeps main's +20
    // Spanish-unaspirated (`aspirated == Some(false)`, no `vot`) does NOT repay — covered by
    // `spanish_stops_are_not_aspirated`; here just assert the distinguishing marker is absent.
    let spanish = g2p().word("paso", false);
    assert_eq!(spanish[0].aspirated, Some(false));
    assert!(spanish[0].vot.is_none());
}

#[test]
fn lateral_release_before_stops_is_spanish_only() {
    use chimera::phonetics::planner::{PlanOptions, plan_utterance};

    let has_release = |segments: &[Segment]| {
        plan_utterance(segments, &PlanOptions::default()).gestures.iter().any(|g| {
            g.label.as_ref().is_some_and(|label| label.as_str() == "lateral release")
        })
    };
    let spanish = g2p().word("alto", false);
    assert!(spanish.iter().any(|s| s.ipa == "t" && s.lateral_release));
    assert!(has_release(&spanish));

    let english = vec![Segment::new("l"), Segment::new("t"), Segment::new("o")];
    assert!(!has_release(&english));
}

#[test]
fn lateral_release_round_trips_through_json() {
    // the wasm boundary is JSON: without the field the native gesture never reached the browser
    let seg = Segment { ipa: "t".into(), lateral_release: true, ..Default::default() };
    let json = serde_json::to_string(&seg).unwrap();
    assert!(json.contains("\"lateralRelease\":true"), "{json}");
    let back: Segment = serde_json::from_str(&json).unwrap();
    assert!(back.lateral_release);
    // absent (or false) is the default, so English segments stay byte-identical
    let plain: Segment = serde_json::from_str("{\"ipa\":\"t\"}").unwrap();
    assert!(!plain.lateral_release);
    let off = serde_json::to_string(&Segment::new("t")).unwrap();
    assert!(!off.contains("lateralRelease"), "{off}");
}

#[test]
fn sung_words_keep_their_allophones() {
    let g = g2p();
    // the singing front end applies the word's allophones before it splits syllables: [z], [ŋ]
    // and the fricatives are not speech-only
    let joined = |w: &str| {
        lyrics_es(w, &g).iter().map(|s| {
            s.onset.iter().chain(std::iter::once(&s.nucleus)).chain(s.coda.iter()).map(|x| x.ipa.as_str()).collect::<String>()
        }).collect::<Vec<_>>().join("|")
    };
    assert_eq!(joined("mismo"), "miz|mo");
    assert_eq!(joined("banco"), "baŋ|ko");
    // the rioplatense coda /s/ weakens before a consonant in singing, but stays /s/ at word end
    let mut rio = SpanishG2P::new();
    rio.set_dialect(RIOPLATENSE);
    let internal_s = lyrics_es("mismo", &rio);
    assert_eq!(internal_s[0].coda.iter().map(|c| c.ipa.as_str()).collect::<Vec<_>>(), vec!["h"]);
    let final_s = lyrics_es("país", &rio);
    assert_eq!(final_s[1].coda.iter().map(|c| c.ipa.as_str()).collect::<Vec<_>>(), vec!["s"]);
}

#[test]
fn latest_listening_report_words_keep_their_phones() {
    let g = g2p();
    assert_eq!(say(&g, "Córdoba"), "kˈoɾðoβa");
    assert_eq!(say(&g, "higuera"), "iɣˈeɾa");
    assert_eq!(say(&g, "definía"), "definˈia");
}
