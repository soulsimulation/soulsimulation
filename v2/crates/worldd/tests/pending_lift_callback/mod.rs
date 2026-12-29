//! Real pending GenericLift admission, member departure, and native callback interleaving.
use std::collections::{BTreeMap, BTreeSet};
use std::time::Duration;

use crate::answers::{self, Config};
use crate::bodies::Bodies;
use crate::checkers::Rules;
use import_eden::Import;
use replica::activity::ActivityKind;
use replica::apply::Replica;
use replica::bodies::{Class, Family, Resource};
use replica::effects::{
    Actor, Body, Cause, Change, ChangeRec, Effect, Envelope, Header, Part, Rest, schema_hash,
};
use replica::encode::{Name, Value, decode, encode};
use replica::ids::{Hash, Id, Purpose, Scope, Version};
use replica::intents::{Intent, Target};
use replica::pose::{Frame, Pose, Quat, Support, Vec3};
use replica::rules::json::{Value as Json, parse};
use replica::tree::Rules as TreeRules;
use replica::world_model::{Audience, Kind};
use sim::links::Doors;
use sim::log::{Mem, recover};
use sim::walk::town::Town;

const LINEAGE: Scope = Scope([0xc2; 16]);
const PLACE: &str = "souls:place";
const WALKER: &str = "test:walker";
const PLANK: &str = "test:plank";
const CARRY: &str = "test:carry";
const POST: &str = "test:post";
const BAY: &str = "test:bay";
const OPEN_GROUND: &str = "eden:ground";
fn name(s: &str) -> Name {
    Name::new(s).unwrap()
}

fn full(plain: &str, n: u8) -> String {
    format!("{plain}@1220{}{n:02x}", "00".repeat(31))
}

fn fullname(plain: &str) -> String {
    kinds().into_iter().find(|(p, _)| *p == plain).unwrap().1
}

fn humanoid() -> Family {
    let r = |n: &str, class, slot| Resource {
        name: name(n),
        class,
        slot,
    };
    Family {
        name: name("souls:humanoid"),
        resources: vec![
            r("souls:leg-left", Class::Locomotion, None),
            r("souls:leg-right", Class::Locomotion, None),
            r("souls:hand-left", Class::Manipulator, Some(1)),
            r("souls:hand-right", Class::Manipulator, Some(2)),
            r("souls:voice", Class::Voice, None),
        ],
    }
}

fn town() -> (Town, Id) {
    let w = testworld::generate(1, 0).expect("the test world");
    let Import {
        tree, rules, nodes, ..
    } = import_eden::load(&w.text).expect("the test world loads");
    let v = Value::Map(BTreeMap::from([
        (
            1,
            Value::Bytes(Hash::of(Purpose::Fixture, b"souls/c2-town/1").to_bytes()),
        ),
        (2, Value::Bytes(schema_hash().to_bytes())),
        (3, Value::Bytes(nodes["world"].scope().0.to_vec())),
        (4, nodes["world"].to_value()),
        (5, Value::Uint(0)),
        (6, Value::Array(Vec::new())),
        (7, Value::Array(Vec::new())),
    ]));
    let header = Header::read(&encode(&v).unwrap()).unwrap();
    let next = tree.to_state().next;
    let ground = nodes["ground"];
    let town = Town::new(tree, ground, Doors::new(header, rules, next)).expect("the town");
    (town, ground)
}

fn ground() -> Id {
    town().1
}

fn id(n: u64) -> Id {
    Id::new(Scope([0x7c; 16]), n).unwrap()
}

fn w1() -> Id {
    id(1)
}

fn w2() -> Id {
    id(2)
}

fn plank() -> Id {
    id(5)
}

/// A third body, in no crew, 20 m from the plank: off the ground a lift of it cuts again.
fn w3() -> Id {
    id(3)
}

fn at3() -> Vec3 {
    Vec3::new(at2().x + 1_350_000, 0, at2().z - 20_000_000)
}

fn at1() -> Vec3 {
    Vec3::new(-40_000_000, 0, 30_000_000)
}

fn at2() -> Vec3 {
    Vec3::new(-42_700_000, 0, 30_000_000)
}

fn activity(kind: &str, roles: [&str; 2]) -> ActivityKind {
    let role = |r: &str| {
        Value::Map(BTreeMap::from([
            (1, Value::Text(name(r))),
            (2, Value::Text(name(&format!("{r}-place")))),
            (
                3,
                Value::Array(vec![Value::Map(BTreeMap::from([
                    (1, Value::Uint(2)),
                    (2, Value::Uint(4)),
                ]))]),
            ),
        ]))
    };
    ActivityKind::from_value(&Value::Map(BTreeMap::from([
        (1, Value::Text(name(&fullname(kind)))),
        (2, Value::Uint(1)),
        (3, Value::Array(roles.iter().map(|r| role(r)).collect())),
        (4, Value::Uint(60_000_000)),
        (5, Value::Uint(400_000)),
    ])))
    .expect("an activity kind")
}

fn create(node: Id, kind: &str, parent: Id, at: Vec3) -> (Id, Change) {
    (
        parent,
        Change::Create {
            node,
            kind: name(&fullname(kind)),
            pose: Pose {
                frame: Frame {
                    node: parent,
                    slot: None,
                },
                position: at,
                orientation: Quat::IDENTITY,
                support: Support::Surface {
                    surface: parent,
                    height: 0,
                },
            },
            audience: Audience::Everyone,
            fields: BTreeMap::new(),
        },
    )
}

fn world_of(changes: Vec<(Id, Change)>) -> Replica {
    let im = import_eden::load(&testworld::generate(1, 0).unwrap().text).unwrap();
    let h = import_eden::header(im.nodes["world"], &tree_rules()).unwrap();
    let mut r = Replica::start(h.stored()).unwrap();
    let mut effects = im.effects;
    for (node, change) in changes {
        // An entry's audience is that of what it creates.
        let audience = match &change {
            Change::Create { audience, .. } => *audience,
            _ => Audience::Everyone,
        };
        effects.push(Effect {
            envelope: Envelope {
                sequence: effects.len() as u64,
                at: 0,
                cause: Cause::World,
                actor: Actor::World,
                audience,
                node,
            },
            body: Body::Changes(vec![ChangeRec {
                change,
                rest: Rest::new(),
            }]),
            events: None,
            rest: Rest::new(),
        });
    }
    r.apply(&Part::of_effects(h.hash().to_bytes(), effects).unwrap())
        .unwrap();
    r
}

fn answer_in(frame: &[u8]) -> (u64, Result<Vec<u64>, String>) {
    let Value::Map(m) = decode(frame).unwrap().value else {
        panic!("a frame")
    };
    let Some(Value::Map(a)) = m.get(&2) else {
        panic!("an answer")
    };
    let Some(Value::Uint(sequence)) = a.get(&2) else {
        panic!("an answer's sequence: {a:?}")
    };
    let r = match (a.get(&3), a.get(&5)) {
        (Some(Value::Uint(1)), Some(Value::Array(e))) => Ok(e
            .iter()
            .map(|v| match v {
                Value::Uint(n) => *n,
                _ => panic!("an entry"),
            })
            .collect()),
        (Some(Value::Uint(2)), _) => match a.get(&4) {
            Some(Value::Text(t)) => Err(t.as_str().to_owned()),
            other => panic!("a refusal: {other:?}"),
        },
        other => panic!("an answer: {other:?}"),
    };
    (*sequence, r)
}

fn intent_bytes(
    soul: Id,
    sequence: u64,
    verb: &str,
    target: Option<Id>,
    parameters: BTreeMap<u64, Value>,
) -> Vec<u8> {
    let i = Intent {
        actor: Actor::Soul(soul),
        verb: name(verb),
        target: target.map(Target::Node),
        parameters,
        sequence,
        basis: Version {
            lineage: LINEAGE,
            zone: Id::new(LINEAGE, 0).unwrap(),
            epoch: 1,
            sequence: 0,
        }
        .to_value(),
        expiry: answers::now() + 60_000_000,
        resources: Vec::new(),
        fallbacks: Vec::new(),
        replaces: None,
        body: None,
        reflex: false,
    };
    encode(&i.to_value()).unwrap()
}

fn point(v: Vec3) -> BTreeMap<u64, Value> {
    let i =
        |n: i64| u64::try_from(n).map_or_else(|_| Value::Nint(n.unsigned_abs() - 1), Value::Uint);
    p(&[(1, Value::Array(vec![i(v.x), i(v.y), i(v.z)]))])
}

fn p(pairs: &[(u64, Value)]) -> BTreeMap<u64, Value> {
    pairs.iter().cloned().collect()
}

