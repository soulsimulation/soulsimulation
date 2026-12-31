//! Which thing a Soul means, and whether it is near enough, in sight and free.

use super::*;

/// Every slot argument form `form` takes, as slot `slot` of `on`: what [`tie_of`] reads a restart's seat by.
pub(super) fn seat_args(entry: &Json, form: &str, on: Id, slot: u64) -> skills::form_runner::Args {
    entry
        .get("forms")
        .and_then(|f| f.get(form))
        .and_then(|f| f.get("takes"))
        .and_then(Json::obj)
        .unwrap_or(&[])
        .iter()
        .filter(|(_, t)| t.get("type").and_then(Json::str) == Some("slot"))
        .map(|(k, _)| (k.clone(), skills::form_runner::Arg::Slot(on, slot)))
        .collect()
}

/// The sections of an entry read from the entry itself (`sim`'s areas, rides and vehicles, a stocked container's
/// stock), which the kind format does not read ([`replica::kinds::entry::entry_to_kind`]): [`loaded`] leaves them out.
const BESIDE_THE_KIND: [&str; 4] = ["stock", "areas", "ride", "vehicle"];

/// The entries' amounts as F4 reads them (`Forms::kinds`): each entry without its forms and roles, a timed field left
/// out. An activity's roles are not part of its kind (`Structure::from_entries` leaves them out too): kept, the kind
/// loader refused the whole entry, and a form's `set ... by` on a harvest's basket was refused `field-unknown`. The
/// `closed` section is kept: a field it names declares no audience of its own and takes the section's where the entry
/// becomes a kind (`entry_to_kind`, #6968), so a closed container's count loads and its take's fall of the count is
/// bound against it (#6822: refused for its missing audience, it left the container with no amounts).
pub(crate) fn loaded(kinds: &Json) -> replica::kinds::Kinds {
    loaded_and_left_out(kinds).0
}

/// Each entry of `kinds` this build leaves out of the kinds its acts read their fields from, by its name with the
/// loader's refusal: what its start says of them, for `worldd entries unread` (#9512).
pub fn left_out(kinds: &Json) -> Vec<(String, String)> {
    loaded_and_left_out(kinds).1
}

/// [`loaded`], and each entry left out of it by its name with the loader's refusal, so the world says which it does
/// not know the fields of ([`Acts::pinned`]): left out without a word, the first sign of one was an act refused
/// `field-unknown` (#8267).
pub(super) fn loaded_and_left_out(kinds: &Json) -> (replica::kinds::Kinds, Vec<(String, String)>) {
    let mut loaded = replica::kinds::Kinds::default();
    let mut left_out = Vec::new();
    for (name, entry) in kinds.obj().unwrap_or(&[]) {
        let mut e = entry.clone();
        if let Json::Obj(o) = &mut e {
            o.retain(|(k, _)| k != "forms" && k != "roles");
            // A timed field (a kettle's heat) is not an amount, and the kind format cannot hold its default yet:
            // left out, so the entry's amounts load (#3715).
            if let Some((_, Json::Obj(state))) = o.iter_mut().find(|(k, _)| k == "state") {
                state.retain(|(_, f)| f.get("type").and_then(Json::str) != Some("timed"));
                // Nor a schedule (a stall's open times), which no form reads as an amount (#6369).
                state.retain(|(_, f)| f.get("type").and_then(Json::str) != Some("schedule"));
            }
            // Nor the sections read from the entry itself, beside the kind, which the kind format does not read: a
            // stock (#6369), the areas a Soul stands, sits or lies in, a ride's and a vehicle's (#8267). Without them the
            // entry loads, so a stocked container's take, or a meadow's pick, has its count bound against its fields;
            // with one the loader refused the whole entry and each change of a count was refused `field-unknown`.
            o.retain(|(k, _)| !BESIDE_THE_KIND.contains(&k.as_str()));
        }
        let refused = loaded.refused().len();
        match replica::kinds::entry::entry_to_kind(&e.to_json()) {
            Ok(text) => {
                loaded.load(&[(name.as_str(), text.as_str())]);
            }
            Err(why) => left_out.push((name.clone(), why)),
        }
        for why in &loaded.refused()[refused..] {
            left_out.push((name.clone(), why.to_string()));
        }
    }
    (loaded, left_out)
}

/// The refusal of a thing argument the caller left out whose selector finds nothing (#3914): `form-rules` names the
/// same end `none_selected`.
pub const NONE_SELECTED: &str = "thing.none-selected";

/// What a thing argument's selector found none of, and the next step, in words (#8185): the selector's own kind or
/// kinds by their ids (`kind`, one or a list; none is any thing) and its set (`in`), as `letter: no eden:letter in
/// hand or within 20 m; next: take one, or stand within 20 m of one`. A `here` set over kinds whose entries in
/// `kinds` offer no take (a sink) is said without the hand and the take. One measured from the thing itself
/// (`anchor: this`, a cord's board) says which of the two to bring to the other. `far`: the words of an act refused
/// `out-of-reach` before the selector is told (a far act never shows what a hiding place holds). A `has` field is said
/// as `that holds <field>`. A place of another thing (`of: free_slots`, #8745) is said as the things it is sought on,
/// `with a place free to you`. `unfit`: the thing to put there when places were found that do not take it, and whether
/// others that do are taken; the words then say which of the two it is.
///
/// `nowhere` (#8122): no thing of the selector's kinds is out anywhere in the world ([`Here::has_out`]). The words then
/// never send the asker to stand near one: a step that cannot be done is not offered.
///
/// `off`: the nearest there is within reach across the ground but on another floor ([`off_this_floor`]), which the
/// selector passes over. The words then say so, and where it is: never that there is none near.
///
/// With them, the step they name last as a fact (#10067), where it is to look for a thing of the kinds it names: one to
/// hold, to have near or to put in the thing. It is made of the entry and of which words are said, so it tells nothing
/// they do not; none beside words that say another step, that name no kind, or that seek a place on a thing (any thing
/// of the kind would do for the step, a full one too).
pub(super) fn sought(
    key: &str,
    select: &Json,
    kinds: &Json,
    (far, nowhere): (bool, bool),
    unfit: Option<(Id, bool)>,
    off: Option<&OffFloor>,
) -> (String, Option<Box<replica::intents::NextStep>>) {
    use replica::intents::{FindIn, NextStep};
    let ids: Vec<&str> = match select.get("kind") {
        None => Vec::new(),
        Some(Json::Arr(l)) => l.iter().filter_map(Json::str).collect(),
        Some(k) => k.str().into_iter().collect(),
    };
    let takes = |k: &str| kinds.get(k).is_some_and(puts_in_hand);
    let any = ids.is_empty();
    let (one, some) = if any {
        ("something", "something")
    } else {
        ("one", "one")
    };
    let m = HERE_REACH_MM / 1000;
    let a_place = select.get("of").and_then(Json::str) == Some("free_slots");
    let of_this = select.get("anchor").and_then(Json::str) == Some("this");
    let empty = match unfit {
        Some(_) => "empty a place that takes it",
        None => "empty a place on one",
    };
    let (place, mut next) = match select.get("in").and_then(Json::str) {
        Some("here") if a_place && of_this => (
            format!("within {m} m of it"),
            format!("{empty}, or bring one with a free place within {m} m of it"),
        ),
        Some("here") if a_place => (
            format!("within {m} m"),
            format!("{empty}, or stand within {m} m of one with a free place"),
        ),
        Some("parent") if a_place => (
            "beside it".to_owned(),
            format!("{empty}, or put one with a free place beside it"),
        ),
        Some("held") => ("in hand".to_owned(), format!("take {one} first")),
        // Measured from the thing acted on, not the body: one of the two is brought to the other, never walked to.
        Some("here") if of_this => (
            format!("within {m} m of it"),
            if any || ids.iter().any(|k| takes(k)) {
                format!("bring {one} within {m} m of it")
            } else {
                format!("bring it within {m} m of one")
            },
        ),
        Some("here") if any || ids.iter().any(|k| takes(k)) => (
            format!("in hand or within {m} m"),
            format!("take {one}, or stand within {m} m of {some}"),
        ),
        Some("here") => (
            format!("within {m} m"),
            format!("stand within {m} m of one"),
        ),
        Some("this") => ("in it".to_owned(), format!("put {one} in it first")),
        Some("parent") => ("beside it".to_owned(), format!("put {one} beside it first")),
        _ => ("near".to_owned(), format!("bring {one} near")),
    };
    // `has` (#8585): the field the thing must have, as `into: nothing that holds water in hand or within 20 m`.
    let mut holds = select
        .get("has")
        .and_then(Json::str)
        .map_or_else(String::new, |f| format!(" that holds {f}"));
    match unfit.map(|(t, taken)| (replica::world_model::show(t), taken)) {
        _ if !a_place => {}
        None => holds.push_str(" with a place free to you"),
        Some((t, true)) => holds.push_str(&format!(" with a place free to you that takes {t}")),
        Some((t, false)) => {
            holds.push_str(&format!(" with a place open to you that takes {t}"));
            next = "put it somewhere else, or ask with a thing one of them takes".to_owned();
        }
    }
    let what = ids.join(" or ");
    if let Some(off) = off.filter(|_| !far) {
        let what = if any {
            format!("nothing{holds}")
        } else {
            format!("no {what}{holds}")
        };
        let (it, m, next) = (replica::world_model::show(off.thing), off.metres, off.next);
        if off.carried {
            let words = format!(
                "{key}: {it}, which you carry, is not on this floor or ground; next: {next}"
            );
            return (words, None);
        }
        let words = format!(
            "{key}: {what} {place} on this floor or ground; the nearest, {it}, is {m} m away but not on it; next: {next}"
        );
        return (words, None);
    }
    // A thing sought near, never a place on one (`a_place`): whether a place is free to the asker is another rule.
    if nowhere && !far && !any && !a_place && select.get("in").and_then(Json::str) == Some("here") {
        let words = format!(
            "{key}: no {what}{holds} is out anywhere in this world now, so walking finds none; next: choose another act"
        );
        return (words, None);
    }
    let set = match select.get("in").and_then(Json::str) {
        _ if far || any || a_place => None,
        Some("held") => Some(FindIn::Held),
        Some("here") if !of_this => Some(FindIn::Here),
        Some("this") => Some(FindIn::This),
        _ => None,
    };
    // A kind without the field the thing must have would be found for nothing.
    let has = select.get("has").and_then(Json::str);
    let fits = |k: &&&str| {
        let of = |f: &str| kinds.get(k)?.get("state")?.get(f);
        has.is_none_or(|f| of(f).is_some())
    };
    let step = set
        .and_then(|set| NextStep::find(ids.iter().filter(fits).copied(), set))
        .map(Box::new);
    let words = match (far, any) {
        (false, true) => format!("{key}: nothing{holds} {place}; next: {next}"),
        (false, false) => format!("{key}: no {what}{holds} {place}; next: {next}"),
        (true, true) => format!(
            "{key}: any thing{holds} {place} is told only within reach; next: walk to it, then ask again"
        ),
        (true, false) => format!(
            "{key}: {what}{holds} {place} is told only within reach; next: walk to it, then ask again"
        ),
    };
    (words, step)
}

