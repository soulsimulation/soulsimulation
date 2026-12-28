//! #9142: who of a build carries a part to a place that one of its crews found no way to. Whoever joined first is asked
//! first, and may be too wide or too tall for the way: a low floor, a gap between two posts. So while the place is passed
//! over it is open at once to each other crew there is among those free, the narrowest and of them the lowest first, but
//! whoever reaches less than most after all others. Each has it once, also one that is refused before it lifts, and where
//! all have, they rest: nobody is given it again before something has changed there or its time is up, and the build goes
//! on with its other places. Then it is anybody's again, and the build says who could try it instead. Where a time is
//! waited for, it is longer each time; where only a change is, there is none.
//!
//! #9242: the parts that would do there lie on different sides of it. So each of them is brought once in such a round as
//! well, whoever brings it, one not brought yet before the others, and the build says how many were. Where all crews and
//! all those parts have been tried, the place is asked after the other open ones, also once it is open again: the build
//! goes on elsewhere first.
use super::*;
use crate::assembly::Stated;
use crate::engine::hand_up::{Frame, is_large, orders};

/// How long the place is kept for those who have it next, on their way to their part, µs of world time.
const THEIR_TURN: Micros = 60_000_000;
/// How long a place is passed over at the most, minutes: somebody may have cleared the way meanwhile, unseen.
const LONGEST: i64 = 4;

/// How often crews of one size found no way to a place, and with what words the last one ended.
struct Went {
    times: BTreeMap<Vec<Frame>, u32>,
    /// Which crews have had it in this round: a new one begins as one of them finds no way again, the place having been
    /// passed over no more in between.
    had: BTreeSet<Vec<Frame>>,
    /// The parts that were brought in this round.
    parts: Brought,
    /// Whose it is now, passed over no more, and until when.
    turn: Option<(Vec<Frame>, Micros)>,
    /// Whether it is open only because it was given to a crew that had not had it, whoever goes there then. It stays so
    /// where that turn ends otherwise than by finding no way: the next who find none then begin no new round either.
    given: bool,
    said: Stated,
    /// How many parts stood in the build then: with another one there, it is another way.
    built: usize,
}

/// The places that a crew found no way to, by plan and slot.
#[derive(Default)]
pub(in crate::engine) struct Failed(BTreeMap<(Id, u64), Went>);

/// Whose a place is, for those who are asked for it.
pub(super) enum Whose {
    /// Theirs as it is anybody's.
    Anybodys,
    /// Theirs, though it is passed over: they have not tried it.
    Theirs,
    /// They have tried it, and others who have not are free. What the last crew ended with.
    Others(Stated),
}

/// The least of `of`, as many as `n`.
fn least(of: &[Frame], n: usize) -> Vec<Frame> {
    let mut all = of.to_vec();
    all.sort_unstable();
    all.truncate(n);
    all
}

/// Whether all of `who` are among `free`.
fn among(who: &[Frame], free: &[Frame]) -> bool {
    let count = |of: &[Frame], one: &Frame| of.iter().filter(|f| *f == one).count();
    who.iter().all(|one| count(who, one) <= count(free, one))
}

impl Went {
    /// Whether some `n` of those who are `free` have not had it.
    fn others(&self, free: &[Frame], n: usize) -> bool {
        orders(free).into_iter().any(|order| {
            let who: Vec<Frame> = order.iter().take(n).map(|k| free[*k]).collect();
            !self.had.contains(&least(&who, n))
        })
    }
}

/// Parts brought to a place, each with the side of it that it came from where that is known.
type Brought = BTreeMap<Id, Option<&'static str>>;

/// The sides of a place, x to the east and z to the south.
const SIDES: [&str; 4] = ["north", "east", "south", "west"];

/// The side of `to` that `from` lies on.
fn side([from, to]: [[i64; 2]; 2]) -> &'static str {
    let [x, z] = [0, 1].map(|k| from[k].saturating_sub(to[k]));
    let along_x = x.unsigned_abs() >= z.unsigned_abs();
    SIDES[match (along_x, x > 0, z > 0) {
        (true, true, _) => 1,
        (true, false, _) => 3,
        (false, _, true) => 2,
        (false, _, false) => 0,
    }]
}

