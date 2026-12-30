//! #12025: a world made from a template (`worldd fork`) takes a release's entry whose roles changed. An activity's hash is
//! its roles', and the world's header names the old one for ever; its start takes this build's activity by that name, as
//! any other world's start does. Here with a board two sit at and a class two are in while the release comes: one role
//! more, one fewer, and one renamed.

use super::member_bay::place;
use super::mended_fork::{as_made_from_a_template, files, goes_back, library};
use super::turned::{same, state, twin};
use super::*;

const BOARD: &str = "eden:trial_board";
const CLASS: &str = "eden:trial_class";
/// Where the board stands and where the class is held (m).
const AT_BOARD: (i64, i64) = (0, 0);
const AT_CLASS: (i64, i64) = (0, 12);

/// A board with a seat, a link and a role for each of `sides`, the first two needed.
fn board(sides: &[&str]) -> String {
    let each = |f: &dyn Fn(usize, &str) -> String| {
        let all: Vec<String> = sides.iter().enumerate().map(|(i, s)| f(i, s)).collect();
        all.join(", ")
    };
    let spot = |i: usize, far: i64| [(0, -far), (0, far), (far, 0)][i];
    let need = |i: usize| if i < 2 { "required" } else { "optional" };
    format!(
        r#"{{ "format": "souls-entry/1", "kind": "{BOARD}", "owner": "thing", "text": {{ "card": "A board." }},
  "links": {{ {} }}, "points": {{ {} }}, "slots": {{ {} }}, "roles": {{ {} }}, "forms": {{ {}, {} }},
  "geometry": {{ "bounds_mm": [700, 940, 700] }} }}"#,
        each(&|i, s| format!(
            r#""{s}": {{ "n": {}, "from": "soul", "most": 1, "audience": {{ "rule": "everyone" }} }}"#,
            i + 1
        )),
        each(&|i, s| {
            let (x, z) = spot(i, 1100);
            format!(r#""{s}_stand": {{ "role": "stand", "at_mm": [{x}, 0, {z}] }}"#)
        }),
        each(&|i, s| {
            let (x, z) = spot(i, 580);
            format!(
                r#""{s}_seat": {{ "admits": "body", "posture": "sit", "most": 1, "at_mm": [{x}, 460, {z}],
    "stand": "{s}_stand" }}"#
            )
        }),
        each(&|i, s| format!(
            r#""{s}": {{ "need": "{}", "places": {{ "in": "this", "slots": ["{s}_seat"], "posture": "sit" }} }}"#,
            need(i)
        )),
        each(&|_, s| format!(
            r#""play_{s}": {{ "who": "anyone", "starts": "act",
    "needs": [{{ "need": "unlinked", "link": "{s}" }}, {{ "need": "slot_free", "slot": "{s}_seat" }}],
    "steps": [{{ "step": "walk_to", "point": "{s}_seat" }}, {{ "step": "sit", "slot": "{s}_seat" }}],
    "effects": [{{ "change": "link", "link": "{s}", "from": "actor", "event": "took_{s}" }},
      {{ "change": "reparent", "what": "actor", "into": "{s}_seat", "event": "sat_down" }}] }}"#
        )),
        each(&|_, s| format!(
            r#""leave_{s}": {{ "who": {{ "link": "{s}" }}, "starts": "act", "needs": [], "steps": [{{ "step": "rise" }}],
    "effects": [{{ "change": "unlink", "link": "{s}", "from": "actor", "event": "left_{s}" }},
      {{ "change": "reparent", "what": "actor", "into": "here", "event": "stood_up" }}] }}"#
        )),
    )
}

/// A class held on the open ground, with a role for each of `parts`, the first two needed.
fn class(parts: &[&str]) -> String {
    let each = |f: &dyn Fn(usize, &str) -> String| {
        let all: Vec<String> = parts.iter().enumerate().map(|(i, s)| f(i, s)).collect();
        all.join(", ")
    };
    format!(
        r#"{{ "format": "souls-entry/1", "kind": "{CLASS}", "owner": "thing", "text": {{ "card": "A class." }},
  "links": {{ {} }}, "roles": {{ {} }}, "forms": {{}}, "motion": {{ "how": "fixed" }}, "loose": {{ "ever": true }},
  "geometry": {{ "bounds_mm": [3000, 100, 3000] }} }}"#,
        each(&|i, s| format!(
            r#""{s}": {{ "n": {}, "from": "body", "most": 1, "audience": {{ "rule": "everyone" }} }}"#,
            i + 1
        )),
        each(&|i, s| format!(
            r#""{s}": {{ "need": "{}", "places": {{ "in": "here", "within_mm": 5000 }} }}"#,
            if i < 2 { "required" } else { "optional" }
        )),
    )
}