fn kinds() -> Vec<(&'static str, String)> {
    [PLACE, WALKER, PLANK, CARRY, OPEN_GROUND, POST, BAY]
        .iter()
        .enumerate()
        .map(|(i, k)| (*k, full(k, i as u8 + 1)))
        .collect()
}
fn tree_rules() -> TreeRules {
    let k = |owner: &str, children: &[&str], slots: &[u64], hands| Kind {
        owner: owner.into(),
        children: children.iter().map(|c| (*c).to_owned()).collect(),
        slots: slots
            .iter()
            .map(|s| (*s, BTreeSet::from(["thing".to_owned()])))
            .collect(),
        hands,
        fields: Default::default(),
    };
    let mut rules = TreeRules {
        sizes: Default::default(),
        kinds: BTreeMap::from([
            (
                fullname(PLACE),
                k("place", &["body", "thing", CARRY], &[], None),
            ),
            (
                fullname(OPEN_GROUND),
                k("place", &["body", "thing", CARRY], &[], None),
            ),
            (fullname(WALKER), k("family", &[], &[1, 2], None)),
            (fullname(PLANK), k("thing", &[CARRY], &[], Some(2))),
            (fullname(POST), k("thing", &[CARRY], &[], Some(2))),
            (fullname(BAY), k("thing", &["thing"], &[1, 2], None)),
            (fullname(CARRY), k("activity", &[], &[1], None)),
        ]),
        souls: [w1(), w2(), w4(), w5(), soul_of(w1()), soul_of(w2())].into(),
        audiences: BTreeMap::new(),
        plain: Default::default(),
        lends: Default::default(),
    };
    let im = import_eden::load(&testworld::generate(1, 0).unwrap().text).unwrap();
    let ground_kind = im
        .tree
        .node(im.tree.handle(im.nodes["ground"]).unwrap())
        .unwrap()
        .kind()
        .as_str()
        .to_owned();
    rules.kinds.extend(im.rules.kinds);
    rules
        .kinds
        .get_mut(&ground_kind)
        .unwrap()
        .children
        .insert(CARRY.into());
    rules
}
/// Where the plank and its crew are as a test begins (#9477).
#[derive(Clone, Copy, Debug, PartialEq)]
enum Scene {
    /// A plain load on the ground, a carrier at each end.
    Load,
    /// The same, a part.
    Part,
    /// The part lying, its foot at its place, its crew beside it to raise it; or standing there, to be lowered.
    Lying,
    Standing,
    /// The part in its place in a bay, its crew on the ground.
    Seated,
    /// A standing part on the ground and a bay for it: its crew puts it in and holds it there, which takes so many.
    Held(u8),
    /// Two plain loads, a crew at each.
    Two,
    /// [`Scene::Load`], its carriers bodies of Souls that can leave the world.
    Souls,
    /// [`Scene::Load`], the first carrier for its own Soul alone, and a standing first carrier taken to stand at its
    /// approach.
    Own,
}

fn w4() -> Id {
    id(11)
}
fn w5() -> Id {
    id(12)
}
fn plank2() -> Id {
    id(15)
}
fn bay() -> Id {
    id(16)
}

/// The Soul whose body `who` is where bodies are born and retired ([`Scene::Held`], [`Scene::Souls`]); elsewhere a body acts as itself.
fn soul_of(who: Id) -> Id {
    id(100 + who.counter())
}

impl Scene {
    /// Who acts for the body `who`.
    fn actor(self, who: Id) -> Id {
        match self {
            Scene::Held(_) | Scene::Souls => soul_of(who),
            _ => who,
        }
    }
}

/// The middle of the plank's place: halfway between the two carriers.
fn middle() -> Vec3 {
    Vec3::new(at2().x + 1_350_000, 0, at2().z)
}

/// The bodies of `scene` and where each stands.
fn stands(scene: Scene) -> Vec<(Id, Vec3)> {
    let m = middle();
    let beside = |x: i64, z: i64| Vec3::new(m.x + x, 0, m.z + z);
    let (a, b) = match scene {
        // The one who asks lifts the top; the other foots it.
        Scene::Lying => (beside(570_000, 2_000_000), beside(-570_000, 0)),
        Scene::Standing => (beside(570_000, 0), beside(-570_000, 0)),
        _ => (at1(), at2()),
    };
    let mut out = vec![(w1(), a), (w2(), b), (w3(), at3())];
    if scene == Scene::Two {
        out.push((w4(), Vec3::new(a.x, 0, a.z + 6_000_000)));
        out.push((w5(), Vec3::new(b.x, 0, b.z + 6_000_000)));
    }
    out
}

