// #9369: a load let go with nobody left to wait for its map is on the walkers' map soon after, as a restart has it.

/// Souls `order` leave the world one after the other, the second while the first one's landing is out to be judged.
fn both_retire(c: &mut Case, order: [usize; 2]) {
    c.hands[order[0]].send_to("life:leave", None, BTreeMap::new());
    let process = c.process.as_ref().unwrap();
    process.line("worldd: carry.landing-judged", 20);
    c.hands[order[1]].send_to("life:leave", None, BTreeMap::new());
    for i in order {
        let got = socket_end(&mut c.hands[i].s);
        assert_eq!(got.kind, 1, "Soul {i} leaves the world: {got:?}");
    }
}

/// The load is on the walkers' map, which is the one a start builds of the world as it is.
fn mapped(c: &Case) {
    let process = c.process.as_ref().unwrap();
    let same = process.line("worldd: test-map ", 30);
    assert!(same.contains(" differ=0 "), "live and restarted: {same}");
    assert!(!same.contains(" shut=0 "), "the load shuts ground: {same}");
    process.line("worldd: carry.map-installed", 5);
}

/// Soul 2 alone goes on after a restart: the carriers have left the world.
fn restart_stranger(c: &mut Case) {
    let sequence = c.hands[2].sequence;
    c.process.take();
    let process = serve_with(&c.w, &c.socket, None);
    process.line("listening ", 120);
    c.process = Some(process);
    c.hands[2] = Hand {
        sequence,
        ..Hand::new(&c.socket, &c.w, c.w.souls[2])
    };
    std::thread::sleep(Duration::from_millis(1300));
}

/// The nearest Soul 2's middle came to a load of half sizes `half` lying at `lies`, in the rows from part `first` on.
fn nearest(c: &Case, first: usize, half: [i64; 2], lies: (Vec3, Vec3, Vec3)) -> i64 {
    let body = body_of(&c.w, c.w.souls[2]);
    let mut near = i64::MAX;
    for part in logged(&c.w).iter().skip(first) {
        let Some(Value::Array(rows)) = part.rest.get(&answers::BODIES) else {
            continue;
        };
        for (id, pose, _) in rows.iter().filter_map(worldd::bodies::read_row) {
            if id == body {
                let (at, ax, az) = lies;
                let d = (pose.position.x - at.x, pose.position.z - at.z);
                let along = |a: Vec3| {
                    ((i128::from(d.0) * i128::from(a.x) + i128::from(d.1) * i128::from(a.z))
                        / i128::from(M)) as i64
                };
                let x = (along(ax).abs() - half[0]).max(0);
                let z = (along(az).abs() - half[1]).max(0);
                near = near.min((x * x + z * z).isqrt());
            }
        }
    }
    near
}

/// Soul 2 walks from one side of the load to the other and never through it, on the live map and after a restart,
/// which moves neither.
fn walks_round(c: &mut Case, load: &str, half: [i64; 2]) {
    let lies = axes_of(&c.w, c.nodes[load]);
    let (parent, slot, at) = where_is(&c.w, c.nodes[load]);
    assert_eq!((parent, slot), (Some(c.w.ground), None));
    let far = Vec3::new(at.x + 3 * M, 0, at.z);
    let near = Vec3::new(at.x - 3 * M, 0, at.z);
    let room = sim::ground::HUMAN_RADIUS * 1000 - 5_000;
    let first = logged(&c.w).len();
    c.walk(2, far);
    let came = nearest(c, first, half, lies);
    assert!(came >= room, "live: {came} um from the load");
    let stood = c.at(2);
    restart_stranger(c);
    assert_eq!(axes_of(&c.w, c.nodes[load]), lies, "the load lies as it lay");
    assert_eq!(c.at(2), stood, "nobody was moved");
    let first = logged(&c.w).len();
    c.walk(2, near);
    let came = nearest(c, first, half, lies);
    assert!(came >= room, "restarted: {came} um from the load");
}

