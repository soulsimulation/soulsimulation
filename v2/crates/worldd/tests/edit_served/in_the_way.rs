//! #9142: the way down from two floors past somebody who stands in it. The same row is taken down twice. The first time
//! nobody interferes, and the log says where each part came down from its height. The second time, before each part
//! comes down, one member of the take-apart with nothing to do walks there by itself: beside the part, a shoulder
//! under its edge, for each part in turn. Nobody is moved by the test, and nobody asks anybody to leave. Everything
//! still has to come down: whoever stands there is sent aside, or is waited for and goes.
use super::*;
use replica::activity::Node;
use sim::activity::carry::grips::HELD;
use sim::activity::carry::{F_GOAL, F_LOAD};
use sim::ground::scene::Xform;

/// A standing body's height, µm: a part that comes lower comes down on whoever stands under it.
const HEAD: i64 = 1_800_000;
/// A part that is this much lower than it was, µm, is on its way down and not only sliding out.
const DROPS: i64 = 100_000;
/// Where one stands in the way, µm: this far out from the part's edge, and this far along it from its middle.
const SHOULDER: i64 = 170_000;
const ALONG: i64 = 380_000;
/// One this near to that place, µm, stands in the way.
const THERE: i64 = 300_000;
/// How often somebody is sent for one part, at most: a walk may be refused, or its walker be given work on the way.
const TRIES: usize = 6;
/// Nobody is sent any more once the part is out of its place for this long.
const OUT_FOR: Duration = Duration::from_secs(5);

/// Of the 43 parts, how many had somebody in their way at the least.
const LEAST: usize = 30;

/// By a part's place: the four places beside it where it comes down.
type Ways = BTreeMap<u64, [Vec3; 4]>;

/// One the test sent: for which part, and its walk's number.
type Sent = (u64, u64);

/// A crew of the take-apart: the place of the part it is there for, its members, and whether it only holds that part
/// up.
struct Crew {
    part: Option<u64>,
    members: Vec<Id>,
    holds_up: bool,
}

fn apart(a: Vec3, b: Vec3) -> i64 {
    ((a.x - b.x).pow(2) + (a.z - b.z).pow(2)).isqrt()
}

/// A box of `size` standing on `at`: its lowest height, and the four places beside it.
fn beside(at: &Xform, [x, y, z]: [i64; 3]) -> Option<(i64, [Vec3; 4])> {
    let half = [v3(x / 2, 0, 0), v3(0, y / 2, 0), v3(0, 0, z / 2)];
    let half: Vec<Vec3> = half.iter().filter_map(|e| at.rot.rotate(*e).ok()).collect();
    let middle = at.point(v3(0, y / 2, 0)).ok()?;
    let low = middle.y - half.iter().map(|e| e.y.abs()).sum::<i64>();
    let flat = |e: &Vec3| (e.x.pow(2) + e.z.pow(2)).isqrt();
    let long = half.iter().max_by_key(|e| flat(e))?;
    let len = flat(long).max(1);
    // How far it reaches to the side of its length.
    let wide: i64 = (half.iter())
        .map(|e| ((e.z * long.x - e.x * long.z) / len).abs())
        .sum();
    let to = |along: i64, side: i64| {
        v3(
            middle.x + (long.x * along - long.z * side) / len,
            0,
            middle.z + (long.z * along + long.x * side) / len,
        )
    };
    let (a, s) = (ALONG.min(len / 2), wide + SHOULDER);
    Some((low, [to(a, -s), to(a, s), to(-a, -s), to(-a, s)]))
}

impl Down {
    /// Read from the log: beside where each part came down from its height, or, for one that never came lower, beside
    /// where it was once it was out of its place.
    fn ways(&self) -> Ways {
        let entries = J::Obj(seeded_entries(&self.w));
        let t = self.read.copy.tree();
        let sizes: BTreeMap<u64, [i64; 3]> = (self.parts.iter())
            .map(|(k, (id, label))| {
                let n = t.handle(*id).and_then(|h| t.node(h)).expect(label);
                let bounds = entries
                    .get(plain(n.kind().as_str()))
                    .and_then(|e| e.get("geometry")?.get("bounds_mm")?.arr())
                    .expect("its bounds");
                let um = |i: usize| bounds[i].to_json().parse::<i64>().unwrap() * 1000;
                (*k, [um(0), um(1), um(2)])
            })
            .collect();
        let (mut ways, mut out) = (Ways::new(), BTreeMap::<u64, (i64, [Vec3; 4])>::new());
        served_copy_by(&self.w, &mut |copy, _| {
            let t = copy.tree();
            for (k, (id, _)) in &self.parts {
                let on = (t.handle(*id).and_then(|h| t.node(h))).and_then(|n| n.parent());
                if ways.contains_key(k)
                    || on.is_none_or(|on| on == self.site || on == self.w.ground)
                {
                    continue;
                }
                let at = carried_pose(t, *id, self.w.ground).ok();
                let Some((low, by)) = at.and_then(|at| beside(&at, sizes[k])) else {
                    continue;
                };
                let high = &mut out.entry(*k).or_insert((low, by)).0;
                *high = low.max(*high);
                if low <= HEAD && low + DROPS <= *high {
                    ways.insert(*k, by);
                }
            }
        });
        for (k, (_, by)) in out {
            ways.entry(k).or_insert(by);
        }
        ways
    }