fn world_in(scene: Scene) -> Replica {
    let g = ground();
    let mut made: Vec<(Id, Change)> = stands(scene)
        .into_iter()
        .map(|(who, at)| create(who, WALKER, g, at))
        .collect();
    if scene == Scene::Own
        && let Change::Create { audience, .. } = &mut made[0].1
    {
        *audience = Audience::Of(w1());
    }
    let m = middle();
    match scene {
        Scene::Seated => {
            made.push(create(bay(), BAY, g, m));
            let (at, mut plank) = create(plank(), PLANK, bay(), Vec3::ZERO);
            if let Change::Create { pose, .. } = &mut plank {
                pose.frame.slot = Some(2);
                pose.support = Support::Slot;
            }
            made.push((at, plank));
        }
        Scene::Held(_) => {
            made.push(create(bay(), BAY, g, m));
            made.push(create(plank(), POST, g, m));
        }
        Scene::Lying => {
            let (at, mut plank) = create(plank(), PLANK, g, Vec3::new(m.x, 25_000, m.z));
            if let Change::Create { pose, .. } = &mut plank {
                let half = 759_250_125;
                pose.orientation = Quat::new(half, half, 0, 0).unwrap();
            }
            made.push((at, plank));
        }
        _ => made.push(create(plank(), PLANK, g, m)),
    }
    if let Scene::Held(_) | Scene::Souls = scene {
        for who in [w1(), w2()] {
            let link = Change::Link {
                link: id(200 + who.counter()),
                ty: name("souls:body-of"),
                ends: [who, soul_of(who)],
                owner: replica::world_model::End::First,
                audience: Audience::Everyone,
            };
            made.push((who, link));
        }
    }
    if scene == Scene::Two {
        let at = Vec3::new(m.x, 0, m.z + 6_000_000);
        made.push(create(plank2(), PLANK, g, at));
    }
    world_of(made)
}
fn world() -> Replica {
    world_in(Scene::Load)
}
fn bodies() -> Result<Bodies, replica::effects::Refusal> {
    bodies_in(Scene::Load)
}
fn bodies_in(scene: Scene) -> Result<Bodies, replica::effects::Refusal> {
    // The prepared map and canonical part must share the actual world's header.
    let replica = world_in(scene);
    let ground = ground();
    let doors = Doors::new(
        replica.header().clone(),
        tree_rules(),
        replica.tree().to_state().next,
    );
    let town = Town::new(replica.tree().frozen(), ground, doors).expect("world town");
    let frame = Frame {
        node: ground,
        slot: None,
    };
    let mut placed = Vec::new();
    for (who, at) in stands(scene) {
        placed.push(town.surfaces[&ground].place(who, frame, at, Quat::IDENTITY)?);
    }
    let mut b = Bodies::new(town, 50_000)?;
    for p in placed {
        b.add_body(humanoid(), p)?;
    }
    Ok(b)
}
/// [`bodies`], with a place to sit on the plank, its stand point where the third body stands.
fn bodies_by_a_place() -> Result<Bodies, replica::effects::Refusal> {
    let mut b = bodies()?;
    let floor = b.town.ground;
    let place = replica::effects::fixture_bytes(include_str!(
        "../../../replica/fixtures/seats/chair.diag"
    ))?;
    b.add_place(sim::slots::PlaceAt {
        thing: plank(),
        place: replica::moves::Place::from_value(&decode(&place).unwrap().value)?,
        point: Vec3::new(at3().x, 450_000, at3().z - 300_000),
        facing: Quat::IDENTITY,
        floor,
        more: Vec::new(),
        turns: Vec::new(),
        yaw: 0,
    })?;
    Ok(b)
}
fn replay(store: &Mem) -> Replica {
    replay_in(Scene::Load, store)
}
fn replay_in(scene: Scene, store: &Mem) -> Replica {
    let mut r = world_in(scene);
    for record in recover(&store.0.lock().unwrap().bytes).unwrap().records {
        if !sim::recorder::is_input(&record) {
            r.apply(&Part::read(&record).unwrap()).unwrap();
        }
    }
    r
}
fn terminal(rx: &std::sync::mpsc::Receiver<Vec<u8>>) -> Result<Vec<u64>, String> {
    loop {
        let f = rx
            .recv_timeout(Duration::from_secs(5))
            .expect("terminal answer");
        if answers::progress_of(&f).is_none() {
            return answer_in(&f).1;
        }
    }
}
/// What happens while the lift's prepared map waits for its write.
#[derive(Clone, Copy, PartialEq)]
enum Meanwhile {
    Nothing,
    AMemberLeaves,
    /// #8725: the third body sits on the plank.
    ABodySits,
}
fn queued_lift(meanwhile: Meanwhile) {
    let store = Mem::with(Vec::new());
    let (prepared, ready) = std::sync::mpsc::channel();
    let (resume, released) = std::sync::mpsc::channel();
    let mut cfg = Config::new(LINEAGE, 1);
    cfg.bodies = Some(Box::new(|_: &crate::bodies::Placed| bodies_by_a_place()));
    cfg.engine = Some((
        tree_rules(),
        vec![activity(CARRY, ["test:front", "test:back"])],
    ));
    cfg.part_checked = Some(Box::new(move |r, maps_prepared| {
        if r.step == crate::assembly::Step::GenericLift {
            prepared.send(maps_prepared).unwrap();
            released
                .recv_timeout(Duration::from_secs(5))
                .expect("callback released");
        }
    }));
    let entry=parse(r#"{"format":"souls-entry/1","kind":"test:plank","owner":"thing","geometry":{"bounds_mm":[2000,50,300]},"points":{
        "end_a":{"role":"grip","at_mm":[-1000,25,0]},
        "end_b":{"role":"grip","at_mm":[1000,25,0]}}}"#).unwrap();
    let rules = Rules {
        kinds: Json::Obj(vec![(PLANK.into(), entry)]).into(),
        moves: Json::Obj(Vec::new()),
    };
    let live = answers::start(world(), rules, store.clone(), cfg).unwrap();
    let mut sequences = BTreeMap::<Id, u64>::new();
    let mut ask = |soul, verb: &str, target, parameters| {
        let seq = sequences.entry(soul).or_default();
        *seq += 1;
        let (reply, rx) = std::sync::mpsc::channel();
        assert!(
            live.door()
                .arrive(intent_bytes(soul, *seq, verb, target, parameters), reply)
        );
        rx
    };
    let proposal = terminal(&ask(
        w1(),
        "activity:propose",
        Some(ground()),
        p(&[(1, Value::Text(name(&fullname(CARRY))))]),
    ))
    .unwrap();
    let carry = recover(&store.0.lock().unwrap().bytes)
        .unwrap()
        .records
        .into_iter()
        .filter(|r| !sim::recorder::is_input(r))
        .flat_map(|r| Part::read(&r).unwrap().effects)
        .filter(|e| proposal.contains(&e.envelope.sequence))
        .find_map(|e| match e.body {
            Body::Changes(cs) => cs.into_iter().find_map(|c| match c.change {
                Change::Create { node, kind, .. } if kind.as_str() == fullname(CARRY) => Some(node),
                _ => None,
            }),
            _ => None,
        })
        .unwrap();
    for (body, role) in [(w1(), "test:front"), (w2(), "test:back")] {
        terminal(&ask(
            body,
            "activity:join",
            Some(carry),
            p(&[(1, Value::Text(name(role)))]),
        ))
        .unwrap();
    }
    terminal(&ask(w1(), "activity:start", Some(carry), BTreeMap::new())).unwrap();
    let before = replay(&store);
    let original = before
        .tree()
        .node(before.tree().handle(plank()).unwrap())
        .unwrap()
        .place();
    assert!(
        matches!(original.unwrap().support, Support::Surface {surface,..} if surface==ground())
    );
    let lift = ask(
        w1(),
        "carry:lift",
        Some(carry),
        p(&[(1, plank().to_value())]),
    );
    let prepared = ready
        .recv_timeout(Duration::from_secs(5))
        .unwrap_or_else(|e| {
            panic!(
                "native GenericLift callback {e:?}; answers {:?}",
                lift.try_iter().map(|f| decode(&f)).collect::<Vec<_>>()
            )
        });
    assert!(
        prepared,
        "actual prepared maps were admitted, not the off-surface fallback"
    );
    if meanwhile == Meanwhile::ABodySits {
        terminal(&ask(w3(), "eden:sit", Some(plank()), BTreeMap::new())).expect("the sit commits");
        resume.send(()).unwrap();
        let lifted = terminal(&lift);
        live.stop();
        let after = replay(&store);
        let load = after
            .tree()
            .node(after.tree().handle(plank()).unwrap())
            .unwrap();
        assert_eq!(lifted.unwrap_err(), "thing-in-use");
        assert_eq!(load.place(), original, "the plank stays where it is");
        return;
    }
    if meanwhile == Meanwhile::Nothing {
        resume.send(()).unwrap();
        terminal(&lift).expect("the same prepared map commits without a departure");
        live.stop();
        let after = replay(&store);
        let load = after
            .tree()
            .node(after.tree().handle(plank()).unwrap())
            .unwrap();
        assert_eq!((load.parent(), load.slot()), (Some(carry), Some(1)));
        assert!(
            lift.try_iter().all(|f| answers::progress_of(&f).is_some()),
            "one terminal lift answer"
        );
        return;
    }
    terminal(&ask(w2(), "activity:leave", Some(carry), BTreeMap::new()))
        .expect("pending member leaves");
    let pending = replay(&store);
    assert_eq!(
        pending
            .tree()
            .node(pending.tree().handle(plank()).unwrap())
            .unwrap()
            .place(),
        original
    );
    let membership = replica::activity::Node::from_fields(
        pending
            .tree()
            .node(pending.tree().handle(carry).unwrap())
            .unwrap()
            .fields(),
    )
    .unwrap();
    assert!(
        membership.members.iter().all(|m| m.body != w2()),
        "departure committed while callback was held"
    );
    resume.send(()).unwrap();
    assert_eq!(terminal(&lift).unwrap_err(), "carry.lift-cancelled");
    // An ordinary walk proves the departed actor's locomotion is free after the callback.
    terminal(&ask(
        w2(),
        "eden:walk",
        Some(ground()),
        point(Vec3::new(at2().x - 2_000_000, 0, at2().z)),
    ))
    .expect("departed actor walks");
    live.stop();
    assert!(
        lift.try_iter().all(|f| answers::progress_of(&f).is_some()),
        "one terminal lift answer"
    );
    assert!(
        ready.try_recv().is_err(),
        "cancelled lift never queues another admission"
    );
    // Inspect every committed part, not only the final state: cancellation never transfers
    // the ground load or publishes physical contacts, even transiently.
    let mut history = world();
    for record in recover(&store.0.lock().unwrap().bytes).unwrap().records {
        if sim::recorder::is_input(&record) {
            continue;
        }
        history.apply(&Part::read(&record).unwrap()).unwrap();
        let tree = history.tree();
        assert_eq!(
            tree.node(tree.handle(plank()).unwrap()).unwrap().place(),
            original
        );
        if let Some(activity) = tree.handle(carry).and_then(|h| tree.node(h)) {
            assert!(
                !activity
                    .fields()
                    .contains_key(&sim::activity::carry::grips::F_GRIPS)
            );
        }
    }
    let after = replay(&store);
    let tree = after.tree();
    assert_eq!(
        tree.node(tree.handle(plank()).unwrap()).unwrap().place(),
        original
    );
    let moved = tree
        .node(tree.handle(w2()).unwrap())
        .unwrap()
        .place()
        .unwrap();
    assert!(
        moved.position.x < at2().x - 1_000_000,
        "departed actor actually walked: {:?}",
        moved.position
    );
    assert!(matches!(moved.support,Support::Surface {surface,..} if surface==ground()));
    let holds = tree
        .node(tree.handle(carry).unwrap())
        .unwrap()
        .fields()
        .get(&sim::activity::carry::grips::F_GRIPS);
    assert!(
        holds.is_none(),
        "cancelled pending lift leaves no physical grips: {holds:?}"
    );
}

#[test]
fn queued_generic_lift_departure_cannot_commit_or_reinstall_grips() {
    queued_lift(Meanwhile::AMemberLeaves);
}
#[test]
fn queued_generic_lift_without_departure_commits_prepared_map() {
    queued_lift(Meanwhile::Nothing);
}
/// #8725: a crew's lift is asked at its write whether its load is still free. The sit that committed while its map was
/// prepared keeps the plank on the ground, and the crew is told who to ask; before, the map's guard refused it
/// `edit.in-use`.
#[test]
fn i8725_a_sit_while_a_crews_lift_is_prepared_keeps_the_load_down() {
    queued_lift(Meanwhile::ABodySits);
}

