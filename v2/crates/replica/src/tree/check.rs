//! T2's checks made when the zone's writer commits a change (`v2/docs/world-model.md` rules 5 to 9 and 11), one
//! change at a time: each reads the few nodes the change names, never the whole world. A viewer applying the log runs
//! none of them (T6 rule 5). Also here: loading a T2 world (a `Draft`) into the tree through `commit`, and writing the
//! tree back as one, so that T2's whole-world check can be run over it.

use super::{Life, NONE, R, Tree, refuse, show};
use crate::effects::{
    Actor, Body, Cause, Change, ChangeRec, Effect, Envelope, Header, Rest, schema_hash,
};
use crate::encode::{Name, Value, encode};
use crate::ids::{Hash, Id, Purpose};
use crate::kinds::ways::Top;
use crate::pose::{Frame, Pose, Quat, Support, Vec3};
use crate::world_model::{Audience, Draft, End, Kind, Link, Node, plain, takes, within};
use std::borrow::Cow;
use std::collections::{BTreeMap, BTreeSet};

/// The field naming the Soul Actions entry a thing borrows (27, the import's `F_ENTRY`): a Mars planter's `eden:planter`.
pub const F_BORROWS: u64 = 27;
/// The field of a thing's scale in parts per million, when it is not 1 (`import_eden::F_SCALE`).
pub const F_SCALE: u64 = 23;

/// What a commit is checked against: the kinds by full name (what each admits), the Souls the world knows, and each
/// audience's members as resolved when written (T8).
#[derive(Clone, Debug, Default)]
pub struct Rules {
    pub kinds: BTreeMap<String, Kind>,
    pub souls: BTreeSet<Id>,
    pub audiences: BTreeMap<Id, BTreeSet<Id>>,
    /// Each plain name (`eden:jar`) one kind alone holds, to that kind's full name, built once by [`Rules::of_kinds`]:
    /// how a kind named under another hash is found (B20, #3356). Empty, a kind is found by its full name alone.
    pub plain: BTreeMap<String, String>,
    /// #9050: each plain name a thing may borrow (field 27) to the full name of the kind it goes by, fixed by
    /// [`Rules::lend_as_built`] from the kinds a world's writes read, so a pin added after (a resumed world's, a fork's
    /// kept revision) never changes which entry lends its places. Empty, [`Rules::borrowed`] finds the entry as before.
    pub lends: BTreeMap<String, String>,
    /// How large each entry's things are, and what its places have room for, by its plain name ([`Sizes::of`]): what the
    /// kinds do not carry, filled from the entries they were made from. Empty, no size is asked of a put.
    pub sizes: BTreeMap<String, Sizes>,
}

/// The width from which a thing held off its middle is not turned by the wrist, mm.
pub const TURNS_IN_HAND_MM: i64 = 300;

/// An entry's sizes, mm: width, height and depth.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Sizes {
    /// Its thing (`geometry.bounds_mm`).
    pub thing: Option<[i64; 3]>,
    /// The room of each of its places for things, by the slot's number (`fits_mm`): only of one that names no kinds. A
    /// place that names its kinds takes them whatever their size: that is its author's word.
    pub places: BTreeMap<u64, [i64; 3]>,
    /// The places for things it gives a point (`at_mm`), by the slot's number. One it gives none (a hand, a carry) holds
    /// what is in it without.
    pub pointed: BTreeSet<u64>,
    /// Whether a body sits or lies on its thing itself (a blanket, a mat): an area of it, or a place, is for that. Other
    /// things are put down on such a thing as well.
    pub lain_on: bool,
    /// Whether a hand carries it, one or two (`motion`).
    pub carried: bool,
    /// How far its hold lies off its middle along its own +x, mm: of one that a single hand carries by a single hold
    /// (a point with the role `grip`). In the hand a thing has the body's turn, so its +x is ahead ([`Sizes::trails`]).
    pub hold: Option<i64>,
    /// The tops things are set down on (`geometry.tops`, #10175): where its entry states them, they are its tops, and its
    /// boxes, which may leave a thin top out or reach over what stands on it, are not asked. They are its own kind's,
    /// never a borrowed entry's ([`Rules::sizes_of`]).
    pub tops: Vec<Top>,
}

impl Sizes {
    /// The sizes entry `e` states. Its slots are numbered from 1 in its own order, as its kind's are.
    pub fn of(e: &crate::rules::json::Value) -> Sizes {
        use crate::rules::json::Value as Json;
        let three = |v: Option<&Json>| -> Option<[i64; 3]> {
            let whole = |x: &Json| match x {
                Json::Int(n) => i64::try_from(*n).ok(),
                _ => None,
            };
            let all: Vec<i64> = v?.arr()?.iter().filter_map(whole).collect();
            all.try_into().ok()
        };
        let how = e
            .get("motion")
            .and_then(|m| m.get("how"))
            .and_then(Json::str);
        let slots = e.get("slots").and_then(Json::obj).unwrap_or(&[]);
        let for_things = |s: &Json| s.get("admits").and_then(Json::str) == Some("thing");
        let pointed = (1u64..)
            .zip(slots)
            .filter(|(_, (_, s))| for_things(s) && three(s.get("at_mm")).is_some())
            .map(|(n, _)| n);
        let places = (1u64..).zip(slots).filter_map(|(n, (_, s))| {
            let things = for_things(s);
            let named = s.get("kinds").and_then(Json::arr);
            (things && named.is_none_or(|k| k.is_empty()))
                .then(|| three(s.get("fits_mm")))
                .flatten()
                .map(|room| (n, room))
        });
        let lying = |s: &Json| {
            s.get("admits").and_then(Json::str) == Some("body")
                && s.get("posture").and_then(Json::str) == Some("lie")
        };
        let points = e.get("points").and_then(Json::obj).unwrap_or(&[]);
        let mut holds = (points.iter().map(|(_, p)| p))
            .filter(|p| p.get("role").and_then(Json::str) == Some("grip"))
            .map(|p| three(p.get("at_mm")));
        let hold = match (how, holds.next(), holds.next()) {
            (Some("one_hand"), Some(Some([x, _, _])), None) => Some(x),
            _ => None,
        };
        let areas = e.get("areas").and_then(Json::obj).unwrap_or(&[]);
        let on_area = |a: &Json| {
            let on = |p: &str| a.get("allows").and_then(|w| w.get(p)).is_some();
            on("sit") || on("lie")
        };
        Sizes {
            carried: matches!(how, Some("one_hand" | "two_hands")),
            hold,
            lain_on: slots.iter().any(|(_, s)| lying(s)) || areas.iter().any(|(_, a)| on_area(a)),
            thing: three(e.get("geometry").and_then(|g| g.get("bounds_mm"))),
            places: places.collect(),
            pointed: pointed.collect(),
            // One that cannot be read is refused where the entry comes in (`tools/entry/format.mjs`, a creator's kind by
            // `kinds::defined::read_new`): here it states none.
            tops: Top::all(e).unwrap_or_default(),
        }
    }

    /// Each of `entries` by its plain name, as [`Rules::sizes`] holds them.
    pub fn all(entries: &crate::rules::json::Value) -> BTreeMap<String, Sizes> {
        let rows = entries.obj().unwrap_or(&[]).iter();
        rows.map(|(name, e)| (plain(name).to_owned(), Sizes::of(e)))
            .collect()
    }

    /// The sizes of one placed at `ppm` parts per million of its own size: itself, the room of its places and its tops.
    pub fn scaled(mut self, ppm: u64) -> Sizes {
        let of =
            |v: i64| i64::try_from(i128::from(v) * i128::from(ppm) / 1_000_000).unwrap_or(i64::MAX);
        self.thing = self.thing.map(|s| s.map(of));
        self.hold = self.hold.map(of);
        for room in self.places.values_mut() {
            *room = room.map(of);
        }
        for t in &mut self.tops {
            (t.top, t.size, t.at) = (of(t.top), t.size.map(of), t.at.map(of));
        }
        self
    }