/// What a build says of the `parts` that were brought to a place in vain: how many, from which sides, and, if there is a
/// `next`, what its members can do, those of a crew being `carry`. Only what is known: nothing of sides where that of one
/// of them isn't. That one was brought and did not get there is what the reason says already.
fn tried(parts: &Brought, carry: usize, next: bool) -> String {
    let list = |of: &[&str], last: &str| match of.split_last() {
        Some((one, [])) => (*one).to_owned(),
        Some((one, rest)) => format!("{} {last} {one}", rest.join(", ")),
        None => String::new(),
    };
    let known = parts.values().all(Option::is_some);
    let is = |s: &&str| parts.values().any(|p| *p == Some(*s));
    let (from, not): (Vec<&str>, Vec<&str>) = SIDES.into_iter().partition(is);
    let from = match known {
        true => format!(", from the {},", list(&from, "and")),
        false => String::new(),
    };
    let next = next && known && !not.is_empty();
    let mut said = match parts.len() {
        0 => return String::new(),
        1 if !next => return String::new(),
        1 => format!("; one part that would do was tried{from} and did not get there"),
        n => format!("; {n} parts like it were tried{from} and none got there"),
    };
    if next {
        said.push_str(&format!(
            "; next: one from the {} of it may get there: {carry} of you leave the build, carry one to that side and join again",
            list(&not, "or")
        ));
    }
    said
}

impl Failed {
    /// A crew found no way to `place` with `part`, just counted ([`Failed::went`]), which came from that `side` of it: all
    /// that were brought there in this round.
    fn brings(
        &mut self,
        place: (Id, u64),
        part: Id,
        side: Option<&'static str>,
    ) -> Option<&Brought> {
        let went = self.0.get_mut(&place)?;
        went.parts.insert(part, side);
        Some(&went.parts)
    }

    /// The parts brought to `place` in vain in this round.
    pub(super) fn brought(&self, place: (Id, u64)) -> Option<&Brought> {
        self.0.get(&place).map(|went| &went.parts)
    }

    /// Whether each crew there is of those who are `free` has had `place` in this round, and each of the `parts` that lie
    /// there and would do was brought.
    pub(super) fn in_vain(
        &self,
        place: (Id, u64),
        free: &[Frame],
        mut parts: impl Iterator<Item = Id>,
    ) -> bool {
        let Some(went) = self.0.get(&place) else {
            return false;
        };
        let n = went.had.iter().map(Vec::len).max().unwrap_or(0);
        let whole = n > 0 && n <= free.len() && !went.parts.is_empty();
        whole && parts.all(|p| went.parts.contains_key(&p)) && {
            went.had.contains(&least(&free[..n], n)) && !went.others(free, n)
        }
    }

    /// Whose `place` is, of those who are free, in the order they are asked in. `passed`: it is passed over.
    pub(super) fn whose(&self, place: (Id, u64), free: &[Frame], passed: bool) -> Whose {
        let Some(went) = self.0.get(&place) else {
            return Whose::Anybodys;
        };
        let n = went.had.iter().map(Vec::len).max().unwrap_or(0);
        let Some(asked) = free.get(..n).map(|asked| least(asked, n)) else {
            return Whose::Anybodys;
        };
        let others = || Whose::Others(went.said.clone());
        if !passed {
            let turn = went.turn.as_ref().map(|t| &t.0);
            return match turn.filter(|who| among(who, free)) {
                Some(who) if *who == asked => Whose::Theirs,
                Some(_) => others(),
                None => Whose::Anybodys,
            };
        }
        if !went.had.contains(&asked) {
            return Whose::Theirs;
        }
        if went.others(free, n) {
            others()
        } else {
            Whose::Anybodys
        }
    }

    /// Those who are asked first of `free` have `place` now, which was passed over: it is kept for them on their way there,
    /// and they have had their turn, however it ends.
    pub(super) fn has_turn(&mut self, place: (Id, u64), free: &[Frame], now: Micros) {
        if let Some(went) = self.0.get_mut(&place) {
            let n = went.had.iter().map(Vec::len).max().unwrap_or(0);
            let who = least(&free[..n.min(free.len())], n);
            went.had.insert(who.clone());
            went.turn = Some((who, now + THEIR_TURN));
            went.given = true;
        }
    }

    /// Nobody of `plan` comes to have the place kept for them: it is anybody's.
    pub(super) fn no_turn(&mut self, plan: Id) {
        let of_it = self.0.iter_mut().filter(|(place, _)| place.0 == plan);
        of_it.for_each(|(_, went)| went.turn = None);
    }