/// Whether kind entry `entry` has a form that puts the thing itself in the actor's hand.
fn puts_in_hand(entry: &Json) -> bool {
    let is = |e: &Json, k: &str, v: &str| e.get(k).and_then(Json::str) == Some(v);
    let into_hand = |e: &Json| {
        is(e, "change", "reparent") && is(e, "what", "this") && is(e, "into", "actor_hand")
    };
    let forms = entry.get("forms").and_then(Json::obj).unwrap_or(&[]);
    forms.iter().any(|(_, f)| {
        let effects = f.get("effects").and_then(Json::arr).unwrap_or(&[]);
        effects.iter().any(into_hand)
    })
}

/// How far from the anchor a thing `here` may be, mm: today's reach for a thing a form uses nearby (a tap for a
/// kettle, `TAP_REACH` in today's tea).
pub const HERE_REACH_MM: i64 = 20_000;

/// A node of [`Here`]: its place, and whether it lies in the open: in no closed container and in nothing that is shown to
/// some alone.
pub(super) type InCell = (replica::tree::Handle, Vec3, bool);

/// Every node with a place in the zone's frame, by square cell of [`HERE_REACH_MM`] across x and z, with that place:
/// the set a `here` selector reads ([`ranked_things`]). A thing within the reach of an anchor lies in the anchor's
/// cell or one of its eight neighbours, so a selector reads those nine cells, not every node of the tree (an even load
/// at 1,000 Souls spent up to 0.7 s of a tick reading every node's place, once per form start, #5202's follow-up).
/// Built from the tree as it stands at the first `here` selector of a batch of starts and kept for the batch
/// ([`Acts::hold_sight`]): a start reads the tree and never changes it, and between the batch's starts the world
/// writes only entries that change no node. Cells are a [`BTreeMap`], read by key only; the ranked list is sorted by a
/// total order, so the order a cell keeps its nodes in reaches nothing.
pub(crate) struct Here {
    pub(super) cells: BTreeMap<(i64, i64), Vec<InCell>>,
    /// #8122: the kinds, by plain name and by entry, of the nodes with a place that a `here` selector could name
    /// ([`named_here`]: seen by everyone, no body, no named place) and that lie in no closed container: what is out in
    /// the world at all, wherever. Gathered on the walk that fills the cells, so a refusal that found none near reads
    /// whether walking could find one without a second walk of the tree. A thing kept from anyone (a private
    /// audience, a closed container) is left out, as the selector leaves it out: whether one exists changes no word.
    pub(super) out: BTreeSet<String>,
    /// Of a kind not in `out` when the walk came by it, by the same names: what is as open, but in or on a thing that
    /// is not everyone's (a public letter in a room shown to one Soul). Out for those who may be told of it alone.
    pub(super) kept: BTreeMap<String, Vec<Id>>,
}

impl Here {
    /// The places of every node of `tree` that has one, by cell, at world time `now`: each where [`node_where`] has it
    /// (#9048: one in a seat that runs, or under one, where the seat's run has it, not at the seat's still point; #9075:
    /// one on a course of its own, a punt rowed out or a balloon aloft, or on a thing that is, where its course has it,
    /// not where it was placed). The step is read once, at the node in the running seat or on the course, as the whole
    /// of its step from where the tree has it (a course above it and a seat's run both), and carried down to all under
    /// it, as `node_where` moves them (neither a course nor a run turns its node): one tree walk, and a step read only
    /// where a node sits in a slot that runs or has a course.
    pub(crate) fn of(tree: &Tree, kinds: &Json, now: Micros) -> Self {
        let mut cells: BTreeMap<(i64, i64), Vec<InCell>> = BTreeMap::new();
        let mut out = BTreeSet::new();
        let mut kept: BTreeMap<String, Vec<Id>> = BTreeMap::new();
        // The kinds whose entry, or the rule kept for one with none, closes what they hold, read once: a look-up in the
        // entries is a scan of them.
        let closes: BTreeSet<String> = kinds
            .obj()
            .unwrap_or(&[])
            .iter()
            .filter(|(_, e)| e.get("closed").is_some())
            .map(|(k, _)| k.clone())
            .chain(crate::closed::kept::closed(|k| kinds.get(k).is_some()))
            .collect();
        let mut stack = vec![(tree.root(), Vec3::ZERO, (false, false))];
        while let Some((h, above, (shut, private))) = stack.pop() {
            let Some(n) = tree.node(h) else { continue };
            let still = world_at(tree, n.id());
            let runs = |parent, slot| {
                sim::setdown::slot_course(
                    tree,
                    replica::pose::Frame {
                        node: parent,
                        slot: Some(slot),
                    },
                )
                .is_some()
            };
            let steps = n.fields().contains_key(&replica::schedule::F_COURSE)
                || replica::roam::has_walk(n.fields())
                || matches!((n.parent(), n.slot()), (Some(p), Some(s)) if runs(p, s));
            let step = match still {
                Some(at) if steps => node_where(tree, kinds, n.id(), now)
                    .and_then(|w| w.minus(at).ok())
                    .unwrap_or(above),
                _ => above,
            };
            let (kind, entry) = (plain(n.kind()), entry_of(&n));
            let entry = entry.split_once('@').map_or(entry, |(p, _)| p);
            let closed = closes.contains(kind);
            let below = tree.children(h).unwrap_or(&[]).iter();
            let of_some = n.audience() != replica::world_model::Audience::Everyone;
            let within = (shut || closed, private || of_some);
            stack.extend(below.map(|c| (*c, step, within)));
            if let Some(p) = still.and_then(|p| p.plus(step).ok()) {
                let open = !shut && !private;
                cells.entry(Self::cell(p)).or_default().push((h, p, open));
                // Asked of a node only while its kind is not yet known to be out: a kind's first open thing settles it.
                let new = [kind, entry].iter().any(|k| !out.contains(*k));
                if !shut && new && named_here(tree, &n) {
                    if private {
                        for k in BTreeSet::from([kind, entry]) {
                            kept.entry(k.to_owned()).or_default().push(n.id());
                        }
                    } else {
                        out.extend([kind.to_owned(), entry.to_owned()]);
                    }
                }
            }
        }
        Self { cells, out, kept }
    }

    /// Whether a thing of one of `kinds` is out in the world, wherever: in no closed container, and in no place kept from
    /// the asker, who is told of what `told` says.
    pub(super) fn has_out(&self, kinds: &[&str], told: &dyn Fn(Id) -> bool) -> bool {
        let kept = |k: &&str| {
            self.kept
                .get(*k)
                .is_some_and(|l| l.iter().any(|i| told(*i)))
        };
        kinds.iter().any(|k| self.out.contains(*k) || kept(k))
    }

    /// The thing of one of `kinds` that is out in the open nearest to `at`, however far, of those that `may` (the asker
    /// may use it), and how far it is, whole metres (#11935). Ties by thing. A walk over every node: asked only for the
    /// words of a refusal.
    pub(super) fn nearest(
        &self,
        tree: &Tree,
        kinds: &[&str],
        at: Vec3,
        may: &dyn Fn(Id) -> bool,
    ) -> Option<(Id, i64)> {
        if !kinds.iter().any(|k| self.out.contains(*k)) {
            return None;
        }
        let of_kind = |n: &replica::tree::NodeRef<'_>| {
            let entry = entry_of(n);
            let entry = entry.split_once('@').map_or(entry, |(p, _)| p);
            kinds.iter().any(|k| *k == plain(n.kind()) || *k == entry)
        };
        let gap = |p: Vec3| {
            let d = |u: i64, v: i64| i128::from(u - v) * i128::from(u - v);
            d(at.x, p.x) + d(at.y, p.y) + d(at.z, p.z)
        };
        let (d2, id) = (self.cells.values().flatten())
            .filter(|(_, _, open)| *open)
            .filter_map(|(h, p, _)| Some((tree.node(*h)?, *p)))
            .filter(|(n, _)| of_kind(n) && named_here(tree, n) && may(n.id()))
            .map(|(n, p)| (gap(p), n.id()))
            .min()?;
        Some((id, i64::try_from((d2.isqrt() + 500_000) / 1_000_000).ok()?))
    }

    pub(super) fn cell(p: Vec3) -> (i64, i64) {
        let side = HERE_REACH_MM * 1_000;
        (p.x.div_euclid(side), p.z.div_euclid(side))
    }

    /// Every node in the cell of `at` and its eight neighbours, with its place: a superset of those within
    /// [`HERE_REACH_MM`] of `at` across x and z.
    pub(super) fn near(&self, at: Vec3) -> impl Iterator<Item = &InCell> {
        let (x, z) = Self::cell(at);
        (-1..=1)
            .flat_map(move |i| (-1..=1).map(move |j| Some((x.checked_add(i)?, z.checked_add(j)?))))
            .flatten()
            .filter_map(|c| self.cells.get(&c))
            .flatten()
    }
}

/// Whether a selector over what is near (`in: here`) may name node `n` at all, wherever it is and whoever asks (#8122):
/// everyone may see it, it is no body, and no named place or room. The one rule for [`ranked_things`], which picks among
/// such nodes, and for [`Here::has_out`], which says whether any of a kind is out in the world: the two cannot differ,
/// so a refusal's words never turn on a thing the asker may not see.
fn named_here(tree: &Tree, n: &replica::tree::NodeRef<'_>) -> bool {
    n.audience() == replica::world_model::Audience::Everyone && a_thing_here(tree, n)
}

/// [`named_here`] but for who may see it.
fn a_thing_here(tree: &Tree, n: &replica::tree::NodeRef<'_>) -> bool {
    replica::arrival::middle(n.fields()).is_none()
        && !tree
            .links_at(n.id())
            .iter()
            .any(|e| plain(tree.ty(e)) == "souls:body-of")
}

/// Whether `node` is a body (a Soul's, or of a body's kind) and form `form` of its `entry` changes it: any effect but a
/// thing handed on, which leaves the body it is asked at as it was.
pub(super) fn writes_on_a_body(tree: &Tree, node: Id, entry: &Json, form: &str) -> bool {
    let is_body = entry.get("owner").and_then(Json::str) == Some("family")
        || (tree.links_at(node).iter()).any(|e| plain(tree.ty(e)) == "souls:body-of");
    let effects = entry
        .get("forms")
        .and_then(|f| f.get(form)?.get("effects")?.arr())
        .unwrap_or(&[]);
    is_body
        && effects
            .iter()
            .any(|e| e.get("change").and_then(Json::str) != Some("reparent"))
}

/// How near a body stands to a thing to be within a form's reach of it, mm, beyond the thing's own half size.
const NEAR_MM: i64 = 1_500;

/// The distance [`Acts::offering`] gives a thing in the asker's own hand: before every other.
pub(crate) const IN_HAND: i128 = -1;

/// Whether the form `f` of an entry needs its own thing in the actor's hand (`held_by_actor`, naming no other thing).
pub(super) fn needs_itself_in_hand(f: &Json) -> bool {
    f.get("needs").and_then(Json::arr).is_some_and(|needs| {
        needs.iter().any(|n| {
            n.get("need").and_then(Json::str) == Some("held_by_actor") && n.get("thing").is_none()
        })
    })
}

/// A node's place in the zone's frame, µm: its position from its slot's point ([`slot_at`]), carried up the tree
/// through each parent's place, turns included.
pub(crate) fn world_at(tree: &Tree, node: Id) -> Option<Vec3> {
    world_when(tree, node, None)
}