    /// Whether it trails behind the hand that carries it: held by one hold that is ahead of its middle by about a third
    /// of its width or more (the handle of a cup, the rim of a bowl), and narrow enough for a wrist to turn
    /// ([`TURNS_IN_HAND_MM`]). A page draws such a thing turned a quarter, beside the hand and before the body
    /// (`heldBeside` in the web app's `held-projection.ts`); `fixtures/held/trails.json` holds the two together.
    pub fn trails(&self) -> bool {
        let (Some(hold), Some([wide, _, _])) = (self.hold, self.thing) else {
            return false;
        };
        (1..TURNS_IN_HAND_MM).contains(&wide) && i128::from(hold) * 200 > i128::from(wide) * 65
    }

    /// Whether a thing of `size` stands in `room` upright: no higher, and its floor within the room's as it is or turned
    /// a quarter. Laid on its side it is not asked.
    pub fn stands(size: [i64; 3], room: [i64; 3]) -> bool {
        let ([w, h, d], [rw, rh, rd]) = (size, room);
        h <= rh && ((w <= rw && d <= rd) || (d <= rw && w <= rd))
    }
}

/// #9050: the kind among `kinds` (by full name, no index) that the entry named `entry` (field 27: a plain name, or a
/// full one) is: the kind of that full name, else the one kind of its plain name, else the one definition all kinds of
/// that plain name share; none when two define it differently. [`Rules::borrowed`] reads rules with no index so, and
/// the client's edit check (`wasm::edit_check`) reads the world's kinds text so, as the world's commit does.
pub fn lent_by<'a>(kinds: &'a BTreeMap<String, Kind>, entry: &str) -> Option<&'a Kind> {
    if let Some(k) = kinds.get(entry) {
        return Some(k);
    }
    let p = plain(entry);
    let mut of = kinds.iter().filter(|(n, _)| plain(n) == p).map(|(_, k)| k);
    let first = of.next()?;
    of.all(|k| k == first).then_some(first)
}

/// #9050: whether slot `slot` of the entry named `entry` (a holder's field 27), found by [`lent_by`], takes `child`
/// (a kind's full or plain name) of owner `owner`. The edit checks (`edit::check`, the world's, and the client's
/// `editCheck`) judge a borrowed place by it, beside the holder's own kind's slot, as the commit's slot list does.
pub fn lent_takes(
    kinds: &BTreeMap<String, Kind>,
    entry: &str,
    slot: u64,
    child: &str,
    owner: &str,
) -> bool {
    lent_by(kinds, entry)
        .and_then(|k| k.slots.get(&slot))
        .is_some_and(|l| takes(l, plain(child), owner))
}

/// Each plain name of `kinds` to the one full name that holds it, or `None` when two or more do.
fn by_plain(kinds: &BTreeMap<String, Kind>) -> BTreeMap<&str, Option<&str>> {
    let mut one: BTreeMap<&str, Option<&str>> = BTreeMap::new();
    for n in kinds.keys() {
        one.entry(plain(n))
            .and_modify(|e| *e = None)
            .or_insert(Some(n.as_str()));
    }
    one
}

impl Rules {
    /// Rules of `kinds` alone, with their plain names indexed (#8809): what a write's slots are asked of by kind. A
    /// plain name more than one kind holds is not indexed: [`Rules::shared`] names each, for the world to report.
    pub fn of_kinds(kinds: BTreeMap<String, Kind>) -> Rules {
        let plain = by_plain(&kinds)
            .into_iter()
            .filter_map(|(p, n)| Some((p.to_owned(), n?.to_owned())))
            .collect();
        Rules {
            kinds,
            plain,
            ..Rules::default()
        }
    }

    /// #9050: fixes [`Rules::lends`] from these kinds as they stand: each plain name one kind alone holds, to that kind.
    /// A world calls it on the rules it builds from its entries, before it adds the pins a resumed world or a fork
    /// keeps, so its commits lend a borrowed entry's places by the definition its writes read.
    pub fn lend_as_built(&mut self) {
        self.lends = by_plain(&self.kinds)
            .into_iter()
            .filter_map(|(p, n)| Some((p.to_owned(), n?.to_owned())))
            .collect();
    }

    /// #8928: each plain name two or more of these kinds hold, which the index [`Rules::of_kinds`] builds leaves out: a
    /// kind pinned under another hash by one of them is not judged by kind there. The entry a thing borrows by such a
    /// name is still found where all its kinds define it alike (#9029) or where the rules fixed what they lend as built
    /// ([`Rules::lends`], #9050). A running world prints them once, as it builds each rule set.
    pub fn shared(&self) -> Vec<&str> {
        by_plain(&self.kinds)
            .into_iter()
            .filter_map(|(p, n)| n.is_none().then_some(p))
            .collect()
    }

