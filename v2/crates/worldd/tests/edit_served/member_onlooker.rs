//! #9242: whoever comes to see an assembly that is being put up, and is no member of its build, is sent to stand beside
//! it: outside its places, the ground its parts are raised from and the room its crews need, on the side they come from. Its members walk to it as before.
//! Whoever a full build has no place for is told where to stand clear of it.
use super::member_join::staged;
use super::member_unloaded::flat;
use super::*;

#[test]
fn i9242_who_comes_to_see_a_rack_bay_stands_clear_of_it() {
    seen_from_beside_it(
        "9242-bay",
        "construction/deck_single",
        "596e1bda4d284630bdd601c8316e34f8e07d9bcae03a4181c71802b742229887",
        Some((3_658, 609)),
    );
}

#[test]
fn i9242_who_comes_to_see_a_timber_shade_stands_clear_of_it() {
    seen_from_beside_it(
        "9242-shade",
        "carpentry/shade_site",
        "0ce3c7fc5d626e057225dfc611ae974be32f98092a1d3c855c226ca6ea032444",
        None,
    );
}

/// A second shade is to be put up 4.5 m east of the first, in the way of whoever comes from there to see the first: they
/// end clear of the places of both.
#[test]
fn i9242_who_comes_to_see_one_site_does_not_stand_in_the_next() {
    let (w, _server, site, socket) = staged(
        "9242-two",
        "carpentry/shade_site",
        "0ce3c7fc5d626e057225dfc611ae974be32f98092a1d3c855c226ca6ea032444",
        2,
    );
    let (x, z) = (testworld::SITE_X * 1000, testworld::YARD_Z * 1000);
    let (_, rules) = served_copy(&w);
    let second = (x + 4_500_000, z);
    let ops = [on_ground(&w, &rules, "mars:shade_site", second)];
    let next = super::member_bay::edit_from(&w, &socket, creator(0xe3), 40, &ops, false)[&1];
    let mut h = Hand::new(&socket, &w, w.souls[0]);
    let feet = |h: &Hand| body_at(&w, body_of(&w, h.soul));
    let from = v3(x + 12_000_000, 0, z);
    h.walk_to(w.ground, from);
    let got = socket_end(&mut h.s);
    assert_eq!(got.kind, 1, "{got:?}");
    let got = h.act("eden:walk", site, BTreeMap::new());
    assert_eq!(got.kind, 1, "a walk to the first: {got:?}");
    let at = feet(&h);
    let copy = served_copy(&w).0;
    let t = copy.tree();
    let gap = |site: Id| {
        let ground = t.handle(w.ground).unwrap();
        let places = sim::ground::scene::slot_points(t, t.handle(site).unwrap(), ground).unwrap();
        places.iter().map(|(_, q)| flat(*q, at)).min().unwrap()
    };
    println!(
        "9242-two: stands ({}, {}) mm from the first, {} and {} mm from the places",
        (at.x - x) / 1000,
        (at.z - z) / 1000,
        gap(site) / 1000,
        gap(next) / 1000
    );
    assert!(gap(site) >= CLEAR && gap(next) >= CLEAR, "{at:?}");
}

/// How far from every place of the plan and from every loose part's middle an onlooker's feet are at least, µm: a hold's
/// reach and half a metre.
const CLEAR: i64 = 1_200_000;