#[test]
fn i9369_a_crate_two_retiring_carriers_let_go_is_walked_round_in_either_order() {
    for order in [[0, 1], [1, 0]] {
        let mut c = Case::new("map-owed");
        c.crew("crate", p(0, 8 * M), &crate_entry());
        c.carry(Vec3::new(4 * M, 0, 0));
        c.walk(2, p(M, 8 * M));
        both_retire(&mut c, order);
        mapped(&c);
        walks_round(&mut c, "crate", [300_000, M]);
    }
}

/// Another load, of another size and family.
#[test]
fn i9369_a_trunk_two_retiring_carriers_let_go_is_walked_round() {
    let entry = json::parse(
        r#"{
        "format":"souls-entry/1","kind":"test:trunk","owner":"thing",
        "points":{
            "a":{"role":"grip","at_mm":[0,250,-800]},
            "b":{"role":"grip","at_mm":[0,250,800]}
        },
        "geometry":{"bounds_mm":[400,500,1600],"solids_mm":[[0,0,200,800,0,0,500]]},
        "motion":{"how":"two_hands"},"loose":{"ever":true}
    }"#,
    )
    .unwrap();
    let at = p(-4 * M, 8 * M);
    let mut c = Case::new_with("map-owed-trunk", |d, text| {
        let facts = with_boxes(d, text, &[("trunk", at, [200, 800], 500)]);
        std::fs::write(d.join("entries/trunk.json"), entry.to_json()).unwrap();
        facts
    });
    c.crew("trunk", at, &entry);
    c.carry(Vec3::new(2 * M, 0, 0));
    c.walk(2, p(-4 * M, 8 * M));
    both_retire(&mut c, [0, 1]);
    mapped(&c);
    walks_round(&mut c, "trunk", [200_000, 800_000]);
}

/// The crate across the pen's only way out would shut the stranger in. Its map waits, named, and nobody is moved. The
/// stranger still gets out, and then the map is installed.
#[test]
fn i9369_a_map_that_would_shut_a_soul_in_waits_until_it_is_out() {
    for order in [[0, 1], [1, 0]] {
        let (mut c, _, at, inside) = pen("map-owed-pen");
        let stood = c.at(2);
        both_retire(&mut c, order);
        let said = c.process.as_ref().unwrap().line("worldd: carry.map-owed", 20);
        assert!(said.contains("edit.would-cut-off"), "why: {said}");
        std::thread::sleep(Duration::from_secs(1));
        assert_eq!(c.at(2), stood, "nobody was moved");
        c.walk(2, Vec3::new(at.x, 0, at.z));
        mapped(&c);
        let lies = axes_of(&c.w, c.nodes["crate"]);
        let first = logged(&c.w).len();
        let got = c.aim(2, inside);
        let came = nearest(&c, first, [300_000, M], lies);
        assert!(came >= sim::ground::HUMAN_RADIUS * 1000 - 5_000, "{got:?}: {came}");
    }
}

/// The world served again, before a lift, where a client gone 1.5 s has left its activities.
fn restart_gone_soon(c: &mut Case) {
    restart_with(c, &[("WORLDD_GONE_AFTER_MS", "1500")]);
}

fn restart_with(c: &mut Case, envs: &[(&str, &str)]) {
    let sequences: Vec<u64> = c.hands.iter().map(|h| h.sequence).collect();
    c.process.take();
    let process = serve_env(&c.w, &c.socket, None, envs);
    process.line("listening ", 120);
    c.process = Some(process);
    for (i, sequence) in sequences.into_iter().enumerate() {
        c.hands[i] = Hand {
            sequence,
            ..Hand::new(&c.socket, &c.w, c.w.souls[i])
        };
    }
}