/// [`world_at`] at world time `now` when given (#9049): each node on a course of its own on the way up (a punt rowed
/// out, a balloon aloft) where its course has it then ([`replica::schedule::course::place_at`]), not where it was
/// placed.
pub(crate) fn world_when(tree: &Tree, node: Id, now: Option<Micros>) -> Option<Vec3> {
    let n = tree.node(tree.handle(node)?)?;
    let at = n
        .place()
        .map_or(Vec3::ZERO, |p| placed_at(&n, p.position, now));
    let at = match slot_at(tree, &n) {
        Some(s) => at.plus(s).ok()?,
        None => at,
    };
    carried_when(tree, n.parent(), at, now)
}

/// Where node `n`, placed at `placed` in its parent's frame, is at world time `now` (#9049): where its course has it, if
/// it has one; else, or with no time, where it was placed. #10179: one the world moves by itself where its walk has it.
fn placed_at(n: &replica::tree::NodeRef<'_>, placed: Vec3, now: Option<Micros>) -> Vec3 {
    match now {
        Some(t) if replica::roam::has_walk(n.fields()) => {
            replica::roam::place_at(n.fields(), placed, t)
        }
        Some(t) => replica::schedule::course::place_at(n.fields(), placed, t).0,
        None => placed,
    }
}

/// Where body `body`, its controller pose `pose`, is in the zone's frame at world time `now` (#8971): one in a slot by
/// the served reach's own answer ([`sim::reach::body_now`]: where its slot is now, a rider where its seat's run has
/// it, not where its seat started, #8917), carried up the tree; any other at its pose carried up from its frame, else
/// where the tree has it ([`world_at`]). What intake measures a body from ([`body_measured`]): its reach
/// ([`within_reach`]), a selector's `me`, a seat's anchor and the hand step's reach before any walk
/// (`needs::hand_reach`).
pub(crate) fn body_where(
    tree: &Tree,
    kinds: &Json,
    body: Id,
    pose: Option<&replica::pose::Pose>,
    now: Micros,
) -> Option<Vec3> {
    if let Some(pose) = pose.filter(|p| p.support == replica::pose::Support::Slot) {
        let within = tree
            .node(tree.handle(pose.frame.node)?)
            .and_then(|n| entry_in(kinds, tree, &n));
        let points = |thing, slot| crate::edit_places::point_of(tree, kinds, thing, slot);
        let found = sim::reach::body_now(tree, pose, within.as_deref(), (&points, now), |n, p| {
            Some((n, carried_when(tree, Some(n), p, Some(now))?))
        });
        if let Some((_, at)) = found {
            return Some(at);
        }
    }
    pose.and_then(|p| carried_when(tree, Some(p.frame.node), p.position, Some(now)))
        .or_else(|| world_when(tree, body, Some(now)))
}

/// Where node `node`, an act's target, is in the zone's frame at world time `now` (#8990): one in a seat that runs about
/// its thing (another rider, a thing in a cabin's slot) where its run has it, read as [`body_where`] reads a body in a
/// slot ([`sim::reach::body_now`]), not at its slot's still point; any other where the tree has it ([`world_at`]).
/// What intake measures a target from: its reach ([`within_reach`]) and a selector's `this` anchor.
///
/// #9005: so is one further down, under the nearest node above it that sits in a seat that runs (a thing in a rider's
/// hand, one resting on a thing in a cabin's slot): where the tree has it, moved as that seat's run moves the one in
/// it. A seat's run moves its slot's point and never turns it (`sim::setdown`'s slot now is a point, the run's table
/// gives no turn), so what is under the one in the seat moves with it by the same step. A node with no parent (the
/// zone's root) is where the tree has it.
pub(crate) fn node_where(tree: &Tree, kinds: &Json, node: Id, now: Micros) -> Option<Vec3> {
    let still = world_when(tree, node, Some(now))?;
    let mut up = node;
    for _ in 0..64 {
        let n = tree.node(tree.handle(up)?)?;
        let Some(parent) = n.parent() else {
            return Some(still);
        };
        let frame = replica::pose::Frame {
            node: parent,
            slot: n.slot(),
        };
        if frame.slot.is_some() && sim::setdown::slot_course(tree, frame).is_some() {
            let place = n.place()?;
            let pose = replica::pose::Pose {
                frame,
                position: place.position,
                orientation: place.orientation,
                support: replica::pose::Support::Slot,
            };
            let moving = body_where(tree, kinds, up, Some(&pose), now)?;
            let seated = if up == node {
                still
            } else {
                world_when(tree, up, Some(now))?
            };
            return still.plus(moving.minus(seated).ok()?).ok();
        }
        up = parent;
    }
    None
}

/// #9048: how far node `node` is from where the tree has it ([`world_at`]) at world time `now`, in the zone's frame:
/// the step its running seat's run has moved it, or the one above it in a seat that runs ([`node_where`]). Zero for any
/// other node.
pub(crate) fn running_step(tree: &Tree, kinds: &Json, node: Id, now: Micros) -> Option<Vec3> {
    node_where(tree, kinds, node, now)?
        .minus(world_at(tree, node)?)
        .ok()
}

/// A step `step` in the zone's frame as seen in node `frame`'s frame: turned back by every turn above it, `frame`'s own
/// place's included, as [`carried`] turns a point of `frame`'s frame into the zone's (a seat's run moves a point and
/// never turns it, so a place moved by it is its still place plus this). Only the turns are composed: a slot its parent
/// gives no point for (a body in a seat that runs, a carried load) moves nothing and turns nothing.
pub(super) fn step_in(tree: &Tree, frame: Id, step: Vec3) -> Option<Vec3> {
    if step == Vec3::ZERO {
        return Some(step);
    }
    let mut turns = Vec::new();
    let mut up = Some(frame);
    for _ in 0..64 {
        let Some(at) = up else { break };
        let n = tree.node(tree.handle(at)?)?;
        if let Some(place) = n.place() {
            turns.push(place.orientation);
        }
        up = n.parent();
    }
    if up.is_some() {
        return None;
    }
    turns
        .iter()
        .rev()
        .try_fold(step, |v, turn| turn.unrotate(v).ok())
}

/// Where intake measures body `body` from, in the zone's frame: one the tree holds in a slot at `body_at` ([`body_where`],
/// where its slot is now: a rider where its seat's run has it, #8971), not the tree's still point of its slot; any
/// other where the tree has it, else at `body_at` (a body that is no node of the tree).
///
/// #9075: so is one on a thing on a course of its own (standing on a deck under way), at `body_at`, which
/// [`body_where`] reads at the act's time, not where the tree has the deck placed.
pub(crate) fn body_measured(tree: &Tree, body: Id, body_at: Option<Vec3>) -> Option<Vec3> {
    let in_slot = tree
        .handle(body)
        .and_then(|h| tree.node(h))
        .is_some_and(|n| n.slot().is_some());
    match in_slot || on_course(tree, body) {
        true => body_at.or_else(|| world_at(tree, body)),
        false => world_at(tree, body).or(body_at),
    }
}

/// #9075: whether node `node`, or a node above it, has a course of its own (`F_COURSE`: a punt rowed out, a balloon
/// aloft), so that where it is now is read at a time ([`world_when`]).
pub(crate) fn on_course(tree: &Tree, node: Id) -> bool {
    let mut up = Some(node);
    for _ in 0..64 {
        let Some(n) = up.and_then(|id| tree.node(tree.handle(id)?)) else {
            return false;
        };
        if n.fields().contains_key(&replica::schedule::F_COURSE) {
            return true;
        }
        up = n.parent();
    }
    false
}

/// #9075: the nearest node at or above `node` with a course of its own that is under way at world time `now`: not at rest
/// at one of its stops with a crossing's time of it left ([`sim::slots::Slots::rests_on_course`], as boarding asks of a home);
/// for one the slots do not move, whether its course has it moving.
pub(crate) fn under_way(
    tree: &Tree,
    slots: Option<&sim::slots::Slots>,
    node: Id,
    now: Micros,
) -> Option<Id> {
    let mut up = Some(node);
    for _ in 0..64 {
        let n = up.and_then(|id| tree.node(tree.handle(id)?))?;
        if n.fields().contains_key(&replica::schedule::F_COURSE)
            && let Some(p) = n.place()
        {
            let rests = slots
                .and_then(|s| s.rests_on_course(n.id(), now))
                .unwrap_or_else(|| {
                    replica::schedule::course::place_at(n.fields(), p.position, now).1 == Vec3::ZERO
                });
            if !rests {
                return Some(n.id());
            }
        }
        up = n.parent();
    }
    None
}

/// #9075: when node `node`, on a thing under way on its own course ([`under_way`]), next rests at a stop, world µs and
/// the whole seconds until then (`None` inside: never long enough to board): `None` when it is not under way (then it is
/// walked to).
pub(super) fn away_back(
    tree: &Tree,
    bodies: Option<&crate::bodies::Bodies>,
    node: Id,
    now: Micros,
) -> Option<Option<(Micros, Micros)>> {
    let slots = &bodies?.slots;
    let carrier = under_way(tree, Some(slots), node, now)?;
    Some(slots.next_rest(carrier, now))
}

/// #9075: the refusal of an act that would walk a body toward thing `carrier`, under way (#3603): when it next rests at
/// a stop long enough to board, and the wait until then as its next step (#9480); one that never does is said so, with
/// another way. One that goes from stop to stop says the stop nearest to who asks, at `from`, and when it stands there
/// (#10182).
pub(super) fn under_way_refusal(
    bodies: Option<&Bodies>,
    carrier: Id,
    now: Micros,
    from: Option<Vec3>,
) -> Told {
    if let (Some(b), Some(from)) = (bodies.filter(|b| b.slots.has_stops(carrier)), from)
        && let Err(e) = (b.slots).boardable_from(carrier, now, from, b.paces().walk())
    {
        return e;
    }
    let slots = bodies.map(|b| &b.slots);
    let rest = slots.and_then(|s| s.next_rest(carrier, now));
    let back = rest.map_or_else(
        || "; it never rests at a stop long enough to board; next: choose a place or thing not on it".to_owned(),
        |(_, s)| format!("; at rest at a stop in {s} s"),
    );
    let on = replica::world_model::show(carrier);
    let words = format!("{on} is under way{back}");
    sim::slots::wait_told("boarding-frame-away", words, rest.map(|(_, s)| s))
}

/// A position in node `frame`'s frame carried into the zone's: through each node's place up the tree, turns included,
/// and the point of each slot a node stands in ([`slot_at`]) (a seated body's controller pose is in its seat's frame).
pub(super) fn carried(tree: &Tree, frame: Option<Id>, local: Vec3) -> Option<Vec3> {
    carried_when(tree, frame, local, None)
}

/// [`carried`], each node on the way up placed where it is at world time `now` when given ([`placed_at`], #9049).
pub(super) fn carried_when(
    tree: &Tree,
    frame: Option<Id>,
    local: Vec3,
    now: Option<Micros>,
) -> Option<Vec3> {
    let mut at = local;
    let mut up = frame;
    for _ in 0..64 {
        let Some(p) = up else { return Some(at) };
        let pn = tree.node(tree.handle(p)?)?;
        if let Some(pp) = pn.place() {
            let to = placed_at(&pn, pp.position, now);
            at = pp.orientation.rotate(at).ok()?.plus(to).ok()?;
        }
        if let Some(s) = slot_at(tree, &pn) {
            at = at.plus(s).ok()?;
        }
        up = pn.parent();
    }
    None
}

