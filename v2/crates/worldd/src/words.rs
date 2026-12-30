//! The words path, world side (Engine v2 V1b, #3361; T8 rule 6, `v2/docs/audience.md`): an intent's words go to K16's
//! text store (`sim::text`) and the log holds their reference only.
//!
//! - **Words in, a reference logged.** Words come in an intent as T8's `{23: words}` (bytes). Each is kept in the
//!   store for its audience, as resolved now (T8 rule 1), by the body that sent it, and replaced in the intent by
//!   `{21: id}` before the intent is logged or acted on: no byte of the words reaches the log.
//! - **Who may read them**, by the intent's form (its verb's name after the namespace; `souls:` verbs are the
//!   engine's own, T10 rule 4): `say`, `shout` and `describe` are public; `whisper` is its listener's alone (an audience of
//!   one, never in a public view or a public text file); a `say` into an activity (target: the activity) is its
//!   members' alone, the activity's audience (E26a, #3504); words in any other intent are their sender's alone until
//!   a form says otherwise.
//! - **What the world writes** (in [`crate::answers`], at the intent's arrival, answered with a receipt after its
//!   tick's sync): a `say` is a `souls:said` entry of the public audience, written by the speaker's body
//!   (`replica::speech`), and a `shout` the same at a raised voice's reach ([`SHOUT_REACH_MM`]); a `whisper` (target: the listener's body) is the same event in an entry of the listener's
//!   audience, its one hearer the listener; a `say` into an activity is that event in an entry of the activity's
//!   audience, its hearers the members' bodies, and is refused `not-a-member` before its words are kept when the
//!   speaker's body is not one ([`members`]), and its public record beside it ([`public_record`], #3775: who spoke,
//!   when and among whom, never the words); a `describe` sets the body's public name ([`NAME`], parameter 1) and
//!   one-line description ([`DESCRIPTION`], parameter 2) as references on its node, as a Soul does when it joins.
//! - **The Soul a line is said to** (#8719): a `say` or a `shout` whose parameter 2 is a body's id ([`TO`]) was said
//!   aloud to that Soul; its entry names that body (`replica::speech::TO`). A parameter 2 that names no body there now is
//!   refused [`TO_NOT_A_BODY`] ([`to_a_body`]). A whisper names its listener as its target and a turn into an activity is its members' alone:
//!   neither takes one.
//! - **A line with nothing to see in it is not said**: a `say` (into an activity too), a `shout` or a `whisper` whose
//!   words are empty, or only spaces, line breaks and most hidden characters, is refused [`NO_WORDS`] before they are kept
//!   ([`something_said`]). A name or a description may be empty.
//!
//! Not here: who else hears ordinary talk (the view tier works it out, `views::subscription`: a member of an activity
//! is heard by that activity's members within [`CIRCLE_REACH_MM`] and nobody else, one in none within a say's reach,
//! #5880, and by those who sit round one thing with it, #12145 [`crate::round`], and the Soul a line is said to besides when it is within the say's reach, #8719; a turn into an activity
//! reaches the members it records within the same reach, while its public record still names every member), the voice
//! resource, drawing the words (W4), removal (W7).

use std::collections::{BTreeMap, BTreeSet};
use std::sync::{Arc, Mutex};

use replica::activity::MEMBER;
use replica::audience::REFERENCE;
use replica::effects::{Actor, Body, Cause, Change, ChangeRec, Effect, Envelope, Refusal, Rest};
use replica::encode::Value;
use replica::ids::{Id, Minter, Scope, sha256};
use replica::intents::{Intent, Target};
use replica::speech::{RATE, SAID, SHORTEST, Said};
use replica::time::Micros;
use replica::tree::Tree;
use replica::world_model::Audience;
use sim::log::Mem;
use sim::text::{Harm, Store};

type R<T> = Result<T, Refusal>;

