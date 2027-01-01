use super::*;

use replica::pose::{Frame, Quat};
use sim::links::Doors;
use sim::walk::town::Town;

/// The closed kinds of `kinds`, for as long as the test runs.
fn closed_of(kinds: &Json) -> &'static Closed {
    Box::leak(Box::new(Closed::of(kinds.obj().unwrap_or(&[]))))
}

/// #9767: of places whose things are as far from the anchor as the first's, the one nearest the body, then the lowest
/// id, then the lowest slot, whatever order they come in; and it is said when another was as near.
#[test]
fn i9767_the_first_of_equally_near_places_is_the_same_in_any_order() {
    let id = |n| Id::new(replica::ids::Scope([7; 16]), n).unwrap();
    let place = |far, n, slot, near| (Some(far), id(n), slot, Some(near));
    let four = [
        place(9, 7, 1, 4),
        place(9, 5, 2, 4),
        place(9, 5, 1, 4),
        place(9, 3, 1, 6),
    ];
    for turn in 0..four.len() {
        let mut open = four;
        open.rotate_left(turn);
        assert_eq!(nearest_even(&open, 0), (&place(9, 5, 1, 4), true));
    }
    // The nearest of them alone; one nearer the anchor alone; one with no distance to compare.
    let two = [place(9, 7, 1, 3), place(9, 5, 1, 4)];
    assert_eq!(nearest_even(&two, 0), (&two[0], false));
    let ranked = [place(8, 7, 1, 4), place(9, 5, 1, 4)];
    assert_eq!(nearest_even(&ranked, 0), (&ranked[0], false));
    let unknown = [(None, id(7), 1, Some(4)), (None, id(5), 1, Some(4))];
    assert_eq!(nearest_even(&unknown, 0), (&unknown[0], false));
}

/// #10498: a slot none of whose places is free is passed over for another; where there is no other it counts as taken,
/// with nothing said to lie in the way.
#[test]
fn i10498_a_slot_with_no_free_place_is_passed_over() {
    let of = |text: &str| replica::rules::json::parse(text).unwrap();
    let entry = of(
        r#"{ "slots": { "near": { "admits": "thing", "at_mm": [0, 0, 0], "most": 100 },
        "far": { "admits": "thing", "at_mm": [2000, 0, 0] } } }"#,
    );
    let take = of(
        r#"{ "type": "slot", "select": { "of": "free_slots", "in": "this", "order": "nearest", "rank": 1 } }"#,
    );
    let id = Id::new(replica::ids::Scope([7; 16]), 1).unwrap();
    let tree = Tree::start(id, Name::new("souls:zone").unwrap());
    let pick = |shut: &[(u64, Shut)]| {
        let refuses = |s: u64| shut.iter().find(|(n, _)| *n == s).map(|(_, why)| *why);
        free_place_of(&tree, id, &entry, &take, (None, 0), &refuses)
    };
    assert_eq!(pick(&[]), Ok("near".to_owned()));
    assert_eq!(pick(&[(1, Shut::Full)]), Ok("far".to_owned()));
    let no = pick(&[(1, Shut::Full), (2, Shut::Unfit)]).unwrap_err();
    assert_eq!((no.taken, no.unfit, no.blocked), (true, true, None));
}

fn seating_entry(kind: &str) -> Json {
    let path = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../../content/kinds/seating")
        .join(format!("{kind}.json"));
    replica::rules::json::parse(&std::fs::read_to_string(path).unwrap()).unwrap()
}

/// A standing place's tie carries the links the thing's own leave takes down with it: a panellist's place holds its
/// `speaker` link and the `floor` its `step_down` ends too; a dancer's holds `dancer` alone; a pool player's `player`.
#[test]
fn a_standing_ties_links_are_those_its_own_leave_takes_down() {
    let entry = |path: &str| {
        let p = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("../../../content/kinds")
            .join(path);
        replica::rules::json::parse(&std::fs::read_to_string(p).unwrap()).unwrap()
    };
    let node = Id::new(replica::ids::Scope([7; 16]), 1).unwrap();
    for (path, form, arg, place, want) in [
        (
            "hall/panel.json",
            "take_a_place",
            "place",
            "place_1",
            vec!["eden:speaker", "eden:floor"],
        ),
        (
            "together/dance_floor.json",
            "join_the_dance",
            "spot",
            "on_the_floor",
            vec!["eden:dancer"],
        ),
        (
            "play/pool_table.json",
            "play",
            "place",
            "side",
            vec!["eden:player"],
        ),
    ] {
        let all = skills::form_runner::Args::from([(
            arg.to_owned(),
            skills::form_runner::Arg::Name(place.to_owned()),
        )]);
        let t = tie_of(&entry(path), form, &all, node, node).expect("a tie");
        assert!(t.stand, "{path}: a standing place");
        assert_eq!(t.links, want, "{path}");
    }
}

/// #7943: a tie knows how near the thing its members belong when every link its form makes is a role whose places are
/// near the thing in no slot of its own: a party's guest (6 m) is; a chess player in its seat is not. #8136: so does one
/// whose place is a slot and whose link says how far: a dancer on the floor's spots (18 m). A member near so who left
/// its seat by another act (it stood to use a thing there) keeps its tie; one gone farther, or stood up because it is away, ends it as E14b ends any.
#[test]
fn i7943_a_member_near_the_thing_keeps_its_tie_off_its_seat() {
    let entry = |path: &str| {
        let p = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("../../../content/kinds")
            .join(path);
        replica::rules::json::parse(&std::fs::read_to_string(p).unwrap()).unwrap()
    };
    let node = Id::new(replica::ids::Scope([7; 16]), 1).unwrap();
    let chair = Id::new(replica::ids::Scope([7; 16]), 2).unwrap();
    // The form's one slot argument, by the name the entry gives it, on the chair's first slot.
    let taken = |entry: &Json, form: &str| {
        let arg = entry
            .get("forms")
            .and_then(|f| f.get(form))
            .and_then(|f| f.get("takes"))
            .and_then(Json::obj)
            .and_then(|t| t.first())
            .map(|(k, _)| k.clone())
            .expect("its slot argument");
        skills::form_runner::Args::from([(arg, skills::form_runner::Arg::Slot(chair, 1))])
    };
    for (path, form, want) in [
        ("celebration/party.json", "join_the_party", Some(6_000_000)),
        ("hall/screen_lecture.json", "attend", Some(12_000_000)),
    ] {
        let e = entry(path);
        let t = tie_of(&e, form, &taken(&e, form), node, node).expect("a tie");
        assert_eq!(t.near, want, "{path}");
    }
    let spot = skills::form_runner::Args::from([(
        "spot".to_owned(),
        skills::form_runner::Arg::Name("on_the_floor".to_owned()),
    )]);
    let dancer = tie_of(
        &entry("together/dance_floor.json"),
        "join_the_dance",
        &spot,
        node,
        node,
    )
    .expect("a tie");
    assert_eq!(
        dancer.near,
        Some(18_000_000),
        "#8136: a dancer a few steps off its spot is one still, as far as the link says"
    );
    assert_eq!(
        skills::form_runner::role_within(&entry("games/chess_table.json"), "white"),
        None,
        "a player's place is its slot"
    );
    assert_eq!(
        skills::form_runner::role_within(&entry("food/shared_meal.json"), "diner"),
        None,
        "#8301: a diner's place is its own place at the table"
    );

    // Off its seat (nobody holds it in the synthetic world), running no form of the tie's own thing.
    let generated = testworld::generate(1, 0).expect("the synthetic world");
    let imported = import_eden::load(&generated.text).expect("the imported world");
    let header = import_eden::header(imported.nodes["world"], &imported.rules).unwrap();
    let town = Town::new(
        imported.tree,
        imported.nodes["ground"],
        Doors::new(header, imported.rules, 0),
    )
    .expect("the town");
    let bodies = Bodies::new(town, 50_000).expect("the bodies");
    let guest = || {
        let e = entry("celebration/party.json");
        let mut t = tie_of(
            &e,
            "join_the_party",
            &taken(&e, "join_the_party"),
            node,
            node,
        )
        .expect("a tie");
        t.seated = true;
        t
    };
    let other = Some(chair);
    assert_eq!(
        guest().settle(node, &bodies, other, false, |_| true),
        None,
        "near, using a thing there: kept"
    );
    assert_eq!(
        guest().settle(node, &bodies, None, false, |_| true),
        None,
        "near, standing: kept"
    );
    assert_eq!(
        guest().settle(node, &bodies, None, false, |_| false),
        Some(true),
        "gone farther: its links end"
    );
    assert_eq!(
        guest().settle(node, &bodies, None, true, |_| true),
        Some(true),
        "stood up as away: its links end"
    );
}

/// #7417: a seat of the form's own thing that the form's `sit` takes by a named argument (a card table's `sit_in`, its
/// seat picked from its own free slots) is a tie too, with the links its own leave takes down, those from the Soul
/// among them; before, only a standing place named so was, and a Soul that rose stayed a player.
#[test]
fn i7417_an_own_seat_a_sit_takes_by_name_is_a_tie_with_its_links() {
    let p = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../../content/kinds/games/card_table.json");
    let entry = replica::rules::json::parse(&std::fs::read_to_string(p).unwrap()).unwrap();
    let node = Id::new(replica::ids::Scope([7; 16]), 1).unwrap();
    let soul = Id::new(replica::ids::Scope([8; 16]), 1).unwrap();
    // The form's one slot argument, by the name the entry gives it.
    let arg = entry
        .get("forms")
        .and_then(|f| f.get("sit_in"))
        .and_then(|f| f.get("takes"))
        .and_then(Json::obj)
        .and_then(|t| t.first())
        .map(|(k, _)| k.clone())
        .expect("its slot argument");
    let all = skills::form_runner::Args::from([(
        arg,
        skills::form_runner::Arg::Name("south".to_owned()),
    )]);
    let t = tie_of(&entry, "sit_in", &all, node, soul).expect("a tie");
    assert!(!t.stand, "a sitting place, not a standing one");
    assert_eq!((t.on, t.slot), (node, 3), "its own third slot");
    assert_eq!(t.links, vec!["eden:player", "eden:turn", "eden:top"]);
    assert_eq!(t.soul, soul);
}

#[test]
fn fixture_sit_dispatch_uses_only_the_declared_approach_without_explicit_args() {
    use replica::encode::Value;
    let generated = testworld::generate(1, 0).unwrap();
    let imported = import_eden::load(&generated.text).unwrap();
    let header = import_eden::header(imported.nodes["world"], &imported.rules).unwrap();
    let node = Id::new(Scope([0x73; 16]), 1).unwrap();
    for kind in ["bench", "stump", "armchair"] {
        let entry = seating_entry(kind);
        let kind_name = entry.get("kind").and_then(Json::str).unwrap();
        let tree = Tree::start(node, Name::new(kind_name).unwrap());
        let acts = Acts::new(
            Json::object([(kind_name, entry.clone())]),
            Vec::new(),
            header.clone(),
            node.scope(),
        );
        let intent = WireIntent {
            actor: Actor::Soul(node),
            verb: Name::new("eden:sit").unwrap(),
            target: Some(Target::Node(node)),
            parameters: BTreeMap::new(),
            sequence: 1,
            basis: Value::Array(Vec::new()),
            expiry: 10_000_000,
            resources: Vec::new(),
            fallbacks: Vec::new(),
            replaces: None,
            body: None,
            reflex: false,
        };
        assert!(
            acts.fixture_sit(&tree, &intent),
            "{kind} keeps its approach"
        );
        let changed = |verb: &str, target, parameters| WireIntent {
            verb: Name::new(verb).unwrap(),
            target,
            parameters,
            ..intent.clone()
        };
        assert!(!acts.fixture_sit(
            &tree,
            &changed("souls:sit", intent.target.clone(), BTreeMap::new())
        ));
        assert!(!acts.fixture_sit(
            &tree,
            &changed("eden:walk", intent.target.clone(), BTreeMap::new())
        ));
        assert!(!acts.fixture_sit(
            &tree,
            &changed(
                "eden:sit",
                Some(Target::Selector(2, BTreeMap::new())),
                BTreeMap::new()
            )
        ));
        assert!(!acts.fixture_sit(
            &tree,
            &changed(
                "eden:sit",
                intent.target.clone(),
                BTreeMap::from([(1, Value::Array(Vec::new()))])
            )
        ));
        assert!(!acts.fixture_sit(
            &Tree::start(node, Name::new("souls:body").unwrap()),
            &intent
        ));
        // Unsupported selectors and body/ground settle retain their own binding/refusal path.
        let text = entry.to_json();
        for changed in [
            text.replace("nearest", "farthest"),
            text.replace("walk_to", "settle"),
        ] {
            let changed = replica::rules::json::parse(&changed).unwrap();
            assert_eq!(fixture_seat(&changed, "sit"), None);
        }
        assert_eq!(fixture_seat(&entry, "lie"), None);
    }
}

/// A bare lie in a bed, a bunk, a hammock or a sleeping mat (`eden:lie` naming the thing) is the entry's own `lie`
/// form, walked to before it is lain in, as its `sleep` is: before, it was the bare lie move from where the body stood,
/// refused `out-of-reach` everywhere but beside the bed. A bare sit on any of them (none declares a sit form) is not.
#[test]
fn a_bare_lie_in_a_bed_walks_to_it_by_its_own_form() {
    use replica::encode::Value;
    let generated = testworld::generate(1, 0).unwrap();
    let imported = import_eden::load(&generated.text).unwrap();
    let header = import_eden::header(imported.nodes["world"], &imported.rules).unwrap();
    let node = Id::new(Scope([0x74; 16]), 1).unwrap();
    for kind in ["bed", "bunk", "hammock", "sleeping_mat"] {
        let path = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("../../../content/kinds/rest")
            .join(format!("{kind}.json"));
        let entry = replica::rules::json::parse(&std::fs::read_to_string(path).unwrap()).unwrap();
        let kind_name = entry.get("kind").and_then(Json::str).unwrap();
        let tree = Tree::start(node, Name::new(kind_name).unwrap());
        let acts = Acts::new(
            Json::object([(kind_name, entry.clone())]),
            Vec::new(),
            header.clone(),
            node.scope(),
        );
        let intent = |verb: &str, parameters| WireIntent {
            actor: Actor::Soul(node),
            verb: Name::new(verb).unwrap(),
            target: Some(Target::Node(node)),
            parameters,
            sequence: 1,
            basis: Value::Array(Vec::new()),
            expiry: 10_000_000,
            resources: Vec::new(),
            fallbacks: Vec::new(),
            replaces: None,
            body: None,
            reflex: false,
        };
        assert!(
            fixture_seat(&entry, "lie").is_some(),
            "{kind}: its lie's shape"
        );
        assert!(
            acts.fixture_sit(&tree, &intent("eden:lie", BTreeMap::new())),
            "{kind}: a bare lie walks by its form"
        );
        assert!(!acts.fixture_sit(&tree, &intent("souls:lie", BTreeMap::new())));
        assert!(!acts.fixture_sit(&tree, &intent("eden:sit", BTreeMap::new())));
        assert!(!acts.fixture_sit(
            &tree,
            &intent("eden:lie", BTreeMap::from([(1, Value::Array(Vec::new()))]))
        ));
    }
}

#[test]
fn same_ground_form_walk_keeps_the_planned_doorway_links() {
    let generated = testworld::generate(1, 0).expect("the synthetic world");
    let imported = import_eden::load(&generated.text).expect("the imported world");
    let ground = imported.nodes["ground"];
    let header = import_eden::header(imported.nodes["world"], &imported.rules).unwrap();
    let mut town =
        Town::new(imported.tree, ground, Doors::new(header, imported.rules, 0)).expect("the town");
    let id = Id::new(Scope([0xc8; 16]), 1).unwrap();
    // Both ends are on open ground; the shorter route crosses the building between them through two doors.
    let body = town.surfaces[&ground]
        .place(
            id,
            Frame {
                node: ground,
                slot: None,
            },
            Vec3::new(0, 0, 40_000_000),
            Quat::IDENTITY,
        )
        .unwrap();
    let goal = Vec3::new(0, 0, 84_000_000);
    let copy = town.copy().expect("the planner's town");
    let map = Arc::new(town.versions.clone());
    let intent = Id::new(Scope([0xc8; 16]), 2).unwrap();
    let walk_key = FormKey {
        body: id,
        intent,
        stage: 0,
        step: 0,
        kind: FormKind::Walk,
    };
    let line_key = FormKey {
        kind: FormKind::Line,
        ..walk_key
    };
    let mut planner = sim::planner::Planner::new(copy);
    let walk = FormQuestion {
        key: walk_key,
        generation: 1,
        body,
        query: FormQuery::Walk {
            node: ground,
            at: goal,
            reach: 0,
            door: None,
            ring: None,
            aim: None,
            taken: None,
            around: None,
        },
    };
    let line = FormQuestion {
        key: line_key,
        generation: 2,
        body,
        query: FormQuery::Line { to: goal },
    };
    // Prepare answers off the clock, then prove that requesting and consuming them never searches on it.
    let answered = planner.answer(&sim::host::Wants {
        form_map: Some(Arc::clone(&map)),
        forms: vec![walk.clone(), line],
        ..Default::default()
    });
    let planned = town
        .view()
        .plan(&body, ground, goal)
        .expect("a way through");
    let split = town.split(1);
    assert_eq!(planned.iter().filter(|l| l.link.is_some()).count(), 2);
    let kinds = Json::Obj(Vec::new());
    let toward = BTreeMap::new();
    let planning = RefCell::new(Planning::default());
    let makes = RefCell::new(Makes::default());
    let sight = Sight {
        bodies: Arc::new(BTreeMap::from([(id, body)])),
        carrying: Arc::new(BTreeSet::new()),
        tree: split.shared.tree,
        split: Some(RefCell::new(split)),
        builds: Arc::new(BTreeMap::from([(id, Build::STANDARD)])),
        kind: Name::new("souls:body").unwrap(),
        kinds: &kinds,
        closed: closed_of(&kinds),
        toward: &toward,
        asked: RefCell::new(BTreeMap::new()),
        context: BTreeMap::from([(id, (intent, 0, 0))]),
        walks: BTreeMap::new(),
        approaches: Default::default(),
        swing_sets: Default::default(),
        sit_walks: BTreeMap::new(),
        goals: BTreeSet::new(),
        over: BTreeSet::new(),
        by_place: BTreeMap::new(),
        walk_moves: BTreeMap::new(),
        planning: &planning,
        makes: &makes,
        near: BTreeMap::new(),
        marks: BTreeMap::new(),
        now: 0,
        map: Arc::clone(&map),
    };
    sim::commit::mark_clock_thread();
    assert_eq!(sight.plan_walk(id, 0, ground, goal, 0), WalkPlan::Pending);
    assert_eq!(planning.borrow().queued[&walk_key], walk);
    assert_eq!(
        sight.ask(id, &Ask::Toward { to: goal, from: id }),
        Some(Answer::Point(body.pose.position))
    );
    assert!(
        planning.borrow().queued.contains_key(&line_key),
        "the obstructed corner is asked off-clock"
    );
    // #3573: a far fixture sit on full Eden ended `walk.blocked` while its route was still being planned.
    assert!(
        !sight.asked.borrow().contains_key(&id),
        "a tick waiting for the planner is no tick of stalled walking"
    );
    let duplicated_line = answered.forms[&line_key].clone();
    planning.borrow_mut().receive(answered.forms);
    assert_eq!(
        sight.plan_walk(id, 0, ground, goal, 0),
        WalkPlan::Legs(planned.iter().map(|l| (l.to, l.link)).collect())
    );
    let Some(Answer::Point(corner)) = sight.ask(id, &Ask::Toward { to: goal, from: id }) else {
        panic!("the planned corner");
    };
    assert_ne!(corner, body.pose.position);
    assert!(
        sight.asked.borrow().contains_key(&id),
        "a planned corner is watched for stalls"
    );
    assert!(
        !planning.borrow().current.contains_key(&line_key),
        "a partial line result is consumed once"
    );
    planning
        .borrow_mut()
        .receive(BTreeMap::from([(line_key, duplicated_line)]));
    assert!(
        !planning.borrow().answers.contains_key(&line_key),
        "duplicate old line result cannot be reinstalled"
    );
    // S13d: a walk the planner refuses reaches the form by the planner's own name, not as a walk with no legs.
    assert_eq!(sight.plan_walk(id, 0, ground, goal, 0), WalkPlan::Pending);
    let generation = planning.borrow().current[&walk_key].0.generation;
    planning.borrow_mut().receive(BTreeMap::from([(
        walk_key,
        FormAnswer {
            generation,
            map: Arc::clone(&map),
            result: FormResult::Walk(Err(Refusal {
                name: sim::planner::GROUND_CHANGED,
                detail: String::new(),
            })),
        },
    )]));
    assert_eq!(
        sight.plan_walk(id, 0, ground, goal, 0),
        WalkPlan::Refused(
            Name::new(sim::planner::GROUND_CHANGED).unwrap(),
            String::new()
        )
    );
    planning.borrow_mut().keep(&BTreeMap::new());
    assert!(
        planning.borrow().current.is_empty(),
        "cancellation drops outstanding questions"
    );
    assert!(planning.borrow().answers.is_empty());
}

#[test]
fn form_answers_reject_old_generation_map_and_cancelled_order() {
    let generated = testworld::generate(1, 0).unwrap();
    let imported = import_eden::load(&generated.text).unwrap();
    let ground = imported.nodes["ground"];
    let header = import_eden::header(imported.nodes["world"], &imported.rules).unwrap();
    let town = Town::new(imported.tree, ground, Doors::new(header, imported.rules, 0)).unwrap();
    let id = Id::new(Scope([0xc9; 16]), 1).unwrap();
    let intent = Id::new(Scope([0xc9; 16]), 2).unwrap();
    let body = town.surfaces[&ground]
        .place(
            id,
            Frame {
                node: ground,
                slot: None,
            },
            Vec3::new(0, 0, 40_000_000),
            Quat::IDENTITY,
        )
        .unwrap();
    let key = FormKey {
        body: id,
        intent,
        stage: 1,
        step: 2,
        kind: FormKind::Walk,
    };
    let map = Arc::new(town.versions.clone());
    let mut planning = Planning::default();
    let question = |at| FormQuery::Walk {
        node: ground,
        at,
        reach: 0,
        door: None,
        ring: None,
        aim: None,
        taken: None,
        around: None,
    };
    planning.ask(key, body, question(Vec3::ZERO), &map);
    let old = FormAnswer {
        generation: 1,
        map: Arc::clone(&map),
        result: FormResult::Walk(Ok(Vec::new())),
    };
    planning.ask(key, body, question(Vec3::new(1, 0, 0)), &map);
    planning.receive(BTreeMap::from([(key, old.clone())]));
    assert!(
        planning.answer(&key, &map).is_none(),
        "old target generation refused"
    );
    let mut versions = (*map).clone();
    versions.bump([&ground]);
    let changed = Arc::new(versions);
    planning.ask(key, body, question(Vec3::new(1, 0, 0)), &changed);
    let current = FormAnswer {
        generation: 3,
        map: Arc::clone(&changed),
        result: FormResult::Walk(Ok(Vec::new())),
    };
    planning.receive(BTreeMap::from([(key, current.clone())]));
    assert!(planning.answer(&key, &map).is_none(), "old map refused");
    assert!(planning.answer(&key, &changed).is_some());
    planning.keep(&BTreeMap::from([(id, (intent, 1, 3))]));
    planning.receive(BTreeMap::from([(key, current)]));
    assert!(
        planning.current.is_empty(),
        "a newer step discards its predecessor"
    );
    assert!(
        planning.answers.is_empty(),
        "late cancelled result is ignored"
    );
    let mut merged = sim::host::Planned::default();
    let later = FormAnswer {
        generation: 9,
        ..old.clone()
    };
    merged.forms.insert(key, later);
    merged.merge(sim::host::Planned {
        forms: BTreeMap::from([(key, old)]),
        ..Default::default()
    });
    assert_eq!(
        merged.forms[&key].generation, 9,
        "an older batch cannot replace a newer result"
    );
}

/// #10418: a way whose answer was lost to [`WAY_LOST_MOST`] maps in a row is one the next map waits for, until it is
/// found; a way asked for anew is not, nor one asked for again on the same map.
#[test]
fn i10418_a_way_lost_to_many_maps_is_waited_for() {
    let generated = testworld::generate(1, 0).unwrap();
    let imported = import_eden::load(&generated.text).unwrap();
    let ground = imported.nodes["ground"];
    let header = import_eden::header(imported.nodes["world"], &imported.rules).unwrap();
    let town = Town::new(imported.tree, ground, Doors::new(header, imported.rules, 0)).unwrap();
    let id = Id::new(Scope([0xc9; 16]), 1).unwrap();
    let frame = Frame {
        node: ground,
        slot: None,
    };
    let at = Vec3::new(0, 0, 40_000_000);
    let body = town.surfaces[&ground]
        .place(id, frame, at, Quat::IDENTITY)
        .unwrap();
    let key = FormKey {
        body: id,
        intent: Id::new(Scope([0xc9; 16]), 2).unwrap(),
        stage: 1,
        step: 2,
        kind: FormKind::Walk,
    };
    let walk = |x| FormQuery::Walk {
        node: ground,
        at: Vec3::new(x, 0, 0),
        reach: 0,
        door: None,
        ring: None,
        aim: None,
        taken: None,
        around: None,
    };
    let most = WAY_LOST_MOST;
    let maps: Vec<_> = (0..2 * most + 2)
        .map(|_| Arc::new(town.versions.clone()))
        .collect();
    let mut planning = Planning::default();
    let asks = |planning: &mut Planning, map: usize, x: i64| {
        let found = planning.ask(key, body, walk(x), &maps[map]).is_some();
        (found, planning.asked(&maps[map]).len())
    };
    assert_eq!(asks(&mut planning, 0, 0), (false, 0), "asked anew");
    assert_eq!(asks(&mut planning, 0, 1), (false, 0), "on the same map");
    for lost in 1..most {
        assert_eq!(asks(&mut planning, lost, 1), (false, 0), "{lost} lost");
    }
    assert_eq!(asks(&mut planning, most, 1), (false, 1), "{most} lost");
    let way = planning.asked(&maps[most])[0];
    assert!(planning.waits(&way));
    // Its time is over and it isn't found: the maps after it do not wait each, only the one after as many again.
    planning.late(&[way]);
    assert_eq!(planning.asked(&maps[most]).len(), 0);
    for lost in 1..most {
        let map = most + lost;
        assert_eq!(asks(&mut planning, map, 1), (false, 0), "{lost} lost again");
    }
    assert_eq!(asks(&mut planning, 2 * most, 1), (false, 1));
    let way = planning.asked(&maps[2 * most])[0];
    let answer = FormAnswer {
        generation: way.1,
        map: Arc::clone(&maps[2 * most]),
        result: FormResult::Walk(Ok(Vec::new())),
    };
    planning.receive(BTreeMap::from([(key, answer)]));
    assert!(!planning.waits(&way), "found");
    assert_eq!(asks(&mut planning, 2 * most, 1), (true, 0));
    assert_eq!(asks(&mut planning, 2 * most + 1, 1), (false, 0), "anew");
}

/// S8: a form's walk question ("where to stand near this thing", C7's 95 % of the planner at 750 agents) is queued
/// by its form every tick until answered, and sent to the planner once while that request is out: counted over ten
/// ticks with the batches not taken, once more after its batch was taken without the answer; a new generation (the
/// body nudged while it waits) waits for the one out, then goes.
#[test]
fn s8_a_form_walk_question_is_sent_once_while_it_is_out() {
    let generated = testworld::generate(1, 0).unwrap();
    let imported = import_eden::load(&generated.text).unwrap();
    let ground = imported.nodes["ground"];
    let header = import_eden::header(imported.nodes["world"], &imported.rules).unwrap();
    let town = Town::new(imported.tree, ground, Doors::new(header, imported.rules, 0)).unwrap();
    let id = Id::new(Scope([0xc9; 16]), 1).unwrap();
    let body = town.surfaces[&ground]
        .place(
            id,
            Frame {
                node: ground,
                slot: None,
            },
            Vec3::new(0, 0, 40_000_000),
            Quat::IDENTITY,
        )
        .unwrap();
    let key = FormKey {
        body: id,
        intent: Id::new(Scope([0xc9; 16]), 2).unwrap(),
        stage: 1,
        step: 2,
        kind: FormKind::Walk,
    };
    let map = Arc::new(town.versions.clone());
    let walk = |x| FormQuery::Walk {
        node: ground,
        at: Vec3::new(x, 0, 0),
        reach: 0,
        door: None,
        ring: None,
        aim: None,
        taken: None,
        around: None,
    };
    let mut planning = Planning::default();
    let mut out = BTreeMap::new();
    // One tick: the form asks (its question queued until answered), the queue goes in batch `next`.
    let mut tick = |planning: &mut Planning, x: i64, taken: u64, next: u64| {
        planning.ask(key, body, walk(x), &map);
        crate::bodies::fresh_forms(
            &mut out,
            std::mem::take(&mut planning.queued),
            &BTreeMap::new(),
            taken,
            next,
        )
        .len()
    };
    let sent: usize = (0..10).map(|k| tick(&mut planning, 0, 0, k)).sum();
    assert_eq!(sent, 1, "sent once in ten ticks while out, not once a tick");
    assert_eq!(
        tick(&mut planning, 0, 1, 10),
        1,
        "its batch taken without the answer: sent again"
    );
    assert_eq!(tick(&mut planning, 0, 1, 11), 0);
    // Nudged while batch 10 is out: a new generation every tick, none sent until batch 10 is taken; then the
    // current one goes, once.
    let sent: usize = (12..17).map(|k| tick(&mut planning, k as i64, 1, k)).sum();
    assert_eq!(sent, 0, "a new generation waits for the question out");
    assert_eq!(
        tick(&mut planning, 17, 11, 17),
        1,
        "then the current generation goes"
    );
    assert_eq!(tick(&mut planning, 18, 11, 18), 0);
}

/// S8 review: in a tick the answers are taken first, then the questions the forms queued last tick are sent, and only
/// then do the forms read the answers. A question whose answer has just come back is not sent again: one search
/// per question when the planner keeps up, not two.
#[test]
fn s8_an_answered_form_walk_question_is_not_sent_again_before_its_form_reads_it() {
    let generated = testworld::generate(1, 0).unwrap();
    let imported = import_eden::load(&generated.text).unwrap();
    let ground = imported.nodes["ground"];
    let header = import_eden::header(imported.nodes["world"], &imported.rules).unwrap();
    let town = Town::new(imported.tree, ground, Doors::new(header, imported.rules, 0)).unwrap();
    let id = Id::new(Scope([0xc9; 16]), 1).unwrap();
    let body = town.surfaces[&ground]
        .place(
            id,
            Frame {
                node: ground,
                slot: None,
            },
            Vec3::new(0, 0, 40_000_000),
            Quat::IDENTITY,
        )
        .unwrap();
    let key = FormKey {
        body: id,
        intent: Id::new(Scope([0xc9; 16]), 2).unwrap(),
        stage: 1,
        step: 2,
        kind: FormKind::Walk,
    };
    let map = Arc::new(town.versions.clone());
    let walk = FormQuery::Walk {
        node: ground,
        at: Vec3::ZERO,
        reach: 0,
        door: None,
        ring: None,
        aim: None,
        taken: None,
        around: None,
    };
    let mut planning = Planning::default();
    let (mut out, mut answers, mut sent) = (BTreeMap::new(), BTreeMap::new(), 0);
    // Tick 0: the form asks; its question goes in batch 0.
    planning.ask(key, body, walk.clone(), &map);
    let first = crate::bodies::fresh_forms(
        &mut out,
        std::mem::take(&mut planning.queued),
        &answers,
        0,
        0,
    );
    sent += first.len();
    // Tick 1: batch 0 is taken with the answer (`Bodies::take`), then last tick's queue is sent, then the form reads.
    answers.insert(
        key,
        FormAnswer {
            generation: first[0].generation,
            map: Arc::clone(&map),
            result: FormResult::Walk(Ok(Vec::new())),
        },
    );
    planning.ask(key, body, walk.clone(), &map);
    sent += crate::bodies::fresh_forms(
        &mut out,
        std::mem::take(&mut planning.queued),
        &answers,
        1,
        1,
    )
    .len();
    planning.receive(std::mem::take(&mut answers));
    assert!(
        planning.ask(key, body, walk, &map).is_some(),
        "the form has its answer"
    );
    sent += crate::bodies::fresh_forms(
        &mut out,
        std::mem::take(&mut planning.queued),
        &answers,
        2,
        2,
    )
    .len();
    assert_eq!(sent, 1, "one search for the question");
}

/// S11: a form walker waiting for its line is pushed along by the crowd round it. Its question stands while it is on
/// the same floor: asked once, not once a tick, and the line that comes back is its own, read from where it now is.
/// Before, each new pose was a new question, and the answer never matched the question current when it came.
#[test]
fn s11_a_jostled_walkers_line_question_stands_and_its_answer_is_read() {
    let generated = testworld::generate(1, 0).unwrap();
    let imported = import_eden::load(&generated.text).unwrap();
    let ground = imported.nodes["ground"];
    let header = import_eden::header(imported.nodes["world"], &imported.rules).unwrap();
    let town = Town::new(imported.tree, ground, Doors::new(header, imported.rules, 0)).unwrap();
    let id = Id::new(Scope([0xc9; 16]), 1).unwrap();
    let at = |x: i64| {
        town.surfaces[&ground]
            .place(
                id,
                Frame {
                    node: ground,
                    slot: None,
                },
                Vec3::new(x, 0, 40_000_000),
                Quat::IDENTITY,
            )
            .unwrap()
    };
    let key = FormKey {
        body: id,
        intent: Id::new(Scope([0xc9; 16]), 2).unwrap(),
        stage: 1,
        step: 2,
        kind: FormKind::Line,
    };
    let map = Arc::new(town.versions.clone());
    let to = Vec3::new(5_000_000, 0, 40_000_000);
    let mut planning = Planning::default();
    // Pushed 90 mm a tick for ten ticks while it waits: one question, one generation.
    let mut asked = Vec::new();
    for k in 0..10 {
        planning.ask(key, at(k * 90_000), FormQuery::Line { to }, &map);
        asked.extend(
            std::mem::take(&mut planning.queued)
                .into_values()
                .map(|q| q.generation),
        );
    }
    asked.dedup();
    assert_eq!(asked.len(), 1, "one question while jostled: {asked:?}");
    // Its answer comes back and is read, the walker 900 mm from where it was asked.
    planning.receive(BTreeMap::from([(
        key,
        FormAnswer {
            generation: asked[0],
            map: Arc::clone(&map),
            result: FormResult::Line(Err(Refusal {
                name: "test.answer",
                detail: String::new(),
            })),
        },
    )]));
    assert!(
        planning.line(key, at(900_000), to, &map).is_some(),
        "the answer is the walker's own"
    );
}