/// `raised` is the height and half the width, mm, of the part that is laid down outward from the plan's outermost place
/// toward +z before it goes up. None where a plan's parts are brought upright.
fn seen_from_beside_it(tag: &str, file: &str, hash: &str, raised: Option<(i64, i64)>) {
    let (w, _server, site, socket) = staged(tag, file, hash, 8);
    let (x, z) = (testworld::SITE_X * 1000, testworld::YARD_Z * 1000);
    let from_work = |p: Vec3| {
        let (copy, rules) = served_copy(&w);
        let t = copy.tree();
        let ground = t.handle(w.ground).unwrap();
        let places = sim::ground::scene::slot_points(t, t.handle(site).unwrap(), ground).unwrap();
        let takes = &rules.kinds[t.node(t.handle(site).unwrap()).unwrap().kind().as_str()];
        let loose = t.children(ground).unwrap().iter().filter_map(|h| {
            let n = t.node(*h)?;
            let kind = replica::world_model::plain(n.kind().as_str());
            let part = n.slot().is_none() && takes.slots.values().any(|k| k.contains(kind));
            part.then_some(n.place()?.position)
        });
        let all = places.iter().map(|(_, q)| *q).chain(loose);
        all.map(|q| flat(q, p)).min().unwrap()
    };
    let mut hands: Vec<Hand> = w.souls.iter().map(|s| Hand::new(&socket, &w, *s)).collect();
    let feet = |h: &Hand| body_at(&w, body_of(&w, h.soul));
    let walk = |h: &mut Hand, to: Vec3| {
        h.walk_to(w.ground, to);
        let got = socket_end(&mut h.s);
        assert_eq!(got.kind, 1, "a walk to {to:?}: {got:?}");
        let at = feet(h);
        assert!(flat(at, to) <= 300_000, "walked to {at:?}, not {to:?}");
    };
    let see = |h: &mut Hand| {
        let got = h.act("eden:walk", site, BTreeMap::new());
        assert_eq!(got.kind, 1, "a walk to the plan: {got:?}");
        let at = feet(h);
        println!(
            "{tag}: stands ({}, {}) mm from the plan's point, {} mm from the work",
            (at.x - x) / 1000,
            (at.z - z) / 1000,
            from_work(at) / 1000
        );
        at
    };

    // 1: two come from one side and one from the other, before anybody builds: each beside the plan, on its own side.
    let beside = |dx: i64, dz: i64| v3(x + dx * 1000, 0, z + dz * 1000);
    walk(&mut hands[7], beside(-12_000, 1_000));
    walk(&mut hands[6], beside(-12_000, 3_000));
    walk(&mut hands[5], beside(-2_000, 12_000));
    let [a, b, c] = [7, 6, 5].map(|k| see(&mut hands[k]));
    for p in [a, b, c] {
        assert!(from_work(p) >= CLEAR, "{p:?}: {}", from_work(p));
        // A frame was laid down again and again for one who stood where it turns through on its way up.
        let Some((height, half)) = raised else {
            continue;
        };
        let foot = {
            let (copy, _) = served_copy(&w);
            let t = copy.tree();
            let (site, ground) = (t.handle(site).unwrap(), t.handle(w.ground).unwrap());
            let places = sim::ground::scene::slot_points(t, site, ground).unwrap();
            places.iter().map(|(_, q)| q.z).max().unwrap()
        };
        let along = p.z.clamp(foot, foot + height * 1000);
        let off = flat(p, v3(x, 0, along));
        assert!(off >= CLEAR + half * 1000, "{p:?}: {off} from a raise");
    }
    assert!(a.x < x && b.x < x && c.z > z, "{a:?} {b:?} {c:?}");
    assert!(flat(a, b) >= 500_000, "{a:?} and {b:?}");

    // 2: a member of the build walks to the plan as before, to where the work is.
    let pin = pinned_activity(&w, "mars:carry_activity");
    let got = hands[0].act("activity:propose", site, BTreeMap::from([(1, pin)]));
    assert_eq!(got.kind, 1, "{got:?}");
    let build = created_by(&w, &got.entries, "mars:carry_activity@");
    let got = hands[0].act("activity:join", build, BTreeMap::new());
    assert_eq!(got.kind, 1, "{got:?}");
    let at = see(&mut hands[0]);
    assert!(from_work(at) < CLEAR, "{at:?}");
    walk(&mut hands[0], beside(-3_000, 8_000));

    // 3: a walk to a point is nobody's but the walker's. One who stands in the work when the build is full is told where
    // to stand clear of it, on their side; from there they are told no more than that it is full.
    walk(&mut hands[7], beside(-800, 0));
    for h in &mut hands[1..6] {
        let got = h.act("activity:join", build, BTreeMap::new());
        assert_eq!(got.kind, 1, "{got:?}");
    }
    let got = hands[7].act("activity:join", build, BTreeMap::new());
    assert_eq!((got.kind, got.reason.as_str()), (2, "activity-full"));
    let stand = got
        .stand
        .unwrap_or_else(|| panic!("a place: {}", got.detail));
    assert_eq!(
        (stand.on, stand.again, stand.carried),
        (w.ground, false, false)
    );
    let words = format!("next: {}, clear of it", stand.clause(true));
    assert!(got.detail.ends_with(&words), "{words}: {}", got.detail);
    walk(&mut hands[7], v3(stand.at[0], stand.at[1], stand.at[2]));
    let got = hands[7].act("activity:join", build, BTreeMap::new());
    assert_eq!((got.kind, got.reason.as_str()), (2, "activity-full"));
    assert!(got.stand.is_none(), "{got:?}");
}