    /// A kind by full name: the world's boot kinds, else one a creator defined in `tree` (#3697), by the one loader.
    fn kind(&self, tree: &Tree, node: Id, kind: &str) -> R<Cow<'_, Kind>> {
        if let Some(k) = self.kinds.get(kind) {
            return Ok(Cow::Borrowed(k));
        }
        crate::kinds::defined::kind_named(tree, kind).map_or_else(
            || refuse("kind-unknown", format!("{}'s kind {kind}", show(node))),
            |k| Ok(Cow::Owned(k)),
        )
    }

    fn audience(&self, a: Audience) -> R<()> {
        match a {
            Audience::Of(x) if !self.audiences.contains_key(&x) => refuse(
                "audience-unknown",
                format!("audience {} is not declared", show(x)),
            ),
            _ => Ok(()),
        }
    }

    /// The parent's kind admits the child's, in `slot` or as a child; by plain name or by category (rule 5).
    fn admits(
        &self,
        tree: &Tree,
        child: Id,
        kind: &str,
        parent: Id,
        parent_kind: &str,
        slot: Option<u64>,
    ) -> R<()> {
        // A creator's definition sits at the zone's root, and only there (#3697).
        if crate::kinds::defined::is_definition(kind) {
            let root = tree.nodes[tree.root as usize].id;
            if parent == root && slot.is_none() {
                return Ok(());
            }
            return refuse(
                "child-not-admitted",
                format!(
                    "{} ({}) is a definition: it sits at the root, not under {}",
                    plain(kind),
                    show(child),
                    show(parent)
                ),
            );
        }
        let own = self.kind(tree, child, kind)?;
        let pk = self.kind(tree, parent, parent_kind)?;
        let list = match slot {
            Some(s) => pk.slots.get(&s),
            None => Some(&pk.children),
        };
        if list.is_some_and(|l| takes(l, plain(kind), &own.owner)) {
            return Ok(());
        }
        // #8809: a thing that borrows another kind's entry (field 27) has that entry's places as its own, as its forms do.
        if let Some(s) = slot
            && self
                .borrowed(tree, parent)
                .and_then(|k| k.slots.get(&s))
                .is_some_and(|l| takes(l, plain(kind), &own.owner))
        {
            return Ok(());
        }
        let place = slot.map_or(String::new(), |s| format!(" slot {s}"));
        refuse(
            "child-not-admitted",
            format!(
                "{} ({}){place} does not admit {} ({})",
                plain(parent_kind),
                show(parent),
                plain(kind),
                show(child)
            ),
        )
    }

    /// #8809: whether slot `slot` of `parent` takes `child` by kind (rule 5, [`Rules::admits`]), the one question a put
    /// asks where it is judged (`sim::forms::amounts`, before the walk) and the write asks last ([`Rules::admits_written`]).
    /// Refused only `child-not-admitted`, its words only what the slot takes, by kind (`it takes test:jar`), at most five
    /// and then how many more: kinds are all that was asked, and the caller names the place and the thing as its asker
    /// may be told them. Nothing is asked of a body, going in or holding, nor of a slot the holder's kind does not
    /// name: where a body goes is the seats' matter and what it holds the hands' (`sim::slots::hands`), the kinds
    /// read from entries name no body's place, and a slot nobody declared is the put's own `slot-unknown`. A node or a kind not known here is not judged: the write says what is wrong.
    pub fn takes_in(
        &self,
        tree: &Tree,
        child: Id,
        kind: &str,
        parent: Id,
        parent_kind: &str,
        slot: u64,
    ) -> R<()> {
        let (kind, parent_kind) = (self.named(kind), self.named(parent_kind));
        let body = |k: &str| self.kinds.get(k).is_some_and(|k| k.owner == "family");
        if body(kind) || body(parent_kind) {
            return Ok(());
        }
        // A slot the holder's kind does not name (nor the entry it borrows) is not judged here: a body's hands and
        // seats are its own matter, and a slot nobody declared is the put's `slot-unknown`.
        let named = |k: Option<&Kind>| k.is_some_and(|k| k.slots.contains_key(&slot));
        if !named(self.kind(tree, parent, parent_kind).ok().as_deref())
            && !named(self.borrowed(tree, parent))
        {
            return Ok(());
        }
        match self.admits(tree, child, kind, parent, parent_kind, Some(slot)) {
            Err(e) if e.name == "child-not-admitted" => {
                let list = self.slot_list(tree, parent, parent_kind, slot);
                let mut taken: Vec<&str> = list.iter().map(String::as_str).take(5).collect();
                if taken.is_empty() {
                    taken.push("nothing");
                }
                let more = list.len().saturating_sub(5);
                let more = if more > 0 {
                    format!(" and {more} more")
                } else {
                    String::new()
                };
                refuse(
                    "child-not-admitted",
                    format!("it takes {}{more}", taken.join(", ")),
                )
            }
            _ => Ok(()),
        }
    }

    /// Whether a thing of `size` has room in slot `slot` of a thing whose entry states `holder`: refused
    /// `child-not-admitted`, its words the two sizes alone. A place that states no size, or names its kinds, is not
    /// asked, nor is a thing that states none.
    pub fn room_in(holder: &Sizes, size: Option<[i64; 3]>, slot: u64) -> R<()> {
        let (Some(size), Some(&room)) = (size, holder.places.get(&slot)) else {
            return Ok(());
        };
        if Sizes::stands(size, room) {
            return Ok(());
        }
        let mm = |[w, h, d]: [i64; 3]| format!("{w} wide, {h} high and {d} deep");
        refuse(
            "child-not-admitted",
            format!(
                "it is {} mm, and there is room for {} mm",
                mm(size),
                mm(room)
            ),
        )
    }

    /// The name `kind` is held under here: its own, else the one kind of the same plain name (the index [`Rules::of_kinds`] built). A running world's kinds
    /// are pinned by its facts, and rules read from its entries hold the same kinds under other hashes (B20, #3356).
    /// A kind held under neither is given back as it is, for a creator's kind the tree defines.
    fn named<'k>(&'k self, kind: &'k str) -> &'k str {
        if self.kinds.contains_key(kind) {
            return kind;
        }
        self.plain.get(plain(kind)).map_or(kind, String::as_str)
    }

    /// Every kind and category slot `slot` of `parent` lists: its own kind's, and the entry's it borrows (field 27).
    fn slot_list(&self, tree: &Tree, parent: Id, parent_kind: &str, slot: u64) -> BTreeSet<String> {
        let mut all: BTreeSet<String> = self
            .kind(tree, parent, parent_kind)
            .ok()
            .and_then(|k| k.slots.get(&slot).cloned())
            .unwrap_or_default();
        if let Some(l) = self.borrowed(tree, parent).and_then(|k| k.slots.get(&slot)) {
            all.extend(l.iter().cloned());
        }
        all
    }

    /// The kind of the entry `node` borrows (field 27, a Mars planter's `eden:planter`), by its full or plain name: the
    /// one kind of that plain name, or the one definition all its kinds share, else none.
    ///
    /// #8928: found so on any rules, indexed or not. Field 27 holds a plain name, and the rules a running world loads
    /// ([`Tree::load`]) and the edit checker's town hold kinds by full name with no index: a commit there judges a
    /// borrowed place as the write does ([`Rules::takes_in`]), never as a place its holder lacks.
    /// Rules that index plain names ([`Rules::of_kinds`]) answer from the index alone (#8951); only rules with no index
    /// read every kind's name.
    ///
    /// #9029: a world resumed after an entry's definition changed holds that entry under two pins, the world's and this
    /// build's, each with this build's definition (`worldd`'s `adopt`), in its loaded rules, which have no index: equal
    /// kinds, so the one definition is the entry.
    ///
    /// #9050, #9078: a fork whose entry this build reads otherwise reads the fork's pin as this build's revision
    /// (`worldd`'s `kept_revisions`), one definition under two pins. Where this build makes several revisions of the
    /// name, the fork's pin keeps its old reading beside them: two definitions. Rules that fix [`Rules::lends`] as built
    /// take the kind their writes read; rules that fix none do not choose between two definitions.
    fn borrowed(&self, tree: &Tree, node: Id) -> Option<&Kind> {
        let n = tree.node(tree.handle(node)?)?;
        let Some(Value::Text(entry)) = n.fields().get(&F_BORROWS) else {
            return None;
        };
        if let Some(k) = self.kinds.get(self.named(entry.as_str())) {
            return Some(k);
        }
        // #9050: the kind the world's writes lend by that name, whatever pins were added since.
        if let Some(k) = self
            .lends
            .get(plain(entry.as_str()))
            .and_then(|n| self.kinds.get(n))
        {
            return Some(k);
        }
        // #8951: the index holds every plain name one kind alone holds, so a miss there finds nothing below either.
        if !self.plain.is_empty() {
            return None;
        }
        lent_by(&self.kinds, entry.as_str())
    }

    /// The sizes of `node` ([`Sizes`]): its entry's, the borrowed one's included, else those of the record a creator
    /// defined its kind by; at the scale it is placed at. None where neither is known, or these rules hold no sizes.
    pub fn sizes_of(&self, tree: &Tree, node: Id) -> Option<Cow<'_, Sizes>> {
        if self.sizes.is_empty() {
            return None;
        }
        let n = tree.node(tree.handle(node)?)?;
        let f = n.fields();
        let entry = match f.get(&F_BORROWS) {
            Some(Value::Text(t)) => t.as_str(),
            _ => n.kind().as_str(),
        };
        let sizes = match self.sizes.get(plain(entry)) {
            Some(s) => Cow::Borrowed(s),
            None => {
                let own = crate::kinds::defined::defined_named(tree, n.kind().as_str())?;
                Cow::Owned(Sizes::of(&own.entry))
            }
        };
        // Tops are a kind's own shape (#10175): a thing that only borrows an entry's words is not drawn as that entry is.
        let kind = plain(n.kind().as_str());
        let sizes = if plain(entry) == kind {
            sizes
        } else {
            let made = || {
                let own = crate::kinds::defined::defined_named(tree, n.kind().as_str())?;
                Some(Sizes::of(&own.entry).tops)
            };
            let tops = self.sizes.get(kind).map(|s| s.tops.clone());
            let mut lent = sizes.into_owned();
            lent.tops = tops.or_else(made).unwrap_or_default();
            Cow::Owned(lent)
        };
        Some(match f.get(&F_SCALE) {
            Some(Value::Uint(ppm)) => Cow::Owned(sizes.into_owned().scaled(*ppm)),
            _ => sizes,
        })
    }

    /// The hands `node` takes when held (section 18): 1 or 2, or none when it is not held in a hand. Read from the entry
    /// it goes by, per node (#8935): the one it borrows (field 27, [`Rules::borrowed`]), else its own kind, by full name
    /// or, where these rules index plain names ([`Rules::of_kinds`]), the one kind of its plain name. So a borrowed
    /// two-handed thing fills two hands here as it does where its record is read, and rules built from the entries,
    /// whose kinds go by other hashes than the world's, still say how a world's thing is held.
    pub fn hands_of(&self, tree: &Tree, node: Id) -> Option<u8> {
        if let Some(k) = self.borrowed(tree, node) {
            return k.hands;
        }
        let n = tree.node(tree.handle(node)?)?;
        self.hands_of_kind(n.kind().as_str())
    }

    /// The hands a thing of kind `kind` takes when held (section 18), by full name or, where these rules index plain
    /// names, the one kind of its plain name (#8899): a kind an entry makes may carry another pin than these rules'.
    pub fn hands_of_kind(&self, kind: &str) -> Option<u8> {
        self.kinds.get(self.named(kind))?.hands
    }

    /// #8809: [`Rules::takes_in`] asked of a part before it is written, on `tree` as it stands, as the write's last
    /// check: every create, reparent or leave of `effects` that puts a node into a slot is taken there by kind, or the
    /// first that is not is refused `child-not-admitted`. A node staying in the node and slot it is in (start-up spaces
    /// things out again in their own slot) is not asked, nor one going in no slot (a drop, a fall, a set-down, which
    /// asks the same rules of its own), nor a remove. Kinds made inside the same part are known.
    pub fn admits_written(&self, tree: &Tree, effects: &[Effect]) -> R<()> {
        let mut made: BTreeMap<Id, &str> = BTreeMap::new();
        let node = |id: Id| tree.node(tree.handle(id)?);
        for e in effects {
            let placed: Vec<(Id, Option<&str>, Frame)> = match &e.body {
                Body::Changes(rows) => rows
                    .iter()
                    .filter_map(|r| match &r.change {
                        Change::Create {
                            node, kind, pose, ..
                        } => Some((*node, Some(kind.as_str()), pose.frame)),
                        Change::Reparent { node, pose, .. } => Some((*node, None, pose.frame)),
                        _ => None,
                    })
                    .collect(),
                Body::Transfer(crate::effects::TransferRec::Leave { node, pose, .. }) => {
                    vec![(*node, None, pose.frame)]
                }
                _ => Vec::new(),
            };
            for (child, new, frame) in placed {
                if let Some(kind) = new {
                    made.insert(child, kind);
                }
                let Some(slot) = frame.slot else {
                    continue;
                };
                if new.is_none()
                    && node(child)
                        .is_some_and(|n| n.parent() == Some(frame.node) && n.slot() == Some(slot))
                {
                    continue;
                }
                let kind_of = |id: Id| {
                    made.get(&id)
                        .map(|k| (*k).to_owned())
                        .or_else(|| node(id).map(|n| n.kind().as_str().to_owned()))
                };
                let (Some(kind), Some(of)) = (kind_of(child), kind_of(frame.node)) else {
                    continue;
                };
                self.takes_in(tree, child, &kind, frame.node, &of, slot)
                    .map_err(|r| crate::effects::Refusal {
                        name: r.name,
                        detail: format!(
                            "slot {slot} does not take what is put there; {}",
                            r.detail
                        ),
                    })?;
            }
        }
        Ok(())
    }

    /// A create: its kind is known, its parent admits it, its audience is declared.
    pub(super) fn create(
        &self,
        tree: &Tree,
        node: Id,
        kind: &Name,
        parent: u32,
        slot: Option<u64>,
        audience: Audience,
    ) -> R<()> {
        self.audience(audience)?;
        let p = &tree.nodes[parent as usize];
        self.admits(
            tree,
            node,
            kind.as_str(),
            p.id,
            tree.names[p.kind as usize].as_str(),
            slot,
        )
    }

    /// A node placed under `parent` in `slot` (a reparent's new slot, an arrive): the parent admits it there.
    pub(super) fn place(&self, tree: &Tree, node: u32, parent: u32, slot: Option<u64>) -> R<()> {
        let (n, p) = (&tree.nodes[node as usize], &tree.nodes[parent as usize]);
        self.admits(
            tree,
            n.id,
            tree.names[n.kind as usize].as_str(),
            p.id,
            tree.names[p.kind as usize].as_str(),
            slot,
        )
    }

    /// A link: two different ends, each a node here or a Soul the world knows, and an audience declared and no
    /// wider than either end's (rules 7 and 9). A self-link means nothing and is refused (rule 11 left it to K2).
    pub(super) fn link(&self, tree: &Tree, link: Id, ends: [Id; 2], audience: Audience) -> R<()> {
        if ends[0] == ends[1] {
            return refuse(
                "link-self",
                format!("link {} joins {} to itself", show(link), show(ends[0])),
            );
        }
        self.audience(audience)?;
        for end in ends {
            let seen_by = if self.souls.contains(&end) {
                Audience::Everyone
            } else if let Ok(s) = tree.live(end) {
                tree.nodes[s as usize].audience
            } else {
                return refuse(
                    "link-end-missing",
                    format!("link {}'s end {} is not here", show(link), show(end)),
                );
            };
            self.audience(seen_by)?;
            if !within(&self.audiences, audience, seen_by) {
                return refuse(
                    "link-audience-wider",
                    format!(
                        "link {} is shown to some who cannot see {}",
                        show(link),
                        show(end)
                    ),
                );
            }
        }
        Ok(())
    }

    /// The amounts moved in a part balance: for each field, the `by` of its sets sum to zero (T6 rule 3.4, SA-F2b).
    /// One pour is two entries, the source's and then the destination's, in one part. A field is known by its name on
    /// the kind of the node set (its section 3), so a transfer between two kinds that number it differently balances
    /// (E5b). When a set's node or field has no name the tree can read, the part balances by number, as before.
    pub(super) fn balanced(&self, tree: &Tree, effects: &[Effect]) -> R<()> {
        let mut sets: Vec<(Id, u64, i64)> = Vec::new();
        for e in effects {
            let Body::Changes(changes) = &e.body else {
                continue;
            };
            for c in changes {
                if let Change::Set {
                    node,
                    field,
                    by: Some(by),
                    ..
                } = c.change
                {
                    sets.push((node, field, by));
                }
            }
        }
        let named = |node: Id, field: u64| {
            let kind = tree.kind_any(node)?;
            self.kind(tree, node, kind.as_str())
                .ok()?
                .fields
                .get(&field)
                .cloned()
        };
        let names: Option<Vec<String>> = sets.iter().map(|(n, f, _)| named(*n, *f)).collect();
        let mut sums: BTreeMap<String, i128> = BTreeMap::new();
        for (i, (_, field, by)) in sets.iter().enumerate() {
            let key = match &names {
                Some(names) => names[i].clone(),
                None => format!("field {field}"),
            };
            *sums.entry(key).or_default() += i128::from(*by);
        }
        match sums.iter().find(|(_, s)| **s != 0) {
            Some((field, sum)) => refuse(
                "by-not-balanced",
                format!("{field}'s amounts moved sum to {sum}"),
            ),
            None => Ok(()),
        }
    }
}

