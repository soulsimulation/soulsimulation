//! Whether a Soul may do an act now, answered by a rule of the world's own (#11558). It is asked last, once everything the
//! core asks of the act has said yes (of a thing handed over: once the offer is this Soul's to answer), so it can only add
//! a no ([`crate::acts::Acts::ruled_out`]): 0, nothing against it, or 1 and its own words, which go to the Soul that asked
//! ([`NO`]). Never of a leave, or of letting a thing go: no rule holds somebody in a place. Whatever goes wrong with an
//! answer, the act goes on, and the host is told ([`Own::failed`]).

use replica::effects::Refusal;
use replica::hatch::Loaded;
use replica::rules::json::Value as Json;

use super::pace::{self, Soul};
use super::{Own, R, guarded, one_line};

/// The refusal of an act a world's own rule is against.
pub const NO: &str = "rule-said-no";
/// The most steps a rule may take for one act: many Souls may act in one tick, and a refusal may ask of several.
pub const STEPS_MOST: u64 = 20_000;
/// The most bytes of a text a rule is told: room for five rows is room for every act.
const TEXT_MOST: usize = 120;

/// What a rule is told of an act.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Asked {
    /// How many things it puts into the Soul's hands.
    pub comes: i64,
    pub soul: Soul,
    /// What it is called in the thing's entry, `take`; `accept` for a thing somebody hands over.
    pub act: String,
    /// The kind of the thing it is done at, or that is handed over, `eden:apple`, and that thing's id.
    pub kind: String,
    pub thing: String,
    /// The id of what the body stands or sits on.
    pub on: String,
}

impl Asked {
    /// Its rows, in the order a rule reads them: the numbers, then each text, a word for each byte.
    fn rows(&self) -> Vec<Vec<i64>> {
        let texts = [&self.act, &self.kind, &self.thing, &self.on];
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
    pub(crate) fn against(&self, asked: &Asked) -> Option<Refusal> {
        let words = self.said(|module| answer(module, asked).map(|(words, _)| words))?;
        Some(Refusal {
            name: NO,
            detail: quoted(self.name(), &words),
        })
    }
}

/// `words` as the Soul hears them, plainly those of the rule `name`: on one line, in quotes they can't end, and no step of
/// the core's among them.
pub(super) fn quoted(name: &str, words: &str) -> String {
    let words = one_line(words.trim())
        .replace('"', "'")
        .replace("next:", "next");
    format!(
        "this world's own rule {name} says no: \"{words}\"; next: choose another act, or ask again later"
    )
}

/// The acts a rule is tried with before it is taken: each of four by each of [`pace::souls`].
pub(super) fn tried() -> impl Iterator<Item = Asked> {
    let acts = [
        ("take", "own:thing", 1),
        ("sit", "own:place", 0),
        ("accept", "own:thing", 1),
        ("wave", "own:body", 0),
    ];
    (acts.into_iter().cycle())
        .zip(pace::souls())
        .map(|((act, kind, comes), soul)| Asked {
            comes,
            soul,
            act: act.to_owned(),
            kind: kind.to_owned(),
            thing: format!("{}-7", "0".repeat(32)),
            on: format!("{}-2", "0".repeat(32)),
        })
}

/// An act of a rule's own test, `{"act": "take", "kind": "eden:apple", "comes": 1, "hands": 1, "says": "One each, please."}`,
/// and the words it expects, `null` for nothing against it. Of the Soul it says what a walk's does ([`Soul::told`]); what it
/// leaves out is 0 or no text.
pub(super) fn case(of: &Json) -> R<(Asked, Option<String>)> {
    let text = |k: &str, v: &Json| {
        (v.str().map(str::to_owned)).ok_or_else(|| format!("\"{k}\" is a text"))
    };
    let mut asked = Asked {
        soul: pace::noon(),
        ..Asked::default()
    };
    let mut says = None;
    for (k, v) in of.obj().ok_or("an act is an object")? {
        match k.as_str() {
            "act" => asked.act = text(k, v)?,
            "kind" => asked.kind = text(k, v)?,
            "thing" => asked.thing = text(k, v)?,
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
    let says = says.ok_or("an act says what it \"says\", the rule's words or null")?;
    Ok((asked, says))
}
