use super::*;

/// #8935: the hands a kind takes from its entry follow the entry each time the entries are read. A kind its entry
/// first says two-handed, then one-handed, then says nothing of, says 2, 1, then none; a kind whose own line says
/// its hands keeps them whatever its entry says.
#[test]
fn i8935_a_changed_entry_is_followed() {
    let mut kinds = replica::world_model::parse_kinds(
        "{1: \"test:plank\", 2: \"thing\"}\n{1: \"test:mug\", 2: \"thing\", 18: {1: \"one_hand\"}}",
    )
    .expect("the kinds");
    let entries = |how: &str| {
        let motion = |h: &str| match h {
            "" => String::new(),
            h => format!(r#", "motion": {{"how": "{h}"}}"#),
        };
        replica::rules::json::parse(&format!(
            r#"{{"test:plank": {{"kind": "test:plank"{}}}, "test:mug": {{"kind": "test:mug"{}}}}}"#,
            motion(how),
            motion(if how.is_empty() { "two_hands" } else { how }),
        ))
        .expect("the entries")
    };
    let named = |kinds: &BTreeMap<String, replica::world_model::Kind>, p: &str| {
        kinds
            .keys()
            .find(|n| plain(n) == p)
            .expect("the kind")
            .clone()
    };
    let (plank, mug) = (named(&kinds, "test:plank"), named(&kinds, "test:mug"));
    let mut filled = BTreeSet::new();
    for (how, want) in [
        ("two_hands", Some(2)),
        ("one_hand", Some(1)),
        ("", None),
        ("two_hands", Some(2)),
    ] {
        held_in_hands(&mut kinds, &entries(how), &mut filled);
        println!(
            "#8935 entry {how:?}: the plank takes {:?}",
            kinds[&plank].hands
        );
        assert_eq!(kinds[&plank].hands, want, "the plank's entry says {how:?}");
        assert_eq!(
            kinds[&mug].hands,
            Some(1),
            "the mug's own line says one hand"
        );
    }
}
