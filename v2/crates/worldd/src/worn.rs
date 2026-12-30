//! What a Soul wore when it left the world (#11034), so that it comes back in it.
//!
//! A leave takes a Soul's body away, and what it wore was only on that body (`skills::wear`'s `BODY` and `LOOK`
//! fields). So the world keeps it at the leave ([`Wardrobe::keep`]) and dresses the Soul's next body in it
//! ([`Wardrobe::dress`]).
//!
//! 1. **One record a leave, in K16's text store** (`sim::text`), written by the Soul and for that Soul alone to read,
//!    under a reference of a scope of its own ([`scope`]), so no word of the world is ever taken for one. Nothing in
//!    the log, a checkpoint or a view names it. The newest counts; one that says what the newest says is not written,
//!    nor is a first one of a Soul that wore nothing.
//!    A tick's words are on the disk before its records go to the log, so the log never holds a leave without it. A
//!    build from before this one opens the store as ever and leaves these records alone.
//! 2. **What goes first at a birth:** a body the join itself names (`answers::JOIN_BODY`); then a look the owner paired
//!    the Soul with since it left (the directory's look is another than at the leave); then, where the join carries a
//!    look (`JOIN_LOOK`), the look it is paired with, else that one; then what it wore when it left; then what a Soul is
//!    born wearing without any of this ([`first`]).
//! 3. **The join the world records carries it** ([`recorded`]), so the recorded inputs birth the same body where the
//!    record is not.
//! 4. **What a Soul wears never keeps it out of the world**, and the join's receipt says what became of it ([`GONE`]). A
//!    body the world no longer has (its catalogue lost the preset, or its ground is not prepared for that size): the
//!    Soul is born as if it had worn nothing. One too large for where Souls arrive ([`Wardrobe::no_room`]), wherever it
//!    came from: it is born in the usual size with its look, [`usual`].
//! 5. **Whose:** the scope is the world's lineage's, so a fork never reads its parent's records; each is found by the
//!    Soul's own id, never by its owner's. A Soul retired for good has all of its own erased ([`Wardrobe::forget`]).

use std::collections::{BTreeMap, BTreeSet};
use std::sync::Arc;

use replica::effects::Refusal;
use replica::encode::{Value, decode, encode};
use replica::ids::{Id, Scope, sha256};
use replica::kinds::sizes::Build;
use replica::world_model::Audience;
use sim::text::{Grade, Store};
use skills::wear::{BODY, Catalogue, DEFAULT, LOOK, look_build};

use crate::answers::{JOIN_BODY, JOIN_LOOK, Wearing};

/// What a join's receipt names when the Soul could not be born in the body it left in.
pub const GONE: &str = "souls:worn-gone";
/// The form of a record: `{1: FORMAT, 2: a body's hash, 3: its name, 4: a look's params, 5: the hash of the look its
/// Soul was paired with then}`: 2 and 3, or 4, or none of them for one that wore nothing.
const FORMAT: u64 = 1;

/// What a body wears.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Wears {
    /// A preset of the world's catalogue, by its content hash, and the name the catalogue gives it.
    Body { hash: [u8; 32], name: String },
    /// A look on the default body: its params.
    Look(Vec<u8>),
}

impl Wears {
    /// What a body whose node holds `fields` wears, if anything.
    pub fn of(fields: &BTreeMap<u64, Value>, catalogue: Option<&Catalogue>) -> Option<Wears> {
        match (skills::wear::worn(fields), fields.get(&LOOK)) {
            (Some(Value::Bytes(b)), _) => {
                let hash = b.as_slice().try_into().ok()?;
                Some(Wears::preset(hash, catalogue))
            }
            (_, Some(Value::Bytes(look))) => Some(Wears::Look(look.clone())),
            _ => None,
        }
    }

    fn preset(hash: [u8; 32], catalogue: Option<&Catalogue>) -> Wears {
        let name = catalogue.and_then(|c| c.get(&hash)).map(|p| p.name.clone());
        Wears::Body {
            hash,
            name: name.unwrap_or_default(),
        }
    }

    /// The body node's field that says it, and its value.
    pub fn field(&self) -> (u64, Value) {
        match self {
            Wears::Body { hash, .. } => (BODY, Value::Bytes(hash.to_vec())),
            Wears::Look(look) => (LOOK, Value::Bytes(look.clone())),
        }
    }
}

