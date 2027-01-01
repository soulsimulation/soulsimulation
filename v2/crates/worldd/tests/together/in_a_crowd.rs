//! #12188: two who accept a partner dance with others in their way. Whoever can't get to its place, or ends too far
//! from its partner for the hand, walks up again after a while, for as long as both stay.
//! `cargo test -p worldd --test together in_a_crowd -- --nocapture`.
use super::*;

/// One second in ticks.
pub(super) const SECOND: i64 = 20;

/// [`lockstep_of`], each body with the acts of content's own body entry.
fn with_acts(store: Mem, souls: u64) -> answers::World {
    let (mut cfg, mut rules) = config(false, worldd::away::GONE_AFTER);
    cfg.bodies = Some(Box::new(move |placed: &worldd::bodies::Placed| {
        bodies_of(false, placed, souls)
    }));
    cfg.lockstep = true;
    cfg.measures = false;
    let entry = include_str!("../../../../../content/kinds/body/humanoid.json");
    rules.kinds = Json::Obj(vec![(WALKER.to_owned(), parse(entry).unwrap())]).into();
    answers::start(world_of(souls), rules, store, cfg).expect("the world starts")
}

/// A lockstep world with Souls 1 to `souls` where [`at`] has them, and what its Souls send.
pub(super) struct Crowd {
    pub(super) run: Run,
    sent: BTreeMap<u64, u64>,
    pub(super) tick: i64,
}

impl Crowd {
    pub(super) fn of(souls: u64) -> Crowd {
        let store = Mem::with(Vec::new());
        let world = with_acts(store.clone(), souls);
        let run = Run {
            world,
            store,
            path: std::path::PathBuf::new(),
        };
        Crowd {
            run,
            sent: BTreeMap::new(),
            tick: 1,
        }
    }

    /// The world stopped and started again from its log.
    pub(super) fn started_again(self) -> Crowd {
        let Crowd { run, sent, tick } = self;
        let store = run.store.clone();
        run.stop();
        let run = Run {
            world: with_acts(store.clone(), 12),
            store,
            path: std::path::PathBuf::new(),
        };
        Crowd { run, sent, tick }
    }

    /// Soul `n` sends `verb` at `target` in the next tick.
    pub(super) fn send(&mut self, n: u64, verb: &str, target: Id, p: &[(u64, Value)]) {
        self.send_until(n, verb, target, p, i64::MAX);
    }

    /// [`Crowd::send`], the intent expiring at `expiry`.
    pub(super) fn send_until(
        &mut self,
        n: u64,
        verb: &str,
        target: Id,
        p: &[(u64, Value)],
        expiry: Micros,
    ) {
        let sequence = self.sent.entry(n).or_default();
        *sequence += 1;
        let bytes = intent_until(n, *sequence, verb, target, p, expiry);
        let tick = self.tick + 1;
        let (reply, _) = std::sync::mpsc::channel();
        self.run
            .world
            .events
            .send(answers::Event::ArrivalAt { tick, bytes, reply })
            .unwrap();
    }

    pub(super) fn walk(&mut self, n: u64, (x, z): (i64, i64)) {
        self.send(n, "eden:walk", ground(), &[(1, walk_to(x, z))]);
    }

    pub(super) fn pass(&mut self, ticks: i64) {
        self.tick += ticks;
        run_to(&self.run.world, self.tick);
    }

    /// Soul 1 offers the partner dance to Soul 3, 2.6 m west of it, who accepts; as the two set out for the middle
    /// between them, eight others close in on it (places are laid clear of whoever stands there already).
    fn closing_in() -> Crowd {
        let mut c = Crowd::of(12);
        c.walk(2, (at(2).x + 6_000_000, at(2).z));
        c.pass(8 * SECOND);
        c.dance();
        for (k, n) in (5..=12).enumerate() {
            c.walk(n, round_the_middle(k as u64));
        }
        c
    }

    fn dance(&mut self) {
        let offer = [
            (1, Value::Text(name(&full(PAIRS)))),
            (2, Value::Text(name(GIVER))),
            (3, Value::Array(vec![soul(3).to_value()])),
        ];
        self.send(1, "activity:offer", ground(), &offer);
        self.pass(2);
        let made = self.run.entries().into_iter().find_map(|e| match e.body {
            Body::Changes(cs) => cs.iter().find_map(|c| match &c.change {
                Change::Create { node, kind, .. } if kind.as_str() == full(PAIRS) => Some(*node),
                _ => None,
            }),
            _ => None,
        });
        self.send(3, "activity:accept", made.expect("offered"), &[]);
    }

    /// How far apart the two stand, and who of them has the other's hand.
    fn two(&self) -> (i64, BTreeSet<Id>) {
        let two = [soul(1), soul(3)];
        let holds = (self.run.touches().iter())
            .filter(|t| two.contains(&t.0) && two.contains(&t.2) && t.0 != t.2)
            .map(|t| t.0)
            .collect();
        (apart(self.run.last(1).0, self.run.last(3).0), holds)
    }

