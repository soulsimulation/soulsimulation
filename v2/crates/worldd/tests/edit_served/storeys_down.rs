//! #9142: the way down from two floors. The creator sets a whole assembly up, each part with the place it lay at
//! before (what a crew's take writes on it), and five or six Souls each send one join of its take-apart. Nobody sends
//! anything after that. The run says every part as it comes out and as it lies again, and every wait as it is said.
//! Where nothing comes out any more it says what is left, who holds what, who stands where, and the reason the
//! take-apart gives.
//!
//! The row of two bays and two storeys whole, its lower storey alone (nothing of it goes past a floor), and a long
//! chest on a post over a stage, which is no rack: two on the ground do not reach it, and one on the stage does.
use super::hand_up::bears;
use super::held_unstuck::carried_pose;
use super::member_bay::{field, place, slot_kind};
use super::member_storeys::{LOWER, lies};
use super::member_unloaded::flat;
use super::member_wait::edit_more;
use super::*;
use replica::effects::{Change, Part, read_id};
use replica::rules::json::Value as J;
use replica::world_model::{plain, show};
use sim::activity::carry::grips::RETURN;
use sim::activity::carry::{F_ORIGIN, origin_taken};
use sim::ground::scene::{FLOOR, floors_held, stood_on, xform_to};
use std::collections::BTreeSet;
use worldd::assembly::in_slot;
use worldd::engine::holds_on;
use worldd::engine::steps::F_MEMBER_ACTIVITY;

/// A take-apart nothing comes out of for this long has stopped. A bound on the test, not a rule of the build.
const STOPPED: Duration = Duration::from_secs(240);
/// How long nothing goes in or is lifted any more for a build to be at rest that goes without the place of one who stays
/// for good.
const FOR_GOOD: Duration = Duration::from_secs(230);
/// The run takes no more real time than this.
const REAL_MOST: Duration = Duration::from_secs(75 * 60);
/// How long one who was asked to make room has to answer, µs of world time: from then, or from its first act since.
const ANSWERS: i64 = 60_000_000;
/// How soon the next part is out once nobody keeps it in its place any more.
const GOES_ON: Duration = Duration::from_secs(120);

/// The activity that takes the assembly at `site` down, as a client that is asked to join that finds it: of those that the
/// assembly's own entry admits, the one that gives its members their work and has the parts come out.
fn take_down_of(w: &Seeded, site: Id) -> String {
    let (copy, _) = served_copy(w);
    let t = copy.tree();
    let node = t.handle(site).and_then(|h| t.node(h)).unwrap();
    let entries = seeded_entries(w);
    let entry = |kind: &str| Some(&entries.iter().find(|(k, _)| k == kind)?.1);
    let says = |e: &J, field: &str, what: &str| {
        let default = |e: &J| Some(e.get("state")?.get(field)?.get("default")?.str()? == what);
        default(e) == Some(true)
    };
    let kind = plain(node.kind().as_str());
    let of = entry(kind).and_then(|e| e.get("children")?.obj());
    let mut admits = of
        .into_iter()
        .flatten()
        .filter_map(|(_, c)| c.get("kind")?.str());
    let down = admits.find(|k| {
        let e = k.strip_suffix("_activity").and_then(entry);
        e.is_some_and(|e| says(e, "member_steps", "assembly") && says(e, "member_parts", "out"))
    });
    down.unwrap_or_else(|| panic!("{kind} admits no take-down"))
        .to_owned()
}

/// The world's log read on from where it was, and the world as it stands there.
pub(super) struct Reader {
    log: std::fs::File,
    base: Vec<u8>,
    cursor: sim::log::At,
    pub(super) copy: replica::apply::Replica,
}

impl Reader {
    /// From now on, while nothing happens in the world.
    pub(super) fn new(w: &Seeded) -> Reader {
        let (copy, _) = served_copy(w);
        let mut log = std::fs::File::open(w.dir.join("log")).unwrap();
        let mut base = Vec::new();
        log.read_to_end(&mut base).unwrap();
        let start = sim::log::recover(&base).unwrap();
        let cursor = sim::log::At {
            record: start.first + start.records.len() as u64,
            offset: start.end as u64,
            crc: start.last_crc,
        };
        Reader {
            log,
            base,
            cursor,
            copy,
        }
    }

    /// What was written since, taken into the copy.
    pub(super) fn read_on(&mut self) -> Vec<Part> {
        let mut tail = Vec::new();
        self.log.read_to_end(&mut tail).unwrap();
        let chunk = sim::log::recover_from(&self.base, &tail, self.cursor)
            .unwrap()
            .unwrap();
        self.cursor = sim::log::At {
            record: chunk.first + chunk.records.len() as u64,
            offset: chunk.end as u64,
            crc: chunk.last_crc,
        };
        let parts: Vec<Part> = (chunk.records.iter())
            .filter(|r| !sim::recorder::is_input(r))
            .map(|r| Part::read(r).unwrap())
            .collect();
        for part in parts.iter().filter(|p| !p.effects.is_empty()) {
            self.copy.apply(part).unwrap();
        }
        parts
    }
}

/// The scratch folder of a row, removed with it: kept only when the row is red. Made before what is served in it, so that
/// it goes last.
pub(super) struct Folder(pub(super) std::path::PathBuf);

impl Drop for Folder {
    fn drop(&mut self) {
        if !std::thread::panicking() {
            let _ = std::fs::remove_dir_all(&self.0);
        }
    }
}

/// An assembly set up whole, and its take-apart joined by everybody.
struct Down {
    w: Seeded,
    _server: Served,
    hands: Vec<Hand>,
    bodies: Vec<Id>,
    site: Id,
    apart: Id,
    /// Each part in its place, by the place's number, with the place's name.
    parts: BTreeMap<u64, (Id, String)>,
    read: Reader,
    /// The last so many of them have nothing to do with it.
    others: usize,
    /// Who of those says that it stays, once it was asked aside.
    stays: bool,
    /// It was invited to the take-apart too, and has not answered.
    invited: bool,
    /// They stand up on it.
    up: bool,
    /// Without them led off, up there by a walk down, it does not come down.
    leads: bool,
    /// They answer: with a word in the last second of their minute, and on the ladder, led down after the next one, that
    /// they stay.
    answers: bool,
    /// They never answer, and do something every half a minute: a word, then a wave, and so on.
    restless: bool,
    /// They come down when asked, to where they are told: otherwise they never move.
    comes: bool,
    /// The places that the part of each place is joined to: those hold it up.
    rests: BTreeMap<String, Vec<String>>,
    /// Where they stay up on it, what they come down by, besides what they stand on.
    by: &'static [&'static str],
    /// So many parts are out at least before who stays goes.
    least: usize,
    /// Where each was told to go last, by its node there.
    told: std::cell::RefCell<BTreeMap<Id, replica::intents::Stand>>,
    /// When the last of them did anything by itself first after it was asked last, world time µs, and the tick of that
    /// asking.
    acted: std::cell::Cell<Option<i64>>,
    asked_at: std::cell::Cell<i64>,
    /// Each who was asked aside, and each who was led, when, world time µs.
    asked: std::cell::RefCell<Vec<(i64, Id)>>,
    led: std::cell::RefCell<Vec<(i64, Id)>>,
    /// The last of all, for it goes last.
    _folder: Folder,
}

/// Where the part of a place lay before, mm from the site, and its turn; none for a part that nobody carries.
type Lay<'a> = &'a dyn Fn(&str) -> Option<(i64, i64, i64)>;

/// What lies there before anybody joins: the part of a place, out of it already, or another thing by its kind; where, µm
/// from the site, and its turn.
type Left<'a> = (&'a str, (i64, i64, i64), i64);

/// The first `set` places of the entry `file` (one of the content's constructions, or one of `more`) filled by the
/// creator, or, `built`, by the Souls themselves out of parts that lie there; and a take-apart of it joined by `souls`
/// Souls. `up`: the place whose floor all of them stand on as they join.
fn set_up(
    tag: &str,
    plan: (&str, &[(&str, String)]),
    set: (usize, u64, Option<&str>),
    lay: Lay<'_>,
    built: bool,
) -> Down {
    set_up_as(tag, plan, set, lay, built, (&|_| None, &[], 0))
}

