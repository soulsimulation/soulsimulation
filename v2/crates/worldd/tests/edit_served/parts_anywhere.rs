//! A joined build goes up wherever its loose parts lie round it: nobody stands in its way but its own members, and
//! they never stop it for good. The plan, the parts' places and the number of builders are arguments.
use super::member_bay::{field, pinned, place, slot_kind};
use super::member_unloaded::flat;
use super::member_wait::edit_more;
use super::*;
use replica::effects::Part;
use replica::rules::json::Value as J;
use replica::world_model::show;
use sim::activity::F_MEMBER_WAIT;
use skills::wear::{Catalogue, built};
use worldd::assembly::in_slot;

/// A plan with a joined build: its entry and that entry's hash.
#[derive(Clone, Copy)]
pub(super) struct Plan {
    pub(super) file: &'static str,
    pub(super) hash: &'static str,
}

pub(super) const SHADE: Plan = Plan {
    file: "carpentry/shade_site",
    hash: "0ce3c7fc5d626e057225dfc611ae974be32f98092a1d3c855c226ca6ea032444",
};

pub(super) const PLANS: [Plan; 3] = [
    SHADE,
    Plan {
        file: "construction/deck_single",
        hash: "596e1bda4d284630bdd601c8316e34f8e07d9bcae03a4181c71802b742229887",
    },
    Plan {
        file: "construction/deck_row_2_storey_2",
        hash: "396c1e76a6886870fb81c83419dcbd95c409ee3c4cb0049ef616d66dfea6a589",
    },
];

/// Where a loose part lies: mm from the plan's point, and thousandths of a degree.
pub(super) type Lies = (i64, i64, i64);

/// Who joins: how tall each is (mm), where each stands then (mm from the plan's point), and how long after the first
/// each joins (ms).
#[derive(Clone)]
pub(super) struct Crew {
    pub(super) tall: Vec<i64>,
    pub(super) from: Vec<(i64, i64)>,
    pub(super) after: Vec<u64>,
    /// Switches of a debug build for its world.
    pub(super) env: Vec<(&'static str, &'static str)>,
}

impl Crew {
    /// As tall as said, from [`STARTS`], all at once.
    pub(super) fn of(tall: Vec<i64>) -> Self {
        Crew {
            from: STARTS[..tall.len()].to_vec(),
            after: vec![0; tall.len()],
            env: Vec::new(),
            tall,
        }
    }
}

/// Where the builders stand when they join, in the order in which they join, mm from the plan's point.
const STARTS: [(i64, i64); 6] = [
    (-3_000, -7_000),
    (-3_500, -6_130),
    (-4_500, -6_130),
    (-5_000, -7_000),
    (-4_500, -7_870),
    (-3_500, -7_870),
];

/// How tall a body is that wears no look, mm.
pub(super) const USUAL: i64 = 1_750;

/// A build that fills no place for this long has stopped, world time (4 minutes): longer than the rounds in which the
/// world passes over a place for a minute and tries the next.
const STOPPED: i64 = 240_000_000 / TICK_US;

/// What came of a build: how many places hold their part, of how many, after how long (seconds of world time), and
/// what the build said last. Also the longest time between two places filled, what it said most often, how often, and
/// how often it told each thing by name (`souls:member-waiting`), and when first, and how often a load was lifted and let
/// go.
#[derive(Debug)]
pub(super) struct Came {
    pub(super) set: usize,
    pub(super) of: usize,
    pub(super) after: i64,
    pub(super) says: String,
    pub(super) longest: i64,
    pub(super) most_said: (usize, String),
    pub(super) told: BTreeMap<String, usize>,
    pub(super) first: BTreeMap<String, i64>,
    pub(super) lifted: usize,
    pub(super) released: usize,
    /// When a load was let go of first.
    pub(super) let_go: Option<i64>,
    /// How many were moved out of a part's way who had not been sent to walk out of one before.
    pub(super) unwarned: usize,
    /// How often it said that it waits for a time to pass.
    pub(super) by_time: usize,
}

