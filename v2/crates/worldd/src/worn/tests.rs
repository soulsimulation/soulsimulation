//! What a Soul wore, kept and read again (#11034): the record, the order of what a body is born in, and whose it is.

use super::*;
use replica::ids::Minter;
use sim::log::Mem;

const WORLD: Scope = Scope([0x3c; 16]);
const SOULS: Scope = Scope([0x5b; 16]);
const HELD: &str = "1111111111111111111111111111111111111111111111111111111111111111";
const BIG: &str = "2222222222222222222222222222222222222222222222222222222222222222";
const LEFT_IN: &[u8] = br##"{"hair":"bob","height":1.5}"##;
const PAIRED: &[u8] = br##"{"hair":"crop","height":1.9}"##;

fn soul(n: u64) -> Id {
    Id::new(SOULS, n).unwrap()
}

/// The store on `disks`, as a start opens it.
fn store(disks: &(Mem, Mem)) -> Arc<Store> {
    let minter = Minter::new(crate::words::scope(WORLD));
    Arc::new(Store::open_mem(disks.0.clone(), disks.1.clone(), minter).unwrap())
}

fn wearing(presets: &[(&str, &str, &str)]) -> Wearing {
    let rows: Vec<String> = (presets.iter())
        .map(|(name, hash, size)| {
            format!(r#"{{"preset": "{name}", "hash": "{hash}", "size": "{size}", "height": 1200}}"#)
        })
        .collect();
    Wearing {
        catalogue: Catalogue::read(&format!(
            r#"{{"format": "souls/bodies/1", "bodies": [{}]}}"#,
            rows.join(", ")
        ))
        .unwrap(),
        born: BTreeMap::new(),
        looks: BTreeMap::new(),
    }
}

fn body(hex: &str, name: &str) -> Wears {
    Wears::Body {
        hash: skills::wear::hash_of(hex).unwrap(),
        name: name.to_owned(),
    }
}

fn look(params: &[u8]) -> Option<Wears> {
    Some(Wears::Look(params.to_vec()))
}

/// Whether `bytes` holds `part`.
fn holds(bytes: &[u8], part: &[u8]) -> bool {
    bytes.windows(part.len()).any(|w| w == part)
}

const STANDARD_ONLY: &dyn Fn(Build) -> bool = &|b| b.size == DEFAULT.size;
const ANY: &dyn Fn(Build) -> bool = &|_| true;

fn known<'a>(
    join: Option<&'a BTreeMap<u64, Value>>,
    paired: Option<&'a Vec<u8>>,
    wearing: Option<&'a Wearing>,
) -> Known<'a> {
    Known {
        join,
        paired,
        wearing,
        fits: ANY,
    }
}

#[test]
fn a_new_start_reads_what_each_soul_left_in_and_nobody_elses() {
    let disks = (Mem::default(), Mem::default());
    let text = store(&disks);
    let mut w = Wardrobe::open(&text, WORLD);
    let join = BTreeMap::new();
    let dress = |w: &Wardrobe, n| w.dress(soul(n), &known(Some(&join), None, None));
    w.keep(&text, soul(1), look(PAIRED), None);
    w.keep(&text, soul(1), look(LEFT_IN), None);
    let written = text.marks().0;
    w.keep(&text, soul(1), look(LEFT_IN), None);
    assert_eq!(
        text.marks().0,
        written,
        "the same again is not written again"
    );
    // Words of the world itself, the Soul's own too, are never taken for a record.
    text.write(b"good morning", Audience::Of(soul(2)), soul(2))
        .unwrap();
    text.wait(text.marks().0).unwrap();
    drop(text);
    let text = store(&disks);
    let w = Wardrobe::open(&text, WORLD);
    assert_eq!(dress(&w, 1).wears, look(LEFT_IN), "the newest");
    assert_eq!(dress(&w, 1).build.height_mm, 1_500);
    // (2) of the coordinator's three: another Soul, of the same owner or not, gets nothing of it.
    assert_eq!(dress(&w, 2).wears, None);
    assert_eq!(dress(&w, 2).build, DEFAULT);
    // Nor does a reader who is not that Soul read the record.
    let (reference, author, _) = text.under(scope(WORLD))[0];
    assert_eq!(author, soul(1));
    assert_eq!(
        text.read(reference, &[soul(2)]).unwrap_err().name,
        "not-entitled"
    );
    // A world of another lineage, as every fork is, finds none, were the store's own files beside it.
    let other = Wardrobe::open(&text, Scope([0x3d; 16]));
    assert_eq!(dress(&other, 1).wears, None);
}

