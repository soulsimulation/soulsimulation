//! #9130: a display shows a field of a linked source thing, and the source's roles decide who changes it. A served
//! world through the gateway socket: the hall's lecture with its screen (`content/kinds/hall/screen_lecture.json`),
//! its speaker at the lectern, and a television (`content/kinds/music/television.json`) whose `follows` link names
//! the lecture, as a creator's link ties it. Nothing is copied: the slide is one text field on the lecture, written
//! for everyone, and the television holds only the link, for everyone, so the public stream carries both.
//!
//! - The speaker's `show_slide` writes the lecture's `slide`; the television's own words stay empty.
//! - A listener's `show_slide` at the lecture is refused by name (`not-permitted`), and so is any way through the
//!   television: it has no such form (`form-unknown`), and its own `show` is refused while it follows
//!   (`already_linked`), so a viewer the source is hidden from never sees old words on it.
//! - `clear_slide` empties the one field both faces show.
//!
//! The same rule on a display that is not a television and a source that is not a lecture is the page's test
//! (`apps/web/src/v2-engine/creator-kinds.test.ts`, a wall display) and the entry check's (`tools/entry/faces.test.mjs`).
//! `cargo test -p worldd --test acts display_follows -- --nocapture`.
use super::*;
use std::sync::Arc;

const LECTURE: &str = "eden:screen_lecture";
const TELEVISION: &str = "eden:television";
const BENCH: &str = "eden:bench";
const QUESTION: &str = "eden:conference_question";

fn furnishings(questions: bool) -> Vec<&'static str> {
    let mut kinds = vec![LECTURE, TELEVISION];
    if questions {
        kinds.extend([BENCH, QUESTION]);
    }
    kinds
}
fn third() -> Id {
    id(124)
}
fn bench() -> Id {
    id(125)
}
fn stand() -> Id {
    id(126)
}
fn off(x: i64, z: i64) -> Vec3 {
    Vec3::new(at1().x + x, 0, at1().z + z)
}
/// The lecture's `slide` and the television's own `slide` (their entries' state).
const LECTURE_SLIDE: u64 = 34;
const TELEVISION_SLIDE: u64 = 29;
fn lecture() -> Id {
    id(120)
}
fn television() -> Id {
    id(121)
}
/// The speaker's role link and the television's `follows` link.
fn speaker_link() -> Id {
    id(122)
}
fn follows_link() -> Id {
    id(123)
}
fn pinned(kind: &str) -> String {
    full(
        kind,
        match kind {
            LECTURE => 0x5a,
            TELEVISION => 0x5b,
            BENCH => 0x5c,
            QUESTION => 0x5d,
            _ => unreachable!(),
        },
    )
}
fn entry(kind: &str) -> Json {
    parse(if kind == QUESTION {
        include_str!("../../../../../content/kinds/conference/conference_question.json")
    } else if kind == BENCH {
        include_str!("../../../../../content/kinds/seating/bench.json")
    } else if kind == LECTURE {
        include_str!("../../../../../content/kinds/hall/screen_lecture.json")
    } else {
        include_str!("../../../../../content/kinds/music/television.json")
    })
    .unwrap()
}
/// The lecture 12 m north of the first walker (its screen stands 3.2 m behind its lectern), the television 4 m east of it.
fn lecture_at() -> Vec3 {
    Vec3::new(at1().x, 0, at1().z + 12_000_000)
}
fn television_at() -> Vec3 {
    Vec3::new(at1().x + 6_000_000, 0, at1().z + 12_000_000)
}

