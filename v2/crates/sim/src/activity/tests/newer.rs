//! #11180: a role that has a word this version of the world doesn't know is taken by nobody, whichever way it is asked
//! for; whoever is in one from before stays and leaves as ever.

use std::collections::{BTreeMap, BTreeSet};

use replica::activity::ANY;
use replica::ids::Id;

use super::{PAIR, World, n, world};
use crate::activity::Newer;

/// The pair's `role`, and no other, has the word.
fn unread(role: &str) -> Newer {
    let word = format!("roles.{}.handed", role.trim_start_matches("test:"));
    BTreeMap::from([(n(PAIR), BTreeMap::from([(n(role), word)]))])
}

impl World {
    fn proposed(&mut self, who: usize) -> Id {
        let (ask, root) = (self.ask(who, 1_000), self.root);
        self.acts
            .propose(&mut self.tree, &mut self.mint, ask, &n(PAIR), root)
            .expect("proposed")
    }

    fn joins(&mut self, who: usize, act: Id, role: &str) -> Result<(), String> {
        let (ask, body) = (self.ask(who, 1_000), self.bodies[who]);
        self.acts
            .join(
                &mut self.tree,
                &mut self.mint,
                &mut self.c,
                ask,
                body,
                act,
                &n(role),
                1,
            )
            .map(|_| ())
            .map_err(|r| format!("{}: {}", r.name, r.detail))
    }
}

fn refused(r: Result<(), String>, role: &str) {
    let why = r.expect_err("nobody takes it");
    let word = format!("roles.{role}.handed");
    assert!(
        why.starts_with("newer-version: ") && why.contains(&word),
        "{why}"
    );
}

#[test]
fn i11180_a_role_with_an_unknown_word_is_joined_by_nobody() {
    let mut w = world(3, 0xa1);
    w.acts.set_newer(unread("test:second"));
    let act = w.proposed(0);
    refused(w.joins(0, act, "test:second"), "second");
    assert!(w.free(w.bodies[0]), "a refused join holds nothing");
    // Asked for any place, the one that can be read is given, then none.
    w.joins(0, act, ANY).expect("the first role");
    refused(w.joins(1, act, ANY), "second");
    refused(w.joins(1, act, "test:second"), "second");
    assert!(w.free(w.bodies[1]));
    w.leave(0, act, 2_000);
    // Known again, as after the way forward.
    w.acts.set_newer(Newer::new());
    let act = w.proposed(2);
    w.joins(2, act, "test:first").expect("the first");
    w.joins(1, act, ANY).expect("the second");
}

#[test]
fn i11180_an_offer_that_would_give_such_a_role_is_refused_and_so_is_one_made_before() {
    let mut w = world(3, 0xa2);
    let before = w.offer(0, BTreeSet::from([w.bodies[1]]), 1_000);
    for role in ["test:first", "test:second"] {
        w.acts.set_newer(unread(role));
        let (ask, body, asked) = (w.ask(0, 1_500), w.bodies[0], w.bodies[2]);
        let r = w
            .acts
            .offer(
                &mut w.tree,
                &mut w.mint,
                &mut w.due,
                ask,
                body,
                &n(PAIR),
                &n("test:first"),
                w.root,
                BTreeSet::from([asked]),
                None,
            )
            .map(|_| ())
            .map_err(|r| format!("{}: {}", r.name, r.detail));
        refused(r, role.trim_start_matches("test:"));
    }
    let r = w.accept(1, before, 2_000).map(|_| ());
    refused(r.map_err(|r| format!("{}: {}", r.name, r.detail)), "second");
    assert!(w.free(w.bodies[0]) && w.free(w.bodies[1]));
    w.acts.set_newer(Newer::new());
    w.accept(1, before, 2_500).expect("the offer still stands");
}

#[test]
fn i11180_whoever_is_in_such_a_role_stays_and_leaves() {
    let mut w = world(2, 0xa3);
    let act = w.pair(0, 1, 1_000);
    let mut both = unread("test:first");
    let second = unread("test:second").remove(&n(PAIR)).expect("its role");
    both.get_mut(&n(PAIR)).expect("the pair").extend(second);
    w.acts.set_newer(both);
    assert!(w.acts.started(act));
    for who in 0..2 {
        assert_eq!(w.memberships(w.bodies[who]).len(), 1, "still in it");
    }
    for who in 0..2 {
        w.leave(who, act, 3_000);
    }
    w.run(10_000_000);
    assert!(
        w.free(w.bodies[0]) && w.free(w.bodies[1]),
        "both have left"
    );
}