fn name(text: &str) -> R<Name> {
    Name::new(text).map_or_else(|| refuse("text-not-a-name", text.to_owned()), Ok)
}

/// A header pinning `kinds`, for loading a world into a zone rooted at `zone`.
fn header(zone: Id, kinds: &BTreeMap<String, Kind>) -> R<Header> {
    let build = Hash::of(Purpose::Fixture, b"souls/tree-load/1").to_bytes();
    let v = Value::Map(BTreeMap::from([
        (1, Value::Bytes(build)),
        (2, Value::Bytes(schema_hash().to_bytes())),
        (3, Value::Bytes(zone.scope().0.to_vec())),
        (4, zone.to_value()),
        (5, Value::Uint(0)),
        (
            6,
            Value::Array(
                kinds
                    .keys()
                    .map(|k| name(k).map(Value::Text))
                    .collect::<R<_>>()?,
            ),
        ),
        (7, Value::Array(Vec::new())),
    ]));
    let bytes = encode(&v).or_else(|e| refuse("encoding", e.to_string()))?;
    Header::read(&bytes)
}

fn entry(sequence: u64, node: Id, audience: Audience, changes: Vec<Change>) -> Effect {
    Effect {
        envelope: Envelope {
            sequence,
            at: 0,
            cause: Cause::World,
            actor: Actor::World,
            audience,
            node,
        },
        body: Body::Changes(
            changes
                .into_iter()
                .map(|change| ChangeRec {
                    change,
                    rest: Rest::new(),
                })
                .collect(),
        ),
        events: None,
        rest: Rest::new(),
    }
}