struct Run {
    world: Option<answers::World>,
    store: Mem,
    initial: Replica,
    text: Arc<sim::text::Store>,
    path: std::path::PathBuf,
}
impl Run {
    fn replay(&self) -> Replica {
        let mut r = self.initial.frozen();
        for bytes in recover(&self.store.0.lock().unwrap().bytes)
            .unwrap()
            .records
        {
            if !sim::recorder::is_input(&bytes) {
                r.apply(&Part::read(&bytes).unwrap()).unwrap();
            }
        }
        r
    }
    /// `node`'s field `n` now, if it holds one.
    fn field(&self, node: Id, n: u64) -> Option<Value> {
        let r = self.replay();
        r.tree()
            .node(r.tree().handle(node).unwrap())
            .unwrap()
            .fields()
            .get(&n)
            .cloned()
    }
    /// The words of `node`'s text field `n`, as `reader` may read them.
    fn words(&self, node: Id, n: u64, reader: Id) -> Option<Vec<u8>> {
        let Some(Value::Map(reference)) = self.field(node, n) else {
            return None;
        };
        let reference = replica::effects::read_id(reference.get(&21)?).ok()?;
        self.text.read(reference, &[reader]).ok()
    }
    /// The audience of every entry the log holds that set `node`'s field `n`.
    fn written_for(&self, node: Id, n: u64) -> Vec<Audience> {
        recover(&self.store.0.lock().unwrap().bytes)
            .unwrap()
            .records
            .into_iter()
            .filter(|r| !sim::recorder::is_input(r))
            .filter_map(|r| Part::read(&r).ok())
            .flat_map(|p| p.effects)
            .filter(|e| {
                e.envelope.node == node
                    && matches!(&e.body, Body::Changes(cs) if cs.iter().any(|c| matches!(&c.change, Change::Set { field, .. } if *field == n)))
            })
            .map(|e| e.envelope.audience)
            .collect()
    }
}
impl Drop for Run {
    fn drop(&mut self) {
        if let Some(w) = self.world.take() {
            w.stop();
        }
        let _ = std::fs::remove_file(&self.path);
    }
}

fn bodies_with(furniture: &Part, questions: bool) -> Result<Bodies, replica::effects::Refusal> {
    let (mut base, ground) = town();
    let Value::Map(before) = decode(base.doors.header.stored()).unwrap().value else {
        unreachable!()
    };
    let mut fields = before.clone();
    let Some(Value::Array(kinds)) = fields.get_mut(&6) else {
        unreachable!()
    };
    for kind in furnishings(questions) {
        kinds.push(Value::Text(name(&pinned(kind))));
    }
    let header = Header::read(&encode(&Value::Map(fields)).unwrap()).unwrap();
    let next = base.tree.next();
    let effects = furniture
        .effects
        .iter()
        .enumerate()
        .map(|(offset, effect)| {
            let mut effect = effect.clone();
            effect.envelope.sequence = next + offset as u64;
            effect.to_value()
        })
        .collect();
    let part = Part::read(
        &encode(&Value::Map(BTreeMap::from([
            (1, Value::Bytes(header.hash().to_bytes())),
            (2, Value::Array(effects)),
        ])))
        .unwrap(),
    )
    .unwrap();
    base.tree.apply(&header, &part)?;
    base.doors.header = header;
    base.doors.next = base.tree.next();
    let town =
        Town::new(base.tree, ground, base.doors).expect("the same town with the hall's things");
    let planner = town.copy().expect("independent planner town");
    let frame = Frame {
        node: ground,
        slot: None,
    };
    let p1 = town.surfaces[&ground].place(w1(), frame, at1(), Quat::IDENTITY)?;
    let p2 = town.surfaces[&ground].place(w2(), frame, at2(), Quat::IDENTITY)?;
    let mut bodies = Bodies::with_planner(town, planner, 50_000)?;
    bodies.add_body(humanoid(), p1)?;
    bodies.add_body(humanoid(), p2)?;
    if questions {
        let p3 = bodies.town.surfaces[&ground].place(
            third(),
            frame,
            off(2_700_000, 0),
            Quat::IDENTITY,
        )?;
        bodies.add_body(humanoid(), p3)?;
        for (thing, slot, point, height, dz) in [
            (lecture(), 1, off(0, 11_480_000), 0, -1080),
            (
                bench(),
                1,
                Vec3::new(at1().x - 400_000, 465_000, at1().z + 6_020_000),
                465,
                554,
            ),
            (
                bench(),
                2,
                Vec3::new(at1().x + 400_000, 465_000, at1().z + 6_020_000),
                465,
                554,
            ),
        ] {
            let place = replica::moves::Place::from_value(
                &decode(&replica::effects::fixture_bytes(&format!(
                    "{{1: {slot}, 2: {height}, 3: [0, {dz}]}}"
                ))?)
                .unwrap()
                .value,
            )?;
            bodies.add_place(sim::slots::PlaceAt {
                thing,
                place,
                point,
                facing: Quat::IDENTITY,
                floor: ground,
                more: Vec::new(),
                turns: Vec::new(),
                yaw: 0,
            })?;
        }
    }
    Ok(bodies)
}

