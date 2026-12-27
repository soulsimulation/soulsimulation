//! #10933: a movement of a creator's own, as data, on a served world. A god defines a board whose form is done with the
//! board's own salute, made of keys, and then with a common wave; a Soul does it, and the record that viewers draw from
//! names the salute in full. A second kind makes the board's salute by that full name. A record past a limit is refused
//! by the world itself, at whatever path the fault is, and so is one made at a point it does not go to. A Soul with a
//! loaf in one hand salutes with the other, and is refused a movement of both. The same is true after the world is
//! started again. Two in an activity whose roles name a movement of its own each make it where they stand, metres apart.
#![allow(clippy::disallowed_methods, dead_code)]
include!("creator_restart/support.rs");
include!("creator_geometry/actor.rs");

use replica::activity::{F_MEMBERS, F_STATE};
use replica::kinds::defined;
use replica::world_model::show;

const M: i64 = 1_000_000;

fn all_parts(w: &Seeded) -> Vec<replica::effects::Part> {
    sim::log::recover(&std::fs::read(w.dir.join("log")).unwrap())
        .unwrap()
        .records
        .into_iter()
        .filter(|r| !sim::recorder::is_input(r))
        .map(|r| replica::effects::Part::read(&r).unwrap())
        .collect()
}

/// A movement of the hands at `hands`, `[left, right]` as JSON, with `more` keys of its own.
fn raised(hands: &str, more: &str) -> String {
    format!(
        r#"{{"claims":["manipulator"],"blocks":["manipulator"],"cancels_on":["claim_taken"],"effector":"hand",
        "reach_mm":700,"phases":{{"start_up_us":500000,"recovery_us":900000}}{more},
        "draw":{{"keys":[{{"at_permille":0,"hands":{hands}}},{{"at_permille":500,"hands":{hands}}}]}}}}"#
    )
}

/// A thing of kind `kind` with `moves` of its own, whose form `greet` makes `steps`.
fn board(kind: &str, moves: &str, steps: &str) -> String {
    format!(
        r#"{{"format":"souls-entry/1","kind":"{kind}","owner":"thing",
        "points":{{"knob":{{"role":"contact","at_mm":[0,900,0]}}}},
        "geometry":{{"bounds_mm":[300,900,300]}},"moves":{moves},
        "forms":{{"greet":{{"who":"anyone","starts":"act","steps":[{steps}]}}}},
        "motion":{{"how":"fixed"}},"loose":{{"ever":true}}}}"#
    )
}

