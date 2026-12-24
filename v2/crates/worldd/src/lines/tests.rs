//! What a line costs while nobody is about it, and when it keeps the world awake (#10182). What it does in a world is in
//! `tests/edit_served/lines.rs`.
use super::*;

const M: i64 = 1_000_000;
const STEP: Micros = 50_000;

/// Ten metres long, going round a block of 200 m by 100 m with a stop on each of two sides, its way read once whole.
fn kept() -> Kept {
    let [x, z] = [1_250_000, 5 * M];
    let solid = Solid {
        ring: [[-x, -z], [x, -z], [x, z], [-x, z]],
        y0: 0,
        y1: 3 * M,
        loose: false,
        lying: false,
    };
    let (turn, speed) = (10 * M, 8 * M);
    let make = Make::new(&[solid], Vec::new(), Some(turn), speed).unwrap();
    let section = Section {
        along: vec!["a".into()],
        calls_at: vec!["b".into()],
        hauls: Vec::new(),
        stands: 20 * M,
        waits: 60 * M,
        returns: false,
        speed,
        turn: Some(turn),
    };
    let way = Drawn {
        line: [[0, 0], [0, 100], [-200, 100], [-200, 0], [0, 0]]
            .map(|p| p.map(|v| v * M))
            .to_vec(),
        width: 7 * M,
    };
    let stops = [[3_500_000, 50 * M], [-203_500_000, 40 * M]];
    let from = Pose {
        at: [0, 20 * M],
        yaw: 0,
    };
    let first = Car {
        make: make.clone(),
        at: from,
        doors: vec![[1_850_000, 0]],
    };
    let laid = lines::lay(&section, &[first], &way, &stops, |_| 0).unwrap();
    let course = lines::begun(&laid, &make, from, lines::MEET, 0).unwrap();
    let mut under = Under::new(course, Line::new(laid.calls), make, 3 * M, Vec::new()).unwrap();
    under.read = [0, under.table().period];
    Kept {
        found: None,
        under: Some(under),
        lay: false,
        said: Calls::default(),
        put: Vec3::ZERO,
        others: Vec::new(),
        wrote: None,
        rest: Micros::MIN,
    }
}

/// It times its steps and prints them; nothing is decided by the clock.
#[test]
#[allow(clippy::disallowed_methods)]
fn i10182_with_nobody_near_a_step_asks_nothing_of_the_world() {
    let mut u = kept().under.unwrap();
    let asked = std::cell::Cell::new(0);
    let met = |_: &Swept| -> Met {
        asked.set(asked.get() + 1);
        None
    };
    let lap = u.table().period;
    let steps = |u: &mut Under| {
        let began = std::time::Instant::now();
        for t in (0..lap).step_by(STEP as usize) {
            std::hint::black_box(u.about(t));
            u.step(t, &met).unwrap();
        }
        began.elapsed().as_nanos() / u128::try_from(lap / STEP).unwrap()
    };
    u.nears(false);
    let alone = steps(&mut u);
    assert_eq!(asked.get(), 0, "nobody near: nothing is asked");
    u.nears(true);
    let near = steps(&mut u);
    assert!(
        asked.get() > 0,
        "somebody near: what is in its way is asked"
    );
    assert!(u.stood().is_none(), "nothing in its way: it goes on");
    println!("#10182 a step with nobody near {alone} ns, with somebody near {near} ns");
}

#[test]
fn i10182_a_line_keeps_the_world_awake_for_who_stands_on_its_way() {
    let mut k = kept();
    let at = |p: Xz| move || vec![(p, 300_000)];
    assert!(!k.awake(&|| Vec::new()), "nobody in the world");
    assert!(!k.awake(&at([-100 * M, 50 * M])), "nobody on its way");
    assert!(k.awake(&at([500_000, 70 * M])), "somebody on its way");
    // Something set down stands on its way: it has to brake for that by itself.
    let one = Id::new(replica::ids::Scope([7; 16]), 1).unwrap();
    k.under.as_mut().unwrap().wall = Some((30 * M, one));
    assert!(k.awake(&|| Vec::new()));
}