    /// A crew of those `who` found no way to `place`, with `built` parts in the build. How often such a one has. `passed`:
    /// the place is passed over still, and they had it for another part like the one there was no way with. That is no new
    /// round, nor is it one when they had it in the turn of others who never came (#9142): with each such crew all would
    /// have it again at once, and the same parts would be lifted for good.
    fn went(
        &mut self,
        place: (Id, u64),
        who: &[Frame],
        said: Stated,
        (built, passed): (usize, bool),
    ) -> u32 {
        let went = self.0.entry(place).or_insert_with(|| Went {
            times: BTreeMap::new(),
            had: BTreeSet::new(),
            parts: Brought::new(),
            turn: None,
            given: false,
            said: said.clone(),
            built,
        });
        if went.built != built {
            went.times.clear();
            went.had.clear();
            went.parts.clear();
        }
        let who = least(who, who.len());
        went.turn = None;
        let same_round = std::mem::take(&mut went.given) || passed;
        if !same_round && went.had.contains(&who) {
            went.had.clear();
            went.parts.clear();
        }
        went.had.insert(who.clone());
        (went.said, went.built) = (said, built);
        let times = went.times.entry(who).or_default();
        *times += 1;
        *times
    }

    /// Forgets the places that are filled or gone, and the turns that are over.
    pub(super) fn retain(&mut self, tree: &Tree, now: Micros) {
        let open = |(plan, slot): &(Id, u64)| {
            tree.handle(*plan).is_some() && crate::assembly::in_slot(tree, *plan, *slot).is_none()
        };
        self.0.retain(|place, went| {
            went.turn.take_if(|(_, until)| *until <= now);
            open(place)
        });
    }
}

impl Engine {
    /// Whether a part that would do for `place` lies there for those in `build` and is none of those `brought`. One that
    /// another crew of a build is to take is not there for them.
    fn lies_untried(
        &self,
        tree: &Tree,
        build: Id,
        (plan, slot): (Id, u64),
        brought: &Brought,
    ) -> bool {
        let Some(node) = tree.handle(plan).and_then(|h| tree.node(h)) else {
            return false;
        };
        let kinds = self.rules.kinds.get(node.kind().as_str());
        let Some(allowed) = kinds.and_then(|k| k.slots.get(&slot)) else {
            return false;
        };
        let crews = self.activities.ids().into_iter();
        let crews = crews.filter(|&a| steps::member_parent(tree, a).is_some());
        let claims: BTreeSet<Id> = crews.filter_map(|a| named_load(tree, a)).collect();
        let members = self.activities.everyone(build).unwrap_or_default();
        let ground = node.parent().and_then(|g| tree.handle(g));
        let lying = ground.map_or(&[][..], |g| tree.children(g).unwrap_or(&[]));
        let mut all = lying
            .iter()
            .copied()
            .chain(lies_above::on_floors(tree, plan));
        all.any(|h| {
            tree.node(h).is_some_and(|n| {
                let theirs = |m: &Member| replica::who_may::private_to(tree, n.id(), m.soul);
                let kind = plain(n.kind().as_str());
                n.slot().is_none()
                    && allowed.contains(kind)
                    && self.loads.contains_key(kind)
                    && !claims.contains(&n.id())
                    && !brought.contains_key(&n.id())
                    && !members.iter().any(|m| theirs(m).is_some())
            })
        })
    }

