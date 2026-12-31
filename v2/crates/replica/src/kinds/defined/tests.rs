use super::*;

fn solids(text: &str) -> Result<Value, Why> {
    own_solids(&json::parse(text).unwrap())
}

/// A creator's record with `solids_mm` as given, through [`read`].
fn record(solids_mm: &str) -> Result<Defined, Why> {
    let text = format!(
        r#"{{"format": "souls-entry/1", "kind": "yard:frame", "owner": "thing",
                "geometry": {{"bounds_mm": [1219, 2438, 76], "solids_mm": {solids_mm}}}}}"#
    );
    read(text.as_bytes(), &|_| false)
}

/// A creator's kind whose one form has `effects`, as sent.
fn sent_with(effects: &str) -> String {
    format!(
        r#"{{"format": "souls-entry/1", "kind": "yard:glow", "owner": "thing",
                "state": {{"lit": {{"n": 28, "type": "bool", "default": false, "audience": {{"rule": "everyone"}}}}}},
                "links": {{"holder": {{"n": 1, "from": "body", "most": 1, "audience": {{"rule": "everyone"}}}}}},
                "forms": {{"light": {{"who": "anyone", "starts": "act", "effects": [{effects}]}}}}}}"#
    )
}

/// A kind with a word in each place that holds a name or a value.
const BENCH: &str = r##"{"format": "souls-entry/1", "kind": "yard:bench", "owner": "thing",
      "state": {"on": {"n": 28, "type": "bool", "default": false, "audience": {"rule": "everyone"}},
        "way": {"n": 29, "type": "enum", "values": ["up", "low"], "default": "low", "audience": {"rule": "everyone"}},
        "over": {"n": 30, "type": "timed", "default": {"value": 0, "per_s": 0, "set_us": 0}, "audience": {"rule": "everyone"}},
        "rows": {"n": 31, "type": "list", "most": 4, "of": {"lane": {"type": "int"}}, "default": [], "audience": {"rule": "everyone"}},
        "note": {"n": 32, "type": "text", "default": "blank", "audience": {"rule": "everyone"}}},
      "links": {"holder": {"n": 1, "from": "body", "most": 1}},
      "points": {"front": {"role": "stand", "at_mm": [0, 0, 700]}},
      "slots": {"left": {"admits": "body", "posture": "sit", "at_mm": [0, 450, 0], "stand": "front"}},
      "children": {"mat": {"kind": "yard:mat", "most": 1}},
      "geometry": {"bounds_mm": [1200, 900, 1200],
        "parts": {"lid": {"field": "on", "axis": "x", "pivot_mm": [0, 0, 0], "turn_mdeg": {"true": 9000, "false": 0}}}},
      "forms": {"play": {"who": "anyone", "starts": "act", "steps": [{"step": "wait", "us": 1}],
        "needs": [{"need": "state", "field": "way", "not": "gone", "says": "busy"},
          {"need": "state", "field": "note", "is": "written"}],
        "takes": {"tune": {"type": "value", "of": ["waltz", "jig"], "default": "reel"},
          "times": {"type": "count", "default": 2}, "long": {"type": "duration", "default": 3},
          "which": {"type": "field", "of": ["on"], "default": "that"},
          "whom": {"type": "thing", "default": "me",
            "select": {"of": "things", "in": "here", "anchor": "me", "order": "nearest", "rank": 1}}}}},
      "text": {"busy": "It's busy; wait!"},
      "looks": {"shape": {"palette": {"oak": "#8c6849"}, "shapes": [{"kind": "box", "when": "@on=1&!@way"}]}}}"##;

