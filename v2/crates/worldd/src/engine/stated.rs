//! What the kinds in a world state for the engine: outlines, places, slots, hands.

use super::*;

pub(super) fn lay_body_half(size: replica::kinds::sizes::Size) -> i64 {
    size.radius_mm() * 1000 - BODY_CLOSE
}

#[test]
fn i7793_a_lay_route_accounts_for_each_bystanders_width() {
    for size in replica::kinds::sizes::Size::ALL {
        assert_eq!(
            turn::BODY_HALF + lay_body_half(size),
            (sim::ground::HUMAN_RADIUS + size.radius_mm()) * 1000,
        );
    }
}

/// How near a pose of a carry's way (0.135 R2) its front's walk must go to turn the crew to that pose, µm: half the
/// way's lattice step.
pub const WAY_POSE_NEAR: i64 = turn::STEP / 2;

/// The kind of thing an activity of `kind` is played at (its entry's own, `<entry>_activity`), when its entry in
/// `entries` plays it through forms; None for one played anywhere (a touch, a dance) or a kind of no entry.
pub fn at_its_thing<'a>(entries: &'a Json, kind: &Name) -> Option<&'a str> {
    let entry = plain(kind.as_str()).strip_suffix("_activity")?;
    let (k, e) = entries.obj()?.iter().find(|(k, _)| k == entry)?;
    e.get("forms")
        .and_then(Json::obj)
        .is_some_and(|f| !f.is_empty())
        .then_some(k.as_str())
}

/// #7496: the slot points (field 13, `[[n, x, y, z, yaw mdeg, capacity]]` mm) of `entry`, every slot's row as a
/// creator's place gives them (`replica::kinds::defined::slots_of`, numbered in the entry's order), when the entry
/// holds a thing in a slot at a point; `None` otherwise, so an entry of seats alone gets none. A body slot's row is
/// written too: a step-high one is what keeps the ground under the thing open (`sim::ground::scene::under_slots`), and
/// an own-kind thing's seats are read from its entry, not from these rows (`import_eden::slots_on`).
pub fn thing_slot_rows(entry: &Json) -> Option<Value> {
    entry
        .get("slots")
        .and_then(Json::obj)?
        .iter()
        .any(|(_, s)| {
            s.get("admits").and_then(Json::str) == Some("thing") && s.get("at_mm").is_some()
        })
        .then(|| replica::kinds::defined::slots_of(entry))
        .flatten()
}

/// What a start reads once of a kind whose things stand, to give each the places its entry has by now
/// ([`added_slot_rows`]).
pub struct KindPlaces<'a> {
    /// Its plain or full name, and its entry.
    pub kind: &'a str,
    pub entry: &'a Json,
    /// The places for things to which the entry gives a point (`replica::tree::Sizes::pointed`).
    pub pointed: &'a BTreeSet<u64>,
    /// Every place's row, as a thing placed now lists it ([`thing_slot_rows`]).
    pub rows: &'a Value,
    /// What the world's facts say of the points its things list.
    pub laid: Option<&'a import_eden::FactPoints>,
}

