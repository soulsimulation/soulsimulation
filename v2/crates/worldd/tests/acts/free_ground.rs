//! #11864: a body that goes down on the ground needs ground as long as it is tall. Three who watched the stars half a
//! metre apart lay down through each other, with their feet in a fire.
//! `cargo test -p worldd --test acts free_ground -- --nocapture`.
use super::blocked_by_whom::{standing, town_walled};
use super::listed::{arrive, ended, run_to};
use super::*;

/// The ticks an act is given, and one while it goes on.
const LONG: i64 = 1_200;
const DURING: i64 = 400;
/// Half the length of a body's line, and a body's radius, µm ([`sim::forms::free_ground::Down::along`]).
const HALF: i64 = 595_000;
const RADIUS: i64 = 280_000;

fn mid() -> Vec3 {
    south(14_000_000)
}

fn at(x: i64, z: i64) -> Vec3 {
    Vec3::new(mid().x + x * 1000, 0, mid().z + z * 1000)
}

/// One act on the back, one face down, one that lies down where the body stands, each half a minute.
fn walker() -> Json {
    let act = |form: &str, steps: &str| {
        format!(
            r#""{form}": {{ "who": "anyone", "starts": "act", "needs": [], "steps": [{steps}], "effects": [] }}"#
        )
    };
    let made = |mv: &str| format!(r#"{{ "step": "move", "move": "{mv}", "for_s": 30 }}"#);
    let lies = r#"{ "step": "settle", "posture": "lie" }, { "step": "wait", "us": 30000000 }"#;
    parse(&format!(
        r#"{{ "format": "souls-entry/1", "kind": "{WALKER}", "owner": "thing", "forms": {{ {}, {}, {} }} }}"#,
        act("gaze", &made("stargaze")),
        act("press", &made("push_ups")),
        act("nap", lies)
    ))
    .unwrap()
}

/// What came of an act each of `from` did at once, among `walls` ([`town_walled`]): each one's answer, and its pose
/// while the act went on.
fn did(form: &str, walls: &[[i64; 4]], from: &[Vec3]) -> Vec<(Result<(), String>, Pose)> {
    let g = ground();
    let who: Vec<(Id, Vec3)> = (300..).map(id).zip(from.iter().copied()).collect();
    let mut all = vec![create(g, OPEN_GROUND, zone_place(), Vec3::ZERO)];
    all.extend(who.iter().map(|&(b, p)| create(b, WALKER, g, p)));
    let built = world_of(zone_place(), all);
    let (walls, bodies) = (walls.to_vec(), who.clone());
    let make = move || standing(town_walled(mid(), &walls), &bodies, &[]);
    let kinds = Json::Obj(vec![(WALKER.into(), walker())]);
    let run = lockstep_kinds(built, make, Mem::with(Vec::new()), kinds);
    let answers: Vec<_> = who
        .iter()
        .map(|&(b, _)| {
            let verb = format!("test:{form}");
            arrive(&run, 1, intent_bytes(b, 1, &verb, Some(b), BTreeMap::new()))
        })
        .collect();
    let poses = |run: &Run| {
        let log = run.store.0.lock().unwrap().bytes.clone();
        let mut at: BTreeMap<Id, Pose> = BTreeMap::new();
        for rec in recover(&log).unwrap().records {
            if sim::recorder::is_input(&rec) {
                continue;
            }
            if let Some(Value::Array(rows)) = Part::read(&rec).unwrap().rest.get(&answers::BODIES) {
                for (body, pose, _) in rows.iter().filter_map(worldd::bodies::read_row) {
                    at.insert(body, pose);
                }
            }
        }
        at
    };
    run_to(&run, DURING);
    let during = poses(&run);
    run_to(&run, LONG);
    let got = who
        .iter()
        .zip(&answers)
        .map(|((b, p), rx)| {
            let (_, answer, words) = ended(rx);
            let still = Pose {
                frame: Frame {
                    node: g,
                    slot: None,
                },
                position: *p,
                orientation: Quat::IDENTITY,
                support: Support::Surface {
                    surface: g,
                    height: 0,
                },
            };
            let pose = during.get(b).copied().unwrap_or(still);
            (answer.map_err(|e| format!("{e:?} {words}")), pose)
        })
        .collect();
    run.stop();
    got
}

/// The points a body lies along, 100 mm apart: from `ends[0]` to `ends[1]` µm along the way it faces.
fn along(p: &Pose, ends: [i64; 2]) -> Vec<Vec3> {
    let a = p
        .orientation
        .rotate(Vec3::new(1_000_000, 0, 0))
        .expect("a way");
    (0..=12)
        .map(|k| {
            let by = (ends[0] + (ends[1] - ends[0]) * k / 12) / 1000;
            Vec3::new(
                p.position.x + a.x * by / 1000,
                0,
                p.position.z + a.z * by / 1000,
            )
        })
        .collect()
}

const FORMS: [(&str, [i64; 2]); 3] = [
    ("gaze", [-HALF, HALF]),
    ("press", [0, 2 * HALF]),
    ("nap", [-HALF, HALF]),
];

/// Three who stand 0.45 m apart lie side by side, no body through another, and so do three at push-ups.
#[test]
fn i11864_three_who_stand_close_lie_beside_each_other() {
    for (form, ends) in FORMS {
        let got = did(form, &[], &[at(0, 0), at(0, 450), at(390, 225)]);
        for (how, p) in &got {
            println!(
                "#11864 | {form}, three | {how:?} at {:?} facing {:?} |",
                p.position, p.orientation
            );
        }
        assert!(got.iter().all(|(how, _)| how.is_ok()), "{form}: {got:?}");
        let lines: Vec<_> = got.iter().map(|(_, p)| along(p, ends)).collect();
        for (i, a) in lines.iter().enumerate() {
            for b in &lines[i + 1..] {
                let gaps = a
                    .iter()
                    .flat_map(|p| b.iter().map(|q| sim::spots::flat(*p, *q)));
                let least = gaps.min().unwrap();
                assert!(least >= 2 * RADIUS - 10_000, "{form}: {least} µm: {got:?}");
            }
        }
    }
}

/// One whose legs or head would lie in what stands before it doesn't lie in it.
#[test]
fn i11864_nobody_lies_down_in_what_stands_there() {
    // 0.6 m square, its near side 0.7 m before the body; and 0.35 m, as near as a body may stand.
    for (form, ends, middle) in FORMS
        .into_iter()
        .flat_map(|(form, ends)| [1_000, 650].map(|middle| (form, ends, middle)))
    {
        let fire = [middle, 0, 300, 300];
        let got = did(form, &[fire], &[at(0, 0)]);
        let (how, p) = &got[0];
        println!(
            "#11864 | {form}, by a fire {middle} mm off | {how:?} at {:?} facing {:?} |",
            p.position, p.orientation
        );
        assert!(how.is_ok(), "{form}: {how:?}");
        for q in along(p, ends) {
            let off = |v: i64, m: i64| (v - m).abs() - 300_000;
            let gap = off(q.x, at(middle, 0).x).max(off(q.z, at(0, 0).z));
            assert!(gap >= RADIUS - 10_000, "{form}: {gap} µm from it at {q:?}");
        }
    }
}

/// Who is alone on open ground goes down exactly where it stands, as it faces.
#[test]
fn i11864_alone_it_goes_down_where_it_stands() {
    for (form, _) in FORMS {
        let got = did(form, &[], &[at(0, 0)]);
        let (how, p) = &got[0];
        assert!(how.is_ok(), "{form}: {how:?}");
        assert_eq!(
            (p.position.x, p.position.z, p.orientation),
            (at(0, 0).x, at(0, 0).z, Quat::IDENTITY),
            "{form}"
        );
    }
}

/// In a closet nobody can lie down in: refused with the reason, and it still stands where it was.
#[test]
fn i11864_with_no_room_near_it_is_refused() {
    let closet = [
        [-700, 0, 50, 750],
        [700, 0, 50, 750],
        [0, -700, 750, 50],
        [0, 700, 750, 50],
    ];
    let got = did("gaze", &closet, &[at(0, 0)]);
    let (how, p) = &got[0];
    println!("#11864 | in a closet | {how:?} |");
    let why = how.as_ref().expect_err("no room to lie down");
    assert!(why.contains("no-free-ground"), "{why}");
    assert!(why.contains("; next: "), "{why}");
    assert_eq!((p.position.x, p.position.z), (at(0, 0).x, at(0, 0).z));
}