#[test]
fn one_retired_for_good_leaves_no_byte_of_it() {
    let disks = (Mem::default(), Mem::default());
    let text = store(&disks);
    let mut w = Wardrobe::open(&text, WORLD);
    w.keep(&text, soul(1), look(PAIRED), None);
    w.keep(&text, soul(1), look(LEFT_IN), None);
    w.keep(&text, soul(2), Some(body(HELD, "sprite")), None);
    w.forget(&text, &[soul(1), soul(3)], 7);
    let bytes = || disks.0.0.lock().unwrap().bytes.clone();
    for _ in 0..400 {
        let erased = text
            .under(scope(WORLD))
            .into_iter()
            .filter(|r| r.2.is_some());
        if erased.count() == 2 && !holds(&bytes(), LEFT_IN) {
            break;
        }
        std::thread::sleep(std::time::Duration::from_millis(5));
    }
    assert!(!holds(&bytes(), LEFT_IN) && !holds(&bytes(), PAIRED));
    assert!(holds(&bytes(), b"sprite"), "the other Soul's stays");
    let known = known(None, None, None);
    assert_eq!(w.dress(soul(1), &known).wears, None);
    let again = Wardrobe::open(&store(&disks), WORLD);
    assert_eq!(again.dress(soul(1), &known).wears, None);
    assert_eq!(again.of.len(), 1);
}

/// Hidden is not erased: retiring its Soul erases it, also at a later start, and one that is erased already is let be.
#[test]
fn one_retired_after_its_record_was_hidden_leaves_no_byte_of_it() {
    let disks = (Mem::default(), Mem::default());
    let text = store(&disks);
    let mut w = Wardrobe::open(&text, WORLD);
    w.keep(&text, soul(1), look(PAIRED), None);
    w.keep(&text, soul(1), look(LEFT_IN), None);
    text.wait(text.marks().0).unwrap();
    let all: Vec<Id> = (text.under(scope(WORLD)).iter()).map(|r| r.0).collect();
    text.remove_all(&all[..1], soul(9), 5, Grade::Erased)
        .unwrap();
    text.remove_all(&all[1..], soul(9), 6, Grade::Hidden)
        .unwrap();
    drop(text);
    let text = store(&disks);
    let bytes = || disks.0.0.lock().unwrap().bytes.clone();
    let mut w = Wardrobe::open(&text, WORLD);
    assert!(holds(&bytes(), LEFT_IN), "hidden, and there");
    assert_eq!(w.dress(soul(1), &known(None, None, None)).wears, None);
    w.forget(&text, &[soul(1)], 7);
    for _ in 0..400 {
        if !holds(&bytes(), LEFT_IN) {
            break;
        }
        std::thread::sleep(std::time::Duration::from_millis(5));
    }
    assert!(!holds(&bytes(), LEFT_IN));
    assert!(Wardrobe::open(&store(&disks), WORLD).of.is_empty());
}

