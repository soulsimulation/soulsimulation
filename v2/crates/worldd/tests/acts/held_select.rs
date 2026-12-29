//! #7638: a thing argument left out whose selector takes what the actor holds (`in: held`), with no kind or with a
//! list of kinds, is bound through the served act path: a Soul holding the vessel stows it without naming it, and one
//! holding nothing is refused `thing.none-selected`, never `arg-missing`.
//!
//! #8185: that refusal says what the selector looked for and where, and the next step: never the argument's name
//! alone.
use super::*;

/// The step of field 10 to look for a thing of `kinds` first (#10067).
fn look_for(kinds: &[&str], set: &str) -> Option<Value> {
    let kinds = kinds.iter().map(|k| Value::Text(name(k))).collect();
    let step = [(5, Value::Array(kinds)), (6, Value::Text(name(set)))];
    Some(Value::Map(step.into()))
}

fn stows(form: &str, tag: &str, said: &str, step: Option<Value>) {
    let (run, mut a, _) = serve(tag);
    let empty = a.act(form, Some(rack()), BTreeMap::new());
    println!("#7638 {form} holding nothing: {empty:?} {:?}", a.detail());
    assert_eq!(
        empty,
        Err("thing.none-selected".to_owned()),
        "{form}: nothing held to stow"
    );
    assert_eq!(
        a.detail().as_deref(),
        Some(said),
        "{form}: what it looked for, where, and what next"
    );
    assert_eq!(a.next(), step, "{form}: as a fact, where it names a kind");
    a.act("test:take", Some(vessel()), BTreeMap::new())
        .expect("a takes the vessel");
    let stowed = a.act(form, Some(rack()), BTreeMap::new());
    println!("#7638 {form}: {stowed:?} {:?}", a.detail());
    stowed.expect("the vessel it holds is stowed");
    assert_eq!(
        parent(&run.replay(), vessel()),
        (Some(rack()), Some(1)),
        "{form}: in the rack's slot"
    );
    run.stop();
}

#[test]
fn i7638_what_the_actor_holds_is_stowed_without_naming_it() {
    stows(
        "test:stow",
        "i7638a",
        "item: nothing in hand; next: take something first",
        None,
    );
}

#[test]
fn i7638_what_the_actor_holds_of_a_list_of_kinds_is_stowed_without_naming_it() {
    stows(
        "test:stow_listed",
        "i7638b",
        "item: no test:none or test:vessel in hand; next: take one first",
        look_for(&["test:none", "test:vessel"], "held"),
    );
}

/// #8185, the postbox's `post` with no letter in hand or near: refused naming the letter's kind. #8122: this world has
/// no letter out anywhere, so the words say that, and never the step that cannot be done ("stand within 20 m of one").
#[test]
fn i8185_a_post_with_no_letter_names_the_letter_kind_and_in_hand() {
    let (run, mut a, _) = serve("i8185");
    let posted = a.act("test:post", Some(rack()), BTreeMap::new());
    println!("#8185 post with no letter: {posted:?} {:?}", a.detail());
    assert_eq!(posted, Err("thing.none-selected".to_owned()));
    assert_eq!(
        a.detail().as_deref(),
        Some(
            "letter: no test:letter is out anywhere in this world now, so walking finds none; next: choose another act"
        )
    );
    run.stop();
}

/// #8122: a thing near across the ground but on another floor is passed over, as before, and the words say that and where
/// it is, never that none is near. A letter on a floor of its own 4 m up and 3 m along from the walker, who posts at the
/// box on the ground. The same letter shown to another Soul alone changes no word, nor does one everyone may see on a
/// floor shown to that Soul alone.
#[test]
fn i8122_one_on_another_floor_is_said_to_be_there() {
    let said = |tag: &str, of_floor: Audience, audience: Audience| {
        let up = Vec3::new(at1().x + 3_000_000, 4_000_000, at1().z);
        let mut floor = create(id(8123), RACK, ground(), up);
        let mut letter = create(id(8122), CAN, id(8123), Vec3::ZERO);
        if let Change::Create {
            audience: a,
            fields,
            ..
        } = &mut floor.1
        {
            *a = of_floor;
            let none = Value::Array(Vec::new());
            fields.insert(sim::ground::scene::F_SURFACES, none);
        }
        if let Change::Create {
            audience: a,
            fields,
            ..
        } = &mut letter.1
        {
            *a = audience;
            fields.insert(import_eden::F_ENTRY, Value::Text(name("test:letter")));
        }
        let mut all = built();
        all.extend([floor, letter]);
        let (run, mut a, _) = serve_made(tag, world_of(zone_place(), all));
        let posted = a.act("test:post", Some(rack()), BTreeMap::new());
        let words = a.detail();
        println!("#8122 post, {audience:?} on a floor for {of_floor:?}: {posted:?} {words:?}");
        run.stop();
        assert_eq!(posted, Err("thing.none-selected".to_owned()));
        words.expect("words")
    };
    let it = replica::world_model::show(id(8122));
    assert_eq!(
        said("i8122fe", Audience::Everyone, Audience::Everyone),
        format!(
            "letter: no test:letter in hand or within 20 m on this floor or ground; the nearest, {it}, is 5 m away but \
             not on it; next: bring it here, then ask again"
        )
    );
    for (tag, of_floor, audience) in [
        ("i8122fp", Audience::Everyone, Audience::Of(w2())),
        ("i8122ff", Audience::Of(w2()), Audience::Everyone),
    ] {
        assert_eq!(
            said(tag, of_floor, audience),
            "letter: no test:letter is out anywhere in this world now, so walking finds none; next: choose another act",
            "{tag}"
        );
    }
}

