use super::*;

/// #6501 point 1: a step of the load refused for a reason that is not its ground's (a pose that cannot be made,
/// `carry-pose`) holds the crew, named, and takes no step: the bodies never step on without the load.
#[test]
fn a_step_refused_for_a_pose_that_cannot_be_made_holds_the_crew() {
    let mut mint = Minter::new(Scope([7; 16]));
    let mut id = || mint.mint().unwrap();
    let fixture = replica::effects::fixture_bytes(replica::effects::FIXTURE_HEADER).unwrap();
    let header = Header::read(&fixture).unwrap();
    let rules = Rules {
        sizes: Default::default(),
        kinds: BTreeMap::new(),
        souls: BTreeSet::new(),
        audiences: BTreeMap::new(),
        plain: Default::default(),
        lends: Default::default(),
    };
    let everyone = replica::world_model::Audience::Everyone;
    let mut carry = Carry::new(id(), id(), id(), everyone, header, rules);
    // Held off its carriers by more than a turned offset can be: turning it is refused.
    carry.held = Some((
        Vec3::new(i64::MAX, 0, i64::MAX),
        replica::pose::Quat::IDENTITY,
    ));
    let (front, back) = (Vec3::new(1_000_000, 0, 1_000_000), Vec3::ZERO);
    let held = joint_step(&mut carry, 50_000, (front, back), &Fixed::new(Vec::new()));
    let held = held.expect("the crew is held");
    assert!(held.said.contains("carry-pose"), "{}", held.said);
    assert!(held.way.is_none());
    assert!(
        carry.staged.is_none() && carry.track.is_empty(),
        "no step taken"
    );
}

/// #8961: a carry stopped on its walk says what was compared last, whole or not at all. Fails on main, where words
/// past an answer's 240 bytes were cut where they reached it, inside a word or a number (a height cut short reads
/// as another height).
#[test]
fn i8961_carry_blocked_words_drop_what_was_compared_whole() {
    let mut mint = Minter::new(Scope([0xab; 16]));
    let mut id = || mint.mint().unwrap();
    let fixture = replica::effects::fixture_bytes(replica::effects::FIXTURE_HEADER).unwrap();
    let header = Header::read(&fixture).unwrap();
    let rules = Rules {
        sizes: Default::default(),
        kinds: BTreeMap::new(),
        souls: BTreeSet::new(),
        audiences: BTreeMap::new(),
        plain: Default::default(),
        lends: Default::default(),
    };
    let everyone = replica::world_model::Audience::Everyone;
    let mut carry = Carry::new(id(), id(), id(), everyone, header, rules);
    let thing = Some(id());
    let rest = Vec3::new(-12_345_678, 0, 23_456_789);
    carry.track.push((0, rest, replica::pose::Quat::IDENTITY));
    let take = Some(Recovery::Take);
    let aside = [[-11_222_333, 24_555_666], [-13_444_555, 22_666_777]];
    let said = "the load between (-12950, 23300) and (-11750, 23620) mm, from 150 to 1835 mm above the floor, \
                meets the box at (-12000, 23000) mm, from 1700 to 1900 mm above the floor";
    let words = blocked_words(&carry, thing, said, "", &aside, take);
    let sent = replica::intents::answer_detail(&words).unwrap();
    assert_eq!(sent, words, "nothing of it is cut");
    let next = format!(
        ", then carry to {} -11.222,24.555 or -13.444,22.666, then on",
        show(carry.activity)
    );
    assert!(sent.ends_with(&next), "the next is whole and last: {sent}");
    // With what was compared after it, the words pass 240 bytes: that tail is the part left out.
    assert!(words.len() + 2 + said.len() > replica::intents::DETAIL_MOST);
    assert!(!sent.contains("from 150"), "{sent}");
    // Short words still fit whole after the next.
    let short = blocked_words(&carry, thing, "it met a box", "", &aside, take);
    assert!(short.ends_with("; it met a box"), "{short}");
    assert!(short.len() <= replica::intents::DETAIL_MOST);
    // #9505: a world whose kinds join no parts refuses every `part take`, so none is named: what was met, where
    // the load is and the points aside stay.
    let plain = blocked_words(&carry, thing, "", "", &aside, None);
    assert!(
        !plain.contains("part take") && !plain.contains("next:"),
        "{plain}"
    );
    assert!(
        plain.ends_with(
            "; set down at -12.345,23.456 m; clear aside: -11.222,24.555 or -13.444,22.666"
        ),
        "{plain}"
    );
    let none = blocked_words(&carry, thing, "", "", &[], None);
    assert!(none.ends_with("; set down at -12.345,23.456 m"), "{none}");
}