impl Tree {
    /// Loads a T2 world into a new tree through [`Tree::commit`]'s checks: one root (public, with no slot), then
    /// every node as a create by its parent's entry, parents first, then every link as its owning end's entry. A
    /// node that no parent chain reaches from the root is refused, as `tree-cycle` when its chain comes back to
    /// itself (walked up at most 33 steps). Positions are the frame's origin: T2's worlds carry none.
    pub fn load(draft: &Draft) -> R<(Tree, Rules)> {
        let rules = Rules {
            kinds: draft.kinds.clone(),
            souls: draft.souls.clone(),
            audiences: draft.audiences.clone(),
            plain: BTreeMap::new(),
            lends: BTreeMap::new(),
            sizes: BTreeMap::new(),
        };
        let mut roots = draft.nodes.iter().filter(|n| n.parent.is_none());
        let (Some(root), None) = (roots.next(), roots.next()) else {
            return refuse("world-source", "a zone has one root");
        };
        if root.slot.is_some() {
            return refuse(
                "root-slot",
                format!("the root {} sits in no slot", show(root.id)),
            );
        }
        if root.audience != Audience::Everyone {
            return refuse("audience-mismatch", "the zone's root is public");
        }
        let header = header(root.id, &draft.kinds)?;
        let mut tree = Tree::start(root.id, name(&root.kind)?);
        let mut entries = Vec::new();
        if !root.fields.is_empty() {
            let sets = root
                .fields
                .iter()
                .map(|(f, v)| Change::Set {
                    node: root.id,
                    field: *f,
                    to: v.clone(),
                    by: None,
                })
                .collect();
            entries.push(entry(0, root.id, Audience::Everyone, sets));
        }
        let mut below: BTreeMap<Id, Vec<&Node>> = BTreeMap::new();
        for n in &draft.nodes {
            if let Some(p) = n.parent {
                below.entry(p).or_default().push(n);
            }
        }
        let mut order = vec![root.id];
        let mut i = 0;
        while i < order.len() {
            for n in below.get(&order[i]).into_iter().flatten() {
                let support = match n.slot {
                    Some(_) => Support::Slot,
                    None => Support::Surface {
                        surface: order[i],
                        height: 0,
                    },
                };
                let pose = Pose {
                    frame: Frame {
                        node: order[i],
                        slot: n.slot,
                    },
                    position: Vec3::ZERO,
                    orientation: Quat::IDENTITY,
                    support,
                };
                let create = Change::Create {
                    node: n.id,
                    kind: name(&n.kind)?,
                    pose,
                    audience: n.audience,
                    fields: n.fields.clone(),
                };
                entries.push(entry(
                    entries.len() as u64,
                    order[i],
                    n.audience,
                    vec![create],
                ));
                order.push(n.id);
            }
            i += 1;
        }
        let reached: BTreeSet<Id> = order.iter().copied().collect();
        if let Some(n) = draft.nodes.iter().find(|n| !reached.contains(&n.id)) {
            // Not under the root: its parent chain ends at a missing node, or comes back on itself.
            let by_id: BTreeMap<Id, &Node> = draft.nodes.iter().map(|n| (n.id, n)).collect();
            let (mut at, mut seen) = (n, BTreeSet::new());
            while let Some(p) = at.parent.and_then(|p| by_id.get(&p)) {
                if !seen.insert(p.id) {
                    return refuse("tree-cycle", show(p.id));
                }
                at = p;
            }
            return refuse(
                "parent-missing",
                format!("{} is not under the root", show(n.id)),
            );
        }
        for l in &draft.links {
            let link = Change::Link {
                link: l.id,
                ty: name(&l.ty)?,
                ends: l.ends,
                owner: l.owner,
                audience: l.audience,
            };
            let owning = l.ends[usize::from(l.owner == End::Second)];
            entries.push(entry(entries.len() as u64, owning, l.audience, vec![link]));
        }
        tree.run(&header, &entries, Some(&rules))?;
        Ok((tree, rules))
    }

    /// The tree as a T2 world, nodes and links in id order, for T2's whole-world check (`world_model::check`).
    pub fn to_draft(&self, rules: &Rules) -> Draft {
        let mut nodes: Vec<Node> = self
            .nodes
            .iter()
            .filter(|r| r.life == Life::Live)
            .map(|r| Node {
                id: r.id,
                kind: self.names[r.kind as usize].as_str().to_owned(),
                parent: (r.parent != NONE).then(|| self.nodes[r.parent as usize].id),
                slot: r.slot,
                audience: r.audience,
                fields: (*r.fields).clone(),
            })
            .collect();
        nodes.sort_by_key(|n| n.id);
        let mut links: Vec<Link> = self
            .links
            .iter()
            .map(|(id, l)| Link {
                id: *id,
                ty: self.names[l.ty as usize].as_str().to_owned(),
                ends: l.ends,
                owner: l.owner,
                audience: l.audience,
            })
            .collect();
        links.sort_by_key(|l| l.id);
        Draft {
            kinds: rules.kinds.clone(),
            souls: rules.souls.clone(),
            audiences: rules.audiences.clone(),
            nodes,
            links,
        }
    }
}

/// T6 rule 3.4's balance by name (E5b): each set's field is named on the kind of the node set, and falls back to its
/// number when any set's name is unknown.
#[cfg(test)]
mod balance_tests {
    use super::*;
    use crate::effects::Part;
    use crate::world_model::{parse_kinds, parse_world};

    /// Linen numbers soap 2, the board 1 and the tub 2; `odd` numbers dirt 1, as the board numbers soap; `plain_a` and
    /// `plain_b` have no section 3. Each kind has one thing: 100 linen, 101 board, 102 tub, 103 odd, 104 plain_a,
    /// 105 plain_b, on a ground that admits things.
    const KINDS: &str = "{1: \"t:ground\", 2: \"place\", 11: [\"thing\"]}\n\
        {1: \"t:linen\", 2: \"thing\", 3: {1: {1: \"dirt\"}, 2: {1: \"soap\"}}}\n\
        {1: \"t:board\", 2: \"thing\", 3: {1: {1: \"soap\"}, 2: {1: \"dirt\"}}}\n\
        {1: \"t:tub\", 2: \"thing\", 3: {1: {1: \"water\"}, 2: {1: \"soap\"}}}\n\
        {1: \"t:odd\", 2: \"thing\", 3: {1: {1: \"dirt\"}}}\n\
        {1: \"t:plain_a\", 2: \"thing\"}\n\
        {1: \"t:plain_b\", 2: \"thing\"}";
    const WORLD: &str = "{1: [], 2: {}, 3: [{1: 1, 2: \"t:ground\"}, {1: 100, 2: \"t:linen\", 3: 1}, \
        {1: 101, 2: \"t:board\", 3: 1}, {1: 102, 2: \"t:tub\", 3: 1}, {1: 103, 2: \"t:odd\", 3: 1}, \
        {1: 104, 2: \"t:plain_a\", 3: 1}, {1: 105, 2: \"t:plain_b\", 3: 1}], 4: []}";

    fn id(n: u64) -> Id {
        Id::new(crate::ids::FIXTURE_SCOPE_A, n).expect("an id")
    }

    fn world() -> (Tree, Rules, Header) {
        let kinds = parse_kinds(KINDS).expect("kinds");
        let (tree, rules) =
            Tree::load(&parse_world(&kinds, WORLD).expect("a world")).expect("loads");
        let header = header(id(1), &rules.kinds).expect("a header");
        (tree, rules, header)
    }

    fn set(node: u64, field: u64, by: i64) -> Change {
        Change::Set {
            node: id(node),
            field,
            to: Value::Uint(u64::try_from(20 + by).expect("whole")),
            by: Some(by),
        }
    }