/// The single map checker has prepared a put. Cancel it and let a second put by
/// the same Soul on the same crew reach its commit before releasing the first.
#[test]
fn a_cancelled_puts_prepared_map_cannot_seat_or_displace_the_next_put() {
    use crate::assembly::Step;
    use replica::effects::TransferRec;
    use sim::activity::carry::grips;
    use std::sync::atomic::{AtomicBool, Ordering};
    use std::sync::mpsc::channel;
    use std::time::Instant;

    // The pending lift fixture's plank, with a joining role as in closed_held_admission.
    // Only the catalog needs a post and plan. Both puts are to points on the ground.
    let plank_kind = parse(r#"{
      "format":"souls-entry/1","kind":"test:plank","owner":"thing",
      "state":{"hold_crew":{"n":28,"type":"int","unit":"count","default":2,"audience":{"rule":"everyone"}}},
      "links":{"joint":{"n":1,"from":"test:post","most":1,"most_per":1,"audience":{"rule":"everyone"}}},
      "points":{"end":{"role":"joint","connector":"end","mates":"seat","at_mm":[1000,25,0]},
        "end_a":{"role":"grip","at_mm":[-1000,25,0]},"end_b":{"role":"grip","at_mm":[1000,25,0]}},
      "geometry":{"bounds_mm":[2000,50,300]},"motion":{"how":"two_hands"}
    }"#).unwrap();
    let post = parse(r#"{
      "format":"souls-entry/1","kind":"test:post","owner":"thing",
      "state":{"hold_crew":{"n":28,"type":"int","unit":"count","default":2,"audience":{"rule":"everyone"}}},
      "points":{"seat":{"role":"joint","connector":"seat","mates":"end","at_mm":[0,25,0]}},
      "geometry":{"bounds_mm":[2000,600,1000]},"children":{"crew":{"kind":"test:carry","most":2}}
    }"#).unwrap();
    let bay = parse(
        r#"{"format":"souls-entry/1","kind":"test:bay","owner":"thing","slots":{
      "post":{"n":1,"admits":"thing","kinds":["test:post"],"most":1,"at_mm":[0,0,0]},
      "plank":{"n":2,"admits":"thing","kinds":["test:plank"],"most":1,"at_mm":[0,0,0]}}}"#,
    )
    .unwrap();
    let rules = Rules {
        kinds: Json::Obj(vec![
            (PLANK.into(), plank_kind),
            ("test:post".into(), post),
            ("test:bay".into(), bay),
        ])
        .into(),
        moves: Json::Obj(Vec::new()),
    };
    let store = Mem::with(Vec::new());
    let mut cfg = Config::new(LINEAGE, 1);
    cfg.bodies = Some(Box::new(|_: &crate::bodies::Placed| bodies()));
    cfg.engine = Some((
        tree_rules(),
        vec![activity(CARRY, ["test:front", "test:back"])],
    ));
    let (prepared, ready) = channel();
    let (release, resume) = channel();
    let first = AtomicBool::new(true);
    cfg.test_part_checked(move |r, maps| {
        if r.step == Step::ExplicitPut && maps {
            prepared.send((r.activity, r.by.unwrap())).unwrap();
            if first.swap(false, Ordering::Relaxed) {
                resume
                    .recv_timeout(Duration::from_secs(30))
                    .expect("release old callback");
            }
        }
    });
    let live = answers::start(world(), rules, store.clone(), cfg).unwrap();
    let door = live.door();
    let send = |bytes| {
        let (reply, rx) = channel();
        assert!(door.arrive(bytes, reply));
        rx
    };
    let g = ground();
    let run = |who, seq, verb: &str, to, args| {
        terminal(&send(intent_bytes(who, seq, verb, Some(to), args))).unwrap()
    };
    let role = |n: &str| p(&[(1, Value::Text(name(n)))]);
    run(w1(), 1, "activity:propose", g, role(&fullname(CARRY)));
    let copy = replay(&store);
    let t = copy.tree();
    let crew = t
        .children(t.handle(g).unwrap())
        .unwrap()
        .iter()
        .filter_map(|h| t.node(*h))
        .find(|n| n.kind().as_str() == fullname(CARRY))
        .unwrap()
        .id();
    run(w1(), 2, "activity:join", crew, role("test:front"));
    run(w2(), 1, "activity:join", crew, role("test:back"));
    run(w1(), 3, "activity:start", crew, BTreeMap::new());
    run(w1(), 4, "part:take", crew, p(&[(1, plank().to_value())]));
    let put = |seq, at| {
        intent_bytes(
            w1(),
            seq,
            "part:put",
            Some(crew),
            p(&[(1, g.to_value()), (3, point(at)[&1].clone())]),
        )
    };
    let target = |dz| Vec3::new(at2().x + 1_350_000, 0, at2().z + dz);
    let original = put(5, target(150_000));
    let old = send(original.clone());
    let (activity, (old_id, actor)) =
        ready
            .recv_timeout(Duration::from_secs(10))
            .unwrap_or_else(|err| {
                panic!(
                    "original map {err:?}, response {:?}",
                    old.try_iter().map(|f| decode(&f)).collect::<Vec<_>>()
                )
            });
    assert_eq!((activity, actor), (crew, w1()));
    let mut cancel = Intent::read(&original).unwrap();
    cancel.sequence = 6;
    cancel.verb = name("souls:cancel");
    cancel.replaces = Some(5);
    cancel.target = None;
    cancel.parameters.clear();
    terminal(&send(encode(&cancel.to_value()).unwrap())).expect("cancel acknowledged");
    assert_eq!(terminal(&old).unwrap_err(), answers::STOPPED);

    // Wait for physical evidence in the durable log. No new job can yet be checked.
    let wait = |predicate: &dyn Fn(Vec3, &str) -> bool| {
        let until = Instant::now() + Duration::from_secs(10);
        loop {
            let r = replay(&store);
            assert_eq!(crate::assembly::in_slot(r.tree(), crew, 1), Some(plank()));
            let t = r.tree();
            let pose = t.node(t.handle(crew).unwrap()).unwrap().place().unwrap();
            let holds = crate::engine::holds_on(t, crew).unwrap();
            if predicate(pose.position, &holds.phase) {
                break;
            }
            assert!(
                Instant::now() < until,
                "expected physical state while first callback held"
            );
            std::thread::sleep(Duration::from_millis(100));
        }
    };
    wait(&|at, phase| phase == grips::CARRY && at.y > 0 && at.z == at2().z);
    let next = target(-150_000);
    let replacement = send(put(7, next));
    // The crew stays at the exact last sample while the new check queues behind the old.
    wait(&|at, _| at == next);
    release.send(()).unwrap();
    let entries = terminal(&replacement).expect("the replacement alone seats");
    live.stop();
    let (activity, (new_id, actor)) = ready.try_recv().expect("replacement map prepared");
    assert_eq!((activity, actor), (crew, w1()));
    assert_ne!(old_id, new_id);
    assert!(
        ready
            .try_iter()
            .all(|event| event == (crew, (new_id, w1())))
    );
    let mut leaves = vec![];
    let mut fitted = vec![];
    for record in recover(&store.0.lock().unwrap().bytes).unwrap().records {
        if sim::recorder::is_input(&record) {
            continue;
        }
        for e in Part::read(&record).unwrap().effects {
            if let Body::Transfer(TransferRec::Leave { node, pose, .. }) = &e.body
                && *node == plank()
                && pose.frame.node == g
            {
                assert!(entries.contains(&e.envelope.sequence));
                leaves.push((e.envelope.cause, pose.position));
            }
            for ev in e.events.iter().flatten() {
                if ev.name.as_str() == "souls:carry-track"
                    && ev.fields.get(&2) == Some(&plank().to_value())
                    && ev.fields.get(&3) == Some(&Value::Text(name("souls:fitted")))
                {
                    fitted.push(e.envelope.cause);
                }
            }
        }
    }
    assert_eq!(leaves, [(Cause::Intent(new_id), next)]);
    assert_eq!(fitted, [Cause::Intent(new_id)]);
}

/// The entries of `scene`'s kinds.
fn entries(scene: Scene) -> Rules {
    let n = match scene {
        Scene::Held(n) => n,
        _ => 2,
    };
    let hold = format!(
        r#""state":{{"hold_crew":{{"n":28,"type":"int","unit":"count","default":{n},"audience":{{"rule":"everyone"}}}}}},"#
    );
    let joint = r#""links":{"joint":{"n":1,"from":"test:post","most":1,"most_per":1,"audience":{"rule":"everyone"}}},"#;
    let crew = r#""children":{"crew":{"kind":"test:carry","most":2}},"#;
    let end = r#""end":{"role":"joint","connector":"end","mates":"seat","at_mm":[1000,25,0]},"#;
    let along = r#""end_a":{"role":"grip","at_mm":[-1000,25,0]},"end_b":{"role":"grip","at_mm":[1000,25,0]}"#;
    let up = r#""foot":{"role":"contact","at_mm":[0,0,0]},"low":{"role":"grip","at_mm":[0,300,0]},"high":{"role":"grip","at_mm":[0,1900,0]}"#;
    let plain = matches!(scene, Scene::Load | Scene::Two | Scene::Souls | Scene::Own);
    let (facts, end) = match plain {
        true => (String::new(), ""),
        false => (format!("{hold}{joint}{crew}"), end),
    };
    let (grips, bounds) = match scene {
        Scene::Lying | Scene::Standing => (up, "[300,2000,50]"),
        _ => (along, "[2000,50,300]"),
    };
    let mut kinds = vec![(
        PLANK,
        format!(
            r#"{{"format":"souls-entry/1","kind":"test:plank","owner":"thing",{facts}"points":{{{end}{grips}}},
              "geometry":{{"bounds_mm":{bounds}}},"motion":{{"how":"two_hands"}}}}"#
        ),
    )];
    if !plain {
        kinds.push((
            POST,
            format!(
                r#"{{"format":"souls-entry/1","kind":"test:post","owner":"thing",{hold}{crew}"points":{{
                  "seat":{{"role":"joint","connector":"seat","mates":"end","at_mm":[0,25,0]}},{along}}},
                  "geometry":{{"bounds_mm":[2000,50,300]}},"motion":{{"how":"two_hands"}}}}"#
            ),
        ));
        kinds.push((
            BAY,
            r#"{"format":"souls-entry/1","kind":"test:bay","owner":"thing","slots":{
              "post":{"n":1,"admits":"thing","kinds":["test:post"],"most":1,"at_mm":[0,0,0]},
              "plank":{"n":2,"admits":"thing","kinds":["test:plank"],"most":1,"at_mm":[0,0,0]}}}"#
                .to_owned(),
        ));
    }
    Rules {
        kinds: Json::Obj(
            kinds
                .into_iter()
                .map(|(k, e)| (k.to_owned(), parse(&e).unwrap()))
                .collect(),
        )
        .into(),
        moves: Json::Obj(Vec::new()),
    }
}

fn config(scene: Scene) -> Config {
    let mut cfg = Config::new(LINEAGE, 1);
    cfg.bodies = Some(Box::new(move |_: &crate::bodies::Placed| bodies_in(scene)));
    cfg.engine = Some((
        tree_rules(),
        vec![activity(CARRY, ["test:front", "test:back"])],
    ));
    // A Soul whose client is gone is out of its crew at once here, not after minutes.
    cfg.gone_after = 500_000;
    cfg.at_approach = scene == Scene::Own;
    if let Scene::Held(_) | Scene::Souls = scene {
        cfg.join = Some(answers::Join {
            entry: (ground(), at3()),
            family: humanoid(),
            kind: name(&fullname(WALKER)),
            per_tick: 1,
        });
    }
    cfg
}

/// What puts the standing part into its place in the bay.
fn in_the_bay() -> BTreeMap<u64, Value> {
    p(&[(1, bay().to_value()), (2, Value::Uint(1))])
}

/// The crew last made on `at` in `r`.
fn crew_on(r: &Replica, at: Id) -> Id {
    let t = r.tree();
    t.children(t.handle(at).unwrap())
        .unwrap()
        .iter()
        .filter_map(|h| t.node(*h))
        .filter(|n| n.kind().as_str() == fullname(CARRY))
        .map(|n| n.id())
        .max()
        .expect("a crew")
}