/// The world served, with a hand for each of its Souls.
pub(super) struct Lives {
    pub(super) served: Served,
    pub(super) hands: Vec<Hand>,
}

impl Lives {
    pub(super) fn ok(&mut self, n: usize, verb: &str, on: Id) {
        self.with(n, verb, on, BTreeMap::new());
    }

    pub(super) fn with(&mut self, n: usize, verb: &str, on: Id, more: BTreeMap<u64, Value>) -> Got {
        let got = self.hands[n].act(verb, on, more);
        assert_eq!(got.kind, 1, "{verb} by {n}: {got:?}");
        got
    }

    /// Souls `of` walk to `at`, side by side.
    pub(super) fn goes(&mut self, w: &Seeded, of: &[usize], at: (i64, i64)) {
        for (n, x) in of.iter().zip([-1, 1]) {
            let h = &mut self.hands[*n];
            h.walk_to(w.ground, v3((at.0 + x) * M, 0, (at.1 + 4) * M));
            let got = socket_end(&mut h.s);
            assert_eq!(got.kind, 1, "to {at:?}: {got:?}");
        }
    }

    /// Souls `of` begin a round of the activity `kind` on the ground, each in its role.
    pub(super) fn round(&mut self, w: &Seeded, kind: &str, of: [(usize, &str); 2]) -> Id {
        let named = BTreeMap::from([(1, pinned_activity(w, kind))]);
        let got = self.with(of[0].0, "activity:propose", w.ground, named);
        let round = created_by(w, &got.entries, &format!("{kind}@"));
        for (n, role) in of {
            let role = Value::Text(Name::new(role).unwrap());
            self.with(n, "activity:join", round, BTreeMap::from([(1, role)]));
        }
        self.ok(of[0].0, "activity:start", round);
        round
    }

    /// The world is told to stop, as its unit tells it.
    pub(super) fn stops(mut self) {
        let pid = self.served.child.id().to_string();
        let told = Command::new("kill").args(["-TERM", &pid]).status();
        assert!(told.unwrap().success());
        self.served.child.wait().unwrap();
    }
}

/// `w` opened at the socket `tag`, and all it said until it listened; each Soul's next act has the number `from`.
pub(super) fn opens(d: &Path, w: &Seeded, tag: &str, from: u64) -> (Lives, Vec<String>) {
    let socket = d.join(tag);
    let served = serve_args(w, &socket, None, &["--checkpoint-every", "1"], &[]);
    let mut said = Vec::new();
    loop {
        let l = served.lines.recv_timeout(Duration::from_secs(120));
        let l = l.unwrap_or_else(|e| panic!("{tag}: {e}: it said {said:#?}"));
        said.push(l.clone());
        if l.starts_with("listening ") {
            break;
        }
    }
    let hand = |s: &Id| {
        let mut h = Hand::new(&socket, w, *s);
        h.sequence = from;
        h
    };
    let hands = w.souls.iter().map(hand).collect();
    (Lives { served, hands }, said)
}

/// The same world with nothing but its first checkpoint, `first`: its start goes through every record.
pub(super) fn from_its_first_record(d: &Path, w: &Seeded, first: &Seeded, name: &str) -> Seeded {
    let again = twin(d, w, name);
    for f in ["checkpoints", "views"] {
        let _ = std::fs::remove_dir_all(again.dir.join(f));
    }
    let (from, to) = (first.dir.join("checkpoints"), again.dir.join("checkpoints"));
    let done = Command::new("cp").arg("-R").arg(from).arg(to).status();
    assert!(done.unwrap().success());
    again
}

/// Starts `w` over and over, each time killed a few lines further on, until one would have listened.
pub(super) fn killed_on_its_way(d: &Path, w: &Seeded) -> usize {
    for n in 1.. {
        let served = serve_args(w, &d.join("k"), None, &["--checkpoint-every", "1"], &[]);
        for _ in 0..n * 2 {
            let l = served.lines.recv_timeout(Duration::from_secs(120)).unwrap();
            if l.starts_with("listening ") {
                return n;
            }
        }
        drop(served);
    }
    unreachable!()
}