    /// Commits `changes`, one entry each (written by the node changed, or a create's parent), as one part.
    fn commit(tree: &mut Tree, rules: &Rules, header: &Header, changes: Vec<Change>) -> R<()> {
        let next = tree.to_state().next;
        let entries: Vec<Effect> = changes
            .into_iter()
            .zip(next..)
            .map(|(c, s)| {
                let node = match &c {
                    Change::Set { node, .. } | Change::Remove { node } => *node,
                    Change::Create { pose, .. } => pose.frame.node,
                    _ => unreachable!("sets, creates and removes"),
                };
                entry(s, node, Audience::Everyone, vec![c])
            })
            .collect();
        let v = Value::Map(BTreeMap::from([
            (1, Value::Bytes(header.hash().to_bytes())),
            (
                2,
                Value::Array(entries.iter().map(Effect::to_value).collect()),
            ),
        ]));
        let part = Part::read(&encode(&v).expect("bytes")).expect("a part");
        tree.commit(header, &part, rules)
    }

    fn refused(r: R<()>) -> Option<&'static str> {
        r.err().map(|e| e.name)
    }

    #[test]
    fn a_transfer_between_kinds_that_number_the_field_differently_balances_by_name() {
        let (mut tree, rules, header) = world();
        assert_eq!(
            commit(
                &mut tree,
                &rules,
                &header,
                vec![set(100, 2, -10), set(101, 1, 10)]
            ),
            Ok(())
        );
        // The tub numbers soap as linen does: by number or by name, the same.
        assert_eq!(
            commit(
                &mut tree,
                &rules,
                &header,
                vec![set(100, 2, -10), set(102, 2, 10)]
            ),
            Ok(())
        );
        // Half a transfer is still refused.
        assert_eq!(
            refused(commit(&mut tree, &rules, &header, vec![set(100, 2, -10)])),
            Some("by-not-balanced")
        );
    }

    #[test]
    fn the_same_number_with_different_names_is_refused() {
        // The old wrong-field write: linen's soap (2) out, the board's dirt (2) in.
        let (mut tree, rules, header) = world();
        assert_eq!(
            refused(commit(
                &mut tree,
                &rules,
                &header,
                vec![set(100, 2, -10), set(101, 2, 10)]
            )),
            Some("by-not-balanced")
        );
        // The board's soap (1) into `odd`'s dirt (1): one number, two names.
        assert_eq!(
            refused(commit(
                &mut tree,
                &rules,
                &header,
                vec![set(101, 1, -10), set(103, 1, 10)]
            )),
            Some("by-not-balanced")
        );
    }

    #[test]
    fn with_a_kind_that_has_no_section_3_the_part_balances_by_number() {
        let (mut tree, rules, header) = world();
        assert_eq!(
            commit(
                &mut tree,
                &rules,
                &header,
                vec![set(104, 1, -10), set(105, 1, 10)]
            ),
            Ok(())
        );
        assert_eq!(
            refused(commit(
                &mut tree,
                &rules,
                &header,
                vec![set(104, 1, -10), set(105, 2, 10)]
            )),
            Some("by-not-balanced")
        );
        // One end named and one not: the whole part by number, so soap 2 and field 2 balance.
        assert_eq!(
            commit(
                &mut tree,
                &rules,
                &header,
                vec![set(100, 2, -10), set(104, 2, 10)]
            ),
            Ok(())
        );
    }

    #[test]
    fn a_node_made_or_removed_in_the_same_part_is_named_by_its_kind() {
        let (mut tree, rules, header) = world();
        let board = rules
            .kinds
            .keys()
            .find(|k| plain(k) == "t:board")
            .expect("pinned")
            .clone();
        let made = Change::Create {
            node: id(200),
            kind: Name::new(&board).expect("a name"),
            pose: Pose {
                frame: Frame {
                    node: id(1),
                    slot: None,
                },
                position: Vec3::ZERO,
                orientation: Quat::IDENTITY,
                support: Support::Surface {
                    surface: id(1),
                    height: 0,
                },
            },
            audience: Audience::Everyone,
            fields: BTreeMap::new(),
        };
        // A board made in the part takes linen's soap: its soap is field 1, by its kind.
        assert_eq!(
            commit(
                &mut tree,
                &rules,
                &header,
                vec![made, set(100, 2, -10), set(200, 1, 10)]
            ),
            Ok(())
        );
        // The board takes soap and is removed in the same part: still named by its kind.
        assert_eq!(
            commit(
                &mut tree,
                &rules,
                &header,
                vec![
                    set(100, 2, -10),
                    set(101, 1, 10),
                    Change::Remove { node: id(101) }
                ]
            ),
            Ok(())
        );
    }
}

#[cfg(test)]
mod admission_tests {
    use super::*;
    use crate::world_model::{parse_kinds, parse_world};

    /// A tray whose first place takes jars and second takes tags; a shelf of no places of its own that borrows the
    /// tray's entry (field 27); a bench whose one place takes jars; a walker (a body). A tag (12) and the walker (14) on
    /// the ground, the shelf (13), and a tag (15) loaded into the tray's first place, which takes any thing at load.
    const KINDS: &str = "{1: \"t:ground\", 2: \"place\", 11: [\"thing\", \"body\"]}\n\
        {1: \"t:tray\", 2: \"thing\", 6: {1: [\"thing\"], 2: [\"t:tag\"]}}\n\
        {1: \"t:shelf\", 2: \"thing\"}\n\
        {1: \"t:bench\", 2: \"thing\", 6: {1: [\"t:jar\"]}}\n\
        {1: \"t:jar\", 2: \"thing\"}\n\
        {1: \"t:tag\", 2: \"thing\"}\n\
        {1: \"t:walker\", 2: \"family\"}";
    const WORLD: &str = "{1: [], 2: {}, 3: [{1: 1, 2: \"t:ground\"}, {1: 10, 2: \"t:tray\", 3: 1}, \
        {1: 12, 2: \"t:tag\", 3: 1}, {1: 13, 2: \"t:shelf\", 3: 1, 6: {27: \"t:tray\"}}, \
        {1: 14, 2: \"t:walker\", 3: 1}, {1: 16, 2: \"t:bench\", 3: 1}, {1: 15, 2: \"t:tag\", 3: 10, 4: 1}], 4: []}";

    fn id(n: u64) -> Id {
        Id::new(crate::ids::FIXTURE_SCOPE_A, n).expect("an id")
    }

    /// The world, with the tray's first place then made to take jars alone: tag 15 sits in a place that no longer
    /// takes it, as a world started before a kind changed. The rules hold the tray under another hash than the tree
    /// pins, as rules read from a running world's entries do (B20).
    fn world() -> (Tree, Rules) {
        let kinds = parse_kinds(KINDS).expect("kinds");
        let (tree, mut rules) =
            Tree::load(&parse_world(&kinds, WORLD).expect("a world")).expect("loads");
        let name = rules
            .kinds
            .keys()
            .find(|n| plain(n) == "t:tray")
            .expect("the tray")
            .clone();
        let mut tray = rules.kinds.remove(&name).expect("the tray");
        tray.slots.insert(1, BTreeSet::from(["t:jar".to_owned()]));
        rules.kinds.insert("t:tray@other".to_owned(), tray);
        (tree, Rules::of_kinds(rules.kinds))
    }

    fn pose(node: u64, slot: Option<u64>) -> Pose {
        Pose {
            frame: Frame {
                node: id(node),
                slot,
            },
            position: Vec3::ZERO,
            orientation: Quat::IDENTITY,
            support: if slot.is_some() {
                Support::Slot
            } else {
                Support::None
            },
        }
    }

    fn moved(tree: &Tree, node: u64, to: u64, slot: Option<u64>) -> Vec<Effect> {
        let n = tree
            .node(tree.handle(id(node)).expect("there"))
            .expect("a node");
        let from = Frame {
            node: n.parent().expect("a parent"),
            slot: n.slot(),
        };
        vec![entry(
            1,
            id(to),
            Audience::Everyone,
            vec![Change::Reparent {
                node: id(node),
                from,
                pose: pose(to, slot),
            }],
        )]
    }