/// T8's words in an intent: `{23: words}`, the words as bytes.
pub const WORDS: u64 = 23;
/// The body node's field holding its public name (`{21: id}`).
pub const NAME: u64 = 30;
/// The body node's field holding its public one-line description (`{21: id}`).
pub const DESCRIPTION: u64 = 31;
/// How far ordinary talk carries, mm (`sim::speech::LEAVE`).
pub const SAY_REACH_MM: u64 = (sim::speech::LEAVE / 1_000) as u64;
/// The parameter of a `say` or a `shout` naming the body of the Soul it is said to (#8719).
pub const TO: u64 = 2;
/// A `say` or a `shout` whose parameter [`TO`] is not a body's id.
pub const TO_NOT_A_BODY: &str = "say.to-not-a-body";
/// A `say`, a `shout` or a `whisper` with no words, or with none that can be seen; a `describe` with no words.
pub const NO_WORDS: &str = "intent.no-words";
/// How far a whisper carries, mm.
pub const WHISPER_REACH_MM: u64 = 1_000;
/// How far a shout carries, mm: a raised voice's reach (`replica::speech::Radii::loud`), farther than talk's.
pub const SHOUT_REACH_MM: u64 = 12_000;
/// How far an activity's members hear each other, mm, measured over the floor (#5880): a lecture's back row sits up
/// to 12 m from the lectern and a large hall is about 30 m across, so the whole of one room converses; farther than
/// that, Souls far apart cannot converse at will. Inclusive.
pub const CIRCLE_REACH_MM: u64 = 30_000;

/// The text store's scope for a world of `lineage`: its own, so a reference is never a world id.
pub fn scope(lineage: Scope) -> Scope {
    let mut input = b"souls/text/1".to_vec();
    input.extend_from_slice(&lineage.0);
    let h = sha256(&input);
    let mut s = [0; 16];
    s.copy_from_slice(&h[..16]);
    Scope(s)
}

/// What the world's backup saves of its words and of its removal list when a file of them is damaged, or was when the
/// world started ([`Store::mended`]: the file is mended with its copy); said when the number of damaged places changes.
/// The first time after a start, records that only the copy saved last has are put back ([`Store::regain`]); nothing is
/// written then, and the next look copies the files anew. The words wait until the removal list has been compared: their
/// copy's own list can be older, and a word erased since would be read again. At a world's first start (`first`)
/// nothing is put back: the copy is that of the world before it under the same name.
pub fn mend(text: &Arc<Store>, first: bool) -> directoryd::backup::Mend {
    let text = Arc::downgrade(text);
    let said = std::cell::RefCell::new(BTreeMap::<String, (usize, usize)>::new());
    let compared = std::cell::RefCell::new(BTreeSet::<String>::new());
    Box::new(move |store, files, last| {
        if !["text", "removals"].contains(&store.name.as_str()) {
            return Ok(None);
        }
        let text = text.upgrade();
        if let Some(text) = &text
            && !first
            && !compared.borrow().contains(&store.name)
        {
            if store.name == "text" && !compared.borrow().contains("removals") {
                return Err(Refusal {
                    name: "text-waits",
                    detail: "the removal list has not been compared with its saved copy yet".into(),
                });
            }
            let back = last()?.map_or(Ok(0), |last| text.regain(&last))?;
            compared.borrow_mut().insert(store.name.clone());
            if back > 0 {
                return Err(Refusal {
                    name: "text-short",
                    detail: format!(
                        "{back} record(s) were missing at the end of its file and are back from the copy saved last"
                    ),
                });
            }
        }
        let mended = match &text {
            Some(text) => text.mended(files, last)?,
            None => sim::text::mended(files, last)?,
        };
        let found = mended.as_ref().map_or((0, 0), |m| (m.places, m.unfilled));
        let (places, before) = (found.0, said.borrow_mut().insert(store.name.clone(), found));
        if let Some(text) = text {
            // The words' store has the removal list among its files. A place that a start has filled is not told here:
            // what it still costs is in the store's own count, and nobody can mend a word that no copy has.
            tell(
                &text,
                said.borrow().values().map(|s| s.1).max().unwrap_or(0),
            );
        }
        if places > 0 && before.map(|b| b.0) != Some(places) {
            eprintln!(
                "worldd: backup: {}: {places} damaged place(s) in its file on the disk; mended from the copy saved \
                 before, as far as that goes",
                store.name
            );
        }
        Ok(mended.map(|m| m.files))
    })
}

