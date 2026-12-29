//! #9142, #9131: a beam, a 2x4 and a plywood sheet go from the ground to their places on the second storey of
//! `construction/deck_row_2_storey_2`, each by its Souls' own commands: two lift it and stand outside the row, two or
//! three stand on the first deck, joined apart from the crew, and `part:put` hands it up to them. The creator has built
//! the storey below and puts in what the next part rests on; no Soul is moved by anyone else.
//!
//! Read from the log for every tick from the put to the seat: at least two hold the part, or one while it bears on
//! what is under it, each within the engine's own reach of its hold; it never jumps, and nobody it is handed past
//! stands in it. When somebody above goes on the way, or the world is started again, it hangs nowhere with nobody at it. Over the whole run no body moves farther in a tick than a walk takes it.
use super::held_unstuck::carried_pose;
use super::member_bay::{place, slot_kind};
use super::*;
use replica::rules::json::Value as J;
use sim::activity::carry::grips::{GRIPS, Holds};
use sim::activity::carry::{Fixed, overlap};
use sim::ground::scene::xform_to;
use worldd::assembly::in_slot;

/// The storey below: the plan's first places.
const BELOW: u64 = 25;
/// The middle of each lower sheet of the first bay along the row, mm.
const DECKS: [(&str, i64); 2] = [("sheet_1_1", -2060), ("sheet_1_2", -841)];
/// The farthest a body goes in one tick, µm: a walk's 1.4 m/s is 70 mm.
const TICK_FAR: i64 = 150_000;
/// How near the place it is raised from a part is carried, mm.
const NEAR: i64 = 18;
/// A standard body's radius and height, µm.
const BODY: (i64, i64) = (280_000, 1_750_000);
/// How high it reaches, µm.
const REACH: i64 = 2_060_000;

/// Whether a thing at `pose` on `ground`, `half` long and wide each way, bears on what stands under it.
pub(super) fn bears(
    t: &replica::tree::Tree,
    ground: Id,
    pose: &sim::ground::scene::Xform,
    half: [i64; 2],
) -> bool {
    let ring = [(-1, -1), (1, -1), (1, 1), (-1, 1)].map(|(i, k)| {
        let q = pose.point(v3(i * half[0], 0, k * half[1])).unwrap();
        [q.x, q.z]
    });
    let fixed = Fixed::of(t, ground).unwrap();
    let mut under = fixed.quads.iter().zip(&fixed.heights);
    under.any(|(q, h)| (h[1] - pose.pos.y).abs() <= 1_000 && overlap(&ring, q))
}

pub(super) struct Deck {
    pub(super) w: Seeded,
    pub(super) server: Served,
    socket: PathBuf,
    author: (Id, Actor),
    pub(super) hands: Vec<Hand>,
    pub(super) bodies: Vec<Id>,
    pub(super) slots: Vec<(String, J)>,
    pub(super) row: Id,
    /// How high the tallest of them reaches above its feet, µm.
    pub(super) reach: i64,
    /// How much farther than most each of the crew reaches on the plan: those who are wider.
    pub(super) more: BTreeMap<Id, i64>,
    loose: BTreeMap<u64, Id>,
    floors: [Id; 2],
}

fn at(dx: i64, dz: i64) -> Vec3 {
    v3(
        (testworld::SITE_X + dx) * 1000,
        0,
        (testworld::YARD_Z + dz) * 1000,
    )
}

impl Deck {
    /// Six Souls by the row with its lower storey built, and one loose part of each of `loose` (its kind and where it
    /// lies, mm from the row's middle).
    fn serve(tag: &str, loose: &[(&str, i64, i64)]) -> Deck {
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
        let plan = kinds.join("construction/deck_row_2_storey_2.json");
        let plan = json::parse(&std::fs::read_to_string(plan).unwrap()).unwrap();
        let slots = plan.get("slots").unwrap().obj().unwrap().to_vec();
        let (x, z) = (testworld::SITE_X, testworld::YARD_Z);
        let w = seed_entries(
            &d,
            &testworld::generate(1, 0).unwrap().text,
            6,
            (x / 1000 - 9, z / 1000),
            Some(&entries),
        );
        let author = creator(0xe4);
        static_creator(&w, author.0);
        let socket = d.join("s");
        let server = serve_clocked(&w, &socket);
        server.line("listening ", 120);
        let (_, rules) = served_copy(&w);
        let far = [
            (-12_500, -13_000),
            (0, -13_000),
            (12_500, -13_000),
            (-12_500, 11_000),
            (12_500, 11_000),
        ];
        // The test world's open ground ends with the last square a thing reaches: stools far out keep it open.
        let ops: Vec<Op> = [("mars:deck_row_2_storey_2", 0, 0)]
            .into_iter()
            .chain(loose.iter().copied())
            .chain(far.map(|(dx, dz)| ("eden:stool", dx, dz)))
            .enumerate()
            .map(|(k, (kind, dx, dz))| {
                let p = at(dx, dz);
                let mut op = on_ground(&w, &rules, kind, (p.x, p.z));
                let Op::Place { name, .. } = &mut op else {
                    unreachable!()
                };
                *name = k as u64 + 1;
                op
            })
            .collect();
        let ids = place(&w, &socket, author, &ops);
        let hands = w.souls.iter().map(|s| Hand::new(&socket, &w, *s)).collect();
        let mut k = Deck {
            row: ids[&1],
            reach: REACH,
            more: BTreeMap::new(),
            loose: (0..loose.len() as u64)
                .map(|n| (n, ids[&(n + 2)]))
                .collect(),
            floors: [ids[&1]; 2],
            w,
            server,
            socket,
            author,
            hands,
            bodies: Vec::new(),
            slots,
        };
        let below: Vec<String> = k.slots[..BELOW as usize]
            .iter()
            .map(|s| s.0.clone())
            .collect();
        k.fill(&below.iter().map(String::as_str).collect::<Vec<_>>());
        // Each stands west of the row first: a Soul's first walk gives the log its body.
        let west: Vec<_> = (0..6)
            .map(|s| (s, (-6_500, -2_500 + 1_000 * s as i64)))
            .collect();
        k.walk(&west, "west of the row");
        k.bodies = k.w.souls.iter().map(|s| body_of(&k.w, *s)).collect();
        let (copy, _) = served_copy(&k.w);
        let t = copy.tree();
        k.floors = DECKS.map(|(name, _)| {
            let sheet = in_slot(t, k.row, k.number(name)).expect(name);
            t.children(t.handle(sheet).unwrap())
                .unwrap_or(&[])
                .iter()
                .filter_map(|h| t.node(*h))
                .find(|n| {
                    replica::world_model::plain(n.kind().as_str()) == sim::ground::scene::FLOOR
                })
                .map(|n| n.id())
                .expect("the sheet's floor")
        });
        k
    }