/// The slots field of a thing of the kind `of` that stands with `fields`, where its entry has a place for things of
/// which the thing lists no point: the points it lists, and after them those it does not, as a thing placed now has them,
/// laid on its outline or at its scale where it has one. So a place a release adds to a kind is a place of every thing of
/// it that stands, and what was put into it before stands at its point.
///
/// The facts number a thing's other points after its places (where somebody stands before a shelf), so a place added may
/// want the number of one. Such a point is kept, under the next free number: an entry names none, so nothing asks for it
/// by number, and what reads every point of a thing still finds it. It keeps its number where what is in it stands by it
/// (`within`: whether something is in a place, and whether that is a body): a body, or a thing where the facts put one.
/// Then its row holds 0, and a put is told so ([`sim::forms::amounts::no_point`]).
///
/// None when nothing is to be changed, so a start after writes none. None too for one that goes by another kind's entry,
/// and for one that lists no point at all, as somebody said it has none. A smaller one of its kind gets no place: where
/// the entry has it may be beside it. That is one which lists fewer places than the facts gave its kind: one of the facts
/// (`seeded`), or one whose own points are not its entry's. A body's place is left out: who sits there is held by the
/// entry.
pub fn added_slot_rows(
    of: &KindPlaces,
    fields: &BTreeMap<u64, Value>,
    seeded: bool,
    within: &dyn Fn(u64) -> Option<bool>,
) -> Option<Value> {
    let number = |r: &Value| match r {
        Value::Array(c) => match c.first() {
            Some(Value::Uint(n)) => Some(*n),
            _ => None,
        },
        _ => None,
    };
    let point = |r: &Value| -> Option<[i64; 4]> {
        let Value::Array(c) = r else { return None };
        let mm = |v: &Value| match v {
            Value::Uint(v) => i64::try_from(*v).ok(),
            Value::Nint(v) => i64::try_from(*v).ok().map(|v| -v - 1),
            _ => None,
        };
        Some([
            mm(c.get(1)?)?,
            mm(c.get(2)?)?,
            mm(c.get(3)?)?,
            mm(c.get(4)?)?,
        ])
    };
    let no_place = |r: &Value| {
        let (Some(laid), Some(at)) = (of.laid, point(r)) else {
            return false;
        };
        laid.others.contains(&at)
    };
    let Some(Value::Array(had)) = fields.get(&sim::ground::scene::F_SLOTS) else {
        return None;
    };
    let listed: BTreeMap<u64, &Value> = had.iter().filter_map(|r| Some((number(r)?, r))).collect();
    let wanted = |n: &u64| listed.get(n).is_none_or(|r| no_place(r));
    if listed.is_empty()
        || !of.pointed.iter().any(wanted)
        || import_eden::entry_name(of.kind, fields) != plain(of.kind)
    {
        return None;
    }
    let laid_out = import_eden::slot_rows_on_outline(of.kind, of.entry, fields);
    let Value::Array(all) = laid_out.as_ref().unwrap_or(of.rows) else {
        return None;
    };
    let scale = match fields.get(&import_eden::F_SCALE) {
        Some(Value::Uint(ppm)) if laid_out.is_none() => *ppm,
        _ => 1_000_000,
    };
    let by_entry: BTreeMap<u64, Value> = (all.iter())
        .filter_map(|r| Some((number(r)?, row_at_scale(r, scale))))
        .collect();
    let its_own = |n: u64, r: &Value| by_entry.get(&n).is_none_or(|e| point(e) == point(r));

    let mut out = had.clone();
    let slots = of
        .entry
        .get("slots")
        .and_then(Json::obj)
        .map_or(0, <[_]>::len) as u64;
    let mut last = listed.keys().last().copied().unwrap_or(0).max(slots);
    for r in &mut out {
        let Some(n) = number(&*r).filter(|n| of.pointed.contains(n)) else {
            continue;
        };
        if !no_place(&*r) || its_own(n, &*r) {
            continue;
        }
        let at = point(&*r);
        let put_there = of
            .laid
            .zip(at)
            .is_some_and(|(laid, at)| laid.filled.contains(&at));
        let stays = within(n).is_some_and(|body| body || put_there);
        let Value::Array(cells) = r else { continue };
        if stays {
            if let Some(most) = cells.get_mut(5) {
                *most = Value::Uint(0);
            }
        } else {
            last += 1;
            cells[0] = Value::Uint(last);
        }
    }
    let has: BTreeSet<u64> = out.iter().filter_map(number).collect();
    let missing: Vec<u64> = of.pointed.difference(&has).copied().collect();
    let fewer = of
        .laid
        .is_some_and(|l| missing.iter().any(|n| l.places.contains(n)));
    let as_entered = || listed.iter().all(|(n, r)| no_place(r) || its_own(*n, r));
    if !fewer || (!seeded && as_entered()) {
        out.extend(missing.iter().filter_map(|n| by_entry.get(n).cloned()));
    }
    (out != *had).then_some(Value::Array(out))
}

