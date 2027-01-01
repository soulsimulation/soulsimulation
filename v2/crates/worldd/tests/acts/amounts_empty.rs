//! What fills up is emptied again, and the act it stopped is done once more, on a served world with content's own
//! entries: a desk's and a school desk's fifty pages, an ash bucket, a coffee mug, the basket of the harvest for two, a
//! basket picked into from a planter, and the planter's own soil, which takes four portions of compost, and its weeds.
//! Before, nothing emptied any of them, and the act was refused for the rest of the thing's life.
//! And what runs out is filled again (#9884): the blank notices of a notice board and a pin board, and a camp soup pot.
//! And a ripe planter is picked by hand when there is no basket (#9893).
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
        "eden:harvest_basket" => {
            include_str!("../../../../../content/kinds/garden/harvest_basket.json")
        }
        "eden:tomato" => include_str!("../../../../../content/kinds/garden/tomato.json"),
        "eden:compost_bin" => include_str!("../../../../../content/kinds/garden/compost_bin.json"),
        "eden:weed_bundle" => include_str!("../../../../../content/kinds/garden/weed_bundle.json"),
        "eden:planter" => {
            include_str!("../../../../../content/kinds/garden/planter.json")
        }
        "eden:watering_can" => {
            include_str!("../../../../../content/kinds/garden/watering_can.json")
        }
        "eden:workbench" => include_str!("../../../../../content/kinds/furniture/workbench.json"),
        "eden:pot" => include_str!("../../../../../content/kinds/kitchen/pot.json"),
        "eden:cup" => include_str!("../../../../../content/kinds/kitchen/cup.json"),
        "eden:kettle" => include_str!("../../../../../content/kinds/kitchen/kettle.json"),
        "eden:tap" => include_str!("../../../../../content/kinds/kitchen/tap.json"),
        "eden:rain_collector" => {
            include_str!("../../../../../content/kinds/water/rain_collector.json")
        }
        "eden:pitcher" => include_str!("../../../../../content/kinds/water/pitcher.json"),
        "eden:potted_plant" => {
            include_str!("../../../../../content/kinds/garden/potted_plant.json")
        }
        "eden:birdbath" => include_str!("../../../../../content/kinds/garden/birdbath.json"),
        "eden:hand_spindle" => include_str!("../../../../../content/kinds/fibre/hand_spindle.json"),
        ask_first::POST => ask_first::POST_ENTRY,
        "eden:notice_board" => {
            include_str!("../../../../../content/kinds/calendar/notice_board.json")
        }
        "eden:pin_board" => include_str!("../../../../../content/kinds/pinboard/pin_board.json"),
        "eden:calendar_entry" => include_str!("../../../../../content/kinds/calendar/entry.json"),
        "eden:camp_soup_pot" => {
            include_str!("../../../../../content/kinds/food/camp_soup_pot.json")
        }
        "eden:wardrobe" => include_str!("../../../../../content/kinds/storage/wardrobe.json"),
        "eden:soup_bowl" => include_str!("../../../../../content/kinds/food/soup_bowl.json"),
        "eden:dumbbell_kit" => {
            include_str!("../../../../../content/kinds/exercise/dumbbell_kit.json")
        }
        "eden:dumbbell_2kg" => {
            include_str!("../../../../../content/kinds/exercise/dumbbell_2kg.json")
        }
        "eden:dumbbell_6kg" => {
            include_str!("../../../../../content/kinds/exercise/dumbbell_6kg.json")
        }
        "eden:dumbbell_10kg" => {
            include_str!("../../../../../content/kinds/exercise/dumbbell_10kg.json")
        }
        _ => benches_refilled::text_of(kind),
    };
    // The planter's three days until its weeds are back are three seconds here, and a board's hour is thirty.
    let mut text = text
        .replace("259200000000", "3000000")
        .replace("3600000000", "30000000");
    for made in MADE {
        text = text.replace(
            &format!(r#""change": "create", "kind": "{made}""#),
            &format!(r#""change": "create", "kind": "{}""#, pinned(made)),
        );
    }
    parse(&text).unwrap()
}

/// What the acts here make.
const MADE: [&str; 7] = [
    "eden:tomato",
    "eden:weed_bundle",
    "eden:calendar_entry",
    "eden:clay_vase",
    "eden:dumbbell_2kg",
    "eden:dumbbell_6kg",
    "eden:dumbbell_10kg",
];

/// The kinds of `things`, and those their acts make.
fn kinds_of(things: &[Thing]) -> Vec<&'static str> {
    let mut kinds = MADE.to_vec();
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
    /// What the last act's answer told the walker, when it was refused.
    why: String,
}

impl Round {
    fn new(things: Vec<Thing>) -> Self {
        Round::on(things, None)
    }

