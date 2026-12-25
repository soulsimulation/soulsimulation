//! #9142: where the world sets a build's load down so that the build can take it up again.
//!
//! A build goes on by itself with a load the world has set down: after a restart, as somebody left, as a way ended. On
//! its way a load may have come where its carriers cannot follow: one handed up goes in towards the build while those
//! below stand still. Straight down from there it lies with an end too near the build for anybody to stand at, and no
//! ground ever leads there. So the place comes first where both who take it up by its ends have room, straight down or
//! beside, and only where there is none the load goes down as any other does ([`Engine::place_beside`]).
use super::*;

/// Why a load is set down beside where it would come straight down, with nobody in its way there and enough to rest on.
pub(super) const NO_ROOM_TO_TAKE: &str = "carry.no-room-to-take";

/// Where the two who take a load up by its ends would stand, the load straight under where it is held. Each a whole
/// answer ([`steps::takers`]).
pub(super) struct TakenUp(Vec<[[i64; 2]; 2]>);

impl TakenUp {
    /// Whether both have room among the boxes `fixed`, those of their floor, with the load set down `d` aside.
    pub(super) fn room(&self, fixed: &Fixed, d: [i64; 2]) -> bool {
        let r = (sim::ground::HUMAN_RADIUS + sim::ground::CUT_ROOM + 1) * 1000;
        let free = |p: &[i64; 2]| {
            let [x, z] = [p[0] + d[0], p[1] + d[1]];
            let body = [[x - r, z - r], [x + r, z - r], [x + r, z + r], [x - r, z + r]];
            fixed.hit(&body).is_none()
        };
        self.0.iter().any(|two| two.iter().all(free))
    }
}

impl Engine {
    /// Where the two would stand who take `carry`'s load up again from straight under where it is held. Only for a crew
    /// of a build: a load of any other is its carriers' own to place. None too for one that would not come to lie.
    pub(super) fn taken_up_at(
        &self,
        tree: &Tree,
        carry: &Carry,
        here: Option<Here>,
    ) -> Option<TakenUp> {
        steps::member_parent(tree, carry.activity)?;
        let n = tree.node(tree.handle(carry.board)?)?;
        let load = self.loads.for_kind(n.kind().as_str())?;
        let (under, turn) = carry.release_under(here)?;
        let axis = load.lies_along(turn.then(carry.load.turn).ok()?).ok()??;
        // Somebody is with them only to take the load over from them: it is handed on from there again.
        let handed = (self.activities.everyone(carry.activity)?.iter())
            .any(|m| self.activities.is_apart(&m.role));
        let entry = self.entries.get(plain(n.kind().as_str()));
        let lies = ([under.x, under.z], axis);
        steps::takers(load, entry, lies, handed).ok().map(TakenUp)
    }

    /// Whether `carry`'s load can be taken up again from where it comes straight down; yes of one that nobody is to
    /// take up.
    pub(super) fn taken_up_below(
        &self,
        tree: &Tree,
        carry: &Carry,
        here: Option<Here>,
        fixed: Option<&Fixed>,
    ) -> bool {
        let Some((fixed, up)) = fixed.zip(self.taken_up_at(tree, carry, here)) else {
            return true;
        };
        let floor = carry.release_under(here).map_or(0, |(p, _)| p.y);
        up.room(&fixed.seen_from(floor), [0, 0])
    }
}

#[cfg(test)]
mod tests {
    use super::super::kept_reads_tests::boxes_at;
    use super::super::turning::support_tests::crews_fixture;
    use super::*;
    use replica::rules::json::parse;