/// The id of the act of `soul` numbered `sequence`, from the answer the log keeps of it.
fn act_id(store: &Mem, soul: Id, sequence: u64) -> Id {
    let asked = intent_bytes(soul, sequence, "carry:lift", None, BTreeMap::new());
    let key = super::actor_key(&asked).unwrap();
    for record in recover(&store.0.lock().unwrap().bytes).unwrap().records {
        if sim::recorder::is_input(&record) {
            continue;
        }
        let part = Part::read(&record).unwrap();
        let Some(Value::Array(rows)) = part.rest.get(&answers::ANSWERED) else {
            continue;
        };
        for row in rows {
            if let Value::Map(m) = row
                && m.get(&1) == Some(&Value::Bytes(key.clone()))
                && m.get(&2) == Some(&Value::Uint(sequence))
            {
                return replica::effects::read_id(&m[&3]).unwrap();
            }
        }
    }
    panic!("no answer kept of {soul:?}'s act {sequence}")
}

/// How many entries of the log act `id` caused.
fn caused(store: &Mem, id: Id) -> usize {
    let mut n = 0;
    for record in recover(&store.0.lock().unwrap().bytes).unwrap().records {
        if !sim::recorder::is_input(&record) {
            let part = Part::read(&record).unwrap();
            n += part
                .effects
                .iter()
                .filter(|e| e.envelope.cause == Cause::Intent(id))
                .count();
        }
    }
    n
}

/// #9477: a crew of two started in a lockstep world, the plank between them, 50 ms a tick.
struct Crew {
    scene: Scene,
    live: answers::World,
    store: Mem,
    crew: Id,
    tick: i64,
    sequences: BTreeMap<Id, u64>,
}

const TICK: i64 = 50_000;

impl Crew {
    fn new(scene: Scene) -> Crew {
        let store = Mem::with(Vec::new());
        let mut cfg = config(scene);
        cfg.lockstep = true;
        cfg.tick = Duration::from_micros(TICK as u64);
        cfg.test_part_checked(|r, _| {
            println!("  checked: {:?} by {:?}", r.step, r.by);
        });
        let live = answers::start(world_in(scene), entries(scene), store.clone(), cfg).unwrap();
        let mut c = Crew {
            scene,
            live,
            store,
            crew: ground(),
            tick: 0,
            sequences: BTreeMap::new(),
        };
        c.crew = c.start(w1(), w2(), ground());
        if let Scene::Held(_) = scene {
            c.done(w1(), "part:take", p(&[(1, plank().to_value())]));
            c.step(60);
            c.done(w1(), "part:put", in_the_bay());
            c.step(60);
        }
        c
    }

    /// A crew of `a` and `b` made on `at` and started.
    fn start(&mut self, a: Id, b: Id, at: Id) -> Id {
        let kind = |k: &str| p(&[(1, Value::Text(name(k)))]);
        self.crew = at;
        self.done(a, "activity:propose", kind(&fullname(CARRY)));
        self.crew = crew_on(&replay_in(self.scene, &self.store), at);
        self.done(a, "activity:join", kind("test:front"));
        self.done(b, "activity:join", kind("test:back"));
        self.done(a, "activity:start", BTreeMap::new());
        self.crew
    }

    /// The bytes of an act on the crew: its deadline `due` ticks on, the world's own with none.
    fn act(&mut self, who: Id, verb: &str, args: BTreeMap<u64, Value>, due: Option<i64>) -> Intent {
        let n = self.sequences.entry(who).or_default();
        *n += 1;
        let bytes = intent_bytes(self.scene.actor(who), *n, verb, Some(self.crew), args);
        let mut i = Intent::read(&bytes).unwrap();
        if let Some(due) = due {
            i.expiry = (self.tick + 1 + due) * TICK;
        }
        i
    }

    /// The cancel of `act` by its own Soul.
    fn cancel(&mut self, act: &Intent) -> Intent {
        let n = self.sequences.entry(w1()).or_default();
        *n += 1;
        let mut i = act.clone();
        i.sequence = *n;
        i.verb = name("souls:cancel");
        i.replaces = Some(act.sequence);
        i.target = None;
        i.parameters.clear();
        i
    }

    /// `i` arrives at the start of the tick `on` ticks after the next.
    fn send(&self, i: &Intent, on: i64) -> std::sync::mpsc::Receiver<Vec<u8>> {
        let (reply, rx) = std::sync::mpsc::channel();
        self.live
            .events
            .send(answers::Event::ArrivalAt {
                tick: self.tick + 1 + on,
                bytes: encode(&i.to_value()).unwrap(),
                reply,
            })
            .unwrap();
        rx
    }

    fn step(&mut self, ticks: i64) {
        self.tick += ticks;
        let (done, ran) = std::sync::mpsc::channel();
        self.live
            .events
            .send(answers::Event::RunTo {
                tick: self.tick,
                done,
            })
            .unwrap();
        ran.recv().unwrap();
    }

    /// Runs tick by tick to the act's one answer.
    fn answer(&mut self, rx: &std::sync::mpsc::Receiver<Vec<u8>>) -> Result<Vec<u64>, String> {
        for _ in 0..600 {
            self.step(1);
            if let Some(f) = rx.try_iter().find(|f| answers::progress_of(f).is_none()) {
                return answer_in(&f).1;
            }
        }
        panic!("no answer in 30 s of world time")
    }

    fn done(&mut self, who: Id, verb: &str, args: BTreeMap<u64, Value>) {
        let i = self.act(who, verb, args, None);
        let rx = self.send(&i, 0);
        let r = self.answer(&rx);
        assert!(r.is_ok(), "{verb}: {r:?}");
    }

    /// Whether the crew has the plank, and whether it says any hand is on it.
    fn has(&self) -> (bool, bool) {
        let now = replay_in(self.scene, &self.store);
        let t = now.tree();
        let load = t.node(t.handle(plank()).unwrap()).unwrap();
        let holds = crate::engine::holds_on(t, self.crew);
        (
            load.parent() == Some(self.crew) && load.slot() == Some(1),
            holds.is_some_and(|h| {
                h.load == plank() && h.phase != sim::activity::carry::grips::RELEASED
            }),
        )
    }

    /// What `thing` is on in `r`, and its slot and place there.
    fn lies(
        &self,
        thing: Id,
        r: &Replica,
    ) -> (Option<Id>, Option<u64>, Option<replica::tree::Place>) {
        let t = r.tree();
        let n = t.node(t.handle(thing).unwrap()).unwrap();
        (n.parent(), n.slot(), n.place())
    }

    /// Each act that brought the plank into the crew or out of it, with when.
    fn moves(&self) -> Vec<(i64, Cause)> {
        let mut r = world_in(self.scene);
        let mut was = self.lies(plank(), &r).0;
        let mut out = Vec::new();
        for record in recover(&self.store.0.lock().unwrap().bytes)
            .unwrap()
            .records
        {
            if sim::recorder::is_input(&record) {
                continue;
            }
            let part = Part::read(&record).unwrap();
            r.apply(&part).unwrap();
            let t = r.tree();
            let on = t.node(t.handle(plank()).unwrap()).unwrap().parent();
            if on != was {
                let e = part.effects.iter().find(|e| match &e.body {
                    Body::Changes(cs) => cs.iter().any(
                        |c| matches!(&c.change, Change::Reparent { node, .. } if *node == plank()),
                    ),
                    Body::Transfer(_) => true,
                    _ => false,
                });
                let e = e.unwrap_or(&part.effects[0]);
                out.push((e.envelope.at / TICK, e.envelope.cause));
                was = on;
            }
        }
        out
    }
}

/// How the act is ended while its preparation runs: by its own deadline, or by its Soul's cancel, so many ticks on.
#[derive(Clone, Copy, Debug)]
enum Ended {
    Due(i64),
    Cancel(i64),
}

/// #9477: `verb` is asked and ended at each tick from its asking on, the tick its check comes back in among them. It
/// has one answer and that answer is true: done, and the crew has the plank; or ended, and the plank lies where it lay
/// then and ever after, no hand said to be on it, and the crew's next such act is done.
fn an_ended_act_begins_nothing(scene: Scene, verb: &str) {
    let args = || p(&[(1, plank().to_value())]);
    let (mut ended, mut done) = (0, 0);
    for how in (1..=5).flat_map(|n| [Ended::Due(n), Ended::Cancel(n)]) {
        let mut c = Crew::new(scene);
        c.step(5);
        let due = match how {
            Ended::Due(n) => Some(n),
            Ended::Cancel(_) => None,
        };
        let act = c.act(w1(), verb, args(), due);
        let asked = c.tick + 1;
        let rx = c.send(&act, 0);
        if let Ended::Cancel(n) = how {
            let stop = c.cancel(&act);
            drop(c.send(&stop, n));
        }
        let answer = c.answer(&rx);
        let (at, then) = (c.tick, c.has());
        c.step(60);
        let after = c.has();
        println!(
            "#9477 {verb} {how:?}: asked at tick {asked}, answered at {at} {answer:?}; the crew has the plank then \
             {then:?}, 3 s on {after:?}; the plank moved {:?}",
            c.moves()
        );
        assert!(
            rx.try_iter().all(|f| answers::progress_of(&f).is_some()),
            "one answer"
        );
        match answer {
            Ok(_) => {
                done += 1;
                assert!(after.0, "{how:?}: done, and the crew has it");
            }
            Err(why) => {
                ended += 1;
                let name = match how {
                    Ended::Due(_) => answers::TIMED_OUT,
                    Ended::Cancel(_) => answers::STOPPED,
                };
                assert_eq!(why, name, "{how:?}");
                assert_eq!(then, (false, false), "{how:?}: nothing begun");
                assert_eq!(after, (false, false), "{how:?}: nor afterwards");
                assert_eq!(c.moves(), [], "{how:?}");
                let next = c.act(w2(), verb, args(), None);
                let rx = c.send(&next, 0);
                let next = c.answer(&rx);
                assert!(next.is_ok(), "{how:?}: the next one: {next:?}");
                c.step(60);
                assert!(c.has().0, "{how:?}: the next one has it");
            }
        }
        c.live.stop();
    }
    assert!(ended >= 2 && done >= 2, "both ends seen: {ended}, {done}");
}