/// C34 (#3599) A1: a walk to a building's named area is planned on the building's own room and floor: the area
/// named as an upstairs room (`r1a`) resolves onto that room's floor at the room's height, whatever height the point
/// gives; an area that names no room of a building with more than one floor has no way there; a point its entry does
/// not list as an area, or a walk at another step, is planned as before.
#[test]
fn c34_a_named_area_resolves_onto_its_rooms_floor_not_by_nearness() {
    let generated = testworld::generate(1, 0).expect("the synthetic world");
    let imported = import_eden::load(&generated.text).expect("the imported world");
    let (ground, building) = (imported.nodes["ground"], imported.nodes["building"]);
    let floor1 = imported.nodes["building/floor-1"];
    let tree = &imported.tree;
    let b = tree.node(tree.handle(building).unwrap()).unwrap();
    let place = b.place().unwrap();
    let room_y = tree
        .node(tree.handle(imported.nodes["building/r1a"]).unwrap())
        .unwrap()
        .place()
        .unwrap()
        .position
        .y;
    let kind = plain(b.kind()).to_owned();
    let area = |y: i128| {
        Json::Obj(vec![(
            "at_mm".into(),
            Json::Arr(vec![Json::Int(0), Json::Int(y), Json::Int(0)]),
        )])
    };
    let kinds = Json::Obj(vec![(
        kind,
        Json::Obj(vec![(
            "areas".into(),
            Json::Obj(vec![
                ("r1a".into(), area(100)),
                ("attic".into(), area(9_000)),
            ]),
        )]),
    )]);
    let id = Id::new(Scope([0xc9; 16]), 1).unwrap();
    let toward = BTreeMap::new();
    let planning = RefCell::new(Planning::default());
    let makes = RefCell::new(Makes::default());
    let sight = |point: &str| Sight {
        bodies: Arc::new(BTreeMap::new()),
        carrying: Arc::new(BTreeSet::new()),
        tree,
        split: None,
        builds: Arc::new(BTreeMap::new()),
        kind: Name::new("souls:body").unwrap(),
        kinds: &kinds,
        closed: closed_of(&kinds),
        toward: &toward,
        asked: RefCell::new(BTreeMap::new()),
        context: BTreeMap::new(),
        walks: BTreeMap::from([(id, (2, building, Name::new(point).unwrap()))]),
        approaches: Default::default(),
        swing_sets: Default::default(),
        sit_walks: BTreeMap::new(),
        goals: BTreeSet::new(),
        over: BTreeSet::new(),
        by_place: BTreeMap::new(),
        walk_moves: BTreeMap::new(),
        planning: &planning,
        makes: &makes,
        near: BTreeMap::new(),
        marks: BTreeMap::new(),
        now: 0,
        map: Arc::new(Versions::default()),
    };
    // A point 1 m along the building's own x, 0.1 m up, in the ground's frame.
    let local = Vec3::new(1_000_000, 100_000, 0);
    let at = place
        .position
        .plus(place.orientation.rotate(local).unwrap())
        .unwrap();
    let (floor, on) = sight("r1a")
        .area_floor(id, 2, ground, at, skills::form_runner::REACH, false)
        .expect("a room of a building, on its room's floor");
    assert_eq!(floor, floor1, "the upstairs room's floor");
    assert_eq!(on.y, room_y, "at the room's height, not the point's");
    assert!(
        (on.x - local.x).abs() <= 2 && on.z.abs() <= 2,
        "the point in the building's frame: {on:?}"
    );
    // C22 sweep (#1960): an area that is no room, and that no floor stands a body near (none here: no walk map), is
    // planned as any other point, on the ground under it, as today's game walks to an area.
    assert_eq!(
        sight("attic").area_floor(id, 2, ground, at, skills::form_runner::REACH, false),
        None,
        "no room, no floor standing a body near it: as any other point"
    );
    assert_eq!(
        sight("door").area_floor(id, 2, ground, at, skills::form_runner::REACH, false),
        None,
        "not an area: as before"
    );
    assert_eq!(
        sight("r1a").area_floor(id, 3, ground, at, skills::form_runner::REACH, false),
        None,
        "another step: as before"
    );
}

/// #6820: a walk to an area of a thing drawn in the world's frame (placed at the origin, its outline a field), with a
/// floor and no rooms, keeps the point already laid on its outline (`drawn`); only a point in the kind's own frame is
/// fitted from the kind's areas onto the floors. Fitted again, a flower garden's path, at the middle of an outline
/// 12 m by 34 m about (-190, 77) m, went about 670 m west, where no walk reaches.
#[test]
fn a_point_on_a_drawn_things_outline_is_not_fitted_again() {
    use replica::rules::json::{Value as Json, parse};
    let generated = testworld::generate(1, 0).expect("the synthetic world");
    let area = "[[-196000, 60000], [-184000, 60000], [-184000, 94000], [-196000, 94000]]";
    let mut facts = parse(&generated.text).unwrap();
    let Json::Obj(top) = &mut facts else {
        panic!("facts")
    };
    for (k, v) in top.iter_mut() {
        match (k.as_str(), v) {
            ("kinds", Json::Arr(a)) => a.push(
                parse(&format!(
                    r#"{{"ref": "core-bed-area@1", "hash": "{}", "name": "core:bed_area", "form": "area",
                        "layer": "solid", "door": false, "mesh": false, "slots": 0}}"#,
                    replica::encode::to_hex(&replica::ids::sha256(b"souls/testworld/core-bed-area@1"))
                ))
                .unwrap(),
            ),
            ("things", Json::Arr(a)) => a.push(
                parse(&format!(
                    r#"{{"id": "drawn", "def": "core-bed-area@1", "ref": "core-bed-area@1", "parent": null,
                        "pose": [0, 0, 0, 0], "world": [0, 0, 0, 0], "scale_ppm": 1000000, "name": "beds",
                        "worldShape": true, "shape": {{"area": {area}}},
                        "floors": [{{"level": 0, "y": 50, "polygon": {area}, "tag": "bed"}}]}}"#
                ))
                .unwrap(),
            ),
            _ => {}
        }
    }
    let imported = import_eden::load(&facts.to_json()).expect("the imported world");
    let (ground, thing) = (imported.nodes["ground"], imported.nodes["drawn"]);
    let tree = &imported.tree;
    let n = tree.node(tree.handle(thing).unwrap()).unwrap();
    // The kind's areas: beds 1.7 m either side of a path at its middle, as a flower garden's entry lays them.
    let entry = parse(
        r#"{"geometry": {"bounds_mm": [6000, 600, 3000]}, "areas": {
            "beds_left": {"at_mm": [-1700, 0, 0], "radius_mm": 1200},
            "beds_right": {"at_mm": [1700, 0, 0], "radius_mm": 1200},
            "path": {"at_mm": [0, 0, 0], "radius_mm": 500}}}"#,
    )
    .unwrap();
    let on = on_drawn_shape(&n, &entry, "path").expect("the path on the drawn outline");
    assert_eq!(
        (on.x, on.z),
        (-190_000_000, 77_000_000),
        "the outline's middle"
    );
    let kinds = Json::Obj(vec![(entry_of(&n).to_owned(), entry)]);
    let id = Id::new(Scope([0xc9; 16]), 1).unwrap();
    let toward = BTreeMap::new();
    let planning = RefCell::new(Planning::default());
    let makes = RefCell::new(Makes::default());
    let sight = Sight {
        bodies: Arc::new(BTreeMap::new()),
        carrying: Arc::new(BTreeSet::new()),
        tree,
        split: None,
        builds: Arc::new(BTreeMap::new()),
        kind: Name::new("souls:body").unwrap(),
        kinds: &kinds,
        closed: closed_of(&kinds),
        toward: &toward,
        asked: RefCell::new(BTreeMap::new()),
        context: BTreeMap::new(),
        walks: BTreeMap::from([(id, (2, thing, Name::new("path").unwrap()))]),
        approaches: Default::default(),
        swing_sets: Default::default(),
        sit_walks: BTreeMap::new(),
        goals: BTreeSet::new(),
        over: BTreeSet::new(),
        by_place: BTreeMap::new(),
        walk_moves: BTreeMap::new(),
        planning: &planning,
        makes: &makes,
        near: BTreeMap::new(),
        marks: BTreeMap::new(),
        now: 0,
        map: Arc::new(Versions::default()),
    };
    let reach = skills::form_runner::REACH;
    // No walk map here, so no floor stands a body near it: the point is planned on the ground under it.
    let (node, kept) = sight
        .area_floor(id, 2, ground, on, reach, true)
        .expect("an area of a thing with floors");
    assert_eq!(node, ground);
    assert_eq!(
        (kept.x, kept.z),
        (on.x, on.z),
        "kept where the outline has it"
    );
    let (_, fitted) = sight
        .area_floor(id, 2, ground, on, reach, false)
        .expect("an area of a thing with floors");
    assert!(
        (fitted.x - on.x).abs() > 100_000_000,
        "a point taken as the kind's own is fitted onto the floors: {fitted:?}"
    );
}

/// #1960: a point of a thing with floors is carried onto the floor nearest its height. Every floor node stands at the
/// thing's origin, so the height is read from its rooms and surfaces: a point at the upstairs room's height is on the
/// upper floor (an upper landing's door), one at the ground's on the ground floor.
#[test]
fn a_point_upstairs_is_on_the_upper_floor() {
    let generated = testworld::generate(1, 0).expect("the synthetic world");
    let imported = import_eden::load(&generated.text).expect("the imported world");
    let building = imported.nodes["building"];
    let (floor0, floor1) = (
        imported.nodes["building/floor-0"],
        imported.nodes["building/floor-1"],
    );
    let tree = &imported.tree;
    let room_y = tree
        .node(tree.handle(imported.nodes["building/r1a"]).unwrap())
        .unwrap()
        .place()
        .unwrap()
        .position
        .y;
    assert!(room_y > 1_000_000, "the upstairs room is up: {room_y}");
    let kinds = Json::Obj(Vec::new());
    let toward = BTreeMap::new();
    let planning = RefCell::new(Planning::default());
    let makes = RefCell::new(Makes::default());
    let sight = Sight {
        bodies: Arc::new(BTreeMap::new()),
        carrying: Arc::new(BTreeSet::new()),
        tree,
        split: None,
        builds: Arc::new(BTreeMap::new()),
        kind: Name::new("souls:body").unwrap(),
        kinds: &kinds,
        closed: closed_of(&kinds),
        toward: &toward,
        asked: RefCell::new(BTreeMap::new()),
        context: BTreeMap::new(),
        walks: BTreeMap::new(),
        approaches: Default::default(),
        swing_sets: Default::default(),
        goals: BTreeSet::new(),
        over: BTreeSet::new(),
        by_place: BTreeMap::new(),
        walk_moves: BTreeMap::new(),
        sit_walks: BTreeMap::new(),
        planning: &planning,
        makes: &makes,
        near: BTreeMap::new(),
        marks: BTreeMap::new(),
        now: 0,
        map: Arc::new(Versions::default()),
    };
    let up = Vec3::new(1_000_000, room_y + 1_000_000, 0);
    let (floor, on) = sight.floor_of(building, up).expect("a thing with floors");
    assert_eq!(floor, floor1, "a handle 1 m above the upstairs floor");
    assert_eq!((on.x, on.z), (up.x, up.z), "{on:?}");
    let down = Vec3::new(1_000_000, 1_000_000, 0);
    assert_eq!(sight.floor_of(building, down).map(|f| f.0), Some(floor0));
}

/// A skill that holds its body and does nothing: what a gateway walk's runner reads as running.
struct Holds;

impl replica::host::Skill for Holds {
    fn shape(&self) -> replica::bodies::SkillShape {
        replica::bodies::SkillShape {
            name: Name::new("test:holds").unwrap(),
            claims: Vec::new(),
            blocks: Vec::new(),
            cancelled_by: Vec::new(),
        }
    }

    fn step(&mut self, _: &mut dyn replica::host::Host) -> replica::host::Progress {
        replica::host::Progress::Going
    }
}

/// #1960 cause 1: the gateway walk's stall watch measures against its line's leg's end, never the walk's granted
/// place, which on a route with crossings lies past the leg's end. Here the granted place lies 20 m west and the
/// line goes east round N2's hall to its leg's end: walking it at 1.4 m/s, the walk is never found stalled. Measured
/// against the granted place (or its corner alone), its least way left stops shrinking at the hall's first corner
/// and the backstop ends it there 30 s on.
#[test]
fn a_gateway_walk_is_watched_against_its_legs_end_not_its_granted_place() {
    let generated = testworld::generate(1, 0).expect("the synthetic world");
    let imported = import_eden::load(&generated.text).expect("the imported world");
    let ground = imported.nodes["ground"];
    let header = import_eden::header(imported.nodes["world"], &imported.rules).unwrap();
    let town =
        Town::new(imported.tree, ground, Doors::new(header, imported.rules, 0)).expect("the town");
    let id = Id::new(Scope([0xc9; 16]), 1).unwrap();
    let frame = Frame {
        node: ground,
        slot: None,
    };
    let place = |town: &Town, at: Vec3| {
        town.surfaces[&ground]
            .place(id, frame, at, Quat::IDENTITY)
            .unwrap()
    };
    let start = place(&town, Vec3::new(-20_000_000, 0, 50_000_000));
    let mut b = Bodies::new(town, 50_000).unwrap();
    let legs = |n: &str| replica::bodies::Resource {
        name: Name::new(n).unwrap(),
        class: replica::bodies::Class::Locomotion,
        slot: None,
    };
    let family = replica::bodies::Family {
        name: Name::new("souls:humanoid").unwrap(),
        resources: vec![legs("souls:leg-left"), legs("souls:leg-right")],
    };
    b.add_body(family.clone(), start).unwrap();
    b.runner.start(id, Box::new(Holds)).unwrap();
    b.runner
        .granted
        .insert(id, Vec3::new(-40_000_000, 0, 50_000_000));
    let leg_end = Vec3::new(20_000_000, 0, 50_000_000);
    let mut walk = Walk::new(
        id,
        Id::new(Scope([0xc9; 16]), 2).unwrap(),
        crate::bodies::WALK,
    );
    let mut corners = BTreeSet::new();
    for t in 0..2_000i64 {
        let me = *b.runner.controller.body(id).unwrap();
        let p = me.pose.position;
        if (p.x - leg_end.x).abs() + (p.z - leg_end.z).abs() < 100_000 {
            assert!(corners.len() >= 2, "it went round the hall: {corners:?}");
            println!("walked to the leg's end in {} ticks round {corners:?}", t);
            return;
        }
        let c = b.town.view().corner(&me, leg_end).unwrap();
        corners.insert(c);
        let (_, stalled) = walk.step(&mut b, t * 50_000);
        assert!(!stalled, "found stalled at tick {t}, at {p:?}");
        // On 70 mm toward its corner.
        let d =
            i64::try_from((i128::from(c[0] - p.x).pow(2) + i128::from(c[1] - p.z).pow(2)).isqrt())
                .unwrap();
        let go = d.min(70_000);
        let next = Vec3::new(
            p.x + (c[0] - p.x) * go / d.max(1),
            0,
            p.z + (c[1] - p.z) * go / d.max(1),
        );
        // Stood there by hand: the test is the watch's, not the mover's.
        let moved = place(&b.town, next);
        b.runner.controller.remove(id);
        b.runner.controller.add(family.clone(), moved).unwrap();
    }
    panic!("it never reached its leg's end");
}

/// C22 sweep: a land feature drawn in the world's frame (placed at its parent's origin) has its entry's points laid on
/// its own line or outline: a bridge's ends at its path's ends, a pond's shore round its own water, not round the
/// world's origin.
#[test]
fn an_entrys_points_are_laid_on_a_world_drawn_line_or_outline() {
    let m = 1_000_000;
    let bounds = Vec3::new(10 * m, 3 * m, 4 * m);
    // A line 20 m along x from (100, 50) m: the entry's ends at ±5 m reach its ends; 1 m across is 1 m to its left.
    let line = [[100 * m, 50 * m], [120 * m, 50 * m]];
    assert_eq!(
        on_line(Vec3::new(-5 * m, 0, 0), bounds, &line),
        Some(Vec3::new(100 * m, 0, 50 * m))
    );
    assert_eq!(
        on_line(Vec3::new(5 * m, 1_400_000, m), bounds, &line),
        Some(Vec3::new(120 * m, 1_400_000, 51 * m))
    );
    // Turned a quarter: along z.
    let up = [[0, 0], [0, 20 * m]];
    assert_eq!(
        on_line(Vec3::new(5 * m, 0, m), bounds, &up),
        Some(Vec3::new(-m, 0, 20 * m))
    );
    assert_eq!(on_line(Vec3::ZERO, bounds, &[[m, m], [m, m]]), None);
    // An outline 20 m by 8 m round (-6, 112) m: a pond's shore point 19 m out of its 36 m bounds lands just past its
    // own bank, 10.56 m from its middle.
    let pond = Vec3::new(36 * m, 6 * m, 36 * m);
    let outline = [
        [-16 * m, 108 * m],
        [4 * m, 108 * m],
        [4 * m, 116 * m],
        [-16 * m, 116 * m],
    ];
    assert_eq!(
        on_outline(Vec3::new(19 * m, 0, 0), pond, &outline),
        Some(Vec3::new(-6 * m + 10_555_555, 0, 112 * m))
    );
    assert_eq!(
        on_outline(Vec3::new(0, 0, -19 * m), pond, &outline),
        Some(Vec3::new(-6 * m, 0, 112 * m - 4_222_222))
    );
}

/// The same through the world's walk: the test world's square (an area drawn in the world's frame) has a walk to its
/// entry's point laid on its outline; another step, or a thing not drawn in the world's frame, is planned as before.
#[test]
fn a_walk_to_a_world_drawn_things_point_is_laid_on_its_outline() {
    let generated = testworld::generate(1, 0).unwrap();
    let imported = import_eden::load(&generated.text).unwrap();
    let ground = imported.nodes["ground"];
    let square = imported.nodes["square"];
    let tree = &imported.tree;
    let n = tree.node(tree.handle(square).unwrap()).unwrap();
    let kind = plain(n.kind()).to_owned();
    let Some(replica::encode::Value::Array(rows)) = n.fields().get(&import_eden::F_OUTLINE) else {
        panic!("the square's outline");
    };
    let xs: Vec<i64> = rows
        .iter()
        .filter_map(|r| match r {
            replica::encode::Value::Array(c) => int_of(&c[0]),
            _ => None,
        })
        .collect();
    let (x0, x1) = (*xs.iter().min().unwrap(), *xs.iter().max().unwrap());
    let kinds = replica::rules::json::parse(&format!(
        r#"{{ "{kind}": {{ "geometry": {{ "bounds_mm": [10000, 100, 10000] }},
          "areas": {{ "east": {{ "at_mm": [5000, 0, 0] }} }} }} }}"#
    ))
    .unwrap();
    let id = Id::new(Scope([0xca; 16]), 1).unwrap();
    let toward = BTreeMap::new();
    let planning = RefCell::new(Planning::default());
    let makes = RefCell::new(Makes::default());
    let sight = |thing: Id, point: &str| Sight {
        bodies: Arc::new(BTreeMap::new()),
        carrying: Arc::new(BTreeSet::new()),
        tree,
        split: None,
        builds: Arc::new(BTreeMap::new()),
        kind: Name::new("souls:body").unwrap(),
        kinds: &kinds,
        closed: closed_of(&kinds),
        toward: &toward,
        asked: RefCell::new(BTreeMap::new()),
        context: BTreeMap::new(),
        walks: BTreeMap::from([(id, (0, thing, Name::new(point).unwrap()))]),
        sit_walks: BTreeMap::new(),
        approaches: Default::default(),
        swing_sets: Default::default(),
        goals: BTreeSet::new(),
        over: BTreeSet::new(),
        by_place: BTreeMap::new(),
        walk_moves: BTreeMap::new(),
        planning: &planning,
        makes: &makes,
        near: BTreeMap::new(),
        marks: BTreeMap::new(),
        now: 0,
        map: Arc::new(Versions::default()),
    };
    let on = sight(square, "east")
        .on_shape(id, 0, ground)
        .expect("laid on the outline");
    assert_eq!(
        on.x,
        x1 * 1000,
        "the east area at the outline's east edge ({x0}..{x1} mm)"
    );
    assert_eq!(
        sight(square, "east").on_shape(id, 1, ground),
        None,
        "another step"
    );
    assert_eq!(
        sight(square, "west").on_shape(id, 0, ground),
        None,
        "no such point"
    );
    assert_eq!(
        sight(imported.nodes["ring"], "east").on_shape(id, 0, ground),
        None,
        "placed off the origin"
    );
}

#[test]
/// #3914: a thing argument left out is bound by its selector: the nearest (or furthest) of the set, never the act's
/// node itself; a kind no thing has finds nothing; a selector off the closed list is not read.
fn a_thing_selector_binds_the_nearest_of_its_set() {
    let generated = testworld::generate(1, 0).expect("the synthetic world");
    let imported = import_eden::load(&generated.text).expect("the imported world");
    let tree = &imported.tree;
    let ground = imported.nodes["ground"];
    let kids: Vec<Id> = tree
        .children(tree.handle(ground).unwrap())
        .unwrap()
        .iter()
        .filter_map(|&h| tree.node(h))
        .filter(|n| n.place().is_some())
        .map(|n| n.id())
        .collect();
    assert!(kids.len() >= 3, "things on the ground");
    let this = kids[0];
    let nobody = Id::new(Scope([0xc9; 16]), 1).unwrap();
    let sel = |order: &str, rank: Json, kind: Option<&str>| {
        let mut o = vec![
            ("of".into(), Json::Str("things".into())),
            ("in".into(), Json::Str("parent".into())),
            ("anchor".into(), Json::Str("this".into())),
            ("order".into(), Json::Str(order.into())),
            ("rank".into(), rank),
        ];
        if let Some(k) = kind {
            o.push(("kind".into(), Json::Str(k.into())));
        }
        Json::Obj(o)
    };
    let at = |id: Id| world_at(tree, id).unwrap();
    let d2 = |id: Id| {
        let (a, p) = (at(this), at(id));
        let d = |u: i64, v: i64| i128::from(u - v) * i128::from(u - v);
        (d(a.x, p.x) + d(a.y, p.y) + d(a.z, p.z), id)
    };
    let mut by: Vec<(i128, Id)> = tree
        .children(tree.handle(ground).unwrap())
        .unwrap()
        .iter()
        .filter_map(|&h| tree.node(h))
        .map(|n| n.id())
        .filter(|&id| id != this && world_at(tree, id).is_some())
        .map(d2)
        .collect();
    by.sort();
    let nearest = select_thing(
        tree,
        &Json::Null,
        &OnceLock::new(),
        &sel("nearest", Json::Int(1), None),
        this,
        nobody,
        None,
    );
    assert_eq!(nearest, Ok(Some(by[0].1)), "the nearest other thing");
    assert_ne!(nearest, Ok(Some(this)), "never the act's own node");
    let last = select_thing(
        tree,
        &Json::Null,
        &OnceLock::new(),
        &sel("nearest", Json::Str("last".into()), None),
        this,
        nobody,
        None,
    );
    let furthest = select_thing(
        tree,
        &Json::Null,
        &OnceLock::new(),
        &sel("furthest", Json::Int(1), None),
        this,
        nobody,
        None,
    );
    assert_eq!(last, furthest, "the last nearest is the first furthest");
    assert_eq!(
        select_thing(
            tree,
            &Json::Null,
            &OnceLock::new(),
            &sel("nearest", Json::Int(1), Some("test:no_such_kind")),
            this,
            nobody,
            None
        ),
        Ok(None),
        "nothing of the kind: nothing selected"
    );
    // #7638: a list of kinds takes any of them; `held` is the things the body holds, its children (here the ground's
    // things stand in for what a body holds), and a body holding nothing selects nothing.
    let kind_of = |id: Id| plain(tree.node(tree.handle(id).unwrap()).unwrap().kind()).to_owned();
    let either = Json::Obj(vec![
        ("of".into(), Json::Str("things".into())),
        ("in".into(), Json::Str("parent".into())),
        ("anchor".into(), Json::Str("this".into())),
        ("order".into(), Json::Str("nearest".into())),
        ("rank".into(), Json::Int(1)),
        (
            "kind".into(),
            Json::Arr(vec![
                Json::Str("test:no_such_kind".into()),
                Json::Str(kind_of(by[0].1)),
            ]),
        ),
    ]);
    let pick = |select: &Json, body: Id| {
        select_thing(
            tree,
            &Json::Null,
            &OnceLock::new(),
            select,
            this,
            body,
            None,
        )
    };
    assert_eq!(
        pick(&either, nobody),
        Ok(Some(by[0].1)),
        "any kind of a list"
    );
    let held = Json::Obj(vec![
        ("of".into(), Json::Str("things".into())),
        ("in".into(), Json::Str("held".into())),
        ("anchor".into(), Json::Str("this".into())),
        ("order".into(), Json::Str("nearest".into())),
        ("rank".into(), Json::Int(1)),
    ]);
    assert_eq!(
        pick(&held, ground),
        Ok(Some(by[0].1)),
        "what the body holds"
    );
    assert_eq!(
        pick(&held, nobody),
        Ok(None),
        "a body holding nothing: nothing selected"
    );
    let Json::Obj(mut held_either) = held.clone() else {
        unreachable!()
    };
    held_either.push((
        "kind".into(),
        Json::Arr(vec![
            Json::Str("test:no_such_kind".into()),
            Json::Str(kind_of(by[0].1)),
        ]),
    ));
    let held_either = Json::Obj(held_either);
    assert_eq!(
        pick(&held_either, ground),
        Ok(Some(by[0].1)),
        "what it holds of a list of kinds"
    );
    assert_eq!(pick(&held_either, nobody), Ok(None), "holding none of them");
    let off = Json::Obj(vec![("of".into(), Json::Str("free_slots".into()))]);
    assert_eq!(
        select_thing(
            tree,
            &Json::Null,
            &OnceLock::new(),
            &off,
            this,
            nobody,
            None
        ),
        Err(()),
        "not a thing selector"
    );
}

#[test]
/// #7395: a `here` set is the things around the anchor, never what it stands in. A body at the ground's origin (where a
/// world's arrival puts it) once had the world's root and the ground, each at 0 mm from it, as its nearest thing, so a
/// form walking to it (the body's `sit_down`) walked to the root's origin, on no floor, and was refused `no-way`; and a
/// named place or room (a node with an outline or a line) stands at its parent's origin, not where it is.
fn a_here_set_is_never_what_the_body_stands_in_nor_a_place() {
    let generated = testworld::generate(1, 0).expect("the synthetic world");
    let imported = import_eden::load(&generated.text).expect("the imported world");
    let tree = &imported.tree;
    let ground = imported.nodes["ground"];
    let root = tree.node(tree.root()).unwrap().id();
    let at = world_at(tree, ground).expect("the ground's origin");
    // The act's node stands on the ground (a body there, as the body's own forms are asked of it).
    let on_ground = tree
        .children(tree.handle(ground).unwrap())
        .unwrap()
        .iter()
        .filter_map(|&h| tree.node(h))
        .find(|n| n.place().is_some() && replica::arrival::middle(n.fields()).is_none())
        .expect("a thing on the ground")
        .id();
    let nobody = Id::new(Scope([0xc9; 16]), 1).unwrap();
    let here = Json::Obj(vec![
        ("of".into(), Json::Str("things".into())),
        ("in".into(), Json::Str("here".into())),
        ("anchor".into(), Json::Str("me".into())),
        ("order".into(), Json::Str("nearest".into())),
        ("rank".into(), Json::Int(1)),
    ]);
    let (ranked, _) = ranked_things(
        tree,
        &Json::Null,
        &OnceLock::new(),
        &here,
        on_ground,
        nobody,
        Some(at),
    )
    .expect("a selector read");
    let ids: Vec<Id> = ranked.iter().map(|(_, id)| *id).collect();
    assert!(
        !ids.contains(&root) && !ids.contains(&ground),
        "never the root or the ground the body stands on: {ids:?}"
    );
    let placed: Vec<Id> = ids
        .iter()
        .copied()
        .filter(|&id| {
            let n = tree.node(tree.handle(id).unwrap()).unwrap();
            replica::arrival::middle(n.fields()).is_some()
        })
        .collect();
    assert!(placed.is_empty(), "never a named place or room: {placed:?}");
}

#[test]
/// #7395 (its read): what a `here` set leaves out is the floor the act's node stands on and what is above it, never a
/// thing whose slot holds the node. A cloth in a dye bench's slot finds that bench, as a dye form's `in: here, anchor:
/// this` asks; the bench is not a rack.
fn a_thing_in_a_slot_finds_the_thing_that_holds_it() {
    let generated = testworld::generate(1, 0).expect("the synthetic world");
    let mut facts = replica::rules::json::parse(&generated.text).unwrap();
    let Json::Obj(top) = &mut facts else {
        panic!("facts")
    };
    let kind = |r: &str, name: &str, n: u64| {
        replica::rules::json::parse(&format!(
            r#"{{"ref":"{r}","hash":"{n:064x}","name":"{name}","form":"point","layer":"solid","door":false,"mesh":false,"slots":1}}"#
        ))
        .unwrap()
    };
    let (x, z) = (5_000, -6_000);
    for (key, value) in top.iter_mut() {
        match (key.as_str(), value) {
            ("kinds", Json::Arr(a)) => {
                a.push(kind("test-dye-bench@1", "test:dye_bench", 0x7395_0001));
                a.push(kind("test-cloth@1", "test:cloth", 0x7395_0002));
            }
            ("things", Json::Arr(a)) => {
                a.push(replica::rules::json::parse(&format!(
                    r#"{{"id":"dye_bench","def":"test-dye-bench@1","ref":"test-dye-bench@1","parent":null,"pose":[{x},0,{z},0],"world":[{x},0,{z},0],"scale_ppm":1000000,"name":"dye bench","slots":[{{"n":0,"at":[0,800,0],"yaw":0}}]}}"#
                )).unwrap());
                a.push(replica::rules::json::parse(&format!(
                    r#"{{"id":"cloth","def":"test-cloth@1","ref":"test-cloth@1","parent":"dye_bench","slot":{{"n":0}},"pose":[0,800,0,0],"world":[{x},800,{z},0],"scale_ppm":1000000,"name":"cloth"}}"#
                )).unwrap());
            }
            _ => {}
        }
    }
    let imported = import_eden::load(&facts.to_json()).expect("the imported world");
    let tree = &imported.tree;
    let (bench, cloth) = (imported.nodes["dye_bench"], imported.nodes["cloth"]);
    assert_eq!(
        tree.node(tree.handle(cloth).unwrap()).unwrap().parent(),
        Some(bench),
        "the bench holds the cloth"
    );
    let nobody = Id::new(Scope([0xc9; 16]), 1).unwrap();
    let here = Json::Obj(vec![
        ("of".into(), Json::Str("things".into())),
        ("in".into(), Json::Str("here".into())),
        ("anchor".into(), Json::Str("this".into())),
        ("order".into(), Json::Str("nearest".into())),
        ("rank".into(), Json::Int(1)),
    ]);
    let (ranked, _) = ranked_things(
        tree,
        &Json::Null,
        &OnceLock::new(),
        &here,
        cloth,
        nobody,
        None,
    )
    .expect("a selector read");
    assert_eq!(
        ranked.first().map(|(_, id)| *id),
        Some(bench),
        "the cloth's nearest thing is the bench that holds it: {ranked:?}"
    );
    let ground = imported.nodes["ground"];
    assert!(
        !ranked.iter().any(|(_, id)| *id == ground),
        "never the ground it stands on"
    );
}

/// A move's reach counts height: a thing's point straight above a body, on the floor over the one it stands on, is out
/// of reach however near across x and z (a flush through the ceiling), and so is one a storey below a body on the floor
/// above; each from its own floor is in reach. On the open ground, a point 4 m straight overhead is out of reach and
/// one 1 m up is in it.
#[test]
fn a_thing_directly_above_or_below_is_out_of_reach() {
    let generated = testworld::generate(1, 0).expect("the synthetic world");
    let imported = import_eden::load(&generated.text).expect("the imported world");
    let ground = imported.nodes["ground"];
    let (floor0, floor1) = (
        imported.nodes["building/floor-0"],
        imported.nodes["building/floor-1"],
    );
    let building = imported.nodes["building"];
    let (r0, r1) = (
        imported.nodes["building/r0a"],
        imported.nodes["building/r1a"],
    );
    let header = import_eden::header(imported.nodes["world"], &imported.rules).unwrap();
    let mut town =
        Town::new(imported.tree, ground, Doors::new(header, imported.rules, 0)).expect("the town");
    let node = |id: Id| town.tree.node(town.tree.handle(id).unwrap()).unwrap();
    let kind = plain(node(r1).kind()).to_owned();
    assert_eq!(kind, plain(node(r0).kind()), "both rooms one kind");
    let point = |x: i128, y: i128, z: i128| {
        Json::Obj(vec![(
            "at_mm".into(),
            Json::Arr(vec![Json::Int(x), Json::Int(y), Json::Int(z)]),
        )])
    };
    // Each room's point: 3 m along z from its origin (clear of the stairwell), on its own floor. The building's two
    // points: 1.5 m out beyond its east wall, one 4 m up (above a hand on the ground), one 1 m up.
    let out = i128::from(testworld::BUILDING_LENGTH / 2 + 1_500);
    let kinds = Json::Obj(vec![
        (
            kind,
            Json::Obj(vec![(
                "points".into(),
                Json::Obj(vec![("p".into(), point(0, 0, 3_000))]),
            )]),
        ),
        (
            plain(node(building).kind()).to_owned(),
            Json::Obj(vec![(
                "points".into(),
                Json::Obj(vec![
                    ("high".into(), point(out, 4_000, 0)),
                    ("low".into(), point(out, 1_000, 0)),
                ]),
            )]),
        ),
    ]);
    let at = |room: Id| node(room).place().unwrap().position;
    let (p0, p1) = (at(r0), at(r1));
    assert_eq!([p0.x, p0.z], [p1.x, p1.z], "the rooms stack");
    assert!(p1.y - p0.y >= 2_500_000, "a storey apart: {p0:?} {p1:?}");
    let soul = |n: u64, floor: Id, y: i64| {
        let id = Id::new(Scope([0xca; 16]), n).unwrap();
        let frame = Frame {
            node: floor,
            slot: None,
        };
        let b = town.surfaces[&floor]
            .place(
                id,
                frame,
                Vec3::new(p0.x, y, p0.z + 3_000_000),
                Quat::IDENTITY,
            )
            .unwrap();
        (id, b)
    };
    let (below, on) = (soul(1, floor0, p0.y), soul(2, floor1, p1.y));
    // On the open ground beside the building, under its two points.
    let place = node(building).place().unwrap();
    let under = place
        .position
        .plus(
            place
                .orientation
                .rotate(Vec3::new(i64::try_from(out).unwrap() * 1000, 0, 0))
                .unwrap(),
        )
        .unwrap();
    let on_ground = |n: u64, at: Vec3| {
        let id = Id::new(Scope([0xca; 16]), n).unwrap();
        let frame = Frame {
            node: ground,
            slot: None,
        };
        let b = town.surfaces[&ground]
            .place(id, frame, at, Quat::IDENTITY)
            .unwrap();
        (id, b)
    };
    let outside = on_ground(3, under);
    // #5063: another Soul on the open ground, 3 m farther out from the building.
    let further = place
        .position
        .plus(
            place
                .orientation
                .rotate(Vec3::new(
                    i64::try_from(out).unwrap() * 1000 + 3_000_000,
                    0,
                    0,
                ))
                .unwrap(),
        )
        .unwrap();
    let beside = on_ground(4, further);
    let split = town.split(1);
    let toward = BTreeMap::new();
    let planning = RefCell::new(Planning::default());
    let makes = RefCell::new(Makes::default());
    let sight = Sight {
        bodies: Arc::new(BTreeMap::from([below, on, outside, beside])),
        carrying: Arc::new(BTreeSet::new()),
        tree: split.shared.tree,
        split: Some(RefCell::new(split)),
        builds: Arc::new(
            [below.0, on.0, outside.0, beside.0]
                .into_iter()
                .map(|b| (b, Build::STANDARD))
                .collect(),
        ),
        kind: Name::new("souls:body").unwrap(),
        kinds: &kinds,
        closed: closed_of(&kinds),
        toward: &toward,
        asked: RefCell::new(BTreeMap::new()),
        context: BTreeMap::new(),
        walks: BTreeMap::new(),
        sit_walks: BTreeMap::new(),
        approaches: Default::default(),
        swing_sets: Default::default(),
        goals: BTreeSet::new(),
        over: BTreeSet::new(),
        by_place: BTreeMap::new(),
        walk_moves: BTreeMap::new(),
        planning: &planning,
        makes: &makes,
        near: BTreeMap::new(),
        marks: BTreeMap::new(),
        now: 0,
        map: Arc::new(Versions::default()),
    };
    let at_point = |body: Id, thing: Id, p: &str| {
        sight
            .distance(body, &Effector::Held, None, thing, &Name::new(p).unwrap())
            .expect("measured")
    };
    let d = |body: Id, thing: Id| at_point(body, thing, "p");
    let reach = 600_000;
    assert!(
        d(below.0, r1) > reach,
        "above, through the ceiling: {}",
        d(below.0, r1)
    );
    assert!(
        d(on.0, r0) > reach,
        "below, through the floor: {}",
        d(on.0, r0)
    );
    assert_eq!(d(on.0, r1), 0, "on its own floor");
    assert_eq!(d(below.0, r0), 0, "on its own floor");
    let (high, low) = (
        at_point(outside.0, building, "high"),
        at_point(outside.0, building, "low"),
    );
    assert!(high > reach, "4 m straight overhead: {high}");
    assert_eq!(low, 0, "1 m up, straight overhead");
    // #5063: what a look or a point beyond its reach may be made at from afar, from the body's own floor only: a room
    // of its storey, not one a storey up or a Soul there; from the open ground beside the building, the building but
    // not a room inside it, behind its walls.
    assert!(sight.seen(below.0, r0), "a room of its own storey");
    assert!(!sight.seen(below.0, r1), "a room a storey up");
    assert!(!sight.seen(below.0, on.0), "a Soul a storey up");
    assert!(sight.seen(on.0, r1), "upstairs, its own storey's room");
    assert!(
        sight.seen(outside.0, building),
        "the building, from the ground beside it"
    );
    assert!(
        !sight.seen(outside.0, r0),
        "a room behind the building's walls"
    );
    assert!(sight.seen(outside.0, beside.0), "a Soul on the open ground");
    assert!(
        !sight.seen(outside.0, below.0),
        "a Soul inside, from outside"
    );
    assert!(
        !sight.seen(below.0, outside.0),
        "a Soul outside, from inside"
    );
}