/// The parameters by which the join the world records says that `soul` was born in `dress`: with a [`JOIN_BODY`] of no
/// bytes where the world, or the join, has a body for the Soul that this birth did not take.
pub fn recorded(soul: Id, dress: &Dress, wearing: Option<&Wearing>) -> Vec<(u64, Value)> {
    let mut out = Vec::new();
    match &dress.wears {
        Some(wears @ Wears::Body { .. }) => return vec![(JOIN_BODY, wears.field().1)],
        Some(wears) => out.push((JOIN_LOOK, wears.field().1)),
        None => {}
    }
    let passed = dress.wears.is_some() && wearing.is_some_and(|w| w.born.contains_key(&soul));
    if passed || dress.usual {
        out.push((JOIN_BODY, Value::Bytes(Vec::new())));
    }
    out
}

/// What a Soul's next body is born wearing.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Dress {
    pub wears: Option<Wears>,
    pub build: Build,
    /// The words of a join's receipt when it is not what the Soul wore as it left (rule 4).
    pub gone: Option<String>,
    /// Whether it is what the Soul wears made the usual size ([`usual`]).
    usual: bool,
}

/// What the world knows of a Soul at its birth beside its record.
pub struct Known<'a> {
    /// The parameters of its join; none for one born by another first act.
    pub join: Option<&'a BTreeMap<u64, Value>>,
    /// The look its owner paired it with, as the directory says now.
    pub paired: Option<&'a Vec<u8>>,
    pub wearing: Option<&'a Wearing>,
    /// Whether the world's ground is prepared for a body of this build.
    pub fits: &'a dyn Fn(Build) -> bool,
}

impl Known<'_> {
    fn catalogue(&self) -> Option<&Catalogue> {
        self.wearing.map(|w| &w.catalogue)
    }

    /// The build of the preset `hash`, when a body of this world can be born in it.
    fn build(&self, hash: &[u8; 32]) -> Option<Build> {
        let build = self.catalogue()?.get(hash)?.build;
        (self.fits)(build).then_some(build)
    }

    fn dress(&self, wears: Option<Wears>) -> Dress {
        let build = match &wears {
            Some(Wears::Body { hash, .. }) => {
                (self.catalogue().and_then(|c| c.get(hash))).map_or(DEFAULT, |p| p.build)
            }
            Some(Wears::Look(look)) => look_build(look),
            None => DEFAULT,
        };
        Dress {
            wears,
            build,
            gone: None,
            usual: false,
        }
    }
}

/// The body a join's parameters ask for ([`JOIN_BODY`]): `None` when they name none, refused by name when a body of
/// this world cannot be born in it.
pub fn asked_body(known: &Known) -> Result<Option<[u8; 32]>, &'static str> {
    match known.join.and_then(|j| j.get(&JOIN_BODY)) {
        None => Ok(None),
        Some(Value::Bytes(b)) if b.is_empty() => Ok(None),
        Some(Value::Bytes(b)) => <[u8; 32]>::try_from(b.as_slice())
            .ok()
            .filter(|hash| known.build(hash).is_some())
            .map(Some)
            .ok_or("body-unknown"),
        Some(_) => Err("body-unknown"),
    }
}

/// What `soul` is born wearing by what `known` says of it alone: the body `world.json` or births.json names for it;
/// for a join the look it is paired with, else the one the join carries; else births.json's look.
fn first(soul: Id, known: &Known) -> Option<Wears> {
    let passed = known.join.is_some_and(|j| j.contains_key(&JOIN_BODY));
    if let Some(hash) = (known.wearing.and_then(|w| w.born.get(&soul))).filter(|_| !passed) {
        return Some(Wears::preset(*hash, known.catalogue()));
    }
    look_of(soul, known).map(Wears::Look)
}

/// The look [`first`] speaks of.
fn look_of(soul: Id, known: &Known) -> Option<Vec<u8>> {
    let births = known.wearing.and_then(|w| w.looks.get(&soul));
    let carried = known.join.and_then(crate::answers::join_look);
    (known.paired.filter(|_| known.join.is_some()).cloned())
        .or(carried)
        .or(births.cloned())
}

/// `soul` in the usual size in place of `dress` (rule 4): in its look at the default body's height; in place of a body
/// of the world, in the look it has beside it, if any.
fn usual(soul: Id, known: &Known, dress: Dress) -> Dress {
    let (what, look) = match &dress.wears {
        Some(Wears::Look(look)) => ("your look at its own height".to_owned(), Some(look.clone())),
        Some(Wears::Body { name, .. }) => (body_named(name), look_of(soul, known)),
        None => return dress,
    };
    let with = match look {
        Some(_) => "with your look in the usual size",
        None => "in the usual body",
    };
    let look = look.map(|l| Wears::Look(skills::wear::look_at_usual_height(&l)));
    Dress {
        gone: dress.gone.or(Some(format!(
            "there is no room for {what} where Souls arrive, so you came in {with}; next: put it on again where there \
             is more room"
        ))),
        usual: true,
        ..known.dress(look)
    }
}

