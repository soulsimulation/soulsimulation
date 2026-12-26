//! #9470: who the world says holds a standing part is at it. Two Souls hold one part that stands only while held, on a
//! timber shade (not a rack) and on a rack bay: one may go, its hold ending as it does; the other, the last, stays
//! until the first is back, or leaves.
use super::*;
use crate::heard::Views;

#[path = "holds_told.rs"]
mod holds_told;

/// Two Souls holding one standing part with one crew.
struct Pair {
    y: Yard,
    crew: Id,
    part: Id,
    /// Souls 2 and 3's places beside the part, mm from the assembly's middle.
    at: [(i64, i64); 2],
}

/// Where each of the two walks to when it goes: far out of reach of the part.
const FAR: [(i64, i64); 2] = [(2_500, -4_500), (-2_500, -4_500)];

impl Pair {
    fn new(tag: &str, shade: bool) -> Pair {
        let (mut y, ..) = supported(tag, shade);
        let part = y.id(names(shade)[0]);
        let crew = crew_at(&y.w, part);
        let at = match shade {
            true => [(1_350, -1_500), (-1_350, -1_500)],
            false => [(1_060, -1_448), (-1_060, -1_448)],
        };
        if shade {
            y.walk(&[(2, at[1])], "beside the other post");
            y.ok(2, "activity:join", crew, BTreeMap::new(), "a second holder");
        }
        pass(&y.w, Duration::from_secs(1));
        let p = Pair { y, crew, part, at };
        assert_eq!(p.named(), p.bodies([0, 1]), "SETUP: both hold it");
        p
    }

    /// The body of the first (0) or the second (1) of the two: Souls 2 and 3.
    fn body(&self, k: usize) -> Id {
        body_of(&self.y.w, self.y.w.souls[k + 1])
    }

    fn bodies<const N: usize>(&self, ks: [usize; N]) -> std::collections::BTreeSet<Id> {
        ks.into_iter().map(|k| self.body(k)).collect()
    }

    /// Who the world says holds the part now.
    fn named(&self) -> std::collections::BTreeSet<Id> {
        let (copy, _) = served_copy(&self.y.w);
        let h = worldd::engine::holds_on(copy.tree(), self.crew).expect("the crew's holds");
        assert_eq!(h.load, self.part);
        h.holds.iter().map(|k| k.body).collect()
    }

    fn sends(&mut self, k: usize, to: (i64, i64)) {
        let (g, p) = (self.y.w.ground, self.y.at(to.0, to.1));
        self.y.hands[k + 1].walk_to(g, p);
    }

    fn ends(&mut self, k: usize) -> Got {
        socket_end(&mut self.y.hands[k + 1].s)
    }

    /// Each time from part `from` of the log that `k` was told it holds nothing: who the world says does.
    fn told(&self, from: usize, k: usize) -> Vec<Vec<Id>> {
        let body = self.body(k).to_value();
        logged(&self.y.w)[from..]
            .iter()
            .flat_map(|p| p.effects.iter())
            .flat_map(|e| e.events.iter().flatten())
            .filter(|ev| {
                ev.name.as_str() == "souls:hold-out-of-reach"
                    && ev.fields[&1] == self.crew.to_value()
                    && ev.fields[&3] == body
            })
            .map(|ev| match ev.fields.get(&7) {
                Some(Value::Array(ids)) => ids
                    .iter()
                    .map(|v| replica::effects::read_id(v).unwrap())
                    .collect(),
                _ => Vec::new(),
            })
            .collect()
    }

    /// `k` is refused, told what it can do by ids alone, and does not move.
    fn stays(&mut self, k: usize, got: &Got, stood: Vec3, next: &str) {
        println!("K9470 Soul {} is refused: {got:?}", k + 2);
        assert_eq!((got.kind, got.reason.as_str()), (2, "in-a-crew"), "{got:?}");
        for w in [
            next,
            &format!("or leave (activity:leave {})", show(self.crew)),
        ] {
            assert!(got.detail.contains(w), "{w:?} in {got:?}");
        }
        pass(&self.y.w, Duration::from_secs(1));
        assert_eq!(body_at(&self.y.w, self.body(k)), stood, "it does not move");
    }