/// #8300: an outer door between the open ground and a building's ground floor swings through a Soul on either side of
/// it, whichever side opens it, and never through one a storey up. The synthetic world's front door (1.5 m, between the
/// ground and the first room) given a leaf hinged at its west end: opening it inward, a Soul inside on the ground floor
/// in the leaf's way is held for an opener outside on the ground; opening it outward, a Soul outside in its way is held
/// for an opener inside; the Soul straight above the one inside, on the upper floor, is held by neither.
#[test]
fn i8300_an_outer_door_swings_through_a_soul_on_either_floor_and_none_a_storey_up() {
    let generated = testworld::generate(1, 0).expect("the synthetic world");
    let imported = import_eden::load(&generated.text).expect("the imported world");
    let ground = imported.nodes["ground"];
    let (floor0, floor1) = (
        imported.nodes["building/floor-0"],
        imported.nodes["building/floor-1"],
    );
    let (building, door) = (
        imported.nodes["building"],
        imported.nodes["door-building-front"],
    );
    let (r0, r1) = (
        imported.nodes["building/r0a"],
        imported.nodes["building/r1a"],
    );
    let header = import_eden::header(imported.nodes["world"], &imported.rules).unwrap();
    let mut town =
        Town::new(imported.tree, ground, Doors::new(header, imported.rules, 0)).expect("the town");
    let placed = |town: &Town, id: Id| {
        town.tree
            .node(town.tree.handle(id).unwrap())
            .unwrap()
            .place()
            .unwrap()
    };
    let kind = plain(
        town.tree
            .node(town.tree.handle(door).unwrap())
            .unwrap()
            .kind(),
    )
    .to_owned();
    let (y0, y1) = (placed(&town, r0).position.y, placed(&town, r1).position.y);
    let place = placed(&town, building);
    // The door in the building's frame: its middle in the front wall, 5 m west of the building's middle; its hinge
    // 0.75 m west of that. In front of it (-z) is the open ground; behind it (+z) the first room.
    let (dx, dz) = (-5_000_000, -6_000_000);
    let on_ground = |x: i64, z: i64| {
        place
            .position
            .plus(place.orientation.rotate(Vec3::new(x, 0, z)).unwrap())
            .unwrap()
    };
    let soul = |town: &Town, n: u64, floor: Id, at: Vec3| {
        let id = Id::new(Scope([0xca; 16]), n).unwrap();
        let frame = Frame {
            node: floor,
            slot: None,
        };
        let b = town.surfaces[&floor]
            .place(id, frame, at, Quat::IDENTITY)
            .unwrap();
        (id, b)
    };
    // 0.6 m along the wall from the hinge and 0.6 m into the room; 0.6 m out from the hinge onto the ground; straight
    // above the one inside, upstairs; and 1 m before the door's middle outside, and 1 m behind it inside, clear of both
    // swings' edges by more than a body.
    let inside = soul(&town, 1, floor0, Vec3::new(dx - 150_000, y0, dz + 600_000));
    let upstairs = soul(&town, 2, floor1, Vec3::new(dx - 150_000, y1, dz + 600_000));
    let outside = soul(&town, 3, ground, on_ground(dx - 150_000, dz - 600_000));
    let opener_out = soul(&town, 4, ground, on_ground(dx + 1_600_000, dz - 1_000_000));
    let opener_in = soul(
        &town,
        5,
        floor0,
        Vec3::new(dx + 1_600_000, y0, dz + 1_000_000),
    );
    let all = [inside, upstairs, outside, opener_out, opener_in];
    let toward = BTreeMap::new();
    let planning = RefCell::new(Planning::default());
    let makes = RefCell::new(Makes::default());
    let mut held = |turn: i64, opener: Id| -> Vec<Id> {
        let entry = replica::rules::json::parse(&format!(
            r#"{{"kind":"t:door","state":{{"open":{{"n":6,"type":"bool","default":false}}}},
            "geometry":{{"bounds_mm":[1500,2100,100],"parts":{{"leaf":{{"field":"open","axis":"y",
              "pivot_mm":[-750,0,0],"edge_mm":[740,0,0],"turn_mdeg":{{"true":{turn},"false":0}}}}}}}}}}"#
        ))
        .unwrap();
        let kinds = Json::Obj(vec![(kind.clone(), entry)]);
        let split = town.split(1);
        let sight = Sight {
            bodies: Arc::new(all.into_iter().collect()),
            carrying: Arc::new(BTreeSet::new()),
            tree: split.shared.tree,
            split: Some(RefCell::new(split)),
            builds: Arc::new(all.iter().map(|b| (b.0, Build::STANDARD)).collect()),
            kind: Name::new("souls:body").unwrap(),
            kinds: &kinds,
            closed: closed_of(&kinds),
            toward: &toward,
            asked: RefCell::new(BTreeMap::new()),
            context: BTreeMap::new(),
            walks: BTreeMap::new(),
            sit_walks: BTreeMap::new(),
            approaches: Default::default(),
            swing_sets: Default::default(),
            goals: BTreeSet::new(),
            over: BTreeSet::new(),
            by_place: BTreeMap::new(),
            walk_moves: BTreeMap::new(),
            planning: &planning,
            makes: &makes,
            near: BTreeMap::new(),
            marks: BTreeMap::new(),
            now: 0,
            map: Arc::new(Versions::default()),
        };
        sight
            .in_swing(opener, door, &[(6, replica::encode::Value::Uint(1))])
            .into_iter()
            .map(|(b, _)| b)
            .collect()
    };
    // -90 degrees turns the leaf from +x onto +z: into the room.
    let inward = held(-90_000, opener_out.0);
    println!("#8300 opened inward from outside, held: {inward:?}");
    assert_eq!(
        inward,
        vec![inside.0],
        "the Soul inside, from outside; none upstairs"
    );
    let outward = held(90_000, opener_in.0);
    println!("#8300 opened outward from inside, held: {outward:?}");
    assert_eq!(
        outward,
        vec![outside.0],
        "the Soul outside, from inside; none upstairs"
    );
}

/// #8354: a Soul in the swing of a door in a wall, asked to open it, is sent to a place clear of the swing that it can
/// stand on and walk to: on its own side of the wall, never in the wall or the room's far side of it. Before, the
/// places round the handle were only checked against the swing, and the nearest was in the wall.
#[test]
fn i8354_the_place_clear_of_a_walled_doors_swing_has_room_and_is_reached() {
    // The town twice: one split for the sight, one to stand a probe in.
    let made = || {
        let generated = testworld::generate(1, 0).expect("the synthetic world");
        let imported = import_eden::load(&generated.text).expect("the imported world");
        let ground = imported.nodes["ground"];
        let header = import_eden::header(imported.nodes["world"], &imported.rules).unwrap();
        let town = Town::new(imported.tree, ground, Doors::new(header, imported.rules, 0))
            .expect("the town");
        (town, imported.nodes)
    };
    let (mut town, nodes) = made();
    let (probing, _) = made();
    let floor0 = nodes["building/floor-0"];
    let door = nodes["door-building-front"];
    let r0 = nodes["building/r0a"];
    let node = |id: Id| town.tree.node(town.tree.handle(id).unwrap()).unwrap();
    let kind = plain(node(door).kind()).to_owned();
    let y0 = node(r0).place().unwrap().position.y;
    // The door in the building's frame (as in the #8300 test): its middle 5 m west of the building's, in the front
    // wall at z -6 m, its hinge 0.75 m west of that; the room behind it (+z). The opener stands 0.6 m into the room,
    // 0.15 m west of the middle: in the leaf's swing into the room.
    let (dx, dz) = (-5_000_000, -6_000_000);
    let frame = Frame {
        node: floor0,
        slot: None,
    };
    let opener = Id::new(Scope([0xca; 16]), 1).unwrap();
    let me = town.surfaces[&floor0]
        .place(
            opener,
            frame,
            Vec3::new(dx - 150_000, y0, dz + 600_000),
            Quat::IDENTITY,
        )
        .unwrap();
    let entry = replica::rules::json::parse(
        r#"{"kind":"t:door","state":{"open":{"n":6,"type":"bool","default":false}},
        "geometry":{"bounds_mm":[1500,2100,100],"parts":{"leaf":{"field":"open","axis":"y",
          "pivot_mm":[-750,0,0],"edge_mm":[740,0,0],"turn_mdeg":{"true":-90000,"false":0}}}}}"#,
    )
    .unwrap();
    let kinds = Json::Obj(vec![(kind, entry)]);
    let toward = BTreeMap::new();
    let planning = RefCell::new(Planning::default());
    let makes = RefCell::new(Makes::default());
    let split = town.split(1);
    let sight = Sight {
        bodies: Arc::new(BTreeMap::from([(opener, me)])),
        carrying: Arc::new(BTreeSet::new()),
        tree: split.shared.tree,
        split: Some(RefCell::new(split)),
        builds: Arc::new(BTreeMap::from([(opener, Build::STANDARD)])),
        kind: Name::new("souls:body").unwrap(),
        kinds: &kinds,
        closed: closed_of(&kinds),
        toward: &toward,
        asked: RefCell::new(BTreeMap::new()),
        context: BTreeMap::new(),
        walks: BTreeMap::new(),
        sit_walks: BTreeMap::new(),
        approaches: Default::default(),
        swing_sets: BTreeMap::from([(opener, (door, vec![(6, replica::encode::Value::Uint(1))]))]),
        goals: BTreeSet::new(),
        over: BTreeSet::new(),
        by_place: BTreeMap::new(),
        walk_moves: BTreeMap::new(),
        planning: &planning,
        makes: &makes,
        near: BTreeMap::new(),
        marks: BTreeMap::new(),
        now: 0,
        map: Arc::new(Versions::default()),
    };
    // The handle, just inside the room, 0.6 m east of the middle; the approach aims where the opener stands.
    let at = Vec3::new(dx + 600_000, y0, dz + 100_000);
    let (on, _, q) = sight.clear_of_swing(opener, me.pose.position, floor0, at, Some(door));
    assert_eq!(on, floor0, "on the opener's floor");
    println!("#8354 clear of the walled door's swing: {q:?} (the wall's line z {dz})");
    assert!(
        !sight
            .in_swing(opener, door, &[(6, replica::encode::Value::Uint(1))])
            .is_empty(),
        "the opener starts in the swing"
    );
    let probe = Id::new(Scope([0xca; 16]), 2).unwrap();
    assert!(
        probing.surfaces[&floor0]
            .place(probe, frame, q, Quat::IDENTITY)
            .is_ok(),
        "the place has room to stand: {q:?}"
    );
    assert!(
        q.z > dz + 300_000,
        "on the opener's side of the wall, clear of it by a body: {q:?}"
    );
}

/// #8563: the synthetic world with its building's front door written at the world's top (as Eden places its outer
/// doors, `parent: null`), moved `out` µm out of its wall.
fn root_door_world(out: i64) -> import_eden::Import {
    let generated = testworld::generate(1, 0).expect("the synthetic world");
    // The front door's place in the world, read from the world as generated: its pose under the building, turned by
    // the building's yaw, then the same door written at the world's top.
    let first = import_eden::load(&generated.text).expect("the imported world");
    let t = &first.tree;
    // Moved out of its wall, off the building's floor (a thing at the top over a floor is imported onto that floor).
    let w = xform_to(
        t,
        t.handle(first.nodes["door-building-front"]).unwrap(),
        t.root(),
    )
    .unwrap()
    .point(Vec3::new(0, 0, -out))
    .unwrap();
    let key = "\"id\":\"door-building-front\",";
    let start = generated.text.find(key).expect("the front door's thing");
    let parent = start
        + generated.text[start..]
            .find("\"parent\":\"building\"")
            .unwrap();
    let pose = parent + generated.text[parent..].find("\"pose\":[").unwrap() + "\"pose\":[".len();
    let end = pose + generated.text[pose..].find(']').unwrap();
    let yaw: i64 = generated.text[pose..end]
        .rsplit(',')
        .next()
        .unwrap()
        .parse()
        .unwrap();
    let at_top = format!(
        "\"parent\":null,\"pose\":[{},{},{},{}",
        w.x / 1000,
        w.y / 1000,
        w.z / 1000,
        yaw + testworld::BUILDING_YAW_MDEG
    );
    let text = format!(
        "{}{at_top}{}",
        &generated.text[..parent],
        &generated.text[end..]
    );
    import_eden::load(&text).expect("the world with its front door at the top")
}

/// #8563 (review): a reach from a building's floor through the tree's root goes only to a point in a doorway or stair
/// joined to that floor. From inside, the door's handle in its doorway is measured; a point of the same thing past the
/// shut wall beside the doorway, within 1.5 m of the building's floors, is not: the hand does not reach through a wall.
#[test]
fn i8563_a_reach_through_the_root_never_goes_through_a_shut_wall() {
    let imported = root_door_world(900_000);
    let ground = imported.nodes["ground"];
    let header = import_eden::header(imported.nodes["world"], &imported.rules).unwrap();
    let mut town =
        Town::new(imported.tree, ground, Doors::new(header, imported.rules, 0)).expect("the town");
    let nodes = imported.nodes;
    let floor0 = nodes["building/floor-0"];
    let door = nodes["door-building-front"];
    let kind = plain(
        town.tree
            .node(town.tree.handle(door).unwrap())
            .unwrap()
            .kind(),
    )
    .to_owned();
    // In the door's frame (the room behind it, +z; its wall 0.9 m in): a body 0.5 m inside the wall, 1.9 m along it.
    let inside =
        crate::swing::into_frame(&town.tree, door, Vec3::new(1_900_000, 0, 1_400_000), floor0)
            .unwrap();
    let body = Id::new(Scope([0xcd; 16]), 1).unwrap();
    let frame = Frame {
        node: floor0,
        slot: None,
    };
    let me = town.surfaces[&floor0]
        .place(body, frame, inside, Quat::IDENTITY)
        .expect("a place inside, by the wall");
    // Points only, no box: the handle in the doorway, and a point 1.9 m along, just past the wall's outer face.
    let entry = replica::rules::json::parse(
        r#"{"kind":"t:door","points":{"handle":{"at_mm":[600,1000,-100]},"past_wall":{"at_mm":[1900,1000,700]}}}"#,
    )
    .unwrap();
    let kinds = Json::Obj(vec![(kind, entry)]);
    let toward = BTreeMap::new();
    let planning = RefCell::new(Planning::default());
    let makes = RefCell::new(Makes::default());
    let split = town.split(1);
    let sight = Sight {
        bodies: Arc::new(BTreeMap::from([(body, me)])),
        carrying: Arc::new(BTreeSet::new()),
        tree: split.shared.tree,
        split: Some(RefCell::new(split)),
        builds: Arc::new(BTreeMap::from([(body, Build::STANDARD)])),
        kind: Name::new("souls:body").unwrap(),
        kinds: &kinds,
        closed: closed_of(&kinds),
        toward: &toward,
        asked: RefCell::new(BTreeMap::new()),
        context: BTreeMap::new(),
        walks: BTreeMap::new(),
        sit_walks: BTreeMap::new(),
        approaches: Default::default(),
        swing_sets: BTreeMap::new(),
        goals: BTreeSet::new(),
        over: BTreeSet::new(),
        by_place: BTreeMap::new(),
        walk_moves: BTreeMap::new(),
        planning: &planning,
        makes: &makes,
        near: BTreeMap::new(),
        marks: BTreeMap::new(),
        now: 0,
        map: Arc::new(Versions::default()),
    };
    let past = crate::swing::into_frame(sight.tree, door, Vec3::new(1_900_000, 0, 700_000), floor0)
        .unwrap();
    assert!(
        sight
            .through_root(door, Vec3::new(1_900_000, 1_000_000, 700_000), floor0)
            .is_some(),
        "the point past the wall lies within 1.5 m of the building's floors: {past:?}"
    );
    let name = |n: &str| Name::new(n).unwrap();
    let handle = sight.to_thing(body, floor0, inside, door, &name("handle"));
    let wall = sight.to_thing(body, floor0, inside, door, &name("past_wall"));
    println!("#8563 from inside: the handle {handle:?}, the point past the wall {wall:?}");
    assert!(
        handle.is_some(),
        "the handle in the doorway is measured from inside"
    );
    assert_eq!(
        wall, None,
        "a point past the shut wall is not reached from inside"
    );
}

/// #8563: a door at the world's top (as Eden places its outer doors, `parent: null`), standing 0.9 m out of its wall
/// past the building's floor (Eden's library and café doors lie about 1 m past theirs), its point on the open ground in
/// its own doorway, its leaf swinging out over the ground, the opener outside in the swing. The point is no place
/// [`View::stand_reached`] allows (it is in the doorway's passage) and is one the door's own walk may end at; the
/// leaf's sweep is measured from the building's floor through the tree's root (before, a door under the open ground
/// was never carried onto the building's floor, so a body inside was never found in its swing); and the approach's
/// aim is a place clear of the swing, on the floor it lies on, that the opener can stand on and reach, within a hand
/// of the point. On Eden every clear place on the ground there is in the doorway's passage, which this world does not
/// reproduce; `c25_doors_from_either_side` covers that on Eden itself.
#[test]
fn i8563_a_door_at_the_root_with_its_point_in_its_doorway_is_approached_clear_of_its_swing() {
    const OUT: i64 = 900_000;
    let imported = root_door_world(OUT);
    let ground = imported.nodes["ground"];
    let header = import_eden::header(imported.nodes["world"], &imported.rules).unwrap();
    let mut town =
        Town::new(imported.tree, ground, Doors::new(header, imported.rules, 0)).expect("the town");
    let nodes = imported.nodes;
    let floor0 = nodes["building/floor-0"];
    let door = nodes["door-building-front"];
    let node = |id: Id| town.tree.node(town.tree.handle(id).unwrap()).unwrap();
    // A thing at the world's top is imported under the open ground, not in its building's subtree.
    assert_eq!(
        node(door).parent(),
        Some(ground),
        "the door at the world's top"
    );
    let kind = plain(node(door).kind()).to_owned();
    // The door's frame (as in the #8300 and #8354 tests): its hinge 0.75 m to -x, the room behind it (+z). Its point,
    // the handle, 0.6 m along the leaf and 0.1 m out of the room, on the ground in the doorway; the leaf turns out
    // over the ground. The opener stands outside, 0.6 m out from the wall: in the swing.
    let into = |p: Vec3, to: Id| crate::swing::into_frame(&town.tree, door, p, to).unwrap();
    let handle = into(Vec3::new(600_000, 0, -100_000), ground);
    let stand = into(Vec3::new(-150_000, 0, -600_000), ground);
    const _: () = assert!(OUT < 1_000_000);
    let opener = Id::new(Scope([0xcc; 16]), 1).unwrap();
    let frame = Frame {
        node: ground,
        slot: None,
    };
    let me = town.surfaces[&ground]
        .place(opener, frame, stand, Quat::IDENTITY)
        .unwrap();
    let entry = replica::rules::json::parse(
        r#"{"kind":"t:door","state":{"open":{"n":6,"type":"bool","default":false}},
        "geometry":{"bounds_mm":[1500,2100,100],"parts":{"leaf":{"field":"open","axis":"y",
          "pivot_mm":[-750,0,0],"edge_mm":[740,0,0],"turn_mdeg":{"true":90000,"false":0}}}}}"#,
    )
    .unwrap();
    let kinds = Json::Obj(vec![(kind, entry)]);
    let toward = BTreeMap::new();
    let planning = RefCell::new(Planning::default());
    let makes = RefCell::new(Makes::default());
    let split = town.split(1);
    let open = vec![(6, replica::encode::Value::Uint(1))];
    let sight = Sight {
        bodies: Arc::new(BTreeMap::from([(opener, me)])),
        carrying: Arc::new(BTreeSet::new()),
        tree: split.shared.tree,
        split: Some(RefCell::new(split)),
        builds: Arc::new(BTreeMap::from([(opener, Build::STANDARD)])),
        kind: Name::new("souls:body").unwrap(),
        kinds: &kinds,
        closed: closed_of(&kinds),
        toward: &toward,
        asked: RefCell::new(BTreeMap::new()),
        context: BTreeMap::new(),
        walks: BTreeMap::new(),
        sit_walks: BTreeMap::new(),
        approaches: Default::default(),
        swing_sets: BTreeMap::from([(opener, (door, open.clone()))]),
        goals: BTreeSet::new(),
        over: BTreeSet::new(),
        by_place: BTreeMap::new(),
        walk_moves: BTreeMap::new(),
        planning: &planning,
        makes: &makes,
        near: BTreeMap::new(),
        marks: BTreeMap::new(),
        now: 0,
        map: Arc::new(Versions::default()),
    };
    let in_doorway = sight
        .with_view(opener, |v| {
            v.stand_reached(ground, handle, (ground, stand)).is_none()
                && v.stand_reached_at_door(ground, handle, (ground, stand), Some(door))
                    .is_some()
        })
        .unwrap();
    assert!(
        in_doorway,
        "the point is on the ground in the door's own doorway: {handle:?}"
    );
    assert!(
        !sight.in_swing(opener, door, &open).is_empty(),
        "the opener starts in the swing"
    );
    let found = sight.sweeps_of(door, &open).unwrap();
    let clear = sight.radius_of(opener) + skills::route::AT_GOAL;
    assert!(
        !sight
            .sweeps_onto(opener, door, floor0, (&found.0, found.1))
            .is_empty(),
        "the swing of a door at the top is measured from the building's floor"
    );
    let (floor, at, aim) = sight.clear_of_swing(opener, stand, ground, handle, Some(door));
    println!(
        "#8563 the approach on {floor:?} (the ground {ground:?}): the point {at:?}, the aim {aim:?}"
    );
    assert!(
        sight
            .sweeps_onto(opener, door, floor, (&found.0, found.1))
            .iter()
            .all(|(s, _)| !s.holds([aim.x, aim.z], clear)),
        "the aim is clear of the swing: {aim:?}"
    );
    let reached = sight
        .with_view(opener, |v| {
            v.stand_reached_at_door(floor, aim, (ground, stand), Some(door))
                .is_some()
        })
        .unwrap();
    assert!(
        reached,
        "the aim is a place the opener stands on and walks to: {aim:?}"
    );
    // The farthest ring round the point ([`SWING_RINGS_MM`]), and a millimetre's rounding.
    let hand = SWING_RINGS_MM[2] * 1000 + 1000;
    let (a, p) = (
        into_ground(&sight, floor, aim),
        into_ground(&sight, floor, at),
    );
    assert!(
        (i128::from(a.x - p.x).pow(2) + i128::from(a.z - p.z).pow(2)) <= i128::from(hand).pow(2),
        "the aim within a hand of the point: {a:?} {p:?}"
    );
}

/// Point `p` of `floor`'s frame in the ground's.
fn into_ground(sight: &Sight<'_>, floor: Id, p: Vec3) -> Vec3 {
    let ground = sight
        .with_view(sight.bodies.keys().next().copied().unwrap(), |v| v.ground())
        .unwrap();
    crate::swing::into_frame(sight.tree, floor, p, ground).unwrap()
}

/// #4330, #4339: a move at a thing argument names that thing for viewers, unless it is in a closed container: the
/// record is seen by everyone, so a hidden thing's id stays out of it (the record keeps the form's own node).
#[test]
fn an_aimed_move_names_a_visible_thing_and_never_a_hidden_one() {
    let generated = testworld::generate(1, 0).expect("the synthetic world");
    let imported = import_eden::load(&generated.text).expect("the imported world");
    let (building, room) = (imported.nodes["building"], imported.nodes["building/r1a"]);
    let tree = &imported.tree;
    let b = tree.node(tree.handle(building).unwrap()).unwrap();
    let closed = Json::Obj(vec![(
        "closed".into(),
        Json::Obj(vec![(
            "audience".into(),
            Json::Obj(vec![("rule".into(), Json::Str("owner".into()))]),
        )]),
    )]);
    let open = Json::Obj(Vec::new());
    let (me, you) = (
        Id::new(Scope([0xca; 16]), 1).unwrap(),
        Id::new(Scope([0xca; 16]), 2).unwrap(),
    );
    let toward = BTreeMap::from([(me, room), (you, building)]);
    let planning = RefCell::new(Planning::default());
    let makes = RefCell::new(Makes::default());
    let aimed = |entry: &Json, body: Id, point: &str| {
        let kinds = Json::Obj(vec![(plain(b.kind()).to_owned(), entry.clone())]);
        Sight {
            bodies: Arc::new(BTreeMap::new()),
            carrying: Arc::new(BTreeSet::new()),
            tree,
            split: None,
            builds: Arc::new(BTreeMap::new()),
            kind: Name::new("souls:body").unwrap(),
            kinds: &kinds,
            closed: closed_of(&kinds),
            toward: &toward,
            asked: RefCell::new(BTreeMap::new()),
            context: BTreeMap::new(),
            walks: BTreeMap::new(),
            approaches: Default::default(),
            swing_sets: Default::default(),
            sit_walks: BTreeMap::new(),
            goals: BTreeSet::new(),
            over: BTreeSet::new(),
            by_place: BTreeMap::new(),
            walk_moves: BTreeMap::new(),
            planning: &planning,
            makes: &makes,
            near: BTreeMap::new(),
            marks: BTreeMap::new(),
            now: 0,
            map: Arc::new(Versions::default()),
        }
        .aimed(body, &Name::new(point).unwrap())
    };
    assert_eq!(
        aimed(&open, me, AT_ARG),
        Some(room),
        "a visible thing is named"
    );
    assert_eq!(
        aimed(&closed, you, AT_ARG),
        Some(building),
        "the closed container itself is seen"
    );
    assert_eq!(
        aimed(&closed, me, AT_ARG),
        None,
        "a thing in a closed container is not named"
    );
    assert_eq!(
        aimed(&open, me, AT_SELF),
        None,
        "a move at the body itself names nothing else"
    );
}

fn content_entry(path: &str) -> Json {
    let path = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../../content/kinds")
        .join(format!("{path}.json"));
    replica::rules::json::parse(&std::fs::read_to_string(path).unwrap()).unwrap()
}

/// 0.135 E13: a body in a slot of a thing reaches from its seat to the thing's named point, wherever the thing is
/// placed and however it is turned. Content's motorboat and narrowboat, placed far from the origin: the helm reaches
/// the key and the other seats do not, the stern reaches the hatch and the berth and the galley do not, and the
/// answers are the same at two places. Before, a seated body was measured from its seat's frame at zero, which gave
/// the thing's distance from the origin for every seat and every point.
#[test]
fn e13_a_seated_body_reaches_from_its_seat_wherever_the_thing_is() {
    let generated = testworld::generate(1, 0).expect("the synthetic world");
    let imported = import_eden::load(&generated.text).expect("the imported world");
    let tree = &imported.tree;
    let node = |id: Id| tree.node(tree.handle(id).unwrap()).unwrap();
    // Three things away from the origin, each read as a vehicle: the building (60 m west, turned 33°) and the ring
    // (75 m east) as motorboats, a room upstairs in the building as a narrowboat.
    let (west, east, room) = (
        imported.nodes["building"],
        imported.nodes["ring"],
        imported.nodes["building/r1a"],
    );
    for id in [west, east, room] {
        let at = world_at(tree, id).expect("placed");
        assert!(
            at.x.abs().max(at.z.abs()) > 50_000_000,
            "far from the origin: {at:?}"
        );
    }
    let (motorboat, narrowboat) = (
        content_entry("vehicles/motorboat"),
        content_entry("vehicles/narrowboat"),
    );
    let kinds = Json::Obj(vec![
        (plain(node(west).kind()).to_owned(), motorboat.clone()),
        (plain(node(east).kind()).to_owned(), motorboat.clone()),
        (plain(node(room).kind()).to_owned(), narrowboat.clone()),
    ]);
    let slot_of = |entry: &Json, slot: &str| {
        let slots = entry.get("slots").unwrap().obj().unwrap();
        1 + slots.iter().position(|(k, _)| k == slot).unwrap() as u64
    };
    let mut bodies = BTreeMap::new();
    let mut riders = Vec::new();
    let mut ride = |thing: Id, entry: &Json, slot: &'static str, point: &'static str| {
        let id = Id::new(Scope([0xcb; 16]), riders.len() as u64 + 1).unwrap();
        let pose = replica::pose::Pose {
            frame: Frame {
                node: thing,
                slot: Some(slot_of(entry, slot)),
            },
            position: Vec3::ZERO,
            orientation: Quat::IDENTITY,
            support: replica::pose::Support::Slot,
        };
        let body = Moved {
            height_mm: replica::kinds::sizes::Build::STANDARD.height_mm,
            id,
            pose,
            linear: Vec3::ZERO,
            piece: 0,
            tri: 0,
        };
        bodies.insert(id, body);
        riders.push((id, thing, slot, point));
    };
    for thing in [west, east] {
        for slot in ["helm", "front", "back_left", "back_right"] {
            ride(thing, &motorboat, slot, "key");
        }
    }
    for slot in ["stern", "berth", "galley"] {
        ride(room, &narrowboat, slot, "hatch");
    }
    let toward = BTreeMap::new();
    let planning = RefCell::new(Planning::default());
    let makes = RefCell::new(Makes::default());
    let sight = Sight {
        bodies: Arc::new(bodies.clone()),
        carrying: Arc::new(BTreeSet::new()),
        tree,
        split: None,
        builds: Arc::new(bodies.keys().map(|b| (*b, Build::STANDARD)).collect()),
        kind: Name::new("souls:body").unwrap(),
        kinds: &kinds,
        closed: closed_of(&kinds),
        toward: &toward,
        asked: RefCell::new(BTreeMap::new()),
        context: BTreeMap::new(),
        walks: BTreeMap::new(),
        sit_walks: BTreeMap::new(),
        approaches: Default::default(),
        swing_sets: Default::default(),
        goals: BTreeSet::new(),
        over: BTreeSet::new(),
        by_place: BTreeMap::new(),
        walk_moves: BTreeMap::new(),
        planning: &planning,
        makes: &makes,
        near: BTreeMap::new(),
        marks: BTreeMap::new(),
        now: 0,
        map: Arc::new(Versions::default()),
    };
    // The press move's reach (content/moves/press.json), the move a motorboat's key and a narrowboat's hatch take.
    let reach = 600_000;
    let mut by_seat = BTreeMap::new();
    for &(body, thing, slot, point) in &riders {
        let d = sight
            .distance(
                body,
                &Effector::Held,
                None,
                thing,
                &Name::new(point).unwrap(),
            )
            .expect("measured");
        println!("E13: seated in {slot}, {d} µm from {point}");
        assert_eq!(
            d <= reach,
            matches!(slot, "helm" | "stern"),
            "{slot} to {point}: {d} µm"
        );
        // The same seat of the same kind gives the same answer wherever the thing is.
        if let Some(was) = by_seat.insert(slot, d) {
            assert_eq!(was, d, "{slot}: the same from another place");
        }
    }
    // 0.135 E20: a steer is at the thing's control point (the motorboat's wheel, the narrowboat's tiller), so the seat
    // decides: the helm and the seat beside it reach the wheel, the back seats do not; only the stern reaches the
    // tiller, not the berth or the galley 7 m off. The steer move's reach (content/moves/steer.json).
    for &(body, thing, slot, point) in &riders {
        let control = if point == "key" { "wheel" } else { "tiller" };
        let d = sight
            .distance(
                body,
                &Effector::Held,
                None,
                thing,
                &Name::new(control).unwrap(),
            )
            .expect("measured");
        println!("E20: seated in {slot}, {d} µm from the {control}");
        assert_eq!(
            d <= reach,
            matches!(slot, "helm" | "front" | "stern"),
            "{slot} to the {control}: {d} µm"
        );
    }
}