#[test]
fn i9477_a_lift_ended_while_its_map_is_prepared_lifts_nothing() {
    an_ended_act_begins_nothing(Scene::Load, "carry:lift");
}

#[test]
fn i9477_a_take_ended_while_its_map_is_prepared_takes_nothing() {
    an_ended_act_begins_nothing(Scene::Part, "part:take");
}

/// #9477: a crew's set-down ended before its load starts down leaves it in their hands. One ended while the load is on
/// its way down is answered when it rests, and then as done. Whatever it is answered, the load is then where it stays.
#[test]
fn i9477_a_set_down_is_not_answered_as_ended_while_its_load_still_comes_down() {
    let mut late = 0;
    for how in [1, 2, 4, 8, 16, 24]
        .into_iter()
        .flat_map(|n| [Ended::Due(n), Ended::Cancel(n)])
    {
        let mut c = Crew::new(Scene::Load);
        c.done(w1(), "carry:lift", p(&[(1, plank().to_value())]));
        c.step(60);
        assert_eq!(c.has(), (true, true));
        let due = match how {
            Ended::Due(n) => Some(n),
            Ended::Cancel(_) => None,
        };
        let act = c.act(w1(), "carry:set-down", BTreeMap::new(), due);
        let asked = c.tick + 1;
        let rx = c.send(&act, 0);
        if let Ended::Cancel(n) = how {
            let stop = c.cancel(&act);
            drop(c.send(&stop, n));
        }
        let answer = c.answer(&rx);
        let (at, then) = (c.tick, c.has());
        c.step(100);
        let after = c.has();
        println!(
            "#9477 carry:set-down {how:?}: asked at tick {asked}, answered at {at} {answer:?}; the crew has the plank \
             then {then:?}, 5 s on {after:?}; the plank moved {:?}",
            c.moves()
        );
        assert_eq!(
            then.0, after.0,
            "{how:?}: the load stays where the answer found it"
        );
        assert!(
            answer.is_ok() || !then.0 || then.1,
            "{how:?}: ended in their hands, and they hold it"
        );
        assert_eq!(answer.is_ok(), !after.0, "{how:?}: done, and it is down");
        late +=
            u32::from(matches!(how, Ended::Due(n) if answer.is_ok() && c.tick - 100 > asked + n));
        c.live.stop();
    }
    assert!(late > 0, "the time of one ran out on its way down");
}

/// #9477, on the clock: a lift's check is held back past the act's deadline. The answer is `act.timed-out`; a second
/// lift asked while that check is still out is the one that lifts; with none asked, the plank never moves and both
/// carriers walk away. Nor does a restart between the two: opened again from its log, the world gives the same act sent
/// again the same answer and lifts nothing. The log of a world killed before the answer has no lift in it either, and
/// there the act sent again is answered as done only if it lifts.
#[test]
fn i9477_a_lifts_check_back_after_its_deadline_lifts_nothing() {
    for again in [false, true] {
        let store = Mem::with(Vec::new());
        let (prepared, ready) = std::sync::mpsc::channel();
        let (resume, released) = std::sync::mpsc::channel();
        let config = || config(Scene::Load);
        let mut cfg = config();
        let first = std::sync::atomic::AtomicBool::new(true);
        cfg.test_part_checked(move |r, _| {
            if r.step == crate::assembly::Step::GenericLift {
                println!("  checked: {:?} by {:?}", r.step, r.by);
                if first.swap(false, std::sync::atomic::Ordering::Relaxed) {
                    prepared.send(r.by).unwrap();
                    released
                        .recv_timeout(Duration::from_secs(30))
                        .expect("released");
                }
            }
        });
        let rules = || entries(Scene::Load);
        let live = answers::start(world(), rules(), store.clone(), cfg).unwrap();
        let door = live.door();
        let send = |door: &answers::Door, bytes: Vec<u8>| {
            let (reply, rx) = std::sync::mpsc::channel();
            assert!(door.arrive(bytes, reply));
            rx
        };
        let ask = |who, seq, verb: &str, to, args| {
            send(&door, intent_bytes(who, seq, verb, Some(to), args))
        };
        let word = |n: &str| p(&[(1, Value::Text(name(n)))]);
        let g = ground();
        terminal(&ask(w1(), 1, "activity:propose", g, word(&fullname(CARRY)))).unwrap();
        let copy = replay(&store);
        let t = copy.tree();
        let crew = t
            .children(t.handle(g).unwrap())
            .unwrap()
            .iter()
            .filter_map(|h| t.node(*h))
            .find(|n| n.kind().as_str() == fullname(CARRY))
            .unwrap()
            .id();
        terminal(&ask(w1(), 2, "activity:join", crew, word("test:front"))).unwrap();
        terminal(&ask(w2(), 1, "activity:join", crew, word("test:back"))).unwrap();
        terminal(&ask(w1(), 3, "activity:start", crew, BTreeMap::new())).unwrap();
        let load = || p(&[(1, plank().to_value())]);
        // Its deadline is two seconds on; its check is let go only once it is answered.
        let mut asked =
            Intent::read(&intent_bytes(w1(), 4, "carry:lift", Some(crew), load())).unwrap();
        asked.expiry = answers::now() + 2_000_000;
        let asked = encode(&asked.to_value()).unwrap();
        let lift = send(&door, asked.clone());
        let by = ready
            .recv_timeout(Duration::from_secs(10))
            .expect("the lift is prepared")
            .expect("by its act");
        let killed = store.0.lock().unwrap().bytes.clone();
        assert_eq!(terminal(&lift).unwrap_err(), answers::TIMED_OUT);
        println!("#9477 again {again}: the lift {by:?} answered as timed out, its check still out");
        let second = again.then(|| ask(w2(), 2, "carry:lift", crew, load()));
        // It is taken in before the first check is back.
        std::thread::sleep(Duration::from_millis(500));
        resume.send(()).unwrap();
        if let Some(second) = &second {
            terminal(second).expect("the second lift");
        } else {
            std::thread::sleep(Duration::from_millis(1_000));
            let now = replay(&store);
            let t = now.tree();
            assert_eq!(
                t.node(t.handle(plank()).unwrap()).unwrap().parent(),
                Some(g),
                "the ended lift lifted"
            );
            for (who, seq, at) in [(w1(), 5, at1()), (w2(), 2, at2())] {
                terminal(&ask(who, seq, "activity:leave", crew, BTreeMap::new())).expect("leaves");
                let to = point(Vec3::new(at.x, 0, at.z + 2_000_000));
                terminal(&ask(who, seq + 1, "eden:walk", g, to)).expect("walks away");
            }
        }
        live.stop();
        assert!(
            lift.try_iter().all(|f| answers::progress_of(&f).is_some()),
            "one answer"
        );
        // Every cause under which the plank went into the crew.
        let mut r = world();
        let mut up = BTreeSet::new();
        for record in recover(&store.0.lock().unwrap().bytes).unwrap().records {
            if sim::recorder::is_input(&record) {
                continue;
            }
            let part = Part::read(&record).unwrap();
            r.apply(&part).unwrap();
            let t = r.tree();
            if t.node(t.handle(plank()).unwrap()).unwrap().parent() == Some(crew) && up.is_empty() {
                up = part
                    .effects
                    .iter()
                    .map(|e| (e.envelope.at, format!("{:?}", e.envelope.cause)))
                    .collect();
            }
        }
        println!("#9477 again {again}: the plank went up {up:?}");
        let first = format!("{:?}", Cause::Intent(by.0));
        assert!(
            up.iter().all(|(_, cause)| *cause != first),
            "the ended lift lifted: {up:?}"
        );
        assert_eq!(!up.is_empty(), again, "{up:?}");
        if again {
            continue;
        }
        let ended = store.0.lock().unwrap().bytes.clone();
        for (what, bytes) in [("stopped", ended), ("killed before the answer", killed)] {
            let store = Mem::with(bytes);
            let was = replay(&store);
            let t = was.tree();
            let on = t.node(t.handle(plank()).unwrap()).unwrap().parent();
            assert_eq!(on, Some(g), "{what}: the log has no lift");
            let live = answers::start(world(), rules(), store.clone(), config()).unwrap();
            let said = terminal(&send(&live.door(), asked.clone()));
            std::thread::sleep(Duration::from_millis(1_000));
            live.stop();
            let now = replay(&store);
            let t = now.tree();
            let on = t.node(t.handle(plank()).unwrap()).unwrap().parent();
            println!(
                "#9477 {what}, opened again: the same act sent again {said:?}; the plank is on {on:?}"
            );
            // Not answered yet, the act sent again is taken as itself: answered as done, and done, or neither.
            assert_eq!(on == Some(crew), said.is_ok(), "{what}: one decision");
            if what == "stopped" {
                assert_eq!(said.unwrap_err(), answers::TIMED_OUT, "the same answer");
                assert_eq!(on, Some(g), "it lies where it lay");
            }
        }
    }
}