    /// A row some other test served, for [`Deck::judge`] and [`Deck::nobody_jumped`].
    pub(super) fn of(
        (w, server, socket, author): (Seeded, Served, PathBuf, (Id, Actor)),
        hands: Vec<Hand>,
        (row, slots): (Id, Vec<(String, J)>),
    ) -> Deck {
        Deck {
            bodies: w.souls.iter().map(|s| body_of(&w, *s)).collect(),
            w,
            server,
            socket,
            author,
            hands,
            slots,
            row,
            reach: REACH,
            more: BTreeMap::new(),
            loose: BTreeMap::new(),
            floors: [row; 2],
        }
    }

    /// Where the creator's edits go, and who that is.
    pub(super) fn creator(&self) -> (&Path, (Id, Actor)) {
        (&self.socket, self.author)
    }

    fn number(&self, name: &str) -> u64 {
        1 + self.slots.iter().position(|s| s.0 == name).unwrap() as u64
    }

    /// The creator puts a part into each of `names`.
    fn fill(&self, names: &[&str]) {
        let (_, rules) = served_copy(&self.w);
        let ops: Vec<Op> = names
            .iter()
            .enumerate()
            .map(|(k, n)| {
                let slot = self.number(n);
                let kind = slot_kind(&self.slots[slot as usize - 1].1);
                let mut op = on_ground(&self.w, &rules, kind, (0, 0));
                let Op::Place {
                    name, parent, at, ..
                } = &mut op
                else {
                    unreachable!()
                };
                *name = k as u64 + 1;
                *parent = Ref::Node(self.row);
                *at = Spot {
                    slot: Some(slot),
                    position: Vec3::ZERO,
                    orientation: Quat::IDENTITY,
                    support: Support::Slot,
                };
                op
            })
            .collect();
        super::member_wait::edit_more(&self.w, &self.socket, self.author, &ops);
    }

    fn walk(&mut self, to: &[(usize, (i64, i64))], what: &str) {
        for (k, (x, z)) in to {
            self.hands[*k].walk_to(self.w.ground, at(*x, *z));
        }
        for (k, p) in to {
            let got = socket_end(&mut self.hands[*k].s);
            assert_eq!(got.kind, 1, "{what}: Soul {k} to {p:?}: {got:?}");
        }
    }

    /// Soul `k` walks to `(x, z)` on the first deck, mm from the row's middle: from outside, by the end frame's ladder.
    fn deck_walk(&mut self, k: usize, (x, z): (i64, i64)) {
        let n = usize::from(z > -1450);
        let to = Value::Array(vec![
            int(x * 1000),
            int(19_000),
            int((z - DECKS[n].1) * 1000),
        ]);
        let got = self.hands[k].act("eden:walk", self.floors[n], BTreeMap::from([(1, to)]));
        let p = self.mm(self.bodies[k]);
        let off = (p[0] - x).abs().max((p[2] - z).abs());
        assert!(
            got.kind == 1 && off <= 100 && p[1] == 2_010,
            "Soul {k} to {x}, {z} on the deck: at {p:?}, {got:?}"
        );
    }

    /// Where body `b` last was, mm from the row's middle.
    pub(super) fn mm(&self, b: Id) -> [i64; 3] {
        let (copy, _) = served_copy(&self.w);
        let t = copy.tree();
        let ground = t.handle(self.w.ground).unwrap();
        let (node, p) = super::deck::body_on(&self.w, b);
        let on = xform_to(t, t.handle(node).unwrap(), ground).unwrap();
        let p = on.point(p).unwrap();
        [
            p.x / 1000 - testworld::SITE_X,
            p.y / 1000,
            p.z / 1000 - testworld::YARD_Z,
        ]
    }

    /// Souls 2.. climb to `above` on the deck; Souls 0 and 1, at `by`, take loose part `n` up. Returns their crew and it.
    fn lifted(
        &mut self,
        n: u64,
        name: &str,
        by: [(usize, (i64, i64)); 2],
        above: &[(usize, (i64, i64))],
    ) -> (Id, Id) {
        let part = self.loose[&n];
        for (k, p) in above {
            self.deck_walk(*k, *p);
        }
        self.walk(&by, &format!("{name}: to where it lies"));
        let partner = Value::Array(vec![self.bodies[1].to_value()]);
        let got = self.hands[0].act(
            "activity:offer",
            self.w.ground,
            BTreeMap::from([
                (1, pinned_activity(&self.w, "mars:carry_activity")),
                (2, Value::Text(Name::new("mars:front").unwrap())),
                (3, partner),
            ]),
        );
        assert_eq!(got.kind, 1, "{name}: a crew offered: {got:?}");
        let crew = created_by(&self.w, &got.entries, "mars:carry_activity@");
        let got = self.hands[1].act("activity:accept", crew, BTreeMap::new());
        assert_eq!(got.kind, 1, "{name}: accepted: {got:?}");
        let what = BTreeMap::from([(1, part.to_value())]);
        let got = self.hands[0].act("part:take", crew, what);
        assert_eq!(got.kind, 1, "{name}: taken: {got:?}");
        (crew, part)
    }

    /// Those on the deck climb down one after the other, the nearest to the ladder first.
    fn climb_down(&mut self) {
        for k in [3, 4, 2] {
            let to = WAIT.iter().find(|w| w.0 == k).unwrap();
            self.walk(&[*to], "down again");
        }
    }

    /// Souls 2.. join `crew` apart from those who carry, `n` of them.
    fn join_apart(&mut self, crew: Id, n: usize) {
        self.join_apart_from(crew, 2..2 + n);
    }

    fn join_apart_from(&mut self, crew: Id, souls: std::ops::Range<usize>) {
        for k in souls {
            let role = Value::Text(Name::new("mars:stay").unwrap());
            let got = self.hands[k].act("activity:join", crew, BTreeMap::from([(1, role)]));
            assert_eq!(got.kind, 1, "Soul {k} joins apart: {got:?}");
        }
    }

    /// The middle of `crew`'s part, mm from the row's.
    fn node(&self, crew: Id) -> (i64, i64) {
        let (copy, _) = served_copy(&self.w);
        let t = copy.tree();
        let ground = t.handle(self.w.ground).unwrap();
        let p = xform_to(t, t.handle(crew).unwrap(), ground).unwrap().pos;
        (
            p.x / 1000 - testworld::SITE_X,
            p.z / 1000 - testworld::YARD_Z,
        )
    }

    /// The two who carry walk `crew`'s part toward `to` once, each by the same way.
    fn carry_once(&mut self, crew: Id, to: (i64, i64)) {
        let node = self.node(crew);
        let by = [0, 1].map(|k| {
            let p = self.mm(self.bodies[k]);
            (k, (to.0 + p[0] - node.0, to.1 + p[2] - node.1))
        });
        self.walk(&by, &format!("carried to {to:?}"));
    }