    /// Two who hold a rail of 2.5 m at rest, 1.5 m either side of its middle, for a `build` or by themselves, with a box
    /// 0.4 m wide and 1.2 m high at each of `boxes`, mm on the plan. What the world lets down, and what it said.
    fn let_down(build: bool, boxes: &[[i64; 2]]) -> (Option<[i64; 2]>, TakenUp, Fixed, Vec<String>) {
        let rail = r#"{"format": "souls-entry/1", "kind": "souls:board", "owner": "thing",
            "points": {"a": {"role": "grip", "at_mm": [-1200, 50, 0]},
                       "b": {"role": "grip", "at_mm": [1200, 50, 0]}},
            "geometry": {"bounds_mm": [2500, 100, 100]}}"#;
        let rail = parse(rail).unwrap();
        let (mut e, mut tree, c, mut acts) =
            crews_fixture(None, 300_000, 0, &[0], false, false, Some(&rail), None);
        let crew = acts.remove(0).target.unwrap();
        let carry = e.carries.remove(&crew).unwrap();
        let at = |p: &[i64; 2]| Vec3::new(p[0] * 1000, 0, p[1] * 1000);
        boxes_at(&e, &mut tree, &carry, boxes.iter().map(at).collect());
        let mut built = tree.frozen();
        let of = vec![(steps::F_MEMBER_ACTIVITY, carry.ground.to_value())];
        e.activities.next = tree.next();
        e.set_goal(&mut built, 6_000_000, crew, of).unwrap();
        let up = e.taken_up_at(&built, &carry, None).unwrap();
        if build {
            tree = built;
        }
        e.activities.next = tree.next();
        let fixed = Fixed::of(&tree, carry.ground).unwrap();
        let said = e.activities.stream.len();
        let by = (6_000_000, Actor::World, Cause::World);
        let down = e.kept_over(&c, &mut tree, carry, None, RESTARTED, by);
        let said = (e.activities.stream[said..].iter())
            .flat_map(|e| e.events.iter().flatten())
            .map(|v| match v.fields.get(&3) {
                Some(Value::Bytes(b)) => String::from_utf8_lossy(b).into_owned(),
                _ => v.name.as_str().to_owned(),
            })
            .collect();
        (down.expect("it comes down").aside, up, fixed, said)
    }

    #[test]
    fn i9142_a_builds_rail_comes_down_where_two_can_take_it_up() {
        // Nothing stands at its ends: straight down, as ever.
        let (aside, up, fixed, said) = let_down(true, &[]);
        assert!(up.room(&fixed, [0, 0]));
        assert_eq!((aside, said.len()), (None, 0), "{said:?}");
        // A box where one of them would stand: beside, and it is said why.
        let (aside, up, fixed, said) = let_down(true, &[[1_900, 0]]);
        assert!(!up.room(&fixed, [0, 0]));
        let d = aside.expect("beside");
        assert!(up.room(&fixed, d), "{d:?}");
        assert_eq!(said, [NO_ROOM_TO_TAKE]);
        // Two who carry it by themselves choose its place by themselves.
        let (aside, _, _, said) = let_down(false, &[[1_900, 0]]);
        assert_eq!((aside, said.len()), (None, 0), "{said:?}");
    }

    #[test]
    fn i9142_with_no_room_anywhere_near_it_comes_straight_down_as_before() {
        let rows = (-8..=8).flat_map(|k| [[1_900, 400 * k], [-1_900, 400 * k]]);
        let (aside, up, fixed, _) = let_down(true, &rows.collect::<Vec<_>>());
        assert!(!up.room(&fixed, [0, 0]));
        assert_eq!(aside, None);
    }

    /// As it was after a restart in the served world: the sheet's node 1.96 m west of the row's middle, the row's low
    /// beam 0.57 m west of it. Nobody can stand between them; 0.3 m farther out both can.
    #[test]
    fn i9142_a_sheet_let_down_beside_a_beam_lies_too_near_it() {
        let kinds = concat!(env!("CARGO_MANIFEST_DIR"), "/../../../content/kinds/construction/");
        let entry = |name: &str| {
            let text = std::fs::read_to_string(format!("{kinds}{name}.json")).unwrap();
            parse(&text).unwrap()
        };
        let sheet = entry("plywood_sheet");
        let load = Load::of(&sheet).unwrap();
        let along = load.lies_along(replica::pose::Quat::IDENTITY).unwrap().unwrap();
        let lies = ([-1_960_000, -2_057_000], along);
        let beam = [
            [-597_500, -2_819_500],
            [-546_500, -2_819_500],
            [-546_500, -76_500],
            [-597_500, -76_500],
        ];
        let fixed = Fixed::with_heights(vec![beam], vec![[449_000, 551_000]]);
        for handed in [false, true] {
            let up = TakenUp(steps::takers(&load, Some(&sheet), lies, handed).unwrap());
            assert!(!up.room(&fixed, [0, 0]));
            assert!(!up.room(&fixed, [-200_000, 0]));
            assert!(up.room(&fixed, [-300_000, 0]));
        }
        // A beam's two stand off its line, on opposite sides; one that is handed on is taken on it.
        let beam = entry("rack_beam");
        let load = Load::of(&beam).unwrap();
        let lies = ([0, 0], [0, 1_000_000]);
        let at = |handed| steps::takers(&load, Some(&beam), lies, handed).unwrap();
        let off = |two: &[[i64; 2]; 2]| two.map(|p| p[0]);
        let sides: Vec<_> = at(false).iter().map(off).collect();
        assert_eq!(sides, [[450_000, -450_000], [-450_000, 450_000]]);
        assert_eq!(at(true).iter().map(off).collect::<Vec<_>>(), [[0, 0]]);
    }
}