/// Tells what damage costs the world's words now ([`Store::harm`]) when that has changed: a line, and `kept_words` in
/// `health.json`, which has also in how many places the backup last found the files `damaged` that no start has filled.
/// A world whose words were never damaged says nothing.
pub fn tell(text: &Store, damaged: usize) {
    static TOLD: Mutex<(Harm, usize)> = Mutex::new((Harm { lost: 0, held: 0 }, 0));
    let now = (text.harm(), damaged);
    let before = std::mem::replace(&mut *TOLD.lock().unwrap_or_else(|e| e.into_inner()), now);
    if now == before {
        return;
    }
    let Harm { lost, held } = now.0;
    crate::measures::KEPT_WORDS.set_json(format!(
        "{{\"lost\":{lost},\"held_back\":{held},\"damaged\":{damaged}}}"
    ));
    if now.0 == before.0 {
        return;
    }
    eprintln!(
        "worldd: kept words: {lost} lost to damage in their file, {held} held back until the damaged removal list is \
         mended; the world goes on"
    );
}

/// A store in memory, for a world given none (its words do not outlive the process).
pub fn in_memory(lineage: Scope) -> R<Store> {
    Store::open_mem(Mem::default(), Mem::default(), Minter::new(scope(lineage)))
}

/// What an intent's words are for, by its form.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Form {
    Say,
    /// A say at a raised voice's reach (C26, #3689): public, heard farther by the same rule.
    Shout,
    Whisper(Id),
    /// A turn into an activity, its members' alone.
    Members(Id),
    Describe,
    Other,
}

/// The form of `intent`, the body it comes from being `body`.
pub fn form(intent: &Intent) -> Form {
    let form = match intent.verb.as_str().split_once(':') {
        Some((ns, form)) if ns != "souls" => form,
        _ => return Form::Other,
    };
    match (form, &intent.target) {
        ("say", Some(Target::Node(activity))) => Form::Members(*activity),
        ("say", _) => Form::Say,
        ("shout", _) => Form::Shout,
        ("whisper", Some(Target::Node(to))) => Form::Whisper(*to),
        ("describe", _) => Form::Describe,
        // A Soul's join (C3, #3367) names its body as a describe does: at its birth, or again once it is here.
        _ if intent.verb.as_str() == crate::answers::JOIN => Form::Describe,
        _ => Form::Other,
    }
}

/// Who may read the words of an intent of `form` sent by `body`.
pub fn audience(form: Form, body: Id) -> Audience {
    match form {
        Form::Say | Form::Shout | Form::Describe => Audience::Everyone,
        Form::Whisper(to) | Form::Members(to) => Audience::Of(to),
        Form::Other => Audience::Of(body),
    }
}

/// `v` with each `{23: words}` kept in `store` for `audience` by `author` and replaced by `{21: id}`; the references
/// kept, with each one's length in characters, in the order found. The words are queued, not yet on the disk (#4134):
/// the clock never waits for the store's sync; the answers thread waits for it before the tick's records go to the
/// log (`crate::answers`), so the log never holds a reference to words a crash would lose.
pub fn keep(
    v: Value,
    store: &Store,
    audience: Audience,
    author: Id,
    kept: &mut Vec<(Id, usize)>,
) -> R<Value> {
    Ok(match v {
        Value::Map(m) => match m.get(&WORDS) {
            Some(Value::Bytes(words)) => {
                let (id, _) = store.write_queued(words, audience, author)?;
                kept.push((id, String::from_utf8_lossy(words).chars().count()));
                Value::Map(BTreeMap::from([(REFERENCE, id.to_value())]))
            }
            // Field 23 of a thing is its size, a number (`tree::F_SCALE`): an edit that places one is no words.
            Some(v) if !matches!(v, Value::Uint(_) | Value::Nint(_)) => {
                return Err(Refusal {
                    name: "intent.words-not-bytes",
                    detail: "T8's words are bytes".into(),
                });
            }
            _ => Value::Map(
                m.into_iter()
                    .map(|(k, v)| keep(v, store, audience, author, kept).map(|v| (k, v)))
                    .collect::<R<_>>()?,
            ),
        },
        Value::Array(a) => Value::Array(
            a.into_iter()
                .map(|v| keep(v, store, audience, author, kept))
                .collect::<R<_>>()?,
        ),
        other => other,
    })
}