    /// `crew` of build `parent` found no way to `place` with its part, for `reason`, and `skip` passes the place over. What
    /// the build says of it. Nobody who stands in the way is any narrower for another crew, nor is what can be carried off.
    #[allow(clippy::too_many_arguments)]
    pub(super) fn went_there(
        &mut self,
        tree: &Tree,
        c: &Controller,
        (parent, crew): (Id, Id),
        place: (Id, u64),
        mut reason: Stated,
        now: Micros,
        skip: impl FnOnce(&mut crate::assembly::Assembly, Stated) -> Refusal,
    ) -> R<Refusal> {
        use sim::activity::Tested;
        reason.tested = crate::assembly::as_it_stands(tree, place.0, reason.tested);
        let clears = matches!(
            reason.tested,
            Some(Tested::Body(_) | Tested::AtRest { loose: true, .. })
        );
        let frames = |ms: Option<&[Member]>| -> Vec<Frame> {
            let ms = ms.unwrap_or_default().iter();
            ms.map(|m| hand_up::frame_of(c, m.body)).collect()
        };
        let who = frames(self.activities.members(crew));
        let all = frames(self.activities.everyone(parent));
        // Those who hand a part up are chosen with those above.
        let apart = frames(self.activities.everyone(crew)).len() > who.len();
        let mut minutes = 1;
        if !clears && !apart && !who.is_empty() {
            let mut next = true;
            let least_go = least(&all, who.len()) == least(&who, who.len());
            if least_go && who.iter().any(|f| is_large(*f)) {
                let ms = self.activities.members(crew).unwrap_or_default().iter();
                let large = ms.filter(|m| is_large(hand_up::frame_of(c, m.body)));
                let large: Vec<_> = large.map(|m| seen_as(tree, &self.closed, m.body)).collect();
                next = false;
                let one = format!(
                    "; next: one no wider or taller than most joins, or takes the place of {}",
                    large.join(" or ")
                );
                // After what was in the way, before how it was looked for: the end of long words is cut off.
                let said = &mut reason.refusal.detail;
                let at = said.find("; ").unwrap_or(said.len());
                said.insert_str(at, &one);
            }
            let built = tree.handle(place.0).and_then(|h| tree.children(h));
            let built = built.map_or(0, <[_]>::len);
            let passed = (self.asm.as_ref()).is_some_and(|a| a.skipped(place.0, place.1).is_some());
            let times = self
                .failed
                .went(place, &who, reason.clone(), (built, passed));
            minutes = crate::assembly::minutes_after(times - 1).min(LONGEST);
            let part = self.carries.get(&crew).map(|k| k.board);
            if let Some(part) = part {
                let way = self.way_of(crew, part, place);
                self.failed.brings(place, part, way.map(side));
            }
            let brought = self.failed.brought(place).filter(|_| part.is_some());
            if let Some(brought) = brought {
                // While another that would do lies there the build brings that itself, and needs every hand for it.
                let next = next && !self.lies_untried(tree, parent, place, brought);
                let words = tried(brought, who.len(), next);
                let said = &mut reason.refusal.detail;
                let at = said.find("; ").unwrap_or(said.len());
                said.insert_str(at, &words);
                if let Some(went) = self.failed.0.get_mut(&place) {
                    went.said = reason.clone();
                }
            }
        } else if let Some(went) = self.failed.0.get_mut(&place) {
            went.given = false;
        }
        let asm = self.asm.as_mut();
        let asm = asm.ok_or_else(|| refusal("seating-off", "the world's kinds join no parts"))?;
        let said = skip(asm, reason);
        Ok(asm.passed_for(place, minutes, now).unwrap_or(said))
    }
}