/// Tells the world whose clients are here: Soul 2's, and the carriers' when `carriers`.
fn here(c: &Case, socket: &mut UnixStream, carriers: bool) {
    let rows: Vec<(String, bool)> = (c.w.souls.iter().enumerate())
        .map(|(i, s)| {
            let scope = replica::encode::to_hex(&s.scope().0);
            let grant = format!("soul-{scope}-{}", s.counter());
            (grant, carriers || i == 2)
        })
        .collect();
    let frame = worldd::away::frame(&rows, true);
    let long = u32::try_from(frame.len()).unwrap();
    socket.write_all(&long.to_be_bytes()).unwrap();
    socket.write_all(&frame).unwrap();
    std::thread::sleep(Duration::from_millis(300));
}

/// Waits until nobody is in crew `crew` and its crate lies on the ground: the last one goes once it is down (#9493).
fn all_let_go(c: &Case, crew: Id) {
    let end = Instant::now() + Duration::from_secs(10);
    while !members_of(&c.w, crew).is_empty()
        || where_is(&c.w, c.nodes["crate"]).0 != Some(c.w.ground)
    {
        assert!(Instant::now() < end, "somebody still holds it");
        std::thread::sleep(Duration::from_millis(50));
    }
}

/// Both carriers' clients are gone in mid carry: the clock lets the load go at once, and their bodies
/// stay standing at its ends.
#[test]
fn i9369_a_crate_two_lost_clients_let_go_is_walked_round() {
    let mut c = Case::new("map-owed-gone");
    restart_gone_soon(&mut c);
    let crew = c.crew("crate", p(0, 8 * M), &crate_entry());
    c.carry(Vec3::new(4 * M, 0, 0));
    c.walk(2, p(M, 8 * M));
    let stood = [c.at(0), c.at(1)];
    let mut socket = connect_socket(&c.socket);
    here(&c, &mut socket, true);
    here(&c, &mut socket, false);
    mapped(&c);
    all_let_go(&c, crew);
    assert_eq!([c.at(0), c.at(1)], stood, "nobody was moved");
    walks_round(&mut c, "crate", [300_000, M]);
    assert_eq!([c.at(0), c.at(1)], stood, "nor by the restart");
}

/// The load is taken up again while its map waits: what was owed for where it lay is dropped, never installed over the
/// opening it has left.
#[test]
fn i9369_a_load_taken_up_again_is_owed_no_map_where_it_lay() {
    let (mut c, at, inside) = pen_walls("map-owed-again", &[]);
    restart_gone_soon(&mut c);
    let first = c.crew("crate", at, &crate_entry());
    c.carry(Vec3::new(4 * M, 0, 0));
    let mut socket = connect_socket(&c.socket);
    here(&c, &mut socket, true);
    here(&c, &mut socket, false);
    c.process.as_ref().unwrap().line("worldd: carry.map-owed", 20);
    all_let_go(&c, first);
    here(&c, &mut socket, true);
    let invited = vec![body_of(&c.w, c.w.souls[1]).to_value()];
    let again = c.lift_between("crate", invited, false);
    c.settle();
    c.carry(Vec3::new(-3 * M, 0, 0));
    assert_eq!(c.set_down(again).kind, 1);
    std::thread::sleep(Duration::from_secs(3));
    let process = c.process.as_ref().unwrap();
    let late = process.lines.try_iter().find(|l| l.contains("carry.map-installed"));
    assert_eq!(late, None, "a map of where it lay");
    c.walk(2, Vec3::new(at.x + 2 * M, 0, at.z));
    c.walk(2, inside);
}