/// #8122 (review): a refusal's words never turn on a thing the asker may not see. One letter private to the second
/// walker's Soul and none anyone may see: the first walker is told what it is told in a world with no letter at all
/// ([`i8185_a_post_with_no_letter_names_the_letter_kind_and_in_hand`]). The same letter seen by everyone, 30 m off, is
/// one to go and stand near.
///
/// #10067: nor does the step told as a fact: with a private one near, or beside one everyone may see, it is what it is
/// without it, and it names the kind alone.
#[test]
fn i8122_a_private_thing_of_the_kind_changes_no_word() {
    let said = |tag: &str, letters: &[(i64, Audience)]| {
        let mut all = built();
        for (n, (off, audience)) in (8122..).zip(letters) {
            let at = Vec3::new(at1().x + off * 1_000_000, 0, at1().z);
            let mut letter = create(id(n), CAN, ground(), at);
            if let Change::Create {
                audience: a,
                fields,
                ..
            } = &mut letter.1
            {
                *a = *audience;
                fields.insert(import_eden::F_ENTRY, Value::Text(name("test:letter")));
            }
            all.push(letter);
        }
        let (run, mut a, _) = serve_made(tag, world_of(zone_place(), all));
        let posted = a.act("test:post", Some(rack()), BTreeMap::new());
        let words = a.detail();
        let step = a.next();
        println!("#8122 post, letters {letters:?} m off: {posted:?} {words:?} {step:?}");
        run.stop();
        assert_eq!(posted, Err("thing.none-selected".to_owned()));
        (words.expect("words"), step)
    };
    let (mine, all) = (Audience::Of(w2()), Audience::Everyone);
    let none = "letter: no test:letter is out anywhere in this world now, so walking finds none; next: choose another act";
    for (tag, letters) in [("i8122pv", [(30, mine)]), ("i8122pn", [(2, mine)])] {
        assert_eq!(said(tag, &letters), (none.to_owned(), None), "{tag}");
    }
    let one = "letter: no test:letter in hand or within 20 m; next: take one, or stand within 20 m of one";
    let near = (one.to_owned(), look_for(&["test:letter"], "here"));
    assert_eq!(said("i8122pb", &[(30, all)]), near);
    assert_eq!(said("i8122pp", &[(30, all), (2, mine)]), near);
}

/// #11257: a form that uses up one kind of thing from the hand takes no other for it. A held thing of another kind,
/// named, is refused and stays in the hand, also with one of the right kind in the other; that one is taken when named.
#[test]
fn i11257_a_held_thing_of_another_kind_is_refused_and_stays_in_the_hand() {
    let letter = id(11257);
    let mut made = create(letter, CAN, ground(), at1());
    if let Change::Create { pose, fields, .. } = &mut made.1 {
        pose.position.x -= 300_000;
        fields.insert(import_eden::F_ENTRY, Value::Text(name("test:letter")));
    }
    let mut all = built();
    all.push(made);
    let (run, mut a, _) = serve_made("i11257", world_of(zone_place(), all.clone()));
    let now = |run: &Run| run.replay_on(world_of(zone_place(), all.clone()));
    let named = |thing: Id| {
        let pair = vec![Value::Bytes(b"letter".to_vec()), thing.to_value()];
        p(&[(1, Value::Array(vec![Value::Array(pair)]))])
    };
    a.act("test:take", Some(vessel()), BTreeMap::new())
        .expect("a takes the vessel");
    let held = parent(&now(&run), vessel());
    assert_eq!(held.0, Some(w1()), "in a's hand");
    let no = format!(
        "letter: {} is no test:letter; next: name one that is, or none, and one is chosen",
        replica::world_model::show(vessel())
    );
    for with_letter in [false, true] {
        if with_letter {
            a.act("test:take", Some(letter), BTreeMap::new())
                .expect("a takes the letter in the other hand");
        }
        let given = a.act("test:hand_in", Some(rack()), named(vessel()));
        println!(
            "#11257 the vessel handed in as a letter: {given:?} {:?}",
            a.detail()
        );
        assert_eq!(given, Err("thing.none-selected".to_owned()));
        assert_eq!(a.detail().as_deref(), Some(no.as_str()));
        assert_eq!(parent(&now(&run), vessel()), held, "still in that hand");
    }
    a.act("test:hand_in", Some(rack()), named(letter))
        .expect("the letter is taken");
    let after = now(&run);
    assert!(
        after.tree().handle(letter).is_none(),
        "the letter is used up"
    );
    assert_eq!(parent(&after, vessel()), held, "the vessel is kept");
    run.stop();
}