/// What a release's roles do to a board two sit at and to a class two are in.
struct Release {
    tag: &'static str,
    /// The board's sides and the class's parts as the world has them; the second of each is taken by somebody.
    had: [&'static [&'static str]; 2],
    sides: &'static [&'static str],
    parts: &'static [&'static str],
    /// What the first start on it says of each kind it keeps as it was: why, the kind, and what goes.
    keeps: &'static [(&'static str, &'static str, &'static str)],
}

fn text(sides: &[&str], parts: &[&str]) -> [(&'static str, String); 2] {
    [("board.json", board(sides)), ("class.json", class(parts))]
}

/// A world seeded with `old` that has been open, as `worldd fork` makes one from a template; and its creator.
pub(super) fn made_with(d: &Path, old: &Path, build: &Path) -> (Seeded, (Id, Actor)) {
    let made = been_open(d, old, build);
    as_made_from_a_template(&made.0.dir);
    made
}

/// A world seeded with `old` that has been open, and its creator.
pub(super) fn been_open(d: &Path, old: &Path, build: &Path) -> (Seeded, (Id, Actor)) {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../..");
    let facts = std::fs::read_to_string(root.join("worlds/templates/empty/facts.json")).unwrap();
    let w = seed_by(build, d, &facts, 4, (0, 6), Some(old));
    let author = creator(0xc7);
    static_creator(&w, author.0);
    // One made from a template has a checkpoint from its first moment.
    let s = serve_by(
        build,
        &w,
        &d.join("s"),
        None,
        &["--checkpoint-every", "1"],
        &[],
    );
    s.line("listening ", 120);
    checkpoint_holds(&w.dir, &[w.ground]);
    drop(s);
    (w, author)
}

fn comes(r: &Release) {
    let d = scratch(r.tag);
    let old = library(&d.join("old"), &text(r.had[0], r.had[1]));
    let release = library(&d.join("release"), &text(r.sides, r.parts));
    let (w, author) = made_with(&d, &old, this_build());
    let first = twin(&d, &w, "first");
    let header = std::fs::read(w.dir.join("header")).unwrap();

    // The release stages while nobody plays; then two sit down and two begin a class, and the world is stopped.
    let (mut l, _) = opens(&d, &w, "s0", 20);
    let (_, rules) = served_copy(&w);
    let at = (AT_BOARD.0 * M, AT_BOARD.1 * M);
    let put = place(
        &w,
        &d.join("s0"),
        author,
        &[on_ground(&w, &rules, BOARD, at)],
    );
    let table = *put.values().next().unwrap();
    // With one role left it is no activity any more, and no start could make the one the header names.
    let alone = library(&d.join("alone"), &text(&["white"], &["teacher"]));
    let (_, said) = entries_cmd("plan", &w.dir, &alone);
    for kind in [BOARD, CLASS] {
        assert!(
            said.contains(&format!("entries.pin-changed: w: {kind}: ")),
            "{said}"
        );
    }
    let (code, said) = entries_cmd("stage", &w.dir, &release);
    assert_eq!(code, 0, "{said}");
    assert!(said.contains("2 changed and 0 added staged"), "{said}");
    assert!(!said.contains("kept: "), "{said}");
    l.goes(&w, &[0, 1], AT_BOARD);
    l.ok(0, "eden:play_white", table);
    l.ok(1, "eden:play_black", table);
    l.goes(&w, &[2, 3], AT_CLASS);
    let kind = format!("{CLASS}_activity");
    let round = l.round(&w, &kind, [(2, "eden:teacher"), (3, "eden:pupil")]);
    l.stops();
    let was = state(&w);
    supervisor::deploy::swap_entries(&w.dir, true).unwrap();

    // From its checkpoint, from its first record, and after starts that were killed on their way: the same world, with
    // everybody where they were, on the same entries.
    let again = from_its_first_record(&d, &w, &first, "again");
    let shaken = twin(&d, &w, "shaken");
    let kills = killed_on_its_way(&d, &shaken);
    assert!(kills > 3, "{kills} starts were killed");
    let mut went = Vec::new();
    for (tag, w) in [("a", &w), ("b", &again), ("c", &shaken)] {
        let (l, said) = opens(&d, w, tag, 200);
        l.stops();
        let said = said.join("\n");
        same(w, &format!("{}: {tag}: {said}", r.tag), &was, &state(w));
        assert_eq!(std::fs::read(w.dir.join("header")).unwrap(), header);
        let held = std::fs::read_to_string(w.dir.join("entries.held")).unwrap_or_default();
        for (why, kind, names) in r.keeps {
            assert!(
                [why, kind, names].iter().all(|w| held.contains(**w)),
                "{why}: {held}"
            );
            // The one that was killed may have said it before.
            let line = format!("{why}: {kind}: ");
            let named = |l: &str| l.contains(&line) && l.contains(names);
            assert!(tag == "c" || said.lines().any(named), "{why}: {said}");
        }
        went.push(files(&w.dir.join("entries")));
    }
    assert!(went.iter().all(|e| *e == went[0]), "on the same entries");
    let made = files(&w.dir.join("entries.before"));
    let kept = went[0]
        .iter()
        .filter(|(k, e)| made.get(*k) == Some(e))
        .count();
    // The body's own entry is the same in both.
    assert_eq!(
        kept,
        1 + r.keeps.len(),
        "{}: kinds that keep their entry",
        r.tag
    );

    // They play on, and leave.
    let (mut l, _) = opens(&d, &w, "s1", 300);
    l.ok(0, "eden:leave_white", table);
    l.ok(1, "eden:leave_black", table);
    l.ok(2, "activity:leave", round);
    l.ok(3, "activity:leave", round);
    // The next release finds nobody there, and the world has all of it after its next start.
    let (code, said) = entries_cmd("stage", &w.dir, &release);
    assert_eq!(code, 0, "{said}");
    assert!(!said.contains("kept: "), "{said}");
    l.stops();
    if !r.keeps.is_empty() {
        supervisor::deploy::swap_entries(&w.dir, true).unwrap();
    }
    let was = state(&w);
    let (l, _) = opens(&d, &w, "s2", 400);
    l.stops();
    same(
        &w,
        &format!("{}: the next release", r.tag),
        &was,
        &state(&w),
    );
    let (mut l, _) = opens(&d, &w, "s3", 500);
    l.goes(&w, &[0, 1], AT_BOARD);
    for (n, side) in r.sides.iter().rev().take(2).enumerate() {
        l.ok(n, &format!("eden:play_{side}"), table);
        l.ok(n, &format!("eden:leave_{side}"), table);
    }
    if let [first, second, ..] = r.parts {
        l.goes(&w, &[2, 3], AT_CLASS);
        let (one, two) = (format!("eden:{first}"), format!("eden:{second}"));
        l.round(&w, &kind, [(2, &one), (3, &two)]);
    }
    l.stops();
    let _ = std::fs::remove_dir_all(&d);
}

#[test]
fn i12025_a_role_more_comes_while_two_sit_at_the_board_and_two_are_in_a_class() {
    comes(&Release {
        tag: "r12025more",
        had: [&["white", "black"], &["teacher", "pupil"]],
        sides: &["white", "black", "umpire"],
        parts: &["teacher", "pupil", "guest"],
        keeps: &[],
    });
}

#[test]
fn i12025_a_role_somebody_holds_does_not_go_before_the_round_is_over() {
    comes(&Release {
        tag: "r12025fewer",
        had: [
            &["white", "black", "umpire"],
            &["teacher", "pupil", "guest"],
        ],
        sides: &["white", "umpire"],
        parts: &["teacher", "guest"],
        keeps: &[
            ("entries.slot-removed", BOARD, "black_seat"),
            ("entries.role-removed", CLASS, "pupil"),
        ],
    });
}

#[test]
fn i12025_a_role_somebody_holds_is_not_renamed_before_the_round_is_over() {
    comes(&Release {
        tag: "r12025name",
        had: [&["white", "black"], &["teacher", "pupil"]],
        sides: &["white", "red"],
        parts: &["teacher", "learner"],
        keeps: &[
            ("entries.slot-removed", BOARD, "black_seat"),
            ("entries.role-removed", CLASS, "pupil"),
        ],
    });
}

/// A template's world on a release's roles goes back to a build that does not know a release may change them: with the
/// entries it was made with, since that build would not start with others. One that knows keeps the release's.
#[test]
fn i12025_a_build_that_cannot_take_other_roles_gets_the_entries_the_world_was_made_with() {
    use std::os::unix::fs::PermissionsExt as _;
    let d = scratch("r12025back");
    let old = library(
        &d.join("old"),
        &text(&["white", "black"], &["teacher", "pupil"]),
    );
    let more = text(
        &["white", "black", "umpire"],
        &["teacher", "pupil", "guest"],
    );
    let release = library(&d.join("release"), &more);
    let (w, _) = made_with(&d, &old, this_build());
    let made = files(&w.dir.join("entries"));
    let (code, said) = entries_cmd("stage", &w.dir, &release);
    assert_eq!(code, 0, "{said}");
    supervisor::deploy::swap_entries(&w.dir, true).unwrap();
    let (l, _) = opens(&d, &w, "s1", 20);
    l.stops();
    let before = d.join("before");
    let exe = this_build().display().to_string().replace('\'', "'\\''");
    let sh = format!(
        "#!/bin/sh\nif [ \"$1\" = entries ]; then '{exe}' \"$@\" | grep -v -x entries-fit-roles; else exec '{exe}' \"$@\"; fi\n"
    );
    std::fs::write(&before, sh).unwrap();
    std::fs::set_permissions(&before, std::fs::Permissions::from_mode(0o755)).unwrap();

    let (code, said) = entries_back::done(entries_back::back(&w.dir, this_build(), &d.join("r0")));
    assert_eq!(code, 0, "{said}");
    assert!(!w.dir.join("entries.back").exists(), "{said}");
    let (code, said) = entries_back::done(entries_back::back(&w.dir, &before, &d.join("r1")));
    assert_eq!(code, 0, "{said}");
    for kind in [BOARD, CLASS] {
        assert!(said.contains(&format!(": put back {kind} ")), "{said}");
    }
    goes_back(&w.dir);
    assert_eq!(files(&w.dir.join("entries")), made);
    let (l, _) = opens(&d, &w, "s2", 40);
    l.stops();
    let _ = std::fs::remove_dir_all(&d);
}

/// The same with a released build: `OLDER_WORLDD=<its worldd> cargo test -p worldd --test edit_served i12025 -- --ignored`.
/// Where only the places changed and no role, it starts with the release's entries.
#[test]
#[ignore = "needs OLDER_WORLDD, a released build from before #12025"]
fn i12025_a_released_build_opens_a_world_that_was_on_a_releases_roles() {
    let older = std::env::var_os("OLDER_WORLDD").map(PathBuf::from);
    let older = older.expect("OLDER_WORLDD");
    for roles in [true, false] {
        let d = scratch(if roles { "o12025a" } else { "o12025b" });
        let text = |sides: &[&str], parts: &[&str]| {
            let mut t = text(sides, parts);
            for (_, e) in t.iter_mut().filter(|_| !roles) {
                let (i, j) = (
                    e.find("\"roles\": ").unwrap(),
                    e.find("\"forms\": ").unwrap(),
                );
                e.replace_range(i..j, "");
            }
            t
        };
        let old = library(
            &d.join("old"),
            &text(&["white", "black"], &["teacher", "pupil"]),
        );
        let more = text(
            &["white", "black", "umpire"],
            &["teacher", "pupil", "guest"],
        );
        let release = library(&d.join("release"), &more);
        let (w, _) = made_with(&d, &old, &older);
        let (code, said) = entries_cmd("stage", &w.dir, &release);
        assert_eq!(code, 0, "{said}");
        println!("roles {roles}: {said}");
        supervisor::deploy::swap_entries(&w.dir, true).unwrap();
        let (l, _) = opens(&d, &w, "s1", 20);
        l.stops();
        // As it is, the older build starts with these only where no role changed.
        let as_is = twin(&d, &w, "as_is");
        let s = serve_by(
            &older,
            &as_is,
            &d.join("s2"),
            None,
            &["--checkpoint-every", "1"],
            &[],
        );
        let mut said = Vec::new();
        while let Ok(l) = s.lines.recv_timeout(Duration::from_secs(60)) {
            said.push(l);
            if said.last().unwrap().starts_with("listening ") {
                break;
            }
        }
        drop(s);
        println!("roles {roles}: the older build on them: {:?}", said.last());
        assert_eq!(
            said.last().unwrap().starts_with("listening "),
            !roles,
            "{said:#?}"
        );
        let (code, said) = entries_back::done(entries_back::back(&w.dir, &older, &d.join("room")));
        println!("roles {roles}: back:\n{said}");
        assert_eq!(code, 0, "{said}");
        assert_eq!(w.dir.join("entries.back").exists(), roles, "{said}");
        if roles {
            goes_back(&w.dir);
        }
        let s = serve_by(
            &older,
            &w,
            &d.join("s3"),
            None,
            &["--checkpoint-every", "1"],
            &[],
        );
        s.line("listening ", 60);
        drop(s);
        let _ = std::fs::remove_dir_all(&d);
    }
}