    /// The part stands in its place.
    fn stands(&self, site: Option<Id>, what: &str) {
        assert_eq!(where_is(&self.y.w, self.part).0, site, "{what}");
    }

    /// `k`'s walk under way is stopped by its own Soul.
    fn cancels(&mut self, k: usize) {
        let hand = &self.y.hands[k + 1];
        let i = Intent {
            actor: Actor::Soul(hand.soul),
            verb: Name::new("souls:cancel").unwrap(),
            target: None,
            parameters: BTreeMap::new(),
            sequence: hand.sequence + 1,
            basis: basis(hand.lineage, 0),
            expiry: answers::now() + 120_000_000,
            resources: Vec::new(),
            fallbacks: Vec::new(),
            replaces: Some(hand.sequence),
            body: None,
            reflex: false,
        };
        let mut own = Hand::new(&self.y.w.dir.with_file_name("s"), &self.y.w, hand.soul);
        let bytes = encode(&i.to_value()).unwrap();
        let most = u32::try_from(bytes.len()).unwrap().to_be_bytes();
        own.s.write_all(&most).unwrap();
        own.s.write_all(&bytes).unwrap();
        clock_sent(&own.s, own.clock.as_ref(), hand.soul, i.sequence);
        assert_eq!(socket_end(&mut own.s).kind, 1, "its cancel is taken");
        self.y.hands[k + 1].sequence += 1;
        assert_eq!(self.ends(k).reason, "act.stopped");
    }
}

/// Both ask to go at once: one goes, and holds nothing from then on; the other is the last and stays. It may take a
/// small step. Back in reach, the first holds again, and then the other may go.
fn one_goes_one_stays(tag: &str, shade: bool) {
    let mut p = Pair::new(tag, shade);
    let site = where_is(&p.y.w, p.part).0;
    let from = logged(&p.y.w).len();
    let stood = [0, 1].map(|k| body_at(&p.y.w, p.body(k)));
    p.sends(0, FAR[0]);
    p.sends(1, FAR[1]);
    let got = [p.ends(0), p.ends(1)];
    println!("K9470 {tag}: both ask at once: {got:?}");
    let gone = got.iter().position(|g| g.kind == 1).expect("one goes");
    let last = 1 - gone;
    let back = format!(
        "wait until {} is back in reach, or step aside where you still reach it, ",
        show(p.body(gone))
    );
    // The first walk may have ended before the second was asked: either way it is judged with the first gone.
    p.stays(last, &got[last], stood[last], &back);
    assert_eq!(p.named(), p.bodies([last]), "only the last holds it");
    assert_eq!(
        p.told(from, gone),
        vec![vec![p.body(last)]],
        "its walk ended elsewhere: told once that it holds nothing, and who does"
    );
    p.stands(site, "held by the one that stays");

    // Alone, it is refused again, a walk and an order that would lead it off alike.
    p.sends(last, FAR[last]);
    let got = p.ends(last);
    p.stays(last, &got, stood[last], &back);
    let leader = p.body(gone);
    let got = p.y.hands[last + 1].act("souls:follow", leader, BTreeMap::new());
    p.stays(last, &got, stood[last], &back);
    // A small step that keeps its hands on the part is its own.
    let (x, z) = p.at[last];
    p.y.walk(&[(last + 1, (x, z - 250))], "a small step");
    assert_ne!(body_at(&p.y.w, p.body(last)), stood[last], "it stepped");
    assert_eq!(p.named(), p.bodies([last]), "and holds on");

    // At the point the world told it, the first holds again; stopped on its way out by its own Soul, it is told so.
    let (to, by_way) = told_to_stand(&p.y.w, p.crew, p.body(gone));
    println!("K9470 {tag}: told to stand at {to:?}, {by_way:?} in the way");
    assert_eq!(by_way, None, "a clear point is named");
    let g = p.y.w.ground;
    p.y.hands[gone + 1].walk_to(g, to);
    assert_eq!(p.ends(gone).kind, 1, "to the point the world named");
    pass(&p.y.w, Duration::from_millis(200));
    assert_eq!(p.named(), p.bodies([0, 1]), "both hold it again");
    let from = logged(&p.y.w).len();
    p.sends(gone, FAR[gone]);
    pass(&p.y.w, Duration::from_millis(1_200));
    p.cancels(gone);
    pass(&p.y.w, Duration::from_secs(1));
    assert_eq!(p.named(), p.bodies([last]), "cut off out of reach");
    assert_eq!(p.told(from, gone), vec![vec![p.body(last)]], "and told so");

    // Relieved, the one that stayed goes.
    p.y.walk(&[(gone + 1, p.at[gone])], "back beside the part");
    p.y.walk(&[(last + 1, FAR[last])], "relieved, the other goes");
    assert_eq!(p.named(), p.bodies([gone]));
    p.stands(site, "held to the end");
    holders_were_there(&p.y.w);
}