    /// Goes on second by second until both have the other's hand, for at most `most` seconds: how many, and who has.
    fn until_they_hold(&mut self, most: i64) -> (i64, BTreeSet<Id>) {
        let mut waited = 0;
        while self.two().1.len() < 2 && waited < most {
            self.pass(SECOND);
            waited += 1;
        }
        (waited, self.two().1)
    }
}

/// Where eight close in on the middle between Souls 1 and 3: round it, a body's room from each other, so that neither
/// of the two comes near the other.
fn round_the_middle(k: u64) -> (i64, i64) {
    let (dx, dz) = [
        (-330, -330),
        (330, -330),
        (330, 330),
        (-330, 330),
        (-950, 0),
        (950, 0),
        (0, -950),
        (0, 950),
    ][k as usize];
    (-41_300_000 + dx * 1_000, 30_000_000 + dz * 1_000)
}

/// Eight others are on their way to the middle as the two accept, stand there for fifteen seconds and walk off. The
/// two then come together and dance hand in hand, though nobody joins or leaves.
#[test]
fn i12188_two_kept_apart_by_a_crowd_dance_once_it_has_gone() {
    let mut c = Crowd::closing_in();
    c.pass(15 * SECOND);
    let (far, holds) = c.two();
    println!(
        "i12188: with the crowd between them {far} µm apart, {} hold hands",
        holds.len()
    );
    assert!(holds.is_empty(), "kept apart: {far} µm");
    for n in 5..=12 {
        c.walk(n, (at(n).x, at(n).z + 6_000_000));
    }
    let (waited, _) = c.until_they_hold(40);
    let (near, holds) = c.two();
    println!(
        "i12188: {waited} s after it left {near} µm apart, {} hold hands",
        holds.len()
    );
    assert_eq!(holds.len(), 2, "both hand in hand, {near} µm apart");
    assert!(waited <= 35, "{waited} s after the crowd left");
    c.run.stop();
}

/// The eight stay where they are: the two are given a free spot beside them and hold hands there within a minute.
#[test]
fn i12188_two_kept_apart_by_a_crowd_that_stays_dance_beside_it() {
    let mut c = Crowd::closing_in();
    c.pass(10 * SECOND);
    assert!(c.two().1.is_empty(), "kept apart at first");
    let (waited, holds) = c.until_they_hold(50);
    println!(
        "i12188: {} s with the crowd there, {} hold hands",
        10 + waited,
        holds.len()
    );
    assert_eq!(holds.len(), 2, "both hand in hand beside the eight");
    c.run.stop();
}

/// The two are kept apart, then Soul 3 begins `verb`, which is no word, on `on`, and the eight leave: the world twenty
/// seconds later.
fn begun(verb: &str, arg: &str, on: Value) -> Crowd {
    let mut c = Crowd::closing_in();
    c.pass(10 * SECOND);
    assert!(c.two().1.is_empty(), "kept apart at first");
    let arg = Value::Array(vec![Value::Bytes(arg.as_bytes().to_vec()), on]);
    c.send(3, verb, soul(3), &[(1, Value::Array(vec![arg]))]);
    c.pass(SECOND);
    for n in 5..=12 {
        c.walk(n, (at(n).x, at(n).z + 6_000_000));
    }
    c.pass(20 * SECOND);
    c
}

/// For forty seconds more the two are not brought together and nobody moves them, and how Soul 3's act ended is as
/// `ends` says (none: it is still at it).
fn left_to_it(mut c: Crowd, ends: Option<&str>) {
    let stand = |c: &Crowd| [c.run.last(1).0, c.run.last(3).0];
    let was = stand(&c);
    c.pass(40 * SECOND);
    let ended = (c.run.entries().into_iter())
        .filter(|e| e.envelope.node == soul(3))
        .flat_map(|e| e.events.into_iter().flatten())
        .filter(|ev| ev.name.as_str() == "souls:form-ended")
        .find_map(|ev| match ev.fields.get(&3) {
            Some(Value::Bytes(how)) => String::from_utf8(how.clone()).ok(),
            _ => None,
        });
    let (far, holds) = c.two();
    println!(
        "i12188: {far} µm apart, {} hold hands, ended: {ended:?}",
        holds.len()
    );
    assert_eq!(ended.as_deref(), ends);
    assert_eq!(stand(&c), was, "nobody walks either of them anywhere");
    assert!(holds.is_empty());
    c.run.stop();
}

#[test]
fn i12188_one_who_watches_the_stars_is_left_to_it() {
    left_to_it(begun("eden:stargaze", "for", Value::Uint(3_600)), None);
}

#[test]
fn i12188_one_who_has_lain_down_is_not_got_up() {
    let c = begun("eden:lie_down", "spot", soul(3).to_value());
    left_to_it(c, Some("souls:done"));
}

#[test]
fn i12188_one_who_has_gone_elsewhere_is_not_fetched_back() {
    let c = begun("eden:go_to", "place", soul(2).to_value());
    left_to_it(c, Some("souls:done"));
}

#[test]
fn i12188_one_who_has_lain_down_is_not_got_up_when_the_world_starts_again() {
    let c = begun("eden:lie_down", "spot", soul(3).to_value());
    left_to_it(c.started_again(), Some("souls:done"));
}