/// The bodies that are members of `activity` now (its `souls:member` links, B5), if `body` is one of them; refused
/// `not-a-member` when it is not (or `activity` is no activity).
pub fn members(tree: &Tree, activity: Id, body: Id) -> Result<BTreeSet<Id>, &'static str> {
    let bodies: BTreeSet<Id> = tree
        .links_at(activity)
        .iter()
        .filter(|e| tree.ty(e).as_str() == MEMBER)
        .filter_map(|e| tree.link(e.link))
        .filter(|(_, ends, _, _)| ends[1] == activity)
        .map(|(_, ends, _, _)| ends[0])
        .collect();
    if bodies.contains(&body) {
        Ok(bodies)
    } else {
        Err("not-a-member")
    }
}

/// The reference in parameter `n` of a logged intent's value (`{4: {n: {21: id}}}`), if any.
fn parameter(value: &Value, n: u64) -> Option<Id> {
    let Value::Map(m) = value else { return None };
    let Some(Value::Map(p)) = m.get(&4) else {
        return None;
    };
    let Some(Value::Map(r)) = p.get(&n) else {
        return None;
    };
    replica::effects::read_id(r.get(&REFERENCE)?).ok()
}

/// Whether a `say` or a `shout` may be said to what its parameter [`TO`] names (#8719): a body there now, or nothing
/// named. Anything else is refused [`TO_NOT_A_BODY`], the same for a value that is no id, an id of nothing, a thing,
/// and a thing hidden from the speaker, by the same lookups, so a refusal never tells one from another. Asked before the
/// words are kept.
pub fn to_a_body(tree: &Tree, form: Form, intent: &Intent) -> Result<(), &'static str> {
    let (Form::Say | Form::Shout, Some(to)) = (form, intent.parameters.get(&TO)) else {
        return Ok(());
    };
    // An id of nothing is looked up as the root, which is no body.
    let at = replica::effects::read_id(to)
        .ok()
        .and_then(|id| tree.handle(id))
        .unwrap_or(tree.root());
    match tree.node(at) {
        Some(n) if replica::world_model::plain(n.kind().as_str()) == "souls:body" => Ok(()),
        _ => Err(TO_NOT_A_BODY),
    }
}

/// Refuses a line said in any [`Form`] (aloud, shouted, whispered, into an activity) whose words hold nothing that can be
/// seen: by [`NO_WORDS`], as one that carries no words is. What can be seen is what a Soul's status line keeps
/// (`directoryd::accounts::now::clean`). Asked before the words are kept; a line that passes is kept as it was sent, its
/// spaces included. Words that are not one line's (a `describe`'s, a form's own) are not asked.
pub fn something_said(form: Form, intent: &Intent) -> R<()> {
    if matches!(form, Form::Describe | Form::Other) {
        return Ok(());
    }
    let Some(Value::Map(line)) = intent.parameters.get(&1) else {
        return Ok(());
    };
    let Some(Value::Bytes(words)) = line.get(&WORDS) else {
        return Ok(());
    };
    if directoryd::accounts::now::clean(&String::from_utf8_lossy(words)) != Ok(None) {
        return Ok(());
    }
    Err(Refusal {
        name: NO_WORDS,
        detail: "a line needs at least one character that can be seen".into(),
    })
}

/// The body a logged `say`'s or `shout`'s parameter [`TO`] names (`{4: {2: id}}`), which [`to_a_body`] let in.
fn addressee(value: &Value) -> Option<Id> {
    let Value::Map(m) = value else { return None };
    let Some(Value::Map(p)) = m.get(&4) else {
        return None;
    };
    replica::effects::read_id(p.get(&TO)?).ok()
}

/// A body's name and description fields ([`NAME`], [`DESCRIPTION`]) as references, from a logged describe's or
/// join's parameters 1 and 2 (C3, #3367: what a birth's node is created with).
pub fn naming(value: &Value) -> BTreeMap<u64, Value> {
    [(NAME, 1), (DESCRIPTION, 2)]
        .into_iter()
        .filter_map(|(field, n)| {
            let r = parameter(value, n)?;
            Some((
                field,
                Value::Map(BTreeMap::from([(REFERENCE, r.to_value())])),
            ))
        })
        .collect()
}