static SOCKETS: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(0);

/// The served world, and a connection for each walker's Soul: the first is the lecture's speaker.
fn fixture() -> (Run, Client, Client) {
    fixture_with(false)
}

/// With questions, all three Souls take their roles through the gateway.
fn fixture_with(questions: bool) -> (Run, Client, Client) {
    let old = if questions {
        let mut changes = built();
        changes.push(create(third(), WALKER, ground(), off(2_700_000, 0)));
        world_of(zone_place(), changes)
    } else {
        world()
    };
    let mut hv = match decode(old.header().stored()).unwrap().value {
        Value::Map(m) => m,
        _ => unreachable!(),
    };
    let Some(Value::Array(kinds)) = hv.get_mut(&6) else {
        unreachable!()
    };
    for kind in furnishings(questions) {
        kinds.push(Value::Text(name(&pinned(kind))));
    }
    let header = Header::read(&encode(&Value::Map(hv)).unwrap()).unwrap();
    let mut initial = Replica::restored(header.clone(), old.tree().frozen(), old.version());
    let envelope = |k: u64, node: Id| Envelope {
        sequence: initial.version() + k,
        at: 0,
        cause: Cause::World,
        actor: Actor::World,
        audience: Audience::Everyone,
        node,
    };
    let mut effects = Vec::new();
    let mut furniture = vec![
        (lecture(), LECTURE, lecture_at()),
        (television(), TELEVISION, television_at()),
    ];
    if questions {
        furniture.extend([
            (bench(), BENCH, off(0, 6_000_000)),
            (stand(), QUESTION, off(3_000_000, 9_000_000)),
        ]);
    }
    for (k, (node, kind, position)) in furniture.into_iter().enumerate() {
        effects.push(
            Effect {
                envelope: envelope(k as u64, ground()),
                body: Body::Changes(vec![ChangeRec {
                    change: Change::Create {
                        node,
                        kind: name(&pinned(kind)),
                        pose: Pose {
                            frame: Frame {
                                node: ground(),
                                slot: None,
                            },
                            position,
                            orientation: Quat::IDENTITY,
                            support: Support::Surface {
                                surface: ground(),
                                height: 0,
                            },
                        },
                        audience: Audience::Everyone,
                        fields: BTreeMap::new(),
                    },
                    rest: Rest::new(),
                }]),
                events: None,
                rest: Rest::new(),
            }
            .to_value(),
        );
    }
    // The first walker holds the lecture's `speaker` role, as `take_the_lectern` links it; and the television
    // follows the lecture, as a creator's link ties it: the display owns the link, for everyone.
    for (link, ty, ends, owner) in [
        (
            speaker_link(),
            "eden:speaker",
            [w1(), lecture()],
            replica::world_model::End::Second,
        ),
        (
            follows_link(),
            "eden:follows",
            [television(), lecture()],
            replica::world_model::End::First,
        ),
    ] {
        if questions && link == speaker_link() {
            continue;
        }
        let node = if owner == replica::world_model::End::First {
            ends[0]
        } else {
            ends[1]
        };
        effects.push(
            Effect {
                envelope: envelope(effects.len() as u64, node),
                body: Body::Changes(vec![ChangeRec {
                    change: Change::Link {
                        link,
                        ty: name(ty),
                        ends,
                        owner,
                        audience: Audience::Everyone,
                    },
                    rest: Rest::new(),
                }]),
                events: None,
                rest: Rest::new(),
            }
            .to_value(),
        );
    }
    let furniture = Part::read(
        &encode(&Value::Map(BTreeMap::from([
            (1, Value::Bytes(header.hash().to_bytes())),
            (2, Value::Array(effects)),
        ])))
        .unwrap(),
    )
    .unwrap();
    initial.apply(&furniture).unwrap();
    let mut rules = tree_rules();
    if questions {
        rules.souls.insert(third());
    }
    for kind in furnishings(questions) {
        rules.kinds.insert(
            pinned(kind),
            Kind {
                owner: "thing".into(),
                children: BTreeSet::new(),
                slots: if questions && [BENCH, LECTURE].contains(&kind) {
                    (1..=if kind == BENCH { 2 } else { 1 })
                        .map(|i| (i, BTreeSet::from(["body".to_owned()])))
                        .collect()
                } else {
                    BTreeMap::new()
                },
                hands: None,
                fields: Default::default(),
            },
        );
    }
    let store = Mem::default();
    let text = Arc::new(worldd::words::in_memory(LINEAGE).unwrap());
    let mut cfg = Config::new(LINEAGE, 1);
    cfg.bodies = Some(Box::new(move |_| bodies_with(&furniture, questions)));
    cfg.engine = Some((rules, Vec::new()));
    cfg.text = Some(text.clone());
    let mut kinds = entries();
    let Json::Obj(loaded) = &mut kinds else {
        unreachable!()
    };
    for kind in furnishings(questions) {
        loaded.push((kind.into(), entry(kind)));
    }
    let world = answers::start(
        initial.frozen(),
        Rules {
            kinds: kinds.into(),
            moves: Json::Obj(Vec::new()),
        },
        store.clone(),
        cfg,
    )
    .unwrap();
    let path = std::path::PathBuf::from(format!(
        "../../../.local/9130/follows-{}-{}.sock",
        std::process::id(),
        SOCKETS.fetch_add(1, std::sync::atomic::Ordering::Relaxed)
    ));
    std::fs::create_dir_all(path.parent().unwrap()).unwrap();
    assert!(!path.exists());
    let listener = UnixListener::bind(&path).unwrap();
    let door = world.door();
    std::thread::spawn(move || {
        for stream in listener.incoming().flatten() {
            let door = door.clone();
            std::thread::spawn(move || answers::serve(door, stream));
        }
    });
    let connect = |soul: Id| {
        let socket = UnixStream::connect(&path).unwrap();
        socket
            .set_read_timeout(Some(Duration::from_secs(20)))
            .unwrap();
        Client(socket, soul, 0, Vec::new(), Vec::new())
    };
    let (speaker, listener) = (connect(w1()), connect(w2()));
    (
        Run {
            world: Some(world),
            store,
            initial,
            text,
            path,
        },
        speaker,
        listener,
    )
}