    fn refused(r: R<()>) -> Option<&'static str> {
        r.err().map(|e| e.name)
    }

    /// #8809: the write's last check. A tag into the jars' place is refused, saying what the place takes; into the tags'
    /// place it is written (the control). The shelf's places are the tray's it borrows. A body is never asked, nor what
    /// goes into its hand. A thing
    /// staying where it is, or going out in no slot, is not asked, though its place no longer takes it. A tag made into
    /// the jars' place in the same part is refused by the kind its create names.
    #[test]
    fn i8809_the_write_asks_each_slot_put_by_kind_alone() {
        let (tree, rules) = world();
        let ask = |effects: Vec<Effect>| rules.admits_written(&tree, &effects);
        let no = ask(moved(&tree, 12, 10, Some(1))).expect_err("the jars' place");
        assert_eq!(no.name, "child-not-admitted");
        assert!(no.detail.contains("it takes t:jar"), "{}", no.detail);
        // The tray is held under another hash than the tree's (B20): found by the plain-name index alone.
        let blind = Rules {
            kinds: rules.kinds.clone(),
            ..Rules::default()
        };
        assert_eq!(
            blind.admits_written(&tree, &moved(&tree, 12, 10, Some(1))),
            Ok(()),
            "with no index the tray is not found, so the refusal above is the index's"
        );
        assert_eq!(
            ask(moved(&tree, 12, 10, Some(2))),
            Ok(()),
            "the tags' place"
        );
        assert_eq!(ask(moved(&tree, 12, 13, Some(2))), Ok(()), "borrowed");
        assert_eq!(
            refused(ask(moved(&tree, 12, 13, Some(1)))),
            Some("child-not-admitted"),
            "borrowed, the jars' place"
        );
        assert_eq!(ask(moved(&tree, 14, 16, Some(1))), Ok(()), "a body");
        assert_eq!(
            ask(moved(&tree, 12, 14, Some(1))),
            Ok(()),
            "into a body's hand"
        );
        assert_eq!(ask(moved(&tree, 15, 10, Some(1))), Ok(()), "stays");
        assert_eq!(ask(moved(&tree, 15, 1, None)), Ok(()), "a way out");
        let tag = rules
            .kinds
            .keys()
            .find(|n| plain(n) == "t:tag")
            .expect("the tag's kind")
            .clone();
        let made = vec![entry(
            1,
            id(10),
            Audience::Everyone,
            vec![Change::Create {
                node: id(20),
                kind: Name::new(&tag).expect("a name"),
                pose: pose(10, Some(1)),
                audience: Audience::Everyone,
                fields: BTreeMap::new(),
            }],
        )];
        assert_eq!(refused(ask(made)), Some("child-not-admitted"), "made");
    }

    /// #8928: the rules a running world loads ([`Tree::load`], and the edit checker's town, which holds them alike) hold
    /// every kind by full name and index no plain name, while the shelf names the entry it borrows by its plain name
    /// (field 27). A commit on them judges a thing made into a borrowed place as the write's last check does: the
    /// tray's tags' place takes a tag at both, and the bench's jars' place refuses it at both (the control).
    #[test]
    fn i8928_a_loaded_worlds_commit_judges_a_borrowed_place_as_the_write_does() {
        let kinds = parse_kinds(KINDS).expect("kinds");
        let draft = parse_world(&kinds, WORLD).expect("a world");
        let (tree, loaded) = Tree::load(&draft).expect("loads");
        assert!(
            loaded.plain.is_empty(),
            "a loaded world's rules index no plain name"
        );
        let header = header(id(1), &loaded.kinds).expect("a header");
        let write = Rules::of_kinds(loaded.kinds.clone());
        let tag = loaded
            .kinds
            .keys()
            .find(|n| plain(n) == "t:tag")
            .expect("the tag's kind")
            .clone();
        let jar = loaded
            .kinds
            .keys()
            .find(|n| plain(n) == "t:jar")
            .expect("the jar's kind")
            .clone();
        let made_of = |kind: &str, on: u64, slot: u64| {
            vec![entry(
                tree.to_state().next,
                id(on),
                Audience::Everyone,
                vec![Change::Create {
                    node: id(20),
                    kind: Name::new(kind).expect("a name"),
                    pose: pose(on, Some(slot)),
                    audience: Audience::Everyone,
                    fields: BTreeMap::new(),
                }],
            )]
        };
        let made = |on: u64, slot: u64| made_of(&tag, on, slot);
        let commit = |effects: &[Effect]| {
            let v = Value::Map(BTreeMap::from([
                (1, Value::Bytes(header.hash().to_bytes())),
                (
                    2,
                    Value::Array(effects.iter().map(Effect::to_value).collect()),
                ),
            ]));
            let part = crate::effects::Part::read(&encode(&v).expect("bytes")).expect("a part");
            let (mut fresh, _) = Tree::load(&draft).expect("loads");
            fresh.commit(&header, &part, &loaded)
        };
        assert_eq!(
            commit(&made(13, 2)),
            Ok(()),
            "the shelf's borrowed tags' place, at the commit"
        );
        assert_eq!(
            write.admits_written(&tree, &made(13, 2)),
            Ok(()),
            "and at the write"
        );
        // #8951: a wrong kind in the borrowed place itself is refused at both, as the tray's tags' place refuses a jar.
        assert_eq!(
            refused(commit(&made_of(&jar, 13, 2))),
            Some("child-not-admitted"),
            "a jar in the shelf's borrowed tags' place, at the commit"
        );
        assert_eq!(
            refused(write.admits_written(&tree, &made_of(&jar, 13, 2))),
            Some("child-not-admitted"),
            "and at the write"
        );
        assert_eq!(
            refused(commit(&made(16, 1))),
            Some("child-not-admitted"),
            "the bench's jars' place, at the commit"
        );
        assert_eq!(
            refused(write.admits_written(&tree, &made(16, 1))),
            Some("child-not-admitted"),
            "and at the write"
        );
    }

    /// #9029: a resumed world whose entry changed holds it under two pins with one definition (`worldd`'s `adopt`). The
    /// shelf's borrowed tags' place still takes a tag at the commit, and its jars' place still refuses it; two pins
    /// that define the tray differently are not chosen between, so the tags' place is not found there.
    #[test]
    fn i9029_two_pins_of_one_definition_are_the_entry_a_thing_borrows() {
        let kinds = parse_kinds(KINDS).expect("kinds");
        let draft = parse_world(&kinds, WORLD).expect("a world");
        let (tree, loaded) = Tree::load(&draft).expect("loads");
        // The tray's entry as this build defines it: its first place takes jars alone.
        let (pinned, mut tray) = loaded
            .kinds
            .iter()
            .find(|(n, _)| plain(n) == "t:tray")
            .map(|(n, k)| (n.clone(), k.clone()))
            .expect("the tray");
        tray.slots.insert(1, BTreeSet::from(["t:jar".to_owned()]));
        let tag = loaded
            .kinds
            .keys()
            .find(|n| plain(n) == "t:tag")
            .expect("the tag's kind")
            .clone();
        let made = |on: u64, slot: u64| {
            vec![entry(
                tree.to_state().next,
                id(on),
                Audience::Everyone,
                vec![Change::Create {
                    node: id(20),
                    kind: Name::new(&tag).expect("a name"),
                    pose: pose(on, Some(slot)),
                    audience: Audience::Everyone,
                    fields: BTreeMap::new(),
                }],
            )]
        };
        let commit = |rules: &Rules, effects: &[Effect]| {
            let header = header(id(1), &rules.kinds).expect("a header");
            let v = Value::Map(BTreeMap::from([
                (1, Value::Bytes(header.hash().to_bytes())),
                (
                    2,
                    Value::Array(effects.iter().map(Effect::to_value).collect()),
                ),
            ]));
            let part = crate::effects::Part::read(&encode(&v).expect("bytes")).expect("a part");
            let (mut fresh, _) = Tree::load(&draft).expect("loads");
            fresh.commit(&header, &part, rules)
        };
        let with = |second: Kind| {
            let mut kinds = loaded.kinds.clone();
            kinds.insert(pinned.clone(), tray.clone());
            // The world's pin of the tray, at another revision than the one it loaded under.
            kinds.insert(format!("t:tray@1220{}", "9".repeat(64)), second);
            Rules {
                kinds,
                ..loaded.clone()
            }
        };
        let resumed = with(tray.clone());
        assert_eq!(
            commit(&resumed, &made(13, 2)),
            Ok(()),
            "the borrowed tags' place"
        );
        assert_eq!(
            refused(commit(&resumed, &made(13, 1))),
            Some("child-not-admitted"),
            "the borrowed jars' place"
        );
        let mut other = tray.clone();
        other.slots.remove(&2);
        assert_eq!(
            refused(commit(&with(other.clone()), &made(13, 2))),
            Some("child-not-admitted"),
            "two definitions: none is borrowed"
        );
        // #9050: rules that fixed what lends as built (the tray, before the other pin was added) lend that one's
        // places, whatever definition the other pin holds.
        let lending = |second: Kind| {
            let mut built = Rules {
                kinds: BTreeMap::from([(pinned.clone(), tray.clone())]),
                ..loaded.clone()
            };
            built.kinds.extend(
                loaded
                    .kinds
                    .iter()
                    .filter(|(k, _)| plain(k) != "t:tray")
                    .map(|(k, v)| (k.clone(), v.clone())),
            );
            built.lend_as_built();
            let mut r = with(second);
            r.lends = built.lends;
            r
        };
        assert_eq!(
            commit(&lending(other.clone()), &made(13, 2)),
            Ok(()),
            "two definitions, lent as built: the borrowed tags' place"
        );
        assert_eq!(
            refused(commit(&lending(other), &made(13, 1))),
            Some("child-not-admitted"),
            "lent as built: the borrowed jars' place still refuses a tag"
        );
    }

    /// #8928: a plain name two kinds hold is left out of the index, so neither is found by it; [`Rules::shared`] names
    /// it, for the world to report as it builds its rules. One kind of a plain name is indexed and not named.
    #[test]
    fn i8928_a_plain_name_two_kinds_hold_is_named_not_dropped_silently() {
        let (_, rules) = world();
        assert!(rules.shared().is_empty(), "{:?}", rules.shared());
        let mut kinds = rules.kinds.clone();
        let tray = kinds["t:tray@other"].clone();
        kinds.insert("t:tray@another".to_owned(), tray);
        let two = Rules::of_kinds(kinds);
        assert_eq!(two.shared(), vec!["t:tray"]);
        assert!(!two.plain.contains_key("t:tray"), "not indexed");
        assert!(two.plain.contains_key("t:tag"), "one kind's name is");
    }

    /// What trails behind its hand is the list a page's rule is held to (`apps/web/src/v2-engine/held-trails.test.ts`):
    /// asked of every kind there is.
    #[test]
    fn what_trails_behind_its_hand_is_one_list() {
        let root = concat!(env!("CARGO_MANIFEST_DIR"), "/../../../content/kinds");
        let mut got = std::collections::BTreeSet::new();
        for family in std::fs::read_dir(root).unwrap() {
            let family = family.unwrap().path();
            for f in family
                .is_dir()
                .then(|| std::fs::read_dir(&family).unwrap())
                .into_iter()
                .flatten()
            {
                let f = f.unwrap().path();
                if f.extension().is_none_or(|e| e != "json") {
                    continue;
                }
                let entry =
                    crate::rules::json::parse(&std::fs::read_to_string(&f).unwrap()).unwrap();
                if Sizes::of(&entry).trails() {
                    let kind = entry.get("kind").and_then(|k| k.str()).unwrap();
                    got.insert(kind.to_owned());
                }
            }
        }
        let list = include_str!("../../fixtures/held/trails.json");
        let list = crate::rules::json::parse(list).unwrap();
        let want: std::collections::BTreeSet<String> = (list.arr().unwrap().iter())
            .map(|k| k.str().unwrap().to_owned())
            .collect();
        assert_eq!(got, want);
    }

    /// One hold ahead of the middle, in one hand, on a thing under 0.3 m wide: at half its size it is still so, and a
    /// wide one at half its size is one a wrist turns.
    #[test]
    fn a_thing_trails_by_its_hold_its_hand_and_its_width() {
        let of = |how: &str, wide: i64, grips: &[i64]| {
            let points: Vec<String> = (grips.iter().enumerate())
                .map(|(n, x)| format!(r#""g{n}": {{"role": "grip", "at_mm": [{x}, 50, 0]}}"#))
                .collect();
            let text = format!(
                r#"{{"motion": {{"how": "{how}"}}, "geometry": {{"bounds_mm": [{wide}, 90, 90]}}, "points": {{"rim": {{"role": "contact", "at_mm": [40, 90, 0]}}, {}}}}}"#,
                points.join(", ")
            );
            Sizes::of(&crate::rules::json::parse(&text).unwrap())
        };
        for (how, wide, grips, want) in [
            ("one_hand", 90, &[62][..], true),
            ("one_hand", 90, &[30], true),
            ("one_hand", 90, &[29], false),
            ("one_hand", 90, &[-62], false),
            ("one_hand", 90, &[0], false),
            ("one_hand", 299, &[140], true),
            ("one_hand", 300, &[140], false),
            ("one_hand", 90, &[62, -62], false),
            ("two_hands", 90, &[62], false),
        ] {
            assert_eq!(
                of(how, wide, grips).trails(),
                want,
                "{how} {wide} {grips:?}"
            );
        }
        assert!(of("one_hand", 90, &[62]).scaled(500_000).trails());
        assert!(of("one_hand", 400, &[180]).scaled(500_000).trails());
        assert!(!of("one_hand", 200, &[90]).scaled(2_000_000).trails());
    }

    /// A place that states its room and names no kinds takes what stands in it upright, as it is or turned a quarter;
    /// one that names its kinds takes them whatever their size; one that states no room is not asked.
    #[test]
    fn a_place_has_room_for_what_stands_in_it() {
        let entry = crate::rules::json::parse(
            r#"{"geometry": {"bounds_mm": [900, 800, 500],
                "tops": [{"top_mm": 700, "size_mm": [880, 480], "at_mm": [-10, 0]}]}, "slots": {
              "rest": {"admits": "body", "fits_mm": [10, 10, 10]},
              "shelf": {"admits": "thing", "fits_mm": [400, 300, 200]},
              "hook": {"admits": "thing", "kinds": ["eden:coat"], "fits_mm": [10, 10, 10]},
              "any": {"admits": "thing", "kinds": [], "fits_mm": [50, 60, 70]},
              "open": {"admits": "thing"}}}"#,
        )
        .unwrap();
        let s = Sizes::of(&entry);
        assert_eq!(s.thing, Some([900, 800, 500]));
        assert_eq!(
            s.places,
            BTreeMap::from([(2, [400, 300, 200]), (4, [50, 60, 70])])
        );
        // One placed at half its size has half the room.
        let half = s.clone().scaled(500_000);
        assert_eq!(half.thing, Some([450, 400, 250]));
        assert_eq!(half.places[&2], [200, 150, 100]);
        let [top] = half.tops[..] else {
            panic!("one top: {:?}", half.tops)
        };
        assert_eq!((top.top, top.size, top.at), (350, [440, 240], [-5, 0]));
        let ask = |size, slot| Rules::room_in(&s, size, slot).map_err(|r| r.name);
        let no = Err("child-not-admitted");
        for (size, want) in [
            ([400, 300, 200], Ok(())),
            ([200, 300, 400], Ok(())),
            ([401, 300, 200], no),
            ([300, 300, 300], no),
            ([200, 400, 200], no),
        ] {
            assert_eq!(ask(Some(size), 2), want, "{size:?}");
        }
        for slot in [1, 3, 5, 6] {
            assert_eq!(ask(Some([5_000; 3]), slot), Ok(()), "slot {slot}");
        }
        assert_eq!(ask(None, 2), Ok(()), "a thing that states no size");
    }
}
