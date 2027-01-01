//! #8136: an agreed activity begins when the last it waits for comes free, whatever held that one; the world looks only
//! when somebody has come free. Over whole worlds, and a restart: worldd's `together agreed`.
//! `cargo test -p sim agreed -- --nocapture`.

use std::collections::BTreeSet;

use replica::activity::RoleLink;
use replica::bodies::{Class, Want};

use super::{World, moves, n, world};
use crate::activity::shape_of;

/// Soul 2's offer to Soul 1, who says yes while something else holds it.
fn agreed(w: &mut World, at: i64) -> replica::ids::Id {
    let asked = BTreeSet::from([w.bodies[1]]);
    let offer = w.offer(2, asked, at);
    assert_eq!(w.accept(1, offer, at + 1).expect("a yes"), offer);
    assert!(!w.acts.started(offer), "Soul 1 is not free");
    offer
}

/// What holds it is no activity: an act of its own, whose driver lets go.
#[test]
fn i8136_it_begins_when_an_act_of_ones_own_is_over() {
    let mut w = world(3, 0x81);
    let b1 = w.bodies[1];
    let kind = super::pair();
    let mut own = kind.roles[0].clone();
    own.claims = vec![Want::One(Class::Locomotion)];
    let d = w.c.claim(b1, &shape_of(&kind, &own, false)).expect("free");
    let offer = agreed(&mut w, 1_000);
    w.looks(2_000);
    for t in 3..50 {
        assert!(
            !w.looks(t * 1_000),
            "nobody came free: nothing is looked at"
        );
    }
    assert!(!w.acts.started(offer));
    w.c.release(b1, d).expect("its act is over");
    assert!(w.looks(50_000) && w.acts.started(offer), "it begins");
    assert!(!w.looks(51_000), "and is looked at no more");
}

/// What holds it is a game at a table, its seat there a role's link on the table.
#[test]
fn i8136_it_begins_after_a_game_at_a_table() {
    let mut w = world(3, 0x84);
    let table = super::roles::board(&mut w);
    let game = w.pair_at(0, 1, table, 500);
    let offer = agreed(&mut w, 1_000);
    assert_eq!(super::roles::linked(&w, table, "test:second").len(), 1);
    w.leave(1, game, 2_000);
    assert!(super::roles::linked(&w, table, "test:second").is_empty());
    assert!(w.acts.started(offer), "it begins");
}

/// It leaves the other activity with a move running: held till that ends, then the agreed one begins.
#[test]
fn i8136_it_begins_when_the_last_move_is_over() {
    for mv in moves() {
        let mut w = world(3, 0x82);
        let other = w.pair(0, 1, 0);
        let offer = agreed(&mut w, 1_000);
        let (b0, b1) = (w.bodies[0], w.bodies[1]);
        w.acts
            .aim(
                &mut w.c,
                &mut w.moves,
                &mut w.due,
                &mut w.mint,
                &super::Near,
                b1,
                &mv,
                b0,
                2_000,
            )
            .expect("aimed");
        let free = w.leave(1, other, 3_000);
        assert!(free > 3_000, "{}: its move still runs", mv.name.as_str());
        w.run(free);
        assert!(!w.acts.started(offer), "{}: not yet", mv.name.as_str());
        w.run(free + 1);
        assert!(w.acts.started(offer), "{}: it begins", mv.name.as_str());
    }
}

/// Of three who agreed the first to say yes, still held elsewhere, takes it back: the two who are free begin.
#[test]
fn i8136_who_took_its_yes_back_is_not_waited_for() {
    let mut w = world(5, 0x83);
    let next = w.tree.to_state().next;
    // The pair's second role taken by up to five.
    let mut many = super::pair();
    many.most = 6;
    many.roles[1].link = Some(RoleLink {
        ty: n("test:second"),
        soul: false,
        on: "test:book".into(),
        most: Some(5),
    });
    w.acts = crate::activity::Activities::new(
        super::header(w.root),
        super::rules(&w.souls),
        next,
        vec![many],
    );
    let other = w.pair(1, 4, 500);
    let asked = BTreeSet::from([w.bodies[1], w.bodies[2], w.bodies[3]]);
    let offer = w.offer(0, asked, 1_000);
    for who in 1..4 {
        w.accept(who, offer, 2_000).expect("a yes");
    }
    assert!(!w.acts.started(offer));
    w.leave(1, offer, 3_000);
    assert!(w.acts.started(offer), "the others begin without it");
    w.leave(1, other, 4_000);
    assert_eq!(w.acts.holder(w.bodies[1]), None, "and it is in neither");
}

/// The table it is agreed for is taken away meanwhile, and its game with it: nothing begins, and nobody waits on. So with a
/// member whose body is gone.
#[test]
fn i8136_nothing_begins_where_the_place_or_a_member_is_gone() {
    let mut w = world(3, 0x85);
    let table = super::roles::board(&mut w);
    let other = w.pair(0, 1, 0);
    let asked = BTreeSet::from([w.bodies[1]]);
    let offer = (w.offer_at(2, table, "test:first", asked, 1_000)).expect("offered");
    w.accept(1, offer, 1_001).expect("a yes");
    super::roles::taken_away(&mut w, table, 2_000);
    assert!(w.acts.stranded(&w.tree));
    w.acts.next = w.tree.to_state().next;
    assert_eq!(w.acts.release_gone(&mut w.tree, &mut w.c, 2_000), [offer]);
    w.leave(1, other, 3_000);
    assert!(!w.acts.started(offer) && w.acts.agreed_members().is_empty());

    let mut w = world(3, 0x86);
    let other = w.pair(0, 1, 0);
    let offer = agreed(&mut w, 1_000);
    w.c.remove(w.bodies[2]);
    w.leave(1, other, 3_000);
    assert!(!w.acts.started(offer), "its asker's body is gone");
    assert!(!w.looks(4_000), "and it is not looked at again and again");
}
