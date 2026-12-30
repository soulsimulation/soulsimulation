//! #12205: a hall where somebody has lectured gets the release's lecture. The lecture it was made with counts down an hour
//! in a field of its own, which the release's no longer has; each one put down has a value of it for good. That value stays
//! in its thing, read by nobody, once nobody stands at the lectern; what the new entry still has stays as it was. On the way
//! back to the build before, the old lecture finds it again.

use super::member_bay::edit_from;
use super::mended_fork::{files, goes_back, library};
use super::mended_rounds::{
    Lives, been_open, from_its_first_record, killed_on_its_way, made_with, opens,
};
use super::turned::{same, state, twin};
use super::*;

const HALL: &str = "eden:hall_lecture";
/// Another kind with the same fields, so that each of the two old entries says the name of the field the other loses.
const YARD: &str = "eden:trial_lecture";
const AT_HALL: (i64, i64) = (0, 0);
const AT_YARD: (i64, i64) = (0, 12);
/// The numbers of the field that stays and of the one that goes.
const PHASE: u64 = 28;
const LEFT_US: u64 = 29;

/// The lecture as it ships, and as it was before #6375: it counts down, lapses, and never says that it is over.
fn lectures() -> [Vec<(&'static str, String)>; 2] {
    let root =
        Path::new(env!("CARGO_MANIFEST_DIR")).join("../../../content/kinds/hall/lecture.json");
    let new = std::fs::read_to_string(root).unwrap();
    let mut old = new.clone();
    for (is, was) in [
        (r#""speaking", "ended"]"#, r#""speaking"]"#),
        (
            r#""audience": { "rule": "everyone" } }
  },
  "links""#,
            r#""audience": { "rule": "everyone" } },
    "left_us": { "n": 29, "type": "timed", "unit": "us", "default": { "value": 3600000000, "per_s": -1000000, "set_us": 0 }, "min": 0, "audience": { "rule": "everyone" } }
  },
  "links""#,
        ),
        (
            r#""stage": "phase" }"#,
            r#""stage": "phase", "ends": "left_us" }"#,
        ),
        (
            r#""event": "left_the_lectern" },
        { "change": "set", "field": "phase", "to": "ended", "event": "lecture_ended" }"#,
            r#""event": "left_the_lectern" }"#,
        ),
        (
            r#""event": "stood_up" }
      ]
    }
  },"#,
            r#""event": "stood_up" }
      ]
    },
    "lapse": {
      "who": "world", "starts": "timer",
      "needs": [{ "need": "state", "field": "left_us", "at_most": 0 }, { "need": "unlinked", "link": "speaker" }],
      "steps": [], "effects": [{ "change": "remove", "what": "this", "event": "lapsed" }]
    }
  },"#,
        ),
    ] {
        assert_eq!(old.matches(is).count(), 1, "{is}");
        old = old.replace(is, was);
    }
    let both = |text: String| {
        let yard = text.replace(HALL, YARD);
        vec![("lecture.json", text), ("trial.json", yard)]
    };
    [both(old), both(new)]
}

