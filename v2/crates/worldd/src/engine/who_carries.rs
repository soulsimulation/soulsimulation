//! #9142: who of a build carries a part to a place that one of its crews found no way to. Whoever joined first is asked
//! first, and may be too wide or too tall for the way: a low floor, a gap between two posts. So while the place is passed
//! over it is open at once to each other crew there is among those free, the narrowest and of them the lowest first, but
//! whoever reaches less than most after all others. Each has it once, also one that is refused before it lifts. Where none
//! has a way, or its time is up, it is anybody's again, longer passed over each time, and the build says who could try it
//! instead.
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
    /// Which crews have had it in this round: a new one begins as one of them finds no way again.
    had: BTreeSet<Vec<Frame>>,
    /// Whose it is now, passed over no more, and until when.
    turn: Option<(Vec<Frame>, Micros)>,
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

impl Failed {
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
        let mut more = orders(free).into_iter();
        let more = more.any(|order| {
            let who: Vec<Frame> = order.iter().take(n).map(|k| free[*k]).collect();
            !went.had.contains(&least(&who, n))
        });
        if more { others() } else { Whose::Anybodys }
    }

    /// Those who are asked first of `free` have `place` now, which was passed over: it is kept for them on their way there,
    /// and they have had their turn, however it ends.
    pub(super) fn has_turn(&mut self, place: (Id, u64), free: &[Frame], now: Micros) {
        if let Some(went) = self.0.get_mut(&place) {
            let n = went.had.iter().map(Vec::len).max().unwrap_or(0);
            let who = least(&free[..n.min(free.len())], n);
            went.had.insert(who.clone());
            went.turn = Some((who, now + THEIR_TURN));
        }
    }

    /// Nobody of `plan` comes to have the place kept for them: it is anybody's.
    pub(super) fn no_turn(&mut self, plan: Id) {
        let of_it = self.0.iter_mut().filter(|(place, _)| place.0 == plan);
        of_it.for_each(|(_, went)| went.turn = None);
    }

    /// A crew of those `who` found no way to `place`, with `built` parts in the build. How often such a one has.
    fn went(&mut self, place: (Id, u64), who: &[Frame], said: Stated, built: usize) -> u32 {
        let went = self.0.entry(place).or_insert_with(|| Went {
            times: BTreeMap::new(),
            had: BTreeSet::new(),
            turn: None,
            said: said.clone(),
            built,
        });
        if went.built != built {
            went.times.clear();
            went.had.clear();
        }
        let who = least(who, who.len());
        let theirs = went.turn.take().is_some_and(|(turn, _)| turn == who);
        if !theirs && went.had.contains(&who) {
            went.had.clear();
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
            let least_go = least(&all, who.len()) == least(&who, who.len());
            if least_go && who.iter().any(|f| is_large(*f)) {
                let ms = self.activities.members(crew).unwrap_or_default().iter();
                let large = ms.filter(|m| is_large(hand_up::frame_of(c, m.body)));
                let large: Vec<_> = large.map(|m| seen_as(tree, &self.closed, m.body)).collect();
                let next = format!(
                    "; next: one no wider or taller than most joins, or takes the place of {}",
                    large.join(" or ")
                );
                // After what was in the way, before how it was looked for: the end of long words is cut off.
                let said = &mut reason.refusal.detail;
                let at = said.find("; ").unwrap_or(said.len());
                said.insert_str(at, &next);
            }
            let built = tree.handle(place.0).and_then(|h| tree.children(h));
            let built = built.map_or(0, <[_]>::len);
            let times = self.failed.went(place, &who, reason.clone(), built);
            minutes = crate::assembly::minutes_after(times - 1).min(LONGEST);
        }
        // #11635: with nobody named, those who stood by its way are waited for besides the clock.
        let by_way = self.stood_by_way(tree, c, (parent, crew), &reason, now);
        let asm = self.asm.as_mut();
        let asm = asm.ok_or_else(|| refusal("seating-off", "the world's kinds join no parts"))?;
        let said = skip(asm, reason);
        let said = asm.passed_by_those(place, by_way).unwrap_or(said);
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
    assert_eq!(failed.went(place, &[tall, tall], said.clone(), 5), 1);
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
    assert_eq!(failed.went(place, &[tall, usual], said.clone(), 5), 1);
    // All have: it is passed over for everybody, and then anybody's, longer each time.
    for free in [&first, &then, &mixed] {
        assert_eq!(of(&failed, free, true), "anybody's");
        assert_eq!(of(&failed, free, false), "anybody's");
    }
    // Found none again: a new round begins.
    assert_eq!(failed.went(place, &[tall, tall], said.clone(), 5), 2);
    assert_eq!(of(&failed, &first, true), "others'");
    assert_eq!(of(&failed, &then, true), "theirs");
    failed.has_turn(place, &then, 0);
    assert_eq!(failed.went(place, &[usual, usual], said.clone(), 5), 1);
    assert_eq!(of(&failed, &then, true), "others'");
    assert_eq!(of(&failed, &mixed, true), "theirs");
    assert_eq!(failed.went(place, &[tall, usual], said.clone(), 5), 2);
    // One more has joined who is unlike them: that is another crew.
    let more = [tall, tall, usual, usual, short];
    assert_eq!(of(&failed, &more, true), "others'");
    // Another part stands there now: another way.
    assert_eq!(failed.went(place, &[tall, tall], said, 6), 1);
    assert_eq!(of(&failed, &then, true), "theirs");
}
