//! #7638: a thing argument left out whose selector takes what the actor holds (`in: held`), with no kind or with a
//! list of kinds, is bound through the served act path: a Soul holding the vessel stows it without naming it, and one
//! holding nothing is refused `thing.none-selected`, never `arg-missing`.
//!
//! #8185: that refusal says what the selector looked for and where, and the next step: never the argument's name
//! alone.
use super::*;

fn stows(form: &str, tag: &str, said: &str) {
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
    );
}

#[test]
fn i7638_what_the_actor_holds_of_a_list_of_kinds_is_stowed_without_naming_it() {
    stows(
        "test:stow_listed",
        "i7638b",
        "item: no test:none or test:vessel in hand; next: take one first",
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

/// #8122 (review): a refusal's words never turn on a thing the asker may not see. One letter private to the second
/// walker's Soul and none anyone may see: the first walker is told what it is told in a world with no letter at all
/// ([`i8185_a_post_with_no_letter_names_the_letter_kind_and_in_hand`]). The same letter seen by everyone, 30 m off, is
/// one to go and stand near.
#[test]
fn i8122_a_private_thing_of_the_kind_changes_no_word() {
    let said = |tag: &str, audience: Audience| {
        let mut letter = create(
            id(8122),
            CAN,
            ground(),
            Vec3::new(at1().x + 30_000_000, 0, at1().z),
        );
        if let Change::Create {
            audience: a,
            fields,
            ..
        } = &mut letter.1
        {
            *a = audience;
            fields.insert(import_eden::F_ENTRY, Value::Text("test:letter".to_owned()));
        }
        let mut all = built();
        all.push(letter);
        let (run, mut a, _) = serve_made(tag, world_of(zone_place(), all));
        let posted = a.act("test:post", Some(rack()), BTreeMap::new());
        let words = a.detail();
        println!("#8122 post, a letter 30 m off for {audience:?}: {posted:?} {words:?}");
        run.stop();
        assert_eq!(posted, Err("thing.none-selected".to_owned()));
        words.expect("words")
    };
    assert_eq!(
        said("i8122pv", Audience::Of(w2())),
        "letter: no test:letter is out anywhere in this world now, so walking finds none; next: choose another act"
    );
    assert_eq!(
        said("i8122pb", Audience::Everyone),
        "letter: no test:letter in hand or within 20 m; next: take one, or stand within 20 m of one"
    );
}