/// No room for what it wears, wherever it came from: it is tried once more in the usual size with its look, and told.
#[test]
fn what_a_soul_wears_never_keeps_it_out() {
    let text = store(&(Mem::default(), Mem::default()));
    let mut w = Wardrobe::open(&text, WORLD);
    let mut world = wearing(&[("floater", BIG, "large")]);
    let big = skills::wear::hash_of(BIG).unwrap();
    world.born.insert(soul(3), big);
    let paired = PAIRED.to_vec();
    let named = BTreeMap::from([(JOIN_BODY, Value::Bytes(big.to_vec()))]);
    let plain = BTreeMap::new();
    w.keep(&text, soul(1), Some(body(BIG, "floater")), Some(&paired));
    w.keep(&text, soul(4), Some(body(BIG, "")), None);
    w.keep(&text, soul(5), look(LEFT_IN), None);
    let (crop, bob) = (br#"{"hair":"crop"}"#, br#"{"hair":"bob"}"#);
    for (n, join, paired, own, then, words) in [
        (
            1,
            &plain,
            Some(&paired),
            Some(body(BIG, "floater")),
            look(crop),
            "the body floater",
        ),
        (
            2,
            &plain,
            Some(&paired),
            look(PAIRED),
            look(crop),
            "your look at its own height",
        ),
        (
            2,
            &named,
            None,
            Some(body(BIG, "floater")),
            None,
            "in the usual body",
        ),
        (
            3,
            &plain,
            None,
            Some(body(BIG, "floater")),
            None,
            "in the usual body",
        ),
        (
            4,
            &plain,
            None,
            Some(body(BIG, "")),
            None,
            "no room for a body where",
        ),
        (
            5,
            &plain,
            None,
            look(LEFT_IN),
            look(bob),
            "with your look in the usual size",
        ),
    ] {
        let known = known(Some(join), paired, Some(&world));
        let first = w.dress(soul(n), &known);
        assert_eq!((&first.wears, &first.gone), (&own, &None), "{n}");
        assert!(w.no_room(soul(n), &first), "{n}");
        let again = w.dress(soul(n), &known);
        assert_eq!((&again.wears, again.build), (&then, DEFAULT), "{n}");
        let said = again.gone.clone().expect("said");
        assert!(said.contains(words) && said.contains("; next: "), "{said}");
        // The recorded join alone births the same, also where it or the world has a body for the Soul.
        let mut join = join.clone();
        join.extend(recorded(soul(n), &again, Some(&world)));
        let alone = Wardrobe::open(&store(&(Mem::default(), Mem::default())), WORLD);
        let it = Known {
            join: Some(&join),
            paired: None,
            ..known
        };
        assert_eq!(alone.dress(soul(n), &it).wears, then, "{n}");
        assert!(!w.no_room(soul(n), &again), "tried once more, not for ever");
        w.answered(soul(n));
        assert_eq!(w.dress(soul(n), &known), first, "asked anew the next time");
    }
    // One of the usual build is refused as ever where nobody finds room.
    let new = w.dress(soul(6), &known(Some(&plain), None, Some(&world)));
    assert!(!w.no_room(soul(6), &new));
}

#[test]
fn what_goes_first_at_a_birth() {
    let text = store(&(Mem::default(), Mem::default()));
    let mut w = Wardrobe::open(&text, WORLD);
    let (paired, newer) = (PAIRED.to_vec(), br#"{"hair":"long"}"#.to_vec());
    let sent = br#"{"hair":"mohawk"}"#.to_vec();
    let (plain, with_look) = (
        BTreeMap::new(),
        BTreeMap::from([(JOIN_LOOK, Value::Bytes(sent.clone()))]),
    );
    let mut world = wearing(&[("sprite", HELD, "small")]);
    // One that never left is born as ever: the paired look, else the join's own, else births.json's.
    world.looks.insert(soul(1), newer.clone());
    let at =
        |w: &Wardrobe, join, paired, world| w.dress(soul(1), &known(join, paired, world)).wears;
    assert_eq!(
        at(&w, Some(&plain), Some(&paired), Some(&world)),
        look(PAIRED)
    );
    assert_eq!(
        at(&w, Some(&with_look), Some(&paired), Some(&world)),
        look(PAIRED)
    );
    assert_eq!(at(&w, Some(&with_look), None, Some(&world)), look(&sent));
    assert_eq!(at(&w, Some(&plain), None, Some(&world)), look(&newer));
    assert_eq!(
        at(&w, None, Some(&paired), Some(&world)),
        look(&newer),
        "no join: the paired one comes after"
    );
    assert_eq!(at(&w, Some(&plain), None, None), None);
    // One that left comes back in what it left in, paired with that same look or no more.
    w.keep(&text, soul(1), look(LEFT_IN), Some(&paired));
    assert_eq!(
        at(&w, Some(&plain), Some(&paired), Some(&world)),
        look(LEFT_IN)
    );
    assert_eq!(at(&w, Some(&plain), None, Some(&world)), look(LEFT_IN));
    assert_eq!(
        at(&w, None, Some(&paired), Some(&world)),
        look(LEFT_IN),
        "also by another first act"
    );
    // Its owner's newer choice goes first, and so does what the join carries.
    assert_eq!(
        at(&w, Some(&plain), Some(&newer), Some(&world)),
        look(&newer)
    );
    assert_eq!(at(&w, Some(&with_look), None, Some(&world)), look(&sent));
    let held = skills::wear::hash_of(HELD).unwrap();
    let with_body = BTreeMap::from([
        (JOIN_BODY, Value::Bytes(held.to_vec())),
        (JOIN_LOOK, Value::Bytes(sent)),
    ]);
    assert_eq!(
        at(&w, Some(&with_body), Some(&newer), Some(&world)),
        Some(body(HELD, "sprite"))
    );
}

#[test]
fn one_whose_look_was_taken_back_is_a_new_soul_again() {
    let disks = (Mem::default(), Mem::default());
    let text = store(&disks);
    let mut w = Wardrobe::open(&text, WORLD);
    w.keep(&text, soul(1), None, None);
    assert_eq!(text.marks().0, 0, "one that wore nothing has none");
    w.keep(&text, soul(1), look(LEFT_IN), None);
    w.keep(&text, soul(1), None, None);
    text.wait(text.marks().0).unwrap();
    let again = Wardrobe::open(&store(&disks), WORLD);
    for w in [&w, &again] {
        assert_eq!(w.dress(soul(1), &known(None, None, None)).wears, None);
    }
}

#[test]
fn a_recorded_join_says_a_look_worn_in_place_of_the_worlds_own_body_for_a_soul() {
    let text = store(&(Mem::default(), Mem::default()));
    let mut w = Wardrobe::open(&text, WORLD);
    let mut world = wearing(&[("sprite", HELD, "small")]);
    let held = skills::wear::hash_of(HELD).unwrap();
    world.born.insert(soul(1), held);
    let plain = BTreeMap::new();
    let dress = |w: &Wardrobe, join| w.dress(soul(1), &known(Some(join), None, Some(&world)));
    let empty = Wardrobe::open(&text, WORLD);
    assert_eq!(dress(&empty, &plain).wears, Some(body(HELD, "sprite")));
    w.keep(&text, soul(1), look(LEFT_IN), None);
    let now = dress(&w, &plain);
    assert_eq!(now.wears, look(LEFT_IN));
    let carried = BTreeMap::from_iter(recorded(soul(1), &now, Some(&world)));
    assert_eq!(dress(&empty, &carried).wears, look(LEFT_IN), "no record");
}

#[test]
fn a_body_the_world_no_longer_has_is_said() {
    let text = store(&(Mem::default(), Mem::default()));
    let mut w = Wardrobe::open(&text, WORLD);
    let (had, lost) = (
        wearing(&[("sprite", HELD, "small"), ("floater", BIG, "large")]),
        wearing(&[("sprite", HELD, "small")]),
    );
    let join = BTreeMap::new();
    w.keep(&text, soul(1), Some(body(BIG, "floater")), None);
    let there = w.dress(soul(1), &known(Some(&join), None, Some(&had)));
    assert_eq!(
        (there.wears, there.gone),
        (Some(body(BIG, "floater")), None)
    );
    assert_eq!(there.build, had.catalogue.find("floater").unwrap().build);
    let paired = PAIRED.to_vec();
    w.keep(&text, soul(1), Some(body(BIG, "floater")), Some(&paired));
    for (world, fits) in [(&lost, ANY), (&had, STANDARD_ONLY)] {
        let dress = w.dress(
            soul(1),
            &Known {
                fits,
                ..known(Some(&join), Some(&paired), Some(world))
            },
        );
        assert_eq!(dress.wears, look(PAIRED), "as a new Soul is born");
        assert_eq!(dress.build.height_mm, 1_900);
        let words = dress.gone.expect("said");
        assert!(
            words.contains("floater") && words.contains("; next: "),
            "{words}"
        );
    }
    w.keep(&text, soul(1), Some(body(BIG, "")), None);
    let words = w
        .dress(soul(1), &known(Some(&join), None, Some(&lost)))
        .gone;
    assert!(
        words.is_some_and(|w| w.starts_with("you left in a body, which is not among")),
        "a name the world never had"
    );
    // Asked for by a join itself, such a body is refused, as is anything that names none.
    let asked = |v: Value| {
        let join = BTreeMap::from([(JOIN_BODY, v)]);
        asked_body(&known(Some(&join), None, Some(&lost)))
    };
    let hash = |hex| skills::wear::hash_of(hex).unwrap();
    assert_eq!(
        asked(Value::Bytes(hash(HELD).to_vec())),
        Ok(Some(hash(HELD)))
    );
    assert_eq!(asked(Value::Bytes(hash(BIG).to_vec())), Err("body-unknown"));
    assert_eq!(asked(Value::Bytes(vec![1; 31])), Err("body-unknown"));
    assert_eq!(asked(Value::Uint(1)), Err("body-unknown"));
}

#[test]
fn a_record_reads_as_it_was_written_and_one_of_a_later_form_is_passed_over() {
    for kept in [
        Kept {
            wears: Some(body(HELD, "sprite")),
            paired: Some([7; 32]),
        },
        Kept {
            wears: look(LEFT_IN),
            paired: None,
        },
        Kept {
            wears: None,
            paired: None,
        },
    ] {
        assert_eq!(Kept::read(&kept.to_bytes()), Some(kept));
    }
    let later = encode(&Value::Map(BTreeMap::from([
        (1, Value::Uint(FORMAT + 1)),
        (4, Value::Bytes(LEFT_IN.to_vec())),
    ])))
    .unwrap();
    assert_eq!(Kept::read(&later), None);
    assert_eq!(Kept::read(b"good morning"), None);
    // Passed over at a birth, and still its Soul's: erased with the others when it is retired.
    let disks = (Mem::default(), Mem::default());
    let text = store(&disks);
    let first = Id::new(scope(WORLD), 0).unwrap();
    let at = text.write_under(first, &later, Audience::Of(soul(1)), soul(1));
    text.wait(at.unwrap()).unwrap();
    let mut w = Wardrobe::open(&text, WORLD);
    assert_eq!(w.dress(soul(1), &known(None, None, None)).wears, None);
    w.forget(&text, &[soul(1)], 7);
    for _ in 0..400 {
        if text.under(scope(WORLD)).iter().all(|r| r.2.is_some()) {
            break;
        }
        std::thread::sleep(std::time::Duration::from_millis(5));
    }
    assert!(text.under(scope(WORLD)).iter().all(|r| r.2.is_some()));
    assert!(Wardrobe::open(&store(&disks), WORLD).of.is_empty());
}