/// A slot's row (`replica::kinds::defined::slots_of`) at `ppm` parts per million: its point, how far what hangs in it
/// hangs and its places are lengths; its number, turn, count and way of hanging are not.
fn row_at_scale(row: &Value, ppm: u64) -> Value {
    let Value::Array(cells) = row else {
        return row.clone();
    };
    let of = |v: u64| u64::try_from(u128::from(v) * u128::from(ppm) / 1_000_000).unwrap_or(v);
    let cells = cells.iter().enumerate().map(|(k, c)| match (k, c) {
        (0 | 4 | 5 | 7, _) => c.clone(),
        (_, Value::Uint(v)) => Value::Uint(of(*v)),
        (_, Value::Nint(v)) => match of(*v + 1) {
            0 => Value::Uint(0),
            v => Value::Nint(v - 1),
        },
        _ => c.clone(),
    });
    Value::Array(cells.collect())
}

/// A lift's way, found: none for a straight way, else the poses of one that turns the load, or its refusal.
pub type Way = R<Option<Vec<turn::Ends>>>;

/// A lift's way (0.135 R2, off the clock): a lift that names where its front goes has its way swept and, when the
/// straight way clips, a way that turns the load searched ([`Load::way_to`]) on a thread of its own, never on the
/// world's clock. The lift is answered when the way comes back, in the order the ways were asked; in lockstep the
/// clock waits for it before the next tick, as for every check, so the same inputs land the lift at the same tick.
/// The same inputs give the same way on any thread.
#[derive(Clone, Debug)]
pub struct WayAsk {
    /// The lift's intent.
    pub intent: Id,
    pub load: Load,
    pub fixed: Arc<Fixed>,
    /// Where the front and the back carriers stand, and where the front goes, on the open ground's plan, µm.
    pub front: [i64; 2],
    pub back: [i64; 2],
    pub to: [i64; 2],
    /// Where the back goes, when the whole pose is asked for (#7793, a take-apart crew's way to where its part is
    /// laid): `intent` is then the crew.
    pub back_to: Option<[i64; 2]>,
}

/// How many poses a take-apart crew's way may try (#7793): it goes round the assembly it takes down, a longer way than
/// through a door, and nobody waits for its answer.
const LAY_BUDGET: usize = 20_000;

/// #7793: a take-apart crew's way to where its part is laid.
pub(crate) struct LayWay {
    /// Where its front and its back go.
    pub(crate) to: ([i64; 2], [i64; 2]),
    /// None while it is searched, off the clock.
    pub(crate) way: Option<Way>,
    /// Which of its poses the crew walks to next.
    pub(crate) next: usize,
}

impl WayAsk {
    /// The sweep and the search, off the clock.
    pub fn search(&self) -> Way {
        if let Some(back) = self.back_to {
            let (from, to) = ((self.front, self.back), (self.to, back));
            return turn::way_between(&self.load, &self.fixed, from, to, LAY_BUDGET);
        }
        self.load
            .way_to(&self.fixed, self.front, self.back, self.to)
    }

    /// Whether `other` asks the same search.
    pub(super) fn same(&self, other: &WayAsk) -> bool {
        (self.intent, self.load, self.front, self.back)
            == (other.intent, other.load, other.front, other.back)
            && (self.to, self.back_to) == (other.to, other.back_to)
            && *self.fixed == *other.fixed
    }
}

/// The loads, their grips and the raises a world's entries state, by plain kind, read once at its start (0.135 C2,
/// #7136). An entry that states none of them is left out. One whose load, grips or raise does not read is kept as
/// unread, `entry.unread` with the kind, what of it does not read and the reader's reason: the world runs, says so at
/// its start, and refuses that kind's carries, lifts, takes and raises by that name, never failing later in a carry.
/// The repository's own entries are read the same way before a release (`sim/tests/stated_loads.rs`).
#[derive(Clone, Debug, Default)]
pub struct Stated {
    pub(super) loads: BTreeMap<String, Load>,
    pub(super) grips: BTreeMap<String, Vec<Grip>>,
    pub(super) hand_overs: BTreeMap<String, Vec<Grip>>,
    pub(super) raises: BTreeMap<String, sim::activity::carry::raise::Spec>,
    pub(super) unread: BTreeMap<String, Refusal>,
    /// #11180: by activity kind, the roles nobody can take here ([`crate::activity_kinds::newer_roles`]).
    pub(super) newer: sim::activity::Newer,
}

