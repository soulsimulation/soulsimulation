//! What a search keeps of the ground it read, and the place it names where it finds no way in its time (#11434).
use super::*;

/// What stands from `a` to `b`, half a metre and less wide.
fn wall([ax, az]: Xz, [bx, bz]: Xz) -> Solid {
    solid((ax + bx) / 2, (az + bz) / 2, (bx - ax) / 2, (bz - az) / 2)
}

/// A square of ground with a yard in its middle, 18 m a side, with three gates in its walls: a [`car`] fits through each,
/// and has no room there beside it for whoever steps off. So the ground joins the yard to what is outside, and no way
/// there is found.
fn gates() -> Ground {
    let (far, thick, gate) = (9 * M, 200_000, 1_500_000);
    let mut walls = vec![wall([-far, far - thick], [far, far + thick])];
    for (a, b) in [(-far, -gate), (gate, far)] {
        walls.push(wall([a, -far - thick], [b, -far + thick]));
        walls.push(wall([-far - thick, a], [-far + thick, b]));
        walls.push(wall([far - thick, a], [far + thick, b]));
    }
    cut_square(40 * M, &walls, None)
}

fn off(a: Xz, b: Xz) -> i64 {
    len([a[0] - b[0], a[1] - b[1]])
}

fn ends(mut s: Search) -> (Found, usize) {
    let found = (0..1_000_000).find_map(|_| s.go(8)).expect("it ends");
    (found, s.read())
}

/// The place a search names that found no way to `to`: one nearer to it than `from`, or that itself.
fn named(found: &Found, from: Pose, to: Xz) -> Option<Xz> {
    let (Found::Unsure(near) | Found::None(near)) = found else {
        panic!("a way: {found:?}");
    };
    if let Some(near) = near.filter(|near| *near != from.at) {
        assert!(
            off(near, to) <= off(from.at, to) - SQUARE,
            "{near:?} is no nearer"
        );
    }
    *near
}

/// With what it read of the ground kept from one line to the next and from one place near the point to the next, and with
/// each point of it asked anew: the same ways, pose for pose, and the same places named.
#[test]
fn what_it_keeps_of_the_ground_changes_nothing_it_finds() {
    let (mut ways, mut none, mut kept, mut anew) = (0, 0, 0, 0);
    let mut both = |ground: &Ground, make: &Make, from: Pose, to: Xz, near: i64, what: &str| {
        let new = || {
            let s = Search::new(ground.clone(), make.clone(), from, to);
            match near {
                0 => s,
                near => s.near(near, Arc::default()),
            }
        };
        let ((found, read), (as_new, all)) = (ends(new()), ends(new().forgets()));
        assert_eq!(found, as_new, "{what}: {from:?} to {to:?}");
        (kept, anew) = (kept + read, anew + all);
        match found {
            Found::Way(_) => ways += 1,
            _ => none += 1,
        }
    };
    let yard = gates();
    for from in [at(0, -25, 0), at(14, 14, 200_000)] {
        for (to, near) in [([0, 0], 0), ([0, 0], 6 * M), ([5 * M, 20 * M], 0)] {
            both(&yard, &car(), from, to, near, "gates");
        }
    }
    for n in 0..4 {
        for make in [bicycle(), car(), sofa()] {
            let (ground, what) = strewn(n, &make);
            let mut d = Dice(n + 77);
            let mut stand = || Pose {
                at: [0, 1].map(|_| d.roll(-25_000, 25_000) * 1_000),
                yaw: d.roll(0, 359) * 1_000,
            };
            let Some(from) = (0..200).map(|_| stand()).find(|p| ground.clear(&make, *p)) else {
                continue;
            };
            for near in [0, 6 * M] {
                let to = stand().at;
                both(&ground, &make, from, to, near, &format!("{n} ({what})"));
            }
        }
    }
    // And where its own boxes are still cut out of the ground, as whenever it sets off from where it stands.
    for n in 0..4 {
        for make in [bicycle(), car(), sofa()] {
            let Some((ground, from, what)) = parked(n, &make) else {
                continue;
            };
            let mut d = Dice(n + 177);
            for near in [0, 6 * M] {
                let to = [0, 1].map(|_| d.roll(-25_000, 25_000) * 1_000);
                let what = format!("{n} ({what}), its own cut");
                both(&ground, &make, from, to, near, &what);
            }
        }
    }
    println!(
        "driven: {ways} ways, {none} times none; {kept} blocks judged, {anew} with nothing kept"
    );
    assert!(ways > 10 && none > 5 && kept < anew);
}