/// The scope of these records' references in a world of `lineage`: no other id's.
pub fn scope(lineage: Scope) -> Scope {
    let mut input = b"souls/worn/1".to_vec();
    input.extend_from_slice(&lineage.0);
    let h = sha256(&input);
    let mut s = [0; 16];
    s.copy_from_slice(&h[..16]);
    Scope(s)
}

/// One Soul's newest record.
#[derive(Clone, Debug, PartialEq, Eq)]
struct Kept {
    wears: Option<Wears>,
    /// The hash of the look its owner had paired it with when it left.
    paired: Option<[u8; 32]>,
}

impl Kept {
    fn to_bytes(&self) -> Vec<u8> {
        let mut m = BTreeMap::from([(1, Value::Uint(FORMAT))]);
        match &self.wears {
            None => {}
            Some(Wears::Body { hash, name }) => {
                m.insert(2, Value::Bytes(hash.to_vec()));
                m.insert(3, Value::Bytes(name.clone().into_bytes()));
            }
            Some(Wears::Look(look)) => {
                m.insert(4, Value::Bytes(look.clone()));
            }
        }
        if let Some(p) = self.paired {
            m.insert(5, Value::Bytes(p.to_vec()));
        }
        encode(&Value::Map(m)).unwrap_or_default()
    }

    /// A record as it was written; none for one this build does not read.
    fn read(bytes: &[u8]) -> Option<Kept> {
        let Ok(Value::Map(m)) = decode(bytes).map(|d| d.value) else {
            return None;
        };
        let bytes = |k: u64| match m.get(&k) {
            Some(Value::Bytes(b)) => Some(b.clone()),
            _ => None,
        };
        let hash = |k: u64| <[u8; 32]>::try_from(bytes(k)?.as_slice()).ok();
        if m.get(&1) != Some(&Value::Uint(FORMAT)) {
            return None;
        }
        let wears = match (hash(2), bytes(4)) {
            (Some(hash), None) => Some(Wears::Body {
                hash,
                name: String::from_utf8(bytes(3)?).ok()?,
            }),
            (None, Some(look)) => Some(Wears::Look(look)),
            (None, None) => None,
            _ => return None,
        };
        Some(Kept {
            wears,
            paired: hash(5),
        })
    }
}

/// What each Soul that left wore, as the world's text store keeps it.
pub struct Wardrobe {
    scope: Scope,
    next: u64,
    /// The newest of each Soul with a record on the disk; none where that one is removed or not for this build.
    of: BTreeMap<Id, Option<Kept>>,
    /// The Souls whose birth waits, for which there was no room in what they wear ([`Wardrobe::no_room`]).
    tight: BTreeSet<Id>,
}

impl Wardrobe {
    /// What `text` holds for the world of `lineage`.
    pub fn open(text: &Store, lineage: Scope) -> Wardrobe {
        let scope = scope(lineage);
        let mut next = 0;
        // Each Soul's newest, whether that one is removed, and whether any of its is not erased.
        let mut newest: BTreeMap<Id, (Id, bool, bool)> = BTreeMap::new();
        for (reference, soul, removed) in text.under(scope) {
            next = reference.counter() + 1;
            let any = newest.get(&soul).is_some_and(|n| n.2) || removed != Some(Grade::Erased);
            newest.insert(soul, (reference, removed.is_some(), any));
        }
        let read = |soul: Id, reference| {
            let bytes = text.read(reference, &[soul]).ok()?;
            Kept::read(&bytes)
        };
        let of = (newest.into_iter())
            .filter(|(_, (.., any))| *any)
            .map(|(soul, (reference, removed, _))| {
                let kept = (!removed).then(|| read(soul, reference)).flatten();
                (soul, kept)
            })
            .collect();
        Wardrobe {
            scope,
            next,
            of,
            tight: BTreeSet::new(),
        }
    }