    /// The two who carry walk `crew`'s part to `to`, each by the same way: what they hold is as long as it is. A walk
    /// ends up to 50 mm short of its spot, so they step out and come again until the part is there to [`NEAR`].
    fn carry(&mut self, crew: Id, to: (i64, i64)) {
        let mut were = Vec::new();
        for n in 0..20 {
            // Out along the row's side first, from the second time on: no two walks in are the same.
            let out = (to.0 + to.0.signum() * (350 + 17 * n), to.1);
            for spot in [out, to].into_iter().skip(usize::from(n == 0)) {
                self.carry_once(crew, spot);
            }
            let at = self.node(crew);
            if (at.0 - to.0).abs() <= NEAR && (at.1 - to.1).abs() <= NEAR {
                return;
            }
            were.push(at);
        }
        panic!("not carried to {to:?}: {were:?}");
    }

    /// Souls 0 and 1 take loose part `n` standing at `lies`, carry its middle to `from` (mm from the row's) and put it
    /// into `name`, those of `above` on the deck joined apart; before they join, the two below are refused.
    fn hand_up(
        &mut self,
        n: u64,
        name: &str,
        lies: [(i64, i64); 2],
        from: (i64, i64),
        above: &[(usize, (i64, i64))],
    ) {
        let up = above
            .iter()
            .map(|a| a.0)
            .collect::<std::collections::BTreeSet<_>>();
        let up = up.len();
        let (crew, part) = self.lifted(n, name, [(0, lies[0]), (1, lies[1])], above);
        self.carry(crew, from);
        let to = BTreeMap::from([
            (1, self.row.to_value()),
            (2, Value::Uint(self.number(name))),
        ]);
        let got = self.hands[0].act("part:put", crew, to.clone());
        assert_eq!(got.kind, 2, "{name}: put up by two below: {got:?}");
        self.join_apart(crew, up);
        self.goes_up(crew, part, name, above);
    }

    /// [`Deck::hand_up`] from where the world says: carried once to `away`, put from there, refused with the place it
    /// would go in from, walked there once and put again. The way it goes, mm.
    fn found_up(
        &mut self,
        n: u64,
        name: &str,
        lies: [(i64, i64); 2],
        away: (i64, i64),
        above: &[(usize, (i64, i64))],
    ) -> Vec<[i64; 2]> {
        let up = above.iter().map(|a| a.0);
        let up = up.collect::<std::collections::BTreeSet<_>>().len();
        let (crew, part) = self.lifted(n, name, [(0, lies[0]), (1, lies[1])], above);
        self.carry_once(crew, away);
        // One above is too few from everywhere: every place is asked for, and it takes this long.
        self.join_apart(crew, 1);
        let first = self.told_to_stand(crew, name);
        let near = above.iter().filter(|a| reaches(a.1, first)).count();
        assert!(near > 0, "{name}: {first:?} is by nobody of {above:?}");
        self.join_apart_from(crew, 3..2 + up);
        let place = self.told_place(crew, name);
        self.carry_once(crew, place);
        let at = self.node(crew);
        let off = (at.0 - place.0, at.1 - place.1);
        println!("FOUND {name}: told {place:?} at {away:?}, there but for {off:?} mm");
        assert!(
            off.0.abs() <= 60 && off.1.abs() <= 60,
            "a walk's end: {off:?}"
        );
        let before = super::deck::node_samples(&self.w, crew).len();
        self.goes_up(crew, part, name, above);
        let way = super::deck::node_samples(&self.w, crew).split_off(before);
        way.iter()
            .map(|p| [p.x / 1000 - testworld::SITE_X, p.y / 1000])
            .collect()
    }

    /// Asked where no place holds `crew`'s part on its way into `name`, with those above where they stand: the world
    /// names no place to carry it to and says where those above are to stand, the first of those, mm from the row's middle.
    fn told_to_stand(&mut self, crew: Id, name: &str) -> (i64, i64) {
        let to = BTreeMap::from([
            (1, self.row.to_value()),
            (2, Value::Uint(self.number(name))),
        ]);
        let real = Instant::now();
        let got = self.hands[0].act("part:put", crew, to);
        println!(
            "TOLD {name}, too few above, after {} ms: {} {} {}",
            real.elapsed().as_millis(),
            got.kind,
            got.reason,
            got.detail
        );
        assert_eq!(got.kind, 2, "{name}: too few above: {got:?}");
        assert!(
            got.detail.starts_with(worldd::assembly::UNHELD_FROM)
                && !got.detail.contains(worldd::assembly::FED_FROM),
            "{name}: a place named that does not hold it: {got:?}"
        );
        let (_, next) = got.detail.split_once("; next: those apart stand ").unwrap();
        let number = |axis: &str| -> i64 {
            let v = next.split_once(axis).unwrap().1;
            v.split(' ').next().unwrap().parse().unwrap()
        };
        (
            number("x=") - testworld::SITE_X,
            number("z=") - testworld::YARD_Z,
        )
    }

    /// Where the world says `crew`'s part would go into `name` from, mm from the row's middle, asked where it is now.
    fn told_place(&mut self, crew: Id, name: &str) -> (i64, i64) {
        let to = BTreeMap::from([
            (1, self.row.to_value()),
            (2, Value::Uint(self.number(name))),
        ]);
        let real = Instant::now();
        let got = self.hands[0].act("part:put", crew, to);
        println!(
            "TOLD {name} after {} ms: {} {} {}",
            real.elapsed().as_millis(),
            got.kind,
            got.reason,
            got.detail
        );
        assert_eq!(got.kind, 2, "{name}: too far off: {got:?}");
        let (_, said) = (got.detail.split_once(worldd::assembly::FED_FROM))
            .unwrap_or_else(|| panic!("{name}: no place named: {got:?}"));
        let number = |axis: &str| -> i64 {
            let v = said.split_once(axis).unwrap().1;
            v.split(' ').next().unwrap().parse().unwrap()
        };
        (
            number("x=") - testworld::SITE_X,
            number("z=") - testworld::YARD_Z,
        )
    }