fn words(arg: &str, text: &str) -> BTreeMap<u64, Value> {
    BTreeMap::from([(
        1,
        Value::Array(vec![Value::Array(vec![
            Value::Bytes(arg.as_bytes().to_vec()),
            Value::Map(BTreeMap::from([(
                23,
                Value::Bytes(text.as_bytes().to_vec()),
            )])),
        ])]),
    )])
}

#[test]
fn i9130_a_television_follows_the_lecture_and_only_the_speaker_changes_what_both_show() {
    let (run, mut speaker, mut listener) = fixture();
    let slide = "Tides | Twice a day | Pulled by the moon";

    // The link the television follows by: one, for everyone, owned by the display, both its ends for everyone.
    let r = run.replay();
    let (ty, ends, owner, audience) = r.tree().link(follows_link()).expect("the follows link");
    assert_eq!(replica::world_model::plain(ty.as_str()), "eden:follows");
    assert_eq!(ends, [television(), lecture()]);
    assert_eq!(owner, replica::world_model::End::First);
    assert_eq!(
        audience,
        Audience::Everyone,
        "the public stream carries the link"
    );

    // The speaker shows a slide: one field written on the lecture, for everyone; nothing on the television.
    let receipt = speaker
        .act("eden:show_slide", Some(lecture()), words("slide", slide))
        .expect("the speaker shows a slide");
    assert!(!receipt.is_empty());
    assert_eq!(
        run.words(lecture(), LECTURE_SLIDE, w2()).as_deref(),
        Some(slide.as_bytes()),
        "the slide is the lecture's, read by anyone"
    );
    assert_eq!(
        run.written_for(lecture(), LECTURE_SLIDE),
        vec![Audience::Everyone],
        "written once, for everyone: the public stream carries the slide"
    );
    assert_eq!(
        run.field(television(), TELEVISION_SLIDE),
        None,
        "nothing is copied to the display"
    );

    // A listener changes it neither at the lecture nor through the television, each refused by name.
    assert_eq!(
        listener.act(
            "eden:show_slide",
            Some(lecture()),
            words("slide", "Not the speaker's")
        ),
        Err("not-permitted".into()),
        "only the speaker shows a slide"
    );
    assert_eq!(
        listener.act("eden:clear_slide", Some(lecture()), BTreeMap::new()),
        Err("not-permitted".into())
    );
    let through = listener.act(
        "eden:show_slide",
        Some(television()),
        words("slide", "Not the speaker's"),
    );
    println!("#9130 show_slide at the television: {through:?}");
    assert_eq!(
        through,
        Err("form-unknown".into()),
        "a display has no form that writes its source"
    );
    // Its own words are not written while it follows, by anyone: a viewer the source is hidden from sees it off.
    for client in [&mut listener, &mut speaker] {
        assert_eq!(
            client.act(
                "eden:show",
                Some(television()),
                words("words", "Soup at noon")
            ),
            Err("already_linked".into()),
            "its own show is refused while it follows"
        );
    }
    assert_eq!(run.field(television(), TELEVISION_SLIDE), None);
    assert_eq!(
        run.words(lecture(), LECTURE_SLIDE, w2()).as_deref(),
        Some(slide.as_bytes()),
        "the refusals changed nothing"
    );

    // The speaker clears it: the one field both faces show is empty.
    speaker
        .act("eden:clear_slide", Some(lecture()), BTreeMap::new())
        .expect("the speaker clears the screen");
    assert_eq!(run.words(lecture(), LECTURE_SLIDE, w2()), None);
    assert_eq!(run.written_for(lecture(), LECTURE_SLIDE).len(), 2);
    println!(
        "#9130: the speaker's slide is one public field on the lecture and the television holds a public link to it; \
         a listener's show_slide is refused not-permitted at the lecture and {through:?} at the television, whose own \
         show is refused already_linked while it follows"
    );
}