#[test]
fn i9470_the_last_holder_of_a_shades_bent_does_not_walk_away_from_it() {
    one_goes_one_stays("k9470-s", true);
}

#[test]
fn i9470_the_last_holder_of_a_bays_frame_does_not_walk_away_from_it() {
    one_goes_one_stays("k9470-r", false);
}

/// With nobody else in its crew, the last holder is told how another may relieve it.
#[test]
fn i9470_a_holder_alone_in_its_crew_is_told_who_may_relieve_it() {
    let (mut y, ..) = supported("k9470-a", true);
    let crew = holders(&y, true)[0];
    let (got, went) = walks_off(&mut y, crew, 1, "k9470-a");
    assert_eq!((got.reason.as_str(), went), ("in-a-crew", 0), "{got:?}");
    let next = format!(
        "; next: another Soul joins (activity:join {c}) and takes hold, or leave (activity:leave {c})",
        c = show(crew)
    );
    assert!(got.detail.ends_with(&next), "{got:?}");
    holders_were_there(&y.w);
}

/// A last holder that stands out of its part's reach (its hold as a restart would leave it, planted while the world is
/// stopped) may walk back to it and nowhere else.
#[test]
fn i9470_a_last_holder_out_of_reach_walks_back_to_its_part_and_nowhere_else() {
    use sim::activity::carry::grips::F_GRIPS;
    let mut p = Pair::new("k9470-b", true);
    let site = where_is(&p.y.w, p.part).0;
    let mut h = {
        let (copy, _) = served_copy(&p.y.w);
        worldd::engine::holds_on(copy.tree(), p.crew).expect("the crew's holds")
    };
    let away = p.body(0);
    h.holds.retain(|k| k.body == away);
    p.sends(0, FAR[0]);
    assert_eq!(p.ends(0).kind, 1, "one of two may go");
    let stopped = stop(&mut p.y, &[p.crew]);
    let fields = Value::Map(h.fields(p.crew).unwrap());
    plant(&p.y.w, &[p.crew], F_GRIPS, fields);
    start(&mut p.y, &stopped);
    pass(&p.y.w, Duration::from_secs(1));
    assert_eq!(p.named(), [away].into(), "SETUP: it alone is counted");
    let stood = body_at(&p.y.w, away);
    p.sends(0, (4_500, -4_500));
    let got = p.ends(0);
    let next = format!("wait until {} is back in reach", show(p.body(1)));
    p.stays(0, &got, stood, &next);
    p.y.walk(&[(1, p.at[0])], "back to its part");
    pass(&p.y.w, Duration::from_millis(200));
    assert_ne!(body_at(&p.y.w, away), stood, "it walked");
    assert_eq!(p.named(), p.bodies([0, 1]), "both in reach hold it");
    p.stands(site, "held");
}

/// The end's own place, past the end of the shade's part, where Soul 1 stands in [`surrounded`].
const OWN: (i64, i64) = (1_250, -1_500);