    /// Those above joined, `crew`'s part goes up into `name` from where it is, and everybody leaves.
    fn goes_up(&mut self, crew: Id, part: Id, name: &str, above: &[(usize, (i64, i64))]) {
        let up = above.iter().map(|a| a.0);
        let up = up.collect::<std::collections::BTreeSet<_>>().len();
        let to = BTreeMap::from([
            (1, self.row.to_value()),
            (2, Value::Uint(self.number(name))),
        ]);
        let at = self.node(crew);
        let stood = above.iter().map(|a| self.mm(self.bodies[a.0]));
        println!(
            "PUT {name} from {at:?}, above {:?}",
            stood.collect::<Vec<_>>()
        );
        let start = logged_all(&self.w).len();
        let got = self.hands[0].act("part:put", crew, to);
        assert_eq!(got.kind, 1, "{name}: put from {at:?}: {got:?}");
        self.judge(start, crew, part, name, true);
        for k in (0..2 + up).rev() {
            let got = self.hands[k].act("activity:leave", crew, BTreeMap::new());
            assert_eq!(got.kind, 1, "{name}: Soul {k} leaves: {got:?}");
        }
        let (copy, _) = served_copy(&self.w);
        let slot = &self.slots[self.number(name) as usize - 1].1;
        let joins = slot.get("joins").and_then(J::arr).map_or(0, <[J]>::len);
        assert_eq!(
            in_slot(copy.tree(), self.row, self.number(name)),
            Some(part)
        );
        assert_eq!(
            joints_at(&self.w, part),
            joins,
            "{name}: joined to all under it"
        );
    }

    /// The log's parts from `start` on, to the seat if it was `seated`, else to the log's end: at every tick the part
    /// `name` is held, by nobody who is not within reach of it, and clear of everybody it goes past.
    pub(super) fn judge(&self, start: usize, crew: Id, part: Id, name: &str, seated: bool) {
        let kind = slot_kind(&self.slots[self.number(name) as usize - 1].1);
        let entry = J::Obj(seeded_entries(&self.w));
        let bounds: Vec<i64> = entry
            .get(kind)
            .and_then(|e| e.get("geometry"))
            .and_then(|g| g.get("bounds_mm"))
            .and_then(J::arr)
            .unwrap()
            .iter()
            .map(|v| v.to_json().parse::<i64>().unwrap() * 1000)
            .collect();
        let half = |v: usize| bounds[v] / 2;
        let who = |b: Id| self.bodies.iter().position(|x| *x == b).unwrap();
        let mut feet: BTreeMap<Id, Vec3> = BTreeMap::new();
        let mut holds: Option<Holds> = None;
        let mut last: Option<Vec3> = None;
        let (mut shown, mut way) = (String::new(), String::new());
        let mut ticks = 0;
        let mut done = false;
        let mut bad = Vec::new();
        let (mut least, mut far, mut high, mut jump) = (usize::MAX, 0, 0, 0);
        // The nearest it comes beside a body at the body's height, and over its head, µm.
        let (mut beside, mut over) = (i64::MAX, i64::MAX);
        let mut stood_by: BTreeMap<usize, i64> = BTreeMap::new();
        // Those who hold it as it sets off.
        let mut carry: Vec<Id> = Vec::new();
        let mut tick = |t: &replica::tree::Tree,
                        pose: sim::ground::scene::Xform,
                        feet: &BTreeMap<Id, Vec3>,
                        holds: Option<&Holds>| {
            ticks += 1;
            let mm = |v: Vec3| {
                (
                    v.x / 1000 - testworld::SITE_X,
                    v.y / 1000,
                    v.z / 1000 - testworld::YARD_Z,
                )
            };
            if let Some(was) = last {
                let d = pose.pos.minus(was).unwrap();
                jump = jump.max(d.x.abs().max(d.y.abs()).max(d.z.abs()));
            }
            last = Some(pose.pos);
            let held = holds.map_or(&[][..], |h| &h.holds[..]);
            let said = held
                .iter()
                .map(|h| format!("{} at {}", who(h.body), h.grip))
                .collect::<Vec<_>>()
                .join(", ");
            if said != shown {
                way += &format!("; from {:?} {said}", mm(pose.pos));
                shown = said;
            }
            least = least.min(held.len());
            if carry.is_empty() {
                carry = held.iter().map(|h| h.body).collect();
            }
            if held.is_empty()
                || held.len() < 2 && !bears(t, self.w.ground, &pose, [half(0), half(2)])
            {
                bad.push(format!(
                    "{} hold it in the air at {:?}",
                    held.len(),
                    mm(pose.pos)
                ));
            }
            for h in held {
                let at = pose.point(h.middle()).unwrap();
                let f = feet[&h.body];
                let off = ((at.x - f.x).pow(2) + (at.z - f.z).pow(2)).isqrt();
                far = far.max(off - self.more.get(&h.body).unwrap_or(&0));
                high = high.max(at.y - f.y);
            }
            for (b, f) in feet {
                let Some(k) = self.bodies.iter().position(|x| x == b) else {
                    continue;
                };
                let q = pose.back(*f).unwrap();
                let out = |v: i64, h: i64| (v.abs() - h).max(0);
                let gap = (out(q.x, half(0)).pow(2) + out(q.z, half(2)).pow(2)).isqrt();
                let head = pose.pos.y - (f.y + BODY.1);
                // One who carries it stands no farther under it than as it set off, a walk's end more at most, until it
                // is over its head.
                let edge = (q.x.abs() - half(0)).max(q.z.abs() - half(2));
                let first = *stood_by.entry(k).or_insert(edge);
                if carry.contains(b) && head < 0 && gap < BODY.0 && edge + 60_000 < first {
                    bad.push(format!(
                        "Soul {k}, who carries it, is under it at {:?}",
                        mm(pose.pos)
                    ));
                }
                if gap < BODY.0 && head >= 0 {
                    over = over.min(head);
                } else if pose.pos.y < f.y + BODY.1
                    && pose.pos.y + bounds[1] > f.y
                    && !carry.contains(b)
                {
                    beside = beside.min(gap - BODY.0);
                    if gap < BODY.0 {
                        bad.push(format!("Soul {k} stands in it at {:?}", mm(pose.pos)));
                    }
                }
            }
        };
        let mut n = 0;
        let (copy, _) = served_copy_by(&self.w, &mut |copy, p| {
            let t = copy.tree();
            let Some(ground) = t.handle(self.w.ground) else {
                n += 1;
                return;
            };
            // The world as the parts before this one left it, then what this one says of the bodies and the holds.
            if n > start && !done {
                done = t.node(t.handle(part).unwrap()).unwrap().parent() == Some(self.row);
                if !done {
                    match carried_pose(t, part, self.w.ground) {
                        Ok(pose) => tick(t, pose, &feet, holds.as_ref()),
                        Err(why) => panic!("{name}: part {n} of the log: carried by nobody: {why}"),
                    }
                }
            }
            n += 1;
            if let Some(Value::Array(rows)) = p.rest.get(&answers::BODIES) {
                for (b, pose, _) in rows.iter().filter_map(worldd::bodies::read_row) {
                    if let Some(h) = t.handle(pose.frame.node)
                        && let Ok(x) = xform_to(t, h, ground)
                    {
                        feet.insert(b, x.point(pose.position).unwrap());
                    }
                }
            }
            for ev in p.effects.iter().flat_map(|e| e.events.iter().flatten()) {
                if ev.name.as_str() == GRIPS && ev.fields.get(&1) == Some(&crew.to_value()) {
                    holds = Holds::read(&Value::Map(ev.fields.clone()));
                }
            }
        });
        let t = copy.tree();
        done = done || t.node(t.handle(part).unwrap()).unwrap().parent() == Some(self.row);
        let stood: Vec<_> = self
            .bodies
            .iter()
            .filter_map(|b| feet.get(b))
            .map(|f| {
                (
                    f.x / 1000 - testworld::SITE_X,
                    f.y / 1000,
                    f.z / 1000 - testworld::YARD_Z,
                )
            })
            .collect();
        println!(
            "RESULT {name}: {ticks} ticks, at least {least} hold it, farthest hold {} mm on the plan (a wide one's less what it reaches more) and {} mm above the \
             feet, its longest step {} mm, {} mm beside a body, {} mm over a head; feet {stood:?}; bad {}{way}",
            far / 1000,
            high / 1000,
            jump / 1000,
            beside / 1000,
            over / 1000,
            bad.len()
        );
        assert!(
            done == seated && ticks > 20,
            "{name}: {ticks} ticks, seated {done}"
        );
        assert!(
            far <= 700_000 && high <= self.reach,
            "{name}: said to hold it from {far} µm off, {high} µm below it"
        );
        assert!(bad.is_empty(), "{name}: {bad:#?}");
        assert!(jump <= TICK_FAR, "{name}: a step of {jump} µm");
    }

