//! Whether a Soul may do an act now, answered by a rule of the world's own (#11558). It is asked last, once everything the
//! core asks of the act has said yes (of a thing handed over: once the offer is this Soul's to answer), so it can only add
//! a no ([`crate::acts::Acts::ruled_out`]): 0, nothing against it, or 1 and its own words, which go to the Soul that asked
//! ([`NO`]). Never of a leave, of getting up, or of putting down, putting into a thing's own place or letting go of what a
//! Soul holds, nor of what one in a vehicle does with it: no rule holds somebody in a place or out on the water, or a thing
//! in their hands. An act that uses a thing up (a letter posted, a log on the fire, a book put back on the shelf) is asked.
//! Whatever goes wrong with an answer, the act goes on, and the host is told ([`Own::failed`]).

use replica::effects::{Refusal, Told};
use replica::hatch::Loaded;
use replica::intents::{Said, cut_at_word};
use replica::rules::json::Value as Json;

use super::pace::{self, Soul};
use super::{Own, R, guarded, one_line};

/// The refusal of an act a world's own rule is against.
pub const NO: &str = "rule-said-no";
/// The most steps a rule may take for one act: many Souls may act in one tick, and a refusal may ask of several.
pub const STEPS_MOST: u64 = 20_000;
/// The most bytes of a text a rule is told: room for seven rows is room for every act.
const TEXT_MOST: usize = 120;
/// The most bytes of its own words a refusal carries: with the longest name a rule may have, the whole answer is within
/// [`replica::intents::DETAIL_MOST`], so nothing of it is ever cut, least of all the quote that ends them.
pub const WORDS_MOST: usize = 120;

/// What a rule is told of an act.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Asked {
    /// How many things it puts into the Soul's hands.
    pub comes: i64,
    pub soul: Soul,
    /// What it is called in the thing's entry, `take`; `accept` for a thing somebody hands over.
    pub act: String,
    /// The kind of the thing it takes, uses or turns to, `eden:apple`, and that thing's id: with no such thing the one whose
    /// act it is, and of a thing handed over that thing.
    pub kind: String,
    pub thing: String,
    /// The kind and the id of the thing whose act it is: the apple itself for its `take`, the basket it is taken out of, or
    /// the Soul's own body, which picks it up.
    pub of_kind: String,
    pub of_thing: String,
    /// The id of what the body stands or sits on.
    pub on: String,
}

impl Asked {
    /// Its rows, in the order a rule reads them: the numbers, then each text, a word for each byte.
    fn rows(&self) -> Vec<Vec<i64>> {
        let texts = [
            &self.act,
            &self.kind,
            &self.thing,
            &self.of_kind,
            &self.of_thing,
            &self.on,
        ];
        let texts = texts.map(|t| t.bytes().take(TEXT_MOST).map(i64::from).collect());
        std::iter::once(self.soul.words(self.comes))
            .chain(texts)
            .collect()
    }
}

/// One act asked of `module`: the words it is refused with, or none, and the steps it took.
pub(super) fn answer(module: &Loaded, asked: &Asked) -> R<(Option<String>, u64)> {
    let (ran, out) = guarded(|| module.run_writing(&asked.rows(), STEPS_MOST, 1))?;
    if ran.answer == 0 {
        return Ok((None, ran.steps));
    }
    let bytes: Option<Vec<u8>> = (out.first())
        .and_then(|words| words.iter().map(|w| u8::try_from(*w).ok()).collect())
        .filter(|_| ran.answer == 1);
    let words = bytes.and_then(|b| String::from_utf8(b).ok());
    match words.filter(|w| !w.trim().is_empty()) {
        Some(words) => Ok((Some(words), ran.steps)),
        None => Err(
            "addon-answer-malformed: an act is 0, or 1 and the words it is refused with, a word for each byte of text"
                .to_owned(),
        ),
    }
}

impl Own {
    /// The refusal of the act `asked`, when the rule is against it.
    pub(crate) fn against(&self, asked: &Asked) -> Option<Told> {
        let words = self.said(|module| answer(module, asked).map(|(words, _)| words))?;
        let said = refused(self.name(), &words);
        Some(Told {
            refusal: Refusal {
                name: NO,
                detail: said.words(),
            },
            place: None,
            next: None,
            said: Some(Box::new(said)),
        })
    }

    /// What the core says where the rule stands in the way of an act it would name: none of the rule's own words, for they
    /// would stand amid the core's.
    pub(crate) fn in_the_way(&self) -> String {
        format!("this world's own rule {} is against it", self.name())
    }
}