/// Soul 2 has walked away from the part it held with Soul 3, and every point it reaches its end from is taken: Soul 1
/// (the body answered) stands on the end's own place, Souls 5 to 7 between its posts and on either side of it.
fn surrounded(tag: &str) -> (Pair, Id) {
    let mut p = Pair::new(tag, true);
    p.sends(0, FAR[0]);
    assert_eq!(p.ends(0).kind, 1, "one of two may go");
    let round = [(4, (400, -1_500)), (5, (800, -900)), (6, (800, -2_100))];
    p.y.walk(&round, "round its end");
    p.y.walk(&[(0, OWN)], "on the end's own place");
    let first = body_of(&p.y.w, p.y.w.souls[0]);
    for (k, (x, z)) in [(0, OWN)].into_iter().chain(round) {
        let at = body_at(&p.y.w, body_of(&p.y.w, p.y.w.souls[k]));
        let off = sim::spots::flat(at, p.y.at(x, z));
        assert!(
            off <= skills::route::AT_SPOT,
            "SETUP: Soul {}: {off}",
            k + 1
        );
    }
    (p, first)
}

/// `body` marked private by its creator, while the world is stopped.
fn kept_from_the_crew(p: &mut Pair, body: Id) {
    let stopped = stop(&mut p.y, &[p.crew]);
    let private = replica::who_may::F_ACCESS;
    plant(&p.y.w, &[body], private, Value::Uint(2));
    start(&mut p.y, &stopped);
    pass(&p.y.w, Duration::from_secs(1));
    let (copy, _) = served_copy(&p.y.w);
    let kept = replica::who_may::private_to(copy.tree(), body, p.y.w.souls[1]);
    assert!(kept.is_some(), "SETUP: kept from the one that is told");
}

/// With every point its end is reached from taken, a member that holds nothing is told who stands where it would: by id,
/// or as somebody when that body is kept from it. Once that one has gone, it is told where to stand and nobody's name.
#[test]
fn i9470_with_no_clear_point_left_it_is_told_who_stands_in_its_way() {
    let (mut p, first) = surrounded("k9470-w");
    let tells = |p: &mut Pair, to: (i64, i64), what: &str| {
        p.y.walk(&[(1, to)], what);
        pass(&p.y.w, Duration::from_millis(200));
        let got = told_to_stand(&p.y.w, p.crew, p.body(0));
        println!("K9470 k9470-w: {what}: told to stand at {got:?}");
        got
    };
    let place = p.y.at(OWN.0, OWN.1);
    let got = tells(&mut p, (2_500, -3_500), "all taken");
    assert_eq!(got, (place, Some(first.to_value())), "who is in the way");

    // The same body kept from it by its creator's mark.
    kept_from_the_crew(&mut p, first);
    let from = logged(&p.y.w).len();
    let got = tells(&mut p, (2_500, -4_000), "all taken, one kept from it");
    let somebody = Value::Text(Name::new("souls:somebody").unwrap());
    assert_eq!(got, (place, Some(somebody)), "somebody, not who");
    let named = logged(&p.y.w)[from..]
        .iter()
        .flat_map(|p| p.effects.iter())
        .flat_map(|e| e.events.iter().flatten())
        .filter(|ev| ev.name.as_str() == "souls:hold-out-of-reach")
        .any(|ev| ev.fields.values().any(|v| *v == first.to_value()));
    assert!(!named, "its id is in no field");

    p.y.walk(&[(0, (4_500, -1_500))], "the one in the way goes");
    let got = tells(&mut p, (2_500, -3_500), "its own place is clear");
    assert_eq!(got, (place, None), "a point, and nobody in the way");
    p.y.walk(&[(1, OWN)], "to the point the world named");
    pass(&p.y.w, Duration::from_millis(200));
    assert_eq!(p.named(), p.bodies([0, 1]), "both hold it again");
    holders_were_there(&p.y.w);
}