#[test]
fn i9142_a_place_with_no_way_for_some_is_open_to_each_other_crew_once() {
    use replica::kinds::sizes::Size;
    let id = |n| Id::new(replica::ids::Scope([7; 16]), n).unwrap();
    let place = (id(1), 3);
    let of_height = |mm| (Size::Standard, mm);
    let (usual, tall, short) = (of_height(1_750), of_height(1_950), of_height(1_570));
    let said = Stated {
        refusal: refusal("part.out-of-reach", "no way"),
        tested: None,
    };
    let mut failed = Failed::default();
    let of = |f: &Failed, free: &[Frame], passed| match f.whose(place, free, passed) {
        Whose::Anybodys => "anybody's",
        Whose::Theirs => "theirs",
        Whose::Others(_) => "others'",
    };
    let first = [tall, tall, usual, usual];
    let then = [usual, usual, tall, tall];
    let mixed = [tall, usual, tall, usual];
    assert_eq!(of(&failed, &first, false), "anybody's");
    assert_eq!(
        failed.went(place, &[tall, tall], said.clone(), (5, false)),
        1
    );
    assert_eq!(of(&failed, &first, true), "others'");
    assert_eq!(of(&failed, &then, true), "theirs");
    assert_eq!(of(&failed, &mixed, true), "theirs");
    // Only they are free: they wait as any do.
    assert_eq!(of(&failed, &[tall, tall], true), "anybody's");
    // What was in the way is gone: it is anybody's.
    assert_eq!(of(&failed, &first, false), "anybody's");
    // It is kept for those who have it now, while they are free, and for as long as it may take them to get there.
    failed.has_turn(place, &then, 0);
    assert_eq!(of(&failed, &first, false), "others'");
    assert_eq!(of(&failed, &then, false), "theirs");
    assert_eq!(of(&failed, &[tall, tall, usual], false), "anybody's");
    failed.no_turn(id(1));
    assert_eq!(of(&failed, &first, false), "anybody's");
    // They were refused before they lifted: they had their turn, and the last ones there are have theirs.
    assert_eq!(of(&failed, &then, true), "others'");
    assert_eq!(of(&failed, &mixed, true), "theirs");
    assert_eq!(
        failed.went(place, &[tall, usual], said.clone(), (5, false)),
        1
    );
    // All have: it is passed over for everybody, and then anybody's, longer each time.
    for free in [&first, &then, &mixed] {
        assert_eq!(of(&failed, free, true), "anybody's");
        assert_eq!(of(&failed, free, false), "anybody's");
    }
    // Found none again: a new round begins.
    assert_eq!(
        failed.went(place, &[tall, tall], said.clone(), (5, false)),
        2
    );
    assert_eq!(of(&failed, &first, true), "others'");
    assert_eq!(of(&failed, &then, true), "theirs");
    failed.has_turn(place, &then, 0);
    assert_eq!(
        failed.went(place, &[usual, usual], said.clone(), (5, false)),
        1
    );
    assert_eq!(of(&failed, &then, true), "others'");
    assert_eq!(of(&failed, &mixed, true), "theirs");
    assert_eq!(
        failed.went(place, &[tall, usual], said.clone(), (5, false)),
        2
    );
    // One more has joined who is unlike them: that is another crew.
    let more = [tall, tall, usual, usual, short];
    assert_eq!(of(&failed, &more, true), "others'");
    // Another part stands there now: another way.
    assert_eq!(failed.went(place, &[tall, tall], said, (6, false)), 1);
    assert_eq!(of(&failed, &then, true), "theirs");
}

/// Five who all differ in height, and two parts that will do for one place: each two of them have it once, and one crew
/// goes again with the other part. Then all rest until the place is passed over no more: that crew begins no new round, nor
/// does one that goes in the turn of others who never came.
#[test]
fn i9142_once_each_crew_has_had_a_place_all_rest() {
    use replica::kinds::sizes::Size;
    let id = |n| Id::new(replica::ids::Scope([7; 16]), n).unwrap();
    let place = (id(1), 3);
    let five = [1_840, 1_700, 1_800, 1_760, 1_720].map(|mm| (Size::Standard, mm));
    let said = Stated {
        refusal: refusal("carry-unproven", "no way"),
        tested: None,
    };
    // Who has it next, in the order the build asks them, while it is passed over.
    let next = |f: &Failed| -> Option<Vec<Frame>> {
        let mut all = vec![five.to_vec()];
        all.extend(
            orders(&five)
                .iter()
                .map(|o| o.iter().map(|k| five[*k]).collect()),
        );
        all.into_iter()
            .find(|free| matches!(f.whose(place, free, true), Whose::Theirs))
    };
    let mut failed = Failed::default();
    failed.went(place, &five[..2], said.clone(), (9, false));
    let mut lifts = 1;
    while let Some(free) = next(&failed) {
        failed.has_turn(place, &free, 0);
        // One of them never comes: the place is anybody's, and two go who have had it.
        let lost = lifts == 4;
        if lost {
            failed.no_turn(id(1));
        }
        let who = if lost { &five[..2] } else { &free[..2] };
        failed.went(place, who, said.clone(), (9, false));
        lifts += 1;
        assert!(lifts <= 10, "each two of five once");
    }
    assert_eq!(lifts, 10);
    // It is passed over still, and the same two go with the other part.
    failed.went(place, &five[..2], said.clone(), (9, true));
    assert_eq!(next(&failed), None, "all have had it, and rest");
    assert!(matches!(failed.whose(place, &five, true), Whose::Anybodys));
    // Something has changed there, or its time is up: it was passed over no more, and all may try it anew.
    failed.went(place, &five[..2], said, (9, false));
    assert!(next(&failed).is_some());
}