/// #9505: a separation and a blocked step name the same crew and load. A pending landing is conditional.
#[test]
fn i9505_a_separated_crew_and_a_blocked_crew_get_the_same_lift() {
    let mut mint = Minter::new(Scope([7; 16]));
    let mut id = || mint.mint().unwrap();
    let e = engine();
    let everyone = replica::world_model::Audience::Everyone;
    let mut carry = Carry::new(id(), id(), id(), everyone, e.header, e.rules);
    let rest = Vec3::new(-12_345_678, 0, 23_456_789);
    carry.track.push((0, rest, replica::pose::Quat::IDENTITY));
    let aside = [[-11_222_333, 24_555_666], [-13_444_555, 22_666_777]];
    let lift = Some(Recovery::Lift);
    let ids = format!("{} {}", show(carry.activity), show(carry.board));
    let apart = after_set_down(&carry, " if clear", lift);
    assert!(apart.contains("m if clear") && apart.contains("grips"));
    assert!(apart.ends_with(&format!("; next: carry lift {ids}")));
    let blocked = blocked_words(&carry, Some(id()), "", " if clear", &aside, lift);
    assert!(blocked.contains(&apart) && blocked.contains("clear aside:"));
    assert!(!blocked.contains("part take") && !blocked.contains("then carry to"));
    assert_eq!(replica::intents::answer_detail(&blocked).unwrap(), blocked);
    let part = after_set_down(&carry, "", Some(Recovery::Take));
    assert!(part.ends_with(&format!("; next: part take {ids}")));
    assert!(!after_set_down(&carry, "", None).contains("next:"));
}