/// [`set_up`], with the parts of the places after the first `set` lying where `rest` has them, and each Soul in turn
/// walked to its place of `stand`, mm from the site, before anybody joins. The last `others` of them never do.
fn set_up_as(
    tag: &str,
    plan: (&str, &[(&str, String)]),
    (set, souls, up): (usize, u64, Option<&str>),
    lay: Lay<'_>,
    built: bool,
    (rest, stand, others): (Lay<'_>, &[(i64, i64)], usize),
) -> Down {
    let built = built.then_some(None);
    comes_up_first(
        tag,
        plan,
        (set, souls, up),
        lay,
        built,
        (rest, stand, others),
        (false, &[]),
    )
    .expect("all of it stands")
}

/// The parts of the plan's first `set` places lie on the ground and go up, past the last of `souls`, who stands in the way
/// at the last of `stand` and does `past`.
fn goes_up_past(
    tag: &str,
    plan: (&str, &[(&str, String)]),
    (set, souls): (usize, u64),
    lay: Lay<'_>,
    stand: &[(i64, i64)],
    past: Past,
) {
    let on = (&(|_: &str| None) as Lay<'_>, stand, 1);
    let built = Some(Some(past));
    comes_up_first(tag, plan, (set, souls, None), lay, built, on, (false, &[]));
}

/// [`set_up_as`], its parts put up by the Souls first where `built` is stated. None for a way up past somebody: that is all.
/// `invites`: the first offers the take-apart to the second and to the last, who has no part in it. Nobody accepts: who
/// takes part joins by itself. `left` lies there already where nothing is `built`.
fn comes_up_first(
    tag: &str,
    (file, more): (&str, &[(&str, String)]),
    (set, souls, up): (usize, u64, Option<&str>),
    lay: Lay<'_>,
    built: Option<Option<Past>>,
    (rest, stand, others): (Lay<'_>, &[(i64, i64)], usize),
    (invites, left): (bool, &[Left<'_>]),
) -> Option<Down> {
    let folder = Folder(scratch(tag));
    let d = folder.0.clone();
    let kinds = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../../content/kinds");
    let entries = d.join("entries");
    std::fs::create_dir(&entries).unwrap();
    for group in ["construction", "carpentry"] {
        for f in std::fs::read_dir(kinds.join(group)).unwrap() {
            let f = f.unwrap();
            if f.path().extension().is_some_and(|x| x == "json") {
                std::fs::copy(f.path(), entries.join(f.file_name())).unwrap();
            }
        }
    }
    for (from, to) in [
        ("body/humanoid.json", "humanoid.json"),
        ("seating/stool.json", "stool.json"),
        ("together/hold_hands.json", "hold_hands.json"),
    ] {
        std::fs::copy(kinds.join(from), entries.join(to)).unwrap();
    }
    for (name, text) in more {
        std::fs::write(entries.join(format!("{name}.json")), text).unwrap();
    }
    let path = entries.join(format!("{file}.json"));
    let text = std::fs::read_to_string(&path).unwrap();
    let plan = json::parse(&text).unwrap();
    let (slots, out) = (plan.get("slots").and_then(J::obj).unwrap()).split_at(set);

    let (x, z) = (testworld::SITE_X, testworld::YARD_Z);
    let w = seed_entries(
        &d,
        &testworld::generate(1, 0).unwrap().text,
        souls,
        (x / 1000 - 9, z / 1000),
        Some(&entries),
    );
    if tag.contains("-mixed") {
        of_heights(&w, &MIXED);
    } else if tag.contains("-nearly") {
        of_heights(&w, &NEARLY);
    }
    let author = creator(0xe6);
    static_creator(&w, author.0);
    let socket = d.join("s");
    let server = serve_clocked(&w, &socket);
    server.line("listening ", 120);
    let (_, rules) = served_copy(&w);
    let loose = |kind: &str, dx: i64, dz: i64, yaw: i64, n: usize| {
        let mut op = on_ground(&w, &rules, kind, ((x + dx) * 1000, (z + dz) * 1000));
        let Op::Place { name, at, .. } = &mut op else {
            unreachable!()
        };
        *name = n as u64;
        at.orientation = Quat::from_yaw_mdeg(yaw).unwrap();
        op
    };

    // Every part lies by the site first: where the world has it there is where it lay.
    let mut ops = vec![loose(field(&plan, "kind"), 0, 0, 0, 1)];
    let mut lying = BTreeMap::new();
    for (k, (label, slot)) in (1u64..).zip(slots) {
        if let Some((dx, dz, yaw)) = lay(label) {
            ops.push(loose(slot_kind(slot), dx, dz, yaw, ops.len() + 1));
            lying.insert(k, ops.len() as u64);
        }
    }
    for (label, slot) in out {
        if let Some((dx, dz, yaw)) = rest(label) {
            ops.push(loose(slot_kind(slot), dx, dz, yaw, ops.len() + 1));
        }
    }
    if let (Some(Some(Past::Round(Still::OnAStool))), Some((dx, dz))) = (built, stand.last()) {
        ops.push(loose("eden:stool", dx + 200, dz - 2_700, 0, ops.len() + 1));
    }
    // The test world's open ground ends with the last 16 m square a thing reaches: stools far out keep it open.
    for dx in [-12_500, 0, 12_500] {
        for dz in [-13_000, 11_000] {
            ops.push(loose("eden:stool", dx, dz, 0, ops.len() + 1));
        }
    }
    let ids = place(&w, &socket, author, &ops);
    let site = ids[&1];
    if built.is_none() {
        let (copy, _) = served_copy(&w);
        let lay_at: BTreeMap<u64, Value> = lying
            .iter()
            .map(|(k, n)| match origin_taken(copy.tree(), ids[n]) {
                Some(Change::Set { to, .. }) => (*k, to),
                other => panic!("place {k}: {other:?}"),
            })
            .collect();
        let gone = lying.values().map(|n| Op::Remove {
            node: Ref::Node(ids[n]),
        });
        edit_more(&w, &socket, author, &gone.collect::<Vec<_>>());
        let ops: Vec<Op> = (1u64..)
            .zip(slots)
            .filter(|(_, (label, _))| left.iter().all(|(l, ..)| l != label))
            .map(|(k, (_, slot))| {
                let mut op = loose(slot_kind(slot), 0, 0, 0, k as usize);
                let Op::Place {
                    parent, at, fields, ..
                } = &mut op
                else {
                    unreachable!()
                };
                *parent = Ref::Node(site);
                *at = Spot {
                    slot: Some(k),
                    position: Vec3::ZERO,
                    orientation: Quat::IDENTITY,
                    support: Support::Slot,
                };
                fields.extend(lay_at.get(&k).map(|v| (F_ORIGIN, v.clone())));
                op
            })
            .collect();
        edit_more(&w, &socket, author, &ops);
        let part = |label: &str| slots.iter().find(|(l, _)| l == label).map(|(_, s)| s);
        let ops: Vec<Op> = (1..)
            .zip(left)
            .map(|(n, (what, by, yaw))| {
                let mut op = loose(part(what).map_or(what, slot_kind), 0, 0, *yaw, n);
                let Op::Place { at, .. } = &mut op else {
                    unreachable!()
                };
                at.position = v3(x * 1000 + by.0, by.1, z * 1000 + by.2);
                op
            })
            .collect();
        if !ops.is_empty() {
            edit_more(&w, &socket, author, &ops);
        }
    }

    let mut hands: Vec<Hand> = w.souls.iter().map(|s| Hand::new(&socket, &w, *s)).collect();
    if let Some(past) = built {
        for (h, (dx, dz)) in hands.iter_mut().zip(stand) {
            h.walk_to(w.ground, v3((x + dx) * 1000, 0, (z + dz) * 1000));
            let got = socket_end(&mut h.s);
            assert_eq!(got.kind, 1, "goes to its place: {got:?}");
        }
        goes_up(&w, &mut hands, site, set, past);
        if past.is_some() {
            return None;
        }
    }
    let read = Reader::new(&w);
    if let Some(up) = up {
        let k = slots.iter().position(|(label, _)| label == up).expect(up) as u64 + 1;
        let t = read.copy.tree();
        let part = t.handle(in_slot(t, site, k).expect(up)).unwrap();
        let mut on = t.children(part).unwrap().iter().filter_map(|h| t.node(*h));
        let floor = on
            .find(|n| plain(n.kind().as_str()) == FLOOR)
            .expect("a floor")
            .id();
        for (k, h) in (0i64..).zip(&mut hands) {
            // The farthest from its steps first: none has to go past another.
            h.walk_to(floor, v3(500_000, 0, -2_000_000 + k * 900_000));
            let got = socket_end(&mut h.s);
            assert_eq!(got.kind, 1, "Soul {k} goes up: {got:?}");
        }
    }
    for (k, (h, (dx, dz))) in hands.iter_mut().zip(stand).enumerate() {
        h.walk_to(w.ground, v3((x + dx) * 1000, 0, (z + dz) * 1000));
        let got = socket_end(&mut h.s);
        assert_eq!(got.kind, 1, "Soul {k} goes to its place: {got:?}");
    }
    let kind = take_down_of(&w, site);
    let pin = pinned_activity(&w, &kind);
    let got = if invites {
        let to = [1, hands.len() - 1].map(|k| body_of(&w, w.souls[k]).to_value());
        let role = Value::Text(Name::new("mars:front").unwrap());
        let offer = [(1, pin), (2, role), (3, Value::Array(to.into()))];
        hands[0].act("activity:offer", site, offer.into())
    } else {
        hands[0].act("activity:propose", site, BTreeMap::from([(1, pin)]))
    };
    assert_eq!(got.kind, 1, "{got:?}");
    let apart = created_by(&w, &got.entries, &format!("{kind}@"));
    let join = hands.len() - others;
    let joining = hands.iter_mut().take(join).enumerate();
    for (k, h) in joining.skip(usize::from(invites)) {
        let got = h.act("activity:join", apart, BTreeMap::new());
        assert_eq!(got.kind, 1, "Soul {k}: {got:?}");
    }
    let parts = (1u64..)
        .zip(slots)
        .filter(|(_, (label, _))| left.iter().all(|(l, ..)| l != label))
        .map(|(k, (label, _))| {
            let id = in_slot(read.copy.tree(), site, k).unwrap_or_else(|| panic!("{label} is set"));
            (k, (id, label.clone()))
        })
        .collect();
    Some(Down {
        bodies: w.souls.iter().map(|s| body_of(&w, *s)).collect(),
        w,
        _server: server,
        hands,
        site,
        apart,
        parts,
        read,
        others,
        stays: false,
        invited: invites,
        up: false,
        leads: false,
        answers: false,
        restless: false,
        comes: false,
        rests: slots
            .iter()
            .map(|(label, slot)| (label.clone(), joined_to(slot)))
            .collect(),
        by: &[],
        least: 0,
        told: std::cell::RefCell::default(),
        acted: std::cell::Cell::default(),
        asked_at: std::cell::Cell::default(),
        asked: Default::default(),
        led: Default::default(),
        _folder: folder,
    })
}

/// Six as tall as people are, mm: no two of them alike.
const MIXED: [i64; 6] = [1_720, 1_840, 1_750, 1_700, 1_800, 1_760];

/// Six of nearly one height: each may go in another's stead almost everywhere, and yet no two are alike.
const NEARLY: [i64; 6] = [1_750, 1_800, 1_760, 1_750, 1_780, 1_770];

/// The Souls of `w`, which isn't served yet, are as tall as `heights` has them, mm.
fn of_heights(w: &Seeded, heights: &[i64]) {
    let look = |(k, high): (usize, &i64)| {
        let hash = format!("{:02x}", k + 1).repeat(32);
        format!(
            r#"{{"preset":"soul-{k}","hash":"{hash}","size":"standard","height":{high},"hover":0}}"#
        )
    };
    let looks: Vec<String> = heights.iter().enumerate().map(look).collect();
    let looks = looks.join(",");
    let text = format!(r#"{{"format":"souls/bodies/1","bodies":[{looks}]}}"#);
    std::fs::write(w.dir.join("bodies.json"), text).unwrap();
    let file = w.dir.join("world.json");
    let mut world = json::parse(&std::fs::read_to_string(&file).unwrap()).unwrap();
    let mut rows = world.get("souls").and_then(J::arr).unwrap().to_vec();
    assert_eq!(rows.len(), heights.len(), "SETUP: one height for each");
    for (k, row) in rows.iter_mut().enumerate() {
        let J::Arr(row) = row else {
            panic!("a soul's row")
        };
        assert_eq!(row.len(), 3);
        row.push(J::s(&format!("soul-{k}")));
    }
    super::member_steps::set(&mut world, "souls", J::Arr(rows));
    std::fs::write(file, world.to_json()).unwrap();
}

/// The places that the entry `slot` of a place joins its part to.
fn joined_to(slot: &J) -> Vec<String> {
    let joins = slot.get("joins").and_then(J::arr).unwrap_or(&[]);
    let to = |j: &J| j.get("to").and_then(J::str).map(str::to_owned);
    joins.iter().filter_map(to).collect()
}

/// What somebody who has nothing to do with a build does once it asks them aside.
#[derive(Clone, Copy, Debug, PartialEq)]
enum Past {
    /// Nothing at all.
    Silent,
    /// They go where they are told to.
    Goes,
    /// They say that they stay, and go once nothing more has gone in for two and a half minutes, so many parts at least in.
    Stays(usize),
    /// They say that they stay, and never go: just so many parts go in, and then the build says so and is at rest.
    StaysForGood(usize),
    /// They sit there on the ground, and say nothing.
    Sits,
    /// They do yoga there by themselves, for an hour if nobody stops them, and say nothing.
    Busy,
    /// They hold another's hand there and say nothing; once asked twice, that they let go of each other is up to them.
    HoldsHands,
    /// They are at this on the way of a part, where nothing goes in, and say nothing: all of it goes up round them, and
    /// nobody moves them.
    Round(Still),
}

/// What somebody is at who stays in a crew's way without a word.
#[derive(Clone, Copy, Debug, PartialEq)]
enum Still {
    /// Yoga by themselves, for an hour.
    Busy,
    /// They hold another's hand, who stands beside them.
    HoldsHands,
    /// They lie on the ground, as whoever sleeps there does.
    Lies,
    /// They sit on a stool of the world's.
    OnAStool,
}

impl Past {
    /// Whether another holds their hand.
    fn holds_hands(self) -> bool {
        matches!(self, Past::HoldsHands | Past::Round(Still::HoldsHands))
    }
}

/// What the ground needs who sits on it: the body's entry with a form of its own that settles it where it stands.
const RESTS: (&str, &str) = (
    "\"forms\": {",
    r#""forms": {"rest_here":{"who":"anyone","starts":"act","needs":[],"steps":[{"step":"settle","posture":"sit"}],"effects":[]},"#,
);

/// All of `hands` join one build of the plan at `site` and leave it once its first `set` places are filled: but for the
/// last of them with `past`, who stands in its way and does that.
fn goes_up(w: &Seeded, hands: &mut [Hand], site: Id, set: usize, past: Option<Past>) {
    let out = usize::from(past.is_some()) + usize::from(past.is_some_and(Past::holds_hands));
    let (hands, out) = hands.split_at_mut(hands.len() - out);
    let (seventh, friend) = out.split_last_mut().unzip();
    let mut other = seventh.zip(past);
    let other_body = other.as_ref().map(|(h, _)| body_of(w, h.soul));
    let mut held = None;
    match (&mut other, other_body) {
        (Some((h, Past::Sits | Past::Round(Still::Lies))), Some(me)) => {
            let got = h.act("eden:rest_here", me, BTreeMap::new());
            assert_eq!(got.kind, 1, "it settles: {got:?}");
        }
        (Some((h, Past::Busy | Past::Round(Still::Busy))), Some(me)) => {
            h.send_for("eden:yoga", Some(me), BTreeMap::new(), 3_600_000_000);
        }
        (Some((h, Past::Round(Still::OnAStool))), Some(me)) => {
            let (copy, _) = served_copy(w);
            let t = copy.tree();
            let stools = (t.children(t.handle(w.ground).unwrap()).unwrap().iter())
                .filter_map(|h| t.node(*h))
                .filter(|n| plain(n.kind().as_str()) == "eden:stool");
            let from = body_at(w, me);
            let near = stools.min_by_key(|n| flat(n.place().unwrap().position, from));
            let got = h.act("eden:sit", near.expect("a stool").id(), BTreeMap::new());
            assert_eq!(got.kind, 1, "it sits down: {got:?}");
        }
        (Some((h, Past::HoldsHands | Past::Round(Still::HoldsHands))), Some(me)) => {
            let kind = "eden:hold_hands_activity";
            let role = Value::Text(Name::new("eden:one").unwrap());
            let to = Value::Array(vec![me.to_value()]);
            let offer = BTreeMap::from([(1, pinned_activity(w, kind)), (2, role), (3, to)]);
            let friend = friend.and_then(|f| f.first_mut()).expect("whose hand");
            let got = friend.act("activity:offer", w.ground, offer);
            assert_eq!(got.kind, 1, "{got:?}");
            let both = created_by(w, &got.entries, &format!("{kind}@"));
            let got = h.act("activity:accept", both, BTreeMap::new());
            assert_eq!(got.kind, 1, "{got:?}");
            held = Some(both);
        }
        _ => {}
    }
    let round = matches!(past, Some(Past::Round(_)));
    if round {
        pass(w, Duration::from_secs(10));
    }
    let kind = "mars:carry_activity";
    let got = hands[0].act(
        "activity:propose",
        site,
        BTreeMap::from([(1, pinned_activity(w, kind))]),
    );
    assert_eq!(got.kind, 1, "{got:?}");
    let build = created_by(w, &got.entries, &format!("{kind}@"));
    for (k, h) in hands.iter_mut().enumerate() {
        let got = h.act("activity:join", build, BTreeMap::new());
        assert_eq!(got.kind, 1, "Soul {k}: {got:?}");
    }
    let mut read = Reader::new(w);
    let (from, mut progress, mut filled) = (world_tick(w), world_tick(w), 0);
    let (mut asked, mut led, mut said, mut gone) = (None, None, None, None);
    let mut lifted = world_tick(w);
    // One at something of its own has three minutes for it first, and is asked once more.
    let long = matches!(past, Some(Past::Busy | Past::HoldsHands));
    let stopped = if long || round { STOPPED * 2 } else { STOPPED };
    let mut twice = false;
    let bodies: Vec<Id> = hands.iter().map(|h| body_of(w, h.soul)).collect();
    let mut shown = 0;
    let mut told: Option<String> = None;
    let stood = other_body.map(|b| body_at(w, b));
    while filled < set {
        let news = read.read_on();
        let events = news.iter().flat_map(|p| &p.effects).flat_map(|e| {
            let of = e.events.iter().flatten();
            of.map(|v| (e.envelope.at, v))
        });
        for (when, v) in events {
            let at = world_tick(w) - from;
            if v.name.as_str() == "souls:carry-track" && past.is_some() {
                println!("tick {at} {:?}", v.fields.get(&3));
                lifted = world_tick(w);
            }
            let who = v.fields.get(&3).and_then(|v| read_id(v).ok());
            if other_body.is_none() || who != other_body {
                continue;
            }
            match v.name.as_str() {
                "souls:make-way" if v.fields.contains_key(&8) => {
                    println!("tick {at} ASKS, to {:?}", v.fields.get(&7));
                    if v.fields.contains_key(&9) {
                        let first = asked.expect("asked before");
                        let later = when - first;
                        assert!((long || round) && later >= 3 * ANSWERS, "{later} µs");
                        twice = true;
                    }
                    asked = Some(when);
                    let to = v
                        .fields
                        .get(&7)
                        .and_then(replica::intents::Stand::from_value);
                    let (h, does) = other.as_mut().expect("the one who is asked");
                    match (*does, to) {
                        (Past::Goes, Some(to)) => {
                            h.walk_to(to.on, Vec3::new(to.at[0], to.at[1], to.at[2]));
                        }
                        (Past::Stays(_) | Past::StaysForGood(_), _) if said.is_none() => {
                            let got = h.act("activity:decline", build, BTreeMap::new());
                            assert_eq!(got.kind, 1, "it says that it stays: {got:?}");
                            said = Some(world_tick(w));
                        }
                        _ => {}
                    }
                }
                "souls:step-aside" if v.fields.contains_key(&6) => {
                    println!("tick {at} LEADS {:?}", v.fields.get(&6));
                    let asked = asked.expect("asked first");
                    assert!(when - asked >= ANSWERS, "led {} µs after", when - asked);
                    assert!(said.is_none(), "it said that it stays");
                    led = Some(when);
                }
                _ => {}
            }
        }
        let t = read.copy.tree();
        let says = super::teardown::says_in(t, build);
        if says != told {
            println!("tick {} SAYS {says:?}", world_tick(w) - from);
            told = says;
        }
        if past.is_some()
            && world_since(w, progress) > Duration::from_secs(60)
            && world_since(w, shown.max(progress)) > Duration::from_secs(30)
        {
            shown = world_tick(w);
            println!("tick {} STILL at {filled}, says {told:?}", shown - from);
            for b in bodies.iter().copied().chain(other_body) {
                let load = sim::slots::hands::on_load(t, b);
                let its = load.map(|l| (l.activity, l.load));
                let words = its.map(|(a, l)| {
                    let at = place_in(t, w.ground, l).2;
                    (show(l), at, super::teardown::says_in(t, a))
                });
                println!("  {} at {:?} has {words:?}", show(b), body_at(w, b));
            }
        }
        if let Some((h, Past::Stays(least))) = other.as_mut()
            && gone.is_none()
            && said.is_some()
            && world_since(w, progress) > Duration::from_secs(150)
        {
            let who = show(other_body.expect("it has a body"));
            let named = told.as_ref().is_some_and(|s| s.contains(&who));
            assert!(named, "{who} is not named: {told:?}");
            assert!(filled >= *least, "what does not need its place: {filled}");
            println!("tick {} GOES {who}, {filled} in", world_tick(w) - from);
            let far = v3(
                testworld::SITE_X * 1000,
                0,
                testworld::YARD_Z * 1000 - 10_500_000,
            );
            h.walk_to(w.ground, far);
            (gone, progress) = (Some((world_tick(w), filled)), world_tick(w));
        }
        // Nobody parts the two; they let go of each other once the build says that it waits for that.
        if let (Some((h, _)), Some(both)) = (&mut other, held)
            && told
                .as_ref()
                .is_some_and(|s| s.contains(" is still at something with others."))
        {
            assert!(led.is_none() && twice, "asked twice, and not led");
            assert_eq!(other_body.map(|b| body_at(w, b)), stood, "it is not moved");
            println!("tick {} LETS GO", world_tick(w) - from);
            let got = h.act("activity:leave", both, BTreeMap::new());
            assert_eq!(got.kind, 1, "{got:?}");
            (held, progress) = (None, world_tick(w));
        }
        let now = (1..=set as u64).filter(|k| in_slot(t, site, *k).is_some());
        let now = now.count();
        if now != filled {
            (filled, progress) = (now, world_tick(w));
            println!("tick {} IN {filled} of {set}", progress - from);
            if let Some((went, _)) = gone.filter(|g| g.1 + 1 == filled) {
                assert!(world_since(w, went) <= GOES_ON, "it goes on by itself");
            }
        }
        if let Some((_, Past::StaysForGood(most))) = &other
            && world_since(w, lifted.max(progress)) > FOR_GOOD
        {
            let who = show(other_body.expect("it has a body"));
            let t = read.copy.tree();
            println!("STAYED {filled} of {set} in, says {told:?}");
            assert_eq!(filled, *most, "all that does not need its place");
            // It counts all that its plan has, also what nobody brought here.
            let rest = match filled {
                0 => (
                    "None of the ".to_owned(),
                    format!(" parts can go in before {who} goes."),
                ),
                n => (
                    format!("{n} of "),
                    format!(" parts stand; the rest can go in only once {who} goes."),
                ),
            };
            let says = |words: &str| told.as_ref().is_some_and(|s| s.contains(words));
            let stays = says(&format!("{who} says that it stays."));
            assert!(says(&rest.0) && says(&rest.1) && stays, "{told:?}");
            // The same part is not lifted over and over for a place that is as it was.
            let seldom = says(" minutes have passed") || says("something about its way has moved");
            assert!(seldom, "{told:?}");
            let holds = |b: &&Id| sim::slots::hands::on_load(t, **b).is_some();
            assert_eq!(
                bodies.iter().find(holds),
                None,
                "nobody is left with a part"
            );
            assert_eq!(other_body.map(|b| body_at(w, b)), stood, "it is not moved");
            break;
        }
        let still = match past {
            Some(Past::StaysForGood(_)) => lifted.max(progress),
            _ => progress,
        };
        assert!(
            world_since(w, still) <= stopped,
            "{filled} of {set} went up: {:?}",
            super::teardown::says_in(t, build)
        );
        pass(w, Duration::from_millis(250));
    }
    if let Some(does) = past {
        println!(
            "UP {does:?}: {filled} parts in {} ticks",
            world_tick(w) - from
        );
    }
    if round {
        assert_eq!(led, None, "nobody moves it");
        assert_eq!(
            other_body.map(|b| body_at(w, b)),
            stood,
            "it is where it was"
        );
    } else if let Some(does) = past {
        assert!(asked.is_some(), "it was asked");
        // Whoever sets off but finds a held part across their own way ends short, and says nothing more: led then.
        println!("UP {does:?}: led {}", led.is_some());
        let silent = [Past::Silent, Past::Sits, Past::Busy, Past::HoldsHands].contains(&does);
        assert!(led.is_some() || !silent, "led when it says nothing");
        assert!(held.is_none() && twice == long, "asked once, or twice");
    }
    for (k, h) in hands.iter_mut().enumerate() {
        let got = h.act("activity:leave", build, BTreeMap::new());
        assert_eq!(got.kind, 1, "Soul {k} leaves: {got:?}");
    }
}

impl Down {
    /// The name of the place that `part` was in, or its kind's.
    fn name(&self, t: &replica::tree::Tree, id: Id) -> String {
        let label = self.parts.values().find(|p| p.0 == id).map(|p| p.1.clone());
        let kind = || {
            let n = t.handle(id).and_then(|h| t.node(h))?;
            Some(plain(n.kind().as_str()).to_owned())
        };
        label.or_else(kind).unwrap_or_else(|| show(id))
    }

    /// Who holds what: each crew with a part, and its hands on it.
    fn holds(&self, t: &replica::tree::Tree) -> Vec<String> {
        let (mut stack, mut out) = (vec![t.root()], Vec::new());
        while let Some(h) = stack.pop() {
            stack.extend(t.children(h).unwrap_or(&[]).iter().copied());
            let Some(on) = t.node(h).and_then(|n| holds_on(t, n.id())) else {
                continue;
            };
            let who: Vec<_> = (on.holds.iter())
                .map(|o| self.bodies.iter().position(|b| *b == o.body))
                .collect();
            out.push(format!("{} {} by {who:?}", self.name(t, on.load), on.phase));
        }
        out
    }

    /// Who of the Souls is one of three or more with their hands on a part as it is taken down standing: the last of
    /// them that took hold.
    fn one_of_many(&self, t: &replica::tree::Tree) -> Option<(usize, String)> {
        let mut stack = vec![t.root()];
        while let Some(h) = stack.pop() {
            stack.extend(t.children(h).unwrap_or(&[]).iter().copied());
            let Some(on) = t.node(h).and_then(|n| holds_on(t, n.id())) else {
                continue;
            };
            if on.holds.len() < 3 || !["souls:held", "souls:lower"].contains(&on.phase.as_str()) {
                continue;
            }
            let last = on.holds.last()?.body;
            let k = self.bodies.iter().position(|b| *b == last)?;
            return Some((k, format!("{} {}", self.name(t, on.load), on.phase)));
        }
        None
    }

    /// Whether the take-apart has no crew any more, and with `all` of it out says that nothing is left for it.
    fn is_over(&self, all: bool) -> bool {
        let t = self.read.copy.tree();
        let says = super::teardown::says_in(t, self.apart);
        let mut stack = vec![t.root()];
        while let Some(h) = stack.pop() {
            stack.extend(t.children(h).unwrap_or(&[]).iter().copied());
            let crew = t.node(h).and_then(|n| n.fields().get(&F_MEMBER_ACTIVITY));
            if crew == Some(&self.apart.to_value()) {
                return false;
            }
        }
        !all || says.is_some_and(|s| s.starts_with("member.parts-out: "))
    }

    /// Where the last of them is over the ground.
    fn stands_at(&self, t: &replica::tree::Tree, feet: &BTreeMap<Id, (Id, Vec3)>) -> Option<Vec3> {
        let (on, p) = feet.get(self.bodies.last()?)?;
        let to = xform_to(t, t.handle(*on)?, t.handle(self.w.ground)?).ok()?;
        to.point(*p).ok()
    }

    /// The places whose parts must stay for whoever stays up on them: what they stand on, what they come down by, and
    /// all that holds these up. None of them where nobody does.
    fn must_stay(
        &self,
        t: &replica::tree::Tree,
        feet: &BTreeMap<Id, (Id, Vec3)>,
    ) -> BTreeSet<String> {
        let mut next: Vec<String> = Vec::new();
        if self.up && !self.comes {
            // A body's radius and what the world keeps free round it, µm: a floor so near bears it too.
            const NEAR: i64 = 340_000;
            let at = self.stands_at(t, feet).filter(|p| p.y > 100_000);
            let bears = |id: Id, p: Vec3| stood_on(&floors_held(t, id, self.w.ground), p, NEAR);
            let on = self
                .parts
                .values()
                .filter(|(id, _)| at.is_some_and(|p| bears(*id, p)));
            next.extend(on.map(|(_, label)| label.clone()));
            next.extend(
                self.by
                    .iter()
                    .filter(|_| at.is_some())
                    .map(|l| (*l).to_owned()),
            );
        }
        let mut all = BTreeSet::new();
        while let Some(label) = next.pop() {
            next.extend(self.rests[&label].iter().cloned());
            all.insert(label);
        }
        if all.is_empty() {
            return all;
        }
        // And what holds one of these up, as the build stands now: its braces.
        let entries = J::Obj(seeded_entries(&self.w));
        let keeps = sim::structure::Structure::from_entries(&entries).keeps(t, self.site);
        let stays = |k: &u64| self.parts.get(k).is_some_and(|(_, l)| all.contains(l));
        let hold: Vec<String> = (keeps.iter().flatten())
            .filter(|(_, kept)| kept.iter().any(stays))
            .filter_map(|(k, _)| Some(self.parts.get(k)?.1.clone()))
            .collect();
        all.extend(hold);
        all
    }

    /// Whether Soul `k` is in the take-apart.
    fn is_in(&self, t: &replica::tree::Tree, k: usize) -> bool {
        let node = t.handle(self.apart).and_then(|h| t.node(h));
        node.and_then(|n| replica::activity::Node::from_fields(n.fields()).ok())
            .is_some_and(|n| n.members.iter().any(|m| m.body == self.bodies[k]))
    }

    /// Whether the build says by name that it waits for the one who stays, and for what.
    fn names_who(&self, t: &replica::tree::Tree) -> bool {
        let who = show(*self.bodies.last().unwrap());
        let of = ["part.stood-on: ", "member.part-blocked: "];
        let named =
            |s: String| s.contains(&who) && (!self.up || of.iter().any(|o| s.starts_with(o)));
        super::teardown::says_in(t, self.apart).is_some_and(named)
    }

    /// Where who stays goes at last, off the build or well away from it: until then the build says by name whom it waits
    /// for, and for what.
    fn goes_away(
        &self,
        t: &replica::tree::Tree,
        told: Option<&replica::intents::Stand>,
    ) -> (Id, Vec3) {
        let who = show(*self.bodies.last().unwrap());
        let said = super::teardown::says_in(t, self.apart);
        println!("SAYS {said:?}");
        assert!(self.names_who(t), "{who} is not named: {said:?}");
        let (x, z) = (testworld::SITE_X * 1000, testworld::YARD_Z * 1000);
        let (on, to) = match told.filter(|_| self.up) {
            Some(told) => (told.on, Vec3::new(told.at[0], told.at[1], told.at[2])),
            None => (self.w.ground, Vec3::new(x, 0, z - 10_500_000)),
        };
        println!("GOES {who}, to {to:?}");
        (on, to)
    }

    /// Everything of `out` comes out of its place and lies on the ground again, and nobody is left on a floor when that is
    /// all there was: over what stays they may stand still.
    /// `leaves`: the first who is one of three or more at a standing part asks to leave there, and is let go.
    fn all_down(mut self, out: &dyn Fn(&str) -> bool, leaves: bool) {
        let mut leaver: Option<(usize, i64, bool)> = None;
        let told = |v: &Value| match v {
            Value::Bytes(b) => String::from_utf8_lossy(b).into_owned(),
            Value::Text(t) => t.as_str().to_owned(),
            v => format!("{v:?}"),
        };
        let wanted = |stay: &BTreeSet<String>| -> Vec<u64> {
            let out = |p: &str| out(p) && !stay.contains(p);
            let parts = self.parts.iter().filter(|(_, p)| out(&p.1));
            parts.map(|(k, _)| *k).collect()
        };
        let mut stay = BTreeSet::new();
        let n = wanted(&stay).len();
        let keeps = self.stays;
        let whole = n == self.parts.len();
        // Who stays went at this tick at last, with how many parts out; and where each was told to go.
        let mut gone: Option<(i64, usize)> = None;
        let (mut stood, mut last, mut to_go) = (None, None, BTreeMap::new());
        let (from, began) = (world_tick(&self.w), Instant::now());
        let (mut progress, mut shown) = (from, from);
        let mut feet: BTreeMap<Id, (Id, Vec3)> = BTreeMap::new();
        let (mut away, mut lain) = (BTreeMap::new(), BTreeMap::new());
        let mut why = String::new();
        let mut said = false;
        // One who answers: whether it spoke, how high it stood before it was led down, and whether it stands again since.
        let (mut spoke, mut high, mut again) = (false, 0, !self.answers);
        let mut rests = 0;
        // One who is never still: when it does something next, and how often it did.
        let (mut next, mut acts) = (0, 0);
        println!("START {n} to come out, {} Souls", self.bodies.len());
        let stopped = loop {
            let now = world_tick(&self.w);
            let at = now - from;
            for part in self.read.read_on() {
                self.says(&part, at, &told, &mut feet, &mut why);
            }
            let told_to = std::mem::take(&mut *self.told.borrow_mut());
            to_go.extend(told_to.clone());
            for (who, to) in told_to.into_iter().filter(|_| self.comes) {
                let k = self.bodies.iter().position(|b| *b == who).unwrap();
                println!("tick {at} COMES Soul {k}, to {:?}", to.at);
                let [x, y, z] = to.at;
                self.hands[k].walk_to(to.on, Vec3::new(x, y, z));
            }
            let asked = self.asked.borrow().last().copied();
            let height = self.stands_at(self.read.copy.tree(), &feet).map(|p| p.y);
            // In its fifty-ninth second it says a word: that is no answer to the question, but it is awake.
            if self.answers
                && !spoke
                && asked.is_some()
                && (at - self.asked_at.get()) * TICK_US >= ANSWERS - 1_000_000
            {
                let word =
                    Value::Map([(worldd::words::WORDS, Value::Bytes(b"a moment".to_vec()))].into());
                let hand = self.hands.last_mut().unwrap();
                hand.send_to("eden:say", None, BTreeMap::from([(1, word)]));
                let got = socket_end(&mut hand.s);
                assert_eq!(got.kind, 1, "it speaks: {got:?}");
                println!("tick {at} SPEAKS, asked at {}", self.asked_at.get());
                (spoke, high) = (true, height.unwrap());
            }
            if self.restless && at >= next {
                next = at + 30_000_000 / TICK_US;
                let me = *self.bodies.last().unwrap();
                let hand = self.hands.last_mut().unwrap();
                acts += 1;
                let got = if acts % 2 == 0 {
                    let word = Value::Map(
                        [(worldd::words::WORDS, Value::Bytes(b"la la".to_vec()))].into(),
                    );
                    hand.send_to("eden:say", None, BTreeMap::from([(1, word)]));
                    socket_end(&mut hand.s)
                } else {
                    hand.act("eden:wave", me, BTreeMap::new())
                };
                println!("tick {at} RESTLESS {acts}: {}", got.kind);
            }
            // On the ladder, not half way down.
            let climbs = !self.led.borrow().is_empty()
                && height.is_some_and(|y| y < high - 200_000 && y > high * 7 / 10);
            if let Some((_, who)) =
                asked.filter(|_| self.stays && !said && (climbs || !self.answers))
            {
                let k = self.bodies.iter().position(|b| *b == who).unwrap();
                let got = self.hands[k].act("activity:decline", self.apart, BTreeMap::new());
                assert_eq!(got.kind, 1, "Soul {k} says that it stays: {got:?}");
                if self.invited {
                    let log = logged(&self.w);
                    let of = (log.iter().flat_map(|p| &p.effects))
                        .filter(|e| got.entries.contains(&e.envelope.sequence));
                    let names: BTreeSet<&str> = of
                        .flat_map(|e| e.events.iter().flatten())
                        .map(|v| v.name.as_str())
                        .collect();
                    for n in ["souls:stays", "souls:offer-declined"] {
                        assert!(names.contains(n), "its no says {n}: {names:?}");
                    }
                    let (copy, _) = served_copy(&self.w);
                    assert!(copy.tree().handle(self.apart).is_some(), "it goes on");
                    return;
                }
                println!("tick {at} STAYS Soul {k}");
                said = true;
            }
            if leaves
                && leaver.is_none()
                && let Some((k, at_what)) = self.one_of_many(self.read.copy.tree())
            {
                println!("tick {at} LEAVES Soul {k}, at {at_what}");
                self.hands[k].send("activity:leave", self.apart, BTreeMap::new());
                leaver = Some((k, now, false));
            }
            let t = self.read.copy.tree();
            if let Some((k, asked, false)) = leaver {
                if !self.is_in(t, k) {
                    println!("tick {at} LEFT Soul {k}, {} after it asked", now - asked);
                    leaver = Some((k, asked, true));
                } else if world_since(&self.w, asked) > Duration::from_secs(120) {
                    break Some("a leave not met");
                }
            }
            stay = self.must_stay(t, &feet);
            let before = last;
            last = self.bodies.last().and_then(|b| feet.get(b)).copied();
            rests = if last == before { rests + 1 } else { 0 };
            if !again && said && rests >= 12 {
                again = true;
                let up = self.stands_at(t, &feet).map(|p| p.y);
                println!("tick {at} STANDS again at {up:?}, before at {high}");
                assert!(up.is_some_and(|y| y > high - 50_000), "back up the ladder");
            }
            stood = stood.filter(|_| again).or(last);
            for (k, (id, label)) in &self.parts {
                let there = !stay.contains(label) || in_slot(t, self.site, *k) == Some(*id);
                assert!(
                    there,
                    "tick {at}: {label} was taken from under one who stands on it"
                );
            }
            let wanted = wanted(&stay);
            for k in &wanted {
                let (id, label) = &self.parts[k];
                let inside = in_slot(t, self.site, *k) == Some(*id);
                if inside && away.remove(k).is_some() {
                    println!("tick {at} BACK in its place: {label}");
                } else if !inside && !away.contains_key(k) {
                    away.insert(*k, at);
                    if let Some((went, before)) = gone.filter(|g| away.len() == g.1 + 1) {
                        println!(
                            "GOES ON {} ticks after they went, {before} were out",
                            now - went
                        );
                        assert!(
                            world_since(&self.w, went) <= GOES_ON,
                            "it goes on by itself"
                        );
                    }
                    progress = now;
                    println!(
                        "tick {at} OUT {} of {n}: {label}; {:?}",
                        away.len(),
                        self.holds(t)
                    );
                }
                let on = t
                    .handle(*id)
                    .and_then(|h| t.node(h))
                    .and_then(|n| n.parent());
                if on != Some(self.w.ground) {
                    lain.remove(k);
                } else if lain.insert(*k, at).is_none() {
                    progress = now;
                    println!("tick {at} LIES {} of {n}: {label}", lain.len());
                }
            }
            let up = |b: &Id| {
                (feet.get(b)).is_some_and(|(on, p)| *on != self.w.ground || p.y >= 100_000)
            };
            let all = whole && (!keeps || gone.is_some());
            let done =
                wanted.iter().all(|k| lain.contains_key(k)) && !(all && self.bodies.iter().any(up));
            let still = world_since(&self.w, progress) > STOPPED;
            if done && stay.is_empty() {
                break None;
            }
            let waits = done && self.is_over(false) && self.names_who(t);
            if keeps && gone.is_none() && (still || waits) {
                println!(
                    "STAYED {} of {n} out in {} ticks, {stay:?} stay",
                    away.len(),
                    progress - from
                );
                assert!(done || !self.up, "all else comes out: {why}");
                assert!(away.len() >= self.least, "more comes out: {why}");
                assert_eq!(away.len(), lain.len(), "nothing hangs");
                let there = stood.zip(last).is_some_and(|((a, p), (b, q))| {
                    a == b && sim::reach::flat([p.x, p.z], [q.x, q.z]) <= 10_000
                });
                let led = self.led.borrow().len();
                assert!(
                    there && led == usize::from(self.answers),
                    "moved from {stood:?} to {last:?}, led {led} times"
                );
                let (on, to) = self.goes_away(t, to_go.get(self.bodies.last().unwrap()));
                self.hands.last_mut().unwrap().walk_to(on, to);
                (gone, progress) = (Some((now, away.len())), now);
            }
            if world_since(&self.w, shown.max(progress)) >= Duration::from_secs(30) {
                shown = now;
                println!("tick {at} stands {:?}", self.stand(t, &feet));
            }
            if still && gone.is_none_or(|g| g.0 != now) {
                break Some("stopped");
            }
            if began.elapsed() > REAL_MOST {
                break Some("out of real time");
            }
            pass(&self.w, Duration::from_millis(250));
        };
        let t = self.read.copy.tree();
        println!("STAY {} of {n}: {stay:?}", stay.len());
        let wanted = wanted(&stay);
        let left: Vec<&str> = (wanted.iter())
            .filter(|k| !away.contains_key(k))
            .map(|k| self.parts[k].1.as_str())
            .collect();
        for k in wanted
            .iter()
            .filter(|k| away.contains_key(k) && !lain.contains_key(k))
        {
            let (id, label) = &self.parts[k];
            let on = t
                .handle(*id)
                .and_then(|h| t.node(h))
                .and_then(|n| n.parent());
            println!("NOT DOWN {label}: in {:?}", on.map(|p| self.name(t, p)));
        }
        println!("HOLDS {:?}", self.holds(t));
        println!("STANDS {:?}", self.stand(t, &feet));
        println!(
            "RESULT {} of {n} out, {} lie, last at tick {}, {stopped:?} in {:?}; it says {:?}; last told {why:?}; \
             left {left:?}",
            away.len(),
            lain.len(),
            progress - from,
            began.elapsed(),
            super::teardown::says_in(t, self.apart),
        );
        // The last crew is let go as every other was, and with all of it out the world says that it is over.
        let done = world_tick(&self.w);
        while stopped.is_none() && !self.is_over(whole) {
            for part in self.read.read_on() {
                let at = world_tick(&self.w) - from;
                self.says(&part, at, &told, &mut feet, &mut why);
            }
            let long = world_since(&self.w, done) > Duration::from_secs(150);
            assert!(!long, "it never ends, {why}");
            pass(&self.w, Duration::from_millis(250));
        }
        let ticks = world_tick(&self.w) - done;
        println!("OVER {ticks} ticks after the last part lay");
        let handed = self.handed_down();
        println!("HANDED {handed} of {n} from a floor above");
        assert!(stopped.is_none(), "{} of {n} out: {why}", away.len());
        // Only who has nothing to do with it is asked aside, and led only once it had its minute ([`Down::says`]).
        let others = &self.bodies[self.bodies.len() - self.others..];
        let (asked, led) = (self.asked.borrow(), self.led.borrow());
        assert!(asked.iter().all(|(_, b)| others.contains(b)), "{asked:?}");
        println!("LED {} times", led.len());
        assert!(!led.is_empty() || !self.leads, "nobody was led off");
        assert!(said || !self.stays, "never asked, so it never said it");
        drop((asked, led));
        if leaves {
            let (k, _, left) = leaver.expect("three or more at one part");
            let got = socket_end(&mut self.hands[k].s);
            assert!(left && got.kind == 1, "Soul {k} left: {left}, {got:?}");
        }
    }

    /// Read from the log, at every tick that a part comes out of its place in its crew's hands: where one of them stands
    /// on a floor above the ground, at least two hold it, or one while it bears on what is under it, each within reach
    /// of its hold from where it stands then. Returns how many parts were handed down so.
    fn handed_down(&self) -> usize {
        // How far from its feet anybody holds a part, on the plan, µm.
        const FAR: i64 = 700_000;
        let entries = J::Obj(seeded_entries(&self.w));
        let mut feet: BTreeMap<Id, Vec3> = BTreeMap::new();
        // By place: ticks, the fewest who hold it, the farthest hold.
        let mut seen: BTreeMap<u64, (usize, usize, i64)> = BTreeMap::new();
        let mut bad = Vec::new();
        served_copy_by(&self.w, &mut |copy, p| {
            let t = copy.tree();
            let Some(ground) = t.handle(self.w.ground) else {
                return;
            };
            for (k, (id, label)) in &self.parts {
                let Some(n) = t.handle(*id).and_then(|h| t.node(h)) else {
                    continue;
                };
                let crew = n.parent().filter(|p| *p != self.site);
                let holds = crew.and_then(|c| holds_on(t, c));
                let Some(on) = holds.filter(|h| h.load == *id && h.phase == RETURN) else {
                    continue;
                };
                let Ok(pose) = carried_pose(t, *id, self.w.ground) else {
                    continue;
                };
                let high = |b: &Id| feet.get(b).is_some_and(|f| f.y > 500_000);
                if !on.holds.iter().any(|h| high(&h.body)) && !seen.contains_key(k) {
                    continue;
                }
                let (ticks, least, far) = seen.entry(*k).or_insert((0, usize::MAX, 0));
                *ticks += 1;
                *least = on.holds.len().min(*least);
                let bounds = entries
                    .get(plain(n.kind().as_str()))
                    .and_then(|e| e.get("geometry")?.get("bounds_mm")?.arr())
                    .expect("its bounds");
                let half = |k: usize| bounds[k].to_json().parse::<i64>().unwrap() * 500;
                if on.holds.is_empty()
                    || on.holds.len() < 2 && !bears(t, self.w.ground, &pose, [half(0), half(2)])
                {
                    bad.push(format!("{label}: {} hold it in the air", on.holds.len()));
                }
                for h in &on.holds {
                    let (at, f) = (pose.point(h.middle()).unwrap(), feet[&h.body]);
                    let off = ((at.x - f.x).pow(2) + (at.z - f.z).pow(2)).isqrt();
                    *far = off.max(*far);
                    if off > FAR {
                        bad.push(format!("{label}: held from {off} µm away"));
                    }
                }
            }
            if let Some(Value::Array(rows)) = p.rest.get(&answers::BODIES) {
                for (b, pose, _) in rows.iter().filter_map(worldd::bodies::read_row) {
                    if let Some(h) = t.handle(pose.frame.node)
                        && let Ok(x) = xform_to(t, h, ground)
                    {
                        feet.insert(b, x.point(pose.position).unwrap());
                    }
                }
            }
        });
        for (k, (ticks, least, far)) in &seen {
            println!(
                "HANDED DOWN {}: {ticks} ticks, at least {least} hold it, from {} mm at most",
                self.parts[k].1,
                far / 1000
            );
        }
        bad.dedup();
        assert!(
            bad.is_empty(),
            "{} times: {:#?}",
            bad.len(),
            &bad[..bad.len().min(20)]
        );
        seen.len()
    }

    /// Where everybody stands: the floor's thing, and mm from the site.
    fn stand(&self, t: &replica::tree::Tree, feet: &BTreeMap<Id, (Id, Vec3)>) -> Vec<String> {
        let of = |b: &Id| {
            let Some((on, p)) = feet.get(b) else {
                return "not moved yet".to_owned();
            };
            let floor = match *on == self.w.ground {
                true => "ground".to_owned(),
                false => self.name(t, *on),
            };
            let (x, z) = match *on == self.w.ground {
                true => (testworld::SITE_X, testworld::YARD_Z),
                false => (0, 0),
            };
            format!(
                "{floor} {},{},{}",
                p.x / 1000 - x,
                p.y / 1000,
                p.z / 1000 - z
            )
        };
        self.bodies.iter().map(of).collect()
    }

    /// Prints what `part` of the log tells of the take-apart, and keeps where its bodies are.
    fn says(
        &self,
        part: &Part,
        at: i64,
        told: &dyn Fn(&Value) -> String,
        feet: &mut BTreeMap<Id, (Id, Vec3)>,
        why: &mut String,
    ) {
        if let Some(Value::Array(rows)) = part.rest.get(&answers::BODIES) {
            for (body, pose, _) in rows.iter().filter_map(worldd::bodies::read_row) {
                feet.insert(body, (pose.frame.node, pose.position));
            }
        }
        let own = |e: &&replica::effects::Effect| {
            e.envelope.actor == Actor::Soul(*self.w.souls.last().unwrap())
        };
        let first = part.effects.iter().find(own).map(|e| e.envelope.at);
        self.acted.set(self.acted.get().or(first));
        let events = part.effects.iter().flat_map(|e| {
            let of = e.events.iter().flatten();
            of.map(|v| (e.envelope.at, v))
        });
        for (when, v) in events {
            let text = |k: u64| v.fields.get(&k).map(told).unwrap_or_default();
            match v.name.as_str() {
                "souls:member-waiting" => {
                    // Whoever is up there reads that it is they: the body is stated, not only named in the words.
                    if text(2) == "member.floor-in-use" {
                        let who = v.fields.get(&5).and_then(|v| read_id(v).ok());
                        assert!(who.is_some_and(|b| self.bodies.contains(&b)), "{v:?}");
                    }
                    let said = format!("{} {}", text(2), text(3));
                    if said != *why {
                        println!("tick {at} waits {said}");
                        *why = said;
                    }
                }
                "souls:carry-track" => {
                    let load = v.fields.get(&2).and_then(|v| read_id(v).ok());
                    let name = |id| {
                        let of = self.parts.values().find(|p| p.0 == id);
                        of.map_or_else(|| show(id), |p| p.1.clone())
                    };
                    println!(
                        "tick {at} {} {}",
                        text(3),
                        load.map(name).unwrap_or_default()
                    );
                }
                "souls:make-way" if v.fields.contains_key(&8) => {
                    let who = v.fields.get(&3).and_then(|v| read_id(v).ok()).unwrap();
                    println!("tick {at} ASKS {}, to {:?}", show(who), v.fields.get(&7));
                    let until = Value::Uint((when + ANSWERS) as u64);
                    assert_eq!(v.fields.get(&5), Some(&until), "a minute to answer");
                    self.asked.borrow_mut().push((when, who));
                    self.asked_at.set(at);
                    self.acted.set(None);
                    let to = v.fields.get(&7);
                    let to = to.and_then(replica::intents::Stand::from_value);
                    self.told.borrow_mut().extend(to.map(|to| (who, to)));
                }
                "souls:step-aside" if v.fields.contains_key(&6) => {
                    let who = v.fields.get(&3).and_then(|v| read_id(v).ok()).unwrap();
                    println!("tick {at} LEADS {}: {}", show(who), text(6));
                    let asked = self.asked.borrow();
                    let asked = asked.iter().filter(|(_, b)| *b == who).map(|(t, _)| *t);
                    let asked = asked.max().expect("asked first");
                    let heard = self.acted.get().unwrap_or(asked);
                    let had = when - heard;
                    println!("tick {at} HAD {had} µs, asked {} µs before", when - asked);
                    // What it did is written once it is done, some seconds after the world took it.
                    let late = if heard == asked { 0 } else { 5_000_000 };
                    assert!(had >= ANSWERS - late, "led {had} µs after");
                    // It gets the minute once more, not again and again.
                    assert!(self.led.borrow().len() > 1 || when - asked < 5 * ANSWERS);
                    self.led.borrow_mut().push((when, who));
                }
                _ => {}
            }
        }
    }
}

/// The same with no rack: a timber shade without its cloth, whose bents' entry here says that `turn` turn them. Its two
/// rails come out while both bents are held. One of those who take the first bent down asks to leave as they have hold
/// of it, and is let go.
fn bents_come_down(tag: &str, turn: usize) {
    let bent = super::member_crew::bent_of([2, turn]);
    let plan = ("shade_site", &[("timber_bent", bent)][..]);
    let lay = |label: &str| {
        Some(match label {
            "bent_a" => (-5_000, -3_000, 90_000),
            "bent_b" => (-5_000, 3_000, 90_000),
            "rail_l" => (-2_600, 0, 0),
            _ => (2_600, 0, 0),
        })
    };
    // As many as turn one bent, one who holds the other, and the one who leaves.
    let souls = turn as u64 + 2;
    set_up(tag, plan, (4, souls, None), &lay, false).all_down(&|_| true, true);
}

#[test]
fn i9142_two_bents_that_three_turn_come_down_and_one_of_them_leaves() {
    bents_come_down("9142-down-bents-3", 3);
}

#[test]
fn i9142_two_bents_that_four_turn_come_down_and_one_of_them_leaves() {
    bents_come_down("9142-down-bents-4", 4);
}

/// The two-storey row's first `set` places, taken down by six joins.
fn row_comes_down(tag: &str, set: usize, leaves: bool) {
    let plan = ("deck_row_2_storey_2", &[][..]);
    set_up(tag, plan, (set, 6, None), &|label| Some(lies(label)), false)
        .all_down(&|_| true, leaves);
}

/// The whole row built by six joins out of parts on the ground, left by all six, and taken down again by six joins, in
/// one world: every part comes down from where a build puts it, past those who built it.
#[test]
#[ignore = "nightly: a whole row of two bays and two storeys built and taken down, 43 parts each way"]
fn i9142_six_joins_build_two_bays_of_two_storeys_and_take_them_down() {
    let plan = ("deck_row_2_storey_2", &[][..]);
    let lay = |label: &str| Some(lies(label));
    set_up("9142-up-down", plan, (43, 6, None), &lay, true).all_down(&|_| true, false);
}

/// The same, by six of whom no two are as tall, or who come from another side both times: who carries, who hands up and who
/// stands above is another each time.
fn up_and_down_from(tag: &str, stand: &[(i64, i64); 6]) {
    let plan = ("deck_row_2_storey_2", &[][..]);
    let lay = |label: &str| Some(lies(label));
    let from = (&(|_: &str| None) as Lay<'_>, &stand[..], 0);
    set_up_as(tag, plan, (43, 6, None), &lay, true, from).all_down(&|_| true, false);
}

/// Before the row, in a ring; along its left side; and behind it, where they come round the frame that lies there.
const FROM_BEFORE: [(i64, i64); 6] = [
    (-3_000, -5_700),
    (-1_800, -5_200),
    (-600, -5_700),
    (600, -5_200),
    (1_800, -5_700),
    (3_000, -5_200),
];
const FROM_LEFT: [(i64, i64); 6] = [
    (-6_500, -3_000),
    (-6_500, -1_800),
    (-6_500, -600),
    (-6_500, 600),
    (-6_500, 1_800),
    (-6_500, 3_000),
];
const FROM_BEHIND: [(i64, i64); 6] = [
    (-3_000, 9_500),
    (-1_800, 9_000),
    (-600, 9_500),
    (600, 9_000),
    (1_800, 9_500),
    (3_000, 9_000),
];

#[test]
#[ignore = "nightly: a whole row of two bays and two storeys built and taken down, 43 parts each way"]
fn i9142_six_of_different_heights_build_and_take_down_from_before() {
    up_and_down_from("9142-mixed-before", &FROM_BEFORE);
}

#[test]
#[ignore = "nightly: a whole row of two bays and two storeys built and taken down, 43 parts each way"]
fn i9142_six_of_different_heights_build_and_take_down_from_the_left() {
    up_and_down_from("9142-mixed-left", &FROM_LEFT);
}

#[test]
#[ignore = "nightly: a whole row of two bays and two storeys built and taken down, 43 parts each way"]
fn i9142_six_of_different_heights_build_and_take_down_from_behind() {
    up_and_down_from("9142-mixed-behind", &FROM_BEHIND);
}

#[test]
#[ignore = "nightly: a whole row of two bays and two storeys built and taken down, 43 parts each way"]
fn i9142_six_of_nearly_one_height_build_and_take_down_from_behind() {
    up_and_down_from("9142-nearly-behind", &FROM_BEHIND);
}

#[test]
#[ignore = "nightly: a whole row of two bays and two storeys built and taken down, 43 parts each way"]
fn i9142_six_alike_build_and_take_down_from_before() {
    up_and_down_from("9142-alike-before", &FROM_BEFORE);
}

#[test]
#[ignore = "nightly: a whole row of two bays and two storeys built and taken down, 43 parts each way"]
fn i9142_six_alike_build_and_take_down_from_the_left() {
    up_and_down_from("9142-alike-left", &FROM_LEFT);
}

#[test]
#[ignore = "nightly: a whole row of two bays and two storeys built and taken down, 43 parts each way"]
fn i9142_six_alike_build_and_take_down_from_behind() {
    up_and_down_from("9142-alike-behind", &FROM_BEHIND);
}

#[test]
#[ignore = "nightly: a whole row of two bays and two storeys taken down, 43 parts one after another"]
fn i9142_six_joins_take_two_bays_of_two_storeys_down() {
    row_comes_down("9142-down", 43, false);
}

/// The third and fourth of them, who go up first, are 1.75 and 1.70 m tall: the sheets of the upper deck are out of the
/// shorter one's reach, so another goes up in their stead.
#[test]
#[ignore = "nightly: a whole row of two bays and two storeys taken down, 43 parts one after another"]
fn i9142_six_of_different_heights_take_two_bays_of_two_storeys_down() {
    row_comes_down("9142-down-mixed", 43, false);
}

/// The one who shuts the way to a place on another sheet of the floor is told from there: it goes itself, or stands back.
#[test]
#[ignore = "nightly: a whole row of two bays and two storeys taken down, 43 parts one after another"]
fn i9142_six_of_nearly_one_height_take_two_bays_of_two_storeys_down() {
    row_comes_down("9142-down-nearly", 43, false);
}

/// The lower storey with its deck, on the same tall frames: no part of it goes past a floor.
#[test]
#[ignore = "nightly: a whole lower storey over two bays taken down, 25 parts one after another"]
fn i9142_six_joins_take_the_lower_storey_of_two_bays_down() {
    row_comes_down("9142-down-lower", LOWER, false);
}

/// The same, and one of those who take the first tall frame down asks to leave as three or four have hold of it: it is
/// let go, and the five who stay take the rest down.
#[test]
#[ignore = "nightly: a whole lower storey over two bays taken down, 25 parts one after another"]
fn i9142_one_of_many_at_a_tall_frame_leaves_and_the_rest_comes_down() {
    row_comes_down("9142-down-leave", LOWER, true);
}

/// The two-storey row as six Souls had it when a sheet's way down stopped for good: the upper storey and half of the
/// lower deck lie on their piles, 23 parts stand, and the fifth Soul has nothing to do and stands with a shoulder under
/// where the next sheet comes down once it is out. It is sent clear, and everything that stands comes down.
#[test]
#[ignore = "nightly: a lower storey of 23 parts taken down past one who stands under the first of them"]
fn i9142_one_who_stands_under_a_sheet_on_its_way_down_is_sent_clear() {
    // The two sheets that still stand go back to each other's piles, as that build had put them up.
    let pile = |label: &str| {
        match label {
            "sheet_1_1" => "sheet_2_1",
            "sheet_1_2" => "sheet_1_1",
            "sheet_2_1" => "sheet_1_2",
            _ => label,
        }
        .to_owned()
    };
    let lay = |label: &str| Some(lies(&pile(label)));
    let stand = [
        (-4_240, -6_300),
        (-5_240, -6_300),
        (-2_820, -2_300),
        (-2_690, -3_570),
        (2_750, -1_620),
        (-2_820, 2_220),
    ];
    let plan = ("deck_row_2_storey_2", &[][..]);
    let set = (23, stand.len() as u64, None);
    set_up_as("9142-under", plan, set, &lay, false, (&lay, &stand, 0)).all_down(&|_| true, false);
}

/// The chest on its post 2 m over the stage's floor, taken down by five who stand on the floor of `up` at first.
fn chest_comes_down(tag: &str, up: Option<&str>) {
    let plan = ("stage_plan", &super::member_sheets::stage(4_010)[..]);
    let chest = |label: &str| label == "chest";
    let lay = |label: &str| chest(label).then_some((-5_900, -7_800, 0));
    set_up(tag, plan, (3, 5, up), &lay, false).all_down(&chest, false);
}

/// The same with no rack: a long chest on a post 2 m over a stage's floor, out of reach from the ground, comes down
/// with two below and one above. The stage and its steps stay: nobody carries them.
#[test]
fn i9142_a_long_chest_comes_down_from_over_a_stage() {
    chest_comes_down("9142-down-stage", None);
}

/// And with all of them on the stage as they join, none on the ground: those it takes below come down for it.
#[test]
fn i9142_a_long_chest_comes_down_when_all_who_join_are_on_the_stage() {
    chest_comes_down("9142-down-all-up", Some("block"));
}

/// And with a sixth, who has nothing to do for it, right between the two below, where the chest comes down: it is sent
/// clear, and the chest comes down.
#[test]
fn i9142_one_who_stands_under_a_long_chest_on_its_way_down_is_sent_clear() {
    under_the_chest("9142-under-chest", 0).all_down(&|label| label == "chest", false);
}

/// The chest over a stage with six there, the last of them where it comes down. The last `others` have nothing to do
/// with it.
fn under_the_chest(tag: &str, others: usize) -> Down {
    let plan = ("stage_plan", &super::member_sheets::stage(4_010)[..]);
    let lay = |label: &str| (label == "chest").then_some((-5_900, -7_800, 0));
    let stand = [
        (-4_500, 2_400),
        (-4_500, 3_300),
        (-5_300, 2_400),
        (-1_700, -2_600),
        (-1_700, -600),
        (-1_900, -1_400),
    ];
    let set = (3, stand.len() as u64, None);
    set_up_as(tag, plan, set, &lay, false, (&|_| None, &stand, others))
}

/// And with that sixth none of theirs: the chest is handed down past them.
#[test]
fn i11082_a_long_chest_is_handed_down_past_one_of_nobodys_under_it() {
    under_the_chest("11082-under", 1).all_down(&|label| label == "chest", false);
}

/// A timber shade without its cloth, taken down by five, with a sixth who has nothing to do with it and says nothing where
/// a rail is to lie: its crew goes round it before anybody has to be asked aside.
#[test]
fn i11082_a_shade_comes_down_past_one_who_says_nothing_where_a_rail_is_to_lie() {
    let bent = super::member_crew::bent_of([2, 3]);
    let plan = ("shade_site", &[("timber_bent", bent)][..]);
    let lay = |label: &str| {
        Some(match label {
            "bent_a" => (-5_000, -3_000, 90_000),
            "bent_b" => (-5_000, 3_000, 90_000),
            "rail_l" => (-2_600, 0, 0),
            _ => (2_600, 0, 0),
        })
    };
    let mut stand: Vec<_> = (-2..=2).map(|k| (-6_500, k * 1_000)).collect();
    stand.push((2_600, 0));
    let set = (4, 6, None);
    let on = (&(|_: &str| None) as Lay<'_>, &stand[..], 1);
    comes_up_first(
        "11082-shade-silent",
        plan,
        set,
        &lay,
        None,
        on,
        (false, &[]),
    )
    .expect("all of it stands")
    .all_down(&|_| true, false);
}

/// The same shade put up by five, with a sixth who has nothing to do with it where it `stands`.
fn shade_goes_up(tag: &str, stands: (i64, i64), past: Past) {
    let bent = super::member_crew::bent_of([2, 3]);
    let content = |path: &str| {
        let kinds = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../../content/kinds");
        std::fs::read_to_string(kinds.join(path)).unwrap()
    };
    let mut more = vec![("timber_bent", bent)];
    let lies = past == Past::Round(Still::Lies);
    if past == Past::Sits || lies {
        let body = content("body/humanoid.json");
        assert!(body.contains(RESTS.0));
        let rests = RESTS.1.replace("sit", if lies { "lie" } else { "sit" });
        more.push(("humanoid", body.replacen(RESTS.0, &rests, 1)));
    }
    let plan = ("shade_site", &more[..]);
    let lay = |label: &str| {
        Some(match label {
            "bent_a" => (-5_000, -3_000, 90_000),
            "bent_b" => (-5_000, 3_000, 90_000),
            // Whoever lies on the way of a bent, or sits there, shuts a carrier's place at this rail beside it.
            "rail_l" if lies || past == Past::Round(Still::OnAStool) => (3_600, 0, 0),
            "rail_l" => (-2_600, 0, 0),
            _ => (2_600, 0, 0),
        })
    };
    let stand = [-2, -1, 0, 1, 2].map(|k| (-6_500, k * 1_000));
    let mut stand = stand.to_vec();
    if past.holds_hands() {
        stand.push((stands.0 + 700, stands.1));
    }
    stand.push(stands);
    let souls = stand.len() as u64;
    goes_up_past(tag, plan, (4, souls), &lay, &stand, past);
}

/// The row of two bays and two storeys put up by six, with a seventh who has nothing to do with it where its first frame
/// goes.
fn row_goes_up(tag: &str, set: usize, past: Past) {
    row_goes_up_past(tag, set, (0, 0), past);
}

/// The same with the seventh where it `stands`, mm from its middle.
fn row_goes_up_past(tag: &str, set: usize, stands: (i64, i64), past: Past) {
    let mut stand: Vec<_> = [-3, -2, -1, 1, 2, 3].map(|k| (-6_000, k * 1_000)).to_vec();
    stand.push(stands);
    let plan = ("deck_row_2_storey_2", &[][..]);
    goes_up_past(
        tag,
        plan,
        (set, 7),
        &|label| Some(lies(label)),
        &stand,
        past,
    );
}

/// In the middle of where the shade's first bent goes, mm.
const IN_A_BENTS_PLACE: (i64, i64) = (0, -1_500);

/// On the straight way there from where it lies, and nowhere that a part goes, mm.
const ON_A_BENTS_WAY: (i64, i64) = (-3_000, -2_200);

#[test]
fn i11082_a_shade_goes_up_where_one_stands_by_a_rail_that_lies_for_it() {
    shade_goes_up("11082-shade-up-rail", (2_900, 0), Past::Silent);
}

#[test]
fn i11082_a_shade_goes_up_where_one_who_says_nothing_stands() {
    shade_goes_up("11082-shade-up", IN_A_BENTS_PLACE, Past::Silent);
}

#[test]
fn i11082_a_shade_goes_up_where_one_stands_who_goes_when_asked() {
    shade_goes_up("11082-shade-up-goes", IN_A_BENTS_PLACE, Past::Goes);
}

#[test]
fn i11082_a_shade_goes_up_round_one_who_stays_where_a_bent_goes() {
    shade_goes_up("11082-shade-up-stays", IN_A_BENTS_PLACE, Past::Stays(0));
}

/// On the straight way of its first bent, and nowhere that a part goes: with one who stays there no less than all of it
/// goes up, round them. Before, each walk ended at them, and nothing stood.
#[test]
fn i11082_a_shade_goes_up_past_one_who_stays_on_a_bents_way() {
    shade_goes_up("11082-shade-up-way", ON_A_BENTS_WAY, Past::Stays(4));
}

/// Whoever is on the way of its first bent and does not get out of it stops nothing: a crew goes round one at something of
/// its own that says nothing...
#[test]
fn i11082_a_shade_goes_up_round_one_who_does_yoga_on_a_bents_way() {
    shade_goes_up(
        "11082-shade-round-yoga",
        ON_A_BENTS_WAY,
        Past::Round(Still::Busy),
    );
}

/// ... round two who hold hands, and leaves them their hands...
#[test]
fn i11082_a_shade_goes_up_round_two_who_hold_hands_on_a_bents_way() {
    let past = Past::Round(Still::HoldsHands);
    shade_goes_up("11082-shade-round-hands", ON_A_BENTS_WAY, past);
}

/// ... round one who lies there, asleep or awake, with room for all of its length...
#[test]
fn i11082_a_shade_goes_up_round_one_who_lies_on_a_bents_way() {
    shade_goes_up(
        "11082-shade-round-lies",
        ON_A_BENTS_WAY,
        Past::Round(Still::Lies),
    );
}

/// ... and round one who sits on something there.
#[test]
fn i11082_a_shade_goes_up_round_one_who_sits_on_a_stool_on_a_bents_way() {
    shade_goes_up(
        "11082-shade-round-stool",
        ON_A_BENTS_WAY,
        Past::Round(Still::OnAStool),
    );
}

#[test]
fn i11082_a_shade_goes_up_where_one_sits_on_the_ground() {
    shade_goes_up("11082-shade-up-sits", IN_A_BENTS_PLACE, Past::Sits);
}

#[test]
fn i11082_a_shade_goes_up_where_one_does_yoga_once_asked_twice() {
    shade_goes_up("11082-shade-up-busy", IN_A_BENTS_PLACE, Past::Busy);
}

#[test]
fn i11082_a_shade_waits_for_two_who_hold_hands_and_says_so() {
    shade_goes_up("11082-shade-up-hands", IN_A_BENTS_PLACE, Past::HoldsHands);
}

/// Both its bents are held until its rails brace them: without the one, none of it can stand.
#[test]
fn i11082_a_shade_says_that_nothing_can_go_in_before_one_who_stays_for_good_goes() {
    let past = Past::StaysForGood(0);
    shade_goes_up("11082-shade-up-for-good", IN_A_BENTS_PLACE, past);
}

/// Where the row's last frame goes: the bay without it goes up, both its storeys.
#[test]
#[ignore = "nightly: a bay of two storeys put up, 22 parts one after another"]
fn i11082_a_row_goes_up_but_for_the_bay_of_one_who_stays_for_good() {
    let past = Past::StaysForGood(22);
    row_goes_up_past("11082-row-up-for-good", 43, (0, 2_896), past);
}

#[test]
#[ignore = "nightly: a whole row of two bays and two storeys put up, 43 parts one after another"]
fn i11082_a_row_goes_up_where_one_who_says_nothing_stands() {
    row_goes_up("11082-row-up", 43, Past::Silent);
}

#[test]
#[ignore = "nightly: a whole row of two bays and two storeys put up, 43 parts one after another"]
fn i11082_a_row_goes_up_where_one_stands_who_goes_when_asked() {
    row_goes_up("11082-row-up-goes", 43, Past::Goes);
}

#[test]
#[ignore = "nightly: a whole row of two bays and two storeys put up, 43 parts one after another"]
fn i11082_a_row_goes_up_round_one_who_stays_where_a_frame_goes() {
    row_goes_up("11082-row-up-stays", 43, Past::Stays(0));
}

/// The row of two bays and two storeys, taken down by six, with a seventh who has nothing to do with it at `at`, mm from
/// its middle.
fn row_past(tag: &str, at: (i64, i64), stays: bool) {
    let mut down = row_with(tag, 43, at);
    down.stays = stays;
    down.all_down(&|_| true, false);
}

/// The same before anybody does anything.
fn row_with(tag: &str, parts: usize, at: (i64, i64)) -> Down {
    row_opened(tag, parts, at, false)
}

/// [`row_with`], its take-apart opened: `invites` as [`comes_up_first`] has it.
fn row_opened(tag: &str, parts: usize, at: (i64, i64), invites: bool) -> Down {
    let mut stand: Vec<_> = [-3, -2, -1, 1, 2, 3].map(|k| (-6_000, k * 1_000)).to_vec();
    stand.push(at);
    let plan = ("deck_row_2_storey_2", &[][..]);
    let lay = |label: &str| Some(lies(label));
    let on = (&(|_: &str| None) as Lay<'_>, &stand[..], 1);
    comes_up_first(tag, plan, (parts, 7, None), &lay, None, on, (invites, &[]))
        .expect("all of it stands")
}

/// Its no answers both: the build that asked it aside, and the one who invited it to that build and still waits for it.
#[test]
fn i11082_one_invited_to_the_build_that_it_is_in_the_way_of_says_no_to_both() {
    let mut down = row_opened("11082-row-invited", LOWER, (0, 700), true);
    (down.up, down.stays) = (true, true);
    down.all_down(&|_| true, false);
}

#[test]
#[ignore = "nightly: a whole row of two bays and two storeys taken down, 43 parts one after another"]
fn i11082_a_row_comes_down_with_one_at_its_end() {
    row_past("11082-row-end", (0, 3_400), false);
}

#[test]
#[ignore = "nightly: a whole row of two bays and two storeys taken down, 43 parts one after another"]
fn i11082_a_row_comes_down_with_one_beside_it() {
    row_past("11082-row-side", (2_700, 0), false);
}

#[test]
#[ignore = "nightly: a whole row of two bays and two storeys taken down, 43 parts one after another"]
fn i11082_a_row_comes_down_with_one_under_its_deck() {
    row_past("11082-row-deck", (1_100, 1_400), false);
}

#[test]
#[ignore = "nightly: a whole row of two bays and two storeys taken down, 43 parts one after another"]
fn i11082_a_row_comes_down_with_one_up_on_it_who_is_asked_down() {
    let mut down = row_with("11082-row-asked", 43, (0, -1_500));
    (down.up, down.comes) = (true, true);
    down.all_down(&|_| true, false);
}

#[test]
#[ignore = "nightly: a whole row of two bays and two storeys taken down, 43 parts one after another"]
fn i11082_a_row_comes_down_but_for_what_one_who_stays_stands_on() {
    let mut down = row_with("11082-row-stood-on", 43, (0, -1_500));
    (down.up, down.stays) = (true, true);
    // They stand where the one joist would be handed down from. It rests on the upper beams of that bay, and these come
    // out between frames that the lower ones brace.
    down.by = &["joist_1_1_upper", "beam_1_low_l", "beam_1_low_r"];
    down.all_down(&|_| true, false);
}

/// One who says nothing up there walks down after a minute, by a ladder that stays until they are down.
#[test]
#[ignore = "nightly: a whole row of two bays and two storeys taken down, 43 parts one after another"]
fn i11082_a_row_comes_down_once_one_who_says_nothing_up_on_it_walked_down() {
    let mut down = row_with("11082-row-walked-down", 43, (0, -1_500));
    (down.up, down.leads, down.by) = (true, true, &["frame_1", "frame_2"]);
    down.all_down(&|_| true, false);
}

/// One who does something every half a minute and never answers has the minute once more, and walks down as well.
#[test]
#[ignore = "nightly: a whole row of two bays and two storeys taken down, 43 parts one after another"]
fn i11082_a_row_comes_down_with_one_up_on_it_who_is_never_still() {
    let mut down = row_with("11082-row-restless", 43, (0, -1_500));
    (down.up, down.leads, down.restless) = (true, true, true);
    down.by = &["frame_1", "frame_2"];
    down.all_down(&|_| true, false);
}

/// One who speaks in the last second of its minute has another, and one who says half way down the ladder that it stays
/// is up there again and stays.
#[test]
#[ignore = "nightly: a lower storey over two bays taken down but for what one stands on, 25 parts at most"]
fn i11082_one_who_answers_late_is_not_walked_down() {
    let mut down = row_with("11082-row-answers", LOWER, (0, 700));
    (down.up, down.stays, down.answers) = (true, true, true);
    down.all_down(&|_| true, false);
}

/// The lower storey alone, and they stand on the one sheet of it that no ladder comes up to but one between two that
/// have one: of those two one stays, for they come down by it, and so does all that holds both up.
#[test]
#[ignore = "nightly: a lower storey over two bays taken down but for what one stands on, 25 parts at most"]
fn i11082_a_deck_keeps_the_way_down_of_one_up_on_it() {
    let mut down = row_with("11082-row-way-down", LOWER, (0, 700));
    (down.up, down.stays, down.by) = (true, true, &["sheet_2_2"]);
    down.all_down(&|_| true, false);
}

#[test]
#[ignore = "nightly: a whole row of two bays and two storeys taken down, 43 parts one after another"]
fn i11082_a_row_comes_down_round_one_beside_it_who_stays() {
    row_past("11082-row-stays", (2_700, 0), true);
}

#[test]
#[ignore = "nightly: a whole row of two bays and two storeys taken down, 43 parts one after another"]
fn i11082_a_row_comes_down_round_one_under_its_deck_who_stays() {
    let mut down = row_with("11082-row-deck-stays", 43, (1_100, 1_400));
    // The other bay comes out with all of its floors but what is over them.
    (down.stays, down.least) = (true, 29);
    down.all_down(&|_| true, false);
}

/// #11485: a deck of one bay whose parts lay anywhere round it. Where its first beam lay the crew that brings it back is
/// refused for good: they set it down elsewhere, and all the rest comes down.
#[test]
fn i11485_a_deck_comes_down_whose_beam_cannot_lie_where_it_lay() {
    let lay = |label: &str| {
        Some(match label {
            "beam_1_high_l" => (-5_352, 786, 135_000),
            "beam_1_high_r" => (-3_268, 7_348, 60_000),
            "beam_1_low_l" => (4_302, 3_748, 270_000),
            "beam_1_low_r" => (-979, 4_634, 75_000),
            "frame_1" => (7_911, 2_157, 45_000),
            "frame_2" => (4_778, 5_456, 15_000),
            "joist_1_1" => (-6_032, 7_989, 270_000),
            "joist_1_2" => (-3_469, -1_611, 210_000),
            "joist_1_3" => (-6_205, -4_441, 90_000),
            "joist_1_4" => (3_329, -5_462, 270_000),
            "joist_1_5" => (1_070, -7_450, 150_000),
            "sheet_1_1" => (-18, -4_241, 105_000),
            "sheet_1_2" => (6_864, -2_448, 180_000),
            _ => unreachable!("{label}"),
        })
    };
    let stand = [
        (-3_000, -7_000),
        (-3_500, -6_130),
        (-4_500, -6_130),
        (-5_000, -7_000),
        (-4_500, -7_870),
        (-3_500, -7_870),
    ];
    let on = (&(|_: &str| None) as Lay<'_>, &stand[..], 0);
    let plan = ("deck_single", &[][..]);
    set_up_as("11485-deck", plan, (13, 6, None), &lay, false, on).all_down(&|_| true, false);
}

/// The timber shade without its cloth, its take-apart joined by five, with a stool left standing at each of `stools`, mm
/// from its middle.
fn shade_among(tag: &str, stools: &[(i64, i64)]) -> Down {
    let bent = super::member_crew::bent_of([2, 3]);
    let plan = ("shade_site", &[("timber_bent", bent)][..]);
    let lay = |label: &str| {
        Some(match label {
            "bent_a" => (-5_000, -3_000, 90_000),
            "bent_b" => (-5_000, 3_000, 90_000),
            "rail_l" => (-2_600, 0, 0),
            _ => (2_600, 0, 0),
        })
    };
    let stand: Vec<_> = (-2..=2).map(|k| (-6_500, k * 1_000)).collect();
    let on = (&(|_: &str| None) as Lay<'_>, &stand[..], 0);
    let stool = |(x, z): &(i64, i64)| ("eden:stool", (x * 1000, 0, z * 1000), 0);
    let left: Vec<Left<'_>> = stools.iter().map(stool).collect();
    comes_up_first(tag, plan, (4, 5, None), &lay, None, on, (false, &left)).expect("it stands")
}

/// Where the test world that `w` is in is served.
fn socket_of(w: &Seeded) -> PathBuf {
    w.dir.parent().unwrap().join("s")
}

/// #11485: something lies on the working place at either end of the last rail, each to another side, so that its two can
/// stand neither there nor both as far beside it. Each goes to the nearest place beside its own from where it still
/// reaches its grip, and the shade comes down.
#[test]
fn i11485_a_shade_comes_down_with_a_stool_left_at_either_end_of_a_rail() {
    shade_among("11485-stools", &[(600, -963), (1_100, 963)]).all_down(&|_| true, false);
}

/// #11485: a row of two bays and two storeys half down, its parts and its six as they were in a served world where it
/// stood still for good: two boards lie one on the other where one is to stand who takes a lower sheet out. The rest of it
/// comes down.
#[test]
fn i11485_a_row_comes_down_with_boards_left_where_one_is_to_stand() {
    let plan = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../../content/kinds/construction/deck_row_2_storey_2.json");
    let plan = json::parse(&std::fs::read_to_string(plan).unwrap()).unwrap();
    let slots = plan.get("slots").and_then(J::obj).unwrap();
    let stands = |label: &str| {
        let more = ["joist_2_1", "joist_2_3", "sheet_2_1"];
        let below = ["frame_", "_low_", "_high_"];
        more.contains(&label) || below.iter().any(|w| label.contains(w))
    };
    let out = slots.iter().map(|(label, _)| label.as_str());
    let mut left: Vec<Left<'_>> = out
        .filter(|label| !stands(label))
        .map(|label| match label {
            "joist_2_5_upper" => (label, (-2_148_000, 0, 1_116_000), 0),
            "joist_2_4" => (label, (-2_147_000, 89_000, 1_109_000), 0),
            "joist_1_5_upper" => (label, (-359_000, 0, 3_592_000), -57_986),
            "beam_1_upper_r" => (label, (-981_000, 0, 1_939_000), -2_300),
            _ => {
                let (x, z, yaw) = lies(label);
                (label, (x * 1000, 0, z * 1000), yaw)
            }
        })
        .collect();
    // The board below goes down before the one on it.
    left.sort_by_key(|(_, (_, y, _), _)| *y);
    assert_eq!(left.len(), 29, "SETUP: 14 of the 43 still stand");
    let stand = [
        (1_255, 836),
        (-1_254, 1_536),
        (-2_822, -1_448),
        (-4_674, -2_221),
        (-2_339, -4_065),
        (-3_570, -3_061),
    ];
    let lay = |label: &str| Some(lies(label));
    let on = (&(|_: &str| None) as Lay<'_>, &stand[..], 0);
    let plan = ("deck_row_2_storey_2", &[][..]);
    comes_up_first(
        "11485-row-mixed",
        plan,
        (43, 6, None),
        &lay,
        None,
        on,
        (false, &left),
    )
    .expect("the rest of it stands")
    .all_down(&|_| true, false);
}

/// #11485: where no place beside it is free either, the build names what lies there and says that it is to be carried away.
/// Once it is gone the shade comes down.
#[test]
fn i11485_a_build_names_what_lies_on_a_working_place() {
    names_what_lies("11485-shut", &[]);
}

/// #11485: the same with a stool at either end of the other rail too, each to another side. That rail has places beside its
/// own: it comes out before anybody goes to the place that is shut, though the shut one's part is asked for first.
#[test]
fn i11485_a_part_with_places_beside_comes_out_before_one_with_none() {
    names_what_lies("11485-both", &[(-1_100, -963), (-600, 963)]);
}

/// The shade with three stools along all of the ground from which the right rail's one end can be reached, and `more`
/// stools: the build names one of the three, and by then the left rail is out. Once the three are gone it comes down.
fn names_what_lies(tag: &str, more: &[(i64, i64)]) {
    let shut = [(350, -963), (850, -963), (1_350, -963)];
    let mut down = shade_among(tag, &[&shut[..], more].concat());
    let (copy, _) = served_copy(&down.w);
    let t = copy.tree();
    let shuts = |n: &replica::tree::NodeRef<'_>| {
        let at = n.place().unwrap().position;
        let at = (
            at.x / 1000 - testworld::SITE_X,
            at.z / 1000 - testworld::YARD_Z,
        );
        plain(n.kind().as_str()) == "eden:stool" && shut.contains(&at)
    };
    let on = t.children(t.handle(down.w.ground).unwrap()).unwrap();
    let stools = on.iter().filter_map(|h| t.node(*h)).filter(|n| shuts(n));
    let stools: Vec<Id> = stools.map(|n| n.id()).collect();
    assert_eq!(stools.len(), shut.len(), "SETUP");
    let mut said = String::new();
    for n in 0..4 * 240 {
        pass(&down.w, Duration::from_millis(250));
        down.read.read_on();
        let says = super::teardown::says_in(down.read.copy.tree(), down.apart).unwrap_or_default();
        if says != said {
            eprintln!("{} s {says}", n / 4);
            said = says;
        }
        if said.contains(" lies there. ") {
            break;
        }
    }
    assert!(said.contains(" lies there. "), "{said}");
    let names = |id: &Id| said.contains(&format!("Next, carry {} away from there.", show(*id)));
    assert!(stools.iter().any(names), "{said}");
    let t = down.read.copy.tree();
    let still: Vec<&str> = (down.parts.iter())
        .filter(|(k, (id, _))| in_slot(t, down.site, **k) == Some(*id))
        .map(|(_, (_, label))| label.as_str())
        .collect();
    assert_eq!(
        still,
        ["bent_a", "bent_b", "rail_r"],
        "the left rail is out"
    );
    let gone: Vec<Op> = (stools.iter().map(|id| Ref::Node(*id)))
        .map(|node| Op::Remove { node })
        .collect();
    edit_more(&down.w, &socket_of(&down.w), creator(0xe6), &gone);
    down.all_down(&|_| true, false);
}