/// 0.135 E21: reach to and from a seated, lying or riding Soul is measured from where its body is, its seat's place
/// in the world, not its slot frame's zero. The building (60 m west, turned 33°) read as a long bench: a Soul on its
/// end seat, 1.5 m beyond the east wall and 9.5 m from the bench's origin, is in reach of a Soul standing 0.4 m from
/// that seat, both ways, and out of reach of one standing 2 m from it; a walk to it is planned to its seat. The ring
/// (75 m east) read as content's motorboat: its riders are a seat apart, the helm 0.7 m from the front seat and 1.3 m
/// from the back left, both beyond a press's 0.6 m. Before, every seated body was at its frame's zero: the riders 0
/// apart, the bench's Soul at the building's origin.
#[test]
fn e21_reach_to_a_seated_body_is_from_its_seat() {
    let generated = testworld::generate(1, 0).expect("the synthetic world");
    let imported = import_eden::load(&generated.text).expect("the imported world");
    let ground = imported.nodes["ground"];
    let (bench, boat) = (imported.nodes["building"], imported.nodes["ring"]);
    let header = import_eden::header(imported.nodes["world"], &imported.rules).unwrap();
    let mut town =
        Town::new(imported.tree, ground, Doors::new(header, imported.rules, 0)).expect("the town");
    let node = |id: Id| town.tree.node(town.tree.handle(id).unwrap()).unwrap();
    let end_x = testworld::BUILDING_LENGTH / 2 + 1_500;
    let bench_entry = replica::rules::json::parse(&format!(
        r#"{{"slots":{{"middle":{{"admits":"body","at_mm":[0,450,0]}},"end":{{"admits":"body","at_mm":[{end_x},450,0]}}}}}}"#
    ))
    .unwrap();
    let motorboat = content_entry("vehicles/motorboat");
    let kinds = Json::Obj(vec![
        (plain(node(bench).kind()).to_owned(), bench_entry),
        (plain(node(boat).kind()).to_owned(), motorboat.clone()),
    ]);
    let slot_of = |entry: &Json, slot: &str| {
        let slots = entry.get("slots").unwrap().obj().unwrap();
        1 + slots.iter().position(|(k, _)| k == slot).unwrap() as u64
    };
    let id = |n: u64| Id::new(Scope([0xcd; 16]), n).unwrap();
    let seated = |n: u64, thing: Id, slot: u64| Moved {
        height_mm: replica::kinds::sizes::Build::STANDARD.height_mm,
        id: id(n),
        pose: replica::pose::Pose {
            frame: Frame {
                node: thing,
                slot: Some(slot),
            },
            position: Vec3::ZERO,
            orientation: Quat::IDENTITY,
            support: replica::pose::Support::Slot,
        },
        linear: Vec3::ZERO,
        piece: 0,
        tri: 0,
    };
    // On the open ground beside the bench's end seat: a point of the bench's frame carried out.
    let place = node(bench).place().unwrap();
    let out = |x: i64, z: i64| {
        place
            .position
            .plus(
                place
                    .orientation
                    .rotate(Vec3::new(x * 1000, 0, z * 1000))
                    .unwrap(),
            )
            .unwrap()
    };
    let standing = |n: u64, at: Vec3| {
        let frame = Frame {
            node: ground,
            slot: None,
        };
        town.surfaces[&ground]
            .place(id(n), frame, at, Quat::IDENTITY)
            .unwrap()
    };
    let (near, far) = (standing(2, out(end_x, 400)), standing(3, out(end_x, 2_000)));
    let bodies = BTreeMap::from([
        (id(1), seated(1, bench, 2)),
        (id(2), near),
        (id(3), far),
        (id(4), seated(4, boat, slot_of(&motorboat, "helm"))),
        (id(5), seated(5, boat, slot_of(&motorboat, "front"))),
        (id(6), seated(6, boat, slot_of(&motorboat, "back_left"))),
    ]);
    let split = town.split(1);
    let toward = BTreeMap::new();
    let planning = RefCell::new(Planning::default());
    let makes = RefCell::new(Makes::default());
    let sight = Sight {
        bodies: Arc::new(bodies.clone()),
        carrying: Arc::new(BTreeSet::new()),
        tree: split.shared.tree,
        split: Some(RefCell::new(split)),
        builds: Arc::new(bodies.keys().map(|b| (*b, Build::STANDARD)).collect()),
        kind: Name::new("souls:body").unwrap(),
        kinds: &kinds,
        closed: closed_of(&kinds),
        toward: &toward,
        asked: RefCell::new(BTreeMap::new()),
        context: BTreeMap::new(),
        walks: BTreeMap::new(),
        sit_walks: BTreeMap::new(),
        approaches: Default::default(),
        swing_sets: Default::default(),
        goals: BTreeSet::new(),
        over: BTreeSet::new(),
        by_place: BTreeMap::new(),
        walk_moves: BTreeMap::new(),
        planning: &planning,
        makes: &makes,
        near: BTreeMap::new(),
        marks: BTreeMap::new(),
        now: 0,
        map: Arc::new(Versions::default()),
    };
    let d = |from: u64, to: u64| {
        sight
            .distance(
                id(from),
                &Effector::Held,
                None,
                id(to),
                &Name::new("p").unwrap(),
            )
            .expect("measured")
    };
    let reach = 600_000;
    let about = |got: i64, want: i64| (got - want).abs() <= 10_000;
    let (to_near, from_near, to_far) = (d(2, 1), d(1, 2), d(3, 1));
    println!(
        "E21: the bench's end {to_near} µm from the near Soul, {from_near} back, {to_far} from the far one"
    );
    assert!(
        to_near <= reach && about(to_near, 400_000),
        "near to the seated Soul: {to_near}"
    );
    assert!(
        about(from_near, 400_000),
        "the seated Soul to the near one: {from_near}"
    );
    assert!(
        to_far > reach && about(to_far, 2_000_000),
        "far to the seated Soul: {to_far}"
    );
    let (front, back) = (d(4, 5), d(4, 6));
    println!("E21: the helm {front} µm from the front place, {back} from the back left");
    assert!(
        front > reach && about(front, 700_000),
        "helm to front: {front}"
    );
    assert!(
        back > reach && about(back, 1_300_961),
        "helm to back left: {back}"
    );
    // A walk to the bench's Soul is planned to its seat, in the bench's frame.
    let seen = sight.read(id(1)).expect("read");
    assert_eq!(seen.parent, Some(bench));
    assert_eq!(seen.position, Vec3::new(end_x * 1000, 450_000, 0));
}

/// A harvest's basket keeps its count (`picked`, field 28) for F4's sets: its entry's roles are left out with its
/// forms, as the structure's reader leaves them, so the kind loads. Kept, the loader refused the whole entry, and
/// `eden:pick` and `eden:pick_too` were refused `field-unknown` after their press.
#[test]
fn a_harvests_basket_loads_its_count_with_its_roles_left_out() {
    let path = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../../content/kinds/together/harvest_together.json");
    let entry = replica::rules::json::parse(&std::fs::read_to_string(path).unwrap()).unwrap();
    assert!(entry.get("roles").is_some(), "the entry has roles");
    let kinds = loaded(&Json::object([("eden:harvest_together", entry)]));
    let names = kinds.admits().into_keys().collect::<Vec<_>>();
    assert_eq!(
        names.len(),
        1,
        "the basket's kind loaded: {:?}",
        kinds.refused()
    );
    let def = kinds.get(&names[0]).expect("its kind");
    let picked = def.state.get(&28).expect("field 28");
    println!("loaded {} with field 28 {}", names[0], picked.name.as_str());
    assert!(picked.name.as_str().ends_with("picked"));
}

/// #6822: a closed container's count (a wardrobe's `garments`, field 29, named in its `closed` section with no audience
/// of its own) loads for F4 with the section's audience. Without it the loader refused the whole entry, and the take's
/// fall of the count was refused `field-unknown`.
#[test]
fn i6822_a_closed_containers_count_loads_with_the_sections_audience() {
    let path = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../../content/kinds/storage/wardrobe.json");
    let entry = replica::rules::json::parse(&std::fs::read_to_string(path).unwrap()).unwrap();
    let closed = entry.get("closed").expect("the entry has a closed section");
    let count = closed
        .get("fields")
        .and_then(Json::arr)
        .and_then(|f| f.first())
        .and_then(Json::str)
        .expect("a closed field");
    let field = entry
        .get("state")
        .and_then(|s| s.get(count))
        .expect("its field");
    assert!(
        field.get("audience").is_none(),
        "the field declares no audience"
    );
    let n = match field.get("n") {
        Some(Json::Int(n)) => u64::try_from(*n).unwrap(),
        _ => panic!("its number"),
    };
    let kinds = loaded(&Json::object([("eden:wardrobe", entry.clone())]));
    let names = kinds.admits().into_keys().collect::<Vec<_>>();
    assert_eq!(names.len(), 1, "the kind loaded: {:?}", kinds.refused());
    let def = kinds.get(&names[0]).expect("its kind");
    assert!(def.state.contains_key(&n), "field {n} loaded");
}

/// #8267: every entry under `content/kinds` loads as a kind where the world reads its fields ([`loaded`]), its state
/// fields with it. Before, an entry with a section the kind format does not read (an area a meadow's Souls sit in, a
/// ride's or a vehicle's) was left out whole, without a word: a meadow's `pick` was refused `field-unknown`, its
/// `blooms` not known.
#[test]
fn i8267_every_content_entry_loads_as_a_kind_with_its_fields() {
    let (all, _) = content_kinds();
    let mut left_out = Vec::new();
    for (kind, entry) in all.obj().unwrap() {
        let one = loaded(&Json::object([(kind.as_str(), entry.clone())]));
        let names = one.admits().into_keys().collect::<Vec<_>>();
        let Some(def) = names.first().and_then(|n| one.get(n)) else {
            left_out.push(format!("{kind}: {:?}", one.refused()));
            continue;
        };
        // Each of its amount fields is a field of the kind loaded.
        for (_, f) in entry.get("state").and_then(Json::obj).unwrap_or(&[]) {
            let n = match f.get("n") {
                Some(Json::Int(n)) => u64::try_from(*n).unwrap(),
                _ => continue,
            };
            if f.get("type").and_then(Json::str) == Some("int") && !def.state.contains_key(&n) {
                left_out.push(format!("{kind}: field {n} not loaded"));
            }
        }
    }
    println!(
        "#8267 {} entries, left out: {left_out:#?}",
        all.obj().unwrap().len()
    );
    assert!(left_out.is_empty(), "entries left out: {left_out:#?}");
}

/// #8267: an entry the kind format refuses is named once with the refusal, where it was left out without a word, and
/// the entries beside it load: a world's own entry with a section the format does not read, and one whose field the
/// loader refuses.
#[test]
fn i8267_an_entry_left_out_is_named_with_its_refusal() {
    let entry = |text: &str| replica::rules::json::parse(text).unwrap();
    let count = r#""state": {"left": {"n": 28, "type": "int", "min": 0, "max": 9, "default": 3, "unit": "g", "audience": {"rule": "everyone"}}}"#;
    let (known, left_out) = loaded_and_left_out(&Json::object([
        (
            "x:unread",
            entry(&format!(
                r#"{{"format": "souls-entry/1", "kind": "x:unread", {count}, "tides": {{}}}}"#
            )),
        ),
        (
            "x:sack",
            entry(&format!(
                r#"{{"format": "souls-entry/1", "kind": "x:sack", "owner": "thing", {count}}}"#
            )),
        ),
        (
            "x:ownerless",
            entry(r#"{"format": "souls-entry/1", "kind": "x:ownerless"}"#),
        ),
    ]));
    println!("left out: {left_out:#?}");
    let named: Vec<&str> = left_out.iter().map(|(n, _)| n.as_str()).collect();
    assert_eq!(
        named,
        ["x:unread", "x:ownerless"],
        "one line for each left out"
    );
    assert!(left_out[0].1.contains("tides"), "{}", left_out[0].1);
    assert!(left_out[1].1.contains("kind-owner"), "{}", left_out[1].1);
    assert_eq!(known.admits().len(), 1, "the entry between them loads");
}

/// [`ranked_things`] as #5202 left it: a `here` set read from every node of the tree, each node's place walked to the
/// root on every call. Kept only to show the cells rank the same list.
fn ranked_by_scan(
    tree: &Tree,
    kinds: &Json,
    select: &Json,
    node: Id,
    body: Id,
    body_at: Option<Vec3>,
) -> Result<(Ranked, Option<usize>), ()> {
    let parent = |id: Id| tree.node(tree.handle(id)?)?.parent();
    let here = select.get("in").and_then(Json::str) == Some("here");
    let sets: Vec<Id> = match select.get("in").and_then(Json::str) {
        Some("this") => vec![node],
        // Every node of the tree, narrowed below by reach, building and closed containers.
        Some("here") => Vec::new(),
        Some("parent") => parent(node).into_iter().collect(),
        _ => return Err(()),
    };
    let anchor = match select.get("anchor").and_then(Json::str) {
        Some("me") => world_at(tree, body).or(body_at),
        Some("this") => world_at(tree, node),
        _ => return Err(()),
    };
    let furthest = match select.get("order").and_then(Json::str) {
        Some("nearest") => false,
        Some("furthest") => true,
        _ => return Err(()),
    };
    let rank = match select.get("rank") {
        Some(Json::Int(n)) if *n >= 1 => Some(usize::try_from(*n).map_err(|_| ())?),
        Some(Json::Str(l)) if l == "last" => None,
        _ => return Err(()),
    };
    let kind = select.get("kind").and_then(Json::str);
    let is_body = |id: Id| {
        tree.links_at(id)
            .iter()
            .any(|e| plain(tree.ty(e)) == "souls:body-of")
    };
    let d2 = |a: Vec3, p: Vec3| {
        let d = |u: i64, v: i64| i128::from(u - v) * i128::from(u - v);
        d(a.x, p.x) + d(a.y, p.y) + d(a.z, p.z)
    };
    let reach = i128::from(HERE_REACH_MM * 1_000) * i128::from(HERE_REACH_MM * 1_000);
    let handles: Vec<replica::tree::Handle> = if here {
        let mut all = Vec::new();
        let mut stack = vec![tree.root()];
        while let Some(h) = stack.pop() {
            stack.extend(tree.children(h).unwrap_or(&[]));
            all.push(h);
        }
        all
    } else {
        sets.iter()
            .filter_map(|s| tree.children(tree.handle(*s)?))
            .flatten()
            .copied()
            .collect()
    };
    // Here: never what the body or the act's node stands in, nor a named place or room (#7395).
    let mut holders = std::collections::BTreeSet::new();
    if here {
        // the floor each stands on (its frame: a thing whose slot holds the act's node is no frame and stays) and
        // every node above that frame, to the root
        for from in [body, node] {
            let Ok((frame, _)) = replica::select::standing(tree, from) else {
                continue;
            };
            let mut up = Some(frame);
            for _ in 0..64 {
                let Some(p) = up else { break };
                holders.insert(p);
                up = parent(p);
            }
        }
    }
    let a_thing = |n: &replica::tree::NodeRef<'_>| {
        !here || (!holders.contains(&n.id()) && replica::arrival::middle(n.fields()).is_none())
    };
    // Here: the same building or ground as the act's node, when both say; never inside a closed container.
    let frame = replica::select::standing(tree, node).ok().map(|f| f.0);
    let same_place = |id: Id| match (frame, replica::select::standing(tree, id)) {
        (Some(f), Ok((g, _))) => f == g,
        _ => true,
    };
    let closed_above = |id: Id| {
        let mut up = parent(id);
        for _ in 0..64 {
            let Some(p) = up else { return false };
            let Some(pn) = tree.node(tree.handle(p).unwrap_or_else(|| tree.root())) else {
                return false;
            };
            if p != node
                && kinds
                    .get(plain(pn.kind()))
                    .and_then(|e| e.get("closed"))
                    .is_some()
            {
                return true;
            }
            up = pn.parent();
        }
        true
    };
    let xz = |a: Vec3, p: Vec3| {
        let d = |u: i64, v: i64| i128::from(u - v) * i128::from(u - v);
        d(a.x, p.x) + d(a.z, p.z)
    };
    let of_kind = |n: &replica::tree::NodeRef<'_>| {
        kind.is_none_or(|k| plain(n.kind()) == k || entry_of(n).split('@').next() == Some(k))
    };
    // Every test is pure, so their order changes only the work. `here` reads every node of the tree: its reach is
    // asked before the frame and container walks, which then run only for the few things near the anchor (an even
    // load at 1,000 Souls held the clock for seconds walking every node's frame, many form starts a tick).
    let mut ranked: Vec<(Option<i128>, Id)> = handles
        .into_iter()
        .filter_map(|h| tree.node(h))
        .filter(|n| n.id() != node && n.id() != body)
        .filter(|n| n.audience() == replica::world_model::Audience::Everyone)
        .filter(|n| of_kind(n) && a_thing(n))
        .filter_map(|n| {
            let p = world_at(tree, n.id());
            if here && anchor.zip(p).is_none_or(|(a, p)| xz(a, p) > reach) {
                return None;
            }
            Some((n, p))
        })
        .filter(|(n, _)| !is_body(n.id()))
        .filter(|(n, _)| !here || (same_place(n.id()) && !closed_above(n.id())))
        .map(|(n, p)| (anchor.zip(p).map(|(a, p)| d2(a, p)), n.id()))
        .collect();
    ranked.sort_by(|(da, a), (db, b)| {
        let by = match (da, db) {
            (Some(x), Some(y)) if furthest => y.cmp(x),
            (Some(x), Some(y)) => x.cmp(y),
            (Some(_), None) => std::cmp::Ordering::Less,
            (None, Some(_)) => std::cmp::Ordering::Greater,
            (None, None) => std::cmp::Ordering::Equal,
        };
        by.then(a.cmp(b))
    });
    Ok((ranked, rank))
}

/// A `here` selector: `anchor` (`me` or `this`), `order`, `rank`, and `kind` when given.
fn here_select(anchor: &str, order: &str, rank: Json, kind: Option<&str>) -> Json {
    let mut o = vec![
        ("of".into(), Json::Str("things".into())),
        ("in".into(), Json::Str("here".into())),
        ("anchor".into(), Json::Str(anchor.into())),
        ("order".into(), Json::Str(order.into())),
        ("rank".into(), rank),
    ];
    if let Some(k) = kind {
        o.push(("kind".into(), Json::Str(k.into())));
    }
    Json::Obj(o)
}

/// For each act node of `nodes`: every `here` selector (anchored on a body 1 m east of the node, on a body with no
/// place, or on the node; nearest and furthest; rank 1 of any kind, and the last of the kind of the nearest other
/// thing) ranks the same list from the cells, held across all the calls as a batch of starts holds them, and read
/// afresh, as from every node of the tree. The number of lists compared and of those not empty.
fn here_same_as_scan(tree: &Tree, kinds: &Json, nodes: &[Id]) -> (usize, usize) {
    let held = OnceLock::new();
    let nobody = Id::new(Scope([0xc9; 16]), 1).unwrap();
    let (mut compared, mut found) = (0, 0);
    for &node in nodes {
        let at = world_at(tree, node);
        let body_at = at.map(|p| Vec3::new(p.x + 1_000_000, p.y, p.z));
        let any = here_select("this", "nearest", Json::Int(1), None);
        let nearest_kind = ranked_by_scan(tree, kinds, &any, node, nobody, body_at)
            .ok()
            .and_then(|(r, _)| r.first().map(|(_, id)| *id))
            .and_then(|id| tree.node(tree.handle(id)?))
            .map(|n| plain(n.kind()).to_owned());
        for (anchor, body_at) in [("me", body_at), ("me", None), ("this", body_at)] {
            for order in ["nearest", "furthest"] {
                for (rank, kind) in [
                    (Json::Int(1), None),
                    (Json::Str("last".into()), nearest_kind.as_deref()),
                ] {
                    let select = here_select(anchor, order, rank, kind);
                    let scan = ranked_by_scan(tree, kinds, &select, node, nobody, body_at);
                    let cells = ranked_things(tree, kinds, &held, &select, node, nobody, body_at);
                    assert_eq!(cells, scan, "{select:?} from {node:?}");
                    let fresh = ranked_things(
                        tree,
                        kinds,
                        &OnceLock::new(),
                        &select,
                        node,
                        nobody,
                        body_at,
                    );
                    assert_eq!(fresh, scan, "{select:?} from {node:?}, read afresh");
                    compared += 1;
                    found += usize::from(scan.is_ok_and(|(r, _)| !r.is_empty()));
                }
            }
        }
    }
    (compared, found)
}

/// Every node of `tree` with a place, in the tree's order.
fn placed(tree: &Tree) -> Vec<Id> {
    let mut out = Vec::new();
    let mut stack = vec![tree.root()];
    while let Some(h) = stack.pop() {
        stack.extend(tree.children(h).unwrap_or(&[]));
        if let Some(n) = tree.node(h)
            && world_at(tree, n.id()).is_some()
        {
            out.push(n.id());
        }
    }
    out
}

/// #5202's follow-up: a `here` selector reads the nodes from the cells around its anchor ([`Here`]), and ranks the
/// same list as from every node of the tree: the synthetic world, from every placed node.
#[test]
fn a_here_selector_ranks_the_same_from_the_cells_as_from_every_node() {
    let generated = testworld::generate(1, 0).expect("the synthetic world");
    let imported = import_eden::load(&generated.text).expect("the imported world");
    let nodes = placed(&imported.tree);
    let (compared, found) = here_same_as_scan(&imported.tree, &Json::Null, &nodes);
    println!(
        "{compared} lists compared, {found} not empty, from {} nodes",
        nodes.len()
    );
    // Pinned (#7395): the lists compared and those not empty. The reference scan reads the same rule, so a share
    // proves nothing; these counts move only when the synthetic world or the rule does.
    assert_eq!(
        (compared, found),
        (576, 160),
        "lists compared and not empty"
    );
}

/// The entries under `content/kinds`, by kind, as the world reads them, and as texts for the import.
pub(super) fn content_kinds() -> (Json, Vec<(String, String)>) {
    fn walk(dir: &std::path::Path, out: &mut Vec<(String, Json)>) {
        let mut paths: Vec<_> = std::fs::read_dir(dir)
            .unwrap()
            .filter_map(|e| Some(e.ok()?.path()))
            .collect();
        paths.sort();
        for p in paths {
            if p.is_dir() {
                walk(&p, out);
            } else if p.extension().is_some_and(|x| x == "json") {
                let text = std::fs::read_to_string(&p).unwrap();
                let Ok(v) = replica::rules::json::parse(&text) else {
                    continue;
                };
                if v.get("format").and_then(Json::str) == Some("souls-entry/1")
                    && let Some(kind) = v.get("kind").and_then(Json::str)
                {
                    out.push((kind.to_owned(), v.clone()));
                }
            }
        }
    }
    let mut all = Vec::new();
    let dir = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../../content/kinds");
    walk(&dir, &mut all);
    let texts = all.iter().map(|(k, e)| (k.clone(), e.to_json())).collect();
    (Json::Obj(all), texts)
}

/// [`a_here_selector_ranks_the_same_from_the_cells_as_from_every_node`] on the whole of Eden 2026 (about 11,000
/// nodes) with the world's own entries, from every 40th placed node. Needs the facts file: `$EDEN_FACTS`, else
/// `.local/import-eden/eden-2026.facts.json` (`v2/tools/import-eden/export`).
#[test]
#[ignore = "needs the Eden 2026 facts file"]
fn a_here_selector_ranks_the_same_from_the_cells_on_all_of_eden() {
    let root = format!("{}/../../..", env!("CARGO_MANIFEST_DIR"));
    let path = std::env::var("EDEN_FACTS")
        .unwrap_or_else(|_| format!("{root}/.local/import-eden/eden-2026.facts.json"));
    let facts = std::fs::read_to_string(path).expect("the Eden 2026 facts file");
    let (kinds, texts) = content_kinds();
    let imported = import_eden::load_with(&facts, &texts).expect("Eden imports");
    let all = placed(&imported.tree);
    let nodes: Vec<Id> = all.iter().step_by(40).copied().collect();
    let (compared, found) = here_same_as_scan(&imported.tree, &kinds, &nodes);
    println!(
        "{compared} lists compared, {found} not empty, from {} of {} placed nodes",
        nodes.len(),
        all.len()
    );
    assert!(all.len() > 5_000, "all of Eden: {}", all.len());
    assert!(
        found * 2 >= compared,
        "most lists find something: {found} of {compared}"
    );
}

/// #6520: a run that ended keeps nothing of its places. With no run at the asking cursor any more, the tick drops its
/// ask and a plan already made for it, and an answer that comes back from the checker after the run ended is not kept.
#[test]
fn i6520_an_answer_for_a_run_that_ended_is_dropped_with_its_ask_and_plan() {
    let generated = testworld::generate(1, 0).unwrap();
    let imported = import_eden::load(&generated.text).unwrap();
    let header = import_eden::header(imported.nodes["world"], &imported.rules).unwrap();
    let body = Id::new(Scope([0x73; 16]), 1).unwrap();
    let mut acts = Acts::new(Json::Obj(Vec::new()), Vec::new(), header, body.scope());
    let key = |step| MakeKey {
        body,
        intent: Id::new(Scope([0x74; 16]), 9).unwrap(),
        stage: 0,
        step,
    };
    let pose = replica::pose::Pose {
        frame: Frame {
            node: body,
            slot: None,
        },
        position: Vec3::ZERO,
        orientation: Quat::IDENTITY,
        support: replica::pose::Support::Slot,
    };
    {
        let mut m = acts.makes.borrow_mut();
        m.asked.insert(
            key(1),
            MakeAsked {
                pose,
                kinds: vec![Name::new("test:piece").unwrap()],
                again: false,
                sent: true,
            },
        );
        m.ready.insert(key(2), MakePlan::Places(Vec::new()));
    }
    // The checker's answer for the ended run arrives.
    acts.made(key(1), Err(refusal("setdown.no-room", "late")));
    acts.judge_makes(None);
    let m = acts.makes.borrow();
    assert!(m.asked.is_empty(), "the ask is dropped");
    assert!(
        m.ready.is_empty(),
        "no plan is kept, the late answer's nor the earlier one"
    );
    assert!(m.back.is_empty(), "the answer is taken off the queue");
}

/// #6485: the away rule takes a member out of a thing only where the thing's own leave does more than take links down:
/// the card table's `leave` for a `player`, which hands the turn to the next player. A thing whose leave passes nothing
/// on and takes nothing back (the chess table's, the piano's, the stage's) is left as it was, and a Soul holding no
/// link the leave is for is not taken out.
#[test]
fn an_away_member_leaves_only_where_its_things_own_leave_does_more_than_take_links_down() {
    use skills::form_runner::Effect as E;
    let table = content_entry("games/card_table");
    let held = |t: &[&str]| t.iter().map(|s| (*s).to_owned()).collect::<Vec<_>>();
    let leave = more_than_unlinks(&table, "eden:card_table", &held(&["eden:player"]))
        .expect("the table's leave");
    assert!(
        matches!(&leave[0], E::Unlink { ty, to: Some(r), all: false, .. }
        if ty.as_str() == "eden:turn" && r.as_str() == "eden:player")
    );
    assert!(more_than_unlinks(&table, "eden:card_table", &held(&["eden:turn"])).is_none());
    assert!(more_than_unlinks(&table, "eden:card_table", &held(&[])).is_none());
    for (path, plain_links) in [
        ("games/chess_table", vec!["white", "black"]),
        ("rest/piano", vec!["player"]),
        ("floors/stage", vec!["on_stage"]),
    ] {
        let entry = content_entry(path);
        let kind = entry.get("kind").and_then(Json::str).expect("a kind");
        let links: Vec<String> = plain_links
            .iter()
            .map(|l| replica::audience::link_type(kind, l))
            .collect();
        // It has a form for those links (its leave), and that leave passes nothing on.
        let forms = entry.get("forms").and_then(Json::obj).expect("forms");
        assert!(
            forms.iter().any(|(_, g)| g
                .get("who")
                .and_then(|w| w.get("link"))
                .and_then(Json::str)
                .is_some_and(|w| links.contains(&replica::audience::link_type(kind, w)))),
            "{path}: a form for its links"
        );
        assert!(more_than_unlinks(&entry, kind, &links).is_none(), "{path}");
    }
}

/// #7028: the shared cases' story circle on a committed tree: Soul 51 (body 2) holds the turn (`teller`, link 302) and
/// is a member (link 300); Soul 52 (body 3) is a member (link 301). The Souls' ids, its own Acts, and the link ids.
fn story_circle_held() -> (Tree, Acts, [Id; 2], Id, [Id; 3]) {
    story_circle_with(false)
}

/// [`story_circle_held`], the first body `private` or open.
fn story_circle_with(private: bool) -> (Tree, Acts, [Id; 2], Id, [Id; 3]) {
    use replica::encode::Value;
    use replica::ids::{FIXTURE_SCOPE_A, Hash, Purpose};
    use replica::world_model::{FIXTURE_SCOPE_SOULS, parse_kinds, parse_world};
    let text = std::fs::read_to_string(
        std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("../../..")
            .join("packages/form-rules/cases/kinds/test/story_circle.json"),
    )
    .expect("the cases' story circle");
    let entry = replica::rules::json::parse(&text).expect("JSON");
    let kind = entry
        .get("kind")
        .and_then(Json::str)
        .expect("a kind")
        .to_owned();
    let kinds = parse_kinds(&format!(
        "{{1: \"t28:ground\", 2: \"place\", 11: [\"body\", \"thing\"]}}\n\
         {{1: \"t28:walker\", 2: \"family\", 6: {{1: [\"thing\"], 2: [\"thing\"]}}}}\n\
         {{1: \"{kind}\", 2: \"thing\"}}"
    ))
    .expect("kinds");
    let link = |id: u64, ty: &str, soul: u64| {
        format!(
            "{{1: {id}, 2: \"{kind_ns}:{ty}\", 3: [{soul}, 100], 4: 1, 5: \"everyone\"}}",
            kind_ns = kind.split(':').next().unwrap()
        )
    };
    let marks = match private {
        true => format!(", 6: {{{}: 2}}", replica::who_may::F_ACCESS),
        false => String::new(),
    };
    let world = format!(
        "{{1: [51, 52], 2: {{}}, 3: [{{1: 1, 2: \"t28:ground\"}}, {{1: 2, 2: \"t28:walker\", 3: 1{marks}}}, \
         {{1: 3, 2: \"t28:walker\", 3: 1}}, {{1: 100, 2: \"{kind}\", 3: 1}}], 4: [{}, {}, {}]}}",
        link(300, "member", 51),
        link(301, "member", 52),
        link(302, "teller", 51),
    );
    let (tree, rules) = Tree::load(&parse_world(&kinds, &world).expect("a world")).expect("loads");
    let zone = Id::new(FIXTURE_SCOPE_A, 1).unwrap();
    let pinned: Vec<Value> = rules
        .kinds
        .keys()
        .map(|k| Value::Text(Name::new(k).expect("a name")))
        .collect();
    let bytes = replica::encode::encode(&Value::Map(BTreeMap::from([
        (
            1,
            Value::Bytes(Hash::of(Purpose::Fixture, b"souls/7028-away/1").to_bytes()),
        ),
        (2, Value::Bytes(replica::effects::schema_hash().to_bytes())),
        (3, Value::Bytes(zone.scope().0.to_vec())),
        (4, zone.to_value()),
        (5, Value::Uint(0)),
        (6, Value::Array(pinned)),
        (7, Value::Array(Vec::new())),
    ])))
    .expect("bytes");
    let header = Header::read(&bytes).expect("a header");
    let a = |n| Id::new(FIXTURE_SCOPE_A, n).unwrap();
    let acts = Acts::new(
        Json::object([(kind.as_str(), entry)]),
        Vec::new(),
        header,
        Scope([0x28; 16]),
    );
    let soul = |n| Id::new(FIXTURE_SCOPE_SOULS, n).unwrap();
    (
        tree,
        acts,
        [soul(51), soul(52)],
        a(2),
        [a(300), a(301), a(302)],
    )
}

/// The `souls:member-gone` fields of the first entry of `out`, and every change it writes.
fn member_gone(
    out: &[Effect],
) -> (
    BTreeMap<u64, replica::encode::Value>,
    Vec<replica::effects::Change>,
) {
    let said = out
        .first()
        .and_then(|e| e.events.as_ref())
        .and_then(|es| es.first())
        .expect("an event on the first entry");
    assert_eq!(said.name.as_str(), replica::activity::MEMBER_GONE);
    let changes = out
        .iter()
        .flat_map(|e| match &e.body {
            Body::Changes(c) => c.iter().map(|r| r.change.clone()).collect(),
            _ => Vec::new(),
        })
        .collect();
    (said.fields.clone(), changes)
}

/// #7028: an away holder whose pass the world cannot write (no id left to mint the next holder's link) has the turn
/// taken down, never left with it: `souls:member-gone` says the round is over (field 5 `1`) and why (field 6,
/// `id-counter-exhausted`), and no link is written.
#[test]
fn i7028_an_away_pass_the_world_cannot_mint_takes_the_turn_down_and_names_why() {
    use replica::effects::Change;
    use replica::encode::Value;
    let (tree, mut acts, [s51, _], body, [member, _, teller]) = story_circle_held();
    acts.mint = Minter::at(Scope([0x28; 16]), u64::MAX);
    let out = acts.away_leaves(&tree, s51, body, 0, 1_000);
    let (fields, changes) = member_gone(&out);
    assert_eq!(fields.get(&5), Some(&Value::Uint(1)), "the round is over");
    assert_eq!(
        fields.get(&6),
        Some(&Value::Text(Name::new("id-counter-exhausted").unwrap()))
    );
    assert!(
        changes.contains(&Change::Unlink { link: teller }),
        "the turn is down: {changes:?}"
    );
    assert!(
        changes.contains(&Change::Unlink { link: member }),
        "and it is out"
    );
    assert!(
        !changes.iter().any(|c| matches!(c, Change::Link { .. })),
        "nobody is linked: {changes:?}"
    );
}

/// #9552: who is taken out of a round for being away is named to those there by the rule of a crew's own word: by id, or
/// as "somebody" when its body is private.
#[test]
fn i9552_an_away_member_of_a_round_is_somebody_when_its_body_may_not_be_seen() {
    use replica::encode::Value;
    for private in [false, true] {
        let (tree, mut acts, [s51, _], body, _) = story_circle_with(private);
        let (fields, _) = member_gone(&acts.away_leaves(&tree, s51, body, 0, 1_000));
        let said = [body, s51].map(|id| match private {
            true => Value::Text(Name::new("souls:somebody").unwrap()),
            false => id.to_value(),
        });
        assert_eq!([&fields[&2], &fields[&3]], [&said[0], &said[1]]);
    }
}

/// #7028: a refused write of an away member's leave is asked again shortly (`away.again`), counted; after
/// [`AWAY_TRIES`] refusals the next ask passes nothing on and only takes the turn down (`away-leave-unwritten`), so a
/// turn never stays held while the world is awake. A write that lands forgets the count.
#[test]
fn i7028_a_refused_away_write_is_asked_again_and_after_six_takes_the_turn_down() {
    use replica::effects::Change;
    use replica::encode::Value;
    let (tree, mut acts, [s51, _], body, [_, _, teller]) = story_circle_held();
    let mut away = crate::away::Away::default();
    away.apply(
        &sim::recorder::Input::Presence {
            here: Vec::new(),
            away: vec![s51],
            whole: true,
        },
        0,
    );
    let since = away.since(s51).expect("away");
    let passes = |acts: &mut Acts| {
        let (fields, changes) = member_gone(&acts.away_leaves(&tree, s51, body, since, 1_000));
        changes.iter().any(|c| matches!(c, Change::Link { .. })) && !fields.contains_key(&6)
    };
    let refused = || {
        Err(Refusal {
            name: "test-refused",
            detail: String::new(),
        })
    };
    let mut now = crate::away::GONE_AFTER;
    assert_eq!(away.gone(now), vec![(s51, since)], "gone after the delay");
    for k in 1..=AWAY_TRIES {
        assert!(passes(&mut acts), "try {k} still passes the turn on");
        acts.away_leave_answered(&mut away, s51, since, now, refused());
        let due = away.gone(now + crate::away::AGAIN);
        assert_eq!(due, vec![(s51, since)], "refusal {k}: asked again shortly");
        now += crate::away::AGAIN;
    }
    // Refused six times: nothing is passed on, the turn is only taken down, and the world says why.
    let out = acts.away_leaves(&tree, s51, body, since, now);
    let (fields, changes) = member_gone(&out);
    assert_eq!(fields.get(&5), Some(&Value::Uint(1)));
    assert_eq!(
        fields.get(&6),
        Some(&Value::Text(Name::new("away-leave-unwritten").unwrap()))
    );
    assert!(changes.contains(&Change::Unlink { link: teller }));
    assert!(!changes.iter().any(|c| matches!(c, Change::Link { .. })));
    // Written at last: the count is forgotten, and a later away passes the turn on again.
    acts.away_leave_answered(&mut away, s51, since, now, Ok(()));
    assert!(passes(&mut acts));
}

/// A slot argument that lists its choices (a role's own places, #7036) leaves the world only those to pick, by the
/// entry's slot order; one that lists none leaves every slot.
#[test]
fn a_slot_argument_with_choices_picks_only_among_them() {
    let entry = replica::rules::json::parse(
        r#"{"slots": {"a_1": {}, "a_2": {}, "b_1": {}},
            "forms": {"join": {"takes": {"place": {"type": "slot", "of": ["a_1", "a_2"]}}},
                      "join_any": {"takes": {"place": {"type": "slot"}}}}}"#,
    )
    .unwrap();
    let names = entry.get("slots").and_then(Json::obj).unwrap();
    let take = |f: &str| {
        entry
            .get("forms")
            .and_then(|x| x.get(f))
            .and_then(|x| x.get("takes"))
            .and_then(|x| x.get("place"))
            .unwrap()
    };
    let picks = |f: &str| {
        (1..=4)
            .filter(|s| a_choice(take(f), names, *s))
            .collect::<Vec<u64>>()
    };
    assert_eq!(
        picks("join"),
        vec![1, 2],
        "its own two, never the other's, never a slot past the entry's"
    );
    assert_eq!(
        picks("join_any"),
        vec![1, 2, 3, 4],
        "no choices listed: the world's pick is as before"
    );
}