/// #8725: a crew's lift of a thing a body uses a place of is refused by the same rule as one body's take, naming the
/// user and the way out: another's is asked to leave, a carrier's own is told to leave it. Once the user has left,
/// the lift is judged on. A thing that is no load is said so first.
#[test]
fn i8725_a_crew_never_lifts_a_thing_in_use() {
    let (town, ground) = crate::testbodies::town().expect("the test world");
    let at = |x: i64| Vec3::new(x, 0, 30_000_000);
    let thing = town
        .tree
        .handle(ground)
        .and_then(|h| town.tree.children(h)?.first().copied())
        .and_then(|h| town.tree.node(h))
        .expect("a thing on the ground")
        .id();
    const CHAIR: &str = include_str!("../../../replica/fixtures/seats/chair.diag");
    let chair = replica::effects::fixture_bytes(CHAIR).unwrap();
    let chair = replica::encode::decode(&chair).unwrap().value;
    let mut slots = Slots::new();
    slots
        .add(sim::slots::PlaceAt {
            thing,
            place: replica::moves::Place::from_value(&chair).expect("reads"),
            point: Vec3::new(-36_000_000, 450_000, 30_000_000),
            facing: replica::pose::Quat::IDENTITY,
            floor: ground,
            more: Vec::new(),
            turns: Vec::new(),
            yaw: 0,
        })
        .expect("a place");
    let body = crate::testbodies::body();
    let frame = replica::pose::Frame {
        node: ground,
        slot: None,
    };
    let placed = town.surfaces[&ground]
        .place(body, frame, at(-36_000_000), replica::pose::Quat::IDENTITY)
        .expect("placed");
    let leg = |n: &str| replica::bodies::Resource {
        name: replica::encode::Name::new(n).expect("a fixed name"),
        class: replica::bodies::Class::Locomotion,
        slot: None,
    };
    let family = replica::bodies::Family {
        name: replica::encode::Name::new("souls:humanoid").expect("a fixed name"),
        resources: vec![leg("souls:leg-left"), leg("souls:leg-right")],
    };
    let mut c = Controller::new();
    c.add(family, placed).expect("added");
    let sit = sim::controller::Stance::Sit;
    slots
        .restore(&mut c, body, (thing, None), None, None, sit, 0)
        .expect("seated");

    let mut mint = Minter::new(Scope([6; 16]));
    let (front, back) = (mint.mint().unwrap(), mint.mint().unwrap());
    let mut e = engine();
    let lift = |e: &Engine, c: &Controller, slots: &Slots, front: Id| {
        let ends = ((front, at(-37_000_000)), (back, at(-35_000_000)));
        e.lift_check(c, &town.tree, slots, ground, ends, &[], 2, thing, None, 0)
            .map_or_else(Told::words_only, |_| refusal("lifted", String::new()))
    };
    let why = lift(&e, &c, &slots, front);
    assert_eq!(why.name, "lift-not-a-load", "{}", why.detail);
    let kind = town
        .tree
        .handle(thing)
        .and_then(|h| town.tree.node(h))
        .map(|n| plain(n.kind().as_str()).to_owned())
        .expect("its kind");
    e.loads.insert(kind, Load::board());
    let why = lift(&e, &c, &slots, body);
    assert_eq!(why.name, sim::slots::THING_IN_USE, "{}", why.detail);
    assert!(why.detail.contains("next: leave it"), "{}", why.detail);
    let why = lift(&e, &c, &slots, front);
    assert_eq!(why.name, sim::slots::THING_IN_USE, "{}", why.detail);
    assert!(why.detail.contains(&show(body)), "{}", why.detail);
    assert!(why.detail.contains("next: ask"), "{}", why.detail);
    slots.release_body(body);
    let why = lift(&e, &c, &slots, front);
    assert_ne!(why.name, sim::slots::THING_IN_USE, "free");
    // #8833: a load that is not a child of the floor its carriers stand on (in a container, on another floor) is
    // refused before any grip is measured, with no place in its words or beside them. That is what lets a carrier
    // the refusal does not name be answered a grip's words with no hiding check ([`grip_told`]).
    let ends = ((front, at(-37_000_000)), (back, at(-35_000_000)));
    let asker = Some((front, ground));
    let t = e
        .lift_check(&c, &town.tree, &slots, back, ends, &[], 2, thing, asker, 0)
        .map(|_| ())
        .expect_err("not on that floor");
    assert_eq!(t.place, None);
    assert_eq!(t.refusal.name, "carry-grip-out-of-reach");
    assert!(
        t.refusal
            .detail
            .ends_with("is not on the floor its carriers stand on"),
        "{}",
        t.refusal.detail
    );
    assert!(
        !t.refusal.detail.contains("stand at"),
        "{}",
        t.refusal.detail
    );
}

/// An engine with no kinds.
fn engine() -> Engine {
    let fixture = replica::effects::fixture_bytes(replica::effects::FIXTURE_HEADER).unwrap();
    let rules = Rules {
        sizes: Default::default(),
        kinds: BTreeMap::new(),
        souls: BTreeSet::new(),
        audiences: BTreeMap::new(),
        plain: Default::default(),
        lends: Default::default(),
    };
    Engine::new(
        Header::read(&fixture).unwrap(),
        rules,
        Vec::new(),
        Scope([8; 16]),
    )
}