    /// No body of the run went farther in a tick than a walk takes it.
    pub(super) fn nobody_jumped(&self) {
        let mut was: BTreeMap<Id, (u64, Vec3)> = BTreeMap::new();
        let mut most = 0;
        served_copy_by(&self.w, &mut |copy, p| {
            let t = copy.tree();
            let Some(ground) = t.handle(self.w.ground) else {
                return;
            };
            let (Some(Value::Uint(tick)), Some(Value::Array(rows))) =
                (p.rest.get(&answers::TICK), p.rest.get(&answers::BODIES))
            else {
                return;
            };
            for (b, pose, _) in rows.iter().filter_map(worldd::bodies::read_row) {
                let Some(x) = t
                    .handle(pose.frame.node)
                    .and_then(|h| xform_to(t, h, ground).ok())
                else {
                    continue;
                };
                let f = x.point(pose.position).unwrap();
                if let Some((then, g)) = was.insert(b, (*tick, f)) {
                    let ticks = (tick - then).clamp(1, 2) as i64;
                    let d = f.minus(g).unwrap();
                    let step = (d.x.pow(2) + d.y.pow(2) + d.z.pow(2)).isqrt() / ticks;
                    most = most.max(step);
                }
            }
        });
        println!(
            "RESULT bodies: the longest step of a tick {} mm",
            most / 1000
        );
        assert!(most <= TICK_FAR, "a body went {most} µm in a tick");
    }
}

/// The two who lift a part whose middle is at `(x, z)` from beyond its ends, `d` from it: Soul 0 beyond its + end along
/// x, Soul 1 beyond the other.
fn ends(d: i64, (x, z): (i64, i64)) -> [(i64, i64); 2] {
    [(x + d, z), (x - d, z)]
}

/// The two who lift a beam that lies along z with its middle at `(x, z)`.
fn beside((x, z): (i64, i64)) -> [(i64, i64); 2] {
    [(x, z + 760), (x, z - 760)]
}

/// Where those who go up wait, by the end frame's ladder.
const WAIT: [(usize, (i64, i64)); 3] = [(2, (0, -4_400)), (3, (0, -5_400)), (4, (0, -6_400))];

/// How far outside its place a beam's crew puts it in from, mm.
fn beam_out() -> i64 {
    entry_crew("construction/deck_beam.json")
        .put_off_mm
        .unwrap()
}

/// The stands on the deck. One comes there from the ladder, some by a second walk along the deck's edge: a walk ends up
/// to 50 mm short of its spot, so this one ends as near the edge as the first left it. Nobody stands within 0.7 m of a
/// ladder's end. A beam: one takes an end, the other the middle.
type Stands<const N: usize> = [(usize, (i64, i64)); N];
const BEAM_WEST: Stands<2> = [(2, (-572, -1_400)), (3, (-572, -2_280))];
const BEAM_EAST: Stands<2> = [(2, (572, -620)), (3, (572, -1_500))];
/// A 2x4: two at the deck's edge either side of its line, the third where it comes over the middle.
const JOIST_EAST: Stands<3> = [(2, (572, -1_090)), (3, (572, -1_640)), (4, (-300, -1_600))];
/// Between the two at the edge, and slid across to its line: they reach it farther out so.
const JOIST_FROM: (i64, i64) = (2_040, -1_390);
/// A sheet: two at the edge, one before each end of its short side, the third by the far edge: it holds the first end
/// that comes over until it lies.
const SHEET_WEST: Stands<5> = [
    (4, (440, -1_590)),
    (3, (-572, -1_500)),
    (3, (-572, -2_300)),
    (2, (-572, -1_350)),
    (2, (-572, -1_700)),
];
#[test]
fn i9142_a_beam_is_handed_up_to_the_second_storey() {
    let lies = [(-2_600, -1_448), (2_600, -1_448)];
    let loose = lies.map(|(x, z)| ("mars:deck_beam", x, z));
    let mut k = Deck::serve("9142-up-beam", &loose);
    k.walk(&WAIT[..2], "outside the end frame");
    let from = (-572 - beam_out(), -1_448);
    k.hand_up(0, "beam_1_upper_l", beside(lies[0]), from, &BEAM_WEST);
    let from = (572 + beam_out(), -1_448);
    k.hand_up(1, "beam_1_upper_r", beside(lies[1]), from, &BEAM_EAST);
    k.nobody_jumped();
}

/// A beam's crew below at its place to put it up from, west of the row, and Souls 2 and 3 above, not joined yet: the
/// world, the crew, the beam and what the put asks.
fn beam_below(tag: &str) -> (Deck, Id, Id, BTreeMap<u64, Value>) {
    let lies = (-2_600, -1_448);
    let mut k = Deck::serve(tag, &[("mars:deck_beam", lies.0, lies.1)]);
    k.walk(&WAIT[..2], "outside the end frame");
    let by = beside(lies);
    let (crew, beam) = k.lifted(0, UPPER, [(0, by[0]), (1, by[1])], &BEAM_WEST);
    k.carry(crew, (-572 - beam_out(), -1_448));
    let put = BTreeMap::from([(1, k.row.to_value()), (2, Value::Uint(k.number(UPPER)))]);
    (k, crew, beam, put)
}

/// The place of [`beam_below`]'s beam.
const UPPER: &str = "beam_1_upper_l";