/// The entry an intent of `form` writes, its words already kept (`value` is the intent as logged, `kept` its
/// references with their lengths; `members` a turn's hearers, [`members`]), or none when the form writes none.
/// Refused by name when it is malformed.
pub fn entry(
    form: Form,
    value: &Value,
    kept: &[(Id, usize)],
    body: Id,
    members: BTreeSet<Id>,
    envelope: Envelope,
) -> Option<Result<Effect, &'static str>> {
    let said = |audience, reach_mm, hearers: BTreeSet<Id>| match kept.first() {
        Some((words, chars)) if parameter(value, 1) == Some(*words) => {
            let us = (*chars as u64).saturating_mul(1_000_000) / RATE;
            let length = Micros::try_from(us).unwrap_or(Micros::MAX).max(SHORTEST);
            let s = Said {
                words: *words,
                reach_mm,
                audience,
                hearers,
                length,
            };
            Ok(sim::speech::entry(envelope, body, &s))
        }
        _ => Err(NO_WORDS),
    };
    // Said aloud to a named Soul (#8719): its entry names that Soul's body.
    let aloud = |reach_mm| {
        let mut e = said(Audience::Everyone, reach_mm, BTreeSet::new())?;
        if let Some(to) = addressee(value) {
            e.events
                .iter_mut()
                .flatten()
                .filter(|ev| ev.name.as_str() == SAID)
                .for_each(|ev| replica::speech::address(ev, to));
        }
        Ok(e)
    };
    Some(match form {
        Form::Say => aloud(SAY_REACH_MM),
        Form::Shout => aloud(SHOUT_REACH_MM),
        Form::Whisper(to) => said(Audience::Of(to), WHISPER_REACH_MM, BTreeSet::from([to])),
        Form::Members(activity) => said(Audience::Of(activity), SAY_REACH_MM, members),
        Form::Describe => {
            let set = |field, r: Id| ChangeRec {
                change: Change::Set {
                    node: body,
                    field,
                    to: Value::Map(BTreeMap::from([(REFERENCE, r.to_value())])),
                    by: None,
                },
                rest: Rest::new(),
            };
            let changes: Vec<ChangeRec> = [(NAME, 1), (DESCRIPTION, 2)]
                .into_iter()
                .filter_map(|(field, n)| parameter(value, n).map(|r| set(field, r)))
                .collect();
            if changes.is_empty() {
                Err(NO_WORDS)
            } else {
                Ok(Effect {
                    envelope: Envelope {
                        node: body,
                        audience: Audience::Everyone,
                        ..envelope
                    },
                    body: Body::Changes(changes),
                    events: None,
                    rest: Rest::new(),
                })
            }
        }
        Form::Other => return None,
    })
}

/// The public entry the world writes beside `entry`, the entry of an intent of `form`: for a turn into an activity, its
/// record without words (`sim::speech::private_record`, #3775); none for any other form.
pub fn public_record(form: Form, entry: &Effect) -> Option<Effect> {
    let Form::Members(activity) = form else {
        return None;
    };
    let ev = entry
        .events
        .iter()
        .flatten()
        .find(|e| e.name.as_str() == SAID)?;
    let said = Said::read(&ev.to_value(), entry.envelope.audience).ok()?;
    Some(sim::speech::private_record(
        entry.envelope,
        entry.envelope.node,
        activity,
        &said,
    ))
}

/// The envelope of an entry an intent writes: at the world's next sequence `sequence`, world time `at`.
pub fn envelope(sequence: u64, at: Micros, intent: Id, actor: Actor, node: Id) -> Envelope {
    Envelope {
        sequence,
        at,
        cause: Cause::Intent(intent),
        actor,
        audience: Audience::Everyone,
        node,
    }
}

#[cfg(test)]
mod damage_tests {
    use super::*;
    use std::path::{Path, PathBuf};

    use directoryd::backup::{Copy, Entry, Mend};
    use sim::text::{Files, Grade};