/// #9242: three parts would do for a place that nobody finds a way to. Each is brought once, whoever brings it, and only
/// when every crew has had it too is the place asked after the others: until another lies there or somebody else is free.
/// With another part in the build a new round begins.
#[test]
fn i9242_a_place_is_tried_in_vain_once_each_part_and_each_crew_was_there() {
    use replica::kinds::sizes::Size;
    let id = |n| Id::new(replica::ids::Scope([7; 16]), n).unwrap();
    let place = (id(1), 3);
    let three = [1_840, 1_700, 1_800].map(|mm| (Size::Standard, mm));
    let said = || Stated {
        refusal: refusal("carry-load-blocked", "no way"),
        tested: None,
    };
    let (parts, more) = ([id(11), id(12), id(13)], [id(11), id(12), id(13), id(14)]);
    let mut failed = Failed::default();
    let in_vain =
        |f: &Failed, free: &[Frame], parts: &[Id]| f.in_vain(place, free, parts.iter().copied());
    let brings = |f: &mut Failed, part| f.brings(place, part, None).map_or(0, |all| all.len());
    assert!(!in_vain(&failed, &three, &parts), "nobody was there");
    failed.went(place, &three[..2], said(), (9, false));
    assert_eq!(brings(&mut failed, parts[0]), 1);
    failed.went(place, &three[..2], said(), (9, true));
    assert_eq!(brings(&mut failed, parts[1]), 2);
    failed.went(place, &three[..2], said(), (9, true));
    assert_eq!(brings(&mut failed, parts[2]), 3);
    assert!(!in_vain(&failed, &three, &parts), "others have not had it");
    assert!(in_vain(&failed, &three[..2], &parts), "only these are free");
    failed.went(place, &three[1..], said(), (9, true));
    assert_eq!(brings(&mut failed, parts[2]), 3);
    failed.went(place, &[three[0], three[2]], said(), (9, true));
    assert!(in_vain(&failed, &three, &parts));
    assert!(!in_vain(&failed, &three, &more), "another part lies there");
    assert!(!in_vain(&failed, &three[..1], &parts), "too few to tell");
    // The place was open again, and there was no way once more: that is a new round.
    failed.went(place, &three[..2], said(), (9, false));
    assert_eq!(brings(&mut failed, parts[0]), 1);
    assert!(!in_vain(&failed, &three[..2], &parts));
    brings(&mut failed, parts[1]);
    failed.went(place, &three[..2], said(), (10, true));
    assert_eq!(brings(&mut failed, parts[0]), 1, "the build has changed");
}

/// #9242: a build says how many parts were tried, from which sides, and what its members can do: only what it knows.
#[test]
fn i9242_a_build_says_from_which_sides_its_parts_were_tried() {
    let id = |n| Id::new(replica::ids::Scope([7; 16]), n).unwrap();
    let of = |sides: &[Option<&'static str>]| -> Brought {
        (11..).map(id).zip(sides.iter().copied()).collect()
    };
    let to = [2_000_000, 3_000_000];
    for (from, is) in [
        ([9_000_000, 4_000_000], "east"),
        ([-3_000_000, 3_000_000], "west"),
        ([2_500_000, -3_000_000], "north"),
        ([1_000_000, 9_000_000], "south"),
    ] {
        assert_eq!(side([from, to]), is);
    }
    let (east, south) = (Some("east"), Some("south"));
    assert_eq!(
        tried(&of(&[east, south, east]), 2, true),
        "; 3 parts like it were tried, from the east and south, and none got there; next: one from the north or west of it may get there: 2 of you leave the build, carry one to that side and join again"
    );
    let one = tried(&of(&[east]), 2, true);
    let from = "; one part that would do was tried, from the east, and did not get there; next: ";
    assert!(one.starts_with(from), "{one}");
    // Of a single one there is no more to say than the reason does, but for what somebody can do.
    assert_eq!(tried(&of(&[east]), 2, false), "");
    assert_eq!(tried(&of(&[None]), 2, true), "");
    // Of one it isn't known from where: then nothing is said of sides.
    assert_eq!(
        tried(&of(&[east, None]), 2, true),
        "; 2 parts like it were tried and none got there"
    );
    let all = tried(&of(&SIDES.map(Some)), 2, true);
    let every = "from the north, east, south and west, and none got there";
    assert!(all.ends_with(every), "{all}");
    assert_eq!(tried(&of(&[]), 2, true), "");
}