/// #9477: the other acts of a crew on a part, each ended by its deadline and by its Soul's cancel while its first write
/// is prepared: one answer, that it ended; no entry of the log is ever caused by it, the part is where it was in five
/// seconds; and the same act asked again is done.
#[test]
fn i9477_every_part_act_ended_while_it_is_prepared_writes_nothing() {
    // Every act that did something after it was answered as ended, so one run names them all.
    let mut began = Vec::new();
    for (scene, alone, verb) in [
        (Scene::Part, false, "part:take"),
        (Scene::Lying, false, "part:raise"),
        (Scene::Standing, false, "part:lower"),
        (Scene::Seated, false, "part:unseat"),
        // A holder whose partner has left the world lays the part down beside its bay.
        (Scene::Held(1), true, "part:unseat"),
    ] {
        for how in [Ended::Due(1), Ended::Cancel(1)] {
            let mut c = Crew::new(scene);
            c.step(5);
            if alone {
                let crew = c.crew;
                let mut leave = c.act(w2(), answers::LEAVE, BTreeMap::new(), None);
                leave.target = None;
                let rx = c.send(&leave, 0);
                let left = c.answer(&rx);
                assert!(left.is_ok(), "the partner leaves: {left:?}");
                c.step(40);
                assert_eq!(c.crew, crew);
            }
            let was = c.lies(plank(), &replay_in(scene, &c.store));
            let args = || p(&[(1, plank().to_value())]);
            let due = match how {
                Ended::Due(n) => Some(n),
                Ended::Cancel(_) => None,
            };
            let act = c.act(w1(), verb, args(), due);
            let rx = c.send(&act, 0);
            if let Ended::Cancel(n) = how {
                let stop = c.cancel(&act);
                drop(c.send(&stop, n));
            }
            let answer = c.answer(&rx);
            c.step(100);
            let now = c.lies(plank(), &replay_in(scene, &c.store));
            let wrote = caused(&c.store, act_id(&c.store, scene.actor(w1()), act.sequence));
            println!(
                "#9477 {scene:?} {verb} {how:?}: {answer:?}; entries caused {wrote}; {was:?} then {now:?}"
            );
            let name = match how {
                Ended::Due(_) => answers::TIMED_OUT,
                Ended::Cancel(_) => answers::STOPPED,
            };
            if (answer.as_ref().err().map(String::as_str), wrote, now) != (Some(name), 0, was) {
                began.push(format!("{scene:?} {verb} {how:?}"));
                c.live.stop();
                continue;
            }
            let next = c.act(w1(), verb, args(), None);
            let rx = c.send(&next, 0);
            let next = c.answer(&rx);
            assert!(
                next.is_ok(),
                "{scene:?} {verb} {how:?}: asked again: {next:?}"
            );
            c.step(20);
            let after = c.lies(plank(), &replay_in(scene, &c.store));
            assert_ne!(
                after, was,
                "{scene:?} {verb} {how:?}: asked again, it moves"
            );
            c.live.stop();
        }
    }
    assert!(
        began.is_empty(),
        "answered as ended, and written: {began:?}"
    );
}

/// #9477: two crews ask to lift in one tick, so their lifts are prepared and written as one part. One of the two acts
/// ends first: its load never moves and it causes nothing, the other's goes up, and the first crew's next lift is done.
#[test]
fn i9477_a_lift_ended_in_a_batch_leaves_the_others_to_go_up() {
    for first in [true, false] {
        let mut c = Crew::new(Scene::Two);
        let one = c.crew;
        let two = c.start(w4(), w5(), ground());
        c.step(5);
        let mut lifts = [(w1(), one, plank(), first), (w4(), two, plank2(), !first)].map(
            |(who, crew, load, ends)| {
                c.crew = crew;
                let args = p(&[(1, load.to_value())]);
                let act = c.act(who, "carry:lift", args, ends.then_some(1));
                (who, crew, load, ends, act.sequence, act)
            },
        );
        let answers = lifts.each_mut().map(|l| c.send(&l.5, 0));
        let mut said = [None, None];
        for _ in 0..200 {
            c.step(1);
            for (k, rx) in answers.iter().enumerate() {
                if let Some(f) = rx.try_iter().find(|f| answers::progress_of(f).is_none()) {
                    assert!(said[k].is_none(), "one answer");
                    said[k] = Some(answer_in(&f).1);
                }
            }
        }
        for (k, (who, crew, load, ends, sequence, _)) in lifts.iter().enumerate() {
            let wrote = caused(&c.store, act_id(&c.store, *who, *sequence));
            let on = c.lies(*load, &replay_in(Scene::Two, &c.store)).0;
            println!(
                "#9477 batch, first ended {first}: lift {k} ends {ends}: {:?}; entries caused {wrote}; on {on:?}",
                said[k]
            );
            let answer = said[k].clone().expect("an answer");
            if *ends {
                assert_eq!(answer.unwrap_err(), answers::TIMED_OUT);
                assert_eq!((wrote, on), (0, Some(ground())));
                c.crew = *crew;
                c.done(*who, "carry:lift", p(&[(1, load.to_value())]));
            } else {
                answer.expect("the other is lifted");
                assert_eq!(on, Some(*crew));
            }
        }
        c.live.stop();
    }
}

/// A world on the clock whose crew is started, the first check of `held` kept back until it is let go.
struct Kept {
    scene: Scene,
    live: answers::World,
    store: Mem,
    crew: Id,
    out: std::sync::mpsc::Receiver<Option<(Id, Id)>>,
    go: std::sync::mpsc::Sender<()>,
}

impl Kept {
    fn new(scene: Scene, held: crate::assembly::Step) -> Kept {
        let store = Mem::with(Vec::new());
        let (prepared, out) = std::sync::mpsc::channel();
        let (go, released) = std::sync::mpsc::channel();
        let mut cfg = config(scene);
        let first = std::sync::atomic::AtomicBool::new(true);
        cfg.test_part_checked(move |r, _| {
            println!("  checked: {:?} by {:?}", r.step, r.by);
            if r.step == held && first.swap(false, std::sync::atomic::Ordering::Relaxed) {
                prepared.send(r.by).unwrap();
                released
                    .recv_timeout(Duration::from_secs(30))
                    .expect("released");
            }
        });
        let live = answers::start(world_in(scene), entries(scene), store.clone(), cfg).unwrap();
        let mut k = Kept {
            scene,
            live,
            store,
            crew: ground(),
            out,
            go,
        };
        let at = ground();
        let word = |n: &str| p(&[(1, Value::Text(name(n)))]);
        k.done(w1(), 1, "activity:propose", at, word(&fullname(CARRY)));
        k.crew = crew_on(&replay_in(scene, &k.store), at);
        let crew = k.crew;
        k.done(w1(), 2, "activity:join", crew, word("test:front"));
        k.done(w2(), 1, "activity:join", crew, word("test:back"));
        k.done(w1(), 3, "activity:start", crew, BTreeMap::new());
        if let Scene::Held(_) = scene {
            let part = p(&[(1, plank().to_value())]);
            k.done(w1(), 4, "part:take", crew, part);
            std::thread::sleep(Duration::from_millis(2_500));
            k.done(w1(), 5, "part:put", crew, in_the_bay());
            std::thread::sleep(Duration::from_millis(1_000));
        }
        k
    }

    fn send(&self, bytes: Vec<u8>) -> std::sync::mpsc::Receiver<Vec<u8>> {
        let (reply, rx) = std::sync::mpsc::channel();
        assert!(self.live.door().arrive(bytes, reply));
        rx
    }

    fn done(&self, who: Id, seq: u64, verb: &str, to: Id, args: BTreeMap<u64, Value>) {
        let r = terminal(&self.send(intent_bytes(
            self.scene.actor(who),
            seq,
            verb,
            Some(to),
            args,
        )));
        assert!(r.is_ok(), "{verb}: {r:?}");
    }

    fn on(&self) -> Option<Id> {
        let r = replay_in(self.scene, &self.store);
        let t = r.tree();
        t.node(t.handle(plank()).unwrap()).unwrap().parent()
    }

    fn comes_to_lie(&self) {
        let until = std::time::Instant::now() + Duration::from_secs(20);
        while self.on() != Some(ground()) {
            assert!(std::time::Instant::now() < until, "it is laid down");
            std::thread::sleep(Duration::from_millis(50));
        }
    }
}

/// #9477: a holder leaves the world and the one left does not hold the part up alone, so the world has it laid down.
/// That is the world's own care for the bay, under the act of the one who left: it goes on though that act was answered
/// before the lay-down's maps came back.
#[test]
fn i9477_the_part_of_a_holder_who_left_is_laid_down_after_the_leave_is_answered() {
    let k = Kept::new(Scene::Held(2), crate::assembly::Step::Laid);
    assert_eq!(k.on(), Some(bay()));
    let left = k.send(intent_bytes(
        soul_of(w2()),
        2,
        answers::LEAVE,
        None,
        BTreeMap::new(),
    ));
    let by = k
        .out
        .recv_timeout(Duration::from_secs(10))
        .expect("a lay-down");
    let said = terminal(&left);
    println!("#9477 the leave answered {said:?}, the lay-down {by:?} still out");
    said.expect("the leave is answered");
    std::thread::sleep(Duration::from_millis(1_000));
    assert_eq!(k.on(), Some(bay()), "not laid before its maps are back");
    k.go.send(()).unwrap();
    k.comes_to_lie();
    k.live.stop();
}