fn a_lecture_moves(tag: &str, from_a_template: bool) {
    let d = scratch(tag);
    let [old, new] = lectures();
    let old = library(&d.join("old"), &old);
    let release = library(&d.join("release"), &new);
    let make = if from_a_template {
        made_with
    } else {
        been_open
    };
    let (w, author) = make(&d, &old, this_build());
    let first = twin(&d, &w, "first");
    let made = files(&w.dir.join("entries"));
    let show = replica::world_model::show;
    let fields = |w: &Seeded, thing: Id| state(w).nodes[&thing].fields.clone();
    // Whoever stepped down still walks a little: the world is stopped with everybody at rest.
    let at_rest = || bodies_settled(&w, &[0, 1].map(|n| body_of(&w, w.souls[n])), tag);
    let word = |v: &str| Some(Value::Text(Name::new(&format!("eden:{v}")).unwrap()));

    // Two lectures, one of them given; then somebody else stands at its lectern as the release comes.
    let (mut l, _) = opens(&d, &w, "s0", 20);
    let (_, rules) = served_copy(&w);
    let put = |kind: &str, at: (i64, i64), first: u64| {
        let op = on_ground(&w, &rules, kind, (at.0 * M, at.1 * M));
        let named = edit_from(&w, &d.join("s0"), author, first, &[op], false);
        *named.values().next().unwrap()
    };
    let (hall, yard) = (put(HALL, AT_HALL, 1), put(YARD, AT_YARD, 30));
    assert_ne!(hall, yard);
    l.goes(&w, &[0, 1], AT_HALL);
    l.ok(0, "eden:take_the_lectern", hall);
    l.ok(0, "eden:step_down", hall);
    l.ok(1, "eden:take_the_lectern", hall);
    let plan = |act: &str| {
        let (code, said) = entries_cmd(act, &w.dir, &release);
        assert_eq!(code, 0, "{said}");
        said
    };
    let said = plan("plan");
    let waits = format!(
        "{HALL} waits until who is named above is gone; the next release after that brings it; "
    );
    assert!(said.contains(&waits), "{said}");
    let at = format!(
        "(souls:body) is in it at {}, which has a value of it",
        show(hall)
    );
    let held = |kind: &str, why: &str| {
        let line =
            format!("kept: entries.state-removed: w: {kind}: state field left_us is gone, and ");
        said.lines()
            .any(|l| l.starts_with(&line) && l.contains(why))
    };
    assert!(held(HALL, &at), "{said}");
    // The other's old entry says the name, and is the world's for as long as this one is.
    assert!(
        held(
            YARD,
            "eden:hall_lecture, which the world keeps, may read it"
        ),
        "{said}"
    );

    // Nobody there: both come, and the plan names what stays unread.
    l.ok(1, "eden:step_down", hall);
    let said = plan("stage");
    assert!(!said.contains("kept: "), "{said}");
    assert!(said.contains("2 changed and 0 added staged"), "{said}");
    for (kind, thing) in [(HALL, hall), (YARD, yard)] {
        let line = format!(
            "entries: w: state field gone, its value stays in 1 thing and nobody reads it any more ({}): {kind}: left_us\n",
            show(thing)
        );
        assert!(said.contains(&line), "{said}");
    }

    // Somebody is back at the lectern before the restart: its start asks once more and keeps both.
    l.ok(0, "eden:take_the_lectern", hall);
    at_rest();
    l.stops();
    supervisor::deploy::swap_entries(&w.dir, true).unwrap();
    let was = state(&w);
    let (mut l, said) = opens(&d, &w, "s1", 200);
    let said = said.join("\n");
    assert!(said.contains(&at), "{said}");
    assert_eq!(files(&w.dir.join("entries")), made, "{said}");
    l.ok(0, "eden:step_down", hall);
    plan("stage");
    at_rest();
    l.stops();
    supervisor::deploy::swap_entries(&w.dir, true).unwrap();
    assert!(was.nodes[&hall].fields.contains_key(&LEFT_US));

    // From its checkpoint, from its first record and after starts killed on their way, the same world on the release's
    // entries: the value lies where it lay, and the one of the field that stays is untouched.
    let was = state(&w);
    let again = from_its_first_record(&d, &w, &first, "again");
    let shaken = twin(&d, &w, "shaken");
    assert!(killed_on_its_way(&d, &shaken) > 3);
    let new = files(&w.dir.join("entries"));
    let kinds = |e: &BTreeMap<String, Vec<u8>>| {
        e.values()
            .filter(|e| !made.values().any(|m| m == *e))
            .count()
    };
    assert_eq!(kinds(&new), 2, "both are the release's");
    for (tag, w) in [("a", &w), ("b", &again), ("c", &shaken)] {
        let (l, said) = opens(&d, w, tag, 300);
        l.stops();
        same(w, &format!("{tag}: {}", said.join("\n")), &was, &state(w));
        assert_eq!(files(&w.dir.join("entries")), new, "{tag}");
        let is = fields(w, hall);
        assert_eq!(is.get(&LEFT_US), was.nodes[&hall].fields.get(&LEFT_US));
        assert_eq!(
            is.get(&PHASE),
            word("speaking").as_ref(),
            "{tag}: as it was left"
        );
    }

    // A lecture on the release's entry is over when its speaker steps down, and stays so after a start.
    let (mut l, _) = opens(&d, &w, "s2", 400);
    l.goes(&w, &[0], AT_HALL);
    l.ok(0, "eden:take_the_lectern", hall);
    l.ok(0, "eden:step_down", hall);
    at_rest();
    l.stops();
    let was = state(&w);
    assert_eq!(fields(&w, hall).get(&PHASE), word("ended").as_ref());
    let again = from_its_first_record(&d, &w, &first, "later");
    for (tag, w) in [("d", &w), ("e", &again)] {
        let (l, said) = opens(&d, w, tag, 500);
        l.stops();
        same(w, &format!("{tag}: {}", said.join("\n")), &was, &state(w));
    }
    // Nothing is left to say to the next release.
    let said = plan("plan");
    assert!(
        !said.contains("left_us") && !said.contains("kept: "),
        "{said}"
    );
    let _ = std::fs::remove_dir_all(&d);
}