fn step(mv: &str) -> String {
    format!(r#"{{"step":"move","move":"{mv}"}}"#)
}

fn define(w: &Seeded, record: &str) -> Op {
    Op::Place {
        name: 1,
        kind: Name::new(&defined::kind().0).unwrap(),
        parent: Ref::Node(w.root),
        at: Spot {
            slot: None,
            position: Vec3::ZERO,
            orientation: Quat::IDENTITY,
            support: Support::None,
        },
        audience: Audience::Everyone,
        fields: BTreeMap::from([(defined::ENTRY, Value::Bytes(record.as_bytes().to_vec()))]),
    }
}

/// The movements of `body` that viewers were told of, in order: each record as the log holds it.
fn told(w: &Seeded, body: Id) -> Vec<Value> {
    all_parts(w)
        .into_iter()
        .flat_map(|p| p.effects)
        .flat_map(|e| e.events.into_iter().flatten())
        .filter(|v| {
            v.name.as_str() == "souls:form-move" && v.fields.get(&2) == Some(&body.to_value())
        })
        .filter_map(|v| v.fields.get(&3).cloned())
        .collect()
}

fn text(v: &Value) -> String {
    match v {
        Value::Text(n) => n.as_str().to_owned(),
        Value::Bytes(b) => String::from_utf8_lossy(b).into_owned(),
        v => panic!("not text: {v:?}"),
    }
}

/// Of the same records, each one's name and the hands it holds.
fn made(w: &Seeded, body: Id) -> Vec<(String, Vec<String>)> {
    told(w, body)
        .into_iter()
        .filter_map(|v| {
            let Value::Map(r) = v else {
                return None;
            };
            let limbs: Vec<String> = match r.get(&4) {
                Some(Value::Array(l)) => l.iter().map(text).collect(),
                _ => Vec::new(),
            };
            let hands = limbs.into_iter().filter(|l| l.contains("hand")).collect();
            Some((text(r.get(&2)?), hands))
        })
        .collect()
}

fn names(made: &[(String, Vec<String>)]) -> Vec<&str> {
    made.iter().map(|(n, _)| n.as_str()).collect()
}

/// A god of the served world, whose edits are sent one after another.
struct God {
    ws: Ws,
    actor: Actor,
    sequence: u64,
}

impl God {
    async fn edit(&mut self, w: &Seeded, ops: Vec<Op>) -> Got {
        self.sequence += 1;
        let version = served_copy(w).0.version();
        let bytes = edit_batch_intent(w, self.actor, self.sequence, version, ops);
        send(&mut self.ws, bytes).await.0
    }

    /// Defines `record`, which the world takes: its full name.
    async fn defines(&mut self, w: &Seeded, record: &str) -> String {
        let got = self.edit(w, vec![define(w, record)]).await;
        assert_eq!(got.kind, 1, "defined: {got:?}");
        defined::read(record.as_bytes(), &|_| false).unwrap().full
    }

    /// Defines `record`, which the world refuses as `kind.invalid`, its words holding each of `words`.
    async fn refused(&mut self, w: &Seeded, record: &str, words: [&str; 2]) {
        let got = self.edit(w, vec![define(w, record)]).await;
        refused_as(&got, "kind.invalid", words[0]);
        for word in words {
            assert!(got.detail.contains(word), "{word:?}: {}", got.detail);
        }
    }

    /// One of `kind` on the open ground, `x` µm along.
    async fn places(&mut self, w: &Seeded, kind: &str, x: i64) -> Id {
        self.places_at(w, kind, x, 0).await
    }

    /// The same `up` over the ground, um, hanging there when that is not 0.
    async fn places_at(&mut self, w: &Seeded, kind: &str, x: i64, up: i64) -> Id {
        let op = Op::Place {
            name: 1,
            kind: Name::new(kind).unwrap(),
            parent: Ref::Node(w.ground),
            at: Spot {
                slot: None,
                position: v3(x, up, 6 * M),
                orientation: Quat::IDENTITY,
                support: if up == 0 {
                    Support::Surface {
                        surface: w.ground,
                        height: 0,
                    }
                } else {
                    Support::None
                },
            },
            audience: Audience::Everyone,
            fields: BTreeMap::new(),
        };
        let got = self.edit(w, vec![op]).await;
        assert_eq!(got.kind, 1, "{kind} is placed: {got:?}");
        got.names[&1]
    }
}

fn walked(h: &mut Hand, w: &Seeded, x: i64) {
    h.walk_to(w.ground, v3(x, 0, 6 * M));
    let got = socket_end(&mut h.s);
    assert_eq!(got.kind, 1, "the Soul walks: {got:?}");
}

fn does(h: &mut Hand, verb: &str, thing: Id) -> Got {
    h.send(verb, thing, BTreeMap::new());
    socket_end(&mut h.s)
}

/// A quarter loaf as content writes it, in the creator's namespace: a thing one hand holds.
fn loaf() -> String {
    let text = std::fs::read_to_string(content("food/loaf_quarter.json")).unwrap();
    text.replacen("eden:loaf_quarter", "mine:loaf", 1)
}

fn content(kind: &str) -> PathBuf {
    let kinds = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../../content/kinds");
    kinds.join(kind)
}

/// A new world of `souls` Souls, served, and its god signed in: with its socket and the scope of its Souls' ids.
async fn opened(tag: &str, souls: u64) -> (Seeded, PathBuf, Served, Scope, God) {
    let d = scratch(tag);
    let entries = d.join("entries");
    std::fs::create_dir_all(&entries).unwrap();
    std::fs::copy(content("body/humanoid.json"), entries.join("humanoid.json")).unwrap();
    let facts = testworld::generate(1, 0).unwrap().text;
    let w = seed_entries(&d, &facts, souls, (5, 5), Some(&entries));
    let (id, actor) = creator(0xda);
    static_creator(&w, id);
    let socket = d.join("s");
    let process = serve_with(&w, &socket, None);
    process.line("listening ", 120);
    let meta = json::parse(&std::fs::read_to_string(w.dir.join("world.json")).unwrap()).unwrap();
    let scope: [u8; 16] =
        replica::encode::from_hex(meta.get("souls_scope").and_then(json::Value::str).unwrap())
            .unwrap()
            .try_into()
            .unwrap();
    let (url, tokens) = gateway(&socket, &[actor]).await;
    let god = God {
        ws: sign_in(&url, &tokens[0]).await,
        actor,
        sequence: 0,
    };
    (w, socket, process, Scope(scope), god)
}

#[tokio::test(flavor = "multi_thread")]
async fn a_souls_act_is_made_with_a_movement_its_world_defined_and_again_after_a_restart() {
    let (w, socket, process, scope, mut god) = opened("ownmv", 1).await;

    // The world itself refuses what is past a limit, whatever sent it.
    let table = |n: &str, hands: &str, more: &str| format!(r#"{{"{n}":{}}}"#, raised(hands, more));
    let salute = table("salute", "[null,[180,90,190]]", "");
    let both = step("salute") + "," + &step("wave");
    let far = table("salute", "[null,[180,90,900]]", "");
    let lying = table("salute", "[null,[180,90,190]]", r#","ground":true"#);
    let at_a_point = r#"{"step":"move","move":"salute","at":"knob"}"#;
    for (moves, steps, words) in [
        (&far, &*both, ["moves.salute.draw.keys.0.hands.1", "700 mm"]),
        (&lying, &both, ["moves.salute.ground", "where it stands"]),
        (
            &salute,
            &step("salut"),
            ["forms.greet.steps.0.move", "salute"],
        ),
        (&salute, at_a_point, ["forms.greet.steps.0.at", "leave"]),
    ] {
        god.refused(&w, &board("mine:board", moves, steps), words)
            .await;
    }

    let full = god.defines(&w, &board("mine:board", &salute, &both)).await;
    let named = format!("{full}/salute");
    // Another kind makes it by its full name; one that the board has not is refused, saying which it has.
    let two = |a: &str, b: &str| format!("{{{a},{b}}}");
    let cheer = two(
        &format!(r#""hail":{}"#, raised("[[180,90,190],null]", "")),
        &format!(
            r#""cheer_on":{}"#,
            raised("[[180,90,190],[180,90,190]]", "")
        ),
    );
    let unknown = step(&format!("{full}/bow_low"));
    god.refused(
        &w,
        &board("mine:post", &cheer, &unknown),
        ["bow_low", "that kind has salute"],
    )
    .await;
    let steps = [step(&named), step("hail"), step("cheer_on")].join(",");
    let post_kind = god.defines(&w, &board("mine:post", &cheer, &steps)).await;
    let loaf_kind = god.defines(&w, &loaf()).await;
    let at = god.places(&w, &full, 6 * M).await;
    let post = god.places(&w, &post_kind, 8 * M).await;
    let loaf = god.places(&w, &loaf_kind, 10 * M).await;
    // Its movement is in use, so the board's kind stays while the post is defined.
    let definition = defined::nodes(served_copy(&w).0.tree())
        .into_iter()
        .find(|(_, f, _)| *f == full)
        .map(|(id, ..)| id)
        .unwrap();
    let gone = [at, definition].map(|id| Op::Remove {
        node: Ref::Node(id),
    });
    let got = god.edit(&w, gone.to_vec()).await;
    refused_as(&got, "kind.in-use", "the board's kind is removed");
    let words = "mine:post still uses the movement salute of mine:board";
    assert!(got.detail.contains(words), "{}", got.detail);

    let mut h = Hand::new(&socket, &w, Id::new(scope, 1).unwrap());
    walked(&mut h, &w, 5_600_000);
    let body = body_of(&w, h.soul);
    let got = does(&mut h, "mine:greet", at);
    assert_eq!(got.kind, 1, "the board's greeting: {got:?}");
    assert_eq!(names(&made(&w, body)), [&*named, "souls:wave"]);
    walked(&mut h, &w, 7_600_000);
    let got = does(&mut h, "mine:greet", post);
    assert_eq!(got.kind, 1, "the post's greeting: {got:?}");
    let then = made(&w, body);
    println!("made: {then:?}");
    let [hailed, cheered] = ["hail", "cheer_on"].map(|n| format!("{post_kind}/{n}"));
    assert_eq!(names(&then[2..]), [&*named, &*hailed, &*cheered]);
    // Each with the hand it is written for: `[left, right]`.
    let [left, right] = ["souls:hand-left", "souls:hand-right"];
    assert_eq!(then[2].1, [right], "{then:?}");
    assert_eq!(then[3].1, [left], "{then:?}");
    assert_eq!(then[4].1.len(), 2, "{then:?}");

    // A loaf in one hand: the salute and the hail are made with the other, whichever they are written for, and what
    // takes both hands is refused, by name.
    walked(&mut h, &w, 9_600_000);
    let got = does(&mut h, "mine:take", loaf);
    assert_eq!(got.kind, 1, "the loaf is taken: {got:?}");
    let slot = {
        let (copy, _) = served_copy(&w);
        let t = copy.tree();
        let n = t.node(t.handle(loaf).unwrap()).unwrap();
        assert_eq!(n.parent(), Some(body), "the loaf is in a hand");
        n.slot()
    };
    walked(&mut h, &w, 7_600_000);
    let before = made(&w, body).len();
    let got = does(&mut h, "mine:greet", post);
    println!("with a loaf in hand slot {slot:?}: {got:?}");
    refused_as(&got, "hands-full", "both hands, one of them full");
    assert!(got.detail.contains("cheer_on"), "{}", got.detail);
    let with = made(&w, body);
    assert_eq!(names(&with[before..]), [&*named, &*hailed], "not the cheer");
    assert_eq!(with[before].1, with[before + 1].1, "the empty hand");
    println!("made with a loaf in hand: {:?}", &with[before..]);

    // Started again, the world makes it as before.
    let (sequence, before) = (h.sequence, with.len());
    drop(h);
    drop(god.ws);
    drop(process);
    let process = serve_with(&w, &socket, None);
    process.line("listening ", 120);
    let mut h = Hand::new(&socket, &w, Id::new(scope, 1).unwrap());
    h.sequence = sequence;
    walked(&mut h, &w, 5_600_000);
    let got = does(&mut h, "mine:greet", at);
    assert_eq!(got.kind, 1, "the greeting after a restart: {got:?}");
    assert_eq!(names(&made(&w, body)[before..]), [&*named, "souls:wave"]);
    drop(process);
}

/// A movement of the right hand to a point of the thing: out to the side, there from `there` to 650 thousandths of its two
/// seconds, and down. The world has its contact 0.8 s after it begins.
fn to_the_point(there: u32) -> String {
    let down = "[60,20,-600]";
    format!(
        r#"{{"claims":["manipulator"],"blocks":["manipulator"],"cancels_on":["claim_taken"],"effector":"hand",
        "reach_mm":700,"phases":{{"start_up_us":800000,"slide_us":500000,"recovery_us":700000}},
        "draw":{{"keys":[{{"at_permille":0,"hands":[null,{down}]}},{{"at_permille":200,"hands":[null,[100,450,100]]}},
        {{"at_permille":{there},"hands":[null,"point"]}},{{"at_permille":650,"hands":[null,"point"]}},
        {{"at_permille":1000,"hands":[null,{down}]}}]}}}}"#
    )
}

/// #11060: a creator's movement whose hand goes to a point of the thing, of two kinds that have nothing in common but the
/// key: a bell with its rim before the chest and a stone with a mark above the shoulder. The Soul walks up to each, as for a
/// common move. At a lamp that hangs beyond an arm's reach it is refused, and nobody moves a hand.
#[tokio::test(flavor = "multi_thread")]
async fn a_movement_to_a_point_is_made_at_the_point_its_step_names_and_beyond_reach_not_at_all() {
    let (w, socket, process, scope, mut god) = opened("ownpt", 1).await;
    let table = |there: u32| format!(r#"{{"ring_wide":{}}}"#, to_the_point(there));
    let at = |p: &str| format!(r#"{{"step":"move","move":"ring_wide","at":"{p}"}}"#);
    let tall = |kind: &str, point: &str, up: u32, there: u32, step: &str| {
        board(kind, &table(there), step)
            .replacen("knob", point, 1)
            .replacen("[0,900,0]", &format!("[0,{up},0]"), 1)
            .replacen("[300,900,300]", &format!("[300,{},300]", up + 250), 1)
    };
    god.refused(
        &w,
        &tall("mine:bell", "rim", 1000, 400, &step("ring_wide")),
        ["forms.greet.steps.0.at", "goes to a point of the thing"],
    )
    .await;
    god.refused(
        &w,
        &tall("mine:bell", "rim", 1000, 500, &at("rim")),
        [
            "moves.ring_wide.draw.keys.2.at_permille",
            "at 400, not at 500",
        ],
    )
    .await;

    let mut h = Hand::new(&socket, &w, Id::new(scope, 1).unwrap());
    walked(&mut h, &w, 3 * M);
    let body = body_of(&w, h.soul);
    for (kind, point, up, x) in [
        ("mine:bell", "rim", 1000, 6 * M),
        ("mine:stone", "mark", 1550, 9 * M),
    ] {
        let full = god
            .defines(&w, &tall(kind, point, up, 400, &at(point)))
            .await;
        let thing = god.places(&w, &full, x).await;
        walked(&mut h, &w, x - 2 * M);
        let before = told(&w, body).len();
        let got = does(&mut h, "mine:greet", thing);
        println!("{kind} from two metres: {got:?}");
        assert_eq!(got.kind, 1, "{kind}: {got:?}");
        let gone = body_at(&w, body).x - (x - 2 * M);
        assert!(gone > 500_000, "{kind}: it walked up to it, {gone} um");
        let now = told(&w, body);
        println!("{kind}: {:?}", &now[before..]);
        let [Value::Map(r)] = &now[before..] else {
            panic!("{kind}: one movement: {:?}", &now[before..]);
        };
        assert_eq!(text(&r[&2]), format!("{full}/ring_wide"));
        assert_eq!(text(&r[&6]), point, "the point its step names");
    }
    let lamp = tall("mine:lamp", "bulb", 100, 400, &at("bulb"));
    let full = god.defines(&w, &lamp).await;
    let thing = god.places_at(&w, &full, 12 * M, 4 * M).await;
    let before = told(&w, body).len();
    let got = does(&mut h, "mine:greet", thing);
    println!("a lamp 4 m up: {got:?}");
    refused_as(&got, "out-of-reach", "mine:lamp");
    assert_eq!(told(&w, body).len(), before, "no hand moves");
    drop(process);
}

/// #11060: a board used from one standing point serves whoever comes next, with a movement of the creator's as with a
/// common one (#10293): the first Soul stays on the point, and the second one's walk ends beside it, within the movement's
/// own reach.
#[tokio::test(flavor = "multi_thread")]
async fn a_second_soul_reaches_the_point_while_the_first_rests_where_one_stands_for_it() {
    let (w, socket, process, scope, mut god) = opened("ownnext", 2).await;
    let steps =
        r#"{"step":"walk_to","point":"front"},{"step":"move","move":"ring_wide","at":"knob"}"#;
    let record = board(
        "mine:board",
        &format!(r#"{{"ring_wide":{}}}"#, to_the_point(400)),
        steps,
    )
    // Not far enough to be made from behind the one who stands on the point.
    .replacen("\"reach_mm\":700", "\"reach_mm\":500", 1)
    .replacen(
        r#""points":{"#,
        r#""points":{"front":{"role":"stand","at_mm":[0,0,800],"yaw_mdeg":180000},"#,
        1,
    )
    .replacen("[0,900,0]", "[0,1320,65]", 1)
    .replacen("[300,900,300]", "[1600,1960,400]", 1);
    let full = god.defines(&w, &record).await;
    let at = god.places(&w, &full, 6 * M).await;
    let front = v3(6 * M, 0, 6_800_000);
    let mut stood = Vec::new();
    for n in [1, 2] {
        let mut h = Hand::new(&socket, &w, Id::new(scope, n).unwrap());
        h.walk_to(w.ground, v3(6 * M, 0, 10 * M));
        let got = socket_end(&mut h.s);
        assert_eq!(got.kind, 1, "Soul {n} walks: {got:?}");
        let body = body_of(&w, h.soul);
        let got = does(&mut h, "mine:greet", at);
        println!("Soul {n}: {got:?}, at {:?}", body_at(&w, body));
        assert_eq!(got.kind, 1, "Soul {n}: {got:?}");
        assert_eq!(names(&made(&w, body)), [&*format!("{full}/ring_wide")]);
        stood.push((body, h));
    }
    let off = |b: Id| {
        let p = body_at(&w, b);
        (p.x - front.x).abs().max((p.z - front.z).abs())
    };
    let (first, second) = (off(stood[0].0), off(stood[1].0));
    println!("from the standing point: the first {first} um, the second {second} um");
    assert!(first < 100_000, "the first stays on the point: {first} um");
    assert!(second > 300_000, "the second stands beside it: {second} um");
    drop(process);
}

/// A movement longer than any of the world's own moves is made to its end, and the act ends well.
#[tokio::test(flavor = "multi_thread")]
async fn a_movement_of_twelve_seconds_is_made_to_its_end() {
    let (w, socket, process, scope, mut god) = opened("ownlong", 1).await;
    let long = raised("[null,[180,90,190]]", "").replace("900000", "11500000");
    let moves = format!(r#"{{"vigil":{long}}}"#);
    let kind = god
        .defines(&w, &board("mine:board", &moves, &step("vigil")))
        .await;
    let at = god.places(&w, &kind, 6 * M).await;
    let mut h = Hand::new(&socket, &w, Id::new(scope, 1).unwrap());
    walked(&mut h, &w, 5_600_000);
    let begun = Instant::now();
    let got = does(&mut h, "mine:greet", at);
    println!("after {:?}: {got:?}", begun.elapsed());
    assert_eq!(got.kind, 1, "kept to its end: {got:?}");
    assert!(begun.elapsed() >= Duration::from_secs(11));
    drop(process);
}

/// An activity of two, `plain`, with `moves` of its own, whose roles each name `mv` and no place: each stays where it
/// stands.
fn shared(plain: &str, moves: &str, mv: &str, beat: bool) -> String {
    let beat = if beat { r#","on_beat":true"# } else { "" };
    of_two(plain, moves, &format!(r#""move":"{mv}"{beat}"#))
}

/// An activity of two, `plain`, with `moves` of its own, whose roles each say `does` and no place.
fn of_two(plain: &str, moves: &str, does: &str) -> String {
    let role = format!(r#"{{"need":"required",{does},"places":{{"in":"here","within_mm":6000}}}}"#);
    let link =
        |n: u8| format!(r#"{{"n":{n},"from":"body","most":1,"audience":{{"rule":"everyone"}}}}"#);
    format!(
        r#"{{"format":"souls-entry/1","kind":"{plain}","owner":"thing",
        "links":{{"one":{},"other":{}}},
        "geometry":{{"bounds_mm":[600,100,600]}},"moves":{moves},"forms":{{}},
        "roles":{{"one":{role},"other":{role}}},
        "motion":{{"how":"fixed"}},"loose":{{"ever":true}},
        "text":{{"card":"Two make one movement, each where it stands."}},"card":{{"text":"card"}}}}"#,
        link(1),
        link(2)
    )
}

/// What `f` finds, waited for.
fn found<T>(what: &str, mut f: impl FnMut() -> Option<T>) -> T {
    let end = Instant::now() + Duration::from_secs(30);
    loop {
        if let Some(t) = f() {
            return t;
        }
        assert!(Instant::now() < end, "timed out: {what}");
        std::thread::sleep(Duration::from_millis(100));
    }
}

/// The live activity of kind `plain`: how many are in it, and whether it has started.
fn live(w: &Seeded, plain: &str) -> Option<(Id, usize, bool)> {
    let (copy, _) = served_copy(w);
    let of = format!("{plain}_activity@");
    let state = copy.tree().to_state();
    let (id, n) = (state.nodes.iter()).find(|(_, n)| n.kind.as_str().starts_with(&of))?;
    let members = match n.fields.get(&F_MEMBERS) {
        Some(Value::Array(m)) => m.len(),
        _ => 0,
    };
    Some((
        *id,
        members,
        n.fields.get(&F_STATE) == Some(&Value::Uint(2)),
    ))
}

fn asks(h: &mut Hand, verb: &str, target: Id, name: Option<&str>) {
    let p = name.map(|n| (1, Value::Text(Name::new(n).unwrap())));
    h.send(verb, target, p.into_iter().collect());
    let got = socket_end(&mut h.s);
    assert_eq!(got.kind, 1, "{verb} {name:?}: {got:?}");
}

/// The two of `hands` in the activity `plain`, which the world serves since its definition: proposed by the first,
/// joined by both and started.
fn together(w: &Seeded, hands: &mut [Hand], plain: &str) {
    let row = served_row(w, plain);
    assert!(
        row.get("near_m").is_none(),
        "nobody need stand near: {row:?}"
    );
    begins(w, hands, plain, &row);
}

/// The row the world serves for the activity `plain`.
fn served_row(w: &Seeded, plain: &str) -> json::Value {
    found("the activity is served", || {
        let text = std::fs::read_to_string(w.dir.join("activities.json")).ok()?;
        let all = json::parse(&text).ok()?;
        let mut rows = all.get("activities")?.arr()?.iter();
        rows.find(|a| a.get("kind").and_then(json::Value::str) == Some(plain))
            .cloned()
    })
}

/// The two of `hands` propose, join and start the activity `plain`, served as `row`.
fn begins(w: &Seeded, hands: &mut [Hand], plain: &str, row: &json::Value) {
    let name = row.get("name").and_then(json::Value::str).unwrap();
    asks(&mut hands[0], "activity:propose", w.ground, Some(name));
    let (a, ..) = found("the proposed activity", || live(w, plain));
    asks(&mut hands[0], "activity:join", a, Some("mine:one"));
    asks(&mut hands[1], "activity:join", a, Some("mine:other"));
    if live(w, plain).is_some_and(|(_, _, started)| !started) {
        asks(&mut hands[0], "activity:start", a, None);
    }
}

/// Both leave the activity `plain`, or it ended with its movements.
fn over(w: &Seeded, hands: &mut [Hand], plain: &str, beat: bool) {
    if beat {
        let (a, ..) = live(w, plain).expect("it goes on until they leave");
        for h in hands.iter_mut() {
            asks(h, "activity:leave", a, None);
        }
    }
    found("nobody is in it", || {
        live(w, plain)
            .is_none_or(|(_, members, _)| members == 0)
            .then_some(())
    });
}

/// A role names a movement of its own. Each member makes it where it stands, three metres from the other, off the beat
/// and on it. One with a hand full is refused a movement of both hands, by name, and stays a member.
#[tokio::test(flavor = "multi_thread")]
async fn a_roles_own_movement_is_made_where_each_member_stands_and_full_hands_leave_nobody_out() {
    let (w, socket, process, scope, mut god) = opened("ownrole", 2).await;
    let table = format!(
        r#"{{"salute":{},"cheer_on":{}}}"#,
        raised("[null,[180,90,190]]", ""),
        raised("[[180,90,190],[180,90,190]]", "")
    );
    let loaf_kind = god.defines(&w, &loaf()).await;
    let loaf = god.places(&w, &loaf_kind, 10 * M).await;
    let mut hands: Vec<Hand> = (1..=2)
        .map(|n| Hand::new(&socket, &w, Id::new(scope, n).unwrap()))
        .collect();
    for (h, x) in hands.iter_mut().zip([5 * M, 8 * M]) {
        walked(h, &w, x);
    }
    let bodies: Vec<Id> = hands.iter().map(|h| body_of(&w, h.soul)).collect();
    // The last movement of `body` that is one of the kind `full`.
    let last = |body: Id, full: &str| {
        let mut all = made(&w, body).into_iter().rev();
        all.find(|(n, _)| n.starts_with(full))
    };

    for (plain, beat) in [("mine:rally", false), ("mine:drill", true)] {
        let full = god
            .defines(&w, &shared(plain, &table, "salute", beat))
            .await;
        together(&w, &mut hands, plain);
        for body in &bodies {
            let (name, with) = found("each makes it", || last(*body, &full));
            println!("{plain}: {name} with {with:?}");
            assert_eq!(name, format!("{full}/salute"));
            assert_eq!(with, ["souls:hand-right"]);
        }
        over(&w, &mut hands, plain, beat);
    }

    walked(&mut hands[1], &w, 9_600_000);
    let got = does(&mut hands[1], "mine:take", loaf);
    assert_eq!(got.kind, 1, "the loaf is taken: {got:?}");
    walked(&mut hands[1], &w, 8 * M);
    for (plain, beat) in [("mine:cheers", false), ("mine:chant", true)] {
        let full = god
            .defines(&w, &shared(plain, &table, "cheer_on", beat))
            .await;
        together(&w, &mut hands, plain);
        let of = format!("worldd: {}'s move was not aimed: ", show(bodies[1]));
        let why = process.line(&of, 30);
        println!("{plain}: {why}");
        assert!(
            why.contains("hands-full") && why.contains("cheer_on"),
            "{why}"
        );
        let (_, with) = found("the other makes it", || last(bodies[0], &full));
        assert_eq!(with.len(), 2, "{with:?}");
        assert_eq!(last(bodies[1], &full), None, "not with a full hand");
        if beat {
            let now = live(&w, plain).expect("it goes on");
            assert_eq!(now.1, 2, "both are in it still");
        }
        over(&w, &mut hands, plain, beat);
    }
    drop(process);
}

/// #10932: what each role's members do is served beside the role, and whether it touches another: whoever is asked for a
/// hug knows it for one before it says yes.
#[test]
fn a_served_activity_says_what_its_roles_do_and_what_touches() {
    let text = |k: &str| std::fs::read_to_string(content(&format!("together/{k}.json"))).unwrap();
    let mut entries: Vec<(String, json::Value)> = ["hug", "dance_together", "follow"]
        .iter()
        .map(|k| (format!("eden:{k}"), json::parse(&text(k)).unwrap()))
        .collect();
    // A creator's own: the hug's entry with a clap in the hug's place.
    let claps = text("hug").replace(r#""move": "hug""#, r#""move": "clap""#);
    let claps = claps.replace("eden:hug", "mine:applause");
    entries.push(("mine:applause".to_owned(), json::parse(&claps).unwrap()));
    let kinds = worldd::activity_kinds::activity_kinds(&entries).unwrap();
    let library = worldd::moves::library().unwrap();
    let served = worldd::activity_kinds::served_activities(&entries, &kinds, &library);
    let makes = |kind: &str| -> Vec<String> {
        let mut rows = served.get("activities").unwrap().arr().unwrap().iter();
        let row = rows.find(|a| a.get("kind").and_then(json::Value::str) == Some(kind));
        let roles = row.unwrap().get("roles").unwrap().arr().unwrap().iter();
        roles
            .map(|r| r.get("moves").map(json::Value::to_json).unwrap_or_default())
            .collect()
    };
    let hugs = r#"[{"move":"hug","touches":true}]"#;
    assert_eq!(makes("eden:hug"), [hugs, hugs]);
    let claps = r#"[{"move":"clap"}]"#;
    assert_eq!(makes("mine:applause"), [claps, claps], "touching nobody");
    let dances = r#"[{"move":"dance"}]"#;
    assert_eq!(makes("eden:dance_together"), [dances, dances]);
    assert_eq!(makes("eden:follow"), ["", ""]);
}

/// #10932: a creator's greeting of several movements in order, for two who meet on open ground. Whoever is asked is told
/// the whole list by the world before it says yes. Both make each at one moment, the next when the one before has ended
/// for both, the clap and the creator's own where each stands, metres apart; then it is over. A list that cannot be made
/// is refused as it is defined, by its path.
#[tokio::test(flavor = "multi_thread")]
async fn two_make_a_greeting_of_several_movements_in_order_and_together() {
    let (w, socket, process, scope, mut god) = opened("ownlist", 2).await;
    let table = format!(r#"{{"salute":{}}}"#, raised("[null,[180,90,190]]", ""));
    let list = |l: &str| of_two("mine:welcome", &table, &format!(r#""moves":[{l}]"#));
    for (l, at, why) in [
        (r#""wave""#, "roles.one.moves", "a list of 2 to 8 movements"),
        (r#""wave","clapp""#, "roles.one.moves.1", "nearest: clap"),
        (
            r#""hold_hand","wave""#,
            "roles.one.moves.0",
            "lasts until somebody leaves",
        ),
    ] {
        god.refused(&w, &list(l), [at, why]).await;
    }
    let full = god
        .defines(&w, &list(r#""wave","salute","clap","bow""#))
        .await;
    let mut hands: Vec<Hand> = (1..=2)
        .map(|n| Hand::new(&socket, &w, Id::new(scope, n).unwrap()))
        .collect();
    for (h, x) in hands.iter_mut().zip([5 * M, 8 * M]) {
        walked(h, &w, x);
    }
    let bodies: Vec<Id> = hands.iter().map(|h| body_of(&w, h.soul)).collect();
    let row = served_row(&w, "mine:welcome");
    let own = format!("{full}/salute");
    let roles = row.get("roles").and_then(json::Value::arr).unwrap();
    for r in roles {
        assert_eq!(
            r.get("moves").map(json::Value::to_json),
            Some(format!(
                r#"[{{"move":"wave"}},{{"move":"{own}"}},{{"move":"clap"}},{{"move":"bow"}}]"#
            )),
            "what whoever is asked says yes to"
        );
    }
    let before = bodies.iter().map(|b| told(&w, *b).len());
    let before: Vec<usize> = before.collect();
    begins(&w, &mut hands, "mine:welcome", &row);
    over(&w, &mut hands, "mine:welcome", false);
    let started = |i: usize| -> Vec<(String, u64, Id)> {
        let all = told(&w, bodies[i]);
        let mut out: Vec<(String, u64, Id)> = Vec::new();
        for r in &all[before[i]..] {
            let Value::Map(r) = r else { panic!("{r:?}") };
            let Value::Uint(at) = &r[&7] else {
                panic!("{r:?}")
            };
            let to = replica::effects::read_id(&r[&5]).unwrap();
            let one = (text(&r[&2]), *at, to);
            if !out.contains(&one) {
                out.push(one);
            }
        }
        out
    };
    let (one, other) = (started(0), started(1));
    println!("one: {one:?}\nother: {other:?}");
    let names: Vec<&str> = one.iter().map(|m| m.0.as_str()).collect();
    assert_eq!(names, ["souls:wave", &own, "souls:clap", "souls:bow"]);
    let when = |l: &[(String, u64, Id)]| -> Vec<(String, u64)> {
        l.iter().map(|m| (m.0.clone(), m.1)).collect()
    };
    assert_eq!(when(&one), when(&other), "both make each at one moment");
    let at_whom: Vec<Id> = one.iter().map(|m| m.2).collect();
    let (me, it) = (bodies[0], bodies[1]);
    assert_eq!(at_whom, [it, me, me, it], "turned to the other, or alone");
    assert!(one.windows(2).all(|m| m[0].1 < m[1].1), "in order");
    drop(process);
}

/// The baby of the creators' help: carried in one hand, and rocked with the hand that holds it, eight seconds unless told.
const BABY: &str = r#"{"format": "souls-entry/1", "kind": "mine:baby", "owner": "thing",
 "points": {"grip": {"role": "grip", "at_mm": [0, 70, 0]}}, "geometry": {"bounds_mm": [170, 140, 100]},
 "moves": {"rock": {"claims": ["manipulator"], "blocks": ["manipulator"], "cancels_on": ["claim_taken"],
   "effector": "hand", "reach_mm": 700, "uses_held": true, "phases": {"start_up_us": 500000, "recovery_us": 2500000},
   "draw": {"loop": true, "keys": [{"at_permille": 0, "hands": [null, [260, -60, -200]]},
     {"at_permille": 500, "hands": [null, [260, 60, -160]]}]}}},
 "forms": {"take": {"who": "anyone", "starts": "act", "needs": [{"need": "hand", "free": true}],
     "steps": [{"step": "take"}], "effects": [{"change": "reparent", "what": "this", "into": "actor_hand", "event": "taken"}]},
   "rock": {"who": "holder", "starts": "act", "takes": {"for": {"type": "count"}}, "needs": [{"need": "held_by_actor"}],
     "steps": [{"step": "move", "move": "rock", "for_s": {"arg": "for", "default": 8}}], "effects": []}},
 "motion": {"how": "one_hand"}, "loose": {"ever": true}}"#;

/// `verb` at `thing`, sent a second and a half after a walk to `to` on the open ground: the first of the two that ends,
/// then the other and how long after.
fn on_the_way(h: &mut Hand, w: &Seeded, verb: &str, thing: Id, to: i64) -> (Got, Got, Duration) {
    h.walk_to(w.ground, v3(to, 0, 7 * M));
    std::thread::sleep(Duration::from_millis(1_500));
    h.send(verb, thing, BTreeMap::new());
    let first = socket_end(&mut h.s);
    let since = Instant::now();
    let second = socket_end(&mut h.s);
    let after = since.elapsed();
    println!("{verb} on the way: {first:?}, then after {after:?} {second:?}");
    (first, second, after)
}

/// #10932: a creator's movement of the hands alone is made while its Soul walks, as a wave is (intents rule 10, #4171):
/// the act ends in the middle of the way, and the walk goes on to its own end. One that leans takes the legs, so the walk
/// ends for it. A baby in the hand is rocked on the way, and on after the walk has ended, until its own time is over.
#[tokio::test(flavor = "multi_thread")]
async fn a_creators_movement_of_the_hands_is_made_on_the_way_and_the_walk_goes_on() {
    let (w, socket, process, scope, mut god) = opened("ownwalk", 1).await;
    let salute = raised("[null,[180,90,190]]", "");
    let leans = salute
        .replace(
            r#""at_permille":500,"#,
            r#""at_permille":500,"lean_mrad":200,"#,
        )
        .replace(r#"["manipulator"]"#, r#"["manipulator","locomotion"]"#);
    let table = format!(r#"{{"salute":{salute},"bow_low":{leans}}}"#);
    let bend = format!(
        r#""forms":{{"bend":{{"who":"anyone","starts":"act","steps":[{}]}},"#,
        step("bow_low")
    );
    let entry = board("mine:board", &table, &step("salute")).replace(r#""forms":{"#, &bend);
    let full = god.defines(&w, &entry).await;
    let at = god.places(&w, &full, 9 * M).await;
    let baby_kind = god.defines(&w, BABY).await;
    let baby = god.places(&w, &baby_kind, 12 * M).await;
    let mut h = Hand::new(&socket, &w, Id::new(scope, 1).unwrap());
    walked(&mut h, &w, 5 * M);
    let body = body_of(&w, h.soul);
    let (saluted, walk, after) = on_the_way(&mut h, &w, "mine:greet", at, 14 * M);
    assert_eq!((saluted.kind, walk.kind), (1, 1), "both are done");
    assert!(after > Duration::from_secs(1), "it walked on for {after:?}");
    let (walk, bent, _) = on_the_way(&mut h, &w, "mine:bend", at, 5 * M);
    assert_eq!((walk.reason.as_str(), bent.kind), ("claim-taken", 1));
    let [salute, low] = ["salute", "bow_low"].map(|n| format!("{full}/{n}"));
    assert_eq!(names(&made(&w, body)), [&*salute, &*low]);

    walked(&mut h, &w, 11_400_000);
    let got = does(&mut h, "mine:take", baby);
    assert_eq!(got.kind, 1, "the baby is taken up: {got:?}");
    let (walk, rocked, after) = on_the_way(&mut h, &w, "mine:rock", baby, 5 * M);
    assert_eq!((walk.kind, rocked.kind), (1, 1), "both are done");
    assert!(after > Duration::from_secs(1), "rocked on for {after:?}");
    let then = made(&w, body);
    let rock = format!("{baby_kind}/rock");
    println!("made: {:?}", &then[2..]);
    assert!(then[2..].iter().any(|(n, _)| *n == rock));
    let (copy, _) = served_copy(&w);
    let t = copy.tree();
    let n = t.node(t.handle(baby).unwrap()).unwrap();
    assert_eq!(n.parent(), Some(body), "the baby is still in the hand");
    drop(process);
}

static RD_OLD: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);

fn rd_bin() -> String {
    if RD_OLD.load(std::sync::atomic::Ordering::SeqCst) {
        std::env::var("RD_OLD_WORLDD").expect("RD_OLD_WORLDD")
    } else {
        env!("CARGO_BIN_EXE_worldd").to_owned()
    }
}

fn rd_row(w: &Seeded, plain: &str) -> Option<String> {
    let text = std::fs::read_to_string(w.dir.join("activities.json")).ok()?;
    let all = json::parse(&text).ok()?;
    let mut rows = all.get("activities")?.arr()?.iter();
    rows.find(|a| a.get("kind").and_then(json::Value::str) == Some(plain))
        .map(json::Value::to_json)
}

fn rd_try(h: &mut Hand, verb: &str, target: Id, name: Option<&str>) -> Got {
    let p = name.map(|n| (1, Value::Text(Name::new(n).unwrap())));
    h.send(verb, target, p.into_iter().collect());
    let got = socket_end(&mut h.s);
    println!("RD   {verb} {name:?}: {} {} {}", got.kind, got.reason, got.detail);
    got
}

/// Reader D's trial, never landed: a world that has used a list is served by the version before, then by this one.
#[tokio::test(flavor = "multi_thread")]
async fn rd_there_and_back() {
    let (w, socket, process, scope, mut god) = opened("rdback", 2).await;
    let table = format!(r#"{{"salute":{}}}"#, raised("[null,[180,90,190]]", ""));
    let welcome = of_two("mine:welcome", &table, r#""moves":["wave","salute","clap","bow"]"#);
    let full = god.defines(&w, &welcome).await;
    let _ = god.defines(&w, &of_two("mine:hello", &table, r#""move":"wave""#)).await;
    let thing = god.places(&w, &full, 12 * M).await;
    let hello_name = |w: &Seeded, k: &str| {
        let r = rd_row(w, k)?;
        let v = json::parse(&r).unwrap();
        Some(v.get("name").and_then(json::Value::str).unwrap().to_owned())
    };
    let mut hands: Vec<Hand> = (1..=2).map(|n| Hand::new(&socket, &w, Id::new(scope, n).unwrap())).collect();
    for (h, x) in hands.iter_mut().zip([5 * M, 8 * M]) {
        walked(h, &w, x);
    }
    let bodies: Vec<Id> = hands.iter().map(|h| body_of(&w, h.soul)).collect();
    let row = served_row(&w, "mine:welcome");
    begins(&w, &mut hands, "mine:welcome", &row);
    over(&w, &mut hands, "mine:welcome", false);
    println!("RD this: {:?}", names(&made(&w, bodies[0])));
    // Begun again, and the world is stopped in the middle of the list.
    begins(&w, &mut hands, "mine:welcome", &row);
    std::thread::sleep(Duration::from_millis(1_200));
    println!("RD this, stopped with it live: {:?}", live(&w, "mine:welcome"));
    let stop = made(&w, bodies[0]).len();
    let mut seqs: Vec<u64> = hands.iter().map(|h| h.sequence).collect();
    drop(hands);
    drop(god.ws);
    drop(process);

    for (old, who) in [(true, "before"), (false, "this again"), (true, "before again"), (false, "this at last")] {
        RD_OLD.store(old, std::sync::atomic::Ordering::SeqCst);
        println!("RD == {who}: {}", rd_bin());
        let process = serve_with(&w, &socket, None);
        process.line("listening ", 120);
        std::thread::sleep(Duration::from_secs(2));
        println!("RD {who}: mine:welcome served: {:?}", rd_row(&w, "mine:welcome").map(|r| r.len()));
        println!("RD {who}: mine:hello served: {:?}", rd_row(&w, "mine:hello").map(|r| r.len()));
        println!("RD {who}: live welcome: {:?}", live(&w, "mine:welcome"));
        assert!(served_copy(&w).0.tree().handle(thing).is_some(), "{who}: the thing is there");
        assert_eq!(rd_row(&w, "mine:welcome").is_some(), !old, "{who}: served only by the version that knows it");
        assert!(rd_row(&w, "mine:hello").is_some(), "{who}: the other kind is served all along");
        let mut hands: Vec<Hand> = (1..=2).map(|n| Hand::new(&socket, &w, Id::new(scope, n).unwrap())).collect();
        for (h, s) in hands.iter_mut().zip(&seqs) {
            h.sequence = *s;
        }
        for (h, x) in hands.iter_mut().zip([5_500_000, 8_500_000]) {
            h.walk_to(w.ground, v3(x, 0, 6 * M));
            let got = socket_end(&mut h.s);
            println!("RD {who}: a walk: {} {} {}", got.kind, got.reason, got.detail);
        }
        for k in ["mine:hello", "mine:welcome"] {
            let before = made(&w, bodies[0]).len();
            let Some(name) = hello_name(&w, k) else {
                println!("RD {who}: {k} is not offered");
                rd_try(&mut hands[0], "activity:propose", w.ground, Some(row.get("name").and_then(json::Value::str).unwrap()));
                continue;
            };
            rd_try(&mut hands[0], "activity:propose", w.ground, Some(&name));
            std::thread::sleep(Duration::from_millis(500));
            let Some((a, ..)) = live(&w, k) else {
                println!("RD {who}: {k} is not live");
                continue;
            };
            rd_try(&mut hands[0], "activity:join", a, Some("mine:one"));
            rd_try(&mut hands[1], "activity:join", a, Some("mine:other"));
            if live(&w, k).is_some_and(|(_, _, s)| !s) {
                rd_try(&mut hands[0], "activity:start", a, None);
            }
            std::thread::sleep(Duration::from_secs(14));
            println!("RD {who}: {k} then live: {:?}", live(&w, k));
            println!("RD {who}: made {:?}", names(&made(&w, bodies[0])[before..]));
        }
        seqs = hands.iter().map(|h| h.sequence).collect();
        drop(hands);
        drop(process);
    }
    println!("RD records at the first stop: {stop}, at the end: {}", made(&w, bodies[0]).len());
}

/// Reader D's trial, never landed: two have joined what nobody has started, one leaves; with one movement and with a list.
#[tokio::test(flavor = "multi_thread")]
async fn rd_leave_before_the_start() {
    let (w, socket, process, scope, mut god) = opened("rdleave", 2).await;
    let table = format!(r#"{{"salute":{}}}"#, raised("[null,[180,90,190]]", ""));
    let _ = god.defines(&w, &of_two("mine:hello", &table, r#""move":"wave""#)).await;
    let _ = god.defines(&w, &of_two("mine:welcome", &table, r#""moves":["wave","clap"]"#)).await;
    let mut hands: Vec<Hand> = (1..=2).map(|n| Hand::new(&socket, &w, Id::new(scope, n).unwrap())).collect();
    for (h, x) in hands.iter_mut().zip([5 * M, 8 * M]) {
        walked(h, &w, x);
    }
    for k in ["mine:hello", "mine:welcome"] {
        let row = served_row(&w, k);
        let name = row.get("name").and_then(json::Value::str).unwrap().to_owned();
        rd_try(&mut hands[0], "activity:propose", w.ground, Some(&name));
        let (a, ..) = found("the proposed activity", || live(&w, k));
        rd_try(&mut hands[0], "activity:join", a, Some("mine:one"));
        rd_try(&mut hands[1], "activity:join", a, Some("mine:other"));
        println!("RD {k}: both in it: {:?}", live(&w, k));
        rd_try(&mut hands[1], "activity:leave", a, None);
        std::thread::sleep(Duration::from_secs(1));
        println!("RD {k}: after one left: {:?}", live(&w, k));
        rd_try(&mut hands[0], "activity:leave", a, None);
    }
    drop(process);
}

/// Reader D's trial, never landed: entries that are wrong or huge, one after another, and the world goes on.
#[tokio::test(flavor = "multi_thread")]
async fn rd_wrong_and_huge() {
    let (w, _socket, process, _scope, mut god) = opened("rdhuge", 1).await;
    let table = format!(r#"{{"salute":{}}}"#, raised("[null,[180,90,190]]", ""));
    let many = |n: usize| vec![r#""wave""#; n].join(",");
    let long = "w".repeat(500);
    for (what, does) in [
        ("500 of them", format!(r#""moves":[{}]"#, many(500))),
        ("a name of 500 letters", format!(r#""moves":["wave","{long}"]"#)),
        ("an empty name", r#""moves":["wave",""]"#.to_owned()),
        ("null", r#""moves":null"#.to_owned()),
        ("an object", r#""moves":{"0":"wave","1":"clap"}"#.to_owned()),
        ("lists in it", r#""moves":[["wave"],["clap"]]"#.to_owned()),
        ("both keys", r#""move":"wave","moves":["wave","clap"]"#.to_owned()),
        ("the key twice", r#""moves":["wave","clap"],"moves":["bow","hug","wave"]"#.to_owned()),
        ("on the beat", r#""moves":["wave","clap"],"on_beat":true"#.to_owned()),
        ("a held one first", r#""moves":["hold_hand","wave"]"#.to_owned()),
        ("a full name of nothing", r#""moves":["wave","mine:none@12200000000000000000000000000000000000000000000000000000000000000001/x"]"#.to_owned()),
        ("eight", format!(r#""moves":[{}]"#, many(8))),
    ] {
        let record = of_two("mine:odd", &table, &does);
        let got = god.edit(&w, vec![define(&w, &record)]).await;
        let d: String = got.detail.chars().take(260).collect();
        println!("RD {what}: {} {} ({} letters) {d}", got.kind, got.reason, got.detail.len());
    }
    println!("RD served after all that: {:?}", rd_row(&w, "mine:odd").map(|r| r.len()));
    drop(process);
}