    /// The crews that take parts down now.
    fn crews(&self, t: &replica::tree::Tree) -> Vec<Crew> {
        let (mut stack, mut crews) = (vec![t.root()], Vec::new());
        while let Some(h) = stack.pop() {
            stack.extend(t.children(h).unwrap_or(&[]).iter().copied());
            let Some(n) = t.node(h).filter(|n| n.id() != self.apart) else {
                continue;
            };
            let Ok(node) = Node::from_fields(n.fields()) else {
                continue;
            };
            let on = holds_on(t, n.id());
            let list = |f: u64| match n.fields().get(&f) {
                Some(Value::Array(v)) => v.clone(),
                _ => Vec::new(),
            };
            let place = |id: Id| self.parts.iter().find(|(_, p)| p.0 == id).map(|p| *p.0);
            let named = || list(F_LOAD).first().and_then(|v| place(read_id(v).ok()?));
            let goal = || match list(F_GOAL).as_slice() {
                [site, Value::Uint(k)] if read_id(site).ok() == Some(self.site) => Some(*k),
                _ => None,
            };
            crews.push(Crew {
                part: (on.as_ref().and_then(|on| place(on.load)))
                    .or_else(named)
                    .or_else(goal),
                holds_up: on.is_some_and(|on| on.phase == HELD) && node.members.len() < 3,
                members: node.members.iter().map(|m| m.body).collect(),
            });
        }
        crews
    }

    /// The answer to Soul `h`'s walk, once the world has given it.
    fn walked(&mut self, h: usize, seq: u64) -> Option<Got> {
        let hand = &mut self.hands[h];
        let key = (encode(&hand.soul.to_value()).unwrap(), seq);
        let clock = clock_of(&self.w.dir).expect("a world on the test clock");
        let done = clock.lock().unwrap().answered.contains(&key);
        done.then(|| socket_end(&mut hand.s))
    }