impl Kept {
    /// A lifted load whose set-down's landing is held back until its act was answered `carry-setting-down`: the load is
    /// in the crew still, on its way down, and the world's to bring down. With it, how the load was
    /// held once up, how long the set-down took to its answer and the act's id.
    fn handed_over(scene: Scene) -> (Kept, String, Duration, Id) {
        let k = Kept::new(scene, crate::assembly::Step::GenericLanding);
        let crew = k.crew;
        k.done(w1(), 4, "carry:lift", crew, load());
        std::thread::sleep(Duration::from_millis(2_500));
        let up = k.load();
        let mut act = Intent::read(&intent_bytes(
            scene.actor(w1()),
            5,
            "carry:set-down",
            Some(crew),
            BTreeMap::new(),
        ))
        .unwrap();
        act.expiry = answers::now() + 2_500_000;
        let asked = std::time::Instant::now();
        let rx = k.send(encode(&act.to_value()).unwrap());
        k.out
            .recv_timeout(Duration::from_secs(10))
            .expect("its landing is out");
        let said = one_answer(&rx, Duration::from_secs(15)).expect("an answer");
        assert_eq!(said.unwrap_err(), "carry-setting-down");
        assert_eq!(k.on(), Some(crew), "still held");
        let id = act_id(&k.store, scene.actor(w1()), 5);
        (k, up, asked.elapsed(), id)
    }

    /// How far `who` is from where the crew began, mm.
    fn off(&self, who: Id) -> i64 {
        let r = replay_in(self.scene, &self.store);
        let t = r.tree();
        let from = if who == w1() { at1() } else { at2() };
        let at = t.handle(who).and_then(|h| t.node(h)?.place());
        at.map_or(-1, |p| {
            (p.position.x - from.x)
                .abs()
                .max((p.position.z - from.z).abs())
                / 1_000
        })
    }

    /// Where the load is: on the ground and how high, or in the crew; the crew's members and whether they hold it.
    fn load(&self) -> String {
        let r = replay_in(self.scene, &self.store);
        let t = r.tree();
        let n = t.node(t.handle(plank()).unwrap()).unwrap();
        let place = n.place().unwrap();
        if n.parent() == Some(ground()) {
            return format!("ground, {} um up", place.position.y);
        }
        let holds = crate::engine::holds_on(t, self.crew);
        let crew = t.handle(self.crew).and_then(|h| t.node(h));
        format!(
            "in its crew: {}, {:?} um up, holds {:?}",
            n.parent() == Some(self.crew),
            crew.and_then(|c| c.place()).map(|p| p.position.y),
            holds.map(|h| (h.phase, h.holds.len()))
        )
    }
}

fn load() -> BTreeMap<u64, Value> {
    p(&[(1, plank().to_value())])
}

/// The one answer on `rx`, if it comes within `most`.
fn one_answer(
    rx: &std::sync::mpsc::Receiver<Vec<u8>>,
    most: Duration,
) -> Option<Result<Vec<u64>, String>> {
    let until = std::time::Instant::now() + most;
    while let Ok(f) = rx.recv_timeout(until.saturating_duration_since(std::time::Instant::now())) {
        if answers::progress_of(&f).is_none() {
            return Some(answer_in(&f).1);
        }
    }
    None
}

/// #9477: what a crew does once its held-up set-down was handed to the world, the load still on its way down: a carrier
/// walks off or leaves the crew, the crew asks for the load again, or its clients or its Souls are gone. The landing is
/// judged only after that. A load still up has both its carriers at it, so neither walks off from under it; then it
/// comes to lie on the ground, or is lifted again, and never hangs. Each asker gets one answer, and it is so.
#[test]
fn i9477_a_load_handed_to_the_world_rests_whatever_its_crew_does_next() {
    type Asks = &'static [(fn() -> Id, &'static str)];
    let cases: [(&str, Scene, Asks); 7] = [
        ("one walks off", Scene::Load, &[(w2, "eden:walk")]),
        (
            "both walk off",
            Scene::Load,
            &[(w1, "eden:walk"), (w2, "eden:walk")],
        ),
        (
            "one leaves the crew",
            Scene::Load,
            &[(w2, "activity:leave")],
        ),
        (
            "both leave the crew",
            Scene::Load,
            &[(w1, "activity:leave"), (w2, "activity:leave")],
        ),
        ("lifted again", Scene::Load, &[(w1, "carry:lift")]),
        ("both clients gone", Scene::Load, &[]),
        (
            "both leave the world",
            Scene::Souls,
            &[(w1, answers::LEAVE), (w2, answers::LEAVE)],
        ),
    ];
    let mut wrong = Vec::new();
    for (what, scene, asks) in cases {
        let (k, up, ..) = Kept::handed_over(scene);
        let mut sequence = BTreeMap::from([(w1(), 5), (w2(), 1)]);
        let asked: Vec<_> = asks
            .iter()
            .map(|(who, verb)| {
                let n = sequence.get_mut(&who()).unwrap();
                *n += 1;
                let (to, args) = match *verb {
                    "eden:walk" => {
                        let from = if who() == w1() { at1() } else { at2() };
                        let far = Vec3::new(from.x, 0, from.z - 5_000_000);
                        (Some(ground()), point(far))
                    }
                    "carry:lift" => (Some(k.crew), load()),
                    answers::LEAVE => (None, BTreeMap::new()),
                    _ => (Some(k.crew), BTreeMap::new()),
                };
                let bytes = intent_bytes(scene.actor(who()), *n, verb, to, args);
                (*verb, k.send(bytes))
            })
            .collect();
        if asks.is_empty() {
            let gone = |here| vec![(w1(), here), (w2(), here)];
            for here in [true, false] {
                let word = answers::Event::Presence(1, gone(here), true);
                k.live.events.send(word).unwrap();
            }
        }
        std::thread::sleep(Duration::from_millis(1_500));
        let between = (k.load(), k.off(w1()), k.off(w2()));
        k.go.send(()).unwrap();
        let said: Vec<_> = asked
            .iter()
            .map(|(verb, rx)| (*verb, one_answer(rx, Duration::from_secs(20))))
            .collect();
        std::thread::sleep(Duration::from_millis(6_000));
        let after = k.load();
        let twice = asked
            .iter()
            .any(|(_, rx)| one_answer(rx, Duration::ZERO).is_some());
        println!(
            "#9477 {what}: {between:?}; then {said:?}; then {after}, {} and {} mm off",
            k.off(w1()),
            k.off(w2())
        );
        let lifted = said
            .iter()
            .any(|(v, a)| *v == "carry:lift" && matches!(a, Some(Ok(_))));
        // Nobody walks off from under a load that is still up.
        let alone = between.0.starts_with("in its crew: true") && between.1.max(between.2) > 700;
        let there = !alone
            && match lifted {
                true => after == up,
                false => after == "ground, 0 um up",
            };
        if !there || twice || said.iter().any(|(_, a)| a.is_none()) {
            wrong.push(what);
        }
        k.live.stop();
    }
    assert!(wrong.is_empty(), "{wrong:?}");
}

/// #9477: a set-down whose load is on its way down when its time runs out is waited for, but not without end: held up
/// for five seconds more it is answered `carry-setting-down`. The world then brings the load down as its own: nothing
/// more is caused by the act.
#[test]
fn i9477_a_set_down_held_up_past_its_deadline_is_handed_to_the_world() {
    let (k, _, took, id) = Kept::handed_over(Scene::Load);
    let wrote = caused(&k.store, id);
    println!("#9477 the set-down answered after {took:?}, {wrote} entries caused");
    assert!((7_000..12_000).contains(&took.as_millis()), "{took:?}");
    k.go.send(()).unwrap();
    k.comes_to_lie();
    std::thread::sleep(Duration::from_millis(500));
    assert_eq!(caused(&k.store, id), wrote, "nothing more is the act's");
    k.live.stop();
}

/// #3915: a carrier whose follow ended by the rule it starts by waits while its crew's front stands at its approach, as
/// one whose place could not be reached does (#8776): it stands and holds, and the crew keeps its load.
#[test]
fn i3915_a_carrier_whose_follow_ended_waits_while_its_front_stands() {
    let mut c = Crew::new(Scene::Own);
    c.done(w1(), "carry:lift", p(&[(1, plank().to_value())]));
    c.step(60);
    let crew = std::mem::replace(&mut c.crew, ground());
    // The front's walk names its crew (parameter 4).
    let mut to = point(Vec3::new(at1().x + 200_000, 0, at1().z));
    to.insert(4, crew.to_value());
    c.done(w1(), "eden:walk", to);
    c.crew = crew;
    // The second carrier's orders in the log, and the names in the entries that end them.
    let orders = |c: &Crew| {
        let (mut asked, mut ends) = (0, BTreeSet::new());
        for record in recover(&c.store.0.lock().unwrap().bytes).unwrap().records {
            if sim::recorder::is_input(&record) {
                continue;
            }
            let part = Part::read(&record).unwrap();
            for e in part.effects.iter().filter(|e| e.envelope.node == w2()) {
                for event in e.events.iter().flatten() {
                    match event.name.as_str() {
                        "souls:order" => asked += 1,
                        "souls:order-ended" => {
                            ends.extend(event.fields.values().filter_map(|v| match v {
                                Value::Text(t) => Some(t.as_str().to_owned()),
                                _ => None,
                            }))
                        }
                        _ => {}
                    }
                }
            }
        }
        (asked, ends)
    };
    c.step(2);
    let (before, ends) = orders(&c);
    c.step(20);
    let (after, all) = orders(&c);
    println!("#3915 crew: {before} orders ended by {ends:?}, then {after} by {all:?}");
    assert!(before > 0, "its follow was asked");
    assert!(ends.contains(sim::orders::TARGET_GONE), "{ends:?}");
    assert_eq!(
        after, before,
        "it waits: no order in 20 ticks of a standing front"
    );
    assert_eq!(c.has(), (true, true), "the crew keeps its load");
    c.live.stop();
}