/// Each name and each value of a new record is a plain word, whichever it is; the
/// refusal names the place, the sign and a word that would do. A record stored before is read as it was.
#[test]
fn a_name_or_value_that_is_no_plain_word_is_refused() {
    let asked = |sent: &str| read_new(sent.as_bytes(), &|_| false).map(|_| ());
    assert_eq!(asked(BENCH), Ok(()));
    // (what stands there, its place)
    for (word, at) in [
        (r#""over""#, "state"),
        (r#""lane""#, "state.rows.of"),
        (r#""blank""#, "state.note.default"),
        (r#""holder""#, "links"),
        (r#""front""#, "points"),
        (r#""left""#, "slots"),
        (r#""mat""#, "children"),
        (r#""lid""#, "geometry.parts"),
        (r#""jig""#, "forms.play.takes.tune.of.1"),
        (r#""reel""#, "forms.play.takes.tune.default"),
        (" 2}", "forms.play.takes.times.default"),
        (" 3}", "forms.play.takes.long.default"),
        (r#""that""#, "forms.play.takes.which.default"),
        (r#""default": "me""#, "forms.play.takes.whom.default"),
        (r#""gone""#, "forms.play.needs.0.not"),
        (r#""written""#, "forms.play.needs.1.is"),
        (r#""busy""#, "forms.play.needs.0.says"),
        (r#""oak""#, "looks.shape.palette"),
    ] {
        for (odd, sign, instead) in [
            ("a$b", '$', "a_b"),
            ("a`b", '`', "a_b"),
            ("a;b", ';', "a_b"),
            ("a'b", '\'', "a_b"),
            ("a’b", '’', "a_b"),
            ("a\\nb", '\n', "a_b"),
            ("-a", '-', "a"),
            ("a -b", '-', "a b"),
            ("#a", '#', "a"),
        ] {
            let there = match word {
                " 2}" | " 3}" => format!(" \"{odd}\"}}"),
                r#""default": "me""# => format!("\"default\": \"{odd}\""),
                _ => format!("\"{odd}\""),
            };
            let sent = BENCH.replace(word, &there);
            assert_ne!(sent, BENCH, "{word}");
            let (code, why) = asked(&sent).expect_err(&sent);
            assert_eq!(code, "kind.invalid", "{word} as {odd}: {why}");
            // Some are refused by the kind's loader already, which knows no such character there.
            if !why.contains("is not a name") {
                let has = format!("has {sign:?}, ");
                let ends = format!("; {instead:?} would do");
                assert!(
                    why.starts_with(&format!("{at}: ")),
                    "{word} as {odd}: {why}"
                );
                assert!(why.contains(&has) && why.ends_with(&ends), "{why}");
            }
            let kept = read(sent.as_bytes(), &|_| false);
            let old = kept.err().map(|(_, why)| why);
            let known = old.as_ref().is_none_or(|why| why.contains("is not a name"));
            assert!(known, "a stored one, {word} as {odd}: {old:?}");
        }
    }
}

/// What creators write today stays right: names in any spelling, a space, nothing at all,
/// and in a kit as the client sends it its tags, its colours, its parts' names and when each is drawn.
#[test]
fn a_harmless_text_is_taken() {
    let asked = |sent: &str| read_new(sent.as_bytes(), &|_| false).map(|_| ());
    // By this rule: another refuses some of them, as a space in a link's name, as it did before.
    let plain = |sent: &str| texts_plain(&json::parse(sent).unwrap());
    for word in ["over", "holder", "front", "left", "mat", "lid"] {
        for other in ["top-shelf", "topShelf", "isOn", "2nd", "top shelf"] {
            let sent = BENCH.replace(&format!("\"{word}\""), &format!("\"{other}\""));
            assert_eq!(plain(&sent), Ok(()), "{word} as {other}");
        }
    }
    for word in ["reel", "that", "gone"] {
        for other in ["", "slow jig", "-5", "-0.5", "a - b"] {
            let sent = BENCH.replace(&format!("\"{word}\""), &format!("\"{other}\""));
            assert_eq!(plain(&sent), Ok(()), "{word} as {other:?}");
        }
    }
    for word in ["blank", "written"] {
        let sent = BENCH.replace(&format!("\"{word}\""), "\"\"");
        assert_eq!(plain(&sent), Ok(()), "{word} as nothing");
    }
    let kit = |colour: &str| {
        format!(
            r##"{{"format": "souls-entry/1", "kind": "kit:chair", "owner": "thing",
                  "geometry": {{"bounds_mm": [500, 900, 500], "palette": {{"{colour}": "#8c6849"}},
                    "parts": [{{"kind": "box", "at_mm": [0, 400, 0], "size_mm": [500, 80, 500], "tint": "{colour}",
                      "role": "back rest", "when": "!@lit"}},
                      {{"kind": "box", "at_mm": [0, 800, 0], "size_mm": [500, 80, 500], "when": "@n>=2&@side=front"}}]}},
                  "text": {{"name": "Chair"}}, "card": {{"tags": ["garden furniture", "children's"]}}}}"##
        )
    };
    assert_eq!(asked(&kit("dark oak")), Ok(()));
    let (_, why) = asked(&kit("oak!")).unwrap_err();
    assert_eq!(
        why,
        "geometry.palette: \"oak!\" has '!', which no name or value may hold there; \"oak\" would do"
    );
}

/// Every kind of the library may be defined anew as far as its texts go.
#[test]
fn the_librarys_texts_are_plain() {
    let content = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../../content");
    let (mut dirs, mut kinds) = (vec![content.join("kinds")], 0);
    while let Some(dir) = dirs.pop() {
        for at in std::fs::read_dir(&dir).unwrap().map(|e| e.unwrap().path()) {
            if at.is_dir() {
                dirs.push(at);
            } else if at.extension().is_some_and(|x| x == "json") {
                let mut entry = json::parse(&std::fs::read_to_string(&at).unwrap()).unwrap();
                if let Json::Obj(sections) = &mut entry {
                    // What a creator's kind may have. A building's doors hold numbers for the page as one text
                    // here (`params`), which a creator's can't.
                    sections.retain(|(k, _)| {
                        SECTIONS.contains(&k.as_str()) && k.as_str() != "building"
                    });
                }
                texts_plain(&entry).unwrap_or_else(|e| panic!("{}: {e:?}", at.display()));
                kinds += 1;
            }
        }
    }
    assert!(kinds > 400, "{kinds} kinds read");
}

/// A form or an argument no act can be sent with is refused when the kind is defined, by its name; a record stored
/// before is read as it was.
#[test]
fn a_form_or_an_argument_no_act_can_name_is_refused() {
    let sent = |form: &str, arg: &str| {
        format!(
            r#"{{"format": "souls-entry/1", "kind": "yard:glow", "owner": "thing",
                    "forms": {{"{form}": {{"who": "anyone", "starts": "act", "steps": [{{"step": "wait", "us": 1}}],
                        "takes": {{"{arg}": {{"type": "value", "of": ["low", "high"]}}}}}}}}}}"#
        )
    };
    assert!(read_new(sent("light_2", "how").as_bytes(), &|_| false).is_ok());
    for (form, arg, says) in [
        ("light it", "how", "the form \"light it\" is no name"),
        ("Light", "how", "the form \"Light\" is no name"),
        ("2_light", "how", "the form \"2_light\" is no name"),
        ("", "how", "the form \"\" is no name"),
        (
            "rest by the gate and wait a while until somebody comes",
            "how",
            "the form \"rest by the gate and wait a while until …\" is no name",
        ),
        (
            "light",
            "how much",
            "light's argument \"how much\" is no name",
        ),
        ("light", "how=", "light's argument \"how=\" is no name"),
    ] {
        let (name, detail) = read_new(sent(form, arg).as_bytes(), &|_| false).unwrap_err();
        assert_eq!(name, "kind.invalid", "{form} {arg}");
        assert!(detail.starts_with(says), "{detail}");
        assert!(
            read(sent(form, arg).as_bytes(), &|_| false).is_ok(),
            "a stored one"
        );
    }
}

/// #9535: a word the world does not know in an effect is refused when the kind is defined, with the word, where it
/// stands and the words that would be right there; every word it knows passes.
#[test]
fn i9535_a_word_the_world_does_not_know_in_an_effect_is_refused_by_name() {
    let asked = |effects: &str| {
        let d = read_new(sent_with(effects).as_bytes(), &|_| false)?;
        effects_checked(&d.entry, &d.kind, &BTreeMap::new(), &BTreeMap::new())
    };
    for good in [
        r#"{"change": "set", "field": "lit", "to": true, "event": "lit"}"#,
        r#"{"change": "set", "field": {"arg": "which"}, "to": {"arg": "how"}, "event": "lit"}"#,
        r#"{"change": "set", "field": "rows", "to": [{"any_name": 1}], "event": "laid"}"#,
        r#"{"change": "link", "link": "holder", "from": {"next": "holder"}, "event": "passed"}"#,
        r#"{"change": "remove", "what": {"held": "yard:hand"}, "event": "gone"}"#,
        r#"{"change": "transfer", "field": "oil", "from": {"arg": "can"}, "into": "this", "amount": "room", "event": "filled"}"#,
    ] {
        assert_eq!(asked(good), Ok(()), "{good}");
    }
    for (bad, says) in [
        (
            r#"{"change": "set", "field": "lit", "to": true, "evnt": "lit"}"#,
            "forms.light.effects.0.evnt: this world does not know the word \"evnt\"; \
             here it knows change, event, field, to, by, rate",
        ),
        (
            r#"{"change": "set", "field": "lit", "to": true, "only_when": "dark", "event": "lit"}"#,
            "forms.light.effects.0.only_when: this world does not know the word \"only_when\"",
        ),
        (
            r#"{"change": "unlink", "link": "holder", "from": "actor", "to": {"nxt": "holder"}, "event": "passed"}"#,
            "forms.light.effects.0.to.nxt: this world does not know the word \"nxt\"; here it knows next",
        ),
        (
            r#"{"change": "create", "kind": "yard:wick", "into": "here", "set": [{"field": "a", "too": 1}], "event": "made"}"#,
            "forms.light.effects.0.set.0.too: this world does not know the word \"too\"; here it knows field, to",
        ),
        (
            r#"{"change": "timer", "form": {"arg": "which"}, "after_us": 5, "event": "armed"}"#,
            "forms.light.effects.0.form.arg: this world does not know the word \"arg\"; \
             a plain value stands here, not an object",
        ),
        (
            r#"{"change": "sett", "field": "lit", "to": true, "event": "lit"}"#,
            "forms.light.effects.0.change: this world does not know the change \"sett\"; it knows set, add, draw,",
        ),
        (
            r#"{"chnage": "set", "field": "lit", "to": true, "event": "lit"}"#,
            "forms.light.effects.0.change: an effect names its change; it knows set,",
        ),
    ] {
        let Err((name, why)) = asked(bad) else {
            panic!("not refused: {bad}")
        };
        assert_eq!(name, "kind.invalid");
        assert!(why.starts_with(says), "{why}");
    }
    // A long form's stages are asked too.
    let staged = sent_with("").replace(
        r#""effects": []"#,
        r#""stages": [{"effects": []}, {"effects": [{"change": "set", "feild": "lit", "to": true}]}]"#,
    );
    let why = effect_words_checked(&json::parse(&staged).unwrap()).expect_err("refused");
    assert!(
        why.1.starts_with("forms.light.stages.1.effects.0.feild:"),
        "{}",
        why.1
    );
}

/// #9535: only a new definition is asked for its effects' words. A world that holds a kind with such a word from
/// before reads it as it did, so it still starts: the loader's own readers find it, and its bytes are the same.
#[test]
fn i9535_a_stored_kind_with_an_unknown_word_is_still_read() {
    let old = sent_with(r#"{"change": "set", "field": "lit", "to": true, "evnt": "lit"}"#);
    let d = read(old.as_bytes(), &|_| false).expect("a stored record is read");
    assert!(effect_words_checked(&d.entry).is_err(), "refused when new");
    let kept = stored(&d.full, &d.bytes).expect("found by its full name");
    assert_eq!((&kept.bytes, &kept.entry), (&d.bytes, &d.entry));
}

/// #10175: a new definition whose tops do not read, are none, are too many or lie outside its thing is refused by
/// name; one a world holds from before is read as it did, so what is placed of it keeps its kind. A top a little past
/// a rounded size passes.
#[test]
fn i10175_only_a_new_definition_is_asked_for_its_tops() {
    let sent = |tops: &str| {
        format!(
            r#"{{"format": "souls-entry/1", "kind": "yard:table", "owner": "thing", "geometry": {{"bounds_mm": [1200, 735, 800], "tops": {tops}}}}}"#
        )
    };
    let row = r#"{"top_mm": 750, "size_mm": [1200, 800], "at_mm": [5, -5]}"#;
    let many = |n: usize| format!("[{}]", vec![row; n].join(", "));
    for good in [many(1), many(TOPS_MOST)] {
        assert!(read_new(sent(&good).as_bytes(), &|_| false).is_ok());
    }
    for (bad, why) in [
        (r#"{"top_mm": 750, "size_mm": [900, 600]}"#, "is a list of"),
        ("[]", "is a list of"),
        (many(TOPS_MOST + 1).as_str(), "is a list of"),
        (
            r#"[{"height": 750, "size_mm": [900, 600]}]"#,
            "row 0: top_mm",
        ),
        (r#"[{"top_mm": 0, "size_mm": [900, 600]}]"#, "row 0: top_mm"),
        (r#"[{"top_mm": 800, "size_mm": [900, 600]}]"#, "outside"),
        (r#"[{"top_mm": 700, "size_mm": [1400, 600]}]"#, "outside"),
        (
            r#"[{"top_mm": 700, "size_mm": [900, 600]}, {"top_mm": 700, "size_mm": [200, 200], "at_mm": [0, -400]}]"#,
            "row 1",
        ),
    ] {
        let (name, detail) = read_new(sent(bad).as_bytes(), &|_| false).unwrap_err();
        assert_eq!(name, "kind.invalid", "{bad}");
        assert!(detail.contains(why), "{bad}: {detail}");
        let old = read(sent(bad).as_bytes(), &|_| false).expect("a stored record is read");
        let kept = stored(&old.full, &old.bytes).expect("found by its full name");
        assert_eq!(kept.bytes, old.bytes, "{bad}");
    }
}

/// #10391: a new definition has at most so many places in a slot, in all its slots for things, and boxes; one more of
/// any is refused by name. One a world holds from before is read as it did, so a world with it starts and what is
/// placed of it keeps its kind. No kind of the library comes near.
#[test]
fn a_new_definition_has_a_most_of_places_and_of_boxes() {
    let slot = |name: usize, n: usize| {
        let at: Vec<String> = (0..n).map(|k| format!("[{k}, 700, 0]")).collect();
        let places = match n {
            1 => String::new(),
            _ => format!(r#", "places_mm": [{}]"#, at.join(", ")),
        };
        format!(r#""s{name}": {{"admits": "thing", "most": {n}, "at_mm": [0, 700, 0]{places}}}"#)
    };
    let sent = |slots: &[usize], boxes: usize| {
        let slots: Vec<String> = slots.iter().zip(1..).map(|(n, k)| slot(k, *n)).collect();
        let rows = vec!["[0, 0, 20, 20, 0, 0, 700]"; boxes].join(", ");
        format!(
            r#"{{"format": "souls-entry/1", "kind": "yard:rail", "owner": "thing", "geometry": {{"bounds_mm": [1200, 1000, 600], "solids_mm": [{rows}]}}, "slots": {{{}}}}}"#,
            slots.join(", ")
        )
    };
    let most = [SLOT_PLACES_MOST; PLACES_MOST / SLOT_PLACES_MOST];
    let full = sent(&most, SOLIDS_MOST);
    assert!(read_new(full.as_bytes(), &|_| false).is_ok());
    let over = [&most[..], &[1]].concat();
    for (bad, why) in [
        (
            sent(&[SLOT_PLACES_MOST + 1], 1),
            "slots.s1.places_mm has 65",
        ),
        (sent(&over, 1), "have 257 places in all"),
        (sent(&[2], SOLIDS_MOST + 1), "solids_mm has 65 boxes"),
    ] {
        let (name, detail) = read_new(bad.as_bytes(), &|_| false).unwrap_err();
        assert_eq!(name, "kind.too-many", "{detail}");
        assert!(detail.contains(why), "{detail}");
        let old = read(bad.as_bytes(), &|_| false).expect("a stored record is read");
        let kept = stored(&old.full, &old.bytes).expect("found by its full name");
        assert_eq!(kept.bytes, old.bytes, "{why}");
    }
}

/// #10932: a new activity has at most so many roles, each by a short name; one more, or a longer one, is refused by
/// name. One a world holds from before is read as it did.
#[test]
fn a_new_activity_has_a_most_of_roles_and_short_names_for_them() {
    let sent = |names: &[String]| {
        let links: Vec<String> = (names.iter().zip(1..))
            .map(|(n, k)| format!(r#""{n}": {{"n": {k}, "from": "body", "most": 1, "audience": {{"rule": "everyone"}}}}"#))
            .collect();
        let roles: Vec<String> = (names.iter())
            .map(|n| format!(r#""{n}": {{"need": "optional", "places": {{"in": "here", "within_mm": 3000}}}}"#))
            .collect();
        format!(
            r#"{{"format": "souls-entry/1", "kind": "yard:choir", "owner": "thing", "geometry": {{"bounds_mm": [300, 300, 300]}}, "links": {{{}}}, "roles": {{{}, "lasts_s": 90}}}}"#,
            links.join(", "),
            roles.join(", ")
        )
    };
    let many = |n: usize| (0..n).map(|k| format!("singer_{k}")).collect::<Vec<_>>();
    let long = |n: usize| vec!["a".repeat(n), "other".to_owned()];
    for good in [many(ROLES_MOST), long(ROLE_NAME_MOST)] {
        let made = read_new(sent(&good).as_bytes(), &|_| false);
        assert!(made.is_ok(), "{:?}", made.err());
    }
    for (bad, name, why) in [
        (many(ROLES_MOST + 1), "kind.too-many", "roles has 13 roles"),
        (
            long(ROLE_NAME_MOST + 1),
            "kind.invalid",
            "32 letters at most",
        ),
    ] {
        let (said, detail) = read_new(sent(&bad).as_bytes(), &|_| false).unwrap_err();
        assert_eq!(said, name, "{detail}");
        assert!(detail.contains(why), "{detail}");
        let old = read(sent(&bad).as_bytes(), &|_| false).expect("a stored record is read");
        let kept = stored(&old.full, &old.bytes).expect("found by its full name");
        assert_eq!(kept.bytes, old.bytes, "{why}");
    }
}

/// #10434: a new definition's numbers are whole numbers within one range, wherever they stand; one past it is refused
/// by where it stands. One a world holds from before keeps its bytes and its name, and is read with the most.
#[test]
fn a_new_definitions_numbers_are_within_a_range() {
    let sent = |need: &str, by: &str, to: &str| {
        format!(
            r#"{{"format": "souls-entry/1", "kind": "yard:urn", "owner": "thing", "state": {{"left": {{"n": 28, "type": "int", "min": 0, "max": 9, "default": 9, "audience": {{"rule": "everyone"}}}}}}, "forms": {{"pour": {{"who": "anyone", "starts": "act", "needs": [{{"need": "state", "field": "left", {need}}}], "effects": [{{"change": "set", "field": "left", {by}, "event": "poured"}}]}}, "fill": {{"who": "anyone", "starts": "act", "effects": [{{"change": "set", "field": "left", {to}, "event": "filled"}}]}}}}}}"#
        )
    };
    let least = |n: i128| format!(r#""at_least": {n}"#);
    let most = |n: i128| format!(r#""at_most": {n}"#);
    let by = |n: i128| format!(r#""by": {n}"#);
    let to = |n: i128| format!(r#""to": {n}"#);
    for n in [-NUMBER_MOST, -1, 0, 1, NUMBER_MOST] {
        for need in [least(n), most(n)] {
            let text = sent(&need, &by(n), &to(n));
            let d = read_new(text.as_bytes(), &|_| false).expect("within the range");
            assert_eq!(d.entry.to_json().as_bytes(), d.bytes, "read as it is");
        }
    }
    let past = [NUMBER_MOST + 1, i64::MAX.into(), i128::MAX];
    for n in past.into_iter().flat_map(|n| [n, -n]).chain([i128::MIN]) {
        for (bad, at) in [
            (
                sent(&least(n), &by(1), &to(1)),
                "forms.pour.needs.0.at_least",
            ),
            (sent(&most(n), &by(1), &to(1)), "forms.pour.needs.0.at_most"),
            (sent(&least(1), &by(n), &to(1)), "forms.pour.effects.0.by"),
            (sent(&least(1), &by(1), &to(n)), "forms.fill.effects.0.to"),
        ] {
            let (name, detail) = read_new(bad.as_bytes(), &|_| false).unwrap_err();
            assert_eq!(name, "kind.invalid", "{detail}");
            assert!(detail.starts_with(&format!("{at}: {n} ")), "{detail}");
            let old = read(bad.as_bytes(), &|_| false).expect("a stored record is read");
            let text = std::str::from_utf8(&old.bytes).unwrap();
            assert!(text.contains(&n.to_string()), "its bytes stay");
            let kept = stored(&old.full, &old.bytes).expect("found by its full name");
            assert_eq!((&kept.bytes, &kept.entry), (&old.bytes, &old.entry));
            let read_to = n.clamp(-NUMBER_MOST, NUMBER_MOST);
            let mut v = &old.entry;
            for k in at.split('.') {
                v = match k.parse::<usize>() {
                    Ok(i) => &v.arr().unwrap()[i],
                    Err(_) => v.get(k).unwrap(),
                };
            }
            assert_eq!(v, &Json::Int(read_to), "{at}");
        }
    }
}

/// #11548: a timer's wait may be given with the act; as it may be the shortest there is, no two acts that start each
/// other may both wait so.
#[test]
fn i11548_a_wait_given_with_the_act_makes_no_quick_ring() {
    let asked = |back: &str| {
        let after = r#"{"arg": "wait"}"#;
        let act = |to: &str, after: &str| {
            format!(
                r#"{{"who": "anyone", "starts": "act", "takes": {{"wait": {{"type": "duration"}}}}, "steps": [], "effects": [{{"change": "timer", "form": "{to}", "after_us": {after}, "event": "set"}}]}}"#
            )
        };
        let sent = format!(
            r#"{{"format": "souls-entry/1", "kind": "yard:stall", "owner": "thing", "forms": {{"open": {}, "shut": {}}}}}"#,
            act("shut", after),
            act("open", back)
        );
        let d = read_new(sent.as_bytes(), &|_| false)?;
        effects_checked(&d.entry, &d.kind, &BTreeMap::new(), &BTreeMap::new())
    };
    assert_eq!(asked("60000000"), Ok(()));
    let (name, why) = asked(r#"{"arg": "wait"}"#).unwrap_err();
    assert_eq!(name, "kind.effects");
    assert!(why.contains("starts itself again by timer"), "{why}");
}

/// #11564: what the world by itself changes of what stands comes round no sooner than every 2 s, whatever writes the
/// state: a set, a draw, a reaction to what a clock counts, or two reactions that answer each other.
#[test]
fn i11564_what_stands_changes_by_itself_no_sooner_than_every_two_seconds() {
    let judged = |forms: &str, reactions: &str| {
        let sent = format!(
            r#"{{"format": "souls-entry/1", "kind": "yard:gate", "owner": "thing",
                "geometry": {{"bounds_mm": [3000, 3000, 3000], "solids_mm": [], "while": [
                  {{"field": "shut", "is": ["true"], "solids_mm": [[0, 0, 1000, 60, 0, 0, 3000]]}}]}},
                "state": {{"shut": {{"n": 28, "type": "bool", "default": false, "audience": {{"rule": "everyone"}}}},
                  "beats": {{"n": 29, "type": "int", "min": 0, "max": 9, "default": 0, "audience": {{"rule": "everyone"}}}}}},
                "forms": {{{forms}}}, "reactions": {{{reactions}}}}}"#
        );
        let d = read_new(sent.as_bytes(), &|_| false)?;
        effects_checked(&d.entry, &d.kind, &BTreeMap::new(), &BTreeMap::new())
    };
    let refused = |forms: &str, reactions: &str| {
        let (name, why) = judged(forms, reactions).unwrap_err();
        assert_eq!(name, "kind.effects", "{why}");
        assert!(why.contains("under 2000000, the least for one"), "{why}");
    };
    let form = |name: &str, who: &str, does: &str| {
        format!(r#""{name}": {{{who}, "steps": [], "effects": [{does}]}}"#)
    };
    let timer = |form: &str, after: i64| {
        format!(r#"{{"change": "timer", "form": "{form}", "after_us": {after}, "event": "due"}}"#)
    };
    let world = r#""who": "world", "starts": "timer""#;
    // A clock and what it does at each round.
    let clock =
        |does: &str, after: i64| form("tick", world, &format!("{does}, {}", timer("tick", after)));
    let count = r#"{"change": "add", "field": "beats", "by": 1, "event": "beat"}"#;
    let shut = r#"{"change": "set", "field": "shut", "to": true, "event": "shuts"}"#;
    let open = r#"{"change": "set", "field": "shut", "to": false, "event": "opens"}"#;
    let draw = r#"{"change": "draw", "outcomes": [{"name": "a", "weight": 1, "event": "shuts",
            "set": [{"field": "shut", "to": true}]}], "event": "drawn"}"#;
    let at_five = r#""shuts": {"when": {"on": "changed", "field": "beats", "is": 5},
            "do": [{"change": "set", "field": "shut", "to": true}]}"#;
    assert_eq!(judged(&clock(count, 100_000), ""), Ok(()), "it only counts");
    for (does, reactions) in [(shut, ""), (draw, ""), (count, at_five)] {
        assert_eq!(judged(&clock(does, 2_000_000), reactions), Ok(()), "{does}");
        refused(&clock(does, 1_999_999), reactions);
    }
    // The clock starts another that shuts it.
    let begins = format!("{count}, {}", timer("close", 60_000));
    let close = form("close", world, shut);
    refused(&format!("{}, {close}", clock(&begins, 100_000)), "");
    // Shut, it opens again; open, it shuts again.
    let both = format!("{close}, {}", form("open", world, open));
    let when = |name: &str, begins: &str, does: &str| {
        format!(
            r#""{name}": {{"when": {{"on": "changed", "field": "shut"{begins}}}, "do": [{does}]}}"#
        )
    };
    let (is, not) = (r#", "is": true"#, r#", "is": false"#);
    let pair = |after: i64| {
        let shuts = when("shuts_again", not, &timer("close", after));
        let opens = when("opens_again", is, &timer("open", after));
        format!("{shuts}, {opens}")
    };
    refused(&both, &pair(50_000));
    refused(&both, &pair(999_999));
    assert_eq!(judged(&both, &pair(1_000_000)), Ok(()), "2 s round");
    // One that somebody opens and that only shuts itself again comes to rest.
    let by_hand = form("unbolt", r#""who": "anyone", "starts": "act""#, open);
    for begins in [not, ""] {
        let shuts = when("shuts_again", begins, &timer("close", 500_000));
        let forms = format!("{close}, {by_hand}");
        assert_eq!(judged(&forms, &shuts), Ok(()), "{begins}");
    }
}

/// #10440: a length, a speed, a wait and a time each have a most of their own; one past it is refused by where it
/// stands and what it is, and in a record from before read as the most. A point in time is none of them.
#[test]
fn a_new_definitions_lengths_speeds_and_times_have_a_most() {
    let sent = |roles: &str, us: i128, after: i128| {
        format!(
            r#"{{"format": "souls-entry/1", "kind": "yard:urn", "owner": "thing", "forms": {{"pour": {{"who": "anyone", "starts": "act", "steps": [{{"step": "wait", "us": {us}}}], "effects": [{{"change": "timer", "form": "pour", "after_us": {after}, "event": "poured"}}]}}}}, "links": {{"guest": {{"n": 1, "from": "body", "most": 4, "audience": {{"rule": "everyone"}}, "within_mm": {roles}}}}}}}"#
        )
    };
    let mm = |n: i128| n.to_string();
    let day = DAY_S * 1_000_000;
    let full = sent(&mm(LENGTH_MOST_MM), day, TIME_MOST_US);
    assert!(read_new(full.as_bytes(), &|_| false).is_ok());
    for (bad, at, what) in [
        (
            sent(&mm(LENGTH_MOST_MM + 1), 1, 1),
            "links.guest.within_mm: 100000001 ",
            "a length of 100 km",
        ),
        (
            sent("1", day + 1, 1),
            "forms.pour.steps.0.us: 86400000001 ",
            "a wait of a day",
        ),
        (
            sent("1", 1, TIME_MOST_US + 1),
            "forms.pour.effects.0.after_us: 31536000000001 ",
            "a time of a year",
        ),
    ] {
        let (name, detail) = read_new(bad.as_bytes(), &|_| false).unwrap_err();
        assert_eq!(name, "kind.invalid", "{detail}");
        assert!(detail.starts_with(at) && detail.contains(what), "{detail}");
        let old = read(bad.as_bytes(), &|_| false).expect("a stored record is read");
        assert_ne!(old.entry.to_json().into_bytes(), old.bytes, "at the most");
        assert!(numbers_within(&old.entry, "", TOP).is_ok());
    }
    let most = |key: &str| most_of(TOP.named(key, false)).0;
    assert_eq!(most("speed_mm_s"), SPEED_MOST_MM_S);
    for at in ["set_us", "from_us", "to_us"] {
        assert_eq!(most(at), NUMBER_MOST, "{at} is a point in time");
    }
}

/// #10440: the kind the engine loads from a record and the entry its rules read say the same number, a stored one's
/// too; and one the kind loader can't take is refused by where it stands and what it may be, as any other.
#[test]
fn a_records_kind_and_its_entry_have_the_same_numbers() {
    let sent = |most: i128, at: i128| {
        format!(
            r#"{{"format": "souls-entry/1", "kind": "yard:urn", "owner": "thing", "state": {{"left": {{"n": 28, "type": "int", "min": 0, "max": {most}, "default": 9, "audience": {{"rule": "everyone"}}}}}}, "points": {{"grip": {{"role": "grip", "at_mm": [{at}, 0, 0]}}}}}}"#
        )
    };
    let old = read(sent(100_000_000_000_000_000, 0).as_bytes(), &|_| false).unwrap();
    let left = old.entry.get("state").and_then(|s| s.get("left")).unwrap();
    assert_eq!(left.get("max"), Some(&Json::Int(NUMBER_MOST)));
    assert_eq!(old.state[&28].max.map(i128::from), Some(NUMBER_MOST));
    let past = i128::from(i64::MAX) + 1;
    for (bad, at, most) in [
        (sent(past, 0), "state.left.max", NUMBER_MOST),
        (sent(9, past), "points.grip.at_mm.0", OWN_LENGTH_MOST_MM),
        (
            sent(9, i128::MAX),
            "points.grip.at_mm.0",
            OWN_LENGTH_MOST_MM,
        ),
    ] {
        let (name, detail) = read_new(bad.as_bytes(), &|_| false).unwrap_err();
        assert_eq!(name, "kind.invalid", "{detail}");
        assert!(detail.starts_with(&format!("{at}: ")), "{detail}");
        let says = format!(", from -{most} to {most}; next: ");
        assert!(detail.contains(&says), "{detail}");
    }
}

/// The number a field and a link go by is no amount: a stored record's is read as it is, and the amounts beside it as
/// the most. A new record's has its range, as any number.
#[test]
fn a_stored_records_fields_and_links_keep_their_numbers() {
    let of = |n: i128, more: i128| {
        format!(
            r#"{{"format": "souls-entry/1", "kind": "yard:urn", "owner": "thing", "state": {{"left": {{"n": {n}, "type": "int", "min": 0, "max": {n}, "default": 9, "audience": {{"rule": "owner"}}}}, "right": {{"n": {more}, "type": "int", "min": 0, "max": 9, "default": 9, "audience": {{"rule": "everyone"}}}}}}, "links": {{"guest": {{"n": {n}, "from": "body", "most": 4, "audience": {{"rule": "everyone"}}}}, "host": {{"n": {more}, "from": "body", "most": 1, "audience": {{"rule": "everyone"}}}}}}}}"#
        )
    };
    let past = NUMBER_MOST + 1;
    for (n, more) in [(past + 1, 28), (past, past + 1), (28, past)] {
        let sent = of(n, more);
        let d = read(sent.as_bytes(), &|_| false).expect("a stored record is read");
        let numbers = [n, more].map(|n| u64::try_from(n).unwrap());
        for section in ["state", "links"] {
            let all = d.entry.get(section).and_then(Json::obj).unwrap();
            let read = all.iter().map(|(_, v)| v.get("n").cloned());
            let same = [n, more].map(|n| Some(Json::Int(n)));
            assert_eq!(read.collect::<Vec<_>>(), same);
        }
        let kept = crate::unnamed::kept_fields(&d.entry);
        assert_eq!(kept, [numbers[0]].into(), "the owner's field alone");
        let left = &d.state[&numbers[0]];
        assert_eq!(left.max.map(i128::from), Some(n.min(NUMBER_MOST)));
        assert!(d.state.contains_key(&numbers[1]));
        let (name, detail) = read_new(sent.as_bytes(), &|_| false).unwrap_err();
        assert_eq!(name, "kind.invalid", "{detail}");
        assert!(detail.contains(".n: "), "{detail}");
    }
}

/// #10440: which numbers have which range, by name and place, is one list, and the entry check's test reads it too
/// (`tools/entry/format.test.mjs`).
#[test]
fn each_number_has_the_range_the_entry_check_gives_it() {
    let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../..");
    let at = root.join("packages/form-rules/cases/words/numbers.json");
    let doc = json::parse(&std::fs::read_to_string(at).unwrap()).unwrap();
    let rows = doc.get("numbers").and_then(Json::arr).expect("numbers");
    assert!(rows.len() > 20);
    for row in rows {
        let is = |k: &str| matches!(row.get(k), Some(Json::Bool(true)));
        let at = Under {
            key: row.get("name").and_then(Json::str).expect("a name"),
            step: is("step"),
            part: match (is("own"), is("drawn")) {
                (true, _) => Part::Own,
                (_, true) => Part::Drawn,
                _ => Part::Other,
            },
        };
        let (most, what) = most_of(at);
        let listed = |k: &str| row.get(k).cloned();
        assert_eq!(listed("least"), Some(Json::Int(least_of(at))), "{at:?}");
        assert_eq!(listed("most"), Some(Json::Int(most)), "{at:?}");
        assert_eq!(row.get("what").and_then(Json::str), Some(what), "{at:?}");
    }
    let own = doc.get("own").and_then(Json::arr).expect("own");
    let own: Vec<&str> = own.iter().filter_map(Json::str).collect();
    assert_eq!(own, OWN_SECTIONS);
}

/// #10440: a length of a thing itself is at most 1 km, wherever in its own sections it stands: more is refused by where
/// it stands in a new definition and read as the most in a stored one, whose name and bytes stay. How far off somebody
/// may be isn't one of them.
#[test]
fn a_things_own_lengths_are_a_kilometre_at_most() {
    type Own<'a> = &'a dyn Fn(i128) -> String;
    let sent = |own: &str| {
        format!(
            r#"{{"format": "souls-entry/1", "kind": "yard:urn", "owner": "thing", {own}, "links": {{"guest": {{"n": 1, "from": "body", "most": 4, "audience": {{"rule": "everyone"}}, "within_mm": {LENGTH_MOST_MM}}}}}}}"#
        )
    };
    let point =
        |n: i128| format!(r#""points": {{"grip": {{"role": "grip", "at_mm": [0, 0, {n}]}}}}"#);
    let slot = |n: i128| {
        format!(
            r#""slots": {{"on": {{"admits": "thing", "most": 2, "places_mm": [[0, 0, 0], [{n}, 0, 0]], "fits_mm": [90, 90, 90]}}}}"#
        )
    };
    let most = OWN_LENGTH_MOST_MM;
    for (own, at) in [
        (&point as Own, "points.grip.at_mm.2"),
        (&slot as Own, "slots.on.places_mm.1.0"),
    ] {
        for n in [most, -most] {
            read_new(sent(&own(n)).as_bytes(), &|_| false).unwrap();
        }
        for (n, held) in [(most + 1, most), (-LENGTH_MOST_MM, -most)] {
            let bad = sent(&own(n));
            let (name, detail) = read_new(bad.as_bytes(), &|_| false).unwrap_err();
            assert_eq!(name, "kind.invalid", "{detail}");
            let said = format!("{at}: {n} is not a length of 1 km at most, ");
            assert!(detail.starts_with(&said), "{detail}");
            let old = read(bad.as_bytes(), &|_| false).expect("a stored record is read");
            let now = read(sent(&own(held)).as_bytes(), &|_| false).unwrap();
            assert_eq!(old.entry, now.entry);
            assert_ne!(old.full, now.full);
        }
    }
    for section in OWN_SECTIONS {
        let on = TOP.named(section, false).named("deep", false);
        assert_eq!(most_of(on.named("at_mm", false)).0, most, "{section}");
    }
    for section in ["links", "roles", "looks", "ride", "forms"] {
        let on = TOP.named(section, false).named("slots", false);
        let far = most_of(on.named("within_mm", false)).0;
        assert_eq!(far, LENGTH_MOST_MM, "{section}");
    }
}

/// #10471: a drawn shape's lengths are at most 1 km and its stretch ten times, whichever of its parts they are in; in
/// a stored record they are read as that. A look's other numbers are none of them.
#[test]
fn i10471_a_drawn_shapes_lengths_are_a_kilometre_at_most() {
    let sent = |shape: &str| {
        format!(
            r#"{{"format": "souls-entry/1", "kind": "yard:urn", "owner": "thing", "looks": {{"shape": {shape}, "table": [{{"part": "lid", "field": "open", "do": "rotate", "at": {{"true": 90000000}}}}]}}}}"#
        )
    };
    let most = OWN_LENGTH_MOST_MM;
    let size = |n: i128| {
        format!(r#"{{"shapes": [{{"kind": "box", "at": [0, 9, 0], "size": [{n}, 9, 9]}}]}}"#)
    };
    let path = |n: i128| {
        format!(r#"{{"shapes": [{{"kind": "sweep", "path": [[0, 9, 0], [0, 9, {n}]], "r": 9}}]}}"#)
    };
    let scale = |n: i128| {
        format!(r#"{{"shapes": [{{"kind": "sphere", "r": {most}, "scale": [{n}, 9, 9]}}]}}"#)
    };
    type Shape<'a> = &'a dyn Fn(i128) -> String;
    for (shape, most, at) in [
        (&size as Shape, most, "looks.shape.shapes.0.size.0"),
        (&path as Shape, most, "looks.shape.shapes.0.path.1.2"),
        (&scale as Shape, 10_000, "looks.shape.shapes.0.scale.0"),
    ] {
        read_new(sent(&shape(most)).as_bytes(), &|_| false).unwrap();
        let over = sent(&shape(most + 1));
        let (name, detail) = read_new(over.as_bytes(), &|_| false).unwrap_err();
        assert_eq!(name, "kind.invalid", "{detail}");
        assert!(detail.starts_with(&format!("{at}: ")), "{detail}");
        let old = read(over.as_bytes(), &|_| false).expect("a stored record is read");
        let now = read(sent(&shape(most)).as_bytes(), &|_| false).unwrap();
        assert_eq!(old.entry, now.entry);
        assert_ne!(old.full, now.full, "its name and its bytes stay");
    }
    let shape = TOP.named("looks", false).named("shape", false);
    for key in DRAWN_LENGTHS {
        assert_eq!(most_of(shape.named(key, false)).0, most, "{key}");
    }
    for key in ["yaw", "arc", "columns", "segments"] {
        assert_eq!(most_of(shape.named(key, false)).0, NUMBER_MOST, "{key}");
    }
}

/// #9535: the words are those the entry check takes: `effects.json` is the one list each side is tested against (the
/// check's side: `tools/entry/effect-words.test.mjs`).
#[test]
fn i9535_the_words_are_the_entry_checks() {
    let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../..");
    let at = root.join("packages/form-rules/cases/words/effects.json");
    let doc = json::parse(&std::fs::read_to_string(at).unwrap()).unwrap();
    let listed: BTreeMap<&str, std::collections::BTreeSet<&str>> = doc
        .get("words")
        .and_then(Json::obj)
        .expect("words")
        .iter()
        .map(|(change, w)| {
            let w = w.arr().expect("a list").iter();
            (change.as_str(), w.filter_map(Json::str).collect())
        })
        .collect();
    let ours: BTreeMap<&str, std::collections::BTreeSet<&str>> = EFFECT_WORDS
        .iter()
        .map(|(change, w)| (*change, w.iter().copied().collect()))
        .collect();
    assert_eq!(ours, listed);
}

/// #9535: every entry this repository ships uses only words the world knows in its effects.
#[test]
fn i9535_every_shipped_entry_uses_words_the_world_knows() {
    fn walk(dir: &std::path::Path, seen: &mut usize, bad: &mut Vec<String>) {
        for e in std::fs::read_dir(dir).unwrap() {
            let at = e.unwrap().path();
            if at.is_dir() {
                walk(&at, seen, bad);
            } else if at.extension().is_some_and(|x| x == "json") {
                let entry = json::parse(&std::fs::read_to_string(&at).unwrap()).unwrap();
                *seen += 1;
                if let Err((_, why)) = effect_words_checked(&entry) {
                    bad.push(format!("{}: {why}", at.display()));
                }
            }
        }
    }
    let content = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../../content/kinds");
    let (mut seen, mut bad) = (0, Vec::new());
    walk(&content, &mut seen, &mut bad);
    assert!(seen > 100, "{seen} entries read");
    assert!(bad.is_empty(), "{}", bad.join("\n"));
}

/// #9006: a creator's kind may say where its crew stands, as a boot kind's entry does; a malformed one is refused
/// naming its path.
#[test]
fn i9006_a_creators_kind_says_where_its_crew_stands() {
    let beam = |crew: &str| {
        read(
            format!(
                r#"{{"format": "souls-entry/1", "kind": "yard:beam", "owner": "thing",
                        "geometry": {{"bounds_mm": [51, 102, 2743]}}, "crew": {crew}}}"#
            )
            .as_bytes(),
            &|_| false,
        )
    };
    assert!(beam(r#"{"carry_mm": [[0, 0, -760], [0, 0, 760]], "put_off_mm": 450}"#).is_ok());
    let Err((name, why)) = beam(r#"{"put_off_mm": -1}"#) else {
        panic!("refused")
    };
    assert_eq!(name, "kind.invalid");
    assert!(why.starts_with("crew.put_off_mm:"), "{why}");
}

#[test]
fn a_kinds_own_solids_are_field_12s_rows() {
    let rows = solids("[[-572, 0, 38, 38, 0, 0, 2438], [572, 0, 38, 38, 0, 0, 2438]]").unwrap();
    let u = Value::Uint;
    assert_eq!(
        rows,
        Value::Array(vec![
            Value::Array(vec![
                Value::Nint(571),
                u(0),
                u(38),
                u(38),
                u(0),
                u(0),
                u(2438)
            ]),
            Value::Array(vec![u(572), u(0), u(38), u(38), u(0), u(0), u(2438)]),
        ])
    );
    // The current entry adds the full-height web to those same two posts.
    let Value::Array(mut expected) = rows else {
        panic!()
    };
    expected.push(Value::Array(vec![
        u(0),
        u(0),
        u(534),
        u(19),
        u(0),
        u(0),
        u(2438),
    ]));
    let path = concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../../../content/kinds/construction/rack_upright.json"
    );
    let entry = json::parse(&std::fs::read_to_string(path).unwrap()).unwrap();
    assert_eq!(solids_of(&entry), Some(Value::Array(expected)));
    assert!(record("[[-572, 0, 38, 38, 0, 0, 2438], [572, 0, 38, 38, 0, 0, 2438]]").is_ok());
}

/// #11397: the box a low thing had before: as high as its highest part. One as high as a block is none, and never had it.
#[test]
fn the_old_box_of_a_low_thing_is_as_high_as_its_highest_part() {
    let of = |high: i64| {
        let text = format!(
            r#"{{"format": "souls-entry/1", "kind": "yard:low", "owner": "thing", "geometry": {{"bounds_mm": [1000, {high}, 2000]}}, "looks": {{"shape": {{"shapes": [{{"kind": "box", "at": [0, 20, 0], "size": [1000, 40, 2000]}}, {{"kind": "box", "at": [450, 50, 0], "size": [100, 100, 2000]}}]}}}}}}"#
        );
        low_box_at_its_highest(&json::parse(&text).unwrap())
    };
    let flat = crate::kinds::place::FLAT;
    let old = solids("[[0, 0, 500, 1000, 0, 0, 100]]").ok();
    assert!(old.is_some());
    assert_eq!(of(flat - 1), old);
    assert_eq!(of(flat), None);
}

/// #11395: a low thing is stood on where most of it is drawn, not at the top of a small high part: the shipped
/// sleeping mat at its mattress, not its pillow. A higher part wide enough for a body has a box of its own; one
/// whose shapes cover less than half of its bounds is as high as its highest.
#[test]
fn a_low_things_box_is_as_high_as_most_of_it_is_drawn() {
    let kinds = concat!(env!("CARGO_MANIFEST_DIR"), "/../../../content/kinds/");
    let mat = std::fs::read_to_string(format!("{kinds}rest/sleeping_mat.json")).unwrap();
    assert_eq!(
        solids_of(&json::parse(&mat).unwrap()),
        Some(solids("[[0, 0, 410, 1000, 0, 0, 70]]").unwrap())
    );
    let slab = r#"{"kind": "box", "at": [0, 20, 0], "size": [1000, 40, 2000]}"#;
    let kerb = r#"{"kind": "box", "at": [450, 50, 0], "size": [100, 100, 2000]}"#;
    let step = r#"{"kind": "box", "at": [-250, 50, 700], "size": [400, 100, 600], "yaw": 90000}"#;
    let lip = r#"{"kind": "box", "at": [0, 25, 0], "size": [800, 50, 800]}"#;
    let disc = r#"{"kind": "cyl", "at": [0, 0, 0], "r": 450, "h": 60}"#;
    let low = "[0, 0, 500, 1000, 0, 0, 40]";
    let boxes = |shapes: &str, more: &str| {
        let text = format!(
            r#"{{"format": "souls-entry/1", "kind": "yard:low", "owner": "thing", "geometry": {{"bounds_mm": [1000, 100, 2000]{more}}}, "looks": {{"shape": {{"shapes": [{shapes}]}}}}}}"#
        );
        solids_of(&json::parse(&text).unwrap())
    };
    for (shapes, rows) in [
        ([slab, kerb].join(","), low.to_owned()),
        ([kerb, slab].join(","), low.to_owned()),
        (
            [slab, step].join(","),
            format!("{low}, [-250, 700, 200, 300, 90000, 0, 100]"),
        ),
        (
            [slab, lip].join(","),
            "[0, 0, 500, 1000, 0, 0, 50]".to_owned(),
        ),
        (
            [slab, disc].join(","),
            format!("{low}, [0, 0, 450, 450, 0, 0, 60]"),
        ),
        (kerb.to_owned(), "[0, 0, 500, 1000, 0, 0, 100]".to_owned()),
        (
            vec![slab]
                .into_iter()
                .chain([step; 17])
                .collect::<Vec<_>>()
                .join(","),
            "[0, 0, 500, 1000, 0, 0, 100]".to_owned(),
        ),
    ] {
        assert_eq!(
            boxes(&shapes, ""),
            Some(solids(&format!("[{rows}]")).unwrap()),
            "{shapes}"
        );
    }
    // With floors of its own it keeps one box, which the import cuts away where they are.
    let floors = r#", "floors": [{"top_mm": 100, "size_mm": [400, 600], "at_mm": [-250, 700]}]"#;
    assert_eq!(
        boxes(&[slab, step].join(","), floors),
        Some(solids(&format!("[{low}]")).unwrap())
    );
}

/// #8371: a creator's kind says what it is as ground cover as a boot kind's entry does, checked the same way;
/// saying it is part of the record, so a new revision.
#[test]
fn a_creators_kind_says_it_is_ground_cover() {
    let with = |ground: &str| {
        let text = format!(
            r#"{{"format": "souls-entry/1", "kind": "yard:prairie", "owner": "thing",
                    "geometry": {{"bounds_mm": [10000, 600, 10000]}}{ground}}}"#
        );
        read(text.as_bytes(), &|_| false)
    };
    let plain = with("").unwrap();
    assert_eq!(plain.cover, None);
    let cover = with(r#", "ground": {"cover": "plants", "palettes": ["meadow"]}"#).unwrap();
    assert_eq!(
        cover.cover,
        Some(crate::world_model::Cover {
            cover: "plants".into(),
            palettes: vec!["meadow".into()]
        })
    );
    assert_ne!(cover.full, plain.full, "a new revision");
    assert_eq!(cover.kind, plain.kind, "its rules are the same");
    for bad in [
        r#", "ground": {"cover": "water"}"#,
        r#", "ground": {"cover": "ground", "palettes": ["Sand"]}"#,
        r#", "ground": {"cover": "ground", "palettes": []}"#,
        r#", "ground": "plants""#,
    ] {
        assert_eq!(with(bad).unwrap_err().0, "kind.invalid", "{bad}");
    }
}

/// #9310: a slot is turned as the thing's own row of it says, a stored one kept when the entry has changed since; with
/// no row, as the entry says; with neither, not at all.
#[test]
fn i9310_a_slot_is_turned_as_its_things_own_row_says_else_as_its_entry_does() {
    let entry = json::parse(
        r#"{"slots": {"near": {"at_mm": [0, 460, -620]}, "far": {"at_mm": [0, 460, 620], "yaw_mdeg": 180000}}}"#,
    )
    .unwrap();
    let with = |rows: Option<Value>| -> BTreeMap<u64, Value> {
        rows.into_iter()
            .map(|r| (crate::select::F_SLOTS, r))
            .collect()
    };
    let turns = |f: &BTreeMap<u64, Value>| [1, 2, 3].map(|n| slot_yaw(f, &entry, n));
    assert_eq!(turns(&with(None)), [0, 180_000, 0]);
    assert_eq!(turns(&with(slots_of(&entry))), [0, 180_000, 0]);
    let row = |n: u64, yaw: Value| {
        Value::Array(vec![
            Value::Uint(n),
            Value::Uint(0),
            Value::Uint(460),
            Value::Uint(620),
            yaw,
            Value::Uint(1),
        ])
    };
    // Placed before its entry turned the far one; and a row turned the other way round.
    let old = Value::Array(vec![row(2, Value::Uint(0)), row(1, Value::Nint(89_999))]);
    assert_eq!(turns(&with(Some(old))), [-90_000, 0, 0]);
}

/// #11741: a place to lie on that was put down before its kind said which way one lies there is turned as the entry
/// says; one turned by its own row, laid on an outline or borrowed with a definition keeps its own.
#[test]
fn i11741_a_lying_place_from_before_its_turn_was_said_is_turned_as_the_entry_says() {
    let entry = json::parse(
        r#"{"slots": {"soak": {"at_mm": [0, 100, 230], "posture": "lie", "yaw_mdeg": 180000}, "sit": {"at_mm": [0, 460, 620], "posture": "sit", "yaw_mdeg": 180000}}}"#,
    )
    .unwrap();
    let rows = |yaw: u64| {
        let row = |n: u64| Value::Array([n, 0, 350, 0, yaw, 1].map(Value::Uint).to_vec());
        Value::Array(vec![row(1), row(2)])
    };
    let mut f = BTreeMap::from([(crate::select::F_SLOTS, rows(0))]);
    let turns = |f: &BTreeMap<u64, Value>| [1, 2].map(|n| slot_yaw(f, &entry, n));
    assert_eq!(turns(&f), [180_000, 0]);
    for own in [crate::select::F_OUTLINE, crate::tree::F_BORROWS] {
        let mut f = f.clone();
        f.insert(own, Value::Uint(1));
        assert_eq!(turns(&f), [0, 0]);
    }
    f.insert(crate::select::F_SLOTS, rows(90_000));
    assert_eq!(turns(&f), [90_000, 90_000]);
}

/// #7748 (review): the engine's definition check refuses what the entry check does: a thing slot of several at one
/// point (`kind.slot-one-point`), places on a body's place or not one each (`kind.slot-places`), and a hang on a
/// body's place or with no size (`kind.slot-hang`); a body's place never gets places or a hang in its row.
#[test]
fn a_creators_slot_of_several_names_its_places_and_only_a_thing_slot_hangs() {
    let kind = |slot: &str| {
        format!(
            r#"{{"format": "souls-entry/1", "kind": "yard:rail", "owner": "thing", "geometry": {{"bounds_mm": [1200, 1000, 600]}}, "slots": {{"s": {slot}}}}}"#
        )
    };
    let named = |slot: &str| {
        read_new(kind(slot).as_bytes(), &|_| false)
            .err()
            .map(|e| e.0)
    };
    let thing =
        r#"{"admits": "thing", "most": 2, "at_mm": [0, 900, 0], "fits_mm": [400, 400, 300]"#;
    assert_eq!(named(&format!(r#"{thing}}}"#)), Some("kind.slot-one-point"));
    // A stored record is read as it stands: the rules bind a new definition only.
    assert!(read(kind(&format!(r#"{thing}}}"#)).as_bytes(), &|_| false).is_ok());
    assert_eq!(
        named(&format!(
            r#"{thing}, "places_mm": [[-200, 900, 0], [-200, 900, 0]]}}"#
        )),
        Some("kind.slot-places")
    );
    assert_eq!(
        named(&format!(r#"{thing}, "places_mm": [[-200, 900, 0]]}}"#)),
        Some("kind.slot-places")
    );
    let good = format!(r#"{thing}, "hang": true, "places_mm": [[-200, 900, 0], [200, 900, 0]]}}"#);
    assert_eq!(named(&good), None);
    let body_place =
        r#"{"admits": "body", "most": 1, "at_mm": [0, 450, 0], "fits_mm": [500, 400, 500]"#;
    assert_eq!(
        named(&format!(r#"{body_place}, "hang": true}}"#)),
        Some("kind.slot-hang")
    );
    assert_eq!(
        named(&format!(r#"{body_place}, "places_mm": [[200, 450, 0]]}}"#)),
        Some("kind.slot-places")
    );
    assert_eq!(
        named(r#"{"admits": "thing", "most": 1, "at_mm": [0, 900, 0], "hang": true}"#),
        Some("kind.slot-hang")
    );
    // A body's place written with either still gets a six-value row (the record read as it stands, not checked).
    let raw = json::parse(&kind(&format!(
        r#"{body_place}, "hang": true, "places_mm": [[200, 450, 0]]}}"#
    )))
    .unwrap();
    let rows = slots_of(&raw).unwrap();
    let Value::Array(rows) = rows else { panic!() };
    assert!(
        matches!(&rows[0], Value::Array(r) if r.len() == 6),
        "{rows:?}"
    );
}

/// #7748: a slot that admits n things gives n distinct places, on a line (a laundry line, which hangs what it holds)
/// and on a slot that is not one (a shop shelf's); a slot of one gives its point alone.
#[test]
fn a_slot_of_n_things_gives_n_distinct_places() {
    let dir = concat!(env!("CARGO_MANIFEST_DIR"), "/../../../content/kinds");
    let read_ =
        |p: &str| json::parse(&std::fs::read_to_string(format!("{dir}/{p}")).unwrap()).unwrap();
    for (file, slot, n, hangs) in [
        ("fibre/laundry_line.json", 1, 3, true),
        ("storage/shop_shelving.json", 2, 8, false),
    ] {
        let entry = read_(file);
        let places = slot_places(&entry, slot).unwrap();
        let apart: std::collections::BTreeSet<_> = places.iter().collect();
        assert_eq!((places.len(), apart.len()), (n, n), "{file}");
        assert_eq!(slot_hangs(&entry, slot), hangs, "{file}");
    }
    let one =
        json::parse(r#"{"slots": {"spot": {"admits": "body", "most": 1, "at_mm": [0, 450, 0]}}}"#)
            .unwrap();
    assert_eq!(slot_places(&one, 1), Some(vec![[0, 450, 0]]));
    assert_eq!(slot_places(&one, 2), None);
}

/// #7307: an activity written as a short file (`tools/entry/activity.mjs`, first key `from`) is defined as it is
/// written, in the creator's own namespace: its roles and how-tos with it, and its meaning the loader's.
#[test]
fn an_activity_from_a_short_file_is_defined_with_its_roles() {
    let dir = concat!(env!("CARGO_MANIFEST_DIR"), "/../../../content/kinds");
    let mut read_ = 0;
    for group in std::fs::read_dir(dir).unwrap() {
        for f in std::fs::read_dir(group.unwrap().path())
            .into_iter()
            .flatten()
        {
            let path = f.unwrap().path();
            if path.extension().is_none_or(|x| x != "json") {
                continue;
            }
            let text = std::fs::read_to_string(&path).unwrap();
            if !text.starts_with("{\n  \"from\": ") {
                continue;
            }
            let mut entry = json::parse(&text).unwrap();
            let Json::Obj(o) = &mut entry else { panic!() };
            for (k, v) in o.iter_mut() {
                if k == "kind" {
                    let name = v.str().unwrap().split_once(':').unwrap().1.to_owned();
                    *v = Json::s(&format!("yard:{name}"));
                }
            }
            // A written entry may stand a body off the thing, which a creator's place may not (#6877): refused by
            // that rule alone, never for a section.
            let d = match read(entry.to_json().as_bytes(), &|_| false) {
                Ok(d) => d,
                Err(("kind.place-outside", _)) => continue,
                Err(e) => panic!("{}: {e:?}", path.display()),
            };
            assert!(d.entry.get("roles").is_some() && d.entry.get("from").is_some());
            read_ += 1;
        }
    }
    assert!(read_ >= 3, "the short files' entries: {read_}");
    let unknown = r#"{"format": "souls-entry/1", "kind": "yard:x", "owner": "thing", "stock": {}}"#;
    assert_eq!(
        read_given(unknown.as_bytes(), &|_| false)
            .err()
            .map(|e| e.0),
        Some("kind.invalid"),
        "a section a creator's kind cannot hold is still refused"
    );
}

/// #11169: a thing of one's own to drive is refused in words that say what to do, defined by hand or brought by a
/// file; without the section it is taken, and what is no such record is refused as before.
#[test]
fn a_creators_own_vehicle_is_told_what_to_do() {
    let cart = |vehicle: &str| {
        format!(
            r#"{{"format":"souls-entry/1","kind":"yard:cart","owner":"thing",{vehicle}"geometry":{{"bounds_mm":[900,1000,2000]}}}}"#
        )
    };
    let driven = cart(r#""vehicle":{"drive":"driver","ground":"level"},"#);
    for read in [read_given, read_new] {
        assert_eq!(
            read(driven.as_bytes(), &|_| false).err(),
            Some(("kind.invalid", OWN_VEHICLE.to_owned()))
        );
        assert!(read(cart("").as_bytes(), &|_| false).is_ok());
        let bare = read(b"eden:cart@12200000000000aa", &|_| false).unwrap_err();
        assert!(bare.1.starts_with("not JSON"), "{bare:?}");
    }
}

/// souls#7921: a role's `turn` is a state field and its value, as a part's `while`, or an enum field one of whose
/// values is the role's name; anything else is refused by its path.
#[test]
fn a_roles_turn_is_a_field_and_a_value() {
    let board = |turn: &str| {
        format!(
            r#"{{"format": "souls-entry/1", "kind": "yard:board", "owner": "thing",
                    "state": {{"side": {{"n": 28, "type": "enum", "values": ["north", "south"], "default": "north", "audience": {{"rule": "everyone"}}}},
                               "lit": {{"n": 29, "type": "bool", "default": false, "audience": {{"rule": "everyone"}}}}}},
                    "links": {{"north": {{"n": 1, "from": "soul", "most": 1}}, "south": {{"n": 2, "from": "soul", "most": 1}}}},
                    "geometry": {{"bounds_mm": [1000, 800, 1000]}},
                    "forms": {{"wave": {{"who": "anyone", "starts": "act", "needs": [], "steps": [], "effects": []}}}},
                    "roles": {{"north": {{"need": "required", "turn": {turn}, "places": {{"in": "here", "within_mm": 1500}}}},
                              "south": {{"need": "required", "places": {{"in": "here", "within_mm": 1500}}}}}}}}"#
        )
    };
    for good in [
        r#"{"field": "side", "is": "north"}"#,
        r#"{"field": "side"}"#,
        r#"{"field": "lit", "is": true}"#,
    ] {
        let r = read(board(good).as_bytes(), &|_| false);
        assert!(r.is_ok(), "{good}: {:?}", r.err());
    }
    for (turn, path) in [
        (r#""side""#, "roles.north.turn"),
        (r#"{"field": "side", "is": "east"}"#, "roles.north.turn.is"),
        (r#"{"field": "lit"}"#, "roles.north.turn.is"),
        (
            r#"{"field": "colour", "is": "north"}"#,
            "roles.north.turn.field",
        ),
        (
            r#"{"field": "side", "is": "north", "when": 1}"#,
            "roles.north.turn.when",
        ),
    ] {
        // As somebody brings it: a world that holds one keeps a word it doesn't know (`super::newer`).
        let why = read_given(board(turn).as_bytes(), &|_| false)
            .err()
            .map(|(n, why)| (n, why.split(':').next().unwrap_or("").to_owned()));
        assert_eq!(why, Some(("kind.invalid", path.to_owned())), "{turn}");
    }
}

/// souls#7922: a role's `leads` names the kind's other roles it leads; anything else is refused by its path.
#[test]
fn a_role_leads_other_roles_by_name() {
    let floor = |leads: &str| {
        format!(
            r#"{{"format": "souls-entry/1", "kind": "yard:floor", "owner": "thing",
                    "links": {{"caller": {{"n": 1, "from": "body", "most": 1}}, "walker": {{"n": 2, "from": "body", "most": 4}}}},
                    "geometry": {{"bounds_mm": [1000, 800, 1000]}},
                    "forms": {{"wave": {{"who": "anyone", "starts": "act", "needs": [], "steps": [], "effects": []}}}},
                    "roles": {{"caller": {{"need": "required", "leads": {leads}, "places": {{"in": "here", "within_mm": 1500}}}},
                              "walker": {{"need": "optional", "places": {{"in": "here", "within_mm": 1500}}}},
                              "now": {{"floor": "caller"}}}}}}"#
        )
    };
    let r = read(floor(r#"["walker"]"#).as_bytes(), &|_| false);
    assert!(r.is_ok(), "{:?}", r.err());
    for (leads, path) in [
        (r#""walker""#, "roles.caller.leads"),
        ("[]", "roles.caller.leads"),
        (r#"["caller"]"#, "roles.caller.leads.0"),
        (r#"["now"]"#, "roles.caller.leads.0"),
        (r#"["dancer"]"#, "roles.caller.leads.0"),
        (r#"["walker", "walker"]"#, "roles.caller.leads.1"),
    ] {
        let why = read(floor(leads).as_bytes(), &|_| false)
            .err()
            .map(|(n, why)| (n, why.split(':').next().unwrap_or("").to_owned()));
        assert_eq!(why, Some(("kind.invalid", path.to_owned())), "{leads}");
    }
}

/// #7307: a record's `from`, `roles` and `howtos` are checked by the format's rules, each fault named by its path.
#[test]
fn an_activitys_sections_are_checked_by_path() {
    let toast = |roles: &str, more: &str| {
        format!(
            r#"{{"format": "souls-entry/1", "kind": "yard:toast", "owner": "thing",
                    "links": {{"host": {{"n": 1, "from": "body", "most": 1}}, "guest": {{"n": 2, "from": "body", "most": 2}},
                              "mic": {{"n": 3, "from": "thing", "most": 1}}, "mics": {{"n": 4, "from": "thing", "most": 2}}}},
                    "slots": {{"head": {{"admits": "body", "most": 1, "at_mm": [0, 0, -900]}}}},
                    "geometry": {{"bounds_mm": [3000, 100, 3000]}},
                    "forms": {{"wave": {{"who": "anyone", "starts": "act", "needs": [], "steps": [], "effects": []}}}},
                    "text": {{"how": "wave"}},
                    "roles": {roles}{more}}}"#
        )
    };
    let good = r#"{"host": {"need": "required", "places": {"in": "this", "slots": ["head"]}},
            "guest": {"need": "optional", "places": {"in": "here", "within_mm": 3000}}, "lasts_s": 90, "across": true}"#;
    assert!(
        read(toast(good, "").as_bytes(), &|_| false).is_ok(),
        "{:?}",
        read(toast(good, "").as_bytes(), &|_| false).err()
    );
    for floor in [r#""host""#, r#""mic""#, r#"{"held": "mic"}"#] {
        let roles = format!(r#"{{"now": {{"floor": {floor}}}}}"#);
        assert!(
            read(toast(&roles, "").as_bytes(), &|_| false).is_ok(),
            "{floor}"
        );
    }
    // As somebody brings it: a world that holds one keeps a word it doesn't know (`super::newer`).
    let refused = |text: String| {
        read_given(text.as_bytes(), &|_| false)
            .err()
            .map(|(n, why)| (n, why.split(':').next().unwrap_or("").to_owned()))
    };
    let why = |path: &str| Some(("kind.invalid", path.to_owned()));
    for (roles, path) in [
        (r#"[]"#, "roles"),
        (
            r#"{"cook": {"need": "required", "places": {"in": "here", "within_mm": 1}}}"#,
            "roles.cook",
        ),
        (
            r#"{"host": {"need": "always", "places": {"in": "this", "slots": ["head"]}}}"#,
            "roles.host.need",
        ),
        (
            r#"{"host": {"need": "required", "colour": 1, "places": {"in": "this", "slots": ["head"]}}}"#,
            "roles.host.colour",
        ),
        (
            r#"{"host": {"need": "required", "least": 2, "places": {"in": "this", "slots": ["head"]}}}"#,
            "roles.host.least",
        ),
        (
            r#"{"host": {"need": "required", "places": {"in": "this", "slots": ["tail"]}}}"#,
            "roles.host.places.slots.0",
        ),
        (
            r#"{"host": {"need": "required", "places": {"in": "there"}}}"#,
            "roles.host.places.in",
        ),
        (
            r#"{"guest": {"need": "optional", "places": {"in": "here", "within_mm": 0}}}"#,
            "roles.guest.places.within_mm",
        ),
        (
            r#"{"guest": {"need": "optional", "places": {"in": "here", "within_mm": 9, "shape": "star"}}}"#,
            "roles.guest.places.shape",
        ),
        (
            r#"{"guest": {"need": "optional", "move": "Wave!", "places": {"in": "here", "within_mm": 9}}}"#,
            "roles.guest.move",
        ),
        (
            r#"{"guest": {"need": "optional", "part": {"act": "sip", "while": {"field": "lit", "is": 1}}, "places": {"in": "here", "within_mm": 9}}}"#,
            "roles.guest.part.while.field",
        ),
        (r#"{"lasts_s": 0}"#, "roles.lasts_s"),
        (r#"{"across": false}"#, "roles.across"),
        (r#"{"across": 1}"#, "roles.across"),
        (r#"{"now": {"floor": "nobody"}}"#, "roles.now.floor"),
        // #8648: a floor that goes with a held thing names one link of most 1 from a thing, and nothing else
        (r#"{"now": {"floor": {"held": "none"}}}"#, "roles.now.floor"),
        (r#"{"now": {"floor": {"held": "host"}}}"#, "roles.now.floor"),
        (r#"{"now": {"floor": {"held": "mics"}}}"#, "roles.now.floor"),
        (r#"{"now": {"floor": {"held": 1}}}"#, "roles.now.floor"),
        (
            r#"{"now": {"floor": {"held": "mic", "or": "host"}}}"#,
            "roles.now.floor",
        ),
        (
            r#"{"Host": {"need": "required", "places": {"in": "this", "slots": ["head"]}}}"#,
            "roles.Host",
        ),
    ] {
        assert_eq!(refused(toast(roles, "")), why(path), "{roles}");
    }
    assert_eq!(
        refused(toast(good, r#", "from": "somewhere/x.json""#)),
        why("from")
    );
    assert!(
        read(
            toast(good, r#", "from": "content/activities/toast.json""#).as_bytes(),
            &|_| false
        )
        .is_ok()
    );
    for (howtos, path) in [
        (
            r#"{"Wave Now!": {"text": "how", "steps": [{"form": "wave"}]}}"#,
            "howtos.Wave Now!",
        ),
        (
            r#"{"wave": {"text": "gone", "steps": [{"form": "wave"}]}}"#,
            "howtos.wave.text",
        ),
        (
            r#"{"wave": {"text": "how", "steps": []}}"#,
            "howtos.wave.steps",
        ),
        (
            r#"{"wave": {"text": "how", "steps": [{"form": "bow"}]}}"#,
            "howtos.wave.steps.0.form",
        ),
    ] {
        assert_eq!(
            refused(toast(good, &format!(r#", "howtos": {howtos}"#))),
            why(path),
            "{howtos}"
        );
    }
    assert!(
        read(
            toast(
                good,
                r#", "howtos": {"wave": {"text": "how", "steps": [{"form": "wave"}]}}"#
            )
            .as_bytes(),
            &|_| false
        )
        .is_ok()
    );
    // Every written entry the format's checker passes passes these rules too.
    let dir = concat!(env!("CARGO_MANIFEST_DIR"), "/../../../content/kinds");
    let mut seen = 0;
    for group in std::fs::read_dir(dir).unwrap() {
        for f in std::fs::read_dir(group.unwrap().path())
            .into_iter()
            .flatten()
        {
            let path = f.unwrap().path();
            if path.extension().is_none_or(|x| x != "json") {
                continue;
            }
            let entry = json::parse(&std::fs::read_to_string(&path).unwrap()).unwrap();
            if entry.get("roles").is_some() || entry.get("howtos").is_some() {
                activity_checked(&entry, None)
                    .unwrap_or_else(|e| panic!("{}: {e:?}", path.display()));
                seen += 1;
            }
        }
    }
    assert!(seen > 10, "{seen}");
}

#[test]
fn a_state_field_numbered_like_a_catalog_field_is_reserved() {
    for n in [109, 110] {
        let text = format!(
            r#"{{"format": "souls-entry/1", "kind": "yard:tag", "owner": "thing",
                    "state": {{"hue": {{"n": {n}, "type": "int", "default": 0}}}}}}"#
        );
        assert_eq!(
            read(text.as_bytes(), &|_| false).err().map(|e| e.0),
            Some("kind.field-reserved"),
            "{n}"
        );
    }
}

#[test]
fn a_value_past_a_kilometre_is_too_large() {
    for row in [
        "[[1000001, 0, 1, 1, 0, 0, 1]]",
        "[[-1000001, 0, 1, 1, 0, 0, 1]]",
        "[[0, 0, 1, 1, 0, 0, 1000001]]",
    ] {
        assert_eq!(solids(row).unwrap_err().0, "kind.too-large", "{row}");
        assert_eq!(
            record(row).err().map(|e| e.0),
            Some("kind.too-large"),
            "{row}"
        );
    }
    assert!(
        solids("[[1000000, 0, 1, 1, 0, 0, 1000000]]").is_ok(),
        "a kilometre is the most"
    );
}

#[test]
fn a_list_not_of_rows_is_refused_not_the_box() {
    for bad in [
        "7",
        "[]",
        "[7]",
        "[[0, 0, 1, 1, 0, 0]]",
        "[[0, 0, 1, 1, 0, 0, \"tall\"]]",
        "[[0, 0, -1, 1, 0, 0, 10]]",
        "[[0, 0, 1, 1, 0, -1, 10]]",
        "[[0, 0, 1, 1, 0, 10, 10]]",
    ] {
        assert_eq!(solids(bad).unwrap_err().0, "kind.invalid", "{bad}");
        assert_eq!(
            record(bad).err().map(|e| e.0),
            Some("kind.invalid"),
            "{bad}"
        );
    }
    // A seeded thing's nine (the import's tag and abs) are named, not read as seven.
    let nine = solids("[[-572, 0, 38, 38, 0, 0, 2438, 0, 0]]").unwrap_err();
    assert_eq!(nine.0, "kind.invalid");
    assert!(nine.1.contains("nine values"), "{}", nine.1);
    // A content entry with such a list gives no solids, not the bounds' box.
    let entry =
        json::parse(r#"{"geometry": {"bounds_mm": [1219, 2438, 76], "solids_mm": [[0, 0, 1]]}}"#)
            .unwrap();
    assert_eq!(solids_of(&entry), None);
}

/// #6877: a creator's place for a body lies on its thing and every length of it is bounded, or the record is refused by name.
#[test]
fn a_creators_body_place_lies_within_its_bounds_and_its_lengths_are_bounded() {
    let place = |bounds: &str, at: &str, front: &str, more: &str| {
        let text = format!(
            r#"{{"format": "souls-entry/1", "kind": "yard:perch", "owner": "thing", {bounds}
                    "points": {{"front": {{"role": "stand", "at_mm": {front}}}}},
                    "slots": {{"rest": {{"admits": "body", "posture": "sit", "most": 1, "at_mm": {at},
                                         "stand": "front"{more}}}}}}}"#
        );
        read(text.as_bytes(), &|_| false)
            .map(|_| ())
            .map_err(|e| e.0)
    };
    let b = r#""geometry": {"bounds_mm": [440, 900, 440]},"#;
    assert_eq!(place(b, "[0, 450, 10]", "[0, 0, 500]", ""), Ok(()));
    // At the edge of the box, and its top: taken. The stand point is off the thing, as a chair's is.
    assert_eq!(place(b, "[220, 900, -220]", "[0, 0, 500]", ""), Ok(()));
    for (at, why) in [
        ("[221, 450, 0]", "past x"),
        ("[0, 450, -221]", "past z"),
        ("[0, 901, 0]", "above the top"),
        ("[0, -1, 0]", "below the foot"),
    ] {
        assert_eq!(
            place(b, at, "[0, 0, 500]", ""),
            Err("kind.place-outside"),
            "{why}"
        );
    }
    assert_eq!(
        place("", "[0, 450, 10]", "[0, 0, 500]", ""),
        Err("kind.place-outside"),
        "no bounds"
    );
    // A length past a kilometre, anywhere the world reads one, never reaches its µm arithmetic.
    for (at, front, more) in [
        ("[9223372036854775807, 450, 0]", "[0, 0, 500]", ""),
        ("[0, 450, 0]", "[0, 0, -9223372036854775807]", ""),
        (
            "[0, 450, 0]",
            "[0, 0, 500]",
            r#", "apart_mm": 9223372036854775807"#,
        ),
        (
            "[0, 450, 0]",
            "[0, 0, 500]",
            r#", "fits_mm": [1000001, 10, 10]"#,
        ),
    ] {
        assert_eq!(
            place(b, at, front, more),
            Err("kind.too-large"),
            "{at} {front} {more}"
        );
    }
    // The space a slot's other bodies take lies on the thing too: centred on its point, within the bounds.
    assert_eq!(
        place(
            b,
            "[0, 450, 0]",
            "[0, 0, 500]",
            r#", "fits_mm": [440, 10, 440]"#
        ),
        Ok(())
    );
    for (at, fits) in [
        ("[0, 450, 0]", "[441, 10, 100]"),
        ("[0, 450, 0]", "[100, 10, 441]"),
        ("[100, 450, 0]", "[300, 10, 100]"),
        ("[0, 450, 0]", "[1000000, 10, 1000000]"),
    ] {
        assert_eq!(
            place(b, at, "[0, 0, 500]", &format!(r#", "fits_mm": {fits}"#)),
            Err("kind.place-outside"),
            "{at} {fits}"
        );
    }
    // Boarded from at most 4 m off; farther is refused by name, never searched.
    assert_eq!(
        place(b, "[0, 450, 0]", "[0, 0, 500]", r#", "board_mm": 4000"#),
        Ok(())
    );
    for board in ["4001", "1000000", "-1"] {
        assert_eq!(
            place(
                b,
                "[0, 450, 0]",
                "[0, 0, 500]",
                &format!(r#", "board_mm": {board}"#)
            ),
            Err("kind.board-too-far"),
            "{board}"
        );
    }
    assert_eq!(
        place(b, "[0, 450, 0]", "[0, 0, 500]", r#", "board_mm": 1000001"#),
        Err("kind.too-large")
    );
    assert_eq!(
        place(b, "[0, 450]", "[0, 0, 500]", ""),
        Err("kind.invalid"),
        "a point is three numbers"
    );
}

/// #7373: a place's line of holds lies on its thing and rises from the floor to the place hold by hold, each step
/// at most [`HOLD_STEP_MOST_MM`]; or the record is refused by name.
#[test]
fn a_places_line_of_holds_rises_hold_by_hold_on_its_thing() {
    let place = |holds: &str| {
        let text = format!(
            r#"{{"format": "souls-entry/1", "kind": "yard:steps", "owner": "thing",
                    "geometry": {{"bounds_mm": [600, 2000, 900]}},
                    "points": {{"foot": {{"role": "stand", "at_mm": [0, 0, 700]}}}},
                    "slots": {{"top": {{"admits": "body", "posture": "sit", "at_mm": [0, 1550, 0],
                                        "stand": "foot", "holds_mm": {holds}}}}}}}"#
        );
        read(text.as_bytes(), &|_| false)
            .map(|_| ())
            .map_err(|e| e.0)
    };
    assert_eq!(
        place("[[0, 350, 290], [0, 750, 215], [0, 1150, 145]]"),
        Ok(())
    );
    for (holds, why) in [
        ("[]", "no holds"),
        ("[[0, 650, 290], [0, 1150, 145]]", "a first step of 650 mm"),
        (
            "[[0, 350, 290], [0, 750, 215]]",
            "800 mm from the top hold to the place",
        ),
        (
            "[[0, 350, 290], [0, 350, 215], [0, 1150, 145]]",
            "two holds level",
        ),
        (
            "[[0, 0, 290], [0, 500, 215], [0, 1000, 145]]",
            "a hold on the floor",
        ),
        (
            "[[0, 350, 290], [0, 750, 451], [0, 1150, 145]]",
            "past the bounds",
        ),
    ] {
        assert_eq!(place(holds), Err("kind.holds-not-a-line"), "{why}");
    }
    assert_eq!(
        place("[[0, 350]]"),
        Err("kind.invalid"),
        "a hold is three numbers"
    );
}

/// #7525: a line may name grips, points only the hands hold, on its thing and clear of the line the feet take; one
/// in the body's path, off the thing, or on a place with no holds is refused by name. A bunk's upper berth, its
/// ladder at the berth's foot and a guard rail along the berth's edge: no ladder's own rails.
#[test]
fn a_lines_grips_lie_on_its_thing_clear_of_the_feet() {
    let bunk = |holds: &str, grips: &str| {
        let text = format!(
            r#"{{"format": "souls-entry/1", "kind": "yard:bunk", "owner": "thing",
                    "geometry": {{"bounds_mm": [900, 2000, 2000]}},
                    "points": {{"foot": {{"role": "stand", "at_mm": [0, 0, 850]}}}},
                    "slots": {{"berth": {{"admits": "body", "posture": "lie", "at_mm": [0, 1430, 0],
                                          "stand": "foot"{holds}{grips}}}}}}}"#
        );
        read(text.as_bytes(), &|_| false)
            .map(|_| ())
            .map_err(|e| e.0)
    };
    let rungs = r#", "holds_mm": [[0, 300, 400], [0, 700, 400], [0, 1100, 400]]"#;
    // the guard rail at the berth's edge over the ladder, 300 mm over the mattress
    assert_eq!(bunk(rungs, r#", "grips_mm": [[0, 1730, 150]]"#), Ok(()));
    // along the edge, 800 mm across from the rungs it is held from: out of an arm's reach
    assert_eq!(
        bunk(rungs, r#", "grips_mm": [[0, 1730, -400]]"#),
        Err("kind.grip-out-of-reach")
    );
    // 500 mm across from the top rung, the most a hand reaches; 501, refused
    assert_eq!(bunk(rungs, r#", "grips_mm": [[0, 1730, 900]]"#), Ok(()));
    assert_eq!(
        bunk(rungs, r#", "grips_mm": [[0, 1730, 901]]"#),
        Err("kind.grip-out-of-reach")
    );
    // the review's loft: a back rail in reach from the place only, which the entry accepts and the engine takes
    // only from the place (sim `a_grip_far_across_from_the_feet_is_not_taken_until_it_is_in_reach`)
    let loft = r#"{"format": "souls-entry/1", "kind": "yard:loft", "owner": "thing",
            "geometry": {"bounds_mm": [1000, 2800, 2000]},
            "points": {"foot": {"role": "stand", "at_mm": [0, 0, 900]}},
            "slots": {"top": {"admits": "body", "posture": "stand", "at_mm": [0, 1500, 100], "stand": "foot",
                              "holds_mm": [[0, 400, 600], [0, 800, 600], [0, 1200, 600]],
                              "grips_mm": [[0, 2500, -400]]}}}"#;
    assert_eq!(
        read(loft.as_bytes(), &|_| false)
            .map(|_| ())
            .map_err(|e| e.0),
        Ok(())
    );
    assert_eq!(bunk(rungs, ""), Ok(()), "no grips: as before");
    for (grips, why) in [
        ("[[0, 1100, 400]]", "on a rung"),
        ("[[0, 900, 400]]", "between two rungs"),
        ("[[80, 1430, 0]]", "beside the place"),
        ("[[0, 100, 700]]", "on the way from the stand point"),
        ("[[0, 2100, 0]]", "above the bounds"),
        ("[[0, 1730, 1001]]", "past the bounds"),
    ] {
        assert_eq!(
            bunk(rungs, &format!(r#", "grips_mm": {grips}"#)),
            Err("kind.grip-in-path"),
            "{why}"
        );
    }
    assert_eq!(
        bunk("", r#", "grips_mm": [[0, 1730, 150]]"#),
        Err("kind.holds-not-a-line"),
        "grips with no holds"
    );
    assert_eq!(
        bunk(rungs, r#", "grips_mm": [[0, 1730]]"#),
        Err("kind.invalid"),
        "a grip is three numbers"
    );
}