impl Deck {
    /// Runs the world a tick at a time until `crew`'s node, on the way it goes from its sample `before` on, is where
    /// `there` says (its last two samples, mm from the row's middle).
    fn until_node(&mut self, crew: Id, before: usize, there: impl Fn([i64; 2], [i64; 2]) -> bool) {
        let mm = |p: Vec3| [p.x / 1000 - testworld::SITE_X, p.y / 1000];
        for _ in 0..1_200 {
            pass(&self.w, Duration::from_micros(TICK_US as u64));
            let way = super::deck::node_samples(&self.w, crew).split_off(before);
            if let [.., was, at] = way[..]
                && there(mm(was), mm(at))
            {
                return;
            }
        }
        let way = super::deck::node_samples(&self.w, crew).split_off(before);
        let got = socket_end(&mut self.hands[0].s);
        panic!(
            "never there in a minute: {} samples to {:?}; the put: {got:?}",
            way.len(),
            way.last()
        );
    }

    /// What `part` is under, and where it is, mm from the row's middle.
    pub(super) fn lies(&self, part: Id) -> (Option<Id>, [i64; 3]) {
        let (parent, _, p) = where_is(&self.w, part);
        let (x, z) = (testworld::SITE_X, testworld::YARD_Z);
        (parent, [p.x / 1000 - x, p.y / 1000, p.z / 1000 - z])
    }

    /// Crew `crew`'s part from its node's sample `from` on: it went at most a walk's step a tick, and hung nowhere for
    /// longer than `most` ticks. The way it went, mm.
    fn came_down(&self, crew: Id, from: usize, most: usize) -> Vec<[i64; 2]> {
        let way = super::deck::node_samples(&self.w, crew).split_off(from);
        let far = |a: &Vec3, b: &Vec3| {
            (a.x - b.x)
                .abs()
                .max((a.y - b.y).abs())
                .max((a.z - b.z).abs())
        };
        let jump = way.windows(2).map(|w| far(&w[0], &w[1])).max().unwrap_or(0);
        assert!(jump <= TICK_FAR, "jumped {jump} µm");
        let hung = way.chunk_by(|a, b| a == b).map(<[Vec3]>::len).max();
        let mm = |p: &Vec3| [p.x / 1000 - testworld::SITE_X, p.y / 1000];
        let mut turns: Vec<[i64; 2]> = way.iter().step_by(20).map(mm).collect();
        turns.extend(way.last().map(mm));
        println!(
            "DOWN over {} samples, still for {hung:?} at most: {turns:?}",
            way.len()
        );
        assert!(hung.unwrap_or(0) <= most, "hung for {hung:?} samples");
        turns
    }
}

/// Where the crew of each of the three parts asks first, on its `n`th try: 3 m and more off, not twice the same.
fn away(side: i64, z: i64, n: i64) -> (i64, i64) {
    (side * (3_000 + 37 * n), z + 45 * (n % 5 - 2))
}

/// The world says where a part is handed up from, and the first try from there goes in, a walk's end off as the crew
/// comes: a beam, a 2x4 and a sheet, one after the other. The 2x4 and the sheet go up in steps: over the heads of the
/// two who carry them, in, up, and in.
fn found_on_the_first_try(tag: &str, n: i64) {
    let mut k = Deck::serve(
        tag,
        &[
            ("mars:deck_beam", -2_600, -1_448),
            ("mars:two_by_four", 4_200, -1_450),
            ("mars:plywood_sheet", -4_500, -2_060),
        ],
    );
    let in_steps = |way: &[[i64; 2]]| {
        let level = |y: std::ops::Range<i64>| {
            let on = way
                .windows(2)
                .filter(|w| y.contains(&w[0][1]) && w[0][1] == w[1][1]);
            on.map(|w| (w[1][0] - w[0][0]).abs()).sum::<i64>()
        };
        println!(
            "STEPS {} mm in under 2.1 m, {} mm above",
            level(1_500..2_100),
            level(2_100..9_000)
        );
        level(1_500..2_100) > 50
    };
    k.walk(&WAIT, "outside the end frame");
    let lies = beside((-2_600, -1_448));
    k.found_up(0, "beam_1_upper_l", lies, away(-1, -1_448, n), &BEAM_WEST);
    k.fill(&["beam_1_upper_r"]);
    k.climb_down();
    let lies = ends(1_082, (4_200, -1_450));
    let way = k.found_up(1, "joist_1_3_upper", lies, away(1, -1_450, n), &JOIST_EAST);
    assert!(in_steps(&way), "the 2x4 goes in steps");
    k.fill(&["joist_1_1_upper", "joist_1_2_upper"]);
    k.climb_down();
    let lies = ends(1_264, (-4_500, -2_060));
    let way = k.found_up(2, "sheet_1_1_upper", lies, away(-1, -2_060, n), &SHEET_WEST);
    assert!(in_steps(&way), "the sheet goes in steps");
    k.nobody_jumped();
}

/// Whether one who stands at `p` reaches a grip over `at`, on the plan, both mm from the row's middle.
fn reaches(p: (i64, i64), at: (i64, i64)) -> bool {
    (p.0 - at.0).pow(2) + (p.1 - at.1).pow(2) <= 700 * 700
}

/// Those above stand by the deck's far edge: from no place do they get the beam. They are told where to stand, not the
/// crew where to go; once they stand there, the crew is told a place.
#[test]
fn i9142_those_above_who_stand_back_are_told_where_to_stand() {
    let lies = (-2_600, -1_448);
    let mut k = Deck::serve("9142-up-back", &[("mars:deck_beam", lies.0, lies.1)]);
    k.walk(&WAIT[..2], "outside the end frame");
    let by = beside(lies);
    let (crew, beam) = k.lifted(0, UPPER, [(0, by[0]), (1, by[1])], &BEAM_EAST);
    k.carry_once(crew, away(-1, -1_448, 0));
    k.join_apart(crew, 2);
    let first = k.told_to_stand(crew, UPPER);
    println!("BACK: told {first:?}");
    assert!(!BEAM_EAST.iter().any(|a| reaches(a.1, first)), "{first:?}");
    assert!(BEAM_WEST.iter().any(|a| reaches(a.1, first)), "{first:?}");
    for (n, to) in BEAM_WEST {
        let got = k.hands[n].act("activity:leave", crew, BTreeMap::new());
        assert_eq!(got.kind, 1, "Soul {n} leaves: {got:?}");
        k.deck_walk(n, to);
    }
    k.join_apart(crew, 2);
    let place = k.told_place(crew, UPPER);
    k.carry_once(crew, place);
    k.goes_up(crew, beam, UPPER, &BEAM_WEST);
    k.nobody_jumped();
}

#[test]
fn i9142_the_place_to_hand_it_up_from_is_found_on_the_first_try() {
    found_on_the_first_try("9142-up-found", 0);
}

/// The same nine times more, each from another place.
#[test]
#[ignore = "nine worlds one after the other: run when the way up or the kinds change"]
fn i9142_the_place_is_found_on_the_first_try_ten_of_ten() {
    for n in 1..10 {
        found_on_the_first_try(&format!("9142-up-found-{n}"), n);
    }
}