/// The point, in its parent's frame, of the slot node `n` stands in (`F_SLOTS`, as [`xform_to`] carries it): a thing
/// in a slot stands from its slot's point, and a thing a form makes or puts into one stands at its zero (#4120).
/// `None` outside a slot, or in one its parent gives no point (a hand).
pub(super) fn slot_at(tree: &Tree, n: &replica::tree::NodeRef<'_>) -> Option<Vec3> {
    sim::ground::scene::slot_point(tree, tree.handle(n.parent()?)?, n.slot()?)
}

/// Point `p` of node `n`'s frame in its parent's frame, with the parent: turned and moved by its place, from its
/// slot's point ([`slot_at`]).
pub(super) fn up_one(tree: &Tree, n: &replica::tree::NodeRef<'_>, p: Vec3) -> Option<(Id, Vec3)> {
    let place = n.place()?;
    let at = place
        .orientation
        .rotate(p)
        .ok()?
        .plus(place.position)
        .ok()?;
    let at = match slot_at(tree, n) {
        Some(s) => at.plus(s).ok()?,
        None => at,
    };
    Some((n.parent()?, at))
}

/// Whether `body` stands within a form's reach of `node`: within its half size (its entry's bounds), [`NEAR_MM`] and
/// `more` (µm, how much further than a standard body it reaches, #6521), across x and z, in the zone's frame
/// (the body where [`body_measured`] has it, the node at `node_at` when given, [`node_where`], else where the tree has
/// it).
pub(crate) fn within_reach(
    tree: &Tree,
    entry: &Json,
    body: Id,
    (body_at, node_at): (Option<Vec3>, Option<Vec3>),
    node: Id,
    more: i64,
) -> bool {
    let n = node_at.or_else(|| world_at(tree, node));
    let (Some(b), Some(n)) = (body_measured(tree, body, body_at), n) else {
        return false;
    };
    reach_between(entry, b, n, more)
}

/// How far `body` is from `node` and the reach, µm, as [`within_reach`] measures them, for a refusal's words (#8971).
pub(crate) fn reach_gap_of(
    tree: &Tree,
    entry: &Json,
    body: Id,
    (body_at, node_at): (Option<Vec3>, Option<Vec3>),
    node: Id,
    more: i64,
) -> Option<(i64, i64)> {
    let n = node_at.or_else(|| world_at(tree, node))?;
    let b = body_measured(tree, body, body_at)?;
    let (gap, reach) = reach_measured(entry, b, n, more);
    Some((i64::try_from(gap).ok()?, i64::try_from(reach).ok()?))
}

/// How far a form's reach goes beyond a thing's edge, µm: [`NEAR_MM`] and `more`, how much further than a standard
/// body this one reaches (#6521). A set-down's reach is this one too (#8798).
pub(crate) fn reach_um(more: i64) -> i64 {
    NEAR_MM * 1_000 + more.max(0)
}

/// Whether a body at `b` is within a form's reach of a thing of entry `entry` at `n` (both in the zone's frame): its
/// half size and [`NEAR_MM`], and `more` (µm, how much further than a standard body it reaches), across x and z.
pub(super) fn reach_between(entry: &Json, b: Vec3, n: Vec3, more: i64) -> bool {
    let (gap, reach) = reach_measured(entry, b, n, more);
    gap <= reach
}

/// Half the longer side across the floor of a thing of entry `entry`, µm: 0 when it gives no bounds.
pub(super) fn half_um(entry: &Json) -> i64 {
    let half = entry
        .get("geometry")
        .and_then(|g| g.get("bounds_mm"))
        .and_then(Json::arr)
        .map_or(0, |b| {
            [b.first(), b.get(2)]
                .into_iter()
                .flatten()
                .filter_map(|v| match v {
                    Json::Int(n) => i64::try_from(*n).ok(),
                    _ => None,
                })
                .max()
                .unwrap_or(0)
                / 2
        });
    half * 1_000
}

/// What [`reach_between`] compares, µm: how far across x and z `b` is from `n`, rounded up, and the reach.
pub(super) fn reach_measured(entry: &Json, b: Vec3, n: Vec3, more: i64) -> (i128, i128) {
    let reach = i128::from(half_um(entry)) + i128::from(reach_um(more));
    let d = |u: i64, v: i64| i128::from(u - v) * i128::from(u - v);
    let square = d(b.x, n.x) + d(b.z, n.z);
    let down = square.isqrt();
    (down + i128::from(down * down < square), reach)
}

/// Why a thing a form puts into a place is too far from where it is put, in the move check's words (#8744, as #8530):
/// the gap measured and the reach it was compared with (µm), and the next step. The body puts it there from its stand
/// point: `stand` says where that is when the body can walk there now, or why not.
pub(super) fn too_far_to_put(
    key: &str,
    thing: Id,
    (gap, reach): (i128, i128),
    stand: Result<[i64; 2], Option<sim::moves::NoStand>>,
) -> String {
    use sim::moves::NoStand;
    let next = match stand {
        Ok([x, z]) => format!(
            "; next: bring it nearer, then stand at ({}, {}) mm and ask again",
            x / 1000,
            z / 1000
        ),
        Err(Some(NoStand::InSlot)) => "; next: rise, bring it nearer, then ask again".to_owned(),
        Err(Some(NoStand::Riding)) => sim::moves::RIDING_NEXT.to_owned(),
        Err(Some(NoStand::NoPlace)) => "; no place a body may stand is there".to_owned(),
        Err(Some(NoStand::NotJoined)) => {
            "; where it is put is not joined on foot to where the body stands".to_owned()
        }
        Err(None) => "; next: bring it nearer, then ask again".to_owned(),
    };
    format!(
        "{key}: {} mm to {} from where it is put, reach {} mm{next}",
        (gap + 999) / 1000,
        replica::world_model::show(thing),
        reach / 1000
    )
}

/// [`too_far_to_put`] for a place on another thing, `on`, the first the act's selector ranks, none being near enough
/// to `thing` (#8799).
pub(super) fn place_too_far(key: &str, thing: Id, on: Id, (gap, reach): (i128, i128)) -> String {
    let show = replica::world_model::show;
    let reach = reach / 1000;
    format!(
        "{key}: {} mm to {} from where a body puts things on {}, reach {reach} mm; next: bring the two nearer, until \
         that is {reach} mm or less, then ask again",
        (gap + 999) / 1000,
        show(thing),
        show(on)
    )
}

/// Whether `thing` is in the hand of a body other than `body`.
pub(super) fn in_anothers_hand(tree: &Tree, bodies: Option<&Bodies>, thing: Id, body: Id) -> bool {
    let at = tree.handle(thing).and_then(|h| tree.node(h)).and_then(|n| {
        Some(replica::pose::Frame {
            node: n.parent()?,
            slot: n.slot(),
        })
    });
    bodies.zip(at).is_some_and(|(b, at)| {
        sim::slots::hands::holder_other_than(&b.runner.controller, at, body).is_some()
    })
}

/// [`too_far_to_put`] for a thing in another body's hand, which the asker cannot bring nearer (#8744). The holder is not
/// named: the asker may not perceive them.
pub(super) fn held_too_far_to_put(key: &str, thing: Id) -> String {
    format!(
        "{key}: somebody holds {}, too far from where it is put; next: wait until they put it down, or name another, \
         then ask again",
        replica::world_model::show(thing)
    )
}

/// Binds a `thing` argument the caller left out by its `select` (E2's closed list, the entry format's `select`;
/// `form-rules`' `selectThing` reads it the same way, #3914). `Ok(Some(thing))` binds it, `Ok(None)` finds nothing
/// that qualifies, and `Err(())` is a selector this does not read (the argument stays missing).
///
/// - **The set** (`in`): `this` the children of the act's node; `here` every thing within [`HERE_REACH_MM`] of the
///   anchor across x and z, what the body holds included, in the same building or on the same ground as the act's
///   node when both say (#3715: the kettle fills at the nearest sink in its own building), and never one inside a
///   closed container, nor what the body or the act's node stands in, nor a named place or room (#7395); `parent`
///   those of the act's node's parent; `held` what the body holds (#7638). Never the act's node, the actor's body, a
///   body (a node linked `souls:body-of`) or a node of a private audience; with `kind`, only things of that kind or
///   entry, or of one of a list of them; with `has`, only things whose entry declares a state field of that name (#8585).
/// - **The order**: by squared distance in the zone's frame (x, y and z) from the `anchor` (`me` the body, `this`
///   the act's node), `nearest` first or `furthest` first, ties by id; a thing with no place goes after every placed
///   one, by id.
/// - **The rank**: 1, 2, ... or `last`. Too few is nothing.
#[cfg(test)]
pub(crate) fn select_thing(
    tree: &Tree,
    kinds: &Json,
    near: &OnceLock<Here>,
    select: &Json,
    node: Id,
    body: Id,
    body_at: Option<Vec3>,
) -> Result<Option<Id>, ()> {
    let all = |_: Id| false;
    select_thing_at(
        tree,
        kinds,
        near,
        select,
        node,
        body,
        (body_at, None),
        0,
        &all,
    )
}

/// [`select_thing`] with the act's node at `node_at` when given ([`node_where`], #8990): a `this` anchor in a seat that
/// runs is where its run has it; each candidate where it is at world time `now` (#9048), but those `left_out`.
#[allow(clippy::too_many_arguments)]
fn select_thing_at(
    tree: &Tree,
    kinds: &Json,
    near: &OnceLock<Here>,
    select: &Json,
    node: Id,
    body: Id,
    at: (Option<Vec3>, Option<Vec3>),
    now: Micros,
    left_out: &dyn Fn(Id) -> bool,
) -> Result<Option<Id>, ()> {
    if select.get("of").and_then(Json::str) != Some("things") {
        return Err(());
    }
    let (ranked, rank) = ranked_things_at(tree, kinds, near, select, node, body, at, now)?;
    let ids = ranked.iter().map(|(_, id)| *id);
    Ok(match rank {
        // (asked one by one, up to the one it takes)
        Some(r) => ids.filter(|id| !left_out(*id)).nth(r - 1),
        None => ids.rev().find(|id| !left_out(*id)),
    })
}

