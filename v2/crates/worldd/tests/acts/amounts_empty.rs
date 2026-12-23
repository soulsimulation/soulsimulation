//! What fills up is emptied again, and the act it stopped is done once more, on a served world with content's own
//! entries: a desk's and a school desk's fifty pages, an ash bucket, a coffee mug, the basket of the harvest for two, a
//! basket picked into from a planter, and the planter's own soil, which takes four portions of compost, and its weeds.
//! Before, nothing emptied any of them, and the act was refused for the rest of the thing's life.
//!
//! `cargo test -p worldd --test acts amounts_empty -- --nocapture`.
use super::*;

/// The thing of the test, 0.6 m in front of the first walker, and what stands beside it.
fn it() -> Id {
    id(130)
}
fn beside() -> Id {
    id(131)
}
fn it_at() -> Vec3 {
    Vec3::new(at1().x, 0, at1().z - 600_000)
}
fn beside_at() -> Vec3 {
    Vec3::new(at1().x + 500_000, 0, at1().z)
}

/// A thing of the world: which, its kind, where, its fields, and the slot of [`it`] it lies in, if any.
type Thing = (Id, &'static str, Vec3, BTreeMap<u64, Value>, Option<u64>);

/// Content's entry of `kind`, with what it makes named by the pinned name the test world has.
fn entry_of(kind: &str) -> Json {
    let text = match kind {
        "eden:desk" => include_str!("../../../../../content/kinds/furniture/desk.json"),
        "eden:school_desk" => {
            include_str!("../../../../../content/kinds/furniture/school_desk.json")
        }
        "eden:ash_hearth" => include_str!("../../../../../content/kinds/camp/ash_hearth.json"),
        "eden:ash_bucket" => include_str!("../../../../../content/kinds/camp/ash_bucket.json"),
        "eden:coffee_mug" => include_str!("../../../../../content/kinds/food/coffee_mug.json"),
        "eden:harvest_together" => {
            include_str!("../../../../../content/kinds/together/harvest_together.json")
        }
        "eden:basket" => include_str!("../../../../../content/kinds/garden/basket.json"),
        "eden:tomato" => include_str!("../../../../../content/kinds/garden/tomato.json"),
        "eden:compost_bin" => include_str!("../../../../../content/kinds/garden/compost_bin.json"),
        "eden:weed_bundle" => include_str!("../../../../../content/kinds/garden/weed_bundle.json"),
        "eden:planter" => {
            include_str!("../../../../../content/kinds/garden/planter.json")
        }
        "eden:workbench" => include_str!("../../../../../content/kinds/furniture/workbench.json"),
        "eden:pot" => include_str!("../../../../../content/kinds/kitchen/pot.json"),
        ask_first::POST => ask_first::POST_ENTRY,
        _ => panic!("no entry of {kind}"),
    };
    // The planter's three days until its weeds are back are three seconds here.
    let mut text = text.replace("259200000000", "3000000");
    for made in ["eden:tomato", "eden:weed_bundle"] {
        text = text.replace(
            &format!(r#""change": "create", "kind": "{made}""#),
            &format!(r#""change": "create", "kind": "{}""#, pinned(made)),
        );
    }
    parse(&text).unwrap()
}

/// The kinds of `things`, and those their acts make.
fn kinds_of(things: &[Thing]) -> Vec<&'static str> {
    let mut kinds = vec!["eden:tomato", "eden:weed_bundle"];
    for (_, kind, ..) in things {
        if !kinds.contains(kind) {
            kinds.push(kind);
        }
    }
    kinds
}

fn header_of(old: &Replica, things: &[Thing]) -> Header {
    let mut hv = match decode(old.header().stored()).unwrap().value {
        Value::Map(m) => m,
        _ => unreachable!(),
    };
    let Some(Value::Array(kinds)) = hv.get_mut(&6) else {
        unreachable!()
    };
    for kind in kinds_of(things) {
        kinds.push(Value::Text(name(&pinned(kind))));
    }
    Header::read(&encode(&Value::Map(hv)).unwrap()).unwrap()
}

/// `things` made, numbered from `next`; `joined`, the first walker is the harvest for two's `one` (the bodies' own town
/// has no walkers yet).
fn things_part(header: &Header, next: u64, zone: Id, things: &[Thing], joined: bool) -> Part {
    let said = |n: usize, node: Id, change: Change| Effect {
        envelope: Envelope {
            sequence: next + n as u64,
            at: 0,
            cause: Cause::World,
            actor: Actor::World,
            audience: Audience::Everyone,
            node,
        },
        body: Body::Changes(vec![ChangeRec {
            change,
            rest: Rest::new(),
        }]),
        events: None,
        rest: Rest::new(),
    };
    let mut effects: Vec<Effect> = things
        .iter()
        .enumerate()
        .map(|(n, (node, kind, at, fields, slot))| {
            let pose = match slot {
                Some(_) => Pose {
                    frame: Frame {
                        node: it(),
                        slot: *slot,
                    },
                    position: Vec3::ZERO,
                    orientation: Quat::IDENTITY,
                    support: Support::Slot,
                },
                None => Pose {
                    frame: Frame {
                        node: zone,
                        slot: None,
                    },
                    position: *at,
                    orientation: Quat::IDENTITY,
                    support: Support::Surface {
                        surface: zone,
                        height: 0,
                    },
                },
            };
            let change = Change::Create {
                node: *node,
                kind: name(&pinned(kind)),
                pose,
                audience: Audience::Everyone,
                fields: fields.clone(),
            };
            said(n, if slot.is_some() { it() } else { zone }, change)
        })
        .collect();
    if joined && things.iter().any(|t| t.1 == "eden:harvest_together") {
        let change = Change::Link {
            link: id(132),
            ty: name("eden:one"),
            ends: [w1(), it()],
            owner: replica::world_model::End::First,
            audience: Audience::Everyone,
        };
        effects.push(said(things.len(), w1(), change));
    }
    Part::read(
        &encode(&Value::Map(BTreeMap::from([
            (1, Value::Bytes(header.hash().to_bytes())),
            (
                2,
                Value::Array(effects.iter().map(Effect::to_value).collect()),
            ),
        ])))
        .unwrap(),
    )
    .unwrap()
}

fn things_bodies(things: &[Thing]) -> Result<Bodies, replica::effects::Refusal> {
    let (mut base, ground) = town();
    let header = header_of(&world(), things);
    let part = things_part(&header, base.tree.next(), ground, things, false);
    base.tree.apply(&header, &part)?;
    base.doors.header = header;
    base.doors.next = base.tree.next();
    let town = Town::new(base.tree, ground, base.doors).expect("the town with the things");
    let planner = town.copy().expect("an independent planner town");
    let frame = Frame {
        node: ground,
        slot: None,
    };
    let p1 = town.surfaces[&ground].place(w1(), frame, at1(), Quat::IDENTITY)?;
    let p2 = town.surfaces[&ground].place(w2(), frame, at2(), Quat::IDENTITY)?;
    let mut b = Bodies::with_planner(town, planner, 50_000)?;
    b.add_body(humanoid(), p1)?;
    b.add_body(humanoid(), p2)?;
    Ok(b)
}

/// A lockstep world with `things` in it, and what the first walker does there, one act after the other.
struct Round {
    world: answers::World,
    store: Mem,
    initial: Replica,
    now: i64,
    sent: u64,
    /// Each act and how it ended.
    said: Vec<(String, Result<(), String>)>,
}

impl Round {
    fn new(things: Vec<Thing>) -> Self {
        let old = world();
        let header = header_of(&old, &things);
        let mut initial = Replica::restored(header.clone(), old.tree().frozen(), old.version());
        initial
            .apply(&things_part(
                &header,
                initial.version(),
                ground(),
                &things,
                true,
            ))
            .unwrap();
        let mut rules = tree_rules();
        let mut loaded = Vec::new();
        for kind in kinds_of(&things) {
            let entry = entry_of(kind);
            let slots = match kind {
                "eden:ash_hearth" | "eden:planter" | "eden:school_desk" => 1,
                _ => 0,
            };
            rules.kinds.insert(
                pinned(kind),
                Kind {
                    owner: "thing".into(),
                    children: BTreeSet::new(),
                    slots: (1..=slots)
                        .map(|s| (s, BTreeSet::from(["thing".to_owned()])))
                        .collect(),
                    hands: Some(if kind == "eden:pot" { 2 } else { 1 }),
                    fields: Default::default(),
                },
            );
            loaded.push((kind.to_owned(), entry));
        }
        let store = Mem::default();
        let mut cfg = Config::new(LINEAGE, 1);
        cfg.lockstep = true;
        cfg.bodies = Some(Box::new(move |_| things_bodies(&things)));
        cfg.engine = Some((rules, Vec::new()));
        let mut kinds = entries();
        let Json::Obj(all) = &mut kinds else {
            unreachable!()
        };
        all.extend(loaded);
        let world = answers::start(
            initial.frozen(),
            Rules {
                kinds: kinds.into(),
                moves: Json::Obj(Vec::new()),
            },
            store.clone(),
            cfg,
        )
        .expect("the world starts");
        tell(&world, vec![(w1(), true), (w2(), true)], true);
        Round {
            world,
            store,
            initial,
            now: 0,
            sent: 0,
            said: Vec::new(),
        }
    }

    /// The first walker's `form` of `thing`, naming `args`, run `seconds` on; how it ended is kept in `said`.
    fn act(&mut self, thing: Id, form: &str, args: &[(&str, Value)], seconds: i64) -> &mut Self {
        self.sent += 1;
        let pairs: Vec<Value> = args
            .iter()
            .map(|(k, v)| Value::Array(vec![Value::Bytes(k.as_bytes().to_vec()), v.clone()]))
            .collect();
        let named = if pairs.is_empty() {
            BTreeMap::new()
        } else {
            BTreeMap::from([(1, Value::Array(pairs))])
        };
        let bytes = intent_bytes(w1(), self.sent, &format!("eden:{form}"), Some(thing), named);
        let (done, now, _) = run_to(
            &self.world,
            self.now + seconds * SECOND,
            Some((self.now + 1, bytes)),
        );
        self.now = now;
        let ended = done.expect("answered").map(|_| ());
        println!("  {form}: {ended:?}");
        self.said.push((form.to_owned(), ended));
        self
    }

    fn field(&self, thing: Id, n: u64) -> Option<Value> {
        field_of(&replay(&self.initial, &self.store), thing, n)
    }

    /// The acts' ends in order: `yes`, or the refusal's name.
    fn ends(&self) -> Vec<String> {
        self.said
            .iter()
            .map(|(form, end)| match end {
                Ok(()) => format!("{form}: yes"),
                Err(why) => format!("{form}: {}", why.split([' ', ':']).next().unwrap_or(why)),
            })
            .collect()
    }
}

fn count(n: u64, v: u64) -> BTreeMap<u64, Value> {
    BTreeMap::from([(n, Value::Uint(v))])
}

/// A desk with 49 pages takes its fiftieth and no more until they are cleared away.
fn desk(kind: &'static str) {
    println!("{kind}, 49 pages on it");
    let mut r = Round::new(vec![(it(), kind, it_at(), count(28, 49), None)]);
    r.act(it(), "write", &[], 90).act(it(), "write", &[], 90);
    assert_eq!(r.field(it(), 28), Some(Value::Uint(50)), "full");
    r.act(it(), "clear_pages", &[], 30);
    r.act(it(), "write", &[], 90);
    assert_eq!(
        r.ends(),
        [
            "write: yes",
            "write: field_differs",
            "clear_pages: yes",
            "write: yes"
        ]
    );
    assert_eq!(r.field(it(), 28), Some(Value::Uint(1)), "written at again");
    r.world.stop();
}

#[test]
fn a_full_desk_is_cleared_and_written_at_again() {
    desk("eden:desk");
}

#[test]
fn a_full_school_desk_is_cleared_and_written_at_again() {
    desk("eden:school_desk");
}

#[test]
fn a_full_ash_bucket_is_taken_off_the_hearth_and_emptied() {
    println!("a hearth with four measures of ash, a full bucket on it");
    let bucket = beside();
    let mut r = Round::new(vec![
        (it(), "eden:ash_hearth", it_at(), count(29, 4), None),
        (bucket, "eden:ash_bucket", Vec3::ZERO, count(28, 4), Some(1)),
    ]);
    r.act(it(), "clear_ash", &[("amount", Value::Uint(1))], 30)
        .act(bucket, "empty", &[], 10)
        .act(bucket, "take", &[], 10)
        .act(bucket, "empty", &[], 10);
    assert_eq!(
        r.ends(),
        [
            "clear_ash: no_room",
            "empty: not_held",
            "take: yes",
            "empty: yes"
        ]
    );
    assert_eq!(r.field(bucket, 28), Some(Value::Uint(0)));
    r.world.stop();
}

#[test]
fn a_dosed_mug_is_emptied() {
    println!("a mug with a dose of grounds");
    let mut r = Round::new(vec![(it(), "eden:coffee_mug", it_at(), count(28, 1), None)]);
    r.act(it(), "take", &[], 10).act(it(), "empty", &[], 10);
    assert_eq!(r.ends(), ["take: yes", "empty: yes"]);
    assert_eq!(r.field(it(), 28), Some(Value::Uint(0)));
    r.world.stop();
}

#[test]
fn the_full_basket_of_a_harvest_for_two_is_emptied_and_picked_into_again() {
    println!("a harvest for two, eleven picked");
    let mut r = Round::new(vec![(
        it(),
        "eden:harvest_together",
        it_at(),
        count(28, 11),
        None,
    )]);
    r.act(it(), "pick", &[], 10).act(it(), "pick", &[], 10);
    assert_eq!(r.field(it(), 28), Some(Value::Uint(12)), "full");
    r.act(it(), "empty_basket", &[], 10)
        .act(it(), "pick", &[], 10);
    assert_eq!(
        r.ends(),
        [
            "pick: yes",
            "pick: field_differs",
            "empty_basket: yes",
            "pick: yes"
        ]
    );
    assert_eq!(r.field(it(), 28), Some(Value::Uint(1)));
    r.world.stop();
}

/// A planter in `stage` with wet soil, a plant that has stood its day, `compost` in it and three fruit when fruiting.
fn planter(stage: &str, compost: u64) -> Thing {
    let timed = |value, per_s| {
        replica::timed::Timed {
            value,
            per_s,
            set_us: 0,
        }
        .to_value()
    };
    let fields = BTreeMap::from([
        (28, timed(4_000_000, -15)),
        (29, Value::Text(name(&format!("eden:{stage}")))),
        (30, timed(0, 1)),
        (31, Value::Uint(if stage == "fruiting" { 3 } else { 0 })),
        (34, Value::Uint(compost)),
    ]);
    (it(), "eden:planter", it_at(), fields, None)
}

#[test]
fn a_full_basket_gives_up_a_tomato_and_is_picked_into_again() {
    println!("a fruiting planter, a basket with room for two");
    let basket = beside();
    let mut r = Round::new(vec![
        planter("fruiting", 0),
        (basket, "eden:basket", beside_at(), count(28, 4), None),
    ]);
    r.act(it(), "pick", &[], 10)
        .act(basket, "take_out", &[], 10)
        .act(it(), "pick", &[], 10);
    assert_eq!(r.ends(), ["pick: no_room", "take_out: yes", "pick: yes"]);
    assert_eq!(r.field(basket, 28), Some(Value::Uint(6)));
    let now = replay(&r.initial, &r.store);
    let t = now.tree();
    let held = t.children(t.handle(w1()).unwrap()).map_or(0, <[_]>::len);
    assert_eq!(held, 1, "the tomato in the hand");
    r.world.stop();
}

#[test]
fn a_planters_compost_is_used_up_with_its_plant_and_its_weeds_come_back() {
    println!("a sprout in soil with four portions of compost, a compost bin beside it");
    let mut r = Round::new(vec![
        planter("sprout", 4),
        (
            beside(),
            "eden:compost_bin",
            Vec3::new(at1().x + 1_500_000, 0, at1().z),
            count(28, 3),
            None,
        ),
    ]);
    r.act(it(), "feed", &[], 10)
        .act(it(), "clear", &[], 10)
        .act(it(), "sow", &[], 10)
        .act(it(), "feed", &[], 10);
    assert_eq!(r.field(it(), 34), Some(Value::Uint(1)), "one portion in it");
    // Weeded, its weeds are back three days on (three seconds here).
    r.act(it(), "weed", &[], 10);
    let weeds: Vec<Value> = logged(&r.store)
        .iter()
        .flat_map(Effect::changes)
        .filter_map(|c| match &c.change {
            Change::Set {
                node,
                field: 33,
                to,
                ..
            } if *node == it() => Some(to.clone()),
            _ => None,
        })
        .collect();
    assert_eq!(
        r.ends(),
        [
            "feed: no_room",
            "clear: yes",
            "sow: yes",
            "feed: yes",
            "weed: yes"
        ]
    );
    assert_eq!(
        weeds,
        [Value::Uint(0), Value::Uint(1)],
        "pulled, and there again"
    );
    r.world.stop();
}

#[path = "ask_first.rs"]
mod ask_first;