/// Those above leave in each step of the way: as the 2x4 rises over its carriers' heads, as it goes in, as it rises
/// from there and as it slides over its place. It is held at every tick, and the two below have it again each time.
#[test]
fn i9142_a_joist_is_held_whichever_step_those_above_leave_in() {
    let mut k = Deck::serve("9142-up-steps", &[("mars:two_by_four", 4_200, -1_450)]);
    k.fill(&["beam_1_upper_l", "beam_1_upper_r"]);
    k.walk(&WAIT, "outside the end frame");
    let (name, by) = ("joist_1_3_upper", ends(1_082, (4_200, -1_450)));
    let (crew, joist) = k.lifted(0, name, [(0, by[0]), (1, by[1])], &JOIST_EAST);
    k.carry_once(crew, (3_000, -1_450));
    k.join_apart(crew, 3);
    let place = k.told_place(crew, name);
    k.carry_once(crew, place);
    let put = BTreeMap::from([(1, k.row.to_value()), (2, Value::Uint(k.number(name)))]);
    type There = fn([i64; 2], [i64; 2]) -> bool;
    let steps: [(&str, There); 4] = [
        ("rises", |was, at| at[1] > was[1] && at[1] > 1_300),
        ("goes in", |was, at| at[0] < was[0] && at[1] < 2_200),
        ("rises again", |was, at| at[1] > was[1] && at[1] > 3_000),
        ("slides", |was, at| at[0] < was[0] && at[1] > 3_000),
    ];
    for (n, (step, there)) in steps.into_iter().enumerate() {
        if n > 0 {
            k.join_apart(crew, 3);
        }
        let before = super::deck::node_samples(&k.w, crew).len();
        let start = logged_all(&k.w).len();
        k.hands[0].send("part:put", crew, put.clone());
        k.until_node(crew, before, there);
        for soul in [2, 3, 4] {
            k.hands[soul].send("activity:leave", crew, BTreeMap::new());
        }
        let got = socket_end(&mut k.hands[0].s);
        println!(
            "LEFT as it {step}: {} {} {}",
            got.kind, got.reason, got.detail
        );
        assert_eq!(got.kind, 2, "as it {step}: {got:?}");
        for soul in [2, 3, 4] {
            let gone = socket_end(&mut k.hands[soul].s);
            assert_eq!(gone.kind, 1, "Soul {soul} is out of the crew: {gone:?}");
        }
        pass(&k.w, Duration::from_secs(20));
        assert_eq!(k.lies(joist).0, Some(crew), "as it {step}: its crew has it");
        k.judge(start, crew, joist, name, false);
        k.came_down(crew, before, 500);
    }
    k.nobody_jumped();
}

/// Those above are gone from the world as the sheet rises from where it was stepped in, over the head of the one who
/// carries its inner end: it comes down from there, on nobody.
#[test]
fn i9142_a_sheet_stepped_in_over_a_head_comes_down_on_nobody() {
    let mut k = Deck::serve(
        "9142-up-over-gone",
        &[("mars:plywood_sheet", -4_500, -2_060)],
    );
    k.fill(&[
        "beam_1_upper_l",
        "beam_1_upper_r",
        "joist_1_1_upper",
        "joist_1_2_upper",
        "joist_1_3_upper",
    ]);
    k.walk(&WAIT, "outside the end frame");
    let (name, by) = ("sheet_1_1_upper", ends(1_264, (-4_500, -2_060)));
    let (crew, sheet) = k.lifted(0, name, [(0, by[0]), (1, by[1])], &SHEET_WEST);
    k.carry_once(crew, (-3_000, -2_060));
    k.join_apart(crew, 3);
    let place = k.told_place(crew, name);
    k.carry_once(crew, place);
    let before = super::deck::node_samples(&k.w, crew).len();
    let put = BTreeMap::from([(1, k.row.to_value()), (2, Value::Uint(k.number(name)))]);
    k.hands[0].send("part:put", crew, put);
    k.until_node(crew, before, |was, at| at[1] > was[1] && at[1] > 3_000);
    for soul in [2, 3, 4] {
        k.hands[soul].send_to(answers::LEAVE, None, BTreeMap::new());
    }
    let from = super::deck::node_samples(&k.w, crew).len();
    for soul in [2, 3, 4] {
        let got = socket_end(&mut k.hands[soul].s);
        assert_eq!(got.kind, 1, "Soul {soul} is out of the world: {got:?}");
    }
    assert_eq!(socket_end(&mut k.hands[0].s).kind, 2);
    pass(&k.w, Duration::from_secs(30));
    k.came_down(crew, from, 40);
    let (parent, at) = k.lies(sheet);
    let stand = [0, 1].map(|n| k.mm(k.bodies[n]));
    println!("GONE: the sheet lies at {at:?} under {parent:?}, its carriers at {stand:?}");
    assert_ne!(parent, Some(crew), "it lies");
}

/// Nobody lets a part go in the air. Both above leave late, three, two and one step of the beam's slide before its place,
/// 1.8 m over the reach of the two below: their leaves are kept and say why, the put is refused by name, the beam comes
/// back with both still holding it until the two below have it, and then they are out of the crew. The same two join
/// again and it goes in.
#[test]
fn i9142_those_above_hold_a_beam_until_those_below_have_it_again() {
    let (mut k, crew, beam, put) = beam_below("9142-up-left");
    let mut refused = 0;
    for steps in [3, 2, 1] {
        k.join_apart(crew, 2);
        let before = super::deck::node_samples(&k.w, crew).len();
        let start = logged_all(&k.w).len();
        k.hands[0].send("part:put", crew, put.clone());
        k.until_node(crew, before, |was, at| {
            let step = (was[0] - at[0]).abs();
            step > 0 && (at[0] + 572).abs() <= steps * step + step / 2
        });
        for soul in [2, 3] {
            k.hands[soul].send("activity:leave", crew, BTreeMap::new());
        }
        let got = socket_end(&mut k.hands[0].s);
        println!(
            "LEFT {steps} steps before: {} {} {}",
            got.kind, got.reason, got.detail
        );
        let left = [2, 3].map(|soul| socket_end(&mut k.hands[soul].s));
        for gone in &left {
            assert_eq!(gone.kind, 1, "each is out of the crew in the end: {gone:?}");
        }
        let (copy, _) = served_copy(&k.w);
        let seated = in_slot(copy.tree(), k.row, k.number(UPPER));
        if got.kind == 1 {
            // Heard once it was in its place, waiting for its commit alone.
            assert_eq!(seated, Some(beam));
            break;
        }
        refused += 1;
        assert_eq!((got.kind, got.reason.as_str()), (2, "part.unheld"));
        assert_eq!(
            (seated, k.lies(beam).0),
            (None, Some(crew)),
            "its crew has it"
        );
        k.judge(start, crew, beam, UPPER, false);
        let down = super::deck::node_samples(&k.w, crew).last().unwrap().y;
        assert!(down < 2_060_000, "within reach of the two below: {down}");
        pass(&k.w, Duration::from_secs(5));
        let still = super::deck::node_samples(&k.w, crew).last().unwrap().y;
        assert_eq!(still, down, "the two below carry it on");
        let why = super::deck_kinds::member_part::reason(&k.w, "member.leave-holding");
        assert_eq!(why.expect("they are told why").0, crew);
    }
    assert!(refused >= 2, "refused {refused} times");
    let (copy, _) = served_copy(&k.w);
    if in_slot(copy.tree(), k.row, k.number(UPPER)).is_none() {
        k.join_apart(crew, 2);
        let got = k.hands[0].act("part:put", crew, put);
        assert_eq!(got.kind, 1, "held by those above it goes in: {got:?}");
    }
    let (copy, _) = served_copy(&k.w);
    assert_eq!(in_slot(copy.tree(), k.row, k.number(UPPER)), Some(beam));
    k.nobody_jumped();
}