/// #7196: a thing's place a form selects from its own free slots (the bike rack's `park` stand), left out by the act,
/// is the free one nearest the anchor, by the slot's own point (the stands share one stand point); a stand already
/// holding a bicycle is never given, and with none free there is none. A slot of a body is never a thing's place.
#[test]
fn i7196_a_left_out_things_place_is_the_nearest_free_slot() {
    let entry = content_entry("vehicles/bike_rack");
    let take = entry
        .get("forms")
        .and_then(|f| f.get("park"))
        .and_then(|f| f.get("takes"))
        .and_then(|t| t.get("stand"))
        .unwrap();
    assert!(selects_thing_slot(take), "park's stand is a thing's place");
    let form = |f: &str| entry.get("forms").and_then(|x| x.get(f)).unwrap();
    assert!(
        puts_in_place(form("park"), "bike"),
        "park puts the bicycle in a stand with no take first: it must be held or within reach"
    );
    assert!(
        !puts_in_place(form("take_out"), "bike"),
        "take_out takes it into a hand, walking to it first"
    );
    // Measured across x from 1 m right of the rack: stand_3 (x 800 mm) is nearest, then stand_2, then stand_1.
    let far = |p: [i64; 3]| Some(i128::from(p[0] - 1000).pow(2));
    let none_full = |_: u64| false;
    assert_eq!(
        thing_slot_pick(&entry, take, &none_full, &far).as_deref(),
        Some("stand_3")
    );
    let third_full = |s: u64| s == 3;
    assert_eq!(
        thing_slot_pick(&entry, take, &third_full, &far).as_deref(),
        Some("stand_2"),
        "a stand holding a bicycle is not given"
    );
    let all_full = |_: u64| true;
    assert_eq!(thing_slot_pick(&entry, take, &all_full, &far), None);
    let unmeasured = |_: [i64; 3]| None;
    assert_eq!(
        thing_slot_pick(&entry, take, &none_full, &unmeasured).as_deref(),
        Some("stand_1"),
        "unmeasured: the first in the entry's order"
    );
    let bed = content_entry("rest/bed");
    let side = bed
        .get("forms")
        .and_then(|f| f.get("lie"))
        .and_then(|f| f.get("takes"))
        .and_then(|t| t.get("side"))
        .unwrap();
    assert_eq!(
        thing_slot_pick(&bed, side, &none_full, &far),
        None,
        "a bed's sides are bodies' places"
    );
}