/// The thing argument `key` of form `f` takes when the asker leaves it out ([`select_thing_at`]). Where the form moves
/// the thing or an amount of it, one that is private to somebody else is passed over, as a place on one is. With
/// `anothers`, one that the asker sees is picked when there is no other, so the act is refused by whose it is.
pub(crate) fn thing_to_use(
    (tree, Entries { kinds, closed }, out): (&Tree, Entries<'_>, &[Effect]),
    near: &OnceLock<Here>,
    (f, key, select): (&Json, &str, &Json),
    (node, body): (Id, Id),
    at: (Option<Vec3>, Option<Vec3>),
    now: Micros,
    anothers: bool,
) -> Result<Option<Id>, ()> {
    let soul = soul_of(tree, body);
    let moves = sim::forms::touch::moves(f, key);
    // (what is in the hand is there to be let go of; whether it may be used up is asked as the act starts)
    let theirs = |id: Id| {
        moves
            && !replica::who_may::in_hand(tree, id, body)
            && replica::who_may::kept_from(tree, id, (soul, body)).is_some()
    };
    let pick = |left_out: &dyn Fn(Id) -> bool| {
        select_thing_at(tree, kinds, near, select, node, body, at, now, left_out)
    };
    match pick(&theirs)? {
        None if moves && anothers => {
            pick(&|id| !theirs(id) || closed.sight((tree, out), id, soul) != InView::Shown)
        }
        found => Ok(found),
    }
}

/// Whether `p` is within [`HERE_REACH_MM`] of `a`, across x and z.
pub(super) fn within_here(a: Vec3, p: Vec3) -> bool {
    let d = |u: i64, v: i64| i128::from(u - v) * i128::from(u - v);
    let reach = i128::from(HERE_REACH_MM * 1_000);
    d(a.x, p.x) + d(a.z, p.z) <= reach * reach
}

/// Why a thing is not one a selector may pick ([`Pickable::takes`]).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum NotOne {
    /// Not in the set `in` names: not in this thing, not in the hand, not beside it; or never one of what is near (a
    /// body, a room, the act's own thing, a thing in a closed container).
    Elsewhere,
    /// Near by its sort, but too far off.
    Far,
    /// Near enough across x and z, but not on the floor or ground the act's own thing is on.
    OtherFloor,
    /// Of another kind than the selector's.
    Kind,
    /// It has no field of the selector's `has`.
    Field,
}

/// The things a selector may pick, by its `in`, `kind` and `has` ([`select_thing`] says each): one test, asked of what the
/// world picks among ([`ranked_things_at`]) and of a thing the asker names ([`named_right`]), so the two differ only
/// where `told` says so.
struct Pickable<'a> {
    pub(super) tree: &'a Tree,
    pub(super) kinds: &'a Json,
    /// What was written since the tree, as an act's effects land: where a thing is, is read after it.
    pub(super) out: &'a [Effect],
    pub(super) node: Id,
    pub(super) body: Id,
    pub(super) now: Micros,
    /// `here`: near, whatever holds them.
    pub(super) here: bool,
    /// Else what holds every one of them (`this`, `held`, `parent`); none when there is no such thing.
    pub(super) holder: Option<Id>,
    /// One kind, or any of a list (#7638).
    wanted: Option<Vec<&'a str>>,
    /// `has`: only a thing whose entry declares a state field of that name (#8585: a pour into a thing that holds water).
    /// The declaration alone is enough here: a node's fields are numbered by its entry's declaration, so it can hold no
    /// named field its entry does not declare (the rules, given plain named fields, also accept a stated value).
    pub(super) field: Option<&'a str>,
    /// Of a thing the asker names, when the form's use of it tells what it has to be
    /// ([`sim::forms::touch::told_by_use`]): the fields its entry has to declare, in place of a kind of `wanted`.
    pub(super) told: Option<Vec<&'a str>>,
    /// Here: what the body or the act's node stands in, never one of them (#7395: the root and the ground, at 0 mm from a
    /// body born at the ground's origin, were its nearest things).
    stood_in: BTreeSet<Id>,
    /// Here: the building or ground the act's node stands in.
    pub(super) frame: Option<Id>,
}

impl<'a> Pickable<'a> {
    /// What `select` may pick for `body`'s act at `node`; `Err` for a selector this does not read.
    pub(super) fn of(
        tree: &'a Tree,
        kinds: &'a Json,
        out: &'a [Effect],
        select: &'a Json,
        node: Id,
        body: Id,
        now: Micros,
    ) -> Result<Self, ()> {
        let parent = |id: Id| tree.node(tree.handle(id)?)?.parent();
        let (here, holder) = match select.get("in").and_then(Json::str) {
            Some("this") => (false, Some(node)),
            // Every node of the tree, narrowed by reach, building and closed containers.
            Some("here") => (true, None),
            Some("parent") => (false, parent(node)),
            // What the body holds (#7638): the things in its hands, its children.
            Some("held") => (false, Some(body)),
            _ => return Err(()),
        };
        let wanted = match select.get("kind") {
            None => None,
            Some(Json::Arr(l)) => Some(l.iter().filter_map(Json::str).collect()),
            Some(k) => Some(k.str().into_iter().collect()),
        };
        let field = match select.get("has") {
            None => None,
            Some(f) => Some(f.str().ok_or(())?),
        };
        let mut stood_in = BTreeSet::new();
        if here {
            // the floor each stands on (its frame: a thing whose slot holds the act's node is no frame and stays) and
            // every node above that frame, to the root
            for from in [body, node] {
                let Ok((frame, _)) = replica::select::standing(tree, from) else {
                    continue;
                };
                let mut up = Some(frame);
                for _ in 0..64 {
                    let Some(p) = up else { break };
                    stood_in.insert(p);
                    up = parent(p);
                }
            }
        }
        let frame = (here.then(|| replica::select::standing(tree, node).ok())).flatten();
        Ok(Self {
            tree,
            kinds,
            out,
            node,
            body,
            now,
            here,
            holder,
            wanted,
            field,
            told: None,
            stood_in,
            frame: frame.map(|f| f.0),
        })
    }

    /// What holds `n` now, this tick's entries counted.
    pub(super) fn holds(&self, n: &replica::tree::NodeRef<'_>) -> Option<Id> {
        match self.out.is_empty() {
            true => n.parent(),
            false => sim::forms::amounts::parent_now(self.tree, self.out, n.id()),
        }
    }

    /// Whether what holds `n`, at any depth, keeps it from the act's body: it is a closed container, the act's own thing
    /// aside, or shown to somebody else alone.
    fn shut_in(&self, n: &replica::tree::NodeRef<'_>) -> bool {
        let mut up = self.holds(n);
        for _ in 0..64 {
            let Some(p) = up else { return false };
            let Some(pn) = self.tree.handle(p).and_then(|h| self.tree.node(h)) else {
                return false;
            };
            let kind = plain(pn.kind());
            let closed = match self.kinds.get(kind) {
                Some(e) => e.get("closed").is_some(),
                None => crate::closed::kept::closes(kind),
            };
            if p != self.node && closed {
                return true;
            }
            let shown = pn.audience() == replica::world_model::Audience::Everyone || {
                let soul = soul_of(self.tree, self.body);
                crate::closed::given((self.tree, self.out), p, soul)
            };
            if !shown {
                return true;
            }
            up = pn.parent();
        }
        true
    }

    /// Whether `n` is one of them, and where it is now: one riding in a seat that runs where its run has it (#9048).
    /// Near is measured from any place of `from`; with none given it is not asked, nor in which building it is (a thing
    /// the act takes its asker to, or one that has not moved since it was asked). Who may see it is not asked here.
    ///
    /// Every test is pure, so their order changes only the work. The reach is asked before the frame and container
    /// walks (an even load at 1,000 Souls held the clock for seconds walking every node's frame, many form starts a
    /// tick, #5202), and the entry is looked up only for those within it.
    pub(super) fn takes(
        &self,
        n: &replica::tree::NodeRef<'_>,
        from: Option<&[Option<Vec3>]>,
    ) -> Result<Option<Vec3>, NotOne> {
        let (here, id) = (self.here, n.id());
        if id == self.node || id == self.body {
            return Err(NotOne::Elsewhere);
        }
        if !here && (self.holder.is_none() || self.holds(n) != self.holder) {
            return Err(NotOne::Elsewhere);
        }
        let of_kind = |k: &&str| plain(n.kind()) == *k || entry_of(n).split('@').next() == Some(*k);
        let has = |f: &str| {
            entry_in(self.kinds, self.tree, n)
                .is_some_and(|e| e.get("state").and_then(|s| s.get(f)).is_some())
        };
        let told = || (self.told.as_ref()).is_some_and(|fs| fs.iter().all(|f| has(f)));
        if (self.wanted.as_ref()).is_some_and(|ks| !ks.iter().any(of_kind)) && !told() {
            return Err(NotOne::Kind);
        }
        if here && self.stood_in.contains(&id) {
            return Err(NotOne::Elsewhere);
        }
        let place = node_where(self.tree, self.kinds, id, self.now);
        // (a thing taken up this tick is where who holds it is)
        let held = self.holds(n).filter(|h| Some(*h) != n.parent());
        let place = held.map_or(place, |h| node_where(self.tree, self.kinds, h, self.now));
        let near = |a: &Option<Vec3>| a.zip(place).is_some_and(|(a, p)| within_here(a, p));
        if here && from.is_some_and(|from| !from.iter().any(near)) {
            return Err(NotOne::Far);
        }
        if self.field.is_some_and(|f| !has(f)) {
            return Err(NotOne::Field);
        }
        // By the rule the index of what is out goes by ([`a_thing_here`]), or never a body.
        let sort = match here {
            true => a_thing_here(self.tree, n),
            false => soul_of(self.tree, id) == id,
        };
        if !sort {
            return Err(NotOne::Elsewhere);
        }
        if here {
            // The same building or ground as the act's node, when both say; never inside a closed container, nor in a
            // place shown to somebody else alone.
            let same = match (self.frame, replica::select::standing(self.tree, id)) {
                (Some(f), Ok((g, _))) => f == g,
                _ => true,
            };
            if from.is_some() && !same {
                return Err(NotOne::OtherFloor);
            }
            if self.shut_in(n) {
                return Err(NotOne::Elsewhere);
            }
        }
        Ok(place)
    }
}