/// An ordinary set-down whose landing is written with no prepared map (`GenericLanding` with a holder inside its
/// footprint): it is owed its map like any release, and the map is not installed twice.
#[test]
fn i9369_an_ordinary_landing_written_without_its_map_gets_it() {
    let mut c = Case::new("map-owed-landing");
    restart_with(&mut c, &[("WORLDD_TEST_UNMAPPED_LANDING", "1")]);
    let crew = c.crew("crate", p(0, 8 * M), &crate_entry());
    c.carry(Vec3::new(4 * M, 0, 0));
    c.walk(2, p(M, 8 * M));
    assert_eq!(c.set_down(crew).kind, 1);
    mapped(&c);
    std::thread::sleep(Duration::from_secs(1));
    let process = c.process.as_ref().unwrap();
    let again = process.lines.try_iter().find(|l| l.contains("carry.map-installed"));
    assert_eq!(again, None);
    // The health file says it, once written again: one map asked for at a time, and none still owed.
    let end = Instant::now() + Duration::from_secs(20);
    loop {
        let text = std::fs::read_to_string(c.w.dir.join("health.json")).unwrap_or_default();
        let gauge = text.split_once("\"owed_maps\":").map_or("", |(_, o)| o);
        if gauge.starts_with("{\"limit\":1,\"loads\":0,\"out\":0,")
            && gauge.contains("\"installed\":1,")
        {
            break;
        }
        let gauge = gauge.split('}').next();
        assert!(Instant::now() < end, "owed_maps: {gauge:?}");
        std::thread::sleep(Duration::from_millis(100));
    }
}

/// The map that waits is not prepared again while neither the Soul in its way nor the ground changes.
#[test]
fn i9369_a_map_that_waits_is_not_prepared_again_until_something_changes() {
    let (mut c, _, at, _) = pen("map-owed-still");
    both_retire(&mut c, [0, 1]);
    let process = c.process.as_ref().unwrap();
    process.line("worldd: carry.map-owed", 20);
    process.lines.try_iter().for_each(drop);
    std::thread::sleep(Duration::from_secs(6));
    let asked = |c: &Case| {
        let lines = c.process.as_ref().unwrap().lines.try_iter();
        lines.filter(|l| l.starts_with("worldd: test-owed")).count()
    };
    assert_eq!(asked(&c), 0, "asked with nothing changed");
    c.walk(2, Vec3::new(at.x, 0, at.z));
    mapped(&c);
}

/// The answer is held back until the very tick a crew takes the load up again (`WORLDD_TEST_OWED_HELD`).
#[test]
fn i9369_a_load_taken_up_in_the_tick_its_map_comes_back_gets_none_where_it_lay() {
    let mut c = Case::new("map-owed-tick");
    let held = [
        ("WORLDD_GONE_AFTER_MS", "1500"),
        ("WORLDD_TEST_OWED_HELD", "1"),
    ];
    restart_with(&mut c, &held);
    let first = c.crew("crate", p(0, 8 * M), &crate_entry());
    c.carry(Vec3::new(4 * M, 0, 0));
    c.walk(2, p(M, 8 * M));
    let mut socket = connect_socket(&c.socket);
    here(&c, &mut socket, true);
    here(&c, &mut socket, false);
    c.process.as_ref().unwrap().line("worldd: test-owed: the map of", 30);
    all_let_go(&c, first);
    let lay = axes_of(&c.w, c.nodes["crate"]);
    here(&c, &mut socket, true);
    let invited = vec![body_of(&c.w, c.w.souls[1]).to_value()];
    c.lift_between("crate", invited, false);
    c.settle();
    c.carry(Vec3::new(3 * M, 0, 0));
    let process = c.process.as_ref().unwrap();
    let lines: Vec<String> = process.lines.try_iter().collect();
    let said = |what: &str| lines.iter().any(|l| l.contains(what));
    assert!(said("is let go of"), "the answer came in the lift's tick: {lines:?}");
    assert!(!said("carry.map-installed"), "a map of where it lay");
    let first = logged(&c.w).len();
    c.walk(2, Vec3::new(lay.0.x + 1_500_000, 0, lay.0.z));
    let came = nearest(&c, first, [0, 0], lay);
    assert!(came < 50_000, "went round where nothing lies: {came} um");
}