    /// Everything comes out and lies on the ground, with nobody left on a floor. With the ways the parts come down and
    /// the order in which they came out before, one with nothing to do walks into the way of each part before it comes
    /// down: of the next one while its crew is on its way to it, or of the one a crew has its hands on. Returns how near
    /// somebody idle stood to such a place, µm, while each part was out of its place and did not lie yet; and the order.
    fn all_down_past(&mut self, ways: Option<(&Ways, &[u64])>) -> (BTreeMap<u64, i64>, Vec<u64>) {
        let told = |v: &Value| match v {
            Value::Bytes(b) => String::from_utf8_lossy(b).into_owned(),
            Value::Text(t) => t.as_str().to_owned(),
            v => format!("{v:?}"),
        };
        let n = self.parts.len();
        let (from, began) = (world_tick(&self.w), Instant::now());
        let (mut progress, mut why) = (from, String::new());
        let mut feet: BTreeMap<Id, (Id, Vec3)> = BTreeMap::new();
        let (mut out, mut lain) = (BTreeMap::<u64, i64>::new(), BTreeMap::<u64, i64>::new());
        let mut stood: BTreeMap<u64, i64> = BTreeMap::new();
        let mut tries: BTreeMap<u64, usize> = BTreeMap::new();
        let mut sent: BTreeMap<usize, Sent> = BTreeMap::new();
        let mut order: Vec<u64> = Vec::new();
        println!("START {n} to come out, in the way: {}", ways.is_some());
        let stopped = loop {
            let now = world_tick(&self.w);
            let at = now - from;
            let was = why.clone();
            for part in self.read.read_on() {
                self.says(&part, at, &told, &mut feet, &mut why);
            }
            if why != was {
                println!(
                    "tick {at} STANDS {:?}",
                    self.stand(self.read.copy.tree(), &feet)
                );
            }
            for (h, (k, seq)) in sent.clone() {
                if let Some(got) = self.walked(h, seq) {
                    let label = &self.parts[&k].1;
                    let on = feet.get(&self.bodies[h]).map(|f| f.1);
                    let said = (got.kind, got.reason, got.detail);
                    println!("tick {at} WALKED Soul {h} for {label}: {said:?}, at {on:?}");
                    sent.remove(&h);
                }
            }
            let t = self.read.copy.tree();
            for (k, (id, label)) in &self.parts {
                let on = (t.handle(*id).and_then(|h| t.node(h))).and_then(|n| n.parent());
                if on == Some(self.site) {
                    out.remove(k);
                } else if !out.contains_key(k) {
                    progress = now;
                    out.insert(*k, now);
                    order.push(*k);
                    println!(
                        "tick {at} OUT {} of {n}: {label}; {:?}",
                        out.len(),
                        self.holds(t)
                    );
                }
                if on != Some(self.w.ground) {
                    lain.remove(k);
                } else if lain.insert(*k, now).is_none() {
                    progress = now;
                    println!("tick {at} LIES {} of {n}: {label}", lain.len());
                }
            }
            let up = |b: &Id| {
                (feet.get(b)).is_some_and(|(on, p)| *on != self.w.ground || p.y >= 100_000)
            };
            if lain.len() == n && !self.bodies.iter().any(up) {
                break None;
            }
            if world_since(&self.w, progress) > STOPPED {
                break Some("stopped");
            }
            if began.elapsed() > REAL_MOST {
                break Some("out of real time");
            }
            let crews = self.crews(t);
            let idle: Vec<(usize, Vec3)> = (self.bodies.iter().enumerate())
                .filter(|(_, b)| !crews.iter().any(|c| c.members.contains(b)))
                .filter_map(|(h, b)| Some((h, feet.get(b).filter(|_| !up(b))?.1)))
                .collect();
            let mut go: Option<(usize, u64, Vec3)> = None;
            for c in crews.iter().filter(|c| !c.holds_up) {
                let Some((ways, before)) = ways else {
                    continue;
                };
                let next = || before.iter().copied().find(|k| !out.contains_key(k));
                let Some(k) = c.part.or_else(next) else {
                    continue;
                };
                let since = out.get(&k).map(|out| world_since(&self.w, *out));
                if lain.contains_key(&k) {
                    continue;
                }
                let places = &ways[&k];
                let off = |p: &Vec3| places.iter().map(|to| apart(*to, *p)).min();
                let now_off = idle.iter().filter_map(|(_, p)| off(p)).min();
                if let Some(d) = now_off.filter(|_| since.is_some()) {
                    let nearest = stood.entry(k).or_insert(i64::MAX);
                    *nearest = d.min(*nearest);
                }
                // Once somebody stood there as the part was out nobody comes back: whoever is sent aside stays aside.
                let met = stood.get(&k).copied();
                let there = now_off.into_iter().chain(met).any(|d| d <= THERE);
                let tried = tries.entry(k).or_default();
                if there
                    || since.is_some_and(|d| d > OUT_FOR)
                    || *tried >= TRIES
                    || go.is_some()
                    || sent.values().any(|s| s.0 == k)
                {
                    continue;
                }
                let who = (idle.iter())
                    .filter(|(h, _)| !sent.contains_key(h))
                    .min_by_key(|(_, p)| off(p));
                if let Some((h, p)) = who {
                    let mut by = *places;
                    by.sort_by_key(|to| apart(*to, *p));
                    go = Some((*h, k, by[*tried % 4]));
                    *tried += 1;
                }
            }
            if let Some((h, k, to)) = go {
                println!(
                    "tick {at} GOES Soul {h} into the way of {}, to {to:?}",
                    self.parts[&k].1
                );
                self.hands[h].walk_to(self.w.ground, to);
                sent.insert(h, (k, self.hands[h].sequence));
            }
            pass(&self.w, Duration::from_millis(100));
        };
        let t = self.read.copy.tree();
        let left: Vec<&str> = (self.parts.iter())
            .filter(|(k, _)| !out.contains_key(k))
            .map(|(_, p)| p.1.as_str())
            .collect();
        println!("HOLDS {:?}", self.holds(t));
        println!("STANDS {:?}", self.stand(t, &feet));
        for (k, d) in &stood {
            println!("STOOD {}: {} mm from its way", self.parts[k].1, d / 1000);
        }
        println!(
            "RESULT {} of {n} out, {} lie, last at tick {}, {stopped:?} in {:?}; it says {:?}; last told {why:?}; \
             left {left:?}",
            out.len(),
            lain.len(),
            progress - from,
            began.elapsed(),
            crate::teardown::says_in(t, self.apart),
        );
        assert!(stopped.is_none(), "{} of {n} lie: {why}", lain.len());
        (stood, order)
    }
}

/// The whole row of two bays and two storeys, 43 parts, one of the six in the way of each part in turn.
#[test]
#[ignore = "nightly: a whole row of two bays and two storeys taken down twice, 43 parts one after another"]
fn i9142_a_row_comes_down_past_one_who_stands_in_the_way_of_each_part() {
    let plan = ("deck_row_2_storey_2", &[][..]);
    let row = |tag: &str| set_up(tag, plan, (43, 6, None), &|label| Some(lies(label)), false);
    let mut free = row("9142-way-free");
    let (_, order) = free.all_down_past(None);
    let ways = free.ways();
    for (k, by) in &ways {
        println!("WAY {}: {by:?}", free.parts[k].1);
    }
    assert_eq!(ways.len(), 43, "where each part came down");
    drop(free);
    let (stood, _) = row("9142-in-the-way").all_down_past(Some((&ways, &order)));
    let met = stood.values().filter(|d| **d <= THERE).count();
    println!("IN THE WAY of {met} of 43");
    assert!(met >= LEAST, "somebody stood in the way of {met} parts only");
}