/// Those above are gone from the world while they alone hold the beam: it goes back nowhere with nobody at it, but comes
/// down from where it is and lies. The two below are free to leave.
#[test]
fn i9142_a_beam_whose_holders_above_are_gone_comes_down_at_once() {
    let (mut k, crew, beam, put) = beam_below("9142-up-gone");
    k.join_apart(crew, 2);
    let before = super::deck::node_samples(&k.w, crew).len();
    k.hands[0].send("part:put", crew, put);
    k.until_node(crew, before, |_, at| at[1] >= 3_000);
    for soul in [2, 3] {
        k.hands[soul].send_to(answers::LEAVE, None, BTreeMap::new());
    }
    let from = super::deck::node_samples(&k.w, crew).len();
    for soul in [2, 3] {
        let got = socket_end(&mut k.hands[soul].s);
        assert_eq!(got.kind, 1, "Soul {soul} is out of the world: {got:?}");
    }
    let got = socket_end(&mut k.hands[0].s);
    println!("GONE: the put: {} {} {}", got.kind, got.reason, got.detail);
    assert_eq!(got.kind, 2);
    pass(&k.w, Duration::from_secs(30));
    k.came_down(crew, from, 40);
    let (parent, at) = k.lies(beam);
    println!("GONE: the beam lies at {at:?} under {parent:?}, crew {crew:?}");
    assert_ne!(parent, Some(crew), "it lies");
    for soul in [1, 0] {
        let got = k.hands[soul].act("activity:leave", crew, BTreeMap::new());
        println!("GONE: Soul {soul} leaves: {} {}", got.kind, got.reason);
    }
}

/// The world is started again with the beam above 3 m, on its way up outside the deck and half over its edge: it comes down
/// from there and lies, as any part does that a restart finds on its way.
fn restarted_up_there(tag: &str, there: impl Fn([i64; 2], [i64; 2]) -> bool) {
    let (mut k, crew, beam, put) = beam_below(tag);
    k.join_apart(crew, 2);
    let before = super::deck::node_samples(&k.w, crew).len();
    k.hands[0].send("part:put", crew, put);
    k.until_node(crew, before, there);
    let tick = world_tick(&k.w);
    k.hands.clear();
    let _ = k.server.child.kill();
    let _ = k.server.child.wait();
    let old = super::deck::node_samples(&k.w, crew);
    println!("RESTARTED with the node at {:?}", old.last());
    CLOCKS.lock().unwrap().remove(&k.w.dir);
    k.server = super::deck_kinds::member_part::restart_on_time(&k.w, tick);
    k.server.line("listening ", 120);
    let served = std::time::Instant::now();
    while k.lies(beam).0 == Some(crew) {
        if served.elapsed() >= Duration::from_secs(120) {
            let said: Vec<String> = k.server.lines.try_iter().collect();
            panic!("still in the air 120 s after the restart; the world said {said:?}");
        }
        std::thread::sleep(Duration::from_millis(100));
    }
    let (parent, at) = k.lies(beam);
    println!(
        "RESTARTED: down {} ms after, at {at:?} under {parent:?}",
        served.elapsed().as_millis()
    );
    k.came_down(crew, old.len() - 1, 2_400);
}

#[test]
fn i9142_a_restart_with_a_beam_going_up_above_three_metres() {
    restarted_up_there("9142-up-restart-rise", |_, at| at[1] >= 3_100);
}

#[test]
fn i9142_a_restart_with_a_beam_going_in_above_three_metres() {
    restarted_up_there("9142-up-restart-slide", |_, at| {
        at[1] >= 3_800 && at[0] >= -900
    });
}

/// The bay's 2x4s beside its frames lie where nobody stands on either side of their line: each is raised in the middle
/// of the bay and slid across to its place, before the others lie in its way, the third at the far edge beside it.
#[test]
fn i9142_a_joist_beside_a_frame_is_handed_up() {
    let lies = [(-4_200, -1_450), (4_200, -1_450)];
    let loose = lies.map(|(x, z)| ("mars:two_by_four", x, z));
    let mut k = Deck::serve("9142-up-beside", &loose);
    k.fill(&["beam_1_upper_l", "beam_1_upper_r"]);
    k.walk(&WAIT, "outside the end frame");
    k.hand_up(
        0,
        "joist_1_5_upper",
        ends(1_082, lies[0]),
        (-2_040, -1_460),
        &[(4, (440, -790)), (2, (-572, -1_300)), (3, (-572, -1_840))],
    );
    k.climb_down();
    k.hand_up(
        1,
        "joist_1_1_upper",
        ends(1_082, lies[1]),
        (2_040, -1_400),
        &[(2, (572, -1_090)), (3, (572, -1_640)), (4, (-572, -2_290))],
    );
    k.nobody_jumped();
}

/// One after the other in one world, the 2x4 on what the beam made.
#[test]
fn i9142_a_beam_and_then_a_joist_go_up() {
    let mut k = Deck::serve(
        "9142-up-all",
        &[
            ("mars:deck_beam", -2_600, -1_448),
            ("mars:two_by_four", 4_200, -1_450),
        ],
    );
    k.walk(&WAIT, "outside the end frame");
    let lies = beside((-2_600, -1_448));
    let from = (-572 - beam_out(), -1_448);
    k.hand_up(0, "beam_1_upper_l", lies, from, &BEAM_WEST);
    k.fill(&["beam_1_upper_r"]);
    k.climb_down();
    let lies = ends(1_082, (4_200, -1_450));
    k.hand_up(1, "joist_1_3_upper", lies, JOIST_FROM, &JOIST_EAST);
    k.nobody_jumped();
}