    /// [`Round::new`], on a server started with `addons`.
    fn on(things: Vec<Thing>, addons: Option<worldd::addons::Start>) -> Self {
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
            // No round here uses more than one place of a thing, its slot 1.
            let slots = u64::from(entry.get("slots").is_some());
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
        cfg.addons = addons;
        cfg.text = Some(std::sync::Arc::new(
            worldd::words::in_memory(LINEAGE).unwrap(),
        ));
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
            why: String::new(),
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
        let (answer, now, _) = run_for(
            &self.world,
            self.now + seconds * SECOND,
            Some((self.now + 1, bytes)),
        );
        self.now = now;
        let answer = answer.expect("answered");
        let ended = answer_in(&answer).1.map(|_| ());
        self.why = crate::place_on_another::detail_in(&answer);
        println!("  {form}: {ended:?} {}", self.why);
        self.said.push((form.to_owned(), ended));
        self
    }

    fn field(&self, thing: Id, n: u64) -> Option<Value> {
        field_of(&replay(&self.initial, &self.store), thing, n)
    }

    /// The act that the last refusal names as the next one, as a Soul reads it.
    fn way(&self) -> String {
        let (_, next) = self.why.rsplit_once("; next: ").expect("a next act named");
        // (or to wait, where a refill is on its way)
        let act = next.split_once(", or ").map_or(next, |(act, _)| act);
        act.to_owned()
    }

    /// Sends the `n`th act of `who`, for the next tick: its answers come as the round is run on.
    fn asks(
        &self,
        (who, n): (Id, u64),
        thing: Id,
        form: &str,
        arg: Option<(&str, Id)>,
    ) -> std::sync::mpsc::Receiver<Vec<u8>> {
        let named = arg.map_or_else(BTreeMap::new, |(k, v)| {
            let pair = vec![Value::Bytes(k.as_bytes().to_vec()), v.to_value()];
            BTreeMap::from([(1, Value::Array(vec![Value::Array(pair)]))])
        });
        let (reply, rx) = std::sync::mpsc::channel();
        let bytes = intent_bytes(who, n, &format!("eden:{form}"), Some(thing), named);
        let tick = self.now + 1;
        (self.world.events)
            .send(answers::Event::ArrivalAt { tick, bytes, reply })
            .unwrap();
        rx
    }

    /// What the last act's end says of it in the log, where everybody reads it: how it ended, and its words.
    fn end_words(&self) -> (String, String) {
        let text = |v: Option<&Value>| match v {
            Some(Value::Bytes(b)) => String::from_utf8_lossy(b).into_owned(),
            _ => String::new(),
        };
        (logged(&self.store).iter().rev())
            .flat_map(|e| e.events.iter().flatten())
            .find(|ev| ev.name.as_str() == answers::FORM_ENDED)
            .map(|ev| (text(ev.fields.get(&2)), text(ev.fields.get(&8))))
            .expect("an act has ended")
    }

    /// `seconds` more, in which nobody acts.
    fn wait(&mut self, seconds: i64) -> &mut Self {
        self.now = run_to(&self.world, self.now + seconds * SECOND, None).1;
        self
    }

    /// Each value field `n` of `thing` was set to since the start, and when, world µs.
    fn sets(&self, thing: Id, n: u64) -> Vec<(i64, Value)> {
        logged(&self.store)
            .iter()
            .flat_map(|e| e.changes().iter().map(move |c| (e.envelope.at, c)))
            .filter_map(|(at, c)| match &c.change {
                Change::Set {
                    node, field, to, ..
                } if *node == thing && *field == n => Some((at, to.clone())),
                _ => None,
            })
            .collect()
    }