/// While one of two is walking off, the one that stays goes too: by its own leave, or its client is gone for good.
/// What a last holder's going does is done, and said: its leave waits while there is no room to lay the part down
/// (`souls:member-waiting`), a client that is gone keeps its hold (`souls:hold-kept`). The part never stands unheld.
fn the_other_goes_too(tag: &str, gone: bool) {
    let mut p = Pair::new(tag, true);
    let site = where_is(&p.y.w, p.part).0;
    let (leaver, soul) = (p.body(1), p.y.w.souls[2]);
    if gone {
        // A Soul in no crew stands near them (#9552).
        p.y.walk(&[(4, (-2_500, -3_500))], "beside them");
        // The gateway: every Soul here, then Soul 3's client goes, two minutes less one second before the walk.
        let mut gw = connect_socket(&p.y.w.dir.with_file_name("s"));
        let grant = |s: &Id| {
            let scope = replica::encode::to_hex(&s.scope().0);
            format!("soul-{scope}-{}", s.counter())
        };
        let all: Vec<_> = p.y.w.souls.iter().map(|s| (grant(s), true)).collect();
        for (rows, whole) in [(all, true), (vec![(grant(&soul), false)], false)] {
            let f = worldd::away::frame(&rows, whole);
            let n = u32::try_from(f.len()).unwrap().to_be_bytes();
            gw.write_all(&n).unwrap();
            gw.write_all(&f).unwrap();
            std::thread::sleep(Duration::from_millis(300));
            pass(&p.y.w, Duration::from_millis(100));
        }
        pass(&p.y.w, Duration::from_millis(118_900));
        assert_eq!(p.named(), p.bodies([0, 1]), "SETUP: not yet gone for good");
        std::mem::forget(gw);
    }
    // What the one that walks, the one that stays and a Soul beside them are sent (#9552).
    let views = gone.then(|| Views::of(&p.y.w, &p.y.w.dir.with_file_name("s"), &[1, 2, 4]));
    let from = logged(&p.y.w).len();
    let far = (4_500, -4_000);
    p.sends(0, far);
    pass(&p.y.w, Duration::from_millis(500));
    assert_eq!(p.named(), p.bodies([1]), "one is walking off");
    if !gone {
        p.y.hands[2].send("activity:leave", p.crew, BTreeMap::new());
    }
    pass(&p.y.w, Duration::from_millis(1_300));
    let goal = p.y.at(far.0, far.1);
    assert_ne!(body_at(&p.y.w, p.body(0)), goal, "SETUP: still on its way");
    let word = if gone {
        "souls:hold-kept"
    } else {
        "souls:member-waiting"
    };
    let said: Vec<_> = logged(&p.y.w)[from..]
        .iter()
        .flat_map(|p| p.effects.iter())
        .flat_map(|e| e.events.iter().flatten())
        .filter(|ev| ev.name.as_str() == word && ev.fields[&1] == p.crew.to_value())
        .cloned()
        .collect();
    println!("K9470 {tag}: said {said:?}");
    assert_eq!(said.len(), 1, "said once: {said:?}");
    assert_eq!(
        p.named(),
        [leaver].into(),
        "the last holder is still the holder"
    );
    p.stands(site, "never left standing unheld");
    assert_eq!(p.ends(0).kind, 1, "the other's walk goes on to its end");
    // The first comes back and holds: the one that waited to go is let go.
    p.y.walk(&[(1, p.at[0])], "back beside the part");
    pass(&p.y.w, Duration::from_secs(2));
    if let Some(views) = views {
        p.y.walk(&[(4, (-2_500, -3_000))], "a step beside them");
        let written = crate::heard::in_log(&p.y.w, word).pop().unwrap();
        let got = views.heard(written.at, word);
        let count: Vec<usize> = got.iter().map(Vec::len).collect();
        assert_eq!(
            count,
            [0, 1, 0],
            "told to the one that holds it, not to the member that does not nor to one beside: {got:?}"
        );
        let f = &got[1][0].fields;
        assert_eq!(f, &said[0].fields, "as it was written");
        assert_eq!(f.get(&4), Some(&soul.to_value()), "it is the one missing");
        assert_eq!(f.get(&5), Some(&leaver.to_value()), "whom it is said to");
    }
    if !gone {
        assert_eq!(p.ends(1).kind, 1, "its leave goes through");
        assert_eq!(p.named(), p.bodies([0]), "held by the one that came back");
    }
    p.stands(site, "held");
    holders_were_there(&p.y.w);
}

#[test]
fn i9470_the_last_holders_leave_while_the_other_walks_waits_and_says_why() {
    the_other_goes_too("k9470-l", false);
}

#[test]
fn i9470_a_last_holder_whose_client_is_gone_while_the_other_walks_keeps_its_hold() {
    the_other_goes_too("k9470-g", true);
}