/// Whenever whoever steers waits no longer, the search names a place it has found a way to by then, nearer than where the
/// thing stands, or that there is none yet; a drive there comes there. The longer it searched, the nearer.
#[test]
fn whenever_it_is_asked_it_names_a_place_it_can_come_to() {
    let (ground, from, to) = (gates(), at(0, -25, 0), [0, 0]);
    let new = |to| Search::new(ground.clone(), car(), from, to).asks_room();
    let (whole, _) = ends(new(to));
    assert!(matches!(whole, Found::Unsure(Some(_))), "{whole:?}");
    let mut last = off(from.at, to);
    let mut places = 0;
    for turns in [0, 10, 20, 40, 60, 80, 120, 10_000] {
        let mut s = new(to);
        let found = (0..turns).find_map(|_| s.go(8));
        let found = found.unwrap_or_else(|| s.so_far());
        println!("driven: after {turns} turns at most {found:?}");
        assert!(matches!(found, Found::Unsure(_)), "{found:?}");
        let Some(near) = named(&found, from, to).filter(|near| *near != from.at) else {
            assert!(turns < 40, "nothing after {turns} turns");
            continue;
        };
        assert!(off(near, to) <= last, "{near:?} after {turns} turns");
        last = off(near, to);
        let said = near.map(|v| (v + 50_000).div_euclid(100_000) * 100_000);
        let (Found::Way(way), _) = ends(new(said)) else {
            panic!("no way to {said:?}, named after {turns} turns");
        };
        drives(&ground, &car(), &way);
        assert!(off(way[way.len() - 1].at, said) <= SQUARE / 2);
        places += 1;
    }
    assert!(places >= 4);
    // It came through no gate, so it says how far it is from there, and that is a good way off.
    assert!(last > 8 * M, "{last}");
}

/// Where no place it can come to is nearer than the one it stands at, that one is said, and no other: once there is no way
/// at all, and once none was found.
#[test]
fn where_nothing_is_nearer_it_says_so() {
    let to = [0, 0];
    let pen = [
        wall([-3 * M, -3 * M], [3 * M, -2_800_000]),
        wall([-3 * M, 2_800_000], [3 * M, 3 * M]),
        wall([-3 * M, -3 * M], [-2_800_000, 3 * M]),
        wall([2_800_000, -3 * M], [3 * M, 3 * M]),
    ];
    let ground = cut_square(30 * M, &pen, None);
    let walked = |from: Pose| ends(Search::new(ground.clone(), car(), from, to)).0;
    let outside = walked(at(0, -20, 0));
    let near = named(&outside, at(0, -20, 0), to).expect("a place");
    // From each side of the pen, as close to it as it stands: what it names is nearer by half a metre at least, or none.
    let mut none = 0;
    for yaw in (0..360).step_by(15) {
        let from = Pose {
            at: near,
            yaw: yaw * 1_000,
        };
        if !ground.clear(&car(), from) {
            continue;
        }
        let found = walked(from);
        none += u32::from(named(&found, from, to) == Some(from.at));
    }
    assert!(none > 0, "it is never told that nothing is nearer");
}

/// Over a yard no way leads into, and yards of all sorts: at whatever moment whoever steers waits no longer, to a free
/// place and to one that another stands at, what it names is nearer to the point asked for than where the thing stands,
/// and no farther off than what it named before; and that no place there will do it says only once it knows.
#[test]
fn what_it_names_is_nearer_and_no_farther_than_before() {
    let mut asked: Vec<(Ground, Make, Pose, Xz, String)> = Vec::new();
    for yaw in [0, 60, 130, 270] {
        let from = Pose {
            at: [3 * M, -12 * M],
            yaw: yaw * 1_000,
        };
        for to in [[0, 0], [5 * M, 2 * M]] {
            asked.push((gates(), car(), from, to, format!("gates, facing {yaw}")));
        }
    }
    for n in 0..6 {
        let make = if n % 2 == 0 { car() } else { sofa() };
        let (ground, what) = strewn(n, &make);
        let mut d = Dice(n + 277);
        let mut stand = || Pose {
            at: [0, 1].map(|_| d.roll(-25_000, 25_000) * 1_000),
            yaw: d.roll(0, 359) * 1_000,
        };
        let Some(from) = (0..200).map(|_| stand()).find(|p| ground.clear(&make, *p)) else {
            continue;
        };
        asked.push((ground, make, from, stand().at, format!("{n} ({what})")));
    }
    let mut places = 0;
    for (ground, make, from, to, what) in &asked {
        let stood = off(from.at, *to);
        for taken in [false, true] {
            let there = Parked {
                make: make.clone(),
                at: Pose { at: *to, yaw: 0 },
            };
            let kept: Arc<[Parked]> = vec![there].into();
            let mut last = stood;
            for turns in [20, 60, 200, 600, 1_000_000] {
                let s = Search::new(ground.clone(), make.clone(), *from, *to);
                let mut s = match taken {
                    true => s.near(6 * M, kept.clone()),
                    false => s.asks_room(),
                };
                let ended = (0..turns).find_map(|_| s.go(8));
                let over = ended.is_some();
                let found = ended.unwrap_or_else(|| s.so_far());
                let what = format!("{what} to {to:?}, taken {taken}, {turns} turns: {found:?}");
                let at = match found {
                    Found::Unsure(at) | Found::None(at) => at,
                    Found::Kept(at) => Some(at),
                    Found::Taken(_) => {
                        assert!(over, "{what}");
                        break;
                    }
                    _ => break,
                };
                let by = match at.filter(|at| *at != from.at) {
                    Some(at) => {
                        places += 1;
                        assert!(off(at, *to) <= stood - SQUARE, "no nearer: {what}");
                        off(at, *to)
                    }
                    None => stood,
                };
                assert!(by <= last, "{last} off before: {what}");
                last = by;
                if over {
                    break;
                }
            }
        }
    }
    println!("driven: {places} places named over {} drives", asked.len());
    assert!(places > 20);
}
