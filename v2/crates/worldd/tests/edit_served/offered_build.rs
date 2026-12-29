//! #11433: a build opened by an offer is a build as a proposed one is: its members get their work once the roles it
//! needs are filled. The offer's lapse ends the invitation only: a build somebody joined goes on.
use super::member_join::staged;
use super::*;
use replica::activity::{F_STATE, OFFER_LAPSED};

/// The plans, one of racks and one of timber: file and pin, as [`super::member_join`] has them.
const PLANS: [(&str, &str); 2] = [
    (
        "construction/deck_single",
        "596e1bda4d284630bdd601c8316e34f8e07d9bcae03a4181c71802b742229887",
    ),
    (
        "carpentry/shade_site",
        "0ce3c7fc5d626e057225dfc611ae974be32f98092a1d3c855c226ca6ea032444",
    ),
];

struct Offered {
    w: Seeded,
    _server: Served,
    hands: Vec<Hand>,
    site: Id,
    build: Id,
}

/// A yard with `plan`'s site and its loose parts, where Soul 0 has offered the build to the Souls `asked`.
fn offered(tag: &str, plan: usize, souls: u64, asked: &[usize]) -> Offered {
    let (file, hash) = PLANS[plan];
    let (w, _server, site, socket) = staged(tag, file, hash, souls);
    let mut hands: Vec<Hand> = w.souls.iter().map(|s| Hand::new(&socket, &w, *s)).collect();
    // A Soul has its body with its first act: each steps to a place of its own, beside the site.
    let (x, z) = (testworld::SITE_X, testworld::YARD_Z);
    for (k, h) in hands.iter_mut().enumerate() {
        let (dx, dz) = (
            4_000 + 1_000 * (k as i64 % 4),
            5_000 + 1_000 * (k as i64 / 4),
        );
        h.walk_to(w.ground, v3((x - dx) * 1000, 0, (z - dz) * 1000));
        let got = socket_end(&mut h.s);
        assert_eq!(got.kind, 1, "a step beside the site: {got:?}");
    }
    let build = offer(&w, &mut hands[0], site, asked);
    Offered {
        w,
        _server,
        hands,
        site,
        build,
    }
}

/// `hand` offers a build at `site` to the Souls `asked`. → the build
fn offer(w: &Seeded, hand: &mut Hand, site: Id, asked: &[usize]) -> Id {
    let asked = asked.iter().map(|k| body_of(w, w.souls[*k]).to_value());
    let got = hand.act(
        "activity:offer",
        site,
        BTreeMap::from([
            (1, pinned_activity(w, "mars:carry_activity")),
            (2, Value::Text(Name::new("mars:front").unwrap())),
            (3, Value::Array(asked.collect())),
        ]),
    );
    assert_eq!(got.kind, 1, "offered: {got:?}");
    created_by(w, &got.entries, "mars:carry_activity@")
}

impl Offered {
    fn ok(&mut self, k: usize, verb: &str) {
        let got = self.hands[k].act(verb, self.build, BTreeMap::new());
        assert_eq!(got.kind, 1, "Soul {k}, {verb}: {got:?}");
    }

    /// Whether the build has begun, with how many in it; None when it is gone.
    fn state(&self) -> Option<(bool, usize)> {
        let (copy, _) = served_copy(&self.w);
        let t = copy.tree();
        let node = t.node(t.handle(self.build)?)?;
        let begun = node.fields().get(&F_STATE) == Some(&Value::Uint(2));
        let members = replica::activity::Node::from_fields(node.fields()).unwrap();
        Some((begun, members.members.len()))
    }

    /// Whether the build says that it waits.
    fn waits(&self) -> bool {
        let (copy, _) = served_copy(&self.w);
        let t = copy.tree();
        let node = t.node(t.handle(self.build).unwrap()).unwrap();
        let said = node.fields().get(&sim::activity::F_MEMBER_WAIT);
        said.is_some_and(|v| !matches!(v, Value::Map(m) if m.is_empty()))
    }

