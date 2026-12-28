//! #10038: a build somebody is in waits for the others as long as that; one nobody joined is gone after the minute its
//! kind states, and so is an ordinary carry one Soul waits in. Each on a rack bay and on a timber shade.
//! `cargo test -p worldd --test edit_served i10038 -- --nocapture`.
use super::member_join::staged;
use super::*;
use sim::activity::{EXPIRED, F_MEMBER_SCOPE};

const BAY: (&str, &str) = (
    "construction/deck_single",
    "596e1bda4d284630bdd601c8316e34f8e07d9bcae03a4181c71802b742229887",
);
const SHADE: (&str, &str) = (
    "carpentry/shade_site",
    "0ce3c7fc5d626e057225dfc611ae974be32f98092a1d3c855c226ca6ea032444",
);

/// How long a proposal of the carry's kind lasts.
const LASTS: u64 = 60;

/// A plan with its parts beside it, and four Souls by it.
struct Site {
    w: Seeded,
    server: Served,
    hands: Vec<Hand>,
    plan: Id,
}

impl Site {
    fn new(tag: &str, (file, hash): (&str, &str)) -> Site {
        let (w, server, plan, socket) = staged(tag, file, hash, 4);
        let hands = w.souls.iter().map(|s| Hand::new(&socket, &w, *s)).collect();
        Site {
            w,
            server,
            hands,
            plan,
        }
    }

    /// Soul `k` opens a carry on `on` and does not join it.
    fn opens(&mut self, k: usize, on: Id) -> Id {
        let pin = pinned_activity(&self.w, "mars:carry_activity");
        let got = self.hands[k].act("activity:propose", on, BTreeMap::from([(1, pin)]));
        assert_eq!(got.kind, 1, "opened: {got:?}");
        created_by(&self.w, &got.entries, "mars:carry_activity@")
    }

    fn joins(&mut self, k: usize, activity: Id) {
        let got = self.hands[k].act("activity:join", activity, BTreeMap::new());
        assert_eq!(got.kind, 1, "Soul {k} joins: {got:?}");
    }

    fn leaves(&mut self, k: usize, activity: Id) {
        let got = self.hands[k].act("activity:leave", activity, BTreeMap::new());
        assert_eq!(got.kind, 1, "Soul {k} leaves: {got:?}");
    }

    fn pass(&self, seconds: u64) {
        pass(&self.w, Duration::from_secs(seconds));
    }

    /// How many are in `activity`; `None` once it is gone.
    fn members(&self, activity: Id) -> Option<usize> {
        tree_members(&self.w, activity)
    }

    /// Whether the world said that `activity` was past its time.
    fn expired(&self, activity: Id) -> bool {
        logged(&self.w)
            .iter()
            .flat_map(|p| &p.effects)
            .flat_map(|e| e.events.iter().flatten())
            .any(|v| v.name.as_str() == EXPIRED && v.fields.get(&1) == Some(&activity.to_value()))
    }

    fn started(&self, activity: Id) -> bool {
        let (copy, _) = served_copy(&self.w);
        let t = copy.tree();
        let node = t.node(t.handle(activity).unwrap()).unwrap();
        node.fields().get(&F_MEMBER_SCOPE) == Some(&Value::Uint(1))
    }

    /// Whether the world gave Soul `k` a step.
    fn given(&self, k: usize) -> bool {
        let me = body_of(&self.w, self.w.souls[k]).to_value();
        logged(&self.w)
            .iter()
            .flat_map(|p| &p.effects)
            .flat_map(|e| e.events.iter().flatten())
            .any(|v| v.name.as_str() == "souls:member-step" && v.fields.get(&2) == Some(&me))
    }

    /// Souls 0 and 1 are in `build`: it has started. Two more join, for it takes four to brace what the first two put up
    /// (#6499), and the world gives the first two their work.
    fn worked_by_two(&mut self, build: Id) {
        self.pass(1);
        assert_eq!(self.members(build), Some(2));
        assert!(self.started(build), "the build has started");
        for k in [2, 3] {
            self.joins(k, build);
        }
        for _ in 0..60 {
            if self.given(0) && self.given(1) {
                break;
            }
            self.pass(1);
        }
        let given = [0, 1].map(|k| self.given(k));
        assert_eq!(given, [true, true], "each is given its work");
    }
}