/// #9568: a crew's lift and its set-down leave the checker's own town as they leave the walkers', by the ground prepared
/// for them: that town is not built whole again, which on a large world holds every check behind it for seconds, and
/// after the lift and after the landing it has the very ground a town built whole from the world has.
#[test]
fn i9568_a_crews_lift_and_set_down_leave_the_checkers_town_as_a_whole_build_would() {
    let mut c = Case::new("crew-map-kept");
    restart_with(&mut c, &[("WORLDD_TEST_OWN_TOWN", "1")]);
    let crew = c.crew("crate", p(0, 8 * M), &crate_entry());
    // The thread takes a part in while it idles.
    let idle = || std::thread::sleep(Duration::from_secs(4));
    let mut lines: Vec<String> = Vec::new();
    for landing in [false, true] {
        if landing {
            c.carry(Vec3::new(4 * M, 0, 0));
            assert_eq!(c.set_down(crew).kind, 1);
        }
        idle();
        let new: Vec<String> = c.process.as_ref().unwrap().lines.try_iter().collect();
        let own: Vec<&String> = new
            .iter()
            .filter(|l| l.starts_with("worldd: test-own-town: "))
            .collect();
        assert!(!own.is_empty(), "compared (landing {landing}): {new:?}");
        assert!(
            own.iter().all(|l| l.ends_with(" classes that differ=0")),
            "as a whole build has it (landing {landing}): {own:?}"
        );
        lines.extend(new);
    }
    lines.retain(|l| l.contains("edit-check.ground-whole"));
    assert!(
        lines.is_empty(),
        "the checker's town was built whole: {lines:?}"
    );
}

/// The world's one creator, on a socket of its own.
struct Editor {
    s: UnixStream,
    actor: Actor,
    sequence: u64,
}

impl Editor {
    fn id() -> Id {
        Id::new(Scope([0x69; 16]), 1).unwrap()
    }

    /// Names the creator in the stopped world `w`'s record.
    fn named(w: &Seeded) {
        let path = w.dir.join("world.json");
        let mut meta = json::parse(&std::fs::read_to_string(&path).unwrap()).unwrap();
        let json::Value::Obj(top) = &mut meta else {
            panic!("world")
        };
        let id = Self::id();
        let scope = replica::encode::to_hex(&id.scope().0);
        let named = json::Value::s(&format!("{scope}-{}", id.counter()));
        top.push(("creator".into(), named));
        std::fs::write(path, meta.to_json()).unwrap();
    }

    fn new(c: &Case) -> Editor {
        let s = connect_socket(&c.socket);
        s.set_read_timeout(Some(Duration::from_secs(90))).unwrap();
        Editor {
            s,
            actor: Actor::Creator(Self::id()),
            sequence: 0,
        }
    }

    /// What `asked` ends as, sent again while it is stale.
    fn ask(&mut self, w: &Seeded, asked: &replica::edit::wire::Asked) -> Got {
        loop {
            self.sequence += 1;
            let i = Intent {
                actor: self.actor,
                verb: Name::new(replica::edit::wire::VERB).unwrap(),
                target: None,
                parameters: replica::edit::wire::parameters_of(asked),
                sequence: self.sequence,
                basis: basis(w.root.scope(), served_copy(w).0.version()),
                expiry: i64::MAX,
                resources: Vec::new(),
                fallbacks: Vec::new(),
                replaces: None,
                body: None,
                reflex: false,
            };
            let bytes = encode(&i.to_value()).unwrap();
            let long = u32::try_from(bytes.len()).unwrap();
            self.s.write_all(&long.to_be_bytes()).unwrap();
            self.s.write_all(&bytes).unwrap();
            let got = socket_end(&mut self.s);
            if !got.why.contains("edit.stale") {
                return got;
            }
        }
    }