    /// How many parts stand in the site's places.
    fn placed(&self) -> usize {
        let (copy, _) = served_copy(&self.w);
        let t = copy.tree();
        let parts = t.children(t.handle(self.site).unwrap()).unwrap();
        let seated = |h: &&replica::tree::Handle| t.node(**h).is_some_and(|n| n.slot().is_some());
        parts.iter().filter(seated).count()
    }

    fn lapsed(&self) -> bool {
        let log = logged(&self.w);
        let mut events =
            (log.iter().flat_map(|p| &p.effects)).flat_map(|e| e.events.iter().flatten());
        events.any(|v| {
            v.name.as_str() == OFFER_LAPSED && v.fields.get(&1) == Some(&self.build.to_value())
        })
    }

    /// Lets the world go on until `done`, `most` seconds of its time at the longest.
    fn until(&self, most: u64, what: &str, done: impl Fn(&Self) -> bool) {
        let from = world_tick(&self.w);
        while !done(self) {
            let over = world_since(&self.w, from) >= Duration::from_secs(most);
            assert!(
                !over,
                "{what}: {:?}, {} placed",
                self.state(),
                self.placed()
            );
            pass(&self.w, Duration::from_secs(1));
        }
    }
}

/// The first accept begins it: from then it is a build that waits for the hands its parts take, and says so. With two
/// more it goes up.
#[test]
fn i11433_an_offered_build_begins_when_one_accepts() {
    let mut o = offered("11433-accepted", 1, 4, &[1, 2, 3]);
    assert_eq!(o.state(), Some((false, 1)));
    o.ok(1, "activity:accept");
    o.until(10, "the world begins it", |o| o.state() == Some((true, 2)));
    o.until(10, "it says what it waits for", |o| o.waits());
    for k in [2, 3] {
        o.ok(k, "activity:accept");
    }
    o.until(240, "a part goes in", |o| o.placed() > 0);
    assert_eq!(o.state(), Some((true, 4)));
}

/// The same with a plan of racks, which others joined before the one who was asked says yes: the yes is the fourth pair
/// of hands its first part takes.
#[test]
fn i11433_an_offered_rack_goes_up_once_the_one_asked_accepts() {
    let mut o = offered("11433-rack", 0, 4, &[3]);
    for k in [1, 2] {
        o.ok(k, "activity:join");
    }
    o.until(10, "the world begins it", |o| o.state() == Some((true, 3)));
    o.ok(3, "activity:accept");
    o.until(240, "a part goes in", |o| o.placed() > 0);
    assert_eq!(o.state(), Some((true, 4)));
}

/// Nobody answers the offer, but others join the build: the offer lapses in the middle of it, and the build goes on.
#[test]
fn i11433_a_lapsed_offer_leaves_the_build_to_those_in_it() {
    let mut o = offered("11433-lapsed", 0, 5, &[1]);
    for k in [2, 3, 4] {
        o.ok(k, "activity:join");
    }
    o.until(90, "the offer lapses", |o| o.lapsed());
    assert_eq!(o.state(), Some((true, 4)), "the build goes on");
    let before = o.placed();
    o.until(240, "a part goes in after the lapse", |o| {
        o.placed() > before
    });
}

/// An offer nobody answers takes its build with it, and so does one whose asker leaves: another may be opened there.
#[test]
fn i11433_an_offer_nobody_takes_goes_with_its_build() {
    let mut o = offered("11433-nobody", 1, 2, &[1]);
    o.until(90, "the offer lapses", |o| o.lapsed());
    assert_eq!(o.state(), None);
    o.build = offer(&o.w, &mut o.hands[0], o.site, &[1]);
    assert_eq!(o.state(), Some((false, 1)));
    o.ok(0, "activity:leave");
    assert_eq!(o.state(), None);
    let pin = pinned_activity(&o.w, "mars:carry_activity");
    let got = o.hands[1].act("activity:propose", o.site, BTreeMap::from([(1, pin)]));
    assert_eq!(got.kind, 1, "the site is free again: {got:?}");
}