/// #9129: a deck's text with how many slides it has, as `prepare_deck` takes them.
fn deck_of(text: &str, slides: u64) -> BTreeMap<u64, Value> {
    let mut p = words("deck", text);
    let Some(Value::Array(pairs)) = p.get_mut(&1) else {
        unreachable!()
    };
    pairs.push(Value::Array(vec![
        Value::Bytes(b"slides".to_vec()),
        Value::Uint(slides),
    ]));
    p
}

/// #9129: a deck of slides prepared ahead. The speaker prepares four slides at once; `next_slide` and
/// `previous_slide` move the one count every face reads (the lecture's own, and the television's through its link:
/// the page picks the slide, `apps/web/src/v2-engine/creator-kinds.test.ts`). Nothing is copied to the television.
/// A listener's `next_slide` is refused by name, and the last slide says that it is the last.
/// `cargo test -p worldd --test acts i9129 -- --nocapture`.
#[test]
fn i9129_the_speaker_prepares_a_deck_and_turns_its_slides_and_the_last_says_so() {
    /// The lecture's `shown` and `slides_left` (its entry's state).
    const SHOWN: u64 = 35;
    const LEFT: u64 = 36;
    let (run, mut speaker, mut listener) = fixture();
    let deck = "Tides | Twice a day | --- | Springs | picture: colour_study | --- | Neaps | --- | Questions";
    let count = |n: u64| run.field(lecture(), n);

    assert_eq!(
        speaker.act("eden:next_slide", Some(lecture()), BTreeMap::new()),
        Err("field_differs".into()),
        "no deck is prepared yet"
    );
    let none = speaker.detail();
    println!("#9129 next_slide with no deck: {none:?}");
    assert!(none.is_some_and(|d| d.contains("No deck is prepared")));

    speaker
        .act("eden:prepare_deck", Some(lecture()), deck_of(deck, 4))
        .expect("the speaker prepares a deck of four slides");
    assert_eq!(
        run.words(lecture(), LECTURE_SLIDE, w2()).as_deref(),
        Some(deck.as_bytes()),
        "the deck is the lecture's one text, read by anyone"
    );
    assert_eq!(
        count(SHOWN),
        Some(Value::Uint(1)),
        "the first slide is shown"
    );
    assert_eq!(count(LEFT), Some(Value::Uint(4)));

    // A listener turns nothing, by name.
    for verb in ["eden:next_slide", "eden:previous_slide", "eden:clear_deck"] {
        assert_eq!(
            listener.act(verb, Some(lecture()), BTreeMap::new()),
            Err("not-permitted".into()),
            "{verb} is the speaker's"
        );
    }
    assert_eq!(
        listener.act("eden:prepare_deck", Some(lecture()), deck_of("Mine", 1)),
        Err("not-permitted".into())
    );
    // While the speaker is at the lectern the screen is not a bystander's to clear either, and the answer says why.
    assert_eq!(
        listener.act("eden:clear_left_screen", Some(lecture()), BTreeMap::new()),
        Err("already_linked".into())
    );
    let theirs = listener.detail();
    println!("#9129 a listener's clear_left_screen: {theirs:?}");
    assert!(theirs.is_some_and(|d| d.contains("The speaker is at the lectern")));
    assert_eq!(
        count(SHOWN),
        Some(Value::Uint(1)),
        "the refusals turned nothing"
    );

    // Next three times, previous once: slide 3 is shown, and every entry that says so is for everyone.
    for _ in 0..3 {
        speaker
            .act("eden:next_slide", Some(lecture()), BTreeMap::new())
            .expect("the next slide");
    }
    assert_eq!(count(SHOWN), Some(Value::Uint(4)));
    speaker
        .act("eden:previous_slide", Some(lecture()), BTreeMap::new())
        .expect("the slide before");
    assert_eq!(
        count(SHOWN),
        Some(Value::Uint(3)),
        "the stream shows slide 3"
    );
    assert_eq!(count(LEFT), Some(Value::Uint(2)));
    let told = run.written_for(lecture(), SHOWN);
    assert_eq!(told.len(), 5, "prepared, three next, one previous");
    assert!(
        told.iter().all(|a| *a == Audience::Everyone),
        "which slide is shown is written for everyone: {told:?}"
    );
    assert_eq!(
        run.field(television(), TELEVISION_SLIDE),
        None,
        "nothing is copied to the display that follows"
    );
    assert_eq!(
        run.written_for(lecture(), LECTURE_SLIDE).len(),
        1,
        "the deck's words were written once; turning a slide writes none"
    );

    // On to the last slide; the next one is refused, and the answer says that it was the last and what may follow.
    speaker
        .act("eden:next_slide", Some(lecture()), BTreeMap::new())
        .expect("the last slide");
    assert_eq!(
        speaker.act("eden:next_slide", Some(lecture()), BTreeMap::new()),
        Err("field_differs".into())
    );
    let last = speaker.detail();
    println!("#9129 next_slide on the last slide: {last:?}");
    assert!(
        last.as_deref()
            .is_some_and(|d| d.contains("That was the last slide") && d.contains("previous_slide")),
        "{last:?}"
    );
    assert_eq!(count(SHOWN), Some(Value::Uint(4)), "it stays on the last");

    // A count the deck cannot have is refused by name, and nothing changes.
    let many = speaker.act("eden:prepare_deck", Some(lecture()), deck_of(deck, 11));
    println!(
        "#9129 prepare_deck slides=11: {many:?} {:?}; left {:?}",
        speaker.detail(),
        count(LEFT)
    );
    assert_eq!(many, Err("out-of-range".into()), "a deck holds ten slides");
    assert_eq!(
        count(LEFT),
        Some(Value::Uint(1)),
        "the refusal changed nothing"
    );

    // Prepared again, the first slide has none before it; cleared, the count goes with the words.
    speaker
        .act("eden:prepare_deck", Some(lecture()), deck_of(deck, 4))
        .expect("the deck prepared again");
    assert_eq!(
        speaker.act("eden:previous_slide", Some(lecture()), BTreeMap::new()),
        Err("field_differs".into())
    );
    let first = speaker.detail();
    println!("#9129 previous_slide on the first slide: {first:?}");
    assert!(first.is_some_and(|d| d.contains("first slide")));
    speaker
        .act("eden:clear_deck", Some(lecture()), BTreeMap::new())
        .expect("the speaker clears the deck");
    assert_eq!(run.words(lecture(), LECTURE_SLIDE, w2()), None);
    assert_eq!(count(SHOWN), Some(Value::Uint(0)));
    assert_eq!(count(LEFT), Some(Value::Uint(0)));
}