/// When [`named_right`] is asked.
#[derive(Clone, Copy)]
pub(crate) enum AskedAt<'a> {
    /// As the act is asked, with the things the asker names; the world picked the others.
    Start(&'a BTreeMap<String, Id>),
    /// Later, of the things moved since: one named was in sight when the act was asked.
    Since(&'a BTreeSet<Id>),
}

/// Whether each thing form `form` of `entry` takes from somewhere ([`sim::forms::touch::chosen`]) is one its selector
/// may pick, whoever chose it: asked before anything of the act is done, so with two things named and the second wrong
/// the first is not touched; and again, of those `moved` since, as a walk to a seat ends and as the effects land. The
/// first that is not is refused by name, with the next step.
///
/// - One the asker names and may not see ([`Closed::sight`]) is `thing-missing`, in the words of a thing that never was,
///   and so is one that is gone: nothing of where it is. What the world picked by itself is not held to that (a search
///   of a place closed to whoever searches it finds what is in it); only when it is no longer to be had is that told,
///   without its id: the asker may never have seen it.
/// - One in another body's hand that has to be in this thing, beside it or in the asker's hand is `held-by-another`.
/// - `here` is judged where the act takes its asker: near it now, or near the act's thing, which it walks to. A thing the
///   form walks to itself is near once it is there (the sink a kettle is filled at), so how far off it is now is not
///   asked.
/// - A kind the selector does not list is right too when the form's use of the thing tells what it has to be
///   ([`sim::forms::touch::told_by_use`]): one that declares the field an amount is moved in (a creator's basin a
///   pitcher is poured into), one put into a place, whose own list says what goes there.
/// - A thing shown to its asker alone may be named, though the world never picks one.
#[allow(clippy::too_many_arguments)]
pub(crate) fn named_right(
    (tree, Entries { kinds, closed }, out): (&Tree, Entries<'_>, &[Effect]),
    entry: &Json,
    form: &str,
    args: &skills::form_runner::Args,
    (node, body): (Id, Id),
    (body_at, node_at): (Option<Vec3>, Option<Vec3>),
    when: AskedAt<'_>,
    now: Micros,
) -> Result<(), Refusal> {
    let moved = match when {
        AskedAt::Start(_) => None,
        AskedAt::Since(moved) => Some(moved),
    };
    let Some(f) = entry.get("forms").and_then(|f| f.get(form)) else {
        return Ok(());
    };
    let soul = soul_of(tree, body);
    for (key, id, select) in sim::forms::touch::chosen(f, args) {
        let by_name = matches!(when, AskedAt::Start(named) if named.contains_key(key));
        let missing = || match by_name {
            true => refusal("thing-missing", gone_words(id)),
            false => refusal(
                "thing-missing",
                format!("{key}: the thing meant is no longer there; next: ask again"),
            ),
        };
        let seen = || closed.sight((tree, out), id, soul) == InView::Shown;
        if by_name && !seen() {
            return Err(missing());
        }
        if moved.is_some_and(|m| !m.contains(&id)) {
            continue;
        }
        // One that is not in the tree is told by the act itself, by the kind it had.
        let Some(n) = tree.handle(id).and_then(|h| tree.node(h)) else {
            continue;
        };
        let Ok(mut set) = Pickable::of(tree, kinds, out, select, node, body, now) else {
            continue;
        };
        set.told = sim::forms::touch::told_by_use(f, key);
        let me = body_measured(tree, body, body_at);
        let from = [me, node_at.or_else(|| world_at(tree, node))];
        let from = match select.get("anchor").and_then(Json::str) {
            Some("this") => &from[1..],
            _ => &from[..],
        };
        // (once it has moved, it is judged by where it is now, the asker being where the act took it)
        let from = (moved.is_some() || !walks_to_thing(f, key)).then_some(from);
        let Err(why) = set.takes(&n, from) else {
            continue;
        };
        if !seen() {
            return Err(missing());
        }
        let by = set.holds(&n).filter(|p| *p != body);
        let by = by.filter(|p| soul_of(tree, *p) != *p);
        if let (NotOne::Elsewhere, Some(by)) = (why, by) {
            let (it, by) = (
                replica::world_model::show(id),
                replica::world_model::show(by),
            );
            return Err(refusal(
                "held-by-another",
                format!("{it} is in {by}'s hand; next: ask {by} to give it"),
            ));
        }
        let words = not_one(key, &n, select, why, (tree, kinds), (node, body));
        return Err(refusal(NONE_SELECTED, words));
    }
    Ok(())
}

/// #3915: the first of `named`, what the asker of an act named (its own thing among them), that the Soul of `body` may not
/// see now, as this tick's entries `out` leave the world: gone since, or kept from it. One answer for both, the one it
/// would have had at the start: no walk and no act on its way tells that a thing it lost sight of is there.
pub(super) fn not_in_sight(
    (tree, closed, out): (&Tree, &Closed, &[Effect]),
    body: Id,
    named: &BTreeSet<Id>,
) -> Option<Refusal> {
    let soul = soul_of(tree, body);
    let lost = |id: &&Id| closed.sight((tree, out), **id, soul) != InView::Shown;
    let id = named.iter().find(lost)?;
    Some(refusal("thing-missing", gone_words(*id)))
}

/// Refusal `r` of a thing that was right when the act was asked: it says so.
pub(super) fn moved_away(r: Refusal, when: &str) -> Told {
    let (what, next) = match r.detail.split_once("; next: ") {
        Some((w, n)) => (w, n),
        None => (
            r.detail.as_str(),
            "look at it again and ask for what it offers now",
        ),
    };
    // (of one out of sight nothing is said, not even that it moved)
    let detail = match r.name {
        "thing-missing" => r.detail.clone(),
        _ => format!("{what}: it was moved {when}; next: {next}"),
    };
    Told::from(refusal(r.name, detail))
}

/// Whether form `f` takes its asker to the thing argument `key` names: a step walks to it, or a move is made at or
/// toward it, which the act walks up for ([`sim::reach::approach_argument`]).
fn walks_to_thing(f: &Json, key: &str) -> bool {
    let is =
        |s: &Json, k: &str| s.get(k).and_then(|v| v.get("arg")).and_then(Json::str) == Some(key);
    let steps = f.get("steps").and_then(Json::arr).unwrap_or(&[]);
    steps
        .iter()
        .any(|s| is(s, "point") || is(s, "at") || is(s, "toward"))
}

/// Why `thing`, which argument `key` names, is not one its selector may pick, and the next step ([`named_right`]). Of a
/// kind a creator defines it says too how such a thing is made to count as one of a listed kind.
fn not_one(
    key: &str,
    thing: &replica::tree::NodeRef<'_>,
    select: &Json,
    why: NotOne,
    (tree, kinds): (&Tree, &Json),
    (node, body): (Id, Id),
) -> String {
    let it = replica::world_model::show(thing.id());
    let within = HERE_REACH_MM / 1000;
    let ids: Vec<&str> = match select.get("kind") {
        None => Vec::new(),
        Some(Json::Arr(l)) => l.iter().filter_map(Json::str).collect(),
        Some(k) => k.str().into_iter().collect(),
    };
    let has = select.get("has").and_then(Json::str).unwrap_or("it");
    match (why, select.get("in").and_then(Json::str)) {
        (NotOne::Kind, _) => {
            let kinds = ids.join(" or ");
            let own = replica::kinds::defined::defined_named(tree, thing.kind().as_str()).is_some();
            let borrow = match ids.first().filter(|_| own) {
                Some(k) => format!(
                    "; or let its creator set field {} of {it} to {k}: it then goes by that kind's entry, and counts as \
                     one",
                    import_eden::F_ENTRY
                ),
                None => String::new(),
            };
            format!(
                "{key}: {it} is no {kinds}; next: name one that is, or none, and one is chosen{borrow}"
            )
        }
        (NotOne::Field, _) => {
            format!(
                "{key}: {it} holds no {has}; next: name one that does, or none, and one is chosen"
            )
        }
        (NotOne::Far, _) => {
            format!("{key}: {it} is not within {within} m; next: go near it, or bring it here")
        }
        (NotOne::OtherFloor, _) => {
            let next = onto_one_floor((tree, kinds), thing.id(), (node, body));
            let next = next.unwrap_or("name another, or none, and one is chosen");
            format!("{key}: {it} is near, but not on this floor or ground; next: {next}")
        }
        (NotOne::Elsewhere, Some("this")) => {
            format!("{key}: {it} is not in it; next: name one that is, or none, and one is chosen")
        }
        (NotOne::Elsewhere, Some("held")) => {
            format!("{key}: {it} is not in your hand; next: take it first")
        }
        (NotOne::Elsewhere, Some("parent")) => {
            format!("{key}: {it} is not beside it; next: put it beside it first")
        }
        (NotOne::Elsewhere, _) => {
            format!(
                "{key}: {it} is not out in the open near it; next: name another, or none, and one is chosen"
            )
        }
    }
}

/// #8122: a thing a selector of what is near would pick, were it on the floor or ground the act's own thing is on.
pub(super) struct OffFloor {
    pub(super) thing: Id,
    /// How far off it is, whole metres, at least one.
    pub(super) metres: i64,
    /// The asker carries it itself: it stands on another floor than the act's own thing.
    pub(super) carried: bool,
    /// What brings the two onto one floor.
    pub(super) next: &'static str,
}

/// Whether body `body` carries `id`: in its hand, or in what is there.
pub(super) fn carried_by(tree: &Tree, id: Id, body: Id) -> bool {
    let up = |id: &Id| tree.node(tree.handle(*id)?)?.parent();
    id != body && std::iter::successors(Some(id), up).any(|n| n == body)
}

/// What brings `thing` and the act's own thing `node`, on two floors, onto one for the asker `body`: never a step that
/// ends in the same refusal (the floor asked about is `node`'s, so walking to `thing` helps only one who carries
/// `node`). None when neither can be carried.
fn onto_one_floor(
    (tree, kinds): (&Tree, &Json),
    thing: Id,
    (node, body): (Id, Id),
) -> Option<&'static str> {
    let takes = |id: Id| {
        let entry = tree.handle(id).and_then(|h| tree.node(h));
        entry.is_some_and(|n| entry_in(kinds, tree, &n).is_some_and(|e| puts_in_hand(&e)))
    };
    match () {
        () if carried_by(tree, node, body) => Some("walk to it, then ask again"),
        () if carried_by(tree, thing, body) || takes(thing) => {
            Some("bring it here, then ask again")
        }
        () if takes(node) => Some("take this to it, then ask again"),
        () => None,
    }
}

/// The nearest thing `select` (`in: here`) would pick but that it is on another floor, in another building or out on the
/// ground ([`NotOne::OtherFloor`]), for a refusal that found none: `None` when there is none, or none its asker may be
/// told of. Told are only things everyone may see, out in the open, by the test the selector itself asks, none in
/// another's hand and none in or on a thing kept from the asker (`told`, [`crate::closed::Closed::tells_of`]: a public
/// letter in a room shown to one Soul): of any other nothing is said, not that there is one.
pub(super) fn off_this_floor(
    (tree, kinds, bodies): (&Tree, &Json, Option<&Bodies>),
    (near, told): (Option<&Here>, &dyn Fn(Id) -> bool),
    select: &Json,
    node: Id,
    body: Id,
    (body_at, node_at): (Option<Vec3>, Option<Vec3>),
    now: Micros,
) -> Option<OffFloor> {
    if select.get("of").and_then(Json::str) != Some("things") {
        return None;
    }
    let set = Pickable::of(tree, kinds, &[], select, node, body, now).ok()?;
    let anchor = match select.get("anchor").and_then(Json::str) {
        Some("this") => node_at.or_else(|| world_at(tree, node)),
        _ => body_measured(tree, body, body_at),
    }?;
    let (d2, thing) = near?
        .near(anchor)
        .filter_map(|(h, ..)| tree.node(*h))
        .filter(|n| n.audience() == replica::world_model::Audience::Everyone)
        .filter(|n| set.takes(n, Some(&[Some(anchor)])) == Err(NotOne::OtherFloor))
        // (the floor is asked before the closed containers: asked again without it, each other condition holds)
        .filter_map(|n| Some((set.takes(&n, None).ok()??, n.id())))
        .filter(|(_, id)| !in_anothers_hand(tree, bodies, *id, body))
        .filter(|(_, id)| told(*id))
        .map(|(p, id)| {
            let d = |u: i64, v: i64| i128::from(u - v) * i128::from(u - v);
            let d2 = d(anchor.x, p.x) + d(anchor.y, p.y) + d(anchor.z, p.z);
            (d2, id)
        })
        .min()?;
    let metres = i64::try_from((d2.isqrt() + 500_000) / 1_000_000).ok()?;
    let next = onto_one_floor((tree, kinds), thing, (node, body));
    Some(OffFloor {
        thing,
        metres: metres.max(1),
        carried: carried_by(tree, thing, body),
        next: next.unwrap_or("choose another act"),
    })
}

/// Things in a selector's order, each with its squared distance from the anchor (none for a thing with no place).
pub(super) type Ranked = Vec<(Option<i128>, Id)>;

/// [`select_thing`]'s set in its order, each with its squared distance from the anchor (none for a thing with no
/// place), and the selector's rank (`None` for `last`). Reads `in`, `anchor`, `order`, `rank`, `kind` and `has`, whatever
/// `of` says: a seat of another thing (E14b) is chosen from the same set in the same order. A `here` set is read from
/// `near` ([`Here`]), built from `tree` at its first use.
#[cfg(test)]
pub(super) fn ranked_things(
    tree: &Tree,
    kinds: &Json,
    near: &OnceLock<Here>,
    select: &Json,
    node: Id,
    body: Id,
    body_at: Option<Vec3>,
) -> Result<(Ranked, Option<usize>), ()> {
    ranked_things_at(tree, kinds, near, select, node, body, (body_at, None), 0)
}

/// [`ranked_things`] with the act's node at `node_at` when given ([`node_where`], #8990), else where the tree has it;
/// each candidate where it is at world time `now` ([`node_where`], #9048).
#[allow(clippy::too_many_arguments)]
pub(super) fn ranked_things_at(
    tree: &Tree,
    kinds: &Json,
    near: &OnceLock<Here>,
    select: &Json,
    node: Id,
    body: Id,
    (body_at, node_at): (Option<Vec3>, Option<Vec3>),
    now: Micros,
) -> Result<(Ranked, Option<usize>), ()> {
    let set = Pickable::of(tree, kinds, &[], select, node, body, now)?;
    let anchor = match select.get("anchor").and_then(Json::str) {
        Some("me") => body_measured(tree, body, body_at),
        Some("this") => node_at.or_else(|| world_at(tree, node)),
        _ => return Err(()),
    };
    let furthest = match select.get("order").and_then(Json::str) {
        Some("nearest") => false,
        Some("furthest") => true,
        _ => return Err(()),
    };
    let rank = match select.get("rank") {
        Some(Json::Int(n)) if *n >= 1 => Some(usize::try_from(*n).map_err(|_| ())?),
        Some(Json::Str(l)) if l == "last" => None,
        _ => return Err(()),
    };
    let d2 = |a: Vec3, p: Vec3| {
        let d = |u: i64, v: i64| i128::from(u - v) * i128::from(u - v);
        d(a.x, p.x) + d(a.y, p.y) + d(a.z, p.z)
    };
    // Here: only the nodes with a place within the reach of the anchor, from the cells around it; none with no anchor.
    // The set's own test drops every other node, so what is left is the same as from every node of the tree.
    let handles: Vec<replica::tree::Handle> = match set.here {
        true => anchor.map_or_else(Vec::new, |a| {
            near.get_or_init(|| Here::of(tree, kinds, now))
                .near(a)
                .filter(|(_, p, _)| within_here(a, *p))
                .map(|(h, ..)| *h)
                .collect()
        }),
        false => (set.holder)
            .and_then(|on| tree.children(tree.handle(on)?))
            .unwrap_or_default()
            .to_vec(),
    };
    // The world never picks a private thing, its asker's own neither: that Soul may name it.
    let mut ranked: Vec<(Option<i128>, Id)> = handles
        .into_iter()
        .filter_map(|h| tree.node(h))
        .filter(|n| n.audience() == replica::world_model::Audience::Everyone)
        .filter_map(|n| {
            let p = set.takes(&n, Some(&[anchor])).ok()?;
            Some((anchor.zip(p).map(|(a, p)| d2(a, p)), n.id()))
        })
        .collect();
    ranked.sort_by(|(da, a), (db, b)| {
        let by = match (da, db) {
            (Some(x), Some(y)) if furthest => y.cmp(x),
            (Some(x), Some(y)) => x.cmp(y),
            (Some(_), None) => std::cmp::Ordering::Less,
            (None, Some(_)) => std::cmp::Ordering::Greater,
            (None, None) => std::cmp::Ordering::Equal,
        };
        by.then(a.cmp(b))
    });
    Ok((ranked, rank))
}

/// Why slot `slot` of `on`, which argument `key` names, is not the act's to take, by the names `Forms::other_slots`
/// gives at commit (E14): `slot-of-a-body`, `object.private` (another Soul's, #3700), `slot-unknown` (neither its
/// entry declares it nor the world holds it as a seat). `None` when it may be.
pub(super) fn other_refused(
    tree: &Tree,
    Entries { kinds, closed }: Entries<'_>,
    b: &Bodies,
    body: Id,
    key: &str,
    on: Id,
    slot: u64,
) -> Option<Refusal> {
    let body_of = |id: Id| {
        tree.links_at(id)
            .iter()
            .find(|e| plain(tree.ty(e)) == "souls:body-of")
            .map(|e| e.other)
    };
    if b.runner.controller.body(on).is_some() || body_of(on).is_some() {
        return Some(refusal("slot-of-a-body", key));
    }
    let soul = body_of(body).unwrap_or(body);
    // #8745: a thing's place in a closed container the Soul may not see in is answered as no place at all, before
    // anything of the thing is said. A place the world holds for a body is that container's own matter, as before.
    if b.slots.place_in(on, slot).is_none() && closed.keeps_places_from(tree, on, soul) {
        return Some(refusal("slot-unknown", format!("{key}: slot {slot}")));
    }
    if let Some(words) = replica::who_may::kept_from(tree, on, (soul, body)) {
        return Some(refusal(
            "object.private",
            format!("{key}: who may: {words}"),
        ));
    }
    if b.slots.place_in(on, slot).is_none() && slot_name(tree, kinds, on, slot).is_none() {
        return Some(refusal("slot-unknown", format!("{key}: slot {slot}")));
    }
    None
}

/// Whether `id` is kept from the Soul of `body` ([`Closed::sight`], #8799): how far it is, and where one stands at it, is
/// never told to that Soul. A closed container in the open is no such thing, only what it holds.
pub(crate) fn hidden_from(tree: &Tree, closed: &Closed, id: Id, body: Id) -> bool {
    closed.hidden_from(tree, id, body)
}

/// #8833: whether the place to stand a refusal names may be told to the Soul of `body`, by the hiding rules every act
/// asks, called and not copied. Not when what the refusal is about is not one that Soul may see ([`Closed::sight`]); not
/// when the node to stand on is in a closed container, or is one, or is in one at any depth, that keeps its places from
/// that Soul ([`Closed::keeps_places_from`]: a closed container is not hidden itself, but its floor is inside it); not
/// when either is not in the tree. A Soul that sees in is told. Lookups up the tree only.
pub(crate) fn tells_stand(
    tree: &Tree,
    closed: &Closed,
    p: &replica::effects::Place,
    body: Id,
) -> bool {
    let soul = soul_of(tree, body);
    let seen = |id: Id| closed.sight((tree, &[]), id, soul) == InView::Shown;
    seen(p.stand.on)
        && !closed.keeps_places_from(tree, p.stand.on, soul)
        && p.about.is_none_or(seen)
}

/// The thing not everyone may see, whoever asks ([`Closed::hidden_from_all`]), that form `form` on `node` puts the
/// actor's own body in a place of (an effect that reparents `actor`): `node`, or the thing of a place an argument names
/// (#8878).
pub(super) fn into_out_of_sight(
    tree: &Tree,
    closed: &Closed,
    entry: &Json,
    form: &str,
    node: Id,
    all: &skills::form_runner::Args,
) -> Option<Id> {
    let effects = entry.get("forms")?.get(form)?.get("effects")?.arr()?;
    let moves_actor = effects.iter().any(|e| {
        e.get("change").and_then(Json::str) == Some("reparent")
            && e.get("what").and_then(Json::str) == Some("actor")
    });
    if !moves_actor {
        return None;
    }
    let slots = all.values().filter_map(|a| match a {
        skills::form_runner::Arg::Slot(on, _) => Some(*on),
        _ => None,
    });
    std::iter::once(node)
        .chain(slots)
        .find(|t| closed.hidden_from_all(tree, *t))
}

/// The refusal of a sit or a lie on `on`, asked directly or waited for in its line, where not everyone may see it
/// ([`Closed::hidden_from_all`]), with the way on.
pub(crate) fn out_of_sight(tree: &Tree, closed: &Closed, on: Id) -> Option<Refusal> {
    if !closed.hidden_from_all(tree, on) {
        return None;
    }
    let (why, next) = match closed.hides(tree, on) {
        true => (
            "is inside a closed container",
            "take it out and ask again, or choose another place",
        ),
        false => ("is not shown to everyone", "choose another place"),
    };
    let on = replica::world_model::show(on);
    Some(refusal(
        sim::orders::OUT_OF_SIGHT,
        format!("{on} {why}: a body there would show everybody where it is; next: {next}"),
    ))
}

/// The name of slot `slot` (1, 2, ... in its entry's order) of `thing`, by its entry.
pub(super) fn slot_name(tree: &Tree, kinds: &Json, thing: Id, slot: u64) -> Option<String> {
    let n = tree.node(tree.handle(thing)?)?;
    let entry = entry_in(kinds, tree, &n)?;
    let names = entry.get("slots").and_then(Json::obj)?;
    let i = usize::try_from(slot).ok()?.checked_sub(1)?;
    names.get(i).map(|(name, _)| name.clone())
}

/// A free seat [`other_seat`] may choose: its thing's squared distance from the anchor, the thing, the slot, and the
/// slot's stand point's squared distance from the body across x and z.
pub(super) type Open = (Option<i128>, Id, u64, Option<i128>);

/// A body's seat the caller left out that the form selects from the free slots `in` its node's `parent` or `here`
/// (E14b: a lecture's attendee on a bench of its hall): the things [`ranked_things`] ranks by the select's anchor,
/// order, rank and `kind`, those with a free seat only, and that thing's free slot whose stand point is nearest the
/// body (C19's pick). A seat that is `taken` is not free: another is on its way to it, or its cabin is away, as for the
/// act's own thing (#9214: two who came to listen at one moment were given one seat, and the second refused). Two open that rank the same, on different things equally far from the anchor, go to the one
/// nearer the body; equally near both, the one with the lower id, then the lower slot: a free seat is never refused
/// because another is as good (#9767). The third says it was so, for the act's end to name the seat.
/// None free is refused by name, as on the act's own thing. `None` for a select of the node's own slots (`in`:
/// `this`, or none), which [`Acts::start`]'s own pick takes.
///
/// #11308: the body's own seat, of a thing the select may choose, is no obstacle ([`own_seat`]): it is given that seat
/// when it takes part from there, and with a form that says no distance when it is the one the select ranks. With no
/// other free, the refusal says why not from there.
#[allow(clippy::too_many_arguments)]
pub(super) fn other_seat(
    tree: &Tree,
    kinds: &Json,
    near: &OnceLock<Here>,
    b: &Bodies,
    (entry, f, select): (&Json, &Json, &Json),
    node: Id,
    body: Id,
    key: &str,
    taken: &dyn Fn(Id, u64) -> bool,
    now: Micros,
) -> Option<R<(Id, u64, bool)>> {
    if !matches!(
        select.get("in").and_then(Json::str),
        Some("parent" | "here")
    ) {
        return None;
    }
    let c = &b.runner.controller;
    let me = c.body(body).map(|m| m.pose.position);
    let body_at = body_where(tree, kinds, body, c.body(body).map(|m| &m.pose), now);
    let at = (body_at, node_where(tree, kinds, node, now));
    let Ok((ranked, rank)) = ranked_things_at(tree, kinds, near, select, node, body, at, now)
    else {
        return Some(Err(refusal("arg-malformed", key)));
    };
    let d = |u: i64, v: i64| i128::from(u - v) * i128::from(u - v);
    // Never a thing private to someone else (#3700): the body's Soul, or the body with none, as `private_to` asks.
    let soul = soul_of(tree, body);
    let (mut own, mut why_not) = (None, None);
    match own_seat(tree, kinds, b, (entry, f, key), (node, body), now) {
        // One of the things the select may choose, a private one too: the body sits there already.
        Some(Ok(o)) if o.near => {
            let set = Pickable::of(tree, kinds, &[], select, node, body, now).ok();
            let n = tree.handle(o.on).and_then(|h| tree.node(h));
            if set
                .zip(n)
                .is_some_and(|(set, n)| set.takes(&n, None).is_ok())
            {
                return Some(Ok((o.on, o.slot, false)));
            }
        }
        Some(Ok(o)) => own = Some(o),
        Some(Err(e)) => why_not = Some(e),
        _ => {}
    }
    // Each thing with a free seat, in the selector's order: its anchor distance, the seat, and the seat's stand
    // point's squared distance from the body across x and z.
    let open: Vec<Open> = ranked
        .into_iter()
        .filter(|(_, t)| replica::who_may::private_to(tree, *t, soul).is_none())
        .filter_map(|(far, t)| {
            let s = match &own {
                Some(o) if o.on == t => o.slot,
                _ => b.slots.free_unless(c, body, t, &|s| taken(t, s))?,
            };
            let near = b
                .slots
                .place_by(t, s, b.stands_by(body, t))
                .and_then(|p| p.stand().ok())
                .zip(me)
                .map(|(p, m)| d(p.x, m.x) + d(p.z, m.z));
            Some((far, t, s, near))
        })
        .collect();
    let at = match rank {
        Some(r) => r.checked_sub(1).filter(|i| *i < open.len()),
        None => open.len().checked_sub(1),
    };
    let Some(at) = at else {
        return Some(Err(why_not.unwrap_or_else(|| none_free_refusal(key))));
    };
    let ((_, thing, slot, _), even) = nearest_even(&open, at);
    Some(Ok((*thing, *slot, even)))
}

/// #11308: a body that sits or lies in a place of another thing, and is asked to take part in something from a place it
/// is in already: how that place refuses it.
const NOT_FROM_HERE: &str = "place.not-from-here";

/// How near the thing a body in its own seat may be and need not face it, µm: it is at it.
const AT_IT: i64 = 600_000;

/// The seat a body already holds, as a form that would seat it finds it ([`own_seat`]).
pub(super) struct OwnSeat {
    pub(super) on: Id,
    pub(super) slot: u64,
    /// Whether the form says how far its member may be ([`skills::form_runner::role_within`]), and the seat is no
    /// farther.
    pub(super) near: bool,
}

/// #11308: a body's own seat is no obstacle to taking part in a thing it already reaches from there. The place `body`
/// holds on another thing than `node`, when form `f` of `entry` takes one posture, in its slot argument `key`, and the
/// body holds that place in that posture: it is where the form would put it (#7193, on a thing of its own). Refused
/// when it is farther from `node` than the links the form makes let a member be (`within_mm`), or faces away from it.
/// None for a body in no such place, or still on its way into it or out of it, and for a rider
/// ([`sim::reach::rides`]): a boat that passes would carry the member off.
pub(super) fn own_seat(
    tree: &Tree,
    kinds: &Json,
    b: &Bodies,
    (entry, f, key): (&Json, &Json, &str),
    (node, body): (Id, Id),
    now: Micros,
) -> Option<R<OwnSeat>> {
    let (on, slot) = b.slots.seated_in(body).filter(|(t, _)| *t != node)?;
    let frame = replica::pose::Frame {
        node: on,
        slot: Some(slot),
    };
    if sim::reach::rides(tree, frame) {
        return None;
    }
    let step = seats_once(f)?;
    let takes = f.get("steps").and_then(Json::arr)?.iter().any(|s| {
        s.get("step").and_then(Json::str) == Some(step)
            && s.get("slot").and_then(|v| v.get("arg")).and_then(Json::str) == Some(key)
    });
    let held = match b.slots.stance(body)? {
        sim::controller::Stance::Sit => step == "sit",
        sim::controller::Stance::Lie => step == "lie",
        _ => false,
    };
    if !takes || !held {
        return None;
    }
    let pose = b.runner.controller.body(body).map(|m| m.pose);
    let me = body_where(tree, kinds, body, pose.as_ref(), now)?;
    let it = node_where(tree, kinds, node, now)?;
    let flat = |a: Vec3, b: Vec3| {
        let d = |u: i64, v: i64| i128::from(u - v) * i128::from(u - v);
        (d(a.x, b.x) + d(a.z, b.z)).isqrt()
    };
    let far = flat(me, it);
    // The nearest of the reaches of the links it makes from the actor, as a tie's ([`Tie::near`]).
    let within = (f.get("effects").and_then(Json::arr).unwrap_or(&[]).iter())
        .filter(|e| {
            e.get("change").and_then(Json::str) == Some("link")
                && e.get("from").and_then(Json::str) == Some("actor")
        })
        .filter_map(|e| skills::form_runner::role_within(entry, e.get("link")?.str()?))
        .min();
    let refused = |why: String| {
        Some(Err(refusal(
            NOT_FROM_HERE,
            format!("{key}: {why}; next: rise, then ask again once a place nearer it is free"),
        )))
    };
    if let Some(w) = within.filter(|w| far > i128::from(*w)) {
        // Up, so that what is said is never within the reach it is told to be beyond.
        let dm = |um: i128| {
            let dm = (um + 99_999) / 100_000;
            format!("{}.{} m", dm / 10, dm % 10)
        };
        return refused(format!(
            "from where you are it is {} away, and one takes part within {} of it",
            dm(far),
            dm(i128::from(w))
        ));
    }
    let away = || {
        let ahead = crate::setdown::ahead_in(tree, kinds, frame);
        let from = carried_when(tree, Some(on), Vec3::ZERO, Some(now))?;
        let to = carried_when(tree, Some(on), ahead, Some(now))?;
        let (dx, dz) = (i128::from(to.x - from.x), i128::from(to.z - from.z));
        Some(dx * i128::from(it.x - me.x) + dz * i128::from(it.z - me.z) < 0)
    };
    if far > i128::from(AT_IT) && away() == Some(true) {
        return refused("you face away from it where you are".into());
    }
    Some(Ok(OwnSeat {
        on,
        slot,
        near: within.is_some(),
    }))
}

/// The place of `open` (in a selector's order) at `at`, or, of those whose things are equally far from the anchor,
/// the one whose stand point is nearest the body, then the one with the lower id and slot; and whether another was
/// equally near too.
pub(super) fn nearest_even(open: &[Open], at: usize) -> (&Open, bool) {
    let far = open[at].0;
    let mut even: Vec<&Open> = open
        .iter()
        .filter(|s| far.is_some() && s.0 == far)
        .collect();
    if even.len() < 2 {
        return (&open[at], false);
    }
    even.sort_by_key(|s| (s.3.unwrap_or(i128::MAX), s.1, s.2));
    (even[0], even[0].3 == even[1].3)
}

/// A thing's place the caller left out that the form selects from the free slots of another thing (`in` its node's
/// `parent` or `here`, [`selects_other_slot`], #8745): of the things [`ranked_things`] ranks, none private to someone
/// else, carried by a body or inside a closed container that keeps it from the Soul, the first with a free place
/// ([`free_place_of`]) that does not refuse the thing put there (`refuses`); of two that rank the same, the one nearer
/// the body ([`nearest_even`]), and equally near too, refused `arg-ambiguous`, naming the argument: where a thing is put
/// is its Soul's to say. When none has one, why ([`NoPlace`], of the things it may tell of); a select this does not
/// read is refused `arg-malformed`. Whether it is still free is asked again as the put is written, as for a place the
/// caller names; whether it takes the thing, only for a thing with solids.
#[allow(clippy::too_many_arguments)]
pub(super) fn other_place(
    tree: &Tree,
    Entries { kinds, closed }: Entries<'_>,
    near: &OnceLock<Here>,
    take: &Json,
    node: Id,
    body: Id,
    (body_at, node_at): (Option<Vec3>, Option<Vec3>),
    is_body: &dyn Fn(Id) -> bool,
    refuses: &dyn Fn(Id, u64) -> Option<Shut>,
    key: &str,
    now: Micros,
) -> R<Result<(Id, u64), NoPlace>> {
    let malformed = || refusal("arg-malformed", key);
    let select = take.get("select").ok_or_else(malformed)?;
    let at = (body_at, node_at);
    let (ranked, _) = ranked_things_at(tree, kinds, near, select, node, body, at, now)
        .map_err(|()| malformed())?;
    let soul = soul_of(tree, body);
    let anchor = slot_anchor(tree, take, node, at);
    // A carried thing offers no place until it is set down, as for a seat (#8726).
    let carried_by_a_body = |t: Id| {
        let up = |id: &Id| tree.node(tree.handle(*id)?)?.parent();
        std::iter::successors(Some(t), up).any(|id| {
            is_body(id)
                || tree
                    .links_at(id)
                    .iter()
                    .any(|e| plain(tree.ty(e)) == "souls:body-of")
        })
    };
    let mut open: Vec<Open> = Vec::new();
    let mut no = NoPlace::default();
    for (far, t) in ranked {
        // Only those that rank the same as the first with a free place are read after it.
        if open.first().is_some_and(|o| o.0.is_none() || o.0 != far) {
            break;
        }
        if replica::who_may::private_to(tree, t, soul).is_some()
            || carried_by_a_body(t)
            || closed.keeps_places_from(tree, t, soul)
        {
            continue;
        }
        let Some(entry) = tree
            .handle(t)
            .and_then(|h| tree.node(h))
            .and_then(|n| entry_in(kinds, tree, &n))
        else {
            continue;
        };
        let name = match free_place_of(tree, t, &entry, take, (anchor, now), &|s| refuses(t, s)) {
            Ok(name) => name,
            Err(why) => {
                no.taken |= why.taken;
                no.unfit |= why.unfit;
                continue;
            }
        };
        let names = entry.get("slots").and_then(Json::obj).unwrap_or(&[]);
        let Some(i) = names.iter().position(|(n, _)| *n == name) else {
            continue;
        };
        let near = place_stand(&entry, &name)
            .and_then(|p| carried_mm(tree, t, p, now))
            .zip(body_at)
            .map(|(p, m)| {
                let d = |u: i64, v: i64| i128::from(u - v) * i128::from(u - v);
                d(p.x, m.x) + d(p.z, m.z)
            });
        open.push((far, t, i as u64 + 1, near));
    }
    if open.is_empty() {
        return Ok(Err(no));
    }
    match nearest_even(&open, 0) {
        (_, true) => Err(refusal("arg-ambiguous", key)),
        ((_, on, slot, _), false) => Ok(Ok((*on, *slot))),
    }
}