    /// Keeps that `soul` left wearing `wears`, paired with the look `paired`. The record is queued, not waited for
    /// (rule 1); one the store does not take is said, and the world remembers it until its next start.
    pub fn keep(&mut self, text: &Store, soul: Id, wears: Option<Wears>, paired: Option<&Vec<u8>>) {
        if wears.is_none() && !self.of.contains_key(&soul) {
            return;
        }
        let kept = Kept {
            wears,
            paired: paired.map(|p| sha256(p)),
        };
        if self.of.get(&soul).and_then(Option::as_ref) == Some(&kept) {
            return;
        }
        let written = Id::new(self.scope, self.next)
            .ok_or_else(|| Refusal {
                name: "id-counter-exhausted",
                detail: String::new(),
            })
            .and_then(|r| text.write_under(r, &kept.to_bytes(), Audience::Of(soul), soul));
        match written {
            Ok(_) => self.next += 1,
            Err(r) => eprintln!(
                "worldd: worn-unkept: what a leaving Soul wore is kept until the next start only: {r}"
            ),
        }
        self.of.insert(soul, Some(kept));
    }

    /// Erases every record of each of `souls` that has one: they were retired for good. On a thread of its own, for the
    /// store's list is synced; one that fails is asked again at the world's next start, when the directory says it anew.
    pub fn forget<'a>(
        &mut self,
        text: &Arc<Store>,
        souls: impl IntoIterator<Item = &'a Id>,
        now: u64,
    ) {
        let gone: Vec<Id> = (souls.into_iter())
            .filter(|s| self.of.remove(s).is_some())
            .copied()
            .collect();
        if gone.is_empty() {
            return;
        }
        let (text, scope) = (Arc::clone(text), self.scope);
        let erase = move || {
            let erased = text.wait(text.marks().0).and_then(|()| {
                let all = text.under(scope);
                gone.iter().try_for_each(|soul| {
                    let theirs: Vec<Id> = (all.iter())
                        .filter(|(_, by, removed)| by == soul && *removed != Some(Grade::Erased))
                        .map(|(reference, ..)| *reference)
                        .collect();
                    text.remove_all(&theirs, *soul, now, Grade::Erased)
                })
            });
            if let Err(r) = erased {
                eprintln!(
                    "worldd: worn-unerased: what a retired Soul wore is erased at the next start: {r}"
                );
            }
        };
        if let Err(e) = std::thread::Builder::new()
            .name("worn-erase".into())
            .spawn(erase)
        {
            eprintln!("worldd: worn-unerased: {e}");
        }
    }

    /// What `soul`'s next body is born wearing (rules 2 and 4).
    pub fn dress(&self, soul: Id, known: &Known) -> Dress {
        let dress = self.own_dress(soul, known);
        match self.tight.contains(&soul) {
            true => usual(soul, known, dress),
            false => dress,
        }
    }

    /// The same at its own size.
    fn own_dress(&self, soul: Id, known: &Known) -> Dress {
        if let Ok(Some(hash)) = asked_body(known) {
            return known.dress(Some(Wears::preset(hash, known.catalogue())));
        }
        let first = || known.dress(first(soul, known));
        let carries = known.join.is_some_and(|j| j.contains_key(&JOIN_LOOK));
        let now = known.paired.map(|p| sha256(p));
        match self.of.get(&soul).and_then(Option::as_ref) {
            Some(k) if !carries && (now.is_none() || now == k.paired) => match &k.wears {
                None => first(),
                Some(Wears::Body { hash, name }) if known.build(hash).is_none() => Dress {
                    gone: Some(gone(name)),
                    ..first()
                },
                wears => known.dress(wears.clone()),
            },
            _ => first(),
        }
    }

    /// There was no room for `soul` where Souls arrive, dressed in `dress`: whether its birth is to be tried once more in
    /// the usual size (rule 4), as its next [`Wardrobe::dress`] then is.
    pub fn no_room(&mut self, soul: Id, dress: &Dress) -> bool {
        dress.build != DEFAULT && self.tight.insert(soul)
    }

    /// `soul`'s birth waits no more: it is born, or its join is refused.
    pub fn answered(&mut self, soul: Id) {
        self.tight.remove(&soul);
    }
}

/// The words of a join whose Soul left in the body `name`, which the world no longer has.
fn gone(name: &str) -> String {
    format!(
        "you left in {}, which is not among this world's bodies any more, so you came back as a new Soul does; next: \
         wear another of its bodies, or put on a look",
        body_named(name)
    )
}

/// A body in words; the world may never have had a name for one.
fn body_named(name: &str) -> String {
    match name {
        "" => "a body".to_owned(),
        _ => format!("the body {name}"),
    }
}

#[cfg(test)]
mod tests;