#[test]
fn i12205_a_lecture_somebody_gave_gets_the_releases_entry() {
    a_lecture_moves("r12205", false);
}

#[test]
fn i12205_so_does_one_in_a_world_made_from_a_template() {
    a_lecture_moves("r12205fork", true);
}

/// A release whose lecture lost the field and has a section the build before cannot read: on the way back that lecture is
/// the old one again, though one that was given has a value of the field, and somebody gives the next.
#[test]
fn i12205_a_lecture_that_moved_goes_back_and_is_given_again() {
    let d = scratch("r12205back");
    let [_, new] = lectures();
    let text = |sections: &str| new[0].1.replacen('{', &format!("{{ {sections}"), 1);
    let left_us = r#""state": {
    "left_us": { "n": 29, "type": "timed", "unit": "us", "default": { "value": 3600000000, "per_s": -1000000, "set_us": 0 }, "min": 0, "audience": { "rule": "everyone" } },"#;
    let had = text("").replacen(r#""state": {"#, left_us, 1);
    assert_ne!(had, text(""));
    let old = library(&d.join("old"), &[("lecture.json", had)]);
    let newer = text(r#""from": "a newer release", "#);
    let release = library(&d.join("release"), &[("lecture.json", newer)]);
    let (w, author) = been_open(&d, &old, this_build());
    let made = files(&w.dir.join("entries"));
    let at_rest = || bodies_settled(&w, &[body_of(&w, w.souls[0])], "back");
    let given = |l: &mut Lives, hall: Id| {
        l.goes(&w, &[0], AT_HALL);
        l.ok(0, "eden:take_the_lectern", hall);
        l.ok(0, "eden:step_down", hall);
    };

    let (mut l, _) = opens(&d, &w, "s0", 20);
    let (_, rules) = served_copy(&w);
    let op = on_ground(&w, &rules, HALL, (0, 0));
    let named = edit_from(&w, &d.join("s0"), author, 1, &[op], false);
    let hall = *named.values().next().unwrap();
    given(&mut l, hall);
    let (code, said) = entries_cmd("stage", &w.dir, &release);
    assert_eq!(code, 0, "{said}");
    assert!(said.contains("its value stays in 1 thing"), "{said}");
    at_rest();
    l.stops();
    supervisor::deploy::swap_entries(&w.dir, true).unwrap();
    supervisor::deploy::note_kept(&w.dir, entries_back::OLD, entries_back::NEW).unwrap();
    let (mut l, _) = opens(&d, &w, "s1", 200);
    given(&mut l, hall);
    at_rest();
    l.stops();
    let was = state(&w);

    let before = entries_back::old_build(&d.join("before"), true);
    let (code, said) = entries_back::done(entries_back::back(&w.dir, &before, &d.join("room")));
    assert_eq!(code, 0, "{said}");
    assert!(said.contains(&format!(": put back {HALL} ")), "{said}");
    assert!(!said.contains("kept: "), "{said}");
    goes_back(&w.dir);
    assert_eq!(files(&w.dir.join("entries")), made);
    let (mut l, said) = opens(&d, &w, "s2", 300);
    same(&w, &said.join("\n"), &was, &state(&w));
    assert!(state(&w).nodes[&hall].fields.contains_key(&LEFT_US));
    given(&mut l, hall);
    l.stops();
    let _ = std::fs::remove_dir_all(&d);
}