/// The refusal of an act the rule `name` is against for `words`: the core's words and the rule's, told apart.
pub(super) fn refused(name: &str, words: &str) -> Said {
    Said {
        what: format!("this world's own rule {name} says no"),
        own: Some(plainly(words)),
        quoted: true,
        step: Some("choose another act, or ask again later".to_owned()),
        ..Said::default()
    }
}

/// `words` as the Soul hears them, a stranger's in quotes amid the core's: on one line and in plain sight, nothing in them
/// that ends the quotes or reads as a next step of the core's, [`WORDS_MOST`] bytes at most, cut at a word.
pub(super) fn plainly(words: &str) -> String {
    let words: Vec<&str> = words.split_whitespace().collect();
    let mut out = String::new();
    for c in one_line(&words.join(" ")).chars() {
        let said = out.trim_end();
        let last = said.len().checked_sub(4).and_then(|at| said.get(at..));
        match c {
            '"' | '\u{201c}'..='\u{201f}' | '\u{2033}' | '\u{2036}' | '\u{ff02}' => out.push('\''),
            ';' | '\u{37e}' | '\u{ff1b}' => out.push(','),
            ':' | '\u{ff1a}' if last.is_some_and(|w| w.eq_ignore_ascii_case("next")) => {}
            c => out.push(c),
        }
    }
    match out.len() > WORDS_MOST {
        true => cut_at_word(&out, WORDS_MOST),
        false => out,
    }
}

/// The acts a rule is tried with before it is taken: each of six by each of [`pace::souls`].
pub(super) fn tried() -> impl Iterator<Item = Asked> {
    let acts = [
        ("take", "own:thing", "own:thing", 1),
        ("sit", "own:place", "own:place", 0),
        ("accept", "own:thing", "own:thing", 1),
        ("wave", "own:body", "own:body", 0),
        ("pick_up", "own:thing", "own:body", 1),
        ("take_out", "own:thing", "own:box", 1),
    ];
    let id = |n: u8| format!("{}-{n}", "0".repeat(32));
    (acts.into_iter().cycle())
        .zip(pace::souls())
        .map(move |((act, kind, of_kind, comes), soul)| Asked {
            comes,
            soul,
            act: act.to_owned(),
            kind: kind.to_owned(),
            thing: id(7),
            of_kind: of_kind.to_owned(),
            of_thing: id(if of_kind == kind { 7 } else { 8 }),
            on: id(2),
        })
}

/// An act of a rule's own test, `{"act": "take", "kind": "eden:apple", "comes": 1, "hands": 1, "says": "One each, please."}`,
/// and the words it expects, `null` for nothing against it. Of the Soul it says what a walk's does ([`Soul::told`]). The thing
/// whose act it is, `of_kind` and `of_thing`, is the one of `kind` and `thing` when it is left out; anything else is 0 or no
/// text. Words a Soul would hear otherwise ([`plainly`]) are none to expect.
pub(super) fn case(of: &Json) -> R<(Asked, Option<String>)> {
    let text = |k: &str, v: &Json| {
        (v.str().map(str::to_owned)).ok_or_else(|| format!("\"{k}\" is a text"))
    };
    let mut asked = Asked {
        soul: pace::noon(),
        ..Asked::default()
    };
    let (mut of_kind, mut of_thing) = (None, None);
    let mut says = None;
    for (k, v) in of.obj().ok_or("an act is an object")? {
        match k.as_str() {
            "act" => asked.act = text(k, v)?,
            "kind" => asked.kind = text(k, v)?,
            "thing" => asked.thing = text(k, v)?,
            "of_kind" => of_kind = Some(text(k, v)?),
            "of_thing" => of_thing = Some(text(k, v)?),
            "on" => asked.on = text(k, v)?,
            "comes" => asked.comes = pace::whole(k, v)?,
            "says" => {
                says = Some(match v {
                    Json::Null => None,
                    v => Some(text(k, v)?),
                })
            }
            k if asked.soul.told(k, v)? => {}
            k => return Err(format!("an act has no \"{k}\"")),
        }
    }
    asked.of_kind = of_kind.unwrap_or_else(|| asked.kind.clone());
    asked.of_thing = of_thing.unwrap_or_else(|| asked.thing.clone());
    let says = says.ok_or("an act says what it \"says\", the rule's words or null")?;
    if let Some(words) = &says
        && plainly(words) != *words
    {
        return Err(format!(
            "a Soul would hear \"{}\": words are {WORDS_MOST} bytes at most, on one line, with no quotation mark, no \
             semicolon and no \"next:\" in them",
            plainly(words)
        ));
    }
    Ok((asked, says))
}