    /// A post 2 m high of each of the half sizes `posts` (middle from `at`, and half sizes, mm) placed on the ground.
    fn place(&mut self, w: &Seeded, at: Vec3, posts: &[[i64; 4]]) -> Got {
        let (_, rules) = served_copy(w);
        let kind = rules.kinds.keys().find(|k| k.starts_with("test:post@"));
        let kind = Name::new(kind.expect("the post's kind")).unwrap();
        let ops = (posts.iter().zip(1..)).map(|(&[x, z, hx, hz], name)| replica::edit::Op::Place {
            name,
            kind: kind.clone(),
            parent: replica::edit::Ref::Node(w.ground),
            at: replica::edit::Spot {
                slot: None,
                position: Vec3::new(at.x + x * 1000, 0, at.z + z * 1000),
                orientation: replica::pose::Quat::IDENTITY,
                support: replica::pose::Support::Surface {
                    surface: w.ground,
                    height: 0,
                },
            },
            audience: replica::world_model::Audience::Everyone,
            fields: BTreeMap::from([(
                import_eden::F_SOLIDS,
                Value::Array(vec![Value::Array([0, 0, hx, hz, 0, 0, 2_000, 5, 0].map(int).to_vec())]),
            )]),
        });
        let batch = replica::edit::wire::Asked::Batch(ops.collect(), None);
        self.ask(w, &batch)
    }
}

/// What the checker's town was found to be since last asked, once its thread has idled.
fn own_town(c: &Case, when: &str) -> Vec<String> {
    std::thread::sleep(Duration::from_secs(4));
    let lines = c.process.as_ref().unwrap().lines.try_iter();
    let said: Vec<String> = lines
        .filter(|l| l.contains("test-own-town") || l.contains("ground-whole") || l.contains("TRACE"))
        .collect();
    eprintln!("TOWN {when}: {said:#?}");
    said
}

/// Trial: what the Soul can do then, before a restart and after one.
#[test]
fn i9369_trial_after_a_restart() {
    for restart in [false, true] {
        let mut c = Case::new_with("map-owed-restart", |d, text| {
            let boxes = [
                ("post", p(-8 * M, 12 * M), [100, 100], 500),
                ("west", p(-30 * M, -6 * M), [100, 100], 500),
                ("east", p(100 * M, -6 * M), [100, 100], 500),
                ("north", p(4 * M, 76 * M), [100, 100], 500),
            ];
            with_boxes(d, text, &boxes)
        });
        c.process.take();
        Editor::named(&c.w);
        let envs = [
            ("WORLDD_GONE_AFTER_MS", "1500"),
            ("WORLDD_TEST_OWED_HELD", "1"),
        ];
        restart_with(&mut c, &envs);
        let crew = c.crew("crate", p(0, 8 * M), &crate_entry());
        c.carry(Vec3::new(M, 0, 0));
        let mut socket = connect_socket(&c.socket);
        here(&c, &mut socket, true);
        here(&c, &mut socket, false);
        c.process.as_ref().unwrap().line("worldd: test-owed: the map of", 30);
        all_let_go(&c, crew);
        let (at, ..) = axes_of(&c.w, c.nodes["crate"]);
        c.walk(2, Vec3::new(at.x - 1_200_000, 0, at.z));
        let walls = [[0, 800, 850, 50], [0, -800, 850, 50], [-900, 0, 50, 850]];
        let mut e = Editor::new(&c);
        let got = e.place(&c.w, Vec3::new(at.x - 1_200_000, 0, at.z), &walls);
        eprintln!("RESTART {restart}: the walls {got:?}");
        if restart {
            restart_with(&mut c, &[]);
            std::thread::sleep(Duration::from_secs(3));
        }
        for to in [
            Vec3::new(at.x - 1_200_000, 0, at.z - 5 * M),
            Vec3::new(at.x - 5 * M, 0, at.z),
            Vec3::new(at.x + 3 * M, 0, at.z),
        ] {
            let from = c.at(2);
            let got = c.aim(2, to);
            c.settle();
            eprintln!("RESTART {restart}: from {from:?} to {to:?}: {got:?}, now at {:?}", c.at(2));
        }
        let lines: Vec<String> = c.process.as_ref().unwrap().lines.try_iter().collect();
        eprintln!("RESTART {restart}: said {lines:#?}");
    }
}

