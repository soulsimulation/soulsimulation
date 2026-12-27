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
/// The run takes no more real time than this.
const REAL_MOST: Duration = Duration::from_secs(75 * 60);
/// How soon the next part is out once nobody keeps it in its place any more.
const GOES_ON: Duration = Duration::from_secs(120);

/// `text`, an assembly's entry, admitting a take-apart.
fn apart_too(text: &str) -> String {
    if text.contains("\"take_apart\"") {
        return text.to_owned();
    }
    let key = "\"children\"";
    let from = text.find(key).expect("its children") + key.len();
    let open = from + text[from..].find('{').expect("an object") + 1;
    let child = r#""take_apart":{"kind":"mars:take_apart_activity","most":1},"#;
    format!("{}{child}{}", &text[..open], &text[open..])
}

/// The world's log read on from where it was, and the world as it stands there.
struct Reader {
    log: std::fs::File,
    base: Vec<u8>,
    cursor: sim::log::At,
    copy: replica::apply::Replica,
}

impl Reader {
    /// From now on, while nothing happens in the world.
    fn new(w: &Seeded) -> Reader {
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
    fn read_on(&mut self) -> Vec<Part> {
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
    /// How much farther than a hand reaches a part is held here, µm: no farther, but where the world lets it down beside
    /// somebody who stays under it, a tenth of a metre at most.
    beside: i64,
    read: Reader,
    /// The last so many of them have nothing to do with it.
    others: usize,
    /// Who of those says that it stays, once it was asked aside.
    stays: bool,
    /// They stand up on it, where nobody is led off.
    up: bool,
    /// Without them led aside it does not come down.
    leads: bool,
    /// They come down when asked, to where they are told: otherwise they never move.
    comes: bool,
    /// The places that the part of each place is joined to: those hold it up.
    rests: BTreeMap<String, Vec<String>>,
    /// Where they stay up on it, what they come down by, besides what they stand on.
    by: &'static [&'static str],
    /// Where each was told to go last, by its node there.
    told: std::cell::RefCell<BTreeMap<Id, replica::intents::Stand>>,
    /// Each who was asked aside, and each who was led, when.
    asked: std::cell::RefCell<Vec<(i64, Id)>>,
    led: std::cell::RefCell<Vec<(i64, Id)>>,
}

/// Where the part of a place lay before, mm from the site, and its turn; none for a part that nobody carries.
type Lay<'a> = &'a dyn Fn(&str) -> Option<(i64, i64, i64)>;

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
    (file, more): (&str, &[(&str, String)]),
    (set, souls, up): (usize, u64, Option<&str>),
    lay: Lay<'_>,
    built: bool,
    (rest, stand, others): (Lay<'_>, &[(i64, i64)], usize),
) -> Down {
    let d = scratch(tag);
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
    ] {
        std::fs::copy(kinds.join(from), entries.join(to)).unwrap();
    }
    for (name, text) in more {
        std::fs::write(entries.join(format!("{name}.json")), text).unwrap();
    }
    let path = entries.join(format!("{file}.json"));
    let text = apart_too(&std::fs::read_to_string(&path).unwrap());
    std::fs::write(&path, &text).unwrap();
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
    // The test world's open ground ends with the last 16 m square a thing reaches: stools far out keep it open.
    for dx in [-12_500, 0, 12_500] {
        for dz in [-13_000, 11_000] {
            ops.push(loose("eden:stool", dx, dz, 0, ops.len() + 1));
        }
    }
    let ids = place(&w, &socket, author, &ops);
    let site = ids[&1];
    if !built {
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
    }