/// #8867: each kind of `kinds` that says no hands takes the hands its entry's `motion` says, by full name or plain.
/// A kind a world imported carries no section 18 in its line, so a two-handed thing counted as one in the hands
/// it filled while the form's needs, which read the entry, counted two.
///
/// #8935: `filled` names the kinds an earlier call filled; each is cleared first and read again from `entries` as they
/// are now, so a changed entry is followed (one that no longer says how it is held leaves its kind saying none), and
/// a kind whose own line says its hands is never touched.
pub(super) fn held_in_hands(
    kinds: &mut BTreeMap<String, replica::world_model::Kind>,
    entries: &Json,
    filled: &mut BTreeSet<String>,
) {
    for name in std::mem::take(filled) {
        if let Some(k) = kinds.get_mut(&name) {
            k.hands = None;
        }
    }
    for (name, kind) in kinds.iter_mut().filter(|(_, k)| k.hands.is_none()) {
        let how = entries
            .get(name)
            .or_else(|| entries.get(plain(name)))
            .and_then(|e| e.get("motion"))
            .and_then(|m| m.get("how"))
            .and_then(Json::str);
        kind.hands = match how {
            Some("one_hand") => Some(1),
            Some("two_hands") => Some(2),
            _ => None,
        };
        if kind.hands.is_some() {
            filled.insert(name.clone());
        }
    }
}

pub(super) trait ByRevision<T> {
    fn for_kind(&self, full: &str) -> Option<&T>;
}

impl<T> ByRevision<T> for BTreeMap<String, T> {
    fn for_kind(&self, full: &str) -> Option<&T> {
        self.get(full).or_else(|| self.get(plain(full)))
    }
}

impl Stated {
    /// Two ordinary grips may suffice for a lift, even without a stated crew.
    /// Those entries can change shape between revisions. Never pool their loads.
    pub fn for_tree(entries: &Json, tree: &Tree) -> Self {
        let mut out = Self::read(entries);
        out.newer = crate::activity_kinds::newer_roles(tree);
        for (_, full, bytes) in replica::kinds::defined::nodes(tree) {
            if entries.get(plain(&full)).is_none()
                && let Some(d) = replica::kinds::defined::stored(&full, &bytes)
                && let Ok(load) = Load::of(&d.entry)
                && let Ok(g) = grips::grips_of(&d.entry)
                && let Ok(over) = grips::hand_overs_of(&d.entry)
            {
                out.loads.insert(full.clone(), load);
                out.hand_overs.insert(full.clone(), over);
                out.grips.insert(full, g);
            }
        }
        out
    }

    /// What `entries` (the world's kinds, an object of entries) state, and why each that does not read does not.
    pub fn read(entries: &Json) -> Stated {
        let mut stated = Stated::default();
        for (_, e) in entries.obj().unwrap_or(&[]) {
            let Some(kind) = e.get("kind").and_then(Json::str) else {
                continue;
            };
            let unread = |what: &'static str| {
                move |why: String| {
                    refusal(
                        "entry.unread",
                        format!(
                            "kind {kind}: {what}: {why}; it is not carried, lifted, taken or raised"
                        ),
                    )
                }
            };
            let read = || -> R<_> {
                let raise = sim::activity::carry::raise::Spec::stated(e)
                    .map_err(unread("its raise does not read"))?;
                let load = match Load::stated(e).map_err(unread("its load does not read"))? {
                    Some(load) => Some((
                        load,
                        grips::grips_of(e).map_err(unread("its grips do not read"))?,
                        grips::hand_overs_of(e).map_err(unread("its grips do not read"))?,
                    )),
                    None => None,
                };
                Ok((raise, load))
            };
            match read() {
                Ok((raise, load)) => {
                    if let Some(spec) = raise {
                        stated.raises.insert(kind.to_owned(), spec);
                    }
                    if let Some((load, g, over)) = load {
                        stated.loads.insert(kind.to_owned(), load);
                        stated.hand_overs.insert(kind.to_owned(), over);
                        stated.grips.insert(kind.to_owned(), g);
                    }
                }
                Err(why) => {
                    stated.unread.insert(kind.to_owned(), why);
                }
            }
        }
        stated
    }

    /// Each kind whose entry does not read, with its `entry.unread`.
    pub fn unread(&self) -> &BTreeMap<String, Refusal> {
        &self.unread
    }
}