#[test]
fn i9352_prepared_slide_uses_the_same_floor_as_the_active_carry() {
    let im = import_eden::load(seated_floor_tests::FACTS).unwrap();
    let mut e = engine();
    let crew = im.nodes["e_stand"];
    let floor = im.nodes["e_hall/floor-0"];
    let carry = Carry::new(
        crew,
        im.nodes["e_part"],
        floor,
        replica::world_model::Audience::Everyone,
        e.header.clone(),
        e.rules.clone(),
    );
    assert_ne!(e.crew_ground(&im.tree, crew), Some(floor));
    e.carries.insert(crew, carry);
    assert_eq!(e.crew_ground(&im.tree, crew), Some(floor));
    let preparing = e.carries.remove(&crew).unwrap();
    let effect = replica::effects::Part::read(&im.log.1)
        .unwrap()
        .effects
        .remove(0);
    e.carry_landings.insert(
        crew,
        (
            preparing,
            LandingIdentity {
                transfer: effect,
                release: None,
                holders: Vec::new(),
            },
        ),
    );
    assert_eq!(e.crew_ground(&im.tree, crew), Some(floor));
}

/// #9963: a set-in's holders are read on the ground its way runs on. On open ground that is the ground its crew's
/// node lives on, so nothing is read elsewhere than before; on a building's floor it is the floor.
#[test]
fn i9963_a_set_ins_holders_are_read_on_the_ground_its_way_runs_on() {
    let im = import_eden::load(seated_floor_tests::FACTS).unwrap();
    let mut e = engine();
    // Stands for a crew: a node on the open ground, as a crew's is.
    let (crew, part) = (im.nodes["e_hall"], im.nodes["e_part"]);
    let (open, floor) = (im.nodes["ground"], im.nodes["e_hall/floor-1"]);
    assert_eq!(e.crew_ground(&im.tree, crew), Some(open), "no set-in");
    e.asm = Some(crate::assembly::Assembly::new(
        e.header.clone(),
        e.rules.clone(),
        Default::default(),
    ));
    for on in [open, floor] {
        let asm = e.asm.as_mut().unwrap();
        asm.sets_in_on(crew, part, on);
        assert_eq!(e.crew_ground(&im.tree, crew), Some(on));
    }
}

/// A `carry:set-down` of crew `activity`.
fn set_down(id: &mut impl FnMut() -> Id, activity: Id) -> Act {
    Act {
        id: id(),
        soul: id(),
        body: id(),
        verb: Verb::of("carry:set-down").unwrap(),
        target: Some(activity),
        params: BTreeMap::new(),
    }
}

/// #6501: a set-down asked while the world's break-off is kept for its landing waits for it; once the carry is no
/// longer kept so (its crew walked it on, or bodies came under the load), the set-down runs again at once, judged
/// as any other, never left to its deadline. One whose landing was refused never waits.
#[test]
fn a_set_down_waiting_for_a_break_off_runs_again_once_the_carry_is_no_longer_kept_for_it() {
    let mut mint = Minter::new(Scope([9; 16]));
    let mut id = || mint.mint().unwrap();
    let mut e = engine();
    let a = id();
    e.kept_judged.insert(a);
    assert!(e.waits_for_break_off(a), "kept while judged: waits");
    let act = set_down(&mut id, a);
    e.hold(a, &act);
    assert!(e.reruns().is_empty(), "held meanwhile");
    assert!(e.no_break_off(a), "it was kept for its landing");
    let again = e.reruns();
    assert_eq!(again.len(), 1, "the set-down runs again at once");
    assert_eq!(again[0].id, act.id);
    assert!(!e.waits_for_break_off(a), "and waits no more");
    assert!(!e.no_break_off(a), "nothing else to release");
    // A landing refused keeps the load held: a set-down then is judged, and refused, at once.
    e.kept_judged.insert(a);
    e.refused.insert(a);
    assert!(!e.waits_for_break_off(a), "a refused landing: no wait");
}