    let mut hands: Vec<Hand> = w.souls.iter().map(|s| Hand::new(&socket, &w, *s)).collect();
    if built {
        goes_up(&w, &mut hands, site, set);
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
    let kind = "mars:take_apart_activity";
    let pin = pinned_activity(&w, kind);
    let got = hands[0].act("activity:propose", site, BTreeMap::from([(1, pin)]));
    assert_eq!(got.kind, 1, "{got:?}");
    let apart = created_by(&w, &got.entries, &format!("{kind}@"));
    let join = hands.len() - others;
    for (k, h) in hands.iter_mut().take(join).enumerate() {
        let got = h.act("activity:join", apart, BTreeMap::new());
        assert_eq!(got.kind, 1, "Soul {k}: {got:?}");
    }
    let parts = (1u64..)
        .zip(slots)
        .map(|(k, (label, _))| {
            let id = in_slot(read.copy.tree(), site, k).unwrap_or_else(|| panic!("{label} is set"));
            (k, (id, label.clone()))
        })
        .collect();
    Down {
        bodies: w.souls.iter().map(|s| body_of(&w, *s)).collect(),
        w,
        _server: server,
        hands,
        site,
        apart,
        parts,
        beside: 0,
        read,
        others,
        stays: false,
        up: false,
        leads: false,
        comes: false,
        rests: slots
            .iter()
            .map(|(label, slot)| (label.clone(), joined_to(slot)))
            .collect(),
        by: &[],
        told: std::cell::RefCell::default(),
        asked: Default::default(),
        led: Default::default(),
    }
}

/// The places that the entry `slot` of a place joins its part to.
fn joined_to(slot: &J) -> Vec<String> {
    let joins = slot.get("joins").and_then(J::arr).unwrap_or(&[]);
    let to = |j: &J| j.get("to").and_then(J::str).map(str::to_owned);
    joins.iter().filter_map(to).collect()
}

/// All of `hands` join one build of the plan at `site` and leave it once its first `set` places are filled.
fn goes_up(w: &Seeded, hands: &mut [Hand], site: Id, set: usize) {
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
    while filled < set {
        read.read_on();
        let t = read.copy.tree();
        let now = (1..=set as u64).filter(|k| in_slot(t, site, *k).is_some());
        let now = now.count();
        if now != filled {
            (filled, progress) = (now, world_tick(w));
            println!("tick {} IN {filled} of {set}", progress - from);
        }
        assert!(
            world_since(w, progress) <= STOPPED,
            "{filled} of {set} went up: {:?}",
            super::teardown::says_in(t, build)
        );
        pass(w, Duration::from_millis(250));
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
            let who = self.bodies.last().unwrap();
            let at = feet.get(who).and_then(|(on, p)| {
                let to = xform_to(t, t.handle(*on)?, t.handle(self.w.ground)?).ok()?;
                to.point(*p).ok().filter(|p| p.y > 100_000)
            });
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
        let named = |s: &str| s.contains(&who) && (!self.up || s.starts_with("part.stood-on: "));
        assert!(
            said.as_deref().is_some_and(named),
            "{who} is not named: {said:?}"
        );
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
        let keeps = self.stays || self.up && !self.comes;
        let whole = n == self.parts.len();
        // Who stays went at this tick at last, with how many parts out; and where each was told to go.
        let mut gone: Option<(i64, usize)> = None;
        let (mut stood, mut to_go) = (None, BTreeMap::new());
        let (from, began) = (world_tick(&self.w), Instant::now());
        let (mut progress, mut shown) = (from, from);
        let mut feet: BTreeMap<Id, (Id, Vec3)> = BTreeMap::new();
        let (mut away, mut lain) = (BTreeMap::new(), BTreeMap::new());
        let mut why = String::new();
        let mut said = false;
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
            if let Some((_, who)) = asked.filter(|_| self.stays && !said) {
                let k = self.bodies.iter().position(|b| *b == who).unwrap();
                let got = self.hands[k].act("activity:decline", self.apart, BTreeMap::new());
                assert_eq!(got.kind, 1, "Soul {k} says that it stays: {got:?}");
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
            let last = self.bodies.last().and_then(|b| feet.get(b)).copied();
            stood = stood.or(last);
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
                    println!("LIESAT {label} {:?}", t.handle(*id).and_then(|h| t.node(h)).and_then(|n| n.place()).map(|p| p.position));
                }
            }
            let up = |b: &Id| {
                (feet.get(b)).is_some_and(|(on, p)| *on != self.w.ground || p.y >= 100_000)
            };
            let all = whole && (!self.up || self.comes || gone.is_some());
            let done =
                wanted.iter().all(|k| lain.contains_key(k)) && !(all && self.bodies.iter().any(up));
            let still = world_since(&self.w, progress) > STOPPED;
            if done && stay.is_empty() {
                break None;
            }
            if keeps && gone.is_none() && (still || done && self.is_over(false)) {
                println!(
                    "STAYED {} of {n} out in {} ticks, {stay:?} stay",
                    away.len(),
                    progress - from
                );
                assert!(done || !self.up, "all else comes out: {why}");
                assert_eq!(away.len(), lain.len(), "nothing hangs");
                // Up there one who said nothing makes room for who walks by, as anybody does.
                let off = if self.stays { 10_000 } else { 700_000 };
                let there = stood.zip(last).is_some_and(|((a, p), (b, q))| {
                    a == b && sim::reach::flat([p.x, p.z], [q.x, q.z]) <= off
                });
                assert!(
                    there && self.led.borrow().is_empty(),
                    "moved from {stood:?} to {last:?}"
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
        // Only who has nothing to do with it is asked aside, and led only once it was asked, and never when it stays or is
        // up on it.
        let others = &self.bodies[self.bodies.len() - self.others..];
        let (asked, led) = (self.asked.borrow(), self.led.borrow());
        assert!(asked.iter().all(|(_, b)| others.contains(b)), "{asked:?}");
        for (at, who) in led.iter() {
            assert!(asked.iter().any(|(t, b)| b == who && t < at), "{led:?}");
        }
        assert!(!led.is_empty() || !self.leads, "nobody was led aside");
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
                    if off > FAR + self.beside {
                        { println!("FAR {label}: {off} µm, at {} high, by {:?} at {f:?}, hold {at:?}, phase {}", pose.pos.y, self.bodies.iter().position(|b| *b == h.body), on.phase); bad.push(format!("{label}: held from {off} µm away")); }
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
                let was = feet.insert(body, (pose.frame.node, pose.position));
                if self.bodies.last() == Some(&body) && self.bodies.len() == 7 && was.is_some_and(|w| w != (pose.frame.node, pose.position)) {
                    println!("tick {at} ONES PLACE {:?} to {:?}", was.map(|w| (show(w.0), w.1)), (show(pose.frame.node), pose.position));
                    println!("tick {at} WITH {:?}", part.effects.iter().flat_map(|e| e.events.iter().flatten()).filter(|v| !v.name.as_str().contains("carry")).map(|v| v.name.as_str().to_owned()).collect::<Vec<_>>());
                }
            }
        }
        for v in part.effects.iter().flat_map(|e| e.events.iter().flatten()) {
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
                    self.asked.borrow_mut().push((at, who));
                    let to = v.fields.get(&7);
                    let to = to.and_then(replica::intents::Stand::from_value);
                    self.told.borrow_mut().extend(to.map(|to| (who, to)));
                }
                "souls:step-aside" if !v.fields.contains_key(&6) => {
                    println!("tick {at} ASIDE {:?}", v.fields.iter().map(|(k, v)| (*k, read_id(v).map(show).unwrap_or_else(|_| format!("{v:?}")))).collect::<Vec<_>>());
                }
                "souls:step-aside" if v.fields.contains_key(&6) => {
                    let who = v.fields.get(&3).and_then(|v| read_id(v).ok()).unwrap();
                    println!("tick {at} LEADS {}: {}", show(who), text(6));
                    self.led.borrow_mut().push((at, who));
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

#[test]
#[ignore = "nightly: a whole row of two bays and two storeys taken down, 43 parts one after another"]
fn i9142_six_joins_take_two_bays_of_two_storeys_down() {
    row_comes_down("9142-down", 43, false);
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

/// And when it says that it stays: those who hold the chest are not kept for as long. It comes down beside, and they are
/// free.
#[test]
fn i9142_nobody_is_kept_holding_a_long_chest_over_one_who_stays() {
    let mut down = under_the_chest("9142-over-one", 1);
    (down.stays, down.beside) = (true, 100_000);
    down.all_down(&|label| label == "chest", false);
}

/// A timber shade without its cloth, taken down by five, with a sixth who has nothing to do with it where a rail is to
/// lie, and says that it `stays` or says nothing.
fn shade_past(tag: &str, stays: bool) {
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
    let mut down = set_up_as(tag, plan, set, &lay, false, (&|_| None, &stand, 1));
    (down.stays, down.leads) = (stays, !stays);
    down.all_down(&|_| true, false);
}

/// It stays: the rail's crew goes round it.
#[test]
fn i11082_a_shade_comes_down_round_one_where_a_rail_is_to_lie() {
    shade_past("11082-shade", true);
}

/// It says nothing: it is asked aside and led a step.
#[test]
fn i11082_one_where_a_rail_of_a_shade_is_to_lie_is_led_aside() {
    shade_past("11082-shade-led", false);
}

/// The row of two bays and two storeys, taken down by six, with a seventh who has nothing to do with it at `at`, mm from
/// its middle.
fn row_past(tag: &str, at: (i64, i64), stays: bool) {
    let mut down = row_with(tag, 43, at);
    (down.stays, down.leads) = (stays, !stays);
    down.all_down(&|_| true, false);
}

/// The same before anybody does anything.
fn row_with(tag: &str, parts: usize, at: (i64, i64)) -> Down {
    let mut stand: Vec<_> = [-3, -2, -1, 1, 2, 3].map(|k| (-6_000, k * 1_000)).to_vec();
    stand.push(at);
    let plan = ("deck_row_2_storey_2", &[][..]);
    let lay = |label: &str| Some(lies(label));
    set_up_as(
        tag,
        plan,
        (parts, 7, None),
        &lay,
        false,
        (&|_| None, &stand, 1),
    )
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
    let mut down = row_with("11082-row-up", 43, (0, -1_500));
    (down.up, down.comes) = (true, true);
    down.all_down(&|_| true, false);
}

#[test]
#[ignore = "nightly: a whole row of two bays and two storeys taken down, 43 parts one after another"]
fn i11082_a_row_comes_down_but_for_what_one_stands_on() {
    let mut down = row_with("11082-row-stood-on", 43, (0, -1_500));
    down.up = true;
    down.all_down(&|_| true, false);
}

/// The lower storey alone, and they stand on the one sheet of it that no ladder comes up to but one between two that
/// have one: of those two one stays, for they come down by it, and so does all that holds both up.
#[test]
#[ignore = "nightly: a lower storey over two bays taken down but for what one stands on, 25 parts at most"]
fn i11082_a_deck_keeps_the_way_down_of_one_up_on_it() {
    let mut down = row_with("11082-row-way-down", LOWER, (0, 700));
    (down.up, down.by) = (true, &["sheet_2_2"]);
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
    row_past("11082-row-deck-stays", (1_100, 1_400), true);
}