    /// What the first walker holds.
    fn held(&self) -> Vec<Id> {
        let now = replay(&self.initial, &self.store);
        let t = now.tree();
        t.children(t.handle(w1()).unwrap())
            .unwrap_or(&[])
            .iter()
            .filter_map(|&h| t.node(h))
            .map(|n| n.id())
            .collect()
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
fn a_full_ash_bucket_is_taken_off_the_hearth_emptied_and_set_back() {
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
    assert_eq!(r.field(bucket, 28), Some(Value::Uint(0)));
    r.act(it(), "set_bucket", &[], 15)
        .act(it(), "clear_ash", &[("amount", Value::Uint(4))], 30);
    assert_eq!(
        r.ends(),
        [
            "clear_ash: no_room",
            "empty: not_held",
            "take: yes",
            "empty: yes",
            "set_bucket: yes",
            "clear_ash: yes"
        ]
    );
    assert_eq!(r.field(bucket, 28), Some(Value::Uint(4)), "full again");
    r.world.stop();
}

/// #10154: the spindle's `amount` states that it is 1 when the act leaves it out. One said is as it is said.
#[test]
fn i10154_a_portion_is_spun_with_no_amount_said() {
    println!("a hand spindle with three portions of fibre");
    let mut r = Round::new(vec![(
        it(),
        "eden:hand_spindle",
        it_at(),
        count(28, 3),
        None,
    )]);
    r.act(it(), "spin_soft", &[], 20);
    assert_eq!(r.ends(), ["spin_soft: yes"]);
    assert_eq!(r.field(it(), 28), Some(Value::Uint(2)), "one portion less");
    assert_eq!(r.field(it(), 29), Some(Value::Uint(1)), "one more spun");
    r.act(it(), "spin_soft", &[("amount", Value::Uint(2))], 20)
        .act(it(), "spin_soft", &[], 20);
    assert_eq!(
        r.ends(),
        ["spin_soft: yes", "spin_soft: yes", "spin_soft: not_enough"]
    );
    assert_eq!(r.field(it(), 28), Some(Value::Uint(0)), "two as said");
    assert_eq!(r.field(it(), 29), Some(Value::Uint(3)));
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

/// #11954: a bed watered from a can takes what the can has, and the can has that much less.
#[test]
fn a_bed_is_watered_with_what_is_in_the_can_and_an_empty_can_is_refused() {
    println!("a sown planter, a can with 250 g beside it");
    let still = |value| {
        replica::timed::Timed {
            value,
            per_s: 0,
            set_us: 0,
        }
        .to_value()
    };
    let mut bed = planter("seed", 0);
    bed.3.insert(28, still(398_500));
    let can = beside();
    let mut r = Round::new(vec![
        bed,
        (can, "eden:watering_can", beside_at(), count(28, 250), None),
    ]);
    r.act(it(), "water", &[], 20);
    assert_eq!(r.field(can, 28), Some(Value::Uint(250)), "not in the hand");
    r.act(can, "take", &[], 10);
    r.act(it(), "water", &[], 20);
    let soil = r.field(it(), 28);
    let soil = soil.as_ref().and_then(replica::timed::Timed::from_value);
    assert_eq!(soil.map(|t| t.value), Some(648_500), "250 g more, in mg");
    assert_eq!(r.field(can, 28), Some(Value::Uint(0)), "out of the can");
    r.act(it(), "water", &[], 20);
    assert!(r.why.contains("fill it first"), "it says: {}", r.why);
    assert_eq!(
        r.ends(),
        [
            "water: thing.none-selected",
            "take: yes",
            "water: yes",
            "water: field_differs"
        ]
    );
    r.world.stop();
}

/// #11753: a can filled at a rain barrel with nothing in it is not filled, and is not told so: it says the barrel is
/// dry and which one has water, whether the barrel was named or picked as the nearest; filled there, it holds more.
#[test]
fn i11753_a_can_is_not_filled_at_a_dry_barrel() {
    let (can, dry, wet) = (it(), beside(), id(133));
    let wet_at = Vec3::new(at1().x + 1_000_000, 0, at1().z + 1_500_000);
    let mut r = Round::new(vec![
        (can, "eden:watering_can", it_at(), count(28, 0), None),
        (
            dry,
            "eden:rain_collector",
            beside_at(),
            BTreeMap::new(),
            None,
        ),
        (wet, "eden:rain_collector", wet_at, count(28, 3_000), None),
    ]);
    r.act(can, "take", &[], 10).act(can, "fill", &[], 20);
    let said = r.why.clone();
    r.act(can, "fill", &[("from", dry.to_value())], 20);
    assert_eq!(r.why, said, "named or picked, the same");
    let [can_id, dry_id, wet_id] = [can, dry, wet].map(replica::world_model::show);
    assert_eq!(
        said,
        format!(
            "{dry_id} has no water to give, so nothing would change; the nearest that has some is {wet_id}, 2 m away; \
             next: fill on {can_id} with from {wet_id}"
        )
    );
    assert_eq!(r.field(can, 28), Some(Value::Uint(0)), "still empty");
    r.act(can, "fill", &[("from", wet.to_value())], 20);
    assert_eq!(r.field(can, 28), Some(Value::Uint(3_000)), "what was there");
    assert_eq!(r.field(wet, 28), Some(Value::Uint(0)));
    assert_eq!(
        r.ends(),
        [
            "take: yes",
            "fill: nothing-to-move",
            "fill: nothing-to-move",
            "fill: yes"
        ]
    );
    r.world.stop();
}

/// What everybody is told of an act whose wish was true already.
const FULL: &str = sim::forms::amounts::FULL_ALREADY;

/// Water in `mg` in the soil of a plant, drying at `per_s`.
fn soil(mg: i64, per_s: i64) -> BTreeMap<u64, Value> {
    let t = replica::timed::Timed {
        value: mg,
        per_s,
        set_us: 0,
    };
    BTreeMap::from([(28, t.to_value())])
}

/// #11753, as decided: what is to be filled is full already, so the act is done and says that nothing was needed, and
/// whatever goes on after it (a plan, a routine) goes on. Nothing is moved, whoever's act it is and whichever side says
/// it: the can's or the bed's, by the entry's own need or by the amounts, the source full or dry. Before, a can poured on
/// a wet plant was refused `no-room`, and filling a full can by its need (`field_differs`).
#[test]
fn i11753_what_is_full_already_is_done_and_says_so() {
    type Full = (
        &'static str,
        u64,
        &'static str,
        BTreeMap<u64, Value>,
        &'static str,
        bool,
    );
    let wet = || soil(4_000_000, 0);
    // (held, how much, what stands there, its fields, the act, whether it is the held thing's)
    let rows: [Full; 12] = [
        (
            "eden:watering_can",
            2_000,
            "eden:potted_plant",
            wet(),
            "water",
            true,
        ),
        (
            "eden:watering_can",
            2_000,
            "eden:potted_plant",
            wet(),
            "water",
            false,
        ),
        (
            "eden:watering_can",
            2_000,
            "eden:potted_plant",
            soil(4_000_000, -15),
            "water",
            true,
        ),
        (
            "eden:watering_can",
            2_000,
            "eden:potted_plant",
            soil(3_999_500, 0),
            "water",
            true,
        ),
        (
            "eden:watering_can",
            0,
            "eden:potted_plant",
            wet(),
            "water",
            true,
        ),
        (
            "eden:watering_can",
            2_000,
            "eden:birdbath",
            count(28, 3_000),
            "top_up",
            false,
        ),
        (
            "eden:watering_can",
            5_000,
            "eden:rain_collector",
            count(28, 4_000),
            "fill",
            true,
        ),
        (
            "eden:watering_can",
            5_000,
            "eden:rain_collector",
            count(28, 0),
            "fill",
            true,
        ),
        (
            "eden:kettle",
            1_700,
            "eden:rain_collector",
            count(28, 4_000),
            "fill",
            true,
        ),
        ("eden:kettle", 500, "eden:cup", count(28, 250), "pour", true),
        ("eden:kettle", 0, "eden:cup", count(28, 250), "pour", true),
        (
            "eden:pitcher",
            1_000,
            "eden:rain_collector",
            count(28, 4_000),
            "draw",
            false,
        ),
    ];
    for (held, much, there, fields, form, its) in rows {
        println!("{held} with {much}, {there} {fields:?}: {form}");
        let was = fields[&28].clone();
        let mut r = Round::new(vec![
            (it(), held, it_at(), count(28, much), None),
            (beside(), there, beside_at(), fields, None),
        ]);
        r.act(it(), "take", &[], 10);
        r.act(if its { it() } else { beside() }, form, &[], 20);
        assert_eq!(r.ends(), ["take: yes", &format!("{form}: yes")]);
        assert_eq!(r.end_words(), ("done".to_owned(), FULL.to_owned()));
        assert_eq!(r.field(it(), 28), Some(Value::Uint(much)), "none moved");
        assert_eq!(r.field(beside(), 28), Some(was), "nor here");
        r.world.stop();
    }
}

/// #11753: only the amounts are not asked of what is full: a full can that is not in the hand is not filled by who
/// only stands by it, and a kettle that is not full is emptied before it is filled, as its entry has it.
#[test]
fn i11753_the_other_needs_of_what_is_full_are_asked() {
    let barrel = |n| {
        (
            beside(),
            "eden:rain_collector",
            beside_at(),
            count(28, n),
            None,
        )
    };
    let mut r = Round::new(vec![
        (it(), "eden:watering_can", it_at(), count(28, 5_000), None),
        barrel(4_000),
    ]);
    r.act(it(), "fill", &[], 20);
    assert!(r.ends()[0] != "fill: yes", "{:?}", r.ends());
    r.world.stop();
    let mut r = Round::new(vec![
        (it(), "eden:kettle", it_at(), count(28, 500), None),
        barrel(4_000),
    ]);
    r.act(it(), "take", &[], 10).act(it(), "fill", &[], 20);
    assert_eq!(r.ends(), ["take: yes", "fill: field_differs"]);
    r.world.stop();
}

/// How an act ended: done, or the name and the words of its refusal.
type Ended = Result<(), (String, String)>;

/// Two walkers, each with one of `kind` holding `much` in its hand, and `more`: both do `form` with `arg` at once.
/// How each ended, with the words of a refusal.
fn two_at_once(
    (kind, much): (&'static str, u64),
    more: Vec<Thing>,
    form: &str,
    arg: (&str, Id),
) -> (Round, [Ended; 2]) {
    let (one, two) = (it(), id(134));
    let by_w2 = Vec3::new(at2().x, 0, at2().z - 600_000);
    let mut things = vec![
        (one, kind, it_at(), count(28, much), None),
        (two, kind, by_w2, count(28, much), None),
    ];
    things.extend(more);
    let mut r = Round::new(things);
    let final_of = |rx: std::sync::mpsc::Receiver<Vec<u8>>| {
        rx.try_iter()
            .find(|f| answers::progress_of(f).is_none())
            .expect("answered")
    };
    let took = [
        r.asks((w1(), 1), one, "take", None),
        r.asks((w2(), 1), two, "take", None),
    ];
    r.wait(10);
    for rx in took {
        assert!(answer_in(&final_of(rx)).1.is_ok(), "in hand");
    }
    let did = [
        r.asks((w1(), 2), one, form, Some(arg)),
        r.asks((w2(), 2), two, form, Some(arg)),
    ];
    r.wait(40);
    let ends = did.map(|rx| {
        let a = final_of(rx);
        let ended = answer_in(&a).1;
        ended
            .map(|_| ())
            .map_err(|name| (name, crate::place_on_another::detail_in(&a)))
    });
    println!("two at once, {form}: {ends:?}");
    (r, ends)
}

/// #11753: two fill at one barrel at once. Who comes second finds it dry as it fills, and is told which has water, as one
/// is before it walks; before, only that it should use another.
#[test]
fn i11753_the_second_at_a_barrel_is_told_which_has_water() {
    let (barrel, other) = (id(133), id(135));
    let mid = Vec3::new((at1().x + at2().x) / 2, 0, at1().z + 1_500_000);
    let far = Vec3::new(at1().x + 5_000_000, 0, at1().z);
    let more = vec![
        (barrel, "eden:rain_collector", mid, count(28, 3_000), None),
        (other, "eden:rain_collector", far, count(28, 4_000), None),
    ];
    let (r, ends) = two_at_once(("eden:watering_can", 0), more, "fill", ("from", barrel));
    let refused: Vec<_> = ends.iter().filter_map(|e| e.as_ref().err()).collect();
    let [(name, words)] = refused[..] else {
        panic!("one of the two: {ends:?}")
    };
    let show = replica::world_model::show;
    assert_eq!(name, "nothing-to-move");
    assert!(
        words.contains(&format!("{} has no water to give", show(barrel)))
            && words.contains(&format!("the nearest that has some is {}", show(other)))
            && words.ends_with(&format!("with from {}", show(other))),
        "{words}"
    );
    assert_eq!(r.field(barrel, 28), Some(Value::Uint(0)));
    r.world.stop();
}

/// #11753: two pour into one cup at once. It is full when the second's water would land: done, none of it gone, and its
/// end says that nothing was needed.
#[test]
fn i11753_a_cup_filled_by_another_meanwhile_is_done() {
    let cup = id(133);
    let mid = Vec3::new((at1().x + at2().x) / 2, 0, at1().z + 1_000_000);
    let more = vec![(cup, "eden:cup", mid, count(28, 0), None)];
    let (r, ends) = two_at_once(("eden:kettle", 500), more, "pour", ("into", cup));
    assert_eq!(ends, [Ok(()), Ok(())]);
    assert_eq!(r.end_words(), ("done".to_owned(), FULL.to_owned()));
    let left = [it(), id(134)].map(|k| r.field(k, 28));
    assert!(left.contains(&Some(Value::Uint(500))) && left.contains(&Some(Value::Uint(250))));
    r.world.stop();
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
    assert_eq!(r.held().len(), 1, "the tomato in the hand");
    r.world.stop();
}

#[test]
fn ripe_tomatoes_are_picked_by_hand_and_eaten() {
    println!("a planter with two ripe tomatoes, a harvest basket beside it");
    let mut two = planter("fruiting", 0);
    two.3.insert(31, Value::Uint(2));
    let mut r = Round::new(vec![
        two,
        (
            beside(),
            "eden:harvest_basket",
            beside_at(),
            count(28, 0),
            None,
        ),
    ]);
    r.act(it(), "pick", &[], 10);
    assert!(r.why.contains("pick_one"), "it says by hand: {}", r.why);
    r.act(it(), "pick_last", &[], 10);
    let way = r.way();
    r.act(it(), &way, &[], 10);
    let held = r.held();
    let [tomato] = held[..] else {
        panic!("a tomato in the hand: {held:?}")
    };
    r.act(tomato, "eat", &[], 10).act(it(), "pick_one", &[], 10);
    assert!(r.why.contains("pick_last"), "it says the last: {}", r.why);
    r.act(it(), "pick_last", &[], 10);
    assert_eq!(
        r.ends(),
        [
            "pick: field_differs",
            "pick_last: field_differs",
            "pick_one: yes",
            "eat: yes",
            "pick_one: field_differs",
            "pick_last: yes"
        ]
    );
    assert_eq!(r.field(tomato, 28), Some(Value::Uint(0)), "eaten");
    assert_eq!(r.held().len(), 2, "the second one in the other hand");
    assert_eq!(r.field(it(), 31), Some(Value::Uint(0)));
    assert_eq!(
        r.field(it(), 29),
        Some(Value::Text(name("eden:flowering"))),
        "it flowers again"
    );
    r.world.stop();
}

#[test]
fn a_planter_is_picked_into_a_harvest_basket() {
    println!("a fruiting planter, an empty harvest basket beside it");
    let mut r = Round::new(vec![
        planter("fruiting", 0),
        (
            beside(),
            "eden:harvest_basket",
            beside_at(),
            count(28, 0),
            None,
        ),
    ]);
    r.act(it(), "pick", &[], 10);
    assert_eq!(r.ends(), ["pick: yes"]);
    assert_eq!(r.field(beside(), 28), Some(Value::Uint(3)));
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

/// From a board with no blank left to a posted event, by the act the refusal names.
fn posted_from_an_empty_board(kind: &'static str) {
    println!("{kind}, no blank notice on it");
    let mut r = Round::new(vec![(it(), kind, it_at(), count(28, 0), None)]);
    r.act(it(), "take_notice", &[], 10);
    let way = r.way();
    r.act(it(), &way, &[], 10).act(it(), "take_notice", &[], 10);
    let held = r.held();
    let [notice] = held[..] else {
        panic!("a notice in the hand: {held:?}")
    };
    let words = Value::Map([(worldd::words::WORDS, Value::Bytes(b"Tea at four".to_vec()))].into());
    r.act(
        notice,
        "post",
        &[
            ("words", words),
            ("start", Value::Uint(3_600_000_000)),
            ("end", Value::Uint(7_200_000_000)),
        ],
        10,
    );
    assert_eq!(
        r.ends(),
        [
            "take_notice: field_differs".to_owned(),
            format!("{way}: yes"),
            "take_notice: yes".to_owned(),
            "post: yes".to_owned()
        ]
    );
    // (the world's own refill, on its way since the board was empty, may have filled it again by now)
    let sets: Vec<Value> = r.sets(it(), 28).into_iter().map(|(_, to)| to).collect();
    let new = [Value::Uint(24), Value::Uint(23)];
    assert!(sets.starts_with(&new), "of 24 new ones: {sets:?}");
    assert!(r.field(notice, 30).is_some(), "its words are on it");
    let now = replay(&r.initial, &r.store);
    assert_eq!(linked(&now, notice, "poster"), 1, "posted by the walker");
    r.world.stop();
}

#[test]
fn an_event_is_posted_from_a_notice_board_with_no_blanks_left() {
    posted_from_an_empty_board("eden:notice_board");
}

#[test]
fn an_event_is_posted_from_a_pin_board_with_no_blanks_left() {
    posted_from_an_empty_board("eden:pin_board");
}

/// A notice that is blank goes back on a board, also on a full one, and is out of the world; with words on it, it does
/// not (#9927).
#[test]
fn a_notice_taken_down_is_put_back_on_the_board() {
    println!("a full notice board");
    let mut r = Round::new(vec![(
        it(),
        "eden:notice_board",
        it_at(),
        count(28, 24),
        None,
    )]);
    r.act(it(), "take_notice", &[], 10);
    let held = r.held();
    let [notice] = held[..] else {
        panic!("a notice in the hand: {held:?}")
    };
    let words = Value::Map([(worldd::words::WORDS, Value::Bytes(b"Tea at four".to_vec()))].into());
    let posted = [
        ("words", words),
        ("start", Value::Uint(3_600_000_000)),
        ("end", Value::Uint(7_200_000_000)),
    ];
    r.act(notice, "post", &posted, 10)
        .act(notice, "put_back", &[], 10);
    let way = r.way();
    // The board is full again before the notice comes back.
    r.wait(30);
    assert_eq!(r.field(it(), 28), Some(Value::Uint(24)));
    r.act(notice, &way, &[], 10)
        .act(notice, "put_back", &[], 10);
    assert_eq!(
        r.ends(),
        [
            "take_notice: yes",
            "post: yes",
            "put_back: field_differs",
            "take_down: yes",
            "put_back: yes"
        ]
    );
    assert!(r.held().is_empty(), "the hand is free");
    let now = replay(&r.initial, &r.store);
    assert!(now.tree().handle(notice).is_none(), "out of the world");
    r.world.stop();
}

#[test]
fn a_board_is_full_again_an_hour_after_the_first_notice_taken() {
    for kind in ["eden:notice_board", "eden:pin_board"] {
        println!("{kind}, two blank notices on it, an hour of thirty seconds");
        let mut r = Round::new(vec![(it(), kind, it_at(), count(28, 2), None)]);
        r.act(it(), "take_notice", &[], 10)
            .act(it(), "take_notice", &[], 10)
            .wait(30);
        assert_eq!(r.ends(), ["take_notice: yes", "take_notice: yes"]);
        let sets = r.sets(it(), 28);
        println!("  {sets:?}");
        let [(first, one), (_, none), (full, all)] = &sets[..] else {
            panic!("two taken, then filled: {sets:?}")
        };
        assert_eq!(
            [one, none, all],
            [&Value::Uint(1), &Value::Uint(0), &Value::Uint(24)]
        );
        // The second take leaves the first one's hour as it is.
        let after = full - first;
        assert!((30_000_000..30_200_000).contains(&after), "{after} µs");
        r.world.stop();
    }
}

/// A stock begun low on purpose stays as it was set for as long as nobody takes from it, longer than its refill takes; one
/// that holds none is filled (#10483).
#[test]
fn i10483_a_wardrobe_begun_with_three_keeps_three_and_an_empty_one_is_filled() {
    let empty = beside();
    let further = Vec3::new(it_at().x + 2_000_000, 0, it_at().z);
    let mut r = Round::new(vec![
        (it(), "eden:wardrobe", it_at(), count(29, 3), None),
        (empty, "eden:wardrobe", further, count(29, 0), None),
    ]);
    r.wait(620);
    let (three, none) = (r.sets(it(), 29), r.sets(empty, 29));
    println!("#10483 {three:?}, {none:?}");
    assert_eq!(r.field(it(), 29), Some(Value::Uint(3)));
    assert!(three.is_empty(), "nothing was written of it: {three:?}");
    let [(at, full)] = &none[..] else {
        panic!("filled once: {none:?}")
    };
    assert_eq!(full, &Value::Uint(6));
    assert!((600_000_000..601_000_000).contains(at), "{at} µs");
    r.world.stop();
}

#[test]
fn a_soup_pot_that_is_served_out_is_filled_and_cooked_again() {
    println!("a soup pot cooked and served out, an empty bowl on its shelf");
    let fields = BTreeMap::from([
        (28, Value::Uint(0)),
        (29, Value::Uint(0)),
        (30, Value::Uint(0)),
        (31, Value::Uint(1)),
        (32, Value::Uint(0)),
    ]);
    let bowl = beside();
    let mut r = Round::new(vec![
        (it(), "eden:camp_soup_pot", it_at(), fields, None),
        (bowl, "eden:soup_bowl", Vec3::ZERO, count(28, 0), Some(1)),
    ]);
    r.act(it(), "cook", &[], 20);
    let way = r.way();
    r.act(it(), &way, &[], 15)
        .act(it(), "cook", &[], 20)
        .act(it(), "ladle", &[], 15);
    assert_eq!(
        r.ends(),
        [
            "cook: field_differs".to_owned(),
            format!("{way}: yes"),
            "cook: yes".to_owned(),
            "ladle: yes".to_owned()
        ]
    );
    assert_eq!(r.field(it(), 32), Some(Value::Uint(4)), "two of six served");
    assert_eq!(r.field(bowl, 28), Some(Value::Uint(2)));
    r.world.stop();
}

/// #11555: each of the kit's three dumbbells is taken apart from the hand that built it, and the kit has all its parts
/// again. Before, the act took one that lay on the ground, which the world lets nobody take away (`not-held`).
#[test]
fn a_dumbbell_is_built_taken_apart_and_the_next_one_built() {
    let kit = BTreeMap::from([(28, Value::Uint(1)), (29, Value::Uint(4))]);
    let mut r = Round::new(vec![(it(), "eden:dumbbell_kit", it_at(), kit, None)]);
    for kg in ["2kg", "6kg", "10kg"] {
        r.act(it(), &format!("assemble_{kg}"), &[], 20);
        assert_eq!(r.field(it(), 28), Some(Value::Uint(0)), "{kg}: its handle");
        assert_eq!(r.held().len(), 1, "{kg}: in the hand");
        r.act(it(), &format!("take_apart_{kg}"), &[], 20);
        assert_eq!(r.held(), [], "{kg}: taken apart");
        assert_eq!(r.field(it(), 28), Some(Value::Uint(1)), "{kg}: the handle");
        assert_eq!(r.field(it(), 29), Some(Value::Uint(4)), "{kg}: the plates");
    }
    assert!(r.said.iter().all(|(_, end)| end.is_ok()), "{:?}", r.ends());
    // With none in the hand it says so.
    r.act(it(), "take_apart_2kg", &[], 20);
    assert_eq!(
        r.ends().last().map(String::as_str),
        Some("take_apart_2kg: thing.none-selected")
    );
    r.world.stop();
}

/// Asks `form` of `thing` as one who knows nothing of the kinds does (#11935): refused, it does what the refusal names
/// next, word for word, and asks again. The acts it took, in order.
fn by_refusals_only(r: &mut Round, thing: Id, form: &str) -> Vec<String> {
    let first = r.said.len();
    let goal = (thing, form.to_owned(), Vec::<(String, Id)>::new());
    let mut ask = goal.clone();
    for _ in 0..16 {
        let args: Vec<(&str, Value)> = (ask.2.iter())
            .map(|(k, id)| (k.as_str(), id.to_value()))
            .collect();
        r.act(ask.0, &ask.1, &args, 25);
        let ok = r.said.last().is_some_and(|(_, end)| end.is_ok());
        if ok && ask == goal {
            break;
        }
        if ok {
            ask = goal.clone();
            continue;
        }
        // `form [on thing] [with argument thing]`, and what comes after it is for later.
        let way = r.way();
        let now = way
            .split_once(", then ")
            .map_or(way.as_str(), |(now, _)| now);
        let words: Vec<&str> = now.split(' ').collect();
        let named = |s: &str| {
            [130, 131, 133]
                .map(id)
                .into_iter()
                .find(|i| replica::world_model::show(*i) == s)
                .unwrap_or_else(|| panic!("a thing of this world: {way}"))
        };
        let after = |w: &str| words.iter().position(|x| *x == w).map(|i| i + 1);
        let on = after("on").map_or(ask.0, |i| named(words[i]));
        let args = after("with").map(|i| (words[i].to_owned(), named(words[i + 1])));
        ask = (on, words[0].to_owned(), args.into_iter().collect());
    }
    r.ends()[first..].to_vec()
}

/// #11935: an empty cup says which kettle fills it and how far that is; one who does only what the refusals say
/// drinks from it.
#[test]
fn i11935_an_empty_cup_names_the_nearest_kettle() {
    let kettle = beside();
    let mut r = Round::new(vec![
        (it(), "eden:cup", it_at(), count(28, 0), None),
        (kettle, "eden:kettle", beside_at(), count(28, 500), None),
    ]);
    r.act(it(), "take", &[], 10).act(it(), "sip", &[], 10);
    let [cup, by] = [it(), kettle].map(replica::world_model::show);
    assert_eq!(
        r.why,
        format!(
            "its water is 0; it must be at least 50; the nearest that raises it is {by}, 1 m away; next: pour on {by} \
             with into {cup}"
        )
    );
    let took = by_refusals_only(&mut r, it(), "sip");
    assert_eq!(
        took.last().map(String::as_str),
        Some("sip: yes"),
        "{took:?}"
    );
    assert_eq!(
        r.field(it(), 28),
        Some(Value::Uint(200)),
        "one sip of 250 g"
    );
    r.world.stop();
}

/// #11935: with that kettle empty as well, the cup says so, and that it is filled first; what fills the kettle is the
/// kettle's own to say.
#[test]
fn i11935_an_empty_cup_and_an_empty_kettle_lead_to_the_tap() {
    let (kettle, tap) = (beside(), id(133));
    let tap_at = Vec3::new(at1().x + 1_000_000, 0, at1().z + 1_500_000);
    let mut r = Round::new(vec![
        (it(), "eden:cup", it_at(), count(28, 0), None),
        (kettle, "eden:kettle", beside_at(), count(28, 0), None),
        (tap, "eden:tap", tap_at, BTreeMap::new(), None),
    ]);
    r.act(it(), "take", &[], 10).act(it(), "sip", &[], 10);
    let [cup, by] = [it(), kettle].map(replica::world_model::show);
    assert_eq!(
        r.why,
        format!(
            "its water is 0; it must be at least 50; the nearest that raises it is {by}, 1 m away, and its water is \
             out; next: fill on {by}, then pour on {by} with into {cup}"
        )
    );
    let took = by_refusals_only(&mut r, it(), "sip");
    assert_eq!(
        took.last().map(String::as_str),
        Some("sip: yes"),
        "{took:?}"
    );
    assert!(took.contains(&"fill: yes".to_owned()), "{took:?}");
    r.world.stop();
}

/// #11935: a kettle shut away in a wardrobe is not told, and that nothing else is there is.
#[test]
fn i11935_an_empty_cup_says_when_nothing_fills_it() {
    let (wardrobe, cup) = (it(), beside());
    let mut r = Round::new(vec![
        (wardrobe, "eden:wardrobe", it_at(), BTreeMap::new(), None),
        (id(133), "eden:kettle", Vec3::ZERO, count(28, 500), Some(1)),
        (cup, "eden:cup", beside_at(), count(28, 0), None),
    ]);
    r.act(cup, "take", &[], 10).act(cup, "sip", &[], 10);
    assert_eq!(
        r.why,
        "its water is 0; it must be at least 50; nothing that raises its water is out in this world for you now"
    );
    r.world.stop();
}

/// #11935, a thing that is no drink: a grill with no charcoal names its own act, as before.
#[test]
fn i11935_a_grill_with_no_charcoal_names_its_own_act() {
    let mut r = Round::new(vec![(it(), "eden:camp_grill", it_at(), count(28, 0), None)]);
    let took = by_refusals_only(&mut r, it(), "light");
    assert_eq!(
        took,
        ["light: field_differs", "lay_charcoal: yes", "light: yes"]
    );
    r.world.stop();
}

/// #11558: an empty cup beside a full kettle, taken and drunk from, on a server started with `addons`.
fn drinks_empty(addons: Option<worldd::addons::Start>) -> Round {
    let mut r = Round::on(
        vec![
            (it(), "eden:cup", it_at(), count(28, 0), None),
            (beside(), "eden:kettle", beside_at(), count(28, 500), None),
        ],
        addons,
    );
    r.act(it(), "take", &[], 10).act(it(), "sip", &[], 10);
    r
}

/// #11558: the acts a refusal of the core's names there are not asked of a world's own rule, so where there is one it
/// names none; where there is none the kettle is named.
#[test]
fn i11558_an_empty_cup_names_no_act_where_a_rule_may_say_no() {
    let own = |rule| Some(super::own_rule::kept("cup", rule));
    let free = drinks_empty(own(None));
    assert_eq!(free.ends(), ["take: yes", "sip: field_differs"]);
    assert!(free.why.contains("next: pour on "), "{}", free.why);
    free.world.stop();
    // It lets the cup be taken, and is against all else.
    let ruled = drinks_empty(own(Some(super::own_rule::says_back(3).as_slice())));
    assert_eq!(ruled.ends(), ["take: yes", "sip: field_differs"]);
    assert_eq!(ruled.why, "its water is 0; it must be at least 50");
    ruled.world.stop();
}

/// #11558: a world with no rule writes the same, whether or not its server runs rules. Its events are held by their names:
/// they carry the clock's time at which each of the two worlds ran.
#[test]
fn i11558_a_world_without_a_rule_writes_the_same_on_a_server_that_runs_them() {
    let [plain, runs] = [None, Some(super::own_rule::kept("none", None))].map(|addons| {
        let r = drinks_empty(addons);
        let wrote: Vec<_> = (logged(&r.store).into_iter())
            .map(|e| {
                let events = e.events.iter().flatten();
                let names: Vec<_> = events.map(|e| e.name.as_str().to_owned()).collect();
                (e.envelope, e.body, names)
            })
            .collect();
        r.world.stop();
        wrote
    });
    assert!(!plain.is_empty());
    assert_eq!(plain, runs);
}

#[path = "ask_first.rs"]
mod ask_first;

/// A bench whose supply is used up is filled again by hand (#9918).
#[path = "benches_refilled.rs"]
mod benches_refilled;