/// Two listeners ask at one stand. The speaker answers each on the lecture
/// screen. Each asker reads the answer before marking their own question.
#[test]
fn i9221_two_listeners_read_two_answers_at_the_same_question_stand() {
    let (run, mut speaker, mut first) = fixture_with(true);
    let socket = UnixStream::connect(&run.path).unwrap();
    socket
        .set_read_timeout(Some(Duration::from_secs(20)))
        .unwrap();
    let mut second = Client(socket, third(), 0, Vec::new(), Vec::new());
    let arg = |key: &str, value| {
        BTreeMap::from([(
            1,
            Value::Array(vec![Value::Array(vec![
                Value::Bytes(key.as_bytes().to_vec()),
                value,
            ])]),
        )])
    };
    speaker
        .act(
            "eden:take_the_lectern",
            Some(lecture()),
            arg("place", Value::Uint(1)),
        )
        .expect("speaker at lectern");
    for (listener, slot) in [(&mut first, 1), (&mut second, 2)] {
        listener
            .act(
                "eden:attend",
                Some(lecture()),
                arg(
                    "seat",
                    Value::Array(vec![bench().to_value(), Value::Uint(slot)]),
                ),
            )
            .expect("listener attends");
    }
    let linked = |node, role: &str| {
        let r = run.replay();
        r.tree()
            .links_at(node)
            .iter()
            .filter(|l| r.tree().ty(l).as_str() == role)
            .map(|l| l.other)
            .collect::<Vec<_>>()
    };
    assert_eq!(linked(lecture(), "eden:speaker"), vec![w1()]);
    assert_eq!(
        linked(lecture(), "eden:listener")
            .into_iter()
            .collect::<BTreeSet<_>>(),
        BTreeSet::from([w2(), third()])
    );
    for (listener, question, answer) in [
        (&mut first, "What pulls the tides?", "The Moon and the Sun."),
        (
            &mut second,
            "What is a spring tide?",
            "A tide with a larger range.",
        ),
    ] {
        listener
            .act(
                "eden:post_question",
                Some(stand()),
                words("words", question),
            )
            .expect("post");
        assert_eq!(linked(stand(), "eden:asker"), vec![listener.1]);
        assert_eq!(
            run.words(stand(), 28, w1()).as_deref(),
            Some(question.as_bytes())
        );
        assert_eq!(run.field(stand(), 29), Some(Value::Uint(1)));
        assert_eq!(run.field(stand(), 30), Some(Value::Uint(0)));
        speaker
            .act("eden:show_slide", Some(lecture()), words("slide", answer))
            .expect("answer");
        assert_eq!(
            run.words(lecture(), LECTURE_SLIDE, listener.1).as_deref(),
            Some(answer.as_bytes())
        );
        listener
            .act("eden:mark_answered", Some(stand()), BTreeMap::new())
            .expect("asker marks");
        assert!(linked(stand(), "eden:asker").is_empty());
        assert_eq!(run.field(stand(), 29), Some(Value::Uint(1)));
        assert_eq!(run.field(stand(), 30), Some(Value::Uint(1)));
        for reader in [w1(), w2(), third()] {
            assert_eq!(
                run.words(stand(), 28, reader).as_deref(),
                Some(question.as_bytes())
            );
            assert_eq!(
                run.words(lecture(), LECTURE_SLIDE, reader).as_deref(),
                Some(answer.as_bytes())
            );
        }
        println!(
            "#9221 stand {} listener {} asked {question} speaker {} answered {answer} marked",
            stand().counter(),
            listener.1.counter(),
            w1().counter()
        );
    }
}