/// #8745: a left-out place is another thing's only when its select says free slots `here` or at the `parent`; one
/// that lists its choices is given one of them, and a body's place is never a thing's.
#[test]
fn i8745_a_left_out_place_is_another_things_only_by_its_select() {
    let take = |text: &str| replica::rules::json::parse(text).unwrap();
    let from = |set: &str| {
        take(&format!(
            r#"{{ "type": "slot", "select": {{ "of": "free_slots", "in": "{set}", "anchor": "me", "order": "nearest",
            "rank": 1 }} }}"#
        ))
    };
    for (set, other) in [("here", true), ("parent", true), ("this", false)] {
        assert_eq!(selects_other_slot(&from(set)), other, "{set}");
        assert_eq!(selects_thing_slot(&from(set)), !other, "{set}");
    }
    for no in [
        r#"{ "type": "slot" }"#,
        r#"{ "type": "thing", "select": { "of": "things", "in": "here" } }"#,
    ] {
        assert!(!selects_other_slot(&take(no)), "{no}");
    }
    let pegs = take(
        r#"{ "slots": { "nook": { "admits": "body", "at_mm": [0, 0, 0] }, "a": { "admits": "thing", "at_mm": [1, 0, 0] },
          "b": { "admits": "thing", "at_mm": [2, 0, 0] } } }"#,
    );
    let pick = |take: &Json| thing_slot_pick(&pegs, take, &|_| false, &|p| Some(i128::from(p[0])));
    assert_eq!(pick(&from("here")).as_deref(), Some("a"));
    let mut listed = from("here");
    if let Json::Obj(o) = &mut listed {
        o.push(("of".into(), take(r#"["b"]"#)));
    }
    assert_eq!(pick(&listed).as_deref(), Some("b"));
}

/// #7196 review: a bicycle the world chooses for `park` is judged within reach from where the put is made (the stand
/// point the chosen stand names, `front`), not from where the body stands before its walk. A Soul beside its bicycle
/// 15 m from the rack was accepted by the old rule and the bicycle went into the stand from 15 m away; it is now far
/// off. One beside the rack's stand point is within reach. With no place bound there is no put point.
#[test]
fn i7196_a_chosen_things_reach_is_judged_from_where_it_is_put() {
    let rack = content_entry("vehicles/bike_rack");
    let bike = content_entry("vehicles/bicycle");
    let park = rack.get("forms").and_then(|f| f.get("park")).unwrap();
    let all = skills::form_runner::Args::from([(
        "stand".to_owned(),
        skills::form_runner::Arg::Name("stand_3".to_owned()),
    )]);
    assert_eq!(
        put_point(&rack, park, "bike", &all),
        Some([0, 0, 1200]),
        "the stand's own stand point, where the body puts it from"
    );
    assert_eq!(
        put_point(&rack, park, "bike", &skills::form_runner::Args::new()),
        None
    );
    // The rack at the zone's origin, unturned: its put point at 1.2 m south.
    let put_at = Vec3::new(0, 0, 1_200_000);
    let far_bike = Vec3::new(0, 0, 15_000_000);
    let beside_it = Vec3::new(500_000, 0, 15_000_000);
    assert!(
        reach_between(&bike, beside_it, far_bike, 0),
        "the old rule, from the body before its walk, accepted it"
    );
    assert!(
        !reach_between(&bike, put_at, far_bike, 0),
        "from where it is put it is 13.8 m off: refused, never moved into the stand from afar"
    );
    assert!(reach_between(
        &bike,
        put_at,
        Vec3::new(500_000, 0, 2_500_000),
        0
    ));
}

/// #8744: the next step of a thing too far from where it is put: a place to stand only when there is one now, else why
/// there is none, else no place.
#[test]
fn i8744_a_thing_too_far_to_put_names_a_stand_point_only_when_there_is_one() {
    use sim::moves::NoStand;
    let thing = Id::new(replica::ids::Scope([7; 16]), 1).unwrap();
    let said = |stand| too_far_to_put("bike", thing, (13_800_000, 2_400_000), stand);
    let measured = format!(
        "bike: 13800 mm to {} from where it is put, reach 2400 mm",
        replica::world_model::show(thing)
    );
    for (stand, next) in [
        (
            Ok([-54_000_000, 41_200_000]),
            "; next: bring it nearer, then stand at (-54000, 41200) mm and ask again",
        ),
        (
            Err(Some(NoStand::InSlot)),
            "; next: rise, bring it nearer, then ask again",
        ),
        (
            Err(Some(NoStand::NoPlace)),
            "; no place a body may stand is there",
        ),
        (
            Err(Some(NoStand::NotJoined)),
            "; where it is put is not joined on foot to where the body stands",
        ),
        (Err(None), "; next: bring it nearer, then ask again"),
    ] {
        assert_eq!(said(stand), format!("{measured}{next}"));
    }
}

/// #8799: where a put's walk ends, by how far its thing is from the walk's point: as any walk while the thing is in reach from
/// every place such a walk may end, 300 mm round the point; past that on the point, or as little nearer the thing as keeps it
/// in reach wherever the walk onto it ends, never more than those 300 mm. A body that stands that near already stays when it
/// reaches from there. Both sides of each edge, in µm.
#[test]
fn i8799_a_puts_walk_ends_where_its_thing_is_in_reach() {
    let bike = content_entry("vehicles/bicycle");
    let reach = 2_400_000;
    let stand = Vec3::new(0, 0, 0);
    let at = |x| Vec3::new(x, 0, 0);
    let put = |thing: i64, here| put_reach(&bike, stand, at(thing), here, 0);
    for (here, usual, why) in [
        (None, reach - 300_000, "in a slot, or not known"),
        (Some(at(-5_000_000)), reach - 300_000, "walks to it"),
        (Some(at(5_000_000)), reach - 300_000, "walks to it"),
        (Some(at(-300_001)), reach - 300_000, "just too far to stay"),
        (Some(at(-300_000)), reach - 300_000, "at its furthest"),
        (Some(at(-250_000)), reach - 250_000, "behind it"),
        (Some(stand), reach, "on it"),
        (
            Some(Vec3::new(0, 2_800_000, 0)),
            reach - 300_000,
            "on the floor above",
        ),
    ] {
        assert_eq!(put(usual, here), PutReach::Usual, "{why}");
        assert!(matches!(put(usual + 1, here), PutReach::At(_)), "{why}");
        for (off, ends) in [
            (reach - 55_000, 0),
            (reach, 55_000),
            (reach + 245_000, 300_000),
            (reach + 300_000, 300_000),
        ] {
            if off > usual {
                assert_eq!(put(off, here), PutReach::At(at(ends)), "{why}: {off}");
            }
        }
        assert_eq!(
            put(reach + 300_001, here),
            PutReach::Not(i128::from(reach + 300_001), i128::from(reach)),
            "{why}"
        );
    }
}

/// #7417: a Soul seated by a form whose links run from its Soul (`"from": "soul"`), here the story circle's member
/// and teller, gets up by another act: the tie's links are the ones from its body or from its Soul, so both are taken
/// down in the tick it leaves, and its sit there again is a fresh Soul's. Before, only links at the body were read,
/// and a joined Soul (its own id, not its body's) kept them: its next sit was refused `already_linked`.
#[test]
fn i7417_a_seat_left_by_another_act_ends_the_links_from_its_bodys_soul() {
    let (tree, mut acts, [s51, _], body, [member, _, teller]) = story_circle_held();
    // The world's bodies, nobody in any seat (the synthetic test world's: `untie` reads only who holds the tie's seat).
    let generated = testworld::generate(1, 0).expect("the synthetic world");
    let imported = import_eden::load(&generated.text).expect("the imported world");
    let header = import_eden::header(imported.nodes["world"], &imported.rules).unwrap();
    let town = Town::new(
        imported.tree,
        imported.nodes["ground"],
        Doors::new(header, imported.rules, 0),
    )
    .expect("the town");
    let bodies = Bodies::new(town, 50_000).expect("the bodies");
    let node = tree
        .link(member)
        .map(|(_, ends, ..)| ends[1])
        .expect("the member link");
    let ty = |l: Id| tree.link(l).expect("a link").0.as_str().to_owned();
    acts.tied = true;
    acts.ties.insert(
        body,
        Tie {
            node,
            on: node,
            slot: 1,
            links: vec![ty(member), ty(teller)],
            soul: s51,
            seated: true,
            stand: false,
            own: false,
            sets: Vec::new(),
            near: None,
            placeless: false,
            began: None,
        },
    );
    let out = acts.untie(&tree, Some(&bodies), 0);
    assert_eq!(
        out.links,
        vec![(node, member), (node, teller)],
        "both links from the Soul end as the body leaves its place"
    );
    assert!(acts.ties.is_empty(), "the tie is over");
}

/// #10978: a link kept only while its body is about the thing (`within_mm`, 1 m) is measured from where the body stands
/// now. The tree has a walker where its last written motion sample left it: one that stopped 0.844 m from a cello, the
/// tree still having it at 1.010 m, was dropped in the tick it began. Whoever was let in beyond the reach, beside
/// somebody in the way, keeps it while it stands there; one that walks off is let go.
#[test]
fn i10978_a_player_is_measured_where_it_stands_and_kept_where_it_was_let_in() {
    use replica::effects::{Actor, Body, Cause, Change, ChangeRec, Effect, Envelope, Rest};
    use replica::encode::{Value, encode};
    use replica::pose::{Pose, Support};
    use replica::world_model::{Audience, End};
    let id = |n| Id::new(Scope([0xc7; 16]), n).unwrap();
    let (thing, body, held) = (id(1), id(2), id(3));
    let (x, z) = (-20_000_000, 50_000_000);
    // The world with a thing at (x, z) and a body the tree has `written` µm east of it, holding the thing's link.
    let world = |written: i64| {
        let generated = testworld::generate(1, 0).expect("the synthetic world");
        let imported = import_eden::load(&generated.text).expect("the imported world");
        let header = import_eden::header(imported.nodes["world"], &imported.rules).unwrap();
        let ground = imported.nodes["ground"];
        let mut tree = imported.tree;
        let kind = tree
            .children(tree.handle(ground).unwrap())
            .unwrap()
            .iter()
            .filter_map(|h| tree.node(*h))
            .find(|n| n.place().is_some())
            .map(|n| n.kind().clone())
            .unwrap();
        let made = |node: Id, east: i64| Change::Create {
            node,
            kind: kind.clone(),
            pose: Pose {
                frame: Frame {
                    node: ground,
                    slot: None,
                },
                position: Vec3::new(x + east, 0, z),
                orientation: Quat::IDENTITY,
                support: Support::Surface {
                    surface: ground,
                    height: 0,
                },
            },
            audience: Audience::Everyone,
            fields: BTreeMap::new(),
        };
        let name = plain(&kind).to_owned();
        let link = Change::Link {
            link: held,
            ty: Name::new(&replica::audience::link_type(&name, "player")).unwrap(),
            ends: [body, thing],
            owner: End::Second,
            audience: Audience::Everyone,
        };
        let next = tree.to_state().next;
        let entries = [
            (ground, vec![made(thing, 0), made(body, written)]),
            (thing, vec![link]),
        ];
        let effects: Vec<Value> = entries
            .into_iter()
            .zip(next..)
            .map(|((node, changes), sequence)| {
                let changes = changes.into_iter().map(|change| ChangeRec {
                    change,
                    rest: Rest::new(),
                });
                Effect {
                    envelope: Envelope {
                        sequence,
                        at: 0,
                        cause: Cause::World,
                        actor: Actor::World,
                        audience: Audience::Everyone,
                        node,
                    },
                    body: Body::Changes(changes.collect()),
                    events: None,
                    rest: Rest::new(),
                }
                .to_value()
            })
            .collect();
        let part = encode(&Value::Map(BTreeMap::from([
            (1, Value::Bytes(header.hash().to_bytes())),
            (2, Value::Array(effects)),
        ])))
        .unwrap();
        tree.apply(&header, &replica::effects::Part::read(&part).unwrap())
            .expect("the thing, the body and its link");
        let entry = replica::rules::json::parse(&format!(
            r#"{{"kind":"{name}","links":{{"player":{{"from":"body","most":1,"within_mm":1000,"audience":{{"rule":"everyone"}}}}}}}}"#
        ))
        .unwrap();
        let kinds = Json::object([(name.as_str(), entry)]);
        (
            tree,
            Acts::new(kinds, Vec::new(), header, Scope([0x28; 16])),
        )
    };
    // The bodies, that one standing `east` µm east of the thing now.
    let standing = |east: i64| {
        let generated = testworld::generate(1, 0).expect("the synthetic world");
        let imported = import_eden::load(&generated.text).expect("the imported world");
        let header = import_eden::header(imported.nodes["world"], &imported.rules).unwrap();
        let ground = imported.nodes["ground"];
        let town = Town::new(imported.tree, ground, Doors::new(header, imported.rules, 0))
            .expect("the town");
        let frame = Frame {
            node: ground,
            slot: None,
        };
        let at = town.surfaces[&ground]
            .place(body, frame, Vec3::new(x + east, 0, z), Quat::IDENTITY)
            .unwrap();
        let mut b = Bodies::new(town, 50_000).expect("the bodies");
        let family = replica::bodies::Family {
            name: Name::new("souls:humanoid").unwrap(),
            resources: Vec::new(),
        };
        b.add_body(family, at).unwrap();
        b
    };
    let ended = vec![(thing, held)];

    // Its walk has just ended: 0.844 m off now, 1.010 m off where it was last written.
    let (tree, mut acts) = world(1_010_000);
    let out = acts.untie(&tree, Some(&standing(844_000)), 0);
    assert_eq!(out.links, vec![], "let in and kept: {:?}", out.why);
    // It walks 3 m off, and the thing is free though the tree still has it near.
    let out = acts.untie(&tree, Some(&standing(3_000_000)), 50_000);
    assert_eq!(out.links, ended, "gone: free");

    // Let in 1.3 m off, beside somebody in its way: kept there, let go once it goes on a pace farther.
    let (tree, mut acts) = world(1_300_000);
    let out = acts.untie(&tree, Some(&standing(1_300_000)), 0);
    assert_eq!(out.links, vec![], "kept where it was let in: {:?}", out.why);
    let out = acts.untie(&tree, Some(&standing(2_000_000)), 50_000);
    assert_eq!(out.links, ended, "a pace farther off: free");
}

/// #8187 (Eden's every-act sweep, 13 Dec): a thing drawn over its own area in the world's frame (a garden bed, placed
/// at the origin, its outline a field) is reached where its walks go, its entry's points laid on its outline, not at
/// the origin where it is placed (a bed's soil read 188 m off from its middle); and a move out of reach names a place
/// to stand within reach, from which its own measure is within reach, on the drawn bed and on a thing placed as any
/// other (a crate's lid 3 m off).
#[test]
fn i8187_out_of_reach_names_a_place_to_stand_and_a_drawn_things_points_lie_on_its_outline() {
    i8187_on_ground_at(0);
}

/// #8187: the same on raised and on low ground (Eden's abbey garden lies on a knoll 9 m up): the open ground's places
/// are found on a plan at height 0, and are measured from where a body stands on its terrain.
#[test]
fn i8187_a_place_to_stand_is_named_on_raised_and_on_low_ground() {
    i8187_on_ground_at(9_000);
    i8187_on_ground_at(-3_000);
}

/// #8187: on ground as steep as a body walks, rising to the east, the place named is within reach from wherever a walk
/// to it ends: up to 0.3 m off it ([`skills::route::AT_GOAL`]), so up to 17 cm lower or higher. Walls with one
/// side free, down the slope, up it and across it both ways, with points near the highest and the lowest a body
/// reaches. On the level ground beside it, bodies of other sizes are named the farthest place tried too.
#[test]
fn i8187_a_place_to_stand_on_a_steep_slope_is_within_reach_wherever_the_walk_ends() {
    i8187_on_ground_at(STEEP_EAST);
}

/// For [`i8187_on_ground_at`]: ground flat at 0 west of x 64 m and rising 0.577 m a metre east of it.
const STEEP_EAST: i64 = i64::MAX;

/// [`i8187_out_of_reach_names_a_place_to_stand_and_a_drawn_things_points_lie_on_its_outline`] on ground flat at
/// `raise_mm` everywhere, or [`STEEP_EAST`].
fn i8187_on_ground_at(raise_mm: i64) {
    // Four walls, the side of each that is free: its name, the wall's z, its points' x and z, and its box (middle and
    // half sizes), mm. A body stands only on its free side.
    const SLOPED: [(&str, i64, [i64; 2], [i64; 4]); 4] = [
        ("west", 10_000, [-30, 0], [385, 0, 515, 1_000]),
        ("east", 20_000, [30, 0], [-385, 0, 515, 1_000]),
        ("north", 30_000, [0, -30], [0, 385, 1_000, 515]),
        ("south", 40_000, [0, 30], [0, -385, 1_000, 515]),
    ];
    // One on the level ground at (30, -30) m, its free face 170 mm in front of its point.
    const LEVEL: (&str, i64, [i64; 2], [i64; 4]) =
        ("level", -30_000, [-30, 0], [215, 0, 415, 1_000]);
    let steep = raise_mm == STEEP_EAST;
    let raise_mm = if steep { 0 } else { raise_mm };
    use replica::kinds::sizes::Size;
    use replica::rules::json::{Value as Json, parse};
    let generated = testworld::generate(1, 0).expect("the synthetic world");
    // 12 m by 10 m in the square, its middle at (11, 10) m; the crate at (-10, -10) m.
    let area = "[[5000, 5000], [17000, 5000], [17000, 15000], [5000, 15000]]";
    let mut facts = parse(&generated.text).unwrap();
    let Json::Obj(top) = &mut facts else {
        panic!("facts")
    };
    let kind = |r: &str, name: &str, form: &str| {
        parse(&format!(
            r#"{{"ref": "{r}", "hash": "{}", "name": "{name}", "form": "{form}", "layer": "solid", "door": false,
                "mesh": false, "slots": 0}}"#,
            replica::encode::to_hex(&replica::ids::sha256(format!("souls/testworld/{r}").as_bytes()))
        ))
        .unwrap()
    };
    // Tiles 64 m a side, one cell each, four heights (little-endian i32 mm) in base64.
    let heights = match raise_mm {
        9_000 => Some("KCMAACgjAAAoIwAAKCMAAA=="),
        -3_000 => Some("SPT//0j0//9I9P//SPT//w=="),
        _ if steep => Some("AAAAAAAAAAAAAAAAAAAAAA=="),
        _ => None,
    };
    if let Some(heights) = heights {
        let tiles = (-2..=1)
            .flat_map(|x| (-2..=1).map(move |z| (x, z)))
            .map(|(x, z)| {
                // The slope's tiles: 0 at the west side, 36,928 mm at the east.
                let heights = if steep && x == 1 {
                    "AAAAAECQAAAAAAAAQJAAAA=="
                } else {
                    heights
                };
                format!(r#"{{"tx": {x}, "tz": {z}, "heights": "{heights}", "classes": "AA=="}}"#)
            })
            .collect::<Vec<_>>()
            .join(", ");
        top.push((
            "ground".into(),
            parse(&format!(r#"{{"tileM": 64, "tiles": [{tiles}]}}"#)).unwrap(),
        ));
    }
    for (k, v) in top.iter_mut() {
        match (k.as_str(), v) {
            ("kinds", Json::Arr(a)) => {
                a.push(kind("core-bed-area@1", "core:bed_area", "area"));
                a.push(kind("core-crate@1", "core:crate", "point"));
                a.push(kind("core-river@1", "core:river", "line"));
                for (side, ..) in SLOPED.into_iter().chain([LEVEL]) {
                    a.push(kind(
                        &format!("core-wall-{side}@1"),
                        &format!("core:wall_{side}"),
                        "point",
                    ));
                }
            }
            ("things", Json::Arr(a)) => {
                a.push(
                    parse(&format!(
                        r#"{{"id": "drawn", "def": "core-bed-area@1", "ref": "core-bed-area@1", "parent": null,
                        "pose": [0, 0, 0, 0], "world": [0, 0, 0, 0], "scale_ppm": 1000000, "name": "bed",
                        "worldShape": true, "shape": {{"area": {area}}}}}"#
                    ))
                    .unwrap(),
                );
                // An L of 20 m by 20 m, its arm 4 m wide, at (-40..-20, 20..40) m; a river 2 m wide winding from
                // (-40, -40) m to (-20, -40) m by (-30, -20) m.
                a.push(
                    parse(
                        r#"{"id": "ell", "def": "core-bed-area@1", "ref": "core-bed-area@1", "parent": null,
                        "pose": [0, 0, 0, 0], "world": [0, 0, 0, 0], "scale_ppm": 1000000, "name": "ell",
                        "worldShape": true, "shape": {"area": [[-40000, 20000], [-20000, 20000], [-20000, 24000],
                        [-36000, 24000], [-36000, 40000], [-40000, 40000]]}}"#,
                    )
                    .unwrap(),
                );
                a.push(
                    parse(
                        r#"{"id": "river", "def": "core-river@1", "ref": "core-river@1", "parent": null,
                        "pose": [0, 0, 0, 0], "world": [0, 0, 0, 0], "scale_ppm": 1000000, "name": "river",
                        "worldShape": true, "shape": {"path": [[-40000, -40000], [-30000, -20000], [-20000, -40000]],
                        "width": 2000}}"#,
                    )
                    .unwrap(),
                );
                // The walls on the slope at x 90 m, where the ground is 15,002 mm up.
                if steep {
                    for (side, z, _, [cx, cz, hx, hz]) in SLOPED.into_iter().chain([LEVEL]) {
                        let (x, y) = if side == LEVEL.0 {
                            (30_000, 0)
                        } else {
                            (90_000, 15_002)
                        };
                        let at = format!("[{x}, {y}, {z}, 0]");
                        a.push(
                            parse(&format!(
                                r#"{{"id": "{side}", "def": "core-wall-{side}@1", "ref": "core-wall-{side}@1",
                                "parent": null, "pose": {at}, "world": {at}, "scale_ppm": 1000000, "name": "{side}",
                                "solids": [[{cx}, {cz}, {hx}, {hz}, 0, -1500, 1600, 1, 0]]}}"#
                            ))
                            .unwrap(),
                        );
                    }
                }
                // A crate on the building's upper floor, in its east room.
                a.push(
                    parse(
                        r#"{"id": "upstairs", "def": "core-crate@1", "ref": "core-crate@1", "parent": "building",
                        "pose": [5500, 3000, 3000, 0], "scale_ppm": 1000000, "name": "upstairs"}"#,
                    )
                    .unwrap(),
                );
                a.push(
                    parse(&format!(
                        r#"{{"id": "crate", "def": "core-crate@1", "ref": "core-crate@1", "parent": null,
                        "pose": [-10000, {raise_mm}, -10000, 0], "world": [-10000, {raise_mm}, -10000, 0],
                        "scale_ppm": 1000000, "name": "crate"}}"#
                    ))
                    .unwrap(),
                );
            }
            _ => {}
        }
    }
    let imported = import_eden::load(&facts.to_json()).expect("the imported world");
    let (ground, bed, crate_, ell, river) = (
        imported.nodes["ground"],
        imported.nodes["drawn"],
        imported.nodes["crate"],
        imported.nodes["ell"],
        imported.nodes["river"],
    );
    let (upstairs, floor0, floor1) = (
        imported.nodes["upstairs"],
        imported.nodes["building/floor-0"],
        imported.nodes["building/floor-1"],
    );
    let header = import_eden::header(imported.nodes["world"], &imported.rules).unwrap();
    let mut town =
        Town::new(imported.tree, ground, Doors::new(header, imported.rules, 0)).expect("the town");
    let entry_key =
        |id: Id| entry_of(&town.tree.node(town.tree.handle(id).unwrap()).unwrap()).to_owned();
    // The walls' points, 30 mm off the middle to the free side, from under a body's lowest reach to over its highest.
    let heights: Vec<(String, i64)> = (-1_900..=-600)
        .chain(1_400..=2_700)
        .step_by(20)
        .map(|y| (format!("p{y}"), y))
        .collect();
    let walls = SLOPED
        .iter()
        .chain([&LEVEL])
        .filter(|_| steep)
        .map(|(side, _, [x, z], _)| {
            let points: Vec<String> = heights
                .iter()
                .map(|(p, y)| format!(r#""{p}": {{"at_mm": [{x}, {y}, {z}]}}"#))
                .collect();
            let entry = parse(&format!(r#"{{"points": {{{}}}}}"#, points.join(", "))).unwrap();
            (entry_key(imported.nodes[*side]), entry)
        });
    // A planter's entry, as Eden's garden beds borrow it; a crate whose lid is 0.9 m up.
    let kinds = vec![
        (
            entry_key(bed),
            parse(r#"{"geometry": {"bounds_mm": [900, 900, 500]}, "points": {"soil": {"at_mm": [0, 372, 0]}}}"#)
                .unwrap(),
        ),
        (
            entry_key(crate_),
            parse(r#"{"geometry": {"bounds_mm": [400, 400, 400]}, "points": {"lid": {"at_mm": [0, 900, 0]}}}"#)
                .unwrap(),
        ),
        (
            entry_key(river),
            parse(r#"{"geometry": {"bounds_mm": [20000, 500, 2000]}, "points": {"bank": {"at_mm": [0, 0, 0]}}}"#)
                .unwrap(),
        ),
    ];
    let kinds = Json::Obj(kinds.into_iter().chain(walls).collect());
    let on_node = |town: &Town, node: Id, n: u64, x: i64, z: i64| {
        let id = Id::new(Scope([0xcb; 16]), n).unwrap();
        let frame = Frame { node, slot: None };
        let b = town.surfaces[&node]
            .place(id, frame, Vec3::new(x, 0, z), Quat::IDENTITY)
            .unwrap();
        (id, b)
    };
    let on_ground = |town: &Town, n: u64, x: i64, z: i64| on_node(town, ground, n, x, z);
    // In the bed's middle, 3 m past its south edge, and 3 m from the crate.
    let (mid, out, by_crate) = (
        on_ground(&town, 1, 11_000_000, 10_300_000),
        on_ground(&town, 2, 11_000_000, 18_000_000),
        on_ground(&town, 3, -10_000_000, -13_000_000),
    );
    let toward = BTreeMap::new();
    let planning = RefCell::new(Planning::default());
    let makes = RefCell::new(Makes::default());
    let reach = 600_000;
    let point = |p: &str| Name::new(p).unwrap();
    // Measures `asks` (each a body, a thing and its point) with `bodies` where they stand: each distance, and each
    // place to stand within reach.
    let sighted = |town: &mut Town,
                   build: Build,
                   bodies: Vec<(Id, sim::mover::Body)>,
                   see: &mut dyn FnMut(&Sight<'_>)| {
        let split = town.split(1);
        let sight = Sight {
            builds: Arc::new(bodies.iter().map(|(b, _)| (*b, build)).collect()),
            bodies: Arc::new(bodies.into_iter().collect()),
            carrying: Arc::new(BTreeSet::new()),
            tree: split.shared.tree,
            split: Some(RefCell::new(split)),
            kind: Name::new("souls:body").unwrap(),
            kinds: &kinds,
            closed: closed_of(&kinds),
            toward: &toward,
            asked: RefCell::new(BTreeMap::new()),
            context: BTreeMap::new(),
            walks: BTreeMap::new(),
            sit_walks: BTreeMap::new(),
            approaches: Default::default(),
            swing_sets: Default::default(),
            goals: BTreeSet::new(),
            over: BTreeSet::new(),
            by_place: BTreeMap::new(),
            walk_moves: BTreeMap::new(),
            planning: &planning,
            makes: &makes,
            near: BTreeMap::new(),
            marks: BTreeMap::new(),
            now: 0,
            map: Arc::new(Versions::default()),
        };
        see(&sight);
    };
    let gap = |sight: &Sight<'_>, (body, thing, p): (Id, Id, &str)| {
        sight
            .distance(body, &Effector::Held, None, thing, &point(p))
            .expect("measured")
    };
    let measure =
        |town: &mut Town, bodies: Vec<(Id, sim::mover::Body)>, asks: &[(Id, Id, &str)]| {
            let mut out = Vec::new();
            sighted(town, Build::STANDARD, bodies, &mut |sight| {
                for &(body, thing, p) in asks {
                    out.push((
                        gap(sight, (body, thing, p)),
                        sight.stand_within(body, thing, &point(p), reach),
                    ));
                }
            });
            out
        };
    let first = measure(
        &mut town,
        vec![mid, out, by_crate],
        &[
            (mid.0, bed, "soil"),
            (out.0, bed, "soil"),
            (by_crate.0, crate_, "lid"),
        ],
    );
    assert!(
        first[0].0 <= reach,
        "the soil is at the bed's middle: {} µm",
        first[0].0
    );
    for ((far, stand), (thing, p)) in first[1..].iter().zip([(bed, "soil"), (crate_, "lid")]) {
        assert!(*far > reach, "{p}: out of reach first, {far} µm");
        let [x, z] = stand.unwrap_or_else(|| panic!("{p}: a place to stand"));
        // Stood there, the move's own measure is within its reach.
        let there = on_ground(&town, 9, x, z);
        let (near, _) = measure(&mut town, vec![there], &[(there.0, thing, p)])[0];
        assert!(near <= reach, "{p}: {near} µm from ({x}, {z})");
    }
    // #8530 review: a reach too short for any walk's end, or past the search's bound, says nothing of places (none,
    // not `no-place-to-stand`); a reach the search covers, with a place joined on foot, has no reason either.
    let mut why = Vec::new();
    sighted(&mut town, Build::STANDARD, vec![out], &mut |sight| {
        for r in [1, STAND_WITHIN_MOST + 1, reach] {
            why.push(sight.no_stand(out.0, bed, &point("soil"), r));
        }
    });
    assert_eq!(why, vec![None, None, None], "no reason claimed");
    let mut out_of_reach = Vec::new();
    for (side, z, ..) in SLOPED.iter().filter(|_| steep) {
        let wall = imported.nodes[*side];
        // 3 m off on the wall's free side.
        let (dx, dz) = match *side {
            "west" => (-3, 0),
            "east" => (3, 0),
            "north" => (0, -3),
            _ => (0, 3),
        };
        let by = on_ground(
            &town,
            20,
            90_000_000 + dx * 1_000_000,
            z * 1000 + dz * 1_000_000,
        );
        let asks: Vec<(Id, Id, &str)> = heights
            .iter()
            .map(|(p, _)| (by.0, wall, p.as_str()))
            .collect();
        let told = measure(&mut town, vec![by], &asks);
        let (mut named, mut worst) = (0, 0);
        for ((p, _), (_, stand)) in heights.iter().zip(&told) {
            let Some([x, z]) = *stand else { continue };
            named += 1;
            // Where a walk may end: as far off the place as it comes to its end, all round it.
            let part = |k: i64| skills::route::AT_GOAL * k / 1000;
            for (u, v) in [
                (1000, 0),
                (980, 195),
                (923, 382),
                (831, 555),
                (707, 707),
                (555, 831),
                (382, 923),
                (195, 980),
                (0, 1000),
            ] {
                for (u, v) in [(u, v), (-u, v), (u, -v), (-u, -v)] {
                    let at = Vec3::new(x + part(u), 0, z + part(v));
                    let frame = Frame {
                        node: ground,
                        slot: None,
                    };
                    let id = Id::new(Scope([0xcb; 16]), 21).unwrap();
                    // Not ground a body stands on (the wall's own): no walk ends there.
                    let Ok(end) = town.surfaces[&ground].place(id, frame, at, Quat::IDENTITY)
                    else {
                        continue;
                    };
                    let mut far = 0;
                    sighted(&mut town, Build::STANDARD, vec![(id, end)], &mut |sight| {
                        far = gap(sight, (id, wall, p));
                    });
                    worst = worst.max(far);
                    if far > reach {
                        out_of_reach.push((far, *side, p.clone(), [u, v]));
                    }
                }
            }
        }
        println!(
            "#8187 a slope, the wall's {side} side free: {named} of {} points name a place; the farthest end \
            {worst} µm",
            heights.len()
        );
        assert!(named > 0, "{side}: places named");
    }
    assert!(
        out_of_reach.is_empty(),
        "{} ends out of reach: {:?}",
        out_of_reach.len(),
        out_of_reach.iter().max()
    );
    if steep {
        town.prepare_classes([Size::Small, Size::Large, Size::Giant])
            .expect("the classes");
    }
    // On level ground nothing is lost to the slope's check: a small, a large and a giant body, whose farthest places
    // tried lie just where the walk's end is still within reach, are named one there.
    for size in [Size::Small, Size::Large, Size::Giant]
        .iter()
        .filter(|_| steep)
    {
        let wall = imported.nodes[LEVEL.0];
        let build = Build {
            size: *size,
            ..Build::STANDARD
        };
        let by = on_ground(&town, 22, 25_000_000, -30_000_000);
        // A point a hand reaches whatever the height.
        let (low, _) = heights.iter().find(|(_, y)| *y > 0).expect("a point");
        let mut stand = None;
        sighted(&mut town, build, vec![by], &mut |sight| {
            stand = sight.stand_within(by.0, wall, &point(low), reach);
        });
        let [x, z] = stand.unwrap_or_else(|| panic!("{size:?}: a place on level ground"));
        let off = sim::reach::flat([x, z], [29_970_000, -30_000_000]);
        let last = reach + size.radius_mm() * 1000 - skills::route::AT_GOAL;
        println!("#8187 level ground, {size:?}: {off} µm from the point, of {last} at the most");
        assert!(
            (last - 5_000..=last).contains(&off),
            "{size:?}: {off} µm of {last}"
        );
    }
    // The reader's case: inside a drawn thing's bounding box, off its shape, the thing is not touched. In the L's box,
    // 12 m from its arms (and 8.5 m from its soil, laid in the box's middle); inside the river's box, 10 m below its
    // bend (4.5 m off its line, 3.5 m off its bank). On the L's arm, and a step from the river's bank, it is.
    let (box_ell, on_ell, box_river, by_river) = (
        on_ground(&town, 4, -24_000_000, 36_000_000),
        on_ground(&town, 5, -38_000_000, 32_000_000),
        on_ground(&town, 6, -30_000_000, -30_000_000),
        on_ground(&town, 7, -25_000_000, -31_000_000),
    );
    let shape = measure(
        &mut town,
        vec![box_ell, on_ell, box_river, by_river],
        &[
            (box_ell.0, ell, "soil"),
            (on_ell.0, ell, "soil"),
            (box_river.0, river, "bank"),
            (by_river.0, river, "bank"),
        ],
    );
    println!("#8187 the L and the river: {shape:?}");
    assert!(
        shape[0].0 > 5_000_000,
        "in the L's box, off it: {:?}",
        shape[0]
    );
    assert_eq!(shape[1].0, 0, "on the L's arm");
    assert!(
        shape[2].0 > 2_500_000,
        "in the river's box, off it: {:?}",
        shape[2]
    );
    assert!(shape[3].0 <= reach, "a step from its bank: {:?}", shape[3]);
    // A crate upstairs: a place by it is named to a body on that floor, none to one on the floor below.
    let (above, below) = (
        on_node(&town, floor1, 10, 2_400_000, 3_000_000),
        on_node(&town, floor0, 11, 5_500_000, 4_000_000),
    );
    let storeys = measure(
        &mut town,
        vec![above, below],
        &[(above.0, upstairs, "lid"), (below.0, upstairs, "lid")],
    );
    println!("#8187 the crate upstairs at {raise_mm}: {storeys:?}");
    assert!(storeys.iter().all(|s| s.0 > reach), "out of reach of both");
    assert!(storeys[0].1.is_some(), "a place on its own floor");
    assert_eq!(storeys[1].1, None, "none on the floor above");
    // #8746: a seat's stand point upstairs is told on the ground's plan, not in its floor's frame, and only to a body a
    // walk to that point of the plan takes to that floor.
    let to = Vec3::new(2_400_000, 0, 3_000_000);
    let plan = super::on_ground(&town.tree, floor1, ground, to).expect("in the ground's frame");
    let mut told = Vec::new();
    let bodies = vec![
        on_node(&town, floor1, 12, 3_000_000, 3_000_000),
        on_node(&town, floor0, 13, 5_500_000, 4_000_000),
    ];
    sighted(&mut town, Build::STANDARD, bodies.clone(), &mut |sight| {
        told.extend(bodies.iter().map(|b| sight.on_plan(b.0, floor1, to)));
    });
    println!("#8746 upstairs at {raise_mm}: {to:?} is {plan:?}, told {told:?}");
    assert_eq!(told, [Some([plan.x, plan.z]), None]);
}

/// #8185: a selector that finds nothing is told by the kind ids it looked for and where, with the next step; a `here`
/// set over a kind nobody can take (a sink) is told without the hand and the take.
#[test]
fn a_selector_that_finds_nothing_says_what_where_and_next() {
    let j = |t: &str| replica::rules::json::parse(t).unwrap();
    let kinds = j(
        r#"{ "t:letter": { "forms": { "take": { "effects": [{ "change": "reparent", "what": "this", "into": "actor_hand" }] } } },
        "t:sink": { "forms": { "turn_on": { "effects": [] } } } }"#,
    );
    let at = |s: &str, far: bool| sought("k", &j(s), &kinds, (far, false), None, None).0;
    let nowhere = |s: &str, far: bool| sought("k", &j(s), &kinds, (far, true), None, None).0;
    let s = |kind: &str, set: &str| {
        format!(
            r#"{{ "of": "things", {kind} "in": "{set}", "anchor": "me", "order": "nearest", "rank": 1 }}"#
        )
    };
    assert_eq!(
        at(&s(r#""kind": "t:letter","#, "here"), false),
        "k: no t:letter in hand or within 20 m; next: take one, or stand within 20 m of one"
    );
    assert_eq!(
        at(&s(r#""kind": "t:sink","#, "here"), false),
        "k: no t:sink within 20 m; next: stand within 20 m of one"
    );
    // #8122: none out anywhere in the world: never the step that cannot be done. Only a set read near (`here`), and
    // never to one too far to be told what is there.
    assert_eq!(
        nowhere(&s(r#""kind": "t:sink","#, "here"), false),
        "k: no t:sink is out anywhere in this world now, so walking finds none; next: choose another act"
    );
    assert_eq!(
        nowhere(&s(r#""kind": "t:letter","#, "held"), false),
        at(&s(r#""kind": "t:letter","#, "held"), false)
    );
    assert_eq!(
        nowhere(&s(r#""kind": "t:sink","#, "here"), true),
        at(&s(r#""kind": "t:sink","#, "here"), true)
    );
    assert_eq!(
        at(&s(r#""kind": ["t:sink", "t:letter"],"#, "held"), false),
        "k: no t:sink or t:letter in hand; next: take one first"
    );
    assert_eq!(
        at(&s("", "held"), false),
        "k: nothing in hand; next: take something first"
    );
    assert_eq!(
        at(&s("", "this"), false),
        "k: nothing in it; next: put something in it first"
    );
    assert_eq!(
        at(&s(r#""kind": "t:letter","#, "parent"), false),
        "k: no t:letter beside it; next: put one beside it first"
    );
    assert_eq!(
        at(&s("", "this"), true),
        "k: any thing in it is told only within reach; next: walk to it, then ask again"
    );
    // measured from the thing acted on (a cord's board, a filter's carafe): standing near one is no help
    let from_it = |kind: &str| {
        format!(
            r#"{{ "of": "things", "kind": "{kind}", "in": "here", "anchor": "this", "order": "nearest", "rank": 1 }}"#
        )
    };
    assert_eq!(
        at(&from_it("t:sink"), false),
        "k: no t:sink within 20 m of it; next: bring it within 20 m of one"
    );
    assert_eq!(
        at(&from_it("t:letter"), false),
        "k: no t:letter within 20 m of it; next: bring one within 20 m of it"
    );
}

/// #10067: every refusal of the sweep of Eden's acts that asked for a thing to be found, by the act content ships: the
/// words as they were, and beside them the kinds to look for and where the act takes one from, exactly where the words
/// name a kind to look for. None where they say that none is out anywhere, or name no kind; nor where they say another
/// step (too far off to be told, or one of the two to be brought to the other).
#[test]
fn i10067_what_to_look_for_first_is_told_beside_the_words_that_name_a_kind() {
    use replica::intents::{FindIn, NextStep};
    let select = |path: &str, form: &str, arg: &str| {
        let entry = content_entry(path);
        let take = entry
            .get("forms")
            .and_then(|f| f.get(form)?.get("takes")?.get(arg));
        take.and_then(|t| t.get("select"))
            .expect("a selector")
            .clone()
    };
    let listed = |s: &Json| -> Vec<replica::encode::Name> {
        let ids: Vec<&str> = match s.get("kind") {
            Some(Json::Arr(l)) => l.iter().filter_map(Json::str).collect(),
            k => k.and_then(Json::str).into_iter().collect(),
        };
        ids.into_iter()
            .filter_map(replica::encode::Name::new)
            .collect()
    };
    // The entries of the things looked for: whether one can be taken, and what it holds, is in the words.
    let (kinds, _) = content_kinds();
    let poured = listed(&select("kitchen/kettle", "pour", "into")).remove(0);
    let poured = poured.as_str();
    // (entry, its act, the argument, whether none is out anywhere, the words after the argument, the set)
    let near = Some(FindIn::Here);
    let hold = Some(FindIn::Held);
    let inside = Some(FindIn::This);
    let take = "next: take one, or stand within 20 m of one";
    let other =
        "is out anywhere in this world now, so walking finds none; next: choose another act";
    let cases = [
        (
            "kitchen/pot",
            "serve",
            "bowl",
            false,
            format!("no eden:bowl in hand or within 20 m; {take}"),
            near,
        ),
        (
            "storage/bookshelf",
            "put_back",
            "book",
            false,
            "no eden:book in hand; next: take one first".into(),
            hold,
        ),
        (
            "kitchen/kettle",
            "pour",
            "into",
            false,
            format!("no {poured} in hand or within 20 m; {take}"),
            near,
        ),
        (
            "storage/bin",
            "put_in",
            "thing",
            false,
            "no eden:wrapper or eden:litter in hand; next: take one first".into(),
            hold,
        ),
        (
            "fibre/drying_line",
            "hang",
            "linen",
            false,
            "no eden:camp_linen in hand; next: take one first".into(),
            hold,
        ),
        (
            "music/guitar_stand",
            "put_back",
            "guitar",
            false,
            "no eden:guitar in hand; next: take one first".into(),
            hold,
        ),
        (
            "music/bass_stand",
            "put_back",
            "bass_guitar",
            false,
            "no eden:bass_guitar in hand; next: take one first".into(),
            hold,
        ),
        (
            "music/guitar_stand",
            "take",
            "guitar",
            false,
            "no eden:guitar in it; next: put one in it first".into(),
            inside,
        ),
        (
            "music/bass_stand",
            "take",
            "bass_guitar",
            false,
            "no eden:bass_guitar in it; next: put one in it first".into(),
            inside,
        ),
        (
            "camp/campfire",
            "add_fuel",
            "log",
            true,
            "no eden:firewood_log in hand; next: take one first".into(),
            hold,
        ),
        (
            "signage/postbox",
            "post",
            "letter",
            true,
            "no eden:letter in hand; next: take one first".into(),
            hold,
        ),
        (
            "garden/compost_bin",
            "fill",
            "waste",
            true,
            "no eden:weed_bundle in hand; next: take one first".into(),
            hold,
        ),
        (
            "garden/planter",
            "pick",
            "basket",
            true,
            format!("no eden:basket or eden:harvest_basket {other}"),
            None,
        ),
        (
            "water/rain_collector",
            "draw",
            "into",
            true,
            "no eden:pitcher in hand; next: take one first".into(),
            hold,
        ),
        (
            "storage/chest",
            "take_out",
            "thing",
            false,
            "nothing in it; next: put something in it first".into(),
            None,
        ),
        (
            "storage/chest",
            "put_in",
            "thing",
            false,
            "nothing in hand; next: take something first".into(),
            None,
        ),
        (
            "fibre/drying_line",
            "take_down",
            "linen",
            false,
            "nothing in it; next: put something in it first".into(),
            None,
        ),
        (
            "garden/wheelbarrow",
            "load",
            "load",
            false,
            "nothing in hand; next: take something first".into(),
            None,
        ),
        (
            "garden/wheelbarrow",
            "unload",
            "load",
            false,
            "nothing in it; next: put something in it first".into(),
            None,
        ),
    ];
    for (path, form, arg, nowhere, words, set) in cases {
        let s = select(path, form, arg);
        let (said, step) = sought(arg, &s, &kinds, (false, nowhere), None, None);
        println!("#10067 {path} {form}: {said} {step:?}");
        assert_eq!(said, format!("{arg}: {words}"), "{path} {form}");
        let want = set.map(|set| {
            Box::new(NextStep::Find {
                kinds: listed(&s),
                set,
            })
        });
        assert_eq!(step, want, "{path} {form}");
        // Asked from too far off, nothing is told of what was sought.
        let (said, step) = sought(arg, &s, &kinds, (true, nowhere), None, None);
        assert!(
            said.ends_with("; next: walk to it, then ask again"),
            "{said}"
        );
        assert_eq!(step, None, "{path} {form} from afar");
    }
    // Water to fill from: taps and basins, none of which is taken.
    let s = select("kitchen/kettle", "fill", "from");
    let (said, step) = sought("from", &s, &kinds, (false, false), None, None);
    assert!(
        said.ends_with(" within 20 m; next: stand within 20 m of one"),
        "{said}"
    );
    let (kinds_sought, set) = (listed(&s), FindIn::Here);
    assert!(kinds_sought.contains(&name("eden:sink")));
    assert_eq!(
        step,
        Some(Box::new(NextStep::Find {
            kinds: kinds_sought,
            set
        }))
    );
    // Of the kinds a pour may go into, those that hold water, as the act asks of the thing: all of them, by the entries
    // content ships, and one whose entry has nothing to hold it in is not told.
    let s = select("water/pitcher", "pour", "into");
    let mut may = listed(&s);
    assert_eq!(s.get("has").and_then(Json::str), Some("water"));
    let told = |kinds: &Json| match sought("into", &s, kinds, (false, false), None, None).1 {
        Some(step) => match *step {
            NextStep::Find { kinds, set } => (kinds, set),
            step => panic!("{step:?}"),
        },
        None => panic!("no step"),
    };
    assert_eq!(told(&kinds), (may.clone(), FindIn::Here));
    let dry = may.pop().expect("a kind");
    let mut without = kinds.clone();
    if let Json::Obj(all) = &mut without
        && let Some((_, Json::Obj(entry))) = all.iter_mut().find(|(k, _)| k == dry.as_str())
    {
        entry.retain(|(k, _)| k != "state");
    }
    assert_eq!(told(&without), (may, FindIn::Here), "{dry:?} holds none");
    // A place on a thing is another matter: a full board is of the kind too.
    let s = select("collage/collage_paper", "mount", "patch");
    let (said, step) = sought("patch", &s, &kinds, (false, false), None, None);
    assert!(said.contains(" with a place free to you "), "{said}");
    assert_eq!(step, None, "{said}");
    // A list is told whole or not at all.
    let many = |n: usize| {
        let ids: Vec<String> = (0..n).map(|k| format!("\"t:k{k}\"")).collect();
        let s = format!(
            r#"{{"of": "things", "kind": [{}], "in": "held", "anchor": "me"}}"#,
            ids.join(", ")
        );
        let s = replica::rules::json::parse(&s).unwrap();
        sought("k", &s, &kinds, (false, false), None, None).1
    };
    let most = replica::intents::FIND_MOST;
    let named = many(most).map(|s| match *s {
        NextStep::Find { kinds, .. } => kinds.len(),
        s => panic!("{s:?}"),
    });
    assert_eq!((named, many(most + 1)), (Some(most), None));
    // One of the two brought to the other is no search: standing near one is no help.
    let s = select("water/water_filter", "filter", "carafe");
    let (said, step) = sought("carafe", &s, &kinds, (false, false), None, None);
    assert!(said.contains(" within 20 m of it; next: bring "), "{said}");
    assert_eq!(step, None, "{said}");
}

/// #8297: a cloakroom, a thing that is not a game: `hand_in` links a `guest` and gives it a ticket in its free hand;
/// its own leave, `collect`, takes the guest out and takes the ticket back.
const CLOAKROOM: &str = r#"{
  "format": "souls-entry/1",
  "kind": "test:cloakroom",
  "owner": "thing",
  "links": { "guest": { "n": 1, "from": "soul", "most": 8, "audience": { "rule": "everyone" } } },
  "forms": {
    "hand_in": { "who": "anyone", "starts": "act", "steps": [],
      "effects": [{ "change": "link", "link": "guest", "from": "actor", "event": "handed_in" },
                  { "change": "create", "kind": "test:ticket", "into": "actor_hand", "event": "was_given_a_ticket" }] },
    "collect": { "who": { "link": "guest" }, "starts": "act", "steps": [],
      "effects": [{ "change": "unlink", "link": "guest", "from": "actor", "event": "collected" },
                  { "change": "remove", "what": { "held": "test:ticket" }, "event": "gave_the_ticket_back" }] }
  }
}"#;

/// #8297: a world of three Souls at content's card table (thing 100), each a `player` in joining order 51, 52, 53; 52
/// holds the turn and 51 `top` (its card is on top). Body 2 (Soul 51) holds the table's hand (thing 10) in one hand and
/// a plank (thing 11, a part it carries) in the other; body 3 (Soul 52) holds its own hand (thing 12). Soul 51 is also
/// a guest of a cloakroom (thing 101) and holds no ticket. The ids: bodies, Souls, the hands and links by name.
struct TableHeld {
    tree: Tree,
    acts: Acts,
    souls: [Id; 3],
    bodies: [Id; 3],
    table: Id,
    links: BTreeMap<&'static str, Id>,
}

fn table_held(cloak_ticket: bool) -> TableHeld {
    table_of(37, cloak_ticket)
}

/// [`table_held`], with `pack` cards in the table's pack.
fn table_of(pack: u64, cloak_ticket: bool) -> TableHeld {
    use replica::encode::Value;
    use replica::ids::{FIXTURE_SCOPE_A, Hash, Purpose};
    use replica::world_model::{FIXTURE_SCOPE_SOULS, parse_kinds, parse_world};
    let table = content_entry("games/card_table");
    let cloak = replica::rules::json::parse(CLOAKROOM).expect("JSON");
    let kinds = parse_kinds(
        "{1: \"t28:ground\", 2: \"place\", 11: [\"body\", \"thing\"]}\n\
         {1: \"t28:walker\", 2: \"family\", 6: {1: [\"thing\"], 2: [\"thing\"]}}\n\
         {1: \"eden:card_table\", 2: \"thing\"}\n\
         {1: \"eden:table_hand\", 2: \"thing\"}\n\
         {1: \"test:plank\", 2: \"thing\"}\n\
         {1: \"test:cloakroom\", 2: \"thing\"}\n\
         {1: \"test:ticket\", 2: \"thing\"}",
    )
    .expect("kinds");
    let link = |id: u64, ty: &str, soul: u64, thing: u64| {
        format!("{{1: {id}, 2: \"{ty}\", 3: [{soul}, {thing}], 4: 1, 5: \"everyone\"}}")
    };
    let ticket = if cloak_ticket {
        ", {1: 13, 2: \"test:ticket\", 3: 2, 4: 1}"
    } else {
        ""
    };
    let world = format!(
        "{{1: [51, 52, 53], 2: {{}}, 3: [{{1: 1, 2: \"t28:ground\"}}, {{1: 2, 2: \"t28:walker\", 3: 1}}, \
         {{1: 3, 2: \"t28:walker\", 3: 1}}, {{1: 4, 2: \"t28:walker\", 3: 1}}, {{1: 100, 2: \"eden:card_table\", 3: 1, 6: {{28: {pack}, 30: 1}}}}, \
         {{1: 101, 2: \"test:cloakroom\", 3: 1}}, {{1: 10, 2: \"eden:table_hand\", 3: 2, 4: {hand}, 6: {{28: 4}}}}, \
         {{1: 11, 2: \"test:plank\", 3: 2, 4: 2}}, {{1: 12, 2: \"eden:table_hand\", 3: 3, 4: 1}}{ticket}], \
         4: [{}, {}, {}, {}, {}, {}]}}",
        link(300, "eden:player", 51, 100),
        link(301, "eden:player", 52, 100),
        link(302, "eden:player", 53, 100),
        link(303, "eden:turn", 52, 100),
        link(304, "eden:top", 51, 100),
        link(305, "test:guest", 51, 101),
        hand = if cloak_ticket { 2 } else { 1 },
    );
    let (tree, rules) = Tree::load(&parse_world(&kinds, &world).expect("a world")).expect("loads");
    let zone = Id::new(FIXTURE_SCOPE_A, 1).unwrap();
    let pinned: Vec<Value> = rules
        .kinds
        .keys()
        .map(|k| Value::Text(Name::new(k).expect("a name")))
        .collect();
    let bytes = replica::encode::encode(&Value::Map(BTreeMap::from([
        (
            1,
            Value::Bytes(Hash::of(Purpose::Fixture, b"souls/8297-leave/1").to_bytes()),
        ),
        (2, Value::Bytes(replica::effects::schema_hash().to_bytes())),
        (3, Value::Bytes(zone.scope().0.to_vec())),
        (4, zone.to_value()),
        (5, Value::Uint(0)),
        (6, Value::Array(pinned)),
        (7, Value::Array(Vec::new())),
    ])))
    .expect("bytes");
    let header = Header::read(&bytes).expect("a header");
    let a = |n| Id::new(FIXTURE_SCOPE_A, n).unwrap();
    let soul = |n| Id::new(FIXTURE_SCOPE_SOULS, n).unwrap();
    let acts = Acts::new(
        Json::object([
            ("eden:card_table", table),
            ("eden:table_hand", content_entry("games/table_hand")),
            ("test:cloakroom", cloak),
        ]),
        Vec::new(),
        header,
        Scope([0x28; 16]),
    );
    TableHeld {
        tree,
        acts,
        souls: [soul(51), soul(52), soul(53)],
        bodies: [a(2), a(3), a(4)],
        table: a(100),
        links: BTreeMap::from([
            ("player51", a(300)),
            ("player52", a(301)),
            ("player53", a(302)),
            ("turn52", a(303)),
            ("top51", a(304)),
            ("guest51", a(305)),
        ]),
    }
}

/// #9990: a creator's kind with two parts, where each of ten acts for one gives the other, and the other way round: every
/// act leads to ten more. However many there are, one refusal asks about a fixed number of them and says to choose
/// another act. (Without that number it asks about 10 + 100 + 1,000 + 10,000.)
#[test]
fn i9990_one_refusal_asks_about_a_fixed_number_of_acts() {
    let w = table_held(false);
    let forms: Vec<String> = (0..10)
        .flat_map(|n| [("a", n, "right", "left"), ("b", n, "left", "right")])
        .map(|(name, n, has, gives)| {
            format!(
                r#""{name}{n}": {{"who": {{"link": "{has}"}}, "starts": "act", "steps": [], "needs": [],
                    "effects": [{{"change": "link", "link": "{gives}", "from": "actor", "event": "e"}}]}}"#
            )
        })
        .collect();
    let entry = replica::rules::json::parse(&format!(
        r#"{{"kind": "test:relay", "forms": {{{}}}}}"#,
        forms.join(", ")
    ))
    .expect("JSON");
    let asked = std::cell::Cell::new(0);
    let on = ways::On {
        tree: &w.tree,
        bodies: None,
        near: &Default::default(),
        now: 0,
        out: &Default::default(),
        asked: &asked,
        deep: 0,
    };
    let act = ways::Act {
        body: w.bodies[0],
        node: w.table,
        entry: &entry,
        form: "a0",
        args: &Default::default(),
    };
    let who = "who may: its right, and it has none now";
    let told = w
        .acts
        .with_a_way(on, act, Told::from(refusal("not-permitted", who)));
    let words = told.refusal.detail;
    println!("#9990 {} acts asked about: {words}", asked.get());
    assert_eq!(asked.get(), ways::ASKS);
    assert!(
        words.starts_with(who) && words.ends_with("; next: choose another act"),
        "{words}"
    );
    assert_eq!(told.next, None);
}

/// Every change `out` writes.
fn changes_of(out: &[Effect]) -> Vec<replica::effects::Change> {
    out.iter()
        .flat_map(|e| match &e.body {
            Body::Changes(c) => c.iter().map(|r| r.change.clone()).collect(),
            _ => Vec::new(),
        })
        .collect()
}

/// #8297: what Soul 51 leaving the table by any way must write, as the table's own `leave`: its `top` passed to the
/// next player (Soul 52), its `player` link down, the table's hand it holds (thing 10) removed, and nothing else it
/// holds touched (the plank, thing 11, a part it carries, stays in its hand); the other players' links and hands
/// are left as they were, and its other links but `also_down`.
fn left_the_table_as_its_own_leave(
    w: &TableHeld,
    changes: &[replica::effects::Change],
    also_down: &[&str],
) {
    use replica::effects::Change;
    use replica::encode::Value;
    let a = |n| Id::new(replica::ids::FIXTURE_SCOPE_A, n).unwrap();
    assert!(
        changes.contains(&Change::Remove { node: a(10) }),
        "the table's hand is taken back: {changes:?}"
    );
    assert!(
        !changes.contains(&Change::Remove { node: a(11) }),
        "a carried part is kept: {changes:?}"
    );
    assert!(
        !changes.contains(&Change::Remove { node: a(12) }),
        "another player's hand is kept"
    );
    // #8854: the four cards it still held go back to the pack (37) with it, and into nothing else.
    let counts: Vec<(Id, u64, Value)> = changes
        .iter()
        .filter_map(|c| match c {
            Change::Set {
                node, field, to, ..
            } => Some((*node, *field, to.clone())),
            _ => None,
        })
        .collect();
    assert_eq!(
        counts,
        vec![(a(10), 28, Value::Uint(0)), (w.table, 28, Value::Uint(41))],
        "its cards are back in the pack"
    );
    for gone in ["top51", "player51"] {
        assert!(
            changes.contains(&Change::Unlink {
                link: w.links[gone]
            }),
            "{gone} down: {changes:?}"
        );
    }
    for kept in ["turn52", "player52", "player53", "guest51"]
        .into_iter()
        .filter(|k| !also_down.contains(k))
    {
        assert!(
            !changes.contains(&Change::Unlink {
                link: w.links[kept]
            }),
            "{kept} kept: {changes:?}"
        );
    }
    let top_to: Vec<Id> = changes
        .iter()
        .filter_map(|c| match c {
            Change::Link { ty, ends, .. } if ty.as_str() == "eden:top" => Some(ends[0]),
            _ => None,
        })
        .collect();
    assert_eq!(top_to, vec![w.souls[1]], "top goes to the next player");
    assert_eq!(
        changes
            .iter()
            .filter(|c| matches!(c, Change::Unlink { .. }))
            .count(),
        2 + also_down.len(),
        "each link down once: {changes:?}"
    );
}

/// What [`Acts::untie`] ends when the bodies of the Souls `who` (51, 52 and 53 by place) have all left the seats their
/// ties hold, in one tick.
fn untied(w: &mut TableHeld, who: &[usize]) -> Untied {
    let generated = testworld::generate(1, 0).expect("the synthetic world");
    let imported = import_eden::load(&generated.text).expect("the imported world");
    let header = import_eden::header(imported.nodes["world"], &imported.rules).unwrap();
    let town = Town::new(
        imported.tree,
        imported.nodes["ground"],
        Doors::new(header, imported.rules, 0),
    )
    .expect("the town");
    // The world's bodies, nobody in any seat: each body has left the seat its tie holds.
    let bodies = Bodies::new(town, 50_000).expect("the bodies");
    w.acts.tied = true;
    for &k in who {
        w.acts.ties.insert(
            w.bodies[k],
            Tie {
                node: w.table,
                on: w.table,
                slot: 1 + k as u64,
                links: ["eden:player", "eden:turn", "eden:top"]
                    .map(str::to_owned)
                    .to_vec(),
                soul: w.souls[k],
                seated: true,
                stand: false,
                own: false,
                sets: Vec::new(),
                near: None,
                placeless: false,
                began: None,
            },
        );
    }
    let out = w.acts.untie(&w.tree, Some(&bodies), 1_000);
    assert!(w.acts.ties.is_empty(), "the ties are over");
    out
}

/// The table's links `changes` leave, in order: each its type and who holds it. A link is taken down once, and only
/// while it is there; a thing is removed once.
fn links_after(w: &TableHeld, changes: &[replica::effects::Change]) -> Vec<(String, Id)> {
    use replica::effects::Change;
    let mut at: BTreeMap<Id, (String, Id)> = w
        .tree
        .links_at(w.table)
        .iter()
        .map(|l| (l.link, (w.tree.ty(l).as_str().to_owned(), l.other)))
        .collect();
    let mut removed = BTreeSet::new();
    for c in changes {
        match c {
            Change::Link { link, ty, ends, .. } => {
                let held = at.values().any(|(t, _)| t == ty.as_str());
                assert!(!held, "{} held twice: {changes:?}", ty.as_str());
                at.insert(*link, (ty.as_str().to_owned(), ends[0]));
            }
            Change::Unlink { link } => {
                assert!(
                    at.remove(link).is_some(),
                    "{link:?} was not there: {changes:?}"
                );
            }
            Change::Remove { node } => assert!(removed.insert(*node), "removed twice: {changes:?}"),
            // #8854: its cards put back in the pack.
            Change::Set { field: 28, .. } => {}
            other => panic!("an unexpected change: {other:?}"),
        }
    }
    let mut left: Vec<(String, Id)> = at.into_values().collect();
    left.sort();
    left
}

/// #8297: a player who walks off the table, or stands up by another act (the body's own rise, a form of another
/// thing), leaves its seat by another act than the table's `leave`: the world ends its tie and leaves the table as
/// its own `leave` would. Before, its links were only taken down: it kept the table's hand, and with `top` gone the
/// round stuck once the pile was full.
#[test]
fn i8297_a_player_who_leaves_its_seat_by_another_act_leaves_the_table_as_its_own_leave() {
    let mut w = table_held(false);
    let out = untied(&mut w, &[0]);
    left_the_table_as_its_own_leave(&w, &changes_of(&out.written), &[]);
}

/// #8297: two players who leave in the same tick: the first passes `top` to the second, who is leaving too, so the
/// second passes it on again with its own turn. Both links are with the player who stays, never with one who has gone.
#[test]
fn i8297_two_players_who_leave_in_one_tick_pass_everything_to_the_one_who_stays() {
    let mut w = table_held(false);
    let out = untied(&mut w, &[0, 1]);
    let s53 = w.souls[2];
    assert_eq!(
        links_after(&w, &changes_of(&out.written)),
        vec![
            ("eden:player".to_owned(), s53),
            ("eden:top".to_owned(), s53),
            ("eden:turn".to_owned(), s53),
        ]
    );
}

/// #8297: every player leaving in the same tick leaves no link at the table, so the next to sit in can deal.
#[test]
fn i8297_every_player_leaving_in_one_tick_leaves_no_link_at_the_table() {
    let mut w = table_held(false);
    let out = untied(&mut w, &[0, 1, 2]);
    assert_eq!(links_after(&w, &changes_of(&out.written)), vec![]);
}

/// #8297: a player whose Soul goes away is taken out of the table as its own `leave` would (#6485), the hand it was
/// dealt taken back with it. The cloakroom it is a guest of is left too, its leave taking a ticket back.
#[test]
fn i8297_an_away_player_leaves_the_table_as_its_own_leave() {
    let mut w = table_held(false);
    let out = w
        .acts
        .away_leaves(&w.tree, w.souls[0], w.bodies[0], 0, 1_000);
    left_the_table_as_its_own_leave(&w, &member_gone(&out).1, &["guest51"]);
}

/// #8297: a retired player leaves the table as its own `leave` would: the hand is taken back, not set down where it
/// stood, and `top` goes to the next player. It leaves the cloakroom as the cloakroom's own leave would too, holding
/// no ticket: only its `guest` link is taken down.
#[test]
fn i8297_a_retired_player_leaves_the_table_as_its_own_leave() {
    let mut w = table_held(false);
    let out = w
        .acts
        .retire_leaves(&w.tree, w.souls[0], w.bodies[0], 1_000);
    left_the_table_as_its_own_leave(&w, &changes_of(&out), &["guest51"]);
}

/// #10978: the table's `player` link kept only while near it too (`within_mm`), a retired player's own leave has taken it
/// down already: it is taken down once, and the table is left as ever. Twice, the world refused the whole leave.
#[test]
fn i10978_a_retired_players_link_with_a_distance_is_taken_down_once() {
    let mut plain = table_held(false);
    let (soul, body) = (plain.souls[0], plain.bodies[0]);
    let before = changes_of(&plain.acts.retire_leaves(&plain.tree, soul, body, 1_000));
    let mut w = table_held(false);
    let taken = |v: &mut Json, key: &str| match v {
        Json::Obj(all) => std::mem::replace(
            &mut all.iter_mut().find(|(k, _)| k == key).expect("there").1,
            Json::Null,
        ),
        _ => panic!("an object"),
    };
    fn put(v: &mut Json, key: &str, to: Json) {
        let Json::Obj(all) = v else {
            panic!("an object")
        };
        all.retain(|(k, _)| k != key);
        all.push((key.to_owned(), to));
    }
    let mut table = content_entry("games/card_table");
    let mut links = taken(&mut table, "links");
    let mut player = taken(&mut links, "player");
    put(&mut player, "within_mm", Json::Int(3_000));
    put(&mut links, "player", player);
    put(&mut table, "links", links);
    let mut kinds = (*w.acts.kinds).clone();
    put(&mut kinds, "eden:card_table", table);
    w.acts.kinds = Arc::new(kinds);
    let out = changes_of(&w.acts.retire_leaves(&w.tree, soul, body, 1_000));
    let player = replica::effects::Change::Unlink {
        link: w.links["player51"],
    };
    assert_eq!(out.iter().filter(|c| **c == player).count(), 1, "{out:?}");
    assert_eq!(out, before);
}

/// #10978: a thing's one leave without a step is done for a holder that walked off only when all it does is set fields
/// and end that link. One that also links, counts or ends another link sets nothing: it is never done by half.
#[test]
fn i10978_a_leave_that_does_more_than_set_fields_is_not_done_by_half() {
    let stand = |more: &str| {
        let entry = format!(
            r#"{{ "format": "souls-entry/1", "kind": "test:stand", "owner": "thing",
              "state": {{ "tune": {{ "n": 28, "type": "int", "unit": "count", "default": 0, "min": 0, "max": 9, "audience": {{ "rule": "everyone" }} }},
                "paid": {{ "n": 29, "type": "int", "unit": "count", "default": 0, "min": 0, "max": 9, "audience": {{ "rule": "everyone" }} }} }},
              "links": {{ "player": {{ "n": 1, "from": "body", "most": 1, "within_mm": 1000, "audience": {{ "rule": "everyone" }} }},
                "patron": {{ "n": 2, "from": "body", "most": 1, "audience": {{ "rule": "everyone" }} }} }},
              "forms": {{ "stop": {{ "who": {{ "link": "player" }}, "starts": "act", "needs": [], "steps": [], "effects": [
                {{ "change": "set", "field": "tune", "to": 0, "event": "stopped" }},{more}
                {{ "change": "unlink", "link": "player", "from": "actor", "event": "stepped_away" }}] }} }} }}"#
        );
        about_leave_sets(
            &replica::rules::json::parse(&entry).expect("JSON"),
            "player",
        )
    };
    let silent = (28, replica::encode::Value::Uint(0));
    assert_eq!(stand(""), vec![silent.clone()]);
    let set = r#"{ "change": "set", "field": "paid", "to": 1, "event": "paid" },"#;
    assert_eq!(
        stand(set),
        vec![silent, (29, replica::encode::Value::Uint(1))]
    );
    for more in [
        r#"{ "change": "set", "field": "paid", "by": 1, "event": "paid" },"#,
        r#"{ "change": "link", "link": "patron", "from": "actor", "event": "thanked" },"#,
        r#"{ "change": "unlink", "link": "patron", "from": "actor", "event": "let_go" },"#,
    ] {
        assert_eq!(stand(more), vec![], "{more}");
    }
}

/// #8854: a pack with room for two of the four cards a retired or away player holds takes the two; the hand keeps the
/// rest and is not removed, and the player is out of the table all the same.
#[test]
fn i8854_what_does_not_fit_stays_in_the_hand_of_a_player_who_is_gone() {
    use replica::effects::Change;
    use replica::encode::Value;
    let hand = Id::new(replica::ids::FIXTURE_SCOPE_A, 10).unwrap();
    for away in [false, true] {
        let mut w = table_of(50, false);
        let (soul, body) = (w.souls[0], w.bodies[0]);
        let changes = changes_of(&if away {
            w.acts.away_leaves(&w.tree, soul, body, 0, 1_000)
        } else {
            w.acts.retire_leaves(&w.tree, soul, body, 1_000)
        });
        let counts: Vec<(Id, Value)> = changes
            .iter()
            .filter_map(|c| match c {
                Change::Set { node, to, .. } => Some((*node, to.clone())),
                _ => None,
            })
            .collect();
        assert_eq!(
            counts,
            vec![(hand, Value::Uint(2)), (w.table, Value::Uint(52))],
            "away {away}"
        );
        assert!(
            !changes.contains(&Change::Remove { node: hand }),
            "the hand is kept, away {away}: {changes:?}"
        );
        assert!(changes.contains(&Change::Unlink {
            link: w.links["player51"]
        }));
    }
}

/// #8297 on a thing that is not a game: a guest of a cloakroom whose Soul retires, or goes away, gives its ticket back as
/// the cloakroom's own `collect` would, and keeps what else it holds (the plank).
#[test]
fn i8297_a_guest_who_retires_or_goes_away_gives_a_cloakrooms_ticket_back() {
    use replica::effects::Change;
    let a = |n| Id::new(replica::ids::FIXTURE_SCOPE_A, n).unwrap();
    for away in [false, true] {
        let mut w = table_held(true);
        let (soul, body) = (w.souls[0], w.bodies[0]);
        let changes = changes_of(&if away {
            w.acts.away_leaves(&w.tree, soul, body, 0, 1_000)
        } else {
            w.acts.retire_leaves(&w.tree, soul, body, 1_000)
        });
        assert!(
            changes.contains(&Change::Remove { node: a(13) }),
            "the ticket, away {away}: {changes:?}"
        );
        assert!(changes.contains(&Change::Unlink {
            link: w.links["guest51"]
        }));
        assert!(
            !changes.contains(&Change::Remove { node: a(11) }),
            "the plank is kept, away {away}"
        );
    }
}

/// #8297: what a leave takes back stays where it is while a form's run has it in use, as the form's own removal leaves
/// it, and once the world's write of the leave was refused too often: then only the links are taken down.
#[test]
fn i8297_a_leave_takes_nothing_back_that_is_in_use_or_once_its_write_was_refused_too_often() {
    use replica::effects::Change;
    let ticket = Id::new(replica::ids::FIXTURE_SCOPE_A, 13).unwrap();
    for refused in [false, true] {
        let mut w = table_held(true);
        let (soul, body) = (w.souls[0], w.bodies[0]);
        let guest = w.links["guest51"];
        let cloakroom = w.tree.link(guest).expect("the guest link").1[1];
        let effects = w
            .acts
            .own_leave(&w.tree, cloakroom, soul, body)
            .expect("its leave takes a ticket back");
        let mut written = Vec::new();
        sim::forms::leave_links(
            &w.tree,
            cloakroom,
            soul,
            body,
            &effects,
            w.acts.forms.amounts(),
            if refused {
                &[]
            } else {
                std::slice::from_ref(&ticket)
            },
            &mut written,
            &mut w.acts.mint,
            1_000,
            refused.then(|| Refusal {
                name: "away-leave-unwritten",
                detail: String::new(),
            }),
        );
        assert_eq!(
            changes_of(&written),
            vec![Change::Unlink { link: guest }],
            "refused {refused}"
        );
    }
}

#[test]
/// #8585: `has` keeps only things whose entry declares a state field of that name, as the TypeScript rules' (form-rules)
/// `selectThing` and `replica::rules` read it (a pitcher's pour into the nearest thing that holds water, past a nearer
/// one that holds none: the pitcher's case file plays the same scene through both rules).
fn a_thing_selector_with_has_takes_only_things_with_the_field() {
    let generated = testworld::generate(1, 0).expect("the synthetic world");
    let imported = import_eden::load(&generated.text).expect("the imported world");
    let tree = &imported.tree;
    let ground = imported.nodes["ground"];
    let kids: Vec<Id> = tree
        .children(tree.handle(ground).unwrap())
        .unwrap()
        .iter()
        .filter_map(|&h| tree.node(h))
        .filter(|n| n.place().is_some())
        .map(|n| n.id())
        .collect();
    let this = kids[0];
    let nobody = Id::new(Scope([0xc9; 16]), 1).unwrap();
    let kind_of = |id: Id| plain(tree.node(tree.handle(id).unwrap()).unwrap().kind()).to_owned();
    let sel = |has: Option<Json>| {
        let mut o = vec![
            ("of".into(), Json::Str("things".into())),
            ("in".into(), Json::Str("parent".into())),
            ("anchor".into(), Json::Str("this".into())),
            ("order".into(), Json::Str("nearest".into())),
            ("rank".into(), Json::Int(1)),
        ];
        if let Some(h) = has {
            o.push(("has".into(), h));
        }
        Json::Obj(o)
    };
    let pick = |kinds: &Json, select: &Json| {
        select_thing(tree, kinds, &OnceLock::new(), select, this, nobody, None)
    };
    let Ok(Some(nearest)) = pick(&Json::Null, &sel(None)) else {
        panic!("a nearest thing")
    };
    // The nearest thing of another kind than the nearest's: the one that holds water.
    let (ranked, _) = ranked_things(
        tree,
        &Json::Null,
        &OnceLock::new(),
        &sel(None),
        this,
        nobody,
        None,
    )
    .expect("a selector read");
    let wet = ranked
        .iter()
        .map(|(_, id)| *id)
        .find(|&id| kind_of(id) != kind_of(nearest))
        .expect("a thing of another kind");
    let entry = |state: Json| Json::Obj(vec![("state".into(), state)]);
    let water = Json::Obj(vec![(
        "water".into(),
        Json::Obj(vec![("n".into(), Json::Int(1))]),
    )]);
    let kinds = Json::Obj(vec![
        (kind_of(nearest), entry(Json::Obj(Vec::new()))),
        (kind_of(wet), entry(water)),
    ]);
    let has = sel(Some(Json::Str("water".into())));
    assert_eq!(
        pick(&kinds, &has),
        Ok(Some(wet)),
        "past the nearer thing with no water"
    );
    assert_eq!(
        pick(&kinds, &sel(None)),
        Ok(Some(nearest)),
        "without has: the nearest"
    );
    assert_eq!(
        pick(&kinds, &sel(Some(Json::Str("sand".into())))),
        Ok(None),
        "a field no thing has: nothing selected"
    );
    assert_eq!(pick(&Json::Null, &has), Ok(None), "no entry: no field");
    assert_eq!(
        pick(&kinds, &sel(Some(Json::Int(1)))),
        Err(()),
        "a has that is not a name is not read"
    );
    // The refusal's words name the field.
    let (words, _) = sought("into", &has, &kinds, (false, false), None, None);
    assert!(
        words.starts_with("into: nothing that holds water "),
        "{words}"
    );
}

/// #9048: a ride with one seat that runs, a rider in it and a can in the rider's hand, from the synthetic world: the
/// seat's run 5 m east and back at 1 m/s, 10 s at each end, laid on the ride as a served world lays it
/// (`F_SEAT_COURSES`). → the tree, the entries, the rider and the can.
fn a_rider_holding_a_can() -> (replica::tree::Tree, Json, Id, Id) {
    a_ride_carrying(0, false)
}

/// The ride of [`a_rider_holding_a_can`] turned `yaw` mdeg, its run laid along its own x; in its place a rider with a
/// can in its hand, or (`on_a_box`) a box with a can standing on it (in no slot of the box). → the tree, the entries,
/// the one in the ride's place and the can.
fn a_ride_carrying(yaw: i64, on_a_box: bool) -> (replica::tree::Tree, Json, Id, Id) {
    use replica::effects::{Actor, Body, Cause, ChangeRec, Effect, Envelope, Rest};
    use replica::encode::{Value, encode};
    use replica::schedule::course::{Course, Shape, Station};
    const S: Micros = 1_000_000;
    let generated = testworld::generate(1, 0).expect("the synthetic world");
    let mut facts = replica::rules::json::parse(&generated.text).unwrap();
    let Json::Obj(top) = &mut facts else {
        panic!("facts")
    };
    let kind = |r: &str, name: &str, n: u64| {
        replica::rules::json::parse(&format!(
            r#"{{"ref":"{r}","hash":"{n:064x}","name":"{name}","form":"point","layer":"solid","door":false,"mesh":false,"slots":1}}"#
        ))
        .unwrap()
    };
    let (x, z) = (5_000, -6_000);
    for (key, value) in top.iter_mut() {
        match (key.as_str(), value) {
            ("kinds", Json::Arr(a)) => {
                a.push(kind("test-ride@1", "test:ride", 0x9048_0001));
                a.push(kind("test-rider@1", "test:rider", 0x9048_0002));
                a.push(kind("test-can@1", "test:can", 0x9048_0003));
            }
            ("things", Json::Arr(a)) => {
                for t in [
                    format!(
                        r#"{{"id":"ride","def":"test-ride@1","ref":"test-ride@1","parent":null,"pose":[{x},0,{z},{yaw}],"world":[{x},0,{z},{yaw}],"scale_ppm":1000000,"name":"ride","slots":[{{"n":1,"at":[0,450,0],"yaw":0}}]}}"#
                    ),
                    format!(
                        r#"{{"id":"rider","def":"test-rider@1","ref":"test-rider@1","parent":"ride","slot":{{"n":1}},"pose":[0,0,0,0],"world":[{x},450,{z},0],"scale_ppm":1000000,"name":"rider","slots":[{{"n":0,"at":[300,600,200],"yaw":0}}]}}"#
                    ),
                    if on_a_box {
                        r#"{"id":"can","def":"test-can@1","ref":"test-can@1","parent":"rider","pose":[300,600,200,0],"world":[0,0,0,0],"scale_ppm":1000000,"name":"can"}"#.to_owned()
                    } else {
                        format!(
                            r#"{{"id":"can","def":"test-can@1","ref":"test-can@1","parent":"rider","slot":{{"n":0}},"pose":[300,600,200,0],"world":[{},1050,{},0],"scale_ppm":1000000,"name":"can"}}"#,
                            x + 300,
                            z + 200
                        )
                    },
                ] {
                    a.push(replica::rules::json::parse(&t).unwrap());
                }
            }
            _ => {}
        }
    }
    let imported = import_eden::load(&facts.to_json()).expect("the imported world");
    let (ride, rider, can) = (
        imported.nodes["ride"],
        imported.nodes["rider"],
        imported.nodes["can"],
    );
    let header = import_eden::header(imported.nodes["world"], &imported.rules).unwrap();
    let mut tree = imported.tree;
    let course = Course {
        stations: vec![
            // the seat's own point in the ride's frame at each end
            Station {
                at: Vec3::new(0, 450_000, 0),
                dwell: 10 * S,
            },
            Station {
                at: Vec3::new(5_000_000, 450_000, 0),
                dwell: 10 * S,
            },
        ],
        shape: Shape::ThereAndBack,
        speed: 1_000_000,
        t0: 0,
        within: 1_000 * S,
        going: Default::default(),
    };
    let runs = Value::Map(BTreeMap::from([(1, course.to_value())]));
    let effect = Effect {
        envelope: Envelope {
            sequence: tree.to_state().next,
            at: 0,
            cause: Cause::World,
            actor: Actor::World,
            audience: replica::world_model::Audience::Everyone,
            node: ride,
        },
        body: Body::Changes(vec![ChangeRec {
            change: replica::effects::Change::Set {
                node: ride,
                field: replica::schedule::F_SEAT_COURSES,
                to: runs,
                by: None,
            },
            rest: Rest::new(),
        }]),
        events: None,
        rest: Rest::new(),
    };
    let part = encode(&Value::Map(BTreeMap::from([
        (1, Value::Bytes(header.hash().to_bytes())),
        (2, Value::Array(vec![effect.to_value()])),
    ])))
    .unwrap();
    tree.apply(&header, &replica::effects::Part::read(&part).unwrap())
        .expect("the ride's run laid");
    let node = |id: Id| tree.node(tree.handle(id).unwrap()).unwrap();
    let kinds = Json::Obj(vec![(
        plain(node(ride).kind()).to_owned(),
        replica::rules::json::parse(r#"{"points":{"by":{"role":"stand","at_mm":[0,0,-800]}},"slots":{"place":{"admits":"body","at_mm":[0,450,0],"stand":"by"}}}"#).unwrap(),
    )]);
    assert_eq!(
        node(rider).parent(),
        Some(ride),
        "the rider in the ride's place"
    );
    assert_eq!(
        node(can).parent(),
        Some(rider),
        "the can in the rider's hand"
    );
    (tree, kinds, rider, can)
}

/// #9048 review: on a ride turned a quarter round, its run laid along its own x, a can standing on a box in the ride's
/// place (in no slot of the box) is read ([`Sight::read`]) where the run has it: the step, in the zone's frame, is
/// turned back through the ride's turn into the box's frame ([`step_in`]), and the box's place carries it out again.
#[test]
fn i9048_a_can_on_a_box_on_a_turned_ride_is_read_where_the_run_has_it() {
    let (tree, kinds, boxed, can) = a_ride_carrying(90_000, true);
    let still = |id| world_at(&tree, id).unwrap();
    let toward = BTreeMap::new();
    let planning = RefCell::new(Planning::default());
    let makes = RefCell::new(Makes::default());
    let near = |a: Vec3, b: Vec3| {
        (a.x - b.x).abs() <= 10 && (a.y - b.y).abs() <= 10 && (a.z - b.z).abs() <= 10
    };
    for now in [0, 20_000_000] {
        let step = running_step(&tree, &kinds, boxed, now).unwrap();
        if now > 0 {
            // A quarter turn puts the ride's own x across the zone's z: 5 m of run, none of it along the zone's x.
            assert!(
                step.x.abs() <= 10 && (step.z.abs() - 5_000_000).abs() <= 10,
                "{step:?}"
            );
        }
        let sight = Sight {
            bodies: Arc::new(BTreeMap::new()),
            carrying: Arc::new(BTreeSet::new()),
            tree: &tree,
            split: None,
            builds: Arc::new(BTreeMap::new()),
            kind: Name::new("souls:body").unwrap(),
            kinds: &kinds,
            closed: closed_of(&kinds),
            toward: &toward,
            asked: RefCell::new(BTreeMap::new()),
            context: BTreeMap::new(),
            walks: BTreeMap::new(),
            approaches: Default::default(),
            swing_sets: Default::default(),
            sit_walks: BTreeMap::new(),
            goals: BTreeSet::new(),
            over: BTreeSet::new(),
            by_place: BTreeMap::new(),
            walk_moves: BTreeMap::new(),
            planning: &planning,
            makes: &makes,
            near: BTreeMap::new(),
            marks: BTreeMap::new(),
            now,
            map: Arc::new(Versions::default()),
        };
        if now == 0 {
            // At the run's start it is where the tree has it, and the host reads it from there.
            assert!(sight.read(can).is_none());
            continue;
        }
        let seen = sight.read(can).expect("the can on the box is read");
        assert_eq!(seen.parent, Some(boxed));
        let at = carried(&tree, seen.parent, seen.position).unwrap();
        let want = still(can).plus(step).unwrap();
        assert!(
            near(at, want),
            "the can read at {at:?}, the run has it at {want:?} at {now} µs"
        );
        assert!(
            near(node_where(&tree, &kinds, can, now).unwrap(), want),
            "node_where at {now} µs"
        );
    }
}

/// #9048: a thing held by a rider is where the rider's seat runs to, plus its own offset from the rider, as the tree has
/// that offset: [`node_where`], and so [`running_step`] (which the walk's target, the arm check and the hand step read)
/// and the `here` index ([`Here::of`], built at the same time). At the run's start the seat is at its still point and
/// so is the can; 20 s in, at the far end of the run, both are 5 m east, and the can is the rider's place plus its offset.
#[test]
fn i9048_a_held_things_place_is_its_riders_plus_its_offset() {
    let (tree, kinds, rider, can) = a_rider_holding_a_can();
    let still = |id| world_at(&tree, id).unwrap();
    let offset = still(can).minus(still(rider)).unwrap();
    assert_ne!(offset, Vec3::ZERO, "the can is off the rider");
    for (now, east) in [(0, 0), (20_000_000, 5_000_000)] {
        let rider_at = node_where(&tree, &kinds, rider, now).unwrap();
        let can_at = node_where(&tree, &kinds, can, now).unwrap();
        assert_eq!(
            rider_at,
            still(rider).plus(Vec3::new(east, 0, 0)).unwrap(),
            "the rider {east} µm east of its place's still point at {now} µs"
        );
        assert_eq!(
            can_at,
            rider_at.plus(offset).unwrap(),
            "the can is the rider's place plus its offset at {now} µs"
        );
        assert_eq!(
            running_step(&tree, &kinds, can, now),
            running_step(&tree, &kinds, rider, now),
            "the can moves by its rider's step"
        );
        let here = Here::of(&tree, &kinds, now);
        let h = tree.handle(can).unwrap();
        assert!(
            here.near(can_at).any(|(c, p, _)| *c == h && *p == can_at),
            "the here index places the can where it is at {now} µs"
        );
    }
}

/// #9046: a thing waits on the place-classes jobs out that judge it, never on later jobs of other things; the
/// edit checker gone, on none.
#[test]
fn a_thing_waits_only_on_the_place_classes_jobs_that_judge_it() {
    let id = |n| Id::new(replica::ids::Scope([0xab; 16]), n).unwrap();
    let (a, b, c) = (id(1), id(2), id(3));
    let mut out = PlacesOut::default();
    out.sent(&BTreeSet::from([a]));
    out.sent(&BTreeSet::from([b]));
    assert!(out.judging(a) && out.judging(b) && !out.judging(c));
    out.back(false);
    assert!(!out.judging(a), "its job back while a later one is out");
    assert!(out.judging(b));
    out.sent(&BTreeSet::from([c]));
    out.back(false);
    assert!(!out.judging(b) && out.judging(c));
    out.back(false);
    out.back(false);
    assert!(!out.judging(c), "an answer with none out changes nothing");
    out.sent(&BTreeSet::from([a, b]));
    out.back(true);
    assert!(!out.judging(a) && !out.judging(b), "the checker gone");
}

/// A thing the asker names is held to the conditions of one the world picks: for every thing of a world, in rooms on two
/// floors and out on the ground, in a closed container and in the open, and for selectors of every set, the one may be
/// named exactly when the other may be picked. Where the form walks to the thing, how far off it is is not asked. One
/// of a kind the selector does not list may be named where the form's use of it tells what it has to be: every one that
/// declares the field an amount is moved into, every one put into a place or taken out of this thing. An amount is
/// drawn out of the kinds it lists alone.
#[test]
fn a_thing_may_be_named_when_it_may_be_picked() {
    let generated = testworld::generate(1, 0).expect("the synthetic world");
    let imported = import_eden::load(&generated.text).expect("the imported world");
    let tree = &imported.tree;
    let nobody = Id::new(Scope([0xc9; 16]), 1).unwrap();
    let node = |id: Id| tree.node(tree.handle(id).unwrap()).unwrap();
    let all: Vec<Id> = imported.nodes.values().copied().collect();
    let things: Vec<Id> = all
        .iter()
        .copied()
        .filter(|id| *id != tree.node(tree.root()).unwrap().id() && node(*id).place().is_some())
        .collect();
    // The kind of the first thing that holds another is closed; the kind of the first one with water holds some.
    let holds = |id: &Id| {
        let below = tree.children(tree.handle(*id).unwrap()).unwrap_or(&[]);
        !below.is_empty() && replica::arrival::middle(node(*id).fields()).is_none()
    };
    let shut = plain(node(*things.iter().rev().find(|t| holds(t)).unwrap()).kind()).to_owned();
    let wet = plain(node(things[0]).kind()).to_owned();
    // Another kind declares water too, and no selector lists it.
    let sort = |t: &Id| plain(node(*t).kind()).to_owned();
    let sorts: BTreeSet<String> = things.iter().map(sort).collect();
    let damp = (sorts.iter().find(|k| **k != shut && **k != wet)).expect("a third kind");
    let kinds = replica::rules::json::parse(&format!(
        r#"{{"{shut}": {{"closed": {{"audience": {{"rule": "everyone"}}, "fields": []}}}},
            "{damp}": {{"state": {{"water": {{"n": 1}}}}}},
            "{wet}": {{"state": {{"water": {{"n": 1}}}}}}}}"#
    ))
    .unwrap();
    let closed = closed_of(&kinds);
    let used = |select: &str, steps: &str, effect: &str| {
        replica::rules::json::parse(&format!(
            r#"{{"forms": {{"use": {{
              "takes": {{"x": {{"type": "thing", "select": {{"of": "things", "anchor": "this", "order": "nearest",
                "rank": 1, {select}}}}}}},
              "steps": [{steps}],
              "effects": [{effect}]}}}}}}"#
        ))
        .unwrap()
    };
    let gone = r#"{"change": "remove", "what": {"arg": "x"}}"#;
    let poured = r#"{"change": "transfer", "field": "water", "from": "this", "into": {"arg": "x"}, "amount": 1}"#;
    let renamed = r#"{"change": "transfer", "field": "air", "into_field": "water", "from": "this", "into": {"arg": "x"},
      "amount": 1}"#;
    let drawn = r#"{"change": "transfer", "field": "water", "from": {"arg": "x"}, "into": "this", "amount": 1}"#;
    let put = r#"{"change": "reparent", "what": {"arg": "x"}, "into": "top"}"#;
    let taken = r#"{"change": "reparent", "what": {"arg": "x"}, "into": "actor_hand"}"#;
    let form = |select: &str, steps: &str| used(select, steps, gone);
    let named = |entry: &Json, this: Id, x: Id| {
        let args = BTreeMap::from([("x".to_owned(), skills::form_runner::Arg::Node(x))]);
        let who = (this, nobody);
        named_right(
            (tree, Entries::of(&kinds, closed), &[]),
            entry,
            "use",
            &args,
            who,
            (None, None),
            AskedAt::Start(&BTreeMap::from([("x".to_owned(), x)])),
            0,
        )
    };
    let (mut yes, mut no, mut other_floor) = (0, 0, 0);
    let mut beyond = 0;
    let of_wet = |set: &str| format!(r#""in": "{set}", "kind": "{wet}""#);
    let has_water = |set: &str| format!(r#""in": "{set}", "has": "water""#);
    let any = |set: &str| format!(r#""in": "{set}""#);
    // The selector, what the form does with the thing, and the selector whose picks are what may be named.
    for (select, effect, named_of) in [
        (any("this"), gone, any("this")),
        (any("parent"), gone, any("parent")),
        (any("held"), gone, any("held")),
        (any("here"), gone, any("here")),
        (of_wet("here"), gone, of_wet("here")),
        (has_water("here"), gone, has_water("here")),
        (has_water("parent"), gone, has_water("parent")),
        (of_wet("here"), poured, has_water("here")),
        (of_wet("here"), renamed, has_water("here")),
        (of_wet("here"), drawn, of_wet("here")),
        (has_water("here"), drawn, has_water("here")),
        (of_wet("parent"), put, any("parent")),
        (of_wet("this"), taken, any("this")),
        (of_wet("here"), taken, of_wet("here")),
    ] {
        if named_of != select {
            beyond += 1;
        }
        let entry = used(&select, "", effect);
        let picks = form(&named_of, "");
        let takes = picks
            .get("forms")
            .and_then(|f| f.get("use")?.get("takes")?.get("x"));
        let select_of = takes.and_then(|t| t.get("select")).unwrap();
        for this in &things {
            let near = OnceLock::new();
            let (ranked, _) =
                ranked_things(tree, &kinds, &near, select_of, *this, nobody, None).expect("read");
            let picked: BTreeSet<Id> = ranked.iter().map(|(_, id)| *id).collect();
            for x in &all {
                let may = named(&entry, *this, *x);
                // (a thing private to a Soul is never picked; none is here)
                assert_eq!(
                    may.is_ok(),
                    picked.contains(x),
                    "{select} {effect}: {this:?} {x:?} {may:?}"
                );
                match may {
                    Ok(()) => yes += 1,
                    Err(r) => {
                        no += 1;
                        assert_eq!(r.name, NONE_SELECTED, "{r:?}");
                        assert!(r.detail.starts_with("x: "), "{r:?}");
                        assert!(r.detail.contains("; next: "), "{r:?}");
                    }
                }
            }
        }
    }
    println!("named as picked: {yes} may be, {no} may not; {beyond} forms take kinds not listed");
    assert!(yes > 50 && no > 50, "{yes} and {no}");
    // A thing on another floor, within 20 m, is another place's: neither picked nor named, but walked to.
    let floor = |id: Id| replica::select::standing(tree, id).ok().map(|f| f.0);
    let walks = form(
        r#""in": "here""#,
        r#"{"step": "walk_to", "point": {"arg": "x"}}"#,
    );
    let stays = form(r#""in": "here""#, "");
    let one = [
        imported.nodes["building/floor-0"],
        imported.nodes["building/floor-1"],
    ];
    for this in things.iter().filter(|t| floor(**t) == Some(one[0])) {
        for x in things.iter().filter(|t| floor(**t) == Some(one[1])) {
            let (Some(a), Some(p)) = (world_at(tree, *this), world_at(tree, *x)) else {
                continue;
            };
            if !within_here(a, p) || named(&walks, *this, *x).is_err() {
                continue;
            }
            other_floor += 1;
            let r = named(&stays, *this, *x).expect_err("another floor");
            assert!(r.detail.contains("not on this floor or ground"), "{r:?}");
            // (neither is carried here, so going to it would end in this refusal again)
            assert!(!r.detail.contains("next: go to it"), "{r:?}");
        }
    }
    assert!(other_floor > 0, "a thing on another floor");
    // #8122: of those, a refusal that found none on this floor names the nearest the selector would pick were it here;
    // and not that one once what holds it is a closed container.
    let mut told = 0;
    for this in things.iter().filter(|t| floor(**t) == Some(one[0])) {
        let kinds_there: BTreeSet<String> = things
            .iter()
            .map(|x| plain(node(*x).kind()).to_owned())
            .collect();
        for kind in &kinds_there {
            let select = replica::rules::json::parse(&format!(
                r#"{{"of": "things", "in": "here", "kind": "{kind}", "anchor": "this", "order": "nearest", "rank": 1}}"#
            ))
            .unwrap();
            let near = OnceLock::new();
            let _ = ranked_things(tree, &kinds, &near, &select, *this, nobody, None).expect("read");
            let nearest = |kinds: &Json| {
                let ours = (tree, kinds, None);
                let closed = crate::closed::Closed::of(kinds.obj().unwrap());
                let told = |id: Id| closed.tells_of(tree, id, Some(nobody));
                let near = (near.get(), &told as &dyn Fn(Id) -> bool);
                off_this_floor(ours, near, &select, *this, nobody, (None, None), 0)
            };
            let elsewhere: Vec<Id> = things
                .iter()
                .copied()
                .filter(|x| plain(node(*x).kind()) == kind && floor(*x) != floor(*this))
                .filter(|x| {
                    within_here(world_at(tree, *this).unwrap(), world_at(tree, *x).unwrap())
                })
                .collect();
            let Some(off) = nearest(&kinds) else {
                continue;
            };
            told += 1;
            assert!(elsewhere.contains(&off.thing), "{kind}");
            let (words, step) = sought("x", &select, &kinds, (false, false), None, Some(&off));
            assert_eq!(step, None, "{words}");
            let it = replica::world_model::show(off.thing);
            assert!(
                words.contains(&format!(
                    "on this floor or ground; the nearest, {it}, is {} m away but not on it; next: ",
                    off.metres
                )),
                "{words}"
            );
            let mine = OffFloor {
                carried: true,
                ..off
            };
            let (words, step) = sought("x", &select, &kinds, (false, false), None, Some(&mine));
            assert_eq!(step, None, "{words}");
            assert!(
                words.starts_with(&format!("x: {it}, which you carry, is not on this floor")),
                "{words}"
            );
            let holder = plain(node(node(off.thing).parent().unwrap()).kind()).to_owned();
            let closed = replica::rules::json::parse(&format!(
                r#"{{"{holder}": {{"closed": {{"audience": {{"rule": "everyone"}}, "fields": []}}}}}}"#
            ))
            .unwrap();
            let other = nearest(&closed).map(|o| o.thing);
            assert_ne!(other, Some(off.thing), "{kind}: in a closed {holder}");
        }
    }
    println!("near on another floor: {told} told of, each untold in a closed container");
    assert!(told > 0, "none told of");
}

/// A thing in a place closed to the one who asks: what the world picks there by itself is taken, as the act is asked and
/// as it lands; named, it is a thing that never was. One the world picked that is by then in another closed place is told
/// as no longer there, without its id and with nothing of where it is.
#[test]
fn what_the_world_picks_in_a_closed_place_is_taken_unseen() {
    let generated = testworld::generate(1, 0).expect("the synthetic world");
    let imported = import_eden::load(&generated.text).expect("the imported world");
    let tree = &imported.tree;
    let nobody = Id::new(Scope([0xc9; 16]), 1).unwrap();
    let node = |id: Id| tree.node(tree.handle(id).unwrap()).unwrap();
    let first_in = |id: Id| {
        let below = tree.children(tree.handle(id).unwrap()).unwrap_or(&[]);
        below.first().map(|h| tree.node(*h).unwrap().id())
    };
    let (shut, inside) = imported
        .nodes
        .values()
        .filter(|id| node(**id).place().is_some())
        .find_map(|id| Some((*id, first_in(*id)?)))
        .expect("a thing that holds another");
    let kind = plain(node(shut).kind()).to_owned();
    let other =
        imported.nodes.values().copied().find(|id| {
            node(*id).place().is_some() && plain(node(*id).kind()) != kind && *id != inside
        });
    let other = other.expect("a thing of another kind");
    let kinds = replica::rules::json::parse(&format!(
        r#"{{"{kind}": {{"closed": {{"audience": {{"rule": "creator"}}, "fields": []}}}}}}"#
    ))
    .unwrap();
    let closed = closed_of(&kinds);
    assert!(hidden_from(tree, closed, inside, nobody), "out of sight");
    let entry = replica::rules::json::parse(
        r#"{"forms": {"use": {"takes": {"x": {"type": "thing", "select": {"of": "things", "in": "this", "anchor": "this",
          "order": "nearest", "rank": 1}}}, "effects": [{"change": "remove", "what": {"arg": "x"}}]}}}"#,
    )
    .unwrap();
    let args = BTreeMap::from([("x".to_owned(), skills::form_runner::Arg::Node(inside))]);
    let ask = |this: Id, when: AskedAt<'_>| {
        let world = (tree, Entries::of(&kinds, closed), &[][..]);
        let who = (this, nobody);
        named_right(world, &entry, "use", &args, who, (None, None), when, 0)
    };
    let (none, named) = (BTreeMap::new(), BTreeMap::from([("x".to_owned(), inside)]));
    let since = BTreeSet::from([inside]);
    let missing = Err(refusal("thing-missing", gone_words(inside)));
    assert_eq!(ask(shut, AskedAt::Start(&none)), Ok(()), "picked");
    assert_eq!(ask(shut, AskedAt::Since(&since)), Ok(()), "still there");
    assert_eq!(ask(shut, AskedAt::Start(&named)), missing, "named");
    for when in [AskedAt::Start(&none), AskedAt::Since(&since)] {
        let gone = ask(other, when).expect_err("gone out of sight");
        assert_eq!(gone.name, "thing-missing");
        assert!(gone.detail.starts_with("x: the thing meant is"));
        let its = replica::world_model::show(inside);
        assert!(!gone.detail.contains(&its), "its id: {gone:?}");
    }
}

/// A thing shown to one Soul alone: the world picks it for nobody; that Soul may name it, and to any other it is not in
/// the world, in the words of a thing that never was, also once an act is under way; nor is a place at it told. What
/// stands on such a thing, itself for everyone, is picked for that Soul and named by it, and by nobody else.
#[test]
fn a_thing_shown_to_one_soul_is_named_by_it_alone() {
    use replica::effects::{Actor, Body, Cause, Change, ChangeRec, Effect, Envelope, Rest};
    use replica::encode::{Value, encode};
    use replica::pose::{Frame, Pose, Quat, Support};
    use replica::world_model::Audience;
    let generated = testworld::generate(1, 0).expect("the synthetic world");
    let imported = import_eden::load(&generated.text).expect("the imported world");
    let header = import_eden::header(imported.nodes["world"], &imported.rules).unwrap();
    let mut tree = imported.tree;
    let ground = imported.nodes["ground"];
    let first = |tree: &replica::tree::Tree| {
        let all = tree.children(tree.handle(ground).unwrap()).unwrap();
        let n = all.iter().filter_map(|h| tree.node(*h));
        n.filter(|n| n.place().is_some())
            .map(|n| (n.id(), n.kind().clone()))
            .next()
            .unwrap()
    };
    let (this, kind) = first(&tree);
    let id = |n| Id::new(Scope([0xc8; 16]), n).unwrap();
    let (its, other, thing) = (id(1), id(2), id(3));
    let (letter, open) = (id(5), id(6));
    let audience = Audience::Of(its);
    // `node` in `on`, which writes it, for `audience`.
    let made = |sequence: u64, node: Id, on: Id, audience: Audience| Effect {
        envelope: Envelope {
            sequence,
            at: 0,
            cause: Cause::World,
            actor: Actor::World,
            audience,
            // (an entry writes its own node, and what it makes under it)
            node: on,
        },
        body: Body::Changes(vec![ChangeRec {
            change: Change::Create {
                node,
                kind: kind.clone(),
                pose: Pose {
                    frame: Frame {
                        node: on,
                        slot: None,
                    },
                    position: Vec3::ZERO,
                    orientation: Quat::IDENTITY,
                    support: Support::Surface {
                        surface: on,
                        height: 0,
                    },
                },
                audience,
                fields: BTreeMap::new(),
            },
            rest: Rest::new(),
        }]),
        events: None,
        rest: Rest::new(),
    };
    let next = tree.to_state().next;
    // On the thing shown to one Soul stands one that is itself for everyone; another of those stands in the open.
    let effects = [
        made(next, thing, this, audience),
        made(next + 1, letter, thing, Audience::Everyone),
        made(next + 2, open, this, Audience::Everyone),
    ];
    let part = encode(&Value::Map(BTreeMap::from([
        (1, Value::Bytes(header.hash().to_bytes())),
        (
            2,
            Value::Array(effects.iter().map(Effect::to_value).collect()),
        ),
    ])))
    .unwrap();
    tree.apply(&header, &replica::effects::Part::read(&part).unwrap())
        .expect("the things made");
    let entry = replica::rules::json::parse(
        r#"{"forms": {"use": {"takes": {"x": {"type": "thing", "select": {"of": "things", "in": "this", "anchor": "this",
          "order": "nearest", "rank": 1}}}, "effects": [{"change": "remove", "what": {"arg": "x"}}]}}}"#,
    )
    .unwrap();
    let takes = entry
        .get("forms")
        .and_then(|f| f.get("use")?.get("takes")?.get("x"));
    let select = takes.and_then(|t| t.get("select")).unwrap();
    let ask = |who: Id| {
        let args = BTreeMap::from([("x".to_owned(), skills::form_runner::Arg::Node(thing))]);
        let world = (
            &tree,
            Entries::of(&Json::Null, closed_of(&Json::Null)),
            &[][..],
        );
        named_right(
            world,
            &entry,
            "use",
            &args,
            (this, who),
            (None, None),
            AskedAt::Start(&BTreeMap::from([("x".to_owned(), thing)])),
            0,
        )
    };
    assert_eq!(ask(its), Ok(()), "its own");
    let said = ask(other).expect_err("another's");
    assert_eq!(said, refusal("thing-missing", gone_words(thing)));
    let (closed, never) = (closed_of(&Json::Null), id(4));
    let under_way =
        |who: Id, t: Id| not_in_sight((&tree, closed, &[]), who, &BTreeSet::from([this, t]));
    let at = |on: Id, about: Id| replica::effects::Place {
        stand: replica::intents::Stand {
            on,
            at: [0, 0, 0],
            again: true,
            carried: false,
        },
        about: Some(about),
        bare: String::new(),
    };
    for (who, sees) in [(its, true), (other, false)] {
        assert_eq!(hidden_from(&tree, closed, thing, who), !sees);
        let missing = refusal("thing-missing", gone_words(thing));
        assert_eq!(under_way(who, thing), (!sees).then_some(missing));
        assert_eq!(tells_stand(&tree, closed, &at(this, thing), who), sees);
        assert_eq!(tells_stand(&tree, closed, &at(thing, this), who), sees);
        let gone = refusal("thing-missing", gone_words(never));
        assert_eq!(under_way(who, never), Some(gone), "one that never was");
        assert_eq!(under_way(who, this), None);
    }
    // What goes to everyone names only what everyone may see: an act, and where a body sits or lies.
    let sits = replica::rules::json::parse(
        r#"{"forms": {"sit": {"effects": [{"change": "reparent", "what": "actor"}]}}}"#,
    )
    .unwrap();
    for (at, open) in [(this, true), (thing, false), (letter, false)] {
        let told = |node: Id, with: Vec<Id>| ToldAct {
            verb: "test:use".to_owned(),
            node,
            with,
        };
        assert_eq!(told(at, Vec::new()).open(&tree, closed), open);
        assert_eq!(told(this, vec![at]).open(&tree, closed), open);
        let none = skills::form_runner::Args::new();
        let hidden = into_out_of_sight(&tree, closed, &sits, "sit", at, &none);
        assert_eq!(hidden, (!open).then_some(at));
    }
    let why = out_of_sight(&tree, closed, thing).expect("refused");
    assert_eq!(why.name, "place-out-of-sight");
    assert!(why.detail.contains("not shown to everyone"), "{why:?}");
    assert_eq!(out_of_sight(&tree, closed, this), None);
    for who in [its, other] {
        let near = OnceLock::new();
        let (ranked, _) =
            ranked_things(&tree, &Json::Null, &near, select, this, who, None).expect("read");
        assert!(
            ranked.iter().all(|(_, id)| *id != thing),
            "picked for nobody"
        );
    }

    // Near by, whatever holds it: the letter on that thing is picked for its Soul alone, and named by it alone.
    let entry = replica::rules::json::parse(
        r#"{"forms": {"use": {"takes": {"x": {"type": "thing", "select": {"of": "things", "in": "here", "anchor": "this",
          "order": "nearest", "rank": 1}}}, "effects": [{"change": "remove", "what": {"arg": "x"}}]}}}"#,
    )
    .unwrap();
    let takes = entry
        .get("forms")
        .and_then(|f| f.get("use")?.get("takes")?.get("x"));
    let select = takes.and_then(|t| t.get("select")).unwrap();
    for (who, sees) in [(its, true), (other, false)] {
        let near = OnceLock::new();
        let (ranked, _) =
            ranked_things(&tree, &Json::Null, &near, select, this, who, None).expect("read");
        let has = |t: Id| ranked.iter().any(|(_, id)| *id == t);
        assert_eq!([open, letter, thing].map(has), [true, sees, false]);
        for (t, right) in [(open, true), (letter, sees)] {
            let args = BTreeMap::from([("x".to_owned(), skills::form_runner::Arg::Node(t))]);
            let named = named_right(
                (&tree, Entries::of(&Json::Null, closed), &[][..]),
                &entry,
                "use",
                &args,
                (this, who),
                (None, None),
                AskedAt::Start(&BTreeMap::from([("x".to_owned(), t)])),
                0,
            );
            let missing = refusal("thing-missing", gone_words(t));
            assert_eq!(named, if right { Ok(()) } else { Err(missing) });
        }
    }
}