fn the_second_comes_later(tag: &str, plan: (&str, &str)) {
    let mut s = Site::new(tag, plan);
    // One nobody joined goes after its minute, as before.
    let empty = s.opens(0, s.plan);
    s.pass(LASTS - 2);
    assert_eq!(s.members(empty), Some(0), "still open");
    s.pass(3);
    assert_eq!(s.members(empty), None, "nobody joined it");
    assert!(s.expired(empty));

    // One waits in a build; another waits in an ordinary carry, on open ground.
    let (build, carry) = (s.opens(0, s.plan), s.opens(2, s.w.ground));
    s.joins(0, build);
    s.joins(2, carry);
    s.pass(LASTS - 2);
    assert_eq!([build, carry].map(|a| s.members(a)), [Some(1), Some(1)]);
    s.pass(3);
    let after = [build, carry].map(|a| s.members(a));
    println!(
        "K10038 {tag}: {} s on, in the build and in the carry {after:?}",
        LASTS + 1
    );
    assert_eq!(after[1], None, "an ordinary carry goes after its minute");
    assert!(s.expired(carry));
    assert_eq!(after[0], Some(1), "a build somebody is in is still there");

    s.pass(300 - LASTS);
    assert_eq!(s.members(build), Some(1), "five minutes on");
    assert!(!s.started(build) && !s.given(0), "it waits for the others");
    s.joins(1, build);
    s.worked_by_two(build);

    // It is over as any build is: when the last one in it has left.
    for k in [2, 3, 0] {
        s.leaves(k, build);
    }
    s.pass(2);
    assert_eq!(s.members(build), Some(1), "all but one have left");
    s.leaves(1, build);
    s.pass(2);
    assert_eq!(s.members(build), None, "the last one has left");
    assert!(!s.expired(build));
}

#[test]
fn i10038_a_bay_waits_for_the_second_as_long_as_the_first_is_in_it() {
    the_second_comes_later("k10038-r", BAY);
}

#[test]
fn i10038_a_shade_waits_for_the_second_as_long_as_the_first_is_in_it() {
    by_themselves();
    the_second_comes_later("k10038-s", SHADE);
}

/// The world is stopped and started again before the minute is over.
#[test]
fn i10038_a_build_somebody_is_in_is_still_there_after_a_restart() {
    let mut s = Site::new("k10038-again", SHADE);
    let build = s.opens(0, s.plan);
    s.joins(0, build);
    s.pass(LASTS - 5);
    let tick = world_tick(&s.w);
    s.server.child.kill().unwrap();
    s.server.child.wait().unwrap();
    // From here the world runs on the machine's clock.
    CLOCKS.lock().unwrap().remove(&s.w.dir);
    s.server = super::deck_kinds::member_part::restart_on_time(&s.w, tick);
    s.server.line("listening ", 120);
    let socket = s.w.dir.with_file_name("r");
    for h in &mut s.hands {
        let mut again = Hand::new(&socket, &s.w, h.soul);
        again.sequence = h.sequence;
        again.crew = h.crew;
        *h = again;
    }
    s.pass(10);
    assert_eq!(s.members(build), Some(1), "past its minute");
    s.joins(1, build);
    s.worked_by_two(build);
}

/// The one who waits alone goes without a word: the world takes it out after two minutes, as out of any activity, and
/// the build is over with that. The plan is free for the next.
#[test]
fn i10038_a_build_whose_only_member_is_gone_is_over() {
    let mut s = Site::new("k10038-gone", BAY);
    let build = s.opens(0, s.plan);
    s.joins(0, build);
    let mut gateway = connect_socket(&s.w.dir.with_file_name("s"));
    let mut told = |rows: &[(usize, bool)], whole: bool| {
        let rows: Vec<(String, bool)> = rows
            .iter()
            .map(|(k, here)| {
                let soul = s.w.souls[*k];
                let scope = replica::encode::to_hex(&soul.scope().0);
                (format!("soul-{scope}-{}", soul.counter()), *here)
            })
            .collect();
        let f = worldd::away::frame(&rows, whole);
        let n = u32::try_from(f.len()).unwrap().to_be_bytes();
        gateway.write_all(&n).unwrap();
        gateway.write_all(&f).unwrap();
        std::thread::sleep(Duration::from_millis(300));
        pass(&s.w, Duration::from_millis(100));
    };
    told(&[(0, true), (1, true), (2, true)], true);
    told(&[(0, false)], false);
    let gone = u64::try_from(worldd::away::GONE_AFTER / 1_000_000).unwrap();
    s.pass(gone - 2);
    assert_eq!(s.members(build), Some(1), "its client may still come back");
    s.pass(4);
    assert_eq!(s.members(build), None, "nobody is in it");
    let (copy, _) = served_copy(&s.w);
    let t = copy.tree();
    let me = body_of(&s.w, s.w.souls[0]);
    let left = t.links_at(me);
    let mut left = left.iter().map(|l| t.ty(l).as_str());
    assert!(!left.any(|ty| ty == replica::activity::MEMBER));

    let next = s.opens(1, s.plan);
    s.joins(1, next);
    assert_eq!(s.members(next), Some(1));
}

/// #10278: a second build on one plan is refused, by name and with the command that joins the open one; an ordinary carry
/// beside it is opened as before.
#[test]
fn i10278_a_plan_takes_one_build_at_a_time() {
    let mut s = Site::new("k10278", SHADE);
    let build = s.opens(0, s.plan);
    let pin = pinned_activity(&s.w, "mars:carry_activity");
    let ask = BTreeMap::from([(1, pin)]);
    let got = s.hands[1].act("activity:propose", s.plan, ask);
    assert_eq!(got.reason, "activity-open-here", "{got:?}");
    let next = format!("next: `join {}`", replica::world_model::show(build));
    assert!(got.detail.ends_with(&next), "{got:?}");
    s.joins(1, build);
    let (one, other) = (s.opens(2, s.w.ground), s.opens(3, s.w.ground));
    assert_ne!(one, other);
}