/// What else there is about a plan: things that belong to none of its places (each its kind and where it lies), and
/// Souls who stand somewhere (mm from the plan's point) and never join. They go away once so many seconds of world time
/// have passed since the builders joined.
#[derive(Default)]
pub(super) struct Beside<'a> {
    /// The places of the plan that hold their part from the start, by name: those are not counted among the ones set.
    pub(super) stands: Vec<&'a str>,
    pub(super) things: Vec<(&'a str, Lies)>,
    pub(super) souls: Vec<(i64, i64)>,
    /// They lie there from before the build is proposed.
    pub(super) lie: bool,
    /// What they are at from before the build is proposed.
    pub(super) at: At,
    /// Each of the crew walks away when enough is set.
    pub(super) walk_off: bool,
    /// Each goes back to where it stood whenever it has come a metre away from there, until they all leave.
    pub(super) back: bool,
    /// The first takes its seat again whenever it is out of it, until they all leave.
    pub(super) insists: bool,
    /// How tall each of them is, mm: [`USUAL`] when it isn't said.
    pub(super) tall: Option<i64>,
    pub(super) until: Option<i64>,
    /// The world's creator takes the things away then, too.
    pub(super) clears: bool,
    /// From when the build tells this first, by its name, and for so many seconds, one of the crew that holds its part,
    /// not the one who took it up, leads that crew to and fro: the one thing of their own that is let while they hold it.
    pub(super) leads: Option<(&'a str, i64)>,
    /// The world ends, and is started again, while one of the build's own parts is carried out of another's way. From
    /// there it runs until one place more holds its part, for three minutes of its own time at most.
    pub(super) again: bool,
    /// The build is taken down: all its places hold their part from the start, and those out of it are counted.
    pub(super) down: bool,
    /// The world ends, and is started again, once so many places are set. It runs on as with `again`.
    pub(super) again_at: Option<usize>,
    /// The first who joined leaves once so many places are set.
    pub(super) leaves_at: Option<usize>,
    /// Another world than the test world: its facts, and where in it the plan stands, m. It runs on the machine's own
    /// clock, so that what its checks take is the world's time too.
    pub(super) large: Option<(String, (i64, i64))>,
}

/// What those who stand by are at.
#[derive(Clone, Copy, Default, PartialEq)]
pub(super) enum At {
    #[default]
    Nothing,
    /// The first sits on the first of the things.
    Sits,
    Yoga,
    /// The first two hold hands.
    HandInHand,
}

/// The word for a part that the world moved for a build that stood still.
pub(super) const FORCED: &str = "souls:step-finished";

/// What a build says while one of its own parts is carried out of another's way.
const ASIDE: &str = "is laid down to be raised. Its crew carries it";

/// `crew` joins `plan`, whose parts lie as `lay` says, placed in its order (one it doesn't name isn't there), and the
/// world runs until `enough` places hold their part or nothing more is set.
pub(super) fn goes_up(
    tag: &str,
    plan: Plan,
    lay: &[(String, Lies)],
    crew: &Crew,
    enough: usize,
) -> Came {
    goes_up_beside(tag, plan, lay, crew, &Beside::default(), enough)
}

/// [`goes_up`] with `beside` about it.
pub(super) fn goes_up_beside(
    tag: &str,
    plan: Plan,
    lay: &[(String, Lies)],
    crew: &Crew,
    beside: &Beside<'_>,
    enough: usize,
) -> Came {
    let tall = &crew.tall;
    let souls = (tall.len() + beside.souls.len()) as u64;
    let d = scratch(tag);
    let kinds = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../../content/kinds");
    let entry = pinned(&kinds.join(format!("{}.json", plan.file)), plan.hash);
    let slots = entry.get("slots").and_then(J::obj).unwrap();
    let entries = d.join("entries");
    std::fs::create_dir(&entries).unwrap();
    // A plan of a test's own lies with the kinds of its parts.
    let own = Path::new(plan.file).parent().unwrap().to_str().unwrap();
    for group in ["construction", "carpentry", own] {
        for f in std::fs::read_dir(kinds.join(group)).unwrap() {
            let f = f.unwrap();
            if f.path().extension().is_some_and(|x| x == "json") {
                std::fs::copy(f.path(), entries.join(f.file_name())).unwrap();
            }
        }
    }
    let mut body = std::fs::read_to_string(kinds.join("body/humanoid.json")).unwrap();
    if beside.lie {
        let (forms, rests) = super::storeys_down::RESTS;
        assert!(body.contains(forms));
        body = body.replacen(forms, &rests.replace("sit", "lie"), 1);
    }
    std::fs::write(entries.join("humanoid.json"), body).unwrap();
    for (from, to) in [
        ("seating/stool.json", "stool.json"),
        ("together/hold_hands.json", "hold_hands.json"),
    ] {
        std::fs::copy(kinds.join(from), entries.join(to)).unwrap();
    }
    let (facts, (x, z)) = match &beside.large {
        Some((facts, (x, z))) => (facts.clone(), (x * 1000, z * 1000)),
        None => (
            testworld::generate(1, 0).unwrap().text,
            (testworld::SITE_X, testworld::YARD_Z),
        ),
    };
    let w = seed_entries(
        &d,
        &facts,
        souls,
        (x / 1000 - 4, z / 1000 - 7),
        Some(&entries),
    );
    let author = creator(0xe7);
    static_creator(&w, author.0);
    let besides = vec![beside.tall.unwrap_or(USUAL); beside.souls.len()];
    let highs: Vec<i64> = tall.iter().chain(&besides).copied().collect();
    let looks: Vec<String> = (highs.iter().enumerate())
        .map(|(k, high)| {
            let hash = format!("{:02x}", k + 1).repeat(32);
            format!(r#"{{"preset":"soul-{k}","hash":"{hash}","size":"standard","height":{high},"hover":0}}"#)
        })
        .collect();
    let looks = format!(
        r#"{{"format":"souls/bodies/1","bodies":[{}]}}"#,
        looks.join(",")
    );
    std::fs::write(w.dir.join("bodies.json"), &looks).unwrap();
    let socket = d.join("s");
    let mut server = match beside.large {
        Some(_) => serve_env(&w, &socket, None, &crew.env),
        None => serve_clocked_env(&w, &socket, &crew.env),
    };
    server.line("listening ", 600);
    let (_, rules) = served_copy(&w);
    let loose = |kind: &str, (dx, dz, yaw): Lies, n: usize| {
        let mut op = on_ground(&w, &rules, kind, ((x + dx) * 1000, (z + dz) * 1000));
        let Op::Place { name, at, .. } = &mut op else {
            unreachable!()
        };
        *name = n as u64;
        at.orientation = Quat::from_yaw_mdeg(yaw).unwrap();
        op
    };
    let mut ops = vec![loose(field(&entry, "kind"), (0, 0, 0), 1)];
    for (label, at) in lay {
        let (_, slot) = (slots.iter().find(|(l, _)| l == label)).expect("a place of the plan");
        ops.push(loose(slot_kind(slot), *at, ops.len() + 1));
    }
    for (kind, at) in &beside.things {
        ops.push(loose(kind, *at, ops.len() + 1));
    }
    // The test world's open ground ends with the last 16 m square a thing reaches: stools far out keep it open.
    for dx in [-12_500, 0, 12_500] {
        for dz in [-13_000, 11_000] {
            ops.push(loose("eden:stool", (dx, dz, 0), ops.len() + 1));
        }
    }
    let every: Vec<&str> = slots.iter().map(|(label, _)| label.as_str()).collect();
    let stands = if beside.down { &every } else { &beside.stands };
    let of = if beside.down { every.len() } else { lay.len() };
    let ids = place(&w, &socket, author, &ops);
    let site = ids[&1];
    let stand: Vec<Op> = (1u64..)
        .zip(slots)
        .filter(|(_, (label, _))| stands.contains(&label.as_str()))
        .map(|(k, (_, slot))| {
            let mut op = loose(slot_kind(slot), (0, 0, 0), k as usize);
            let Op::Place { parent, at, .. } = &mut op else {
                unreachable!()
            };
            *parent = Ref::Node(site);
            *at = Spot {
                slot: Some(k),
                position: Vec3::ZERO,
                orientation: Quat::IDENTITY,
                support: Support::Slot,
            };
            op
        })
        .collect();
    assert_eq!(stand.len(), stands.len(), "SETUP: places by name");
    if !stand.is_empty() {
        edit_more(&w, &socket, author, &stand);
    }

    let mut hands: Vec<Hand> = w.souls.iter().map(|s| Hand::new(&socket, &w, *s)).collect();
    for (k, h) in (0i64..).zip(&mut hands) {
        // Each has its body from its first intent on.
        let k = k as usize;
        let (dx, dz) = (crew.from.iter().chain(&beside.souls).nth(k))
            .copied()
            .unwrap();
        h.walk_to(w.ground, v3((x + dx) * 1000, 0, (z + dz) * 1000));
        let got = socket_end(&mut h.s);
        assert_eq!(got.kind, 1, "Soul {k} to its place: {got:?}");
        if highs[k] != USUAL {
            wear_preset(h, &format!("soul-{k}"));
        }
    }
    let bodies: Vec<Id> = w.souls.iter().map(|s| body_of(&w, *s)).collect();
    if beside.lie {
        for (h, me) in hands.iter_mut().zip(&bodies).skip(tall.len()) {
            let got = h.act("eden:rest_here", *me, BTreeMap::new());
            assert_eq!(got.kind, 1, "it lies down: {got:?}");
        }
    }
    let others = tall.len();
    match beside.at {
        At::Nothing => {}
        At::Sits => {
            let stool = ids[&((2 + lay.len()) as u64)];
            let got = hands[others].act("eden:sit", stool, BTreeMap::new());
            assert_eq!(got.kind, 1, "it sits down: {got:?}");
        }
        At::Yoga => {
            for (h, me) in hands.iter_mut().zip(&bodies).skip(others) {
                h.send_for("eden:yoga", Some(*me), BTreeMap::new(), 3_600_000_000);
            }
            pass(&w, Duration::from_secs(5));
        }
        At::HandInHand => {
            let kind = "eden:hold_hands_activity";
            let role = Value::Text(Name::new("eden:one").unwrap());
            let to = Value::Array(vec![bodies[others + 1].to_value()]);
            let offer = BTreeMap::from([(1, pinned_activity(&w, kind)), (2, role), (3, to)]);
            let got = hands[others].act("activity:offer", w.ground, offer);
            assert_eq!(got.kind, 1, "{got:?}");
            let both = created_by(&w, &got.entries, &format!("{kind}@"));
            let got = hands[others + 1].act("activity:accept", both, BTreeMap::new());
            assert_eq!(got.kind, 1, "{got:?}");
            pass(&w, Duration::from_secs(5));
        }
    }
    let who = |id: Id| bodies.iter().position(|b| *b == id);
    // The heights as the world has them, never as they were asked for.
    let (seen, _) = served_copy(&w);
    let catalogue = Catalogue::read(&looks).unwrap();
    let high: Vec<i64> = (bodies.iter())
        .map(|b| {
            let body = seen.tree().handle(*b).and_then(|h| seen.tree().node(h));
            built(Some(&catalogue), body.unwrap().fields())
                .unwrap()
                .height_mm
        })
        .collect();
    eprintln!("{tag}: the bodies are {high:?} mm high");
    assert_eq!(high, highs, "SETUP: heights");

    let mut log = std::fs::File::open(w.dir.join("log")).unwrap();
    let mut base = Vec::new();
    log.read_to_end(&mut base).unwrap();
    let read = sim::log::recover(&base).unwrap();
    let mut cursor = sim::log::At {
        record: read.first + read.records.len() as u64,
        offset: read.end as u64,
        crc: read.last_crc,
    };
    let (mut copy, _) = served_copy(&w);
    let kind = match beside.down {
        true => "mars:take_apart_activity",
        false => "mars:carry_activity",
    };
    let pin = pinned_activity(&w, kind);
    let got = hands[0].act("activity:propose", site, BTreeMap::from([(1, pin)]));
    assert_eq!(got.kind, 1, "{got:?}");
    let build = created_by(&w, &got.entries, &format!("{kind}@"));
    for (k, h) in hands.iter_mut().take(tall.len()).enumerate() {
        let wait = crew.after[k] - crew.after[k.saturating_sub(1)];
        if wait > 0 {
            pass(&w, Duration::from_millis(wait));
        }
        let got = h.act("activity:join", build, BTreeMap::new());
        assert_eq!(got.kind, 1, "Soul {k} joins: {got:?}");
    }

    let counts = |t: &replica::tree::Tree| {
        let all = 1u64..=slots.len() as u64;
        let full = all.filter(|k| in_slot(t, site, *k).is_some()).count();
        full.abs_diff(stand.len())
    };
    let mut leaves_at = beside.leaves_at;
    // On the machine's clock, from the tick the log ends at.
    let logged = |p: &Part| match p.rest.get(&answers::TICK) {
        Some(Value::Uint(t)) => i64::try_from(*t).ok(),
        _ => None,
    };
    let began = (beside.large.as_ref())
        .and_then(|_| logged_all(&w).iter().rev().find_map(logged))
        .map(|tick| (tick, std::time::Instant::now()));
    let world_tick = |w: &Seeded| match &began {
        Some((tick, at)) => tick + at.elapsed().as_micros() as i64 / TICK_US,
        None => world_tick(w),
    };
    let from = world_tick(&w);
    let mut last = from;
    let mut set = 0;
    let mut says = String::new();
    let mut longest = 0;
    let mut said: BTreeMap<String, usize> = BTreeMap::new();
    let mut told: BTreeMap<String, usize> = BTreeMap::new();
    let mut first: BTreeMap<String, i64> = BTreeMap::new();
    let (mut lifted, mut released, mut let_go) = (0, 0, None);
    let (mut warned, mut unwarned) = (std::collections::BTreeSet::new(), 0);
    let enough = enough.min(of);
    let mut feet: Vec<Vec3> = bodies.iter().map(|b| body_at(&w, *b)).collect();
    let mut until = beside.until;
    let mut things = Vec::new();
    for k in 0..beside.things.len() {
        let node = Ref::Node(ids[&((2 + of + k) as u64)]);
        things.push(Op::Remove { node });
    }
    let in_hand = |t: &replica::tree::Tree| {
        let held_by = |part: Id| t.node(t.handle(part)?)?.parent();
        let crew_of = |part: Id| held_by(part).filter(|by| ![w.ground, site].contains(by));
        (ids.values()).find_map(|part| Some((*part, crew_of(*part)?)))
    };
    let mut led_from = None;
    // How many orders of each are not answered yet.
    let mut open = vec![0; bodies.len()];
    if beside.at == At::Yoga {
        open[others..].fill(1);
    }
    let mut asked = None;
    loop {
        let s = (world_tick(&w) - from) * TICK_US / 1_000_000;
        if beside.insists && until.is_some() && asked.is_none_or(|at| s > at + 4) {
            let stool = ids[&((2 + lay.len()) as u64)];
            let t = copy.tree();
            let on = t.handle(bodies[others]).and_then(|h| t.node(h)?.parent());
            if on != Some(stool) {
                hands[others].send_for("eden:sit", Some(stool), BTreeMap::new(), 60_000_000);
                asked = Some(s);
            }
        }
        for (k, (dx, dz)) in (others..).zip(&beside.souls) {
            let to = v3((x + dx) * 1000, 0, (z + dz) * 1000);
            if beside.back && until.is_some() && flat(feet[k], to) > 1_000_000 {
                hands[k].walk_to(w.ground, to);
                open[k] += 1;
            }
        }
        if until.is_some_and(|s| (world_tick(&w) - from) * TICK_US >= s * 1_000_000) {
            until = None;
            for (k, (dx, dz)) in (others..).zip(&beside.souls) {
                let to = v3((x + dx) * 1000, 0, (z + dz - 6_000) * 1000);
                // What its earlier orders came to is answered before it.
                hands[k].walk_to(w.ground, to);
                if beside.insists {
                    // Its sits are answered in between: only where it gets to is asked.
                    pass(&w, Duration::from_secs(40));
                    let there = flat(body_at(&w, bodies[k]), to) / 1000;
                    assert!(there < 1_500, "Soul {k} gets {there} mm near");
                    continue;
                }
                let mut got = socket_end(&mut hands[k].s);
                while got.kind != 1 && open[k] > 0 {
                    open[k] -= 1;
                    got = socket_end(&mut hands[k].s);
                }
                assert_eq!(got.kind, 1, "who stood by goes: {got:?}");
                let there = flat(body_at(&w, bodies[k]), to) / 1000;
                assert!(there < 1_500, "Soul {k} gets {there} mm near");
            }
            if beside.clears {
                edit_more(&w, &socket, author, &things);
            }
            // Counted from here: nothing was to be done before.
            last = world_tick(&w);
        }
        let mut tail = Vec::new();
        log.read_to_end(&mut tail).unwrap();
        let chunk = sim::log::recover_from(&base, &tail, cursor)
            .unwrap()
            .unwrap();
        cursor = sim::log::At {
            record: chunk.first + chunk.records.len() as u64,
            offset: chunk.end as u64,
            crc: chunk.last_crc,
        };
        for bytes in chunk.records {
            if sim::recorder::is_input(&bytes) {
                continue;
            }
            let part = Part::read(&bytes).unwrap();
            let tick = match part.rest.get(&answers::TICK) {
                Some(Value::Uint(t)) => i64::try_from(*t).unwrap(),
                _ => world_tick(&w),
            };
            let s = (tick - from) * TICK_US / 1_000_000;
            if let Some(Value::Array(rows)) = part.rest.get(&answers::BODIES) {
                for (id, p, _) in rows.iter().filter_map(worldd::bodies::read_row) {
                    if let Some(k) = who(id) {
                        feet[k] = p.position;
                    }
                }
            }
            if !part.effects.is_empty() {
                copy.apply(&part).unwrap();
            }
            let t = copy.tree();
            for e in &part.effects {
                for ev in e.events.iter().flatten() {
                    if ev.name.as_str() == "souls:member-waiting"
                        && let Some(Value::Bytes(name)) = ev.fields.get(&2)
                        && !name.is_empty()
                    {
                        let name = String::from_utf8_lossy(name).into_owned();
                        first.entry(name.clone()).or_insert(s);
                        *told.entry(name).or_default() += 1;
                    }
                    // Why a crew whose carry broke off still holds its part.
                    if ev.name.as_str() == "souls:set-down-waiting"
                        && let Some(Value::Text(why)) = ev.fields.get(&4)
                    {
                        *told.entry(why.as_str().to_owned()).or_default() += 1;
                    }
                    if ev.name.as_str() == "souls:step-aside"
                        && let Some(Value::Bytes(why)) = ev.fields.get(&6)
                    {
                        let body = ev.fields.get(&3).map(|b| format!("{b:?}"));
                        let why = String::from_utf8_lossy(why);
                        if why.contains("you walk out") {
                            warned.insert(body);
                        } else if why.contains("you are moved out") {
                            eprintln!("{tag}: {s} s the world moves a Soul out");
                            unwarned += usize::from(!warned.contains(&body));
                        }
                    }
                    if ev.name.as_str() == FORCED {
                        eprintln!("{tag}: {s} s the world moves {:?}", ev.fields.get(&2));
                        *told.entry(FORCED.to_owned()).or_default() += 1;
                    }
                    if ev.name.as_str() == "souls:carry-track" {
                        if let Some(Value::Text(what)) = ev.fields.get(&3) {
                            lifted += usize::from(what.as_str() == "souls:lifted");
                            if what.as_str() == "souls:released" {
                                released += 1;
                                let_go.get_or_insert(s);
                            }
                        }
                        let at: Vec<_> = (feet.iter())
                            .map(|p| (p.x / 1000 - x, p.z / 1000 - z))
                            .collect();
                        eprintln!(
                            "{tag}: {s} s {:?} of {:?} {at:?}",
                            ev.fields.get(&3),
                            ev.fields.get(&1)
                        );
                    }
                }
            }
            let now = counts(t);
            if now != set {
                eprintln!("{tag}: {s} s {now} of {of} set");
                longest = longest.max((tick - last) * TICK_US / 1_000_000);
                (set, last) = (now, tick);
            }
            let wait = (t.handle(build).and_then(|h| t.node(h)))
                .and_then(|n| n.fields().get(&F_MEMBER_WAIT).cloned());
            let words = |f: &BTreeMap<u64, Value>, k: u64| match f.get(&k) {
                Some(Value::Bytes(b)) => String::from_utf8_lossy(b).into_owned(),
                _ => String::new(),
            };
            // (what it was tested against, beside its words)
            let facts = match &wait {
                Some(Value::Map(f)) => format!("{:?}", f.range(4..).collect::<Vec<_>>()),
                _ => String::new(),
            };
            let now = match wait {
                Some(Value::Map(f)) => format!("{}: {}", words(&f, 2), words(&f, 3)),
                _ => String::new(),
            };
            if now != says {
                let named = (bodies.iter().enumerate()).fold(now.clone(), |l, (k, b)| {
                    l.replace(&show(*b), &format!("Soul {k}"))
                });
                eprintln!("{tag}: {s} s says {named:?} {facts}");
                *said.entry(named).or_default() += usize::from(now != ": ");
                says = now;
            }
        }
        for l in server.lines.try_iter() {
            let told = ["is not done yet: ", "panicked", "was given up"];
            let checks = beside.large.is_some() && l.contains("carry.");
            if checks || told.iter().any(|t| l.contains(t)) {
                eprintln!("{tag}: {l}");
            }
        }
        if leaves_at.is_some_and(|n| set >= n) {
            leaves_at = None;
            let got = hands[0].act("activity:leave", build, BTreeMap::new());
            eprintln!("{tag}: Soul 0 leaves: {got:?}");
        }
        let at = beside.again_at.is_some_and(|n| set >= n);
        let again = at || beside.again && says.contains(ASIDE);
        if again {
            let held = in_hand(copy.tree());
            assert!(at || held.is_some(), "a part in hand");
            let (part, by) = held.unwrap_or((site, build));
            let tick = world_tick(&w);
            server.child.kill().unwrap();
            server.child.wait().unwrap();
            // From here the world runs on the machine's clock. Its own time is read from its log: a slow machine takes
            // longer, and gives it no less.
            CLOCKS.lock().unwrap().remove(&w.dir);
            server = super::deck_kinds::member_part::restart_on_time(&w, tick);
            server.line("listening ", 120);
            for h in &mut hands {
                let mut back = Hand::new(&w.dir.with_file_name("r"), &w, h.soul);
                (back.sequence, back.crew) = (h.sequence, h.crew);
                *h = back;
            }
            let world_s = || {
                let last = logged_all(&w).iter().rev().find_map(|p| {
                    let Some(Value::Uint(t)) = p.rest.get(&answers::TICK) else {
                        return None;
                    };
                    i64::try_from(*t).ok()
                });
                (last.unwrap_or(tick) - tick) * TICK_US / 1_000_000
            };
            let since = std::time::Instant::now();
            let (mut held, before, mut s) = (true, set, 0);
            while set == before && s < 180 {
                let stands = since.elapsed() > Duration::from_secs(900);
                assert!(!stands, "the world ran {s} s in a quarter of an hour");
                std::thread::sleep(Duration::from_millis(500));
                s = world_s();
                let (now, _) = served_copy(&w);
                let t = now.tree();
                if held && t.handle(part).and_then(|h| t.node(h)?.parent()) != Some(by) {
                    held = false;
                    eprintln!(
                        "{tag}: {s} s after the restart its part is out of that crew's hands"
                    );
                }
                set = counts(t);
            }
            eprintln!("{tag}: {s} s after the restart {set} of {of} set");
            assert!(at || !held, "that crew holds the part for good");
        }
        let came = |says: String, longest: i64| Came {
            set,
            of,
            after: (last - from) * TICK_US / 1_000_000,
            says,
            longest,
            most_said: (said.iter().max_by_key(|(_, n)| **n))
                .map_or((0, String::new()), |(words, n)| (*n, words.clone())),
            told: told.clone(),
            first: first.clone(),
            lifted,
            released,
            let_go,
            unwarned,
            by_time: (said.iter())
                .filter(|(words, _)| {
                    words.contains(" has passed") || words.contains(" have passed")
                })
                .map(|(_, n)| n)
                .sum(),
        };
        if set >= enough && beside.walk_off {
            for (k, h) in (0i64..).zip(&mut hands[..others]) {
                let to = v3((x - 3_000) * 1000, 0, (z - 9_000 - 700 * k) * 1000);
                h.walk_to(w.ground, to);
                let got = socket_end(&mut h.s);
                assert_eq!(got.kind, 1, "Soul {k} walks away: {got:?}");
                let there = flat(body_at(&w, bodies[k as usize]), to) / 1000;
                assert!(there < 1_500, "Soul {k} gets {there} mm near");
            }
        }
        if set >= enough || again {
            let asked = beside.again || beside.again_at.is_some();
            assert_eq!(again, asked, "SETUP: the world starts again");
            stand_as_written(&w, &bodies);
            return came(says, longest);
        }
        // Where somebody keeps going back in, the crew's own work can put the world's step off until four minutes have
        // passed, and it waits for who is in there up to 40 s more.
        let most = STOPPED + i64::from(beside.insists) * 60_000_000 / TICK_US;
        if world_tick(&w) - last > most {
            for (k, p) in feet.iter().enumerate() {
                let off = flat(*p, v3(x * 1000, 0, z * 1000)) / 1000;
                eprintln!(
                    "{tag}: Soul {k} stands at {}, {} ({off} mm off)",
                    p.x / 1000 - x,
                    p.z / 1000 - z
                );
            }
            return came(says, longest.max(STOPPED * TICK_US / 1_000_000));
        }
        let now = (world_tick(&w) - from) * TICK_US / 1_000_000;
        let leads = |(at, long): (&str, i64)| first.get(at).is_some_and(|since| now - since < long);
        if beside.leads.is_some_and(leads) {
            let t = copy.tree();
            let (_, by) = in_hand(t).expect("SETUP: a part in hand");
            let node = t.handle(by).and_then(|h| t.node(h)).unwrap();
            let held = replica::activity::Node::from_fields(node.fields()).unwrap();
            let k = who(held.members[1].body).unwrap();
            let from = *led_from.get_or_insert(feet[k]);
            hands[k].crew = Some(by);
            for x in [from.x - 2_000_000, from.x] {
                hands[k].walk_to(w.ground, v3(x, 0, from.z));
                let got = socket_end(&mut hands[k].s);
                assert_eq!(got.kind, 1, "SETUP: Soul {k} leads its crew: {got:?}");
            }
            // One walk after another, with no pause between them.
            continue;
        }
        pass(&w, Duration::from_secs(1));
    }
}

/// Everybody of `bodies` is where the world's tree has them: on the node that their last row in the log names.
fn stand_as_written(w: &Seeded, bodies: &[Id]) {
    pass(w, Duration::from_secs(5));
    let mut on: BTreeMap<Id, Id> = BTreeMap::new();
    for p in logged_all(w) {
        let Some(Value::Array(rows)) = p.rest.get(&answers::BODIES) else {
            continue;
        };
        for (body, pose, _) in rows.iter().filter_map(worldd::bodies::read_row) {
            on.insert(body, pose.frame.node);
        }
    }
    let (copy, _) = served_copy(w);
    let t = copy.tree();
    for (k, b) in bodies.iter().enumerate() {
        let parent = t.handle(*b).and_then(|h| t.node(h)?.parent());
        assert_eq!(
            on.get(b).copied(),
            parent,
            "Soul {k} is where it is written"
        );
    }
}

/// Both rails of the shade lie on one side of it, and both bents on the other. The crew that brings the first rail
/// comes to a bent whose holder stands in its opening.
#[test]
fn a_shade_goes_up_with_both_its_rails_on_one_side() {
    let lay = [
        ("bent_a", (-3_600, -1_500, 0)),
        ("bent_b", (-3_600, 1_500, 0)),
        ("rail_l", (3_400, 0, 0)),
        ("rail_r", (4_400, 0, 0)),
        ("cloth", (0, 5_500, 0)),
    ]
    .map(|(label, at)| (label.to_owned(), at));
    let crew = Crew::of(vec![USUAL; 5]);
    let came = goes_up("rails-one-side", SHADE, &lay, &crew, usize::MAX);
    assert_eq!(came.set, came.of, "{came:?}");
}

/// Numbers a table's row by itself: the same row lays the same places every time.
struct Numbers(u64);

impl Numbers {
    /// One of `from..=to`.
    fn one(&mut self, from: i64, to: i64) -> i64 {
        self.0 = self.0.wrapping_add(0x9e37_79b9_7f4a_7c15);
        let mut n = self.0;
        n = (n ^ (n >> 30)).wrapping_mul(0xbf58_476d_1ce4_e5b9);
        n = (n ^ (n >> 27)).wrapping_mul(0x94d0_49bb_1331_11eb);
        from + ((n ^ (n >> 31)) % (to - from + 1).unsigned_abs()) as i64
    }
}

/// The ground a thing of `size` (mm, along its x and z) takes at `lies`, `room` wider all round: its corners.
fn taken(size: [i64; 2], (x, z, yaw): Lies, room: i64) -> [Vec3; 4] {
    let q = Quat::from_yaw_mdeg(yaw).unwrap();
    let [a, b] = size.map(|s| (s / 2 + room) * 1000);
    [(a, b), (-a, b), (-a, -b), (a, -b)].map(|(u, v)| {
        q.rotate(v3(u, 0, v))
            .unwrap()
            .plus(v3(x * 1000, 0, z * 1000))
            .unwrap()
    })
}

/// Whether two such pieces of ground are apart.
fn apart(a: &[Vec3; 4], b: &[Vec3; 4]) -> bool {
    [a, b].iter().any(|q| {
        (0..2).any(|i| {
            let (nx, nz) = ((q[i + 1].z - q[i].z) / 1000, (q[i].x - q[i + 1].x) / 1000);
            let ends = |p: &[Vec3; 4]| {
                let on = p.map(|c| nx * (c.x / 1000) + nz * (c.z / 1000));
                (*on.iter().min().unwrap(), *on.iter().max().unwrap())
            };
            let ((l, h), (m, n)) = (ends(a), ends(b));
            h < m || n < l
        })
    })
}

/// Places for all parts of `plan`, by the number `row`: anywhere within 7 m of its point, turned any way, clear of the
/// plan's own ground, of each other and of where the builders start.
pub(super) fn somewhere(plan: Plan, row: u64) -> Vec<(String, Lies)> {
    let kinds = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../../content/kinds");
    let mut sizes = BTreeMap::new();
    for group in ["construction", "carpentry"] {
        for f in std::fs::read_dir(kinds.join(group)).unwrap() {
            let entry = json::parse(&std::fs::read_to_string(f.unwrap().path()).unwrap()).unwrap();
            let Some(b) = (entry.get("geometry")).and_then(|g| g.get("bounds_mm")?.arr()) else {
                continue;
            };
            let mm = |v: &J| v.to_json().parse::<f64>().unwrap() as i64;
            sizes.insert(
                field(&entry, "kind").to_owned(),
                [0, 1, 2].map(|i| mm(&b[i])),
            );
        }
    }
    let entry = pinned(&kinds.join(format!("{}.json", plan.file)), plan.hash);
    let slots = entry.get("slots").and_then(J::obj).unwrap();
    let mut numbers = Numbers(row);
    let [wide, _, deep] = sizes[field(&entry, "kind")];
    'all: loop {
        let mut full = vec![
            taken([wide, deep], (0, 0, 0), 300),
            taken([3_000, 2_700], (-4_000, -7_000, 0), 300),
        ];
        let mut lay = Vec::new();
        for (label, slot) in slots {
            // A part taller than it is wide lies on its side, its height along its x.
            let size = match sizes[slot_kind(slot)] {
                [x, y, z] if y > x.max(z) => [y, x],
                [x, _, z] => [x, z],
            };
            let found = (0..200).find_map(|_| {
                let at = (
                    numbers.one(-7_000, 7_000),
                    numbers.one(-7_000, 7_000),
                    numbers.one(0, 23) * 15_000,
                );
                let own = taken(size, at, 300);
                full.iter().all(|o| apart(&own, o)).then_some((at, own))
            });
            let Some((at, own)) = found else {
                continue 'all;
            };
            full.push(own);
            lay.push((label.clone(), at));
        }
        return lay;
    }
}

/// #9242: a builder with free hands stands in its own build's way for good, a little off the way itself: beside one who
/// lifts, or where a part would turn. It steps clear, and the place goes in. `row` lays the parts so, `before` places
/// are in when it happens, and `says` is what the build then says of it.
fn a_builder_steps_clear(tag: &str, row: u64, before: usize, says: &str) {
    let deck = PLANS[1];
    let crew = Crew::of(vec![USUAL; 6]);
    let came = goes_up(tag, deck, &somewhere(deck, row), &crew, before + 1);
    assert!(came.told.contains_key(says), "SETUP: {came:?}");
    assert!(came.set > before, "{came:?}");
}

#[test]
fn i9242_a_builder_beside_one_who_lifts_steps_clear() {
    a_builder_steps_clear("clear-lift", 15, 2, "member.lift-held");
}

#[test]
fn i9242_a_builder_where_a_part_would_turn_steps_clear() {
    a_builder_steps_clear("clear-turn", 1, 4, "site.occupied");
}

/// A table of builds, by hand. Each line of the file `PARTS_ANYWHERE`: a plan, the number of builders (or how tall each
/// is, `1700,1800`), and either a row's number or the parts' places (`<label>:<x>,<z>,<yaw>`, spaces between; a part
/// left out isn't there; they are placed in the row's order). `from=<x>,<z>;...` says where the builders stand when they
/// join, `after=<ms>,...` how long after the first each joins. `PARTS_AT_ONCE` worlds run at once, each until `PARTS_ENOUGH` places hold their part (all of
/// them without it).
#[test]
#[ignore = "by hand: a table of many builds"]
fn table_of_places() {
    let rows = std::fs::read_to_string(std::env::var("PARTS_ANYWHERE").unwrap()).unwrap();
    let at_once = std::env::var("PARTS_AT_ONCE").map_or(1, |n| n.parse().unwrap());
    let enough = std::env::var("PARTS_ENOUGH").map_or(usize::MAX, |n| n.parse().unwrap());
    let rows: Vec<(usize, &str)> = rows.lines().filter(|l| !l.is_empty()).enumerate().collect();
    let next = std::sync::atomic::AtomicUsize::new(0);
    std::thread::scope(|on| {
        for _ in 0..at_once {
            on.spawn(|| {
                while let Some((n, row)) =
                    rows.get(next.fetch_add(1, std::sync::atomic::Ordering::Relaxed))
                {
                    let (said, words): (Vec<&str>, Vec<&str>) =
                        row.split_whitespace().partition(|w| w.contains('='));
                    let said = |name: &str| said.iter().find_map(|w| w.strip_prefix(name));
                    let plan = PLANS
                        .into_iter()
                        .find(|p| p.file.ends_with(words[0]))
                        .expect("a plan");
                    let tall: Vec<i64> = match words[1].contains(',') {
                        true => words[1].split(',').map(|h| h.parse().unwrap()).collect(),
                        false => vec![USUAL; words[1].parse().unwrap()],
                    };
                    let mut crew = Crew::of(tall);
                    if let Some(from) = said("from=") {
                        let point = |p: &str| {
                            let (x, z) = p.split_once(',').unwrap();
                            (x.parse().unwrap(), z.parse().unwrap())
                        };
                        crew.from = from.split(';').map(point).collect();
                    }
                    if let Some(after) = said("after=") {
                        crew.after = after.split(',').map(|n| n.parse().unwrap()).collect();
                    }
                    let lay: Vec<(String, Lies)> = match words[2].parse() {
                        Ok(number) => somewhere(plan, number),
                        Err(_) => (words[2..].iter())
                            .map(|w| {
                                let (label, at) = w.split_once(':').unwrap();
                                let at: Vec<i64> =
                                    at.split(',').map(|n| n.parse().unwrap()).collect();
                                (label.to_owned(), (at[0], at[1], at[2]))
                            })
                            .collect(),
                    };
                    let tag = format!("anywhere-{n}");
                    let came = std::panic::catch_unwind(|| {
                        goes_up(&tag, plan, &lay, &crew, enough)
                    });
                    if let Ok(c) = &came {
                        eprintln!("{tag}: told {:?}", c.told);
                    }
                    match came {
                        Ok(c) => eprintln!(
                            "ROW {n} {} | complete {} | {} of {} | {} s | longest {} s | {} times {:?} | backs-out {} | {}",
                            words[..3].join(" "),
                            match c.set {
                                set if set == c.of => "yes",
                                set if set >= enough => "not asked, enough",
                                _ => "no",
                            },
                            c.set,
                            c.of,
                            c.after,
                            c.longest,
                            c.most_said.0,
                            c.most_said.1,
                            c.told.get("member.backs-out").unwrap_or(&0),
                            c.says
                        ),
                        Err(_) => eprintln!("ROW {n} {} | broke off", words[..3].join(" ")),
                    }
                }
            });
        }
    });
}