/// #10179: a thing the world moves by itself is where its walk has it: an act on it is measured there ([`node_where`]),
/// a walk to it goes there ([`running_step`]), and what is near is indexed there ([`Here::of`]); without a time, and for
/// everything else, nothing changes.
#[test]
fn a_thing_the_world_moves_is_found_where_its_walk_has_it() {
    use replica::effects::Cause;
    use replica::roam::{F_ROAM, Moved, Walk};
    const M: i64 = 1_000_000;
    let im = import_eden::load(&testworld::generate(1, 0).expect("the test world").text)
        .expect("the test world loads");
    let ground = im.nodes["ground"];
    let header = import_eden::header(im.nodes["world"], &im.rules).expect("a header");
    let mut tree = im.tree;
    let thing = {
        let on = tree.children(tree.handle(ground).unwrap()).unwrap();
        let placed =
            |h: &&replica::tree::Handle| tree.node(**h).is_some_and(|n| n.place().is_some());
        tree.node(*on.iter().find(placed).unwrap()).unwrap().id()
    };
    let kinds = Json::Obj(Vec::new());
    let still = world_at(&tree, thing).unwrap();
    let at = tree
        .node(tree.handle(thing).unwrap())
        .unwrap()
        .place()
        .unwrap()
        .position;
    let off = |x: i64, z: i64| Vec3::new(at.x + x * M, at.y, at.z + z * M);
    let walk = Walk {
        places: vec![at, off(3, 0), off(3, 3), off(0, 3)],
        speed: 250_000,
        rest: [3 * M, 9 * M],
        bow: 150_000,
        seed: 7,
    };
    let set = crate::carrier::set(thing, F_ROAM, walk.to_value());
    let mut effect =
        crate::carrier::entry(&tree, thing, vec![set], M, Cause::World, Actor::World).unwrap();
    effect.envelope.sequence = tree.next();
    let part = replica::encode::Value::Map(BTreeMap::from([
        (1, replica::encode::Value::Bytes(header.hash().to_bytes())),
        (2, replica::encode::Value::Array(vec![effect.to_value()])),
    ]));
    let bytes = replica::encode::encode(&part).unwrap();
    tree.apply(&header, &replica::effects::Part::read(&bytes).unwrap())
        .unwrap();
    let fields = tree
        .node(tree.handle(thing).unwrap())
        .unwrap()
        .fields()
        .clone();
    let moved = Moved::of(&fields).expect("the walk reads");
    let mut far = 0;
    for now in (0..600).map(|s| 1_000 * M + s * M) {
        let on = moved.at(now).at;
        let want = still.plus(on.minus(at).unwrap()).unwrap();
        assert_eq!(node_where(&tree, &kinds, thing, now), Some(want));
        assert_eq!(
            running_step(&tree, &kinds, thing, now),
            want.minus(still).ok()
        );
        if now % (50 * M) == 0 {
            let here = Here::of(&tree, &kinds, now);
            let h = tree.handle(thing).unwrap();
            assert!(here.near(want).any(|(n, p, _)| *n == h && *p == want));
        }
        far = far.max((on.x - at.x).abs() + (on.z - at.z).abs());
    }
    assert!(far > 2 * M, "it goes somewhere: {far}");
    assert_eq!(world_at(&tree, thing), Some(still));
}