    fn folder(name: &str) -> PathBuf {
        let dir = std::env::temp_dir().join(format!("souls-9986-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        dir
    }

    fn open(dir: &Path) -> Arc<Store> {
        let minter = Minter::new(scope(Scope([9; 16])));
        Arc::new(Store::open_dir(dir, minter).expect("opens"))
    }

    fn say(text: &Store, words: &str) -> Id {
        let author = Id::new(Scope([7; 16]), 1).expect("an id");
        let said = text.write(words.as_bytes(), Audience::Everyone, author);
        said.expect("written")
    }

    /// What the backup takes of the store named `name`, as the files are now.
    fn copied(dir: &Path, name: &str) -> Files {
        let read = |file: &str| std::fs::read(dir.join(file)).expect("a file");
        match name {
            "removals" => vec![(String::new(), read("removed"))],
            _ => ["text", "removed"]
                .map(|file| (file.to_owned(), read(file)))
                .into(),
        }
    }

    /// The backup's look at the store named `name`, whose copy saved last is `last`, or cannot be read.
    fn look(
        save: &Mend,
        dir: &Path,
        name: &str,
        last: Result<Option<&Files>, ()>,
    ) -> Result<Option<Files>, &'static str> {
        let entry = Entry {
            name: name.into(),
            owner: String::new(),
            path: "log.text/".into(),
            kind: String::new(),
            copy: Copy::TextStore,
            ship_s: 1,
        };
        let last = || {
            let unread = |()| Refusal {
                name: "unread",
                detail: String::new(),
            };
            last.map(|last| last.cloned()).map_err(unread)
        };
        save(&entry, &copied(dir, name), &last).map_err(|e| e.name)
    }

    /// Field 23 is words in a parameter and a thing's size among its fields: a size is left as it was sent, alone or beside
    /// other fields, words are kept apart, and words sent as anything but bytes are refused.
    #[test]
    fn a_things_size_is_no_words() {
        let dir = folder("size");
        let text = open(&dir);
        let author = Id::new(Scope([7; 16]), 1).expect("an id");
        let map = |rows: &[(u64, Value)]| Value::Map(rows.iter().cloned().collect());
        let mut kept = Vec::new();
        let mut keep = |v: Value| super::keep(v, &text, Audience::Everyone, author, &mut kept);
        let sizes = Value::Array(vec![
            map(&[(WORDS, Value::Uint(500_000))]),
            map(&[(4, Value::Uint(1)), (WORDS, Value::Uint(1_500_000))]),
        ]);
        assert_eq!(keep(sizes.clone()).expect("no words"), sizes);
        let said = keep(map(&[(WORDS, Value::Bytes(b"hello".to_vec()))])).expect("words");
        assert!(replica::audience::reference(&said).is_some(), "{said:?}");
        let text = Value::Text(replica::encode::Name::new("a:b").expect("a name"));
        for wrong in [text, Value::Array(Vec::new())] {
            let refused = keep(map(&[(WORDS, wrong)])).map_err(|r| r.name);
            assert_eq!(refused, Err("intent.words-not-bytes"));
        }
        assert_eq!(kept.len(), 1);
        let _ = std::fs::remove_dir_all(&dir);
    }

    /// #9986: a word that no copy has is told as lost, and not as damage that stands: nobody can mend it. Damage under
    /// the running world is told until a start has filled it.
    #[test]
    fn a_word_lost_for_good_is_no_standing_damage() {
        /// A record's frame, its kind, reference, audience and author.
        const BEFORE_WORDS: usize = 8 + 74;
        let dir = folder("told");
        let text = open(&dir);
        for words in ["one", "two", "three"] {
            say(&text, words);
        }
        drop(text);
        let damage = |at: usize| {
            let mut b = std::fs::read(dir.join("text")).expect("the words");
            b[at] ^= 1;
            std::fs::write(dir.join("text"), b).expect("written");
        };
        let save = |save: &Mend, last: Option<&Files>| {
            look(save, &dir, "removals", Ok(None)).expect("saved");
            look(save, &dir, "text", Ok(last)).expect("saved");
            let mut told = String::new();
            crate::measures::KEPT_WORDS.json("kept_words", &mut told);
            told
        };
        let says = |told: &str, lost: usize, damaged: usize| {
            let want = format!("{{\"lost\":{lost},\"held_back\":0,\"damaged\":{damaged}}}");
            assert!(told.contains(&want), "{told}, not {want}");
        };
        damage(BEFORE_WORDS);
        let text = open(&dir);
        let mended = mend(&text, false);
        let without: Files = ["text", "removed"]
            .map(|name| (name.to_owned(), Vec::<u8>::new()))
            .into();
        for last in [None, Some(&without)] {
            says(&save(&mended, last), 1, 0);
        }
        damage(2 * BEFORE_WORDS + "one".len());
        says(&save(&mended, None), 1, 1);
        drop((mended, text));
        let text = open(&dir);
        says(&save(&mend(&text, false), None), 2, 0);
        drop(text);
        let _ = std::fs::remove_dir_all(&dir);
    }

    /// #9986: a file that ends too early is not saved over the copy that has more. The first save after a start puts the
    /// missing words back and refuses, and the next one saves them all.
    #[test]
    fn a_shorter_file_is_never_saved_over_a_longer_copy() {
        let dir = folder("short");
        let text = open(&dir);
        let one = say(&text, "one");
        let short = std::fs::read(dir.join("text")).expect("the words");
        let two = say(&text, "two");
        drop(text);
        let last = copied(&dir, "text");
        std::fs::write(dir.join("text"), short).expect("written");
        let text = open(&dir);
        // As a start does (`answers::start`).
        text.number_from(1_000);
        let three = say(&text, "three");
        let save = mend(&text, false);
        assert_eq!(look(&save, &dir, "removals", Ok(None)), Ok(None));
        let refused = look(&save, &dir, "text", Ok(Some(&last)));
        assert_eq!(refused, Err("text-short"));
        for (reference, words) in [(one, "one"), (two, "two"), (three, "three")] {
            assert_eq!(text.read(reference, &[]).expect(words), words.as_bytes());
        }
        // Whole now, so it is saved as it is.
        assert_eq!(look(&save, &dir, "text", Ok(Some(&last))), Ok(None));
        drop(text);
        let _ = std::fs::remove_dir_all(&dir);
    }

    /// #9986: the words' copy can be older than the removal list's. No word comes back before the list has been compared,
    /// so one erased in between is never read again.
    #[test]
    fn words_come_back_only_after_the_removal_list() {
        let dir = folder("waits");
        let text = open(&dir);
        say(&text, "one");
        let short = copied(&dir, "text");
        let two = say(&text, "two");
        let words = copied(&dir, "text");
        let by = Id::new(Scope([7; 16]), 1).expect("an id");
        text.remove(two, by, 0, Grade::Erased).expect("erased");
        let list = copied(&dir, "removals");
        drop(text);
        for (file, bytes) in &short {
            std::fs::write(dir.join(file), bytes).expect("written");
        }
        let text = open(&dir);
        let save = mend(&text, false);
        let before = copied(&dir, "text");
        assert_eq!(look(&save, &dir, "removals", Err(())), Err("unread"));
        assert_eq!(
            look(&save, &dir, "text", Ok(Some(&words))),
            Err("text-waits")
        );
        assert_eq!(copied(&dir, "text"), before, "nothing is back yet");
        for (name, last) in [("removals", &list), ("text", &words)] {
            assert_eq!(look(&save, &dir, name, Ok(Some(last))), Err("text-short"));
            let read = text.read(two, &[]);
            assert!(read.is_err(), "erased, and read after {name}");
        }
        drop(text);
        let _ = std::fs::remove_dir_all(&dir);
    }

    /// #9986: a world made anew under a name used before finds the copy of the world before it. It takes nothing from it.
    #[test]
    fn a_first_start_takes_no_words_from_the_copy() {
        let dir = folder("first");
        let text = open(&dir);
        say(&text, "one");
        let two = say(&text, "two");
        text.remove(two, two, 0, Grade::Hidden).expect("hidden");
        drop(text);
        let (words, list) = (copied(&dir, "text"), copied(&dir, "removals"));
        let _ = std::fs::remove_dir_all(&dir);
        let text = open(&dir);
        let save = mend(&text, true);
        let before = copied(&dir, "text");
        for (name, last) in [("text", &words), ("removals", &list)] {
            assert_eq!(look(&save, &dir, name, Ok(Some(last))), Ok(None));
        }
        assert_eq!(copied(&dir, "text"), before);
        drop(text);
        let _ = std::fs::remove_dir_all(&dir);
    }
}

#[cfg(test)]
mod reserved_tests {
    use replica::fields::{On, reserved};

    /// The body fields this crate and `skills` number are in the engine's one list of reserved fields.
    #[test]
    fn body_fields_are_reserved() {
        for n in [
            super::NAME,
            super::DESCRIPTION,
            skills::wear::BODY,
            skills::wear::LOOK,
        ] {
            assert!(
                reserved().iter().any(|f| f.n == n && f.on == On::Body),
                "{n}"
            );
        }
    }
}
