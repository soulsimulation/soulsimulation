use super::*;

fn named(name: &str) -> Named {
    let mut module = vec![SHA2_256, 32];
    module.extend(sha256(name.as_bytes()));
    Named {
        name: Name::new(name).unwrap(),
        module,
    }
}

fn word(name: &str, more: &str) -> Json {
    let module = to_hex(&named(name).module);
    let text = format!(
        r#"{{"addons":{{"weather":{{"name":"{name}","module":"{module}","on_since":"2026-12-26"{more}}}}}}}"#
    );
    json::parse(&text).unwrap()
}

#[test]
fn the_state_says_used_skipped_and_what_is_asked_for_next() {
    let rain = Some(Some(named("rain")));
    let used = word("rain", "");
    let skipped = word(
        "rain",
        r#","skipped_since":"2026-12-27","because":"hatch-trapped: x""#,
    );
    let none = json::parse("{}").unwrap();
    let copied = r#"{"addons":{"weather":{"name":"rain","left_off":true}}}"#;
    let copied = json::parse(copied).unwrap();
    let left_off = "weather: the core's own; the rule rain of the world this one was copied from is left off, `worldd \
                    addon --dir <this world's folder> --weather rain.wasm` adds it from the next start, with the file \
                    from whoever made that world";
    let added = format!("{left_off}; asked for from the next start: rain");
    for (wish, told, want) in [
        (
            &None,
            None,
            "weather: the core's own (the world has not run yet)",
        ),
        (
            &rain,
            Some((&used, 1)),
            "weather: rain, used since 2026-12-26",
        ),
        (
            &rain,
            Some((&skipped, 1)),
            "weather: rain, skipped since 2026-12-27, because hatch-trapped: x; the core's own weather instead",
        ),
        (
            &rain,
            Some((&none, 1)),
            "weather: the core's own; asked for from the next start: rain",
        ),
        (
            &Some(None),
            Some((&used, 90)),
            "weather: rain, used since 2026-12-26 (the world does not run; its last word, 90 s ago); asked for from the \
             next start: the core's own",
        ),
        (&Some(None), Some((&none, 1)), "weather: the core's own"),
        (&None, Some((&copied, 1)), left_off),
        (&rain, Some((&copied, 1)), &added),
    ] {
        assert_eq!(stands(Question::Weather, wish, told), want);
    }
}

#[test]
fn a_wish_is_a_rule_none_or_nothing() {
    let of = |addons: &str| {
        wished(
            &json::parse(&format!("{{{addons}}}")).unwrap(),
            Question::Weather,
        )
    };
    let rain = named("rain");
    let asked = format!(
        r#""addons":{{"weather":{{"name":"rain","module":"{}"}}}}"#,
        to_hex(&rain.module)
    );
    assert_eq!(of(""), Ok(None));
    assert_eq!(of(r#""addons":{}"#), Ok(None));
    assert_eq!(of(r#""addons":{"weather":"none"}"#), Ok(Some(None)));
    assert_eq!(of(&asked), Ok(Some(Some(rain))));
    for bad in [
        r#""addons":{"weather":"rain"}"#,
        r#""addons":{"weather":{"name":"ra in","module":"12"}}"#,
        r#""addons":{"weather":{"name":"7rain","module":"12"}}"#,
        r#""addons":{"weather":{"name":"rain","module":"xy"}}"#,
    ] {
        assert!(of(bad).is_err(), "{bad}");
    }
}

/// #10895: a panic under the interpreter is a rule's failure like any other, never its world's.
#[test]
fn a_panic_is_a_failure_like_any_other() {
    let said = guarded(|| -> Result<(), Refusal> { panic!("as wasmi might") });
    assert!(said.unwrap_err().starts_with("addon-panicked"));
}