/// #10179: and one that lives upstairs in a building that stands turned: its walk is kept in its floor's frame, and an act on
/// it, a walk to it and what is near have it where that is in the world.
#[test]
fn a_thing_the_world_moves_upstairs_is_found_where_its_walk_has_it() {
    use replica::effects::Cause;
    use replica::roam::{F_ROAM, Moved, Walk};
    const M: i64 = 1_000_000;
    let im = import_eden::load(&testworld::generate(1, 0).expect("the test world").text)
        .expect("the test world loads");
    let header = import_eden::header(im.nodes["world"], &im.rules).expect("a header");
    let mut tree = im.tree;
    let (floor, room) = (im.nodes["building/floor-1"], im.nodes["building/r1b"]);
    let of = |tree: &Tree, id: Id| tree.handle(id).expect("a node");
    let lies = xform_to(&tree, of(&tree, floor), tree.root()).expect("in the world");
    let at = (tree.node(of(&tree, room)).unwrap().place())
        .unwrap()
        .position;
    let walk = Walk {
        places: vec![at, Vec3::new(at.x + 2 * M, at.y, at.z + M)],
        speed: 250_000,
        rest: [3 * M, 9 * M],
        bow: 150_000,
        seed: 7,
    };
    let set = crate::carrier::set(room, F_ROAM, walk.to_value());
    let mut effect =
        crate::carrier::entry(&tree, room, vec![set], M, Cause::World, Actor::World).unwrap();
    effect.envelope.sequence = tree.next();
    let part = replica::encode::Value::Map(BTreeMap::from([
        (1, replica::encode::Value::Bytes(header.hash().to_bytes())),
        (2, replica::encode::Value::Array(vec![effect.to_value()])),
    ]));
    let bytes = replica::encode::encode(&part).unwrap();
    tree.apply(&header, &replica::effects::Part::read(&bytes).unwrap())
        .unwrap();
    let moved = Moved::of(tree.node(of(&tree, room)).unwrap().fields()).expect("the walk reads");
    let kinds = Json::Obj(Vec::new());
    let still = world_at(&tree, room).unwrap();
    // To the rounding of two turns, um.
    let same = |a: Vec3, b: Vec3| {
        let d = a.minus(b).unwrap();
        d.x.abs().max(d.y.abs()).max(d.z.abs()) <= 3
    };
    let mut far = 0;
    for now in (0..300).map(|s| 1_000 * M + s * M) {
        let want = lies.point(moved.at(now).at).unwrap();
        let is = node_where(&tree, &kinds, room, now).unwrap();
        assert!(same(is, want), "{is:?} {want:?}");
        let step = running_step(&tree, &kinds, room, now).unwrap_or(Vec3::ZERO);
        assert!(
            same(still.plus(step).unwrap(), want),
            "{step:?} to {want:?}"
        );
        if now % (50 * M) == 0 {
            let here = Here::of(&tree, &kinds, now);
            let h = of(&tree, room);
            assert!(here.near(want).any(|(n, p, _)| *n == h && same(*p, want)));
        }
        far = far.max((want.x - still.x).abs() + (want.z - still.z).abs());
    }
    assert!(far > M, "it goes somewhere: {far}");
}

/// #11528: whoever sleeps in the way is named and not to be asked; one kept from the asker is "somebody".
#[test]
fn i11528_who_sleeps_in_the_way_is_not_to_be_asked() {
    let id = |n| Id::new(replica::ids::Scope([7; 16]), n).unwrap();
    let show = replica::world_model::show;
    let next = "asleep in the way, with no room beside; next: walk by another way, or send this again later";
    let (a, b) = (id(5), id(6));
    assert_eq!(slept(&[Some(a)]), format!("{} lies {next}", show(a)));
    let two = format!("{} and {} lie {next}", show(a), show(b));
    assert_eq!(slept(&[Some(a), Some(b)]), two);
    assert_eq!(slept(&[None]), format!("somebody lies {next}"));
}

/// #11276: a vehicle steered to a thing is asked to a place beside it: short of a road's nearest point and not of where
/// the road's node stands (its parent's origin), and of a pier's end and not only of its middle; over a lake or a pier
/// already, to the middle; as near as that already, to where it is.
#[test]
fn i11276_a_steer_to_a_thing_goes_beside_it_as_wide_as_it_is() {
    use replica::rules::json::{Value as Json, parse};
    let mut facts = parse(&testworld::generate(1, 0).unwrap().text).unwrap();
    let Json::Obj(top) = &mut facts else {
        panic!("facts")
    };
    let drawn = |id: &str, shape: &str| {
        (
            id.to_owned(),
            [0, 0],
            format!(r#""worldShape": true, "shape": {{{shape}}}"#),
        )
    };
    let boat = |id: &str, at: [i64; 2]| (id.to_owned(), at, r#""solids": []"#.to_owned());
    let things = [
        drawn(
            "road",
            r#""path": [[-40000, -40000], [-20000, -40000]], "width": 2000"#,
        ),
        drawn(
            "lake",
            r#""area": [[100000, 100000], [200000, 100000], [200000, 200000], [100000, 200000]]"#,
        ),
        ("pier".to_owned(), [30_000, 0], r#""solids": []"#.to_owned()),
        boat("boat-by-the-road", [-30_000, -30_000]),
        boat("boat-at-the-road", [-30_000, -39_000]),
        boat("boat-off-the-pier", [60_000, 0]),
        boat("boat-over-the-pier", [36_000, 0]),
        boat("boat-on-the-lake", [110_000, 150_000]),
    ];
    let kind_of = |id: &str| id.split('-').next().unwrap().to_owned();
    for (k, v) in top.iter_mut() {
        match (k.as_str(), v) {
            ("kinds", Json::Arr(a)) => {
                for (name, form) in [
                    ("road", "line"),
                    ("lake", "area"),
                    ("pier", "point"),
                    ("boat", "point"),
                ] {
                    let hash =
                        replica::ids::sha256(format!("souls/testworld/core-{name}@1").as_bytes());
                    let hash = replica::encode::to_hex(&hash);
                    let kind = format!(
                        r#"{{"ref": "core-{name}@1", "hash": "{hash}", "name": "core:{name}", "form": "{form}",
                        "layer": "solid", "door": false, "mesh": false, "slots": 0}}"#
                    );
                    a.push(parse(&kind).unwrap());
                }
            }
            ("things", Json::Arr(a)) => {
                for (id, [x, z], more) in &things {
                    let kind = kind_of(id);
                    let thing = format!(
                        r#"{{"id": "{id}", "def": "core-{kind}@1", "ref": "core-{kind}@1", "parent": null,
                        "pose": [{x}, 0, {z}, 0], "world": [{x}, 0, {z}, 0], "scale_ppm": 1000000, "name": "{id}", {more}}}"#
                    );
                    a.push(parse(&thing).unwrap());
                }
            }
            _ => {}
        }
    }
    let imported = import_eden::load(&facts.to_json()).expect("the imported world");
    let tree = &imported.tree;
    let key = |id: &str| {
        let n = tree.node(tree.handle(imported.nodes[id]).unwrap()).unwrap();
        entry_of(&n).to_owned()
    };
    let bounds = |b: &str| parse(&format!(r#"{{"geometry": {{"bounds_mm": {b}}}}}"#)).unwrap();
    let entry = bounds("[1400, 1000, 3200]");
    let kinds = Json::Obj(vec![
        (key("pier"), bounds("[3000, 1000, 20000]")),
        (key("boat-by-the-road"), entry.clone()),
    ]);
    let goes = |boat: &str, to: &str| {
        let (boat, to) = (imported.nodes[boat], imported.nodes[to]);
        let asked = steer_point(tree, &kinds, (boat, &entry), (to, None), 0).expect("a place");
        let replica::encode::Value::Array(at) = &asked[&1] else {
            panic!("a point")
        };
        [0, 1].map(|k| int_of(&at[k]).unwrap() / 1_000)
    };
    // Half the boat's 3.2 m and a metre: 2.6 m.
    assert_eq!(goes("boat-by-the-road", "road"), [-30_000, -37_400]);
    assert_eq!(goes("boat-at-the-road", "road"), [-30_000, -39_000]);
    assert_eq!(goes("boat-off-the-pier", "pier"), [42_600, 0]);
    assert_eq!(goes("boat-over-the-pier", "pier"), [32_600, 0]);
    assert_eq!(goes("boat-on-the-lake", "lake"), [147_400, 150_000]);
}

/// #10423: a walk ended with nobody in its way who could step aside names a next step, whoever or whatever stopped it.
#[test]
fn i10423_a_walk_stopped_by_no_walker_says_what_to_do_next() {
    let id = |n| Id::new(replica::ids::Scope([7; 16]), n).unwrap();
    let (a, b) = (id(5), id(6));
    let show = replica::world_model::show;
    let one = stopped_by(&[Some(a)], "a post");
    assert!(
        one.starts_with(&format!("{} is in the way, in its place", show(a))),
        "{one}"
    );
    let two = stopped_by(&[Some(a), Some(b)], "a post");
    assert!(
        two.starts_with(&format!("{} and {} are in the way", show(a), show(b))),
        "{two}"
    );
    let hidden = stopped_by(&[None], "a post");
    assert!(hidden.starts_with("somebody is in the way"), "{hidden}");
    let thing = stopped_by(&[], "a post");
    assert!(thing.starts_with("a post; "), "{thing}");
    for words in [one, two, hidden, thing] {
        assert!(
            words.contains("; next: walk to another point first"),
            "{words}"
        );
    }
}

/// #11452: over every kind and form of the library, each place of the asked thing by its full id binds the same steps
/// and effects as by its name, and a form takes another thing's place only when it selects its places elsewhere.
#[test]
fn i11452_every_place_of_every_kind_is_the_same_by_its_full_id() {
    use skills::form_runner::{Arg, Args, args_in, bind_effects_args, bind_with};
    let id = |n| Id::new(replica::ids::Scope([7; 16]), n).unwrap();
    let (node, thing) = (id(5), id(6));
    let content = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../../content/kinds");
    let mut files = Vec::new();
    for family in std::fs::read_dir(content).unwrap() {
        let family = family.unwrap().path();
        if family.is_dir() {
            files.extend(
                (std::fs::read_dir(family).unwrap())
                    .map(|f| f.unwrap().path())
                    .filter(|f| f.extension().is_some_and(|e| e == "json")),
            );
        }
    }
    files.sort();
    let (mut own, mut elsewhere) = (0, Vec::new());
    for file in &files {
        let entry = replica::rules::json::parse(&std::fs::read_to_string(file).unwrap()).unwrap();
        let kind = entry.get("kind").and_then(Json::str).unwrap_or_default();
        let slots = entry.get("slots").and_then(Json::obj).unwrap_or(&[]);
        for (form, f) in entry.get("forms").and_then(Json::obj).unwrap_or(&[]) {
            let takes = f.get("takes").and_then(Json::obj).unwrap_or(&[]);
            for (key, take) in takes {
                if take.get("type").and_then(Json::str) != Some("slot") {
                    continue;
                }
                if !takes_its_own(take) {
                    let place = take.get("select").and_then(|s| s.get("in"));
                    let place = place.and_then(Json::str).unwrap_or("nowhere");
                    elsewhere.push(format!("{kind} {form} {key} in {place}"));
                    continue;
                }
                own += 1;
                for (n, (name, _)) in (1..).zip(slots) {
                    let mut things: BTreeMap<String, Id> = takes
                        .iter()
                        .filter(|(_, t)| t.get("type").and_then(Json::str) == Some("thing"))
                        .map(|(k, _)| (k.clone(), thing))
                        .collect();
                    let number = BTreeMap::from([(key.clone(), n)]);
                    let short: Args = args_in(&entry, &things, &number).unwrap();
                    things.insert(key.clone(), node);
                    let given = args_in(&entry, &things, &number).unwrap();
                    assert_eq!(given[key], Arg::Slot(node, n));
                    let mut full = given.clone();
                    by_own_name(&entry, form, node, &mut full);
                    let case = format!("{kind} {form} {key}={name}");
                    assert_eq!(full, short, "{case}");
                    assert_eq!(
                        bind_with(&entry, form, &full),
                        bind_with(&entry, form, &short),
                        "{case}: its steps"
                    );
                    assert_eq!(
                        bind_effects_args(&entry, form, &full),
                        bind_effects_args(&entry, form, &short),
                        "{case}: its effects"
                    );
                    // Another thing's place stays another thing's.
                    let mut other = given.clone();
                    by_own_name(&entry, form, thing, &mut other);
                    assert_eq!(other, given, "{case}: asked of another thing");
                }
            }
        }
    }
    println!("{own} arguments take the thing's own places; elsewhere: {elsewhere:#?}");
    assert!(own > 80, "{own}");
    let looks = |e: &String| e.ends_with(" in parent") || e.ends_with(" in here");
    assert!(elsewhere.iter().all(looks), "{elsewhere:#?}");
}

/// #11715: how far a Soul is from what stands on another floor is measured with both in the zone's one frame, however
/// far from the origin its building stands and however it is turned. The synthetic world's building (60 m west, turned
/// 33°), its hall, the yard's beam on the open ground, and the ring read as content's motorboat on a course of its own:
/// from inside to a thing and to a Soul outside, from outside to a thing inside, from a floor to one of another
/// building, from upstairs to the ground, and from a rider under way to the shore and back. Before, the Soul was read
/// on its own floor and the thing in the zone, so the building's place was added to every distance.
#[test]
fn i11715_a_reach_between_two_floors_is_measured_in_one_frame() {
    use replica::effects::{Actor, Body, Cause, ChangeRec, Effect, Envelope, Rest};
    use replica::encode::{Value, encode};
    use replica::schedule::course::{Course, Shape, Station};
    let generated = testworld::generate(1, 0).expect("the synthetic world");
    let imported = import_eden::load(&generated.text).expect("the imported world");
    let nodes = imported.nodes;
    let (ground, boat) = (nodes["ground"], nodes["ring"]);
    let header = import_eden::header(nodes["world"], &imported.rules).unwrap();
    let mut tree = imported.tree;
    let placed = |tree: &Tree, id: Id| {
        tree.node(tree.handle(id).unwrap())
            .unwrap()
            .place()
            .unwrap()
    };
    // The boat goes 20 m south at 5 m/s from world time 0, and stays there.
    let home = placed(&tree, boat).position;
    let there = Vec3::new(home.x, home.y, home.z - 20_000_000);
    let still = |at| Station { at, dwell: 0 };
    let course = Course {
        stations: vec![still(home), still(there)],
        shape: Shape::Once,
        speed: 5_000_000,
        t0: 0,
        within: 20_000_000,
        going: Default::default(),
    };
    let effect = Effect {
        envelope: Envelope {
            sequence: tree.to_state().next,
            at: 0,
            cause: Cause::World,
            actor: Actor::World,
            audience: replica::world_model::Audience::Everyone,
            node: boat,
        },
        body: Body::Changes(vec![ChangeRec {
            change: replica::effects::Change::Set {
                node: boat,
                field: replica::schedule::F_COURSE,
                to: course.to_value(),
                by: None,
            },
            rest: Rest::new(),
        }]),
        events: None,
        rest: Rest::new(),
    };
    let part = encode(&Value::Map(BTreeMap::from([
        (1, Value::Bytes(header.hash().to_bytes())),
        (2, Value::Array(vec![effect.to_value()])),
    ])))
    .unwrap();
    tree.apply(&header, &replica::effects::Part::read(&part).unwrap())
        .expect("the boat's course laid");
    let motorboat = content_entry("vehicles/motorboat");
    let slots = motorboat.get("slots").unwrap().obj().unwrap();
    let helm = slots.iter().position(|(k, _)| k == "helm").unwrap();
    let helm_at = sim::reach::um(slots[helm].1.get("at_mm")).unwrap();
    let kinds = Json::Obj(vec![(
        plain(tree.node(tree.handle(boat).unwrap()).unwrap().kind()).to_owned(),
        motorboat.clone(),
    )]);
    // Where a point of a building's frame is in the world, by its place alone.
    let from = |id: Id, p: Vec3| {
        let at = placed(&tree, id);
        at.position.plus(at.orientation.rotate(p).unwrap()).unwrap()
    };
    let (building, hall, beam) = (nodes["building"], nodes["hall"], nodes["yard-beam-1"]);
    let (r0, r1) = (nodes["building/r0a"], nodes["building/r1a"]);
    let hall_room = nodes["hall/hall"];
    let room = |id: Id| placed(&tree, id).position;
    let beside = |id: Id| room(id).plus(Vec3::new(0, 0, 3_000_000)).unwrap();
    let out = Vec3::new((testworld::BUILDING_LENGTH / 2 + 1_500) * 1000, 0, 0);
    // Each one's place in the world, worked out here.
    let (in_r0, in_r1) = (from(building, beside(r0)), from(building, beside(r1)));
    let outside = from(building, out);
    let rider = there.plus(helm_at).unwrap();
    let (the_beam, the_hall) = (room(beam), from(hall, room(hall_room)));
    let (the_r0, at_r0, at_r1) = (from(building, room(r0)), beside(r0), beside(r1));
    let mut town =
        Town::new(tree, ground, Doors::new(header, imported.rules, 0)).expect("the town");
    let id = |n: u64| Id::new(Scope([0xcf; 16]), n).unwrap();
    let standing = |n: u64, floor: Id, at: Vec3| {
        let frame = Frame {
            node: floor,
            slot: None,
        };
        (
            id(n),
            town.surfaces[&floor]
                .place(id(n), frame, at, Quat::IDENTITY)
                .unwrap(),
        )
    };
    let seated = Moved {
        height_mm: Build::STANDARD.height_mm,
        id: id(4),
        pose: replica::pose::Pose {
            frame: Frame {
                node: boat,
                slot: Some(1 + helm as u64),
            },
            position: Vec3::ZERO,
            orientation: Quat::IDENTITY,
            support: replica::pose::Support::Slot,
        },
        linear: Vec3::ZERO,
        piece: 0,
        tri: 0,
    };
    let bodies = BTreeMap::from([
        standing(1, nodes["building/floor-0"], at_r0),
        standing(2, nodes["building/floor-1"], at_r1),
        standing(3, ground, outside),
        (id(4), seated),
    ]);
    let split = town.split(1);
    let toward = BTreeMap::new();
    let planning = RefCell::new(Planning::default());
    let makes = RefCell::new(Makes::default());
    let sight = Sight {
        bodies: Arc::new(bodies.clone()),
        carrying: Arc::new(BTreeSet::new()),
        tree: split.shared.tree,
        split: Some(RefCell::new(split)),
        builds: Arc::new(bodies.keys().map(|b| (*b, Build::STANDARD)).collect()),
        kind: Name::new("souls:body").unwrap(),
        kinds: &kinds,
        closed: closed_of(&kinds),
        toward: &toward,
        asked: RefCell::new(BTreeMap::new()),
        context: BTreeMap::new(),
        walks: BTreeMap::new(),
        sit_walks: BTreeMap::new(),
        approaches: Default::default(),
        swing_sets: Default::default(),
        goals: BTreeSet::new(),
        over: BTreeSet::new(),
        by_place: BTreeMap::new(),
        walk_moves: BTreeMap::new(),
        planning: &planning,
        makes: &makes,
        near: BTreeMap::new(),
        marks: BTreeMap::new(),
        now: 60_000_000,
        map: Arc::new(Versions::default()),
    };
    let p = Name::new("p").unwrap();
    let mut wrong = Vec::new();
    for (what, body, target, a, b) in [
        ("inside to a thing outside", 1, beam, in_r0, the_beam),
        ("inside to a Soul outside", 1, id(3), in_r0, outside),
        ("a Soul outside to one inside", 3, id(1), outside, in_r0),
        ("outside to a room inside", 3, r0, outside, the_r0),
        (
            "a floor to another building's",
            1,
            hall_room,
            in_r0,
            the_hall,
        ),
        ("upstairs to a thing outside", 2, beam, in_r1, the_beam),
        (
            "a rider under way to a thing ashore",
            4,
            beam,
            rider,
            the_beam,
        ),
        (
            "a rider under way to a Soul ashore",
            4,
            id(3),
            rider,
            outside,
        ),
        (
            "a Soul ashore to a rider under way",
            3,
            id(4),
            outside,
            rider,
        ),
        ("the open ground alone", 3, beam, outside, the_beam),
    ] {
        let reach = sim::slots::standing_reach(Build::STANDARD);
        let true_way = with_height(
            flat([a.x, a.z], [b.x, b.z]),
            off_height(a.y, reach, b.y, b.y),
        );
        let got = sight
            .distance(id(body), &Effector::Aim, None, target, &p)
            .expect("measured");
        println!("#11715 {what}: {got} µm, truly {true_way}");
        if (got - true_way).abs() > 10_000 {
            wrong.push((what, got, true_way));
        }
    }
    assert!(wrong.is_empty(), "measured wrong: {wrong:?}");
}

/// #11715 (review): with every distance true, a hand still does not go through a wall. In the synthetic world's building
/// (60 m from the origin, turned 33°) one stands inside by the front wall, 1.9 m along it from the door. A bell on the
/// open ground 0.15 m past the wall's outer face, and a Soul there, are 0.67 m away: an aim is told so, a hand, a foot
/// and a body are not within reach, and the true distance is kept for the words. Through the doorway a bell and a Soul
/// as near are reached. From the ground it is the same the other way.
#[test]
fn i11715_a_touch_goes_to_another_floor_only_through_a_doorway() {
    use replica::effects::{Actor, Body, Cause, Change, ChangeRec, Effect, Envelope, Rest};
    use replica::encode::{Value, encode};
    use replica::pose::{Pose, Support};
    use replica::world_model::Audience;
    let generated = testworld::generate(1, 0).expect("the synthetic world");
    let imported = import_eden::load(&generated.text).expect("the imported world");
    let nodes = imported.nodes;
    let (ground, floor) = (nodes["ground"], nodes["building/floor-0"]);
    let door = nodes["door-building-front"];
    let header = import_eden::header(nodes["world"], &imported.rules).unwrap();
    let mut tree = imported.tree;
    let kind = tree
        .node(tree.handle(nodes["yard-beam-1"]).unwrap())
        .unwrap()
        .kind()
        .clone();
    // In the door's frame the room is behind it, +z, and its wall is 0.2 m thick.
    let (inside, past) = (420_000, -250_000);
    let into = |tree: &Tree, x: i64, z: i64, to: Id| {
        crate::swing::into_frame(tree, door, Vec3::new(x, 0, z), to).unwrap()
    };
    let id = |n: u64| Id::new(Scope([0xce; 16]), n).unwrap();
    let pose = |node: Id, position: Vec3| Pose {
        frame: Frame { node, slot: None },
        position,
        orientation: Quat::IDENTITY,
        support: Support::Surface {
            surface: node,
            height: 0,
        },
    };
    let (wall, way) = (1_900_000, 0);
    let next = tree.to_state().next;
    let bells: Vec<Value> = [(11, wall), (12, way)]
        .into_iter()
        .enumerate()
        .map(|(k, (n, x))| {
            let at = into(&tree, x, past, ground);
            Effect {
                envelope: Envelope {
                    sequence: next + k as u64,
                    at: 0,
                    cause: Cause::World,
                    actor: Actor::World,
                    audience: Audience::Everyone,
                    node: ground,
                },
                body: Body::Changes(vec![ChangeRec {
                    change: Change::Create {
                        node: id(n),
                        kind: kind.clone(),
                        pose: pose(ground, Vec3::new(at.x, 1_000_000, at.z)),
                        audience: Audience::Everyone,
                        fields: BTreeMap::new(),
                    },
                    rest: Rest::new(),
                }]),
                events: None,
                rest: Rest::new(),
            }
            .to_value()
        })
        .collect();
    let part = encode(&Value::Map(BTreeMap::from([
        (1, Value::Bytes(header.hash().to_bytes())),
        (2, Value::Array(bells)),
    ])))
    .unwrap();
    tree.apply(&header, &replica::effects::Part::read(&part).unwrap())
        .expect("the bells hung");
    let standing = |n: u64, node: Id, x: i64, z: i64| {
        let at = into(&tree, x, z, node);
        let me = Moved {
            height_mm: Build::STANDARD.height_mm,
            id: id(n),
            pose: pose(node, Vec3::new(at.x, 0, at.z)),
            linear: Vec3::ZERO,
            piece: 0,
            tri: 0,
        };
        (id(n), me)
    };
    let bodies = BTreeMap::from([
        standing(1, floor, wall, inside),
        standing(2, floor, way, inside),
        standing(3, ground, wall, past),
        standing(4, ground, way, past),
    ]);
    let mut town =
        Town::new(tree, ground, Doors::new(header, imported.rules, 0)).expect("the town");
    let split = town.split(1);
    let kinds = Json::Obj(Vec::new());
    let toward = BTreeMap::new();
    let planning = RefCell::new(Planning::default());
    let makes = RefCell::new(Makes::default());
    let sight = Sight {
        bodies: Arc::new(bodies.clone()),
        carrying: Arc::new(BTreeSet::new()),
        tree: split.shared.tree,
        split: Some(RefCell::new(split)),
        builds: Arc::new(bodies.keys().map(|b| (*b, Build::STANDARD)).collect()),
        kind: Name::new("souls:body").unwrap(),
        kinds: &kinds,
        closed: closed_of(&kinds),
        toward: &toward,
        asked: RefCell::new(BTreeMap::new()),
        context: BTreeMap::new(),
        walks: BTreeMap::new(),
        sit_walks: BTreeMap::new(),
        approaches: Default::default(),
        swing_sets: Default::default(),
        goals: BTreeSet::new(),
        over: BTreeSet::new(),
        by_place: BTreeMap::new(),
        walk_moves: BTreeMap::new(),
        planning: &planning,
        makes: &makes,
        near: BTreeMap::new(),
        marks: BTreeMap::new(),
        now: 0,
        map: Arc::new(Versions::default()),
    };
    let p = Name::new("p").unwrap();
    let truly = inside - past;
    let mut wrong = Vec::new();
    for (what, body, target, joined) in [
        ("the bell past the wall", 1, 11, false),
        ("the Soul past the wall", 1, 3, false),
        ("from outside, the Soul past the wall", 3, 1, false),
        ("the bell through the doorway", 2, 12, true),
        ("the Soul through the doorway", 2, 4, true),
        ("from outside, the Soul through the doorway", 4, 2, true),
    ] {
        let to = |e: &Effector| sight.distance(id(body), e, None, id(target), &p).unwrap();
        let (aim, cut_off) = (to(&Effector::Aim), sight.cut_off(id(body), id(target), &p));
        let touches = [&Effector::Held, &Effector::Body].map(to);
        println!("#11715 {what}: an aim {aim} µm, touches {touches:?}, cut off {cut_off:?}");
        let right = (aim - truly).abs() < 10_000
            && touches.iter().all(|&d| match joined {
                true => d == aim,
                false => d > REACH_MOST,
            })
            && cut_off == (!joined).then_some(aim);
        if !right {
            wrong.push(what);
        }
    }
    assert!(wrong.is_empty(), "wrong: {wrong:?}");
}

/// #11708: a table stands along the wall between two rooms of a building 60 m from the origin, turned 33°, and something
/// covers its stand point. Whoever comes from the next room, near enough to it through the wall, goes round to the
/// table's own room; one beside it there stays where it stands. The building's boxes are read in its floor's frame:
/// read in the world's, the wall was nowhere near and the table was reached through it.
#[test]
fn i11708_a_table_in_the_next_room_is_not_reached_through_the_wall() {
    let generated = testworld::generate(1, 0).expect("the synthetic world");
    let imported = import_eden::load(&generated.text).expect("the imported world");
    let (ground, floor) = (imported.nodes["ground"], imported.nodes["building/floor-0"]);
    let header = import_eden::header(imported.nodes["world"], &imported.rules).unwrap();
    let mut town =
        Town::new(imported.tree, ground, Doors::new(header, imported.rules, 0)).expect("the town");
    // The south room and the north room meet at z 0, in a wall 200 mm thick; the table is on its south side.
    let wall = testworld::WALL * 1000 / 2;
    let table = [
        [-600_000, -wall - 300_000],
        [600_000, -wall - 300_000],
        [600_000, -wall],
        [-600_000, -wall],
    ];
    let taken = sim::spots::Taken {
        rested: false,
        by: None,
        contact: [0, -wall - 150_000],
        outline: Some(table),
        within: 800_000,
        rests: Vec::new(),
    };
    let soul = |n: u64, z: i64| {
        let frame = Frame {
            node: floor,
            slot: None,
        };
        town.surfaces[&floor]
            .place(
                Id::new(Scope([0xd1; 16]), n).unwrap(),
                frame,
                Vec3::new(300_000, 0, z),
                Quat::IDENTITY,
            )
            .expect("a place in the room")
    };
    let (next_room, beside) = (soul(1, wall + 500_000), soul(2, -wall - 900_000));
    assert!(
        taken.reached_at(next_room.pose.position),
        "near enough, but for the wall"
    );
    let mut split = town.split(1);
    let Split {
        shared,
        scratches,
        lines,
        spent,
    } = &mut split;
    let view = shared
        .view_for(
            Build::STANDARD.size,
            &mut scratches[0],
            sim::walk::town::Lines::All(lines),
            spent,
        )
        .expect("the town's view");
    let stand = Vec3::new(0, 0, -wall - 750_000);
    let to = |who: &Moved| view.stand_beyond(floor, stand, &taken, who);
    let (from_next, from_beside) = (to(&next_room), to(&beside));
    println!("#11708 from the next room: {from_next:?}; from beside it: {from_beside:?}");
    let at = from_next.expect("a place in the table's room");
    assert!(
        at.z < -wall && taken.reached_at(at),
        "in the table's own room, within reach: {at:?}"
    );
    assert_eq!(from_beside, Some(beside.pose.position), "it stays");
}

#[test]
fn a_still_body_leaving_invalidates_an_outstanding_way_around_it() {
    let node = Id::new(Scope([0xc9; 16]), 2).unwrap();
    let walk = |around| FormQuery::Walk {
        node,
        at: Vec3::ZERO,
        reach: skills::form_runner::SIT_REACH,
        door: None,
        ring: None,
        aim: None,
        taken: None,
        around,
    };
    let by = Vec3::new(-1_000_000, 0, 0);
    let outstanding = walk(Some(Box::new((by, 560_000))));
    let initial = keep_around(None, (by, 560_000)).unwrap();
    assert_eq!(
        keep_around(Some(&outstanding), *initial),
        Some(initial.clone())
    );
    assert_eq!(keep_around(Some(&outstanding), (by, 780_000)), None);
    assert_eq!(keep_around(Some(&walk(None)), *initial), None);
    assert!(same_question(&outstanding, &outstanding));
    assert!(!same_question(&outstanding, &walk(None)));
    assert!(!same_question(
        &outstanding,
        &walk(Some(Box::new((by, 780_000))))
    ));
}