#[test]
fn i9369_trial_an_edit_beside_a_load_owed_its_map() {
    for (lift, first, undo) in [
        (false, false, false),
        (true, false, false),
        (true, true, false),
        (true, true, true),
        (false, true, false),
    ] {
        let case = format!("lift {lift}, an edit before {first}, undone {undo}");
        eprintln!("CASE {case}");
        let trunk = json::parse(
            r#"{
            "format":"souls-entry/1","kind":"test:trunk","owner":"thing",
            "points":{
                "a":{"role":"grip","at_mm":[0,250,-800]},
                "b":{"role":"grip","at_mm":[0,250,800]}
            },
            "geometry":{"bounds_mm":[400,500,1600],"solids_mm":[[0,0,200,800,0,0,500]]},
            "motion":{"how":"two_hands"},"loose":{"ever":true}
        }"#,
        )
        .unwrap();
        let by = p(-4 * M, 8 * M);
        let mut c = Case::new_with("map-owed-edit", |d, text| {
            let boxes = [
                ("trunk", by, [200, 800], 500),
                ("post", p(-8 * M, 12 * M), [100, 100], 500),
                // The ground is cut over the box of what stands on it: these keep the squares round the crate in it.
                ("west", p(-30 * M, -6 * M), [100, 100], 500),
                ("east", p(100 * M, -6 * M), [100, 100], 500),
                ("north", p(4 * M, 76 * M), [100, 100], 500),
            ];
            let facts = with_boxes(d, text, &boxes);
            std::fs::write(d.join("entries/trunk.json"), trunk.to_json()).unwrap();
            facts
        });
        c.process.take();
        Editor::named(&c.w);
        let envs = [
            ("WORLDD_GONE_AFTER_MS", "1500"),
            ("WORLDD_TEST_OWED_HELD", "1"),
            ("WORLDD_TEST_OWN_TOWN", "1"),
        ];
        restart_with(&mut c, &envs);
        let crew = c.crew("crate", p(0, 8 * M), &crate_entry());
        c.carry(Vec3::new(M, 0, 0));
        let mut socket = connect_socket(&c.socket);
        here(&c, &mut socket, true);
        here(&c, &mut socket, false);
        c.process.as_ref().unwrap().line("worldd: test-owed: the map of", 30);
        all_let_go(&c, crew);
        let (at, ..) = axes_of(&c.w, c.nodes["crate"]);
        c.walk(2, Vec3::new(at.x - 1_200_000, 0, at.z));
        own_town(&c, "let go");
        if lift {
            here(&c, &mut socket, true);
            c.crew("trunk", by, &trunk);
            own_town(&c, "another crew lifts");
        }
        let mut e = Editor::new(&c);
        if first {
            let got = e.place(&c.w, Vec3::new(at.x + 800_000, 0, at.z), &[[0, 0, 100, 100]]);
            eprintln!("BESIDE {got:?}");
            own_town(&c, "a post beside it");
            if undo {
                let got = e.ask(&c.w, &replica::edit::wire::Asked::Undo);
                eprintln!("UNDONE {got:?}");
                own_town(&c, "the post undone");
            }
        }
        // Three walls that shut Soul 2 in with the crate as the fourth.
        let walls = [[0, 800, 850, 50], [0, -800, 850, 50], [-900, 0, 50, 850]];
        let got = e.place(&c.w, Vec3::new(at.x - 1_200_000, 0, at.z), &walls);
        eprintln!("SHUT IN ({case}): {got:?}");
        own_town(&c, "the walls");
    }
}
