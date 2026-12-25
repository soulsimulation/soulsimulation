//! #9142: who of a build carries a part to a place that one of its crews found no way to. Whoever joined first is asked
//! first, and may be too wide or too tall for the way: a low floor, a gap between two posts. So the place is open at once
//! to as many others, the narrowest of those free and of them the lowest. Where they have no way either, it is passed
//! over as any other, longer each time, and the build says who could try it instead.
use super::*;
use crate::assembly::Stated;
use crate::engine::hand_up::{Frame, is_large};

/// How often crews of one size found no way to a place, and with what words the last one ended.
struct Went {
    times: BTreeMap<Vec<Frame>, u32>,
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
    /// Theirs, though it is passed over: they have not tried it, and are the narrowest there are.
    Theirs,
    /// Those narrower than they are go first. What the last crew ended with.
    Others(Stated),
}

/// The least of `of`, as many as `n`.
fn least(of: &[Frame], n: usize) -> Vec<Frame> {
    let mut all = of.to_vec();
    all.sort_unstable();
    all.truncate(n);
    all
}

impl Failed {
    /// Whose `place` is, of those who are free, in the order they are asked in. `passed`: it is passed over.
    pub(super) fn whose(&self, place: (Id, u64), free: &[Frame], passed: bool) -> Whose {
        let Some(went) = self.0.get(&place) else {
            return Whose::Anybodys;
        };
        let n = went.times.keys().map(Vec::len).max().unwrap_or(0);
        if free.len() < n {
            return Whose::Anybodys;
        }
        let best = least(free, n);
        let tried = went.times.contains_key(&best);
        match (least(&free[..n], n) == best, tried) {
            (true, false) => Whose::Theirs,
            (true, true) => Whose::Anybodys,
            (false, true) if passed => Whose::Anybodys,
            (false, _) => Whose::Others(went.said.clone()),
        }
    }

    /// A crew of those `who` found no way to `place`, with `built` parts in the build. How often such a one has.
    fn went(&mut self, place: (Id, u64), who: &[Frame], said: Stated, built: usize) -> u32 {
        let went = self.0.entry(place).or_insert_with(|| Went {
            times: BTreeMap::new(),
            said: said.clone(),
            built,
        });
        if went.built != built {
            went.times.clear();
        }
        (went.said, went.built) = (said, built);
        let times = went.times.entry(least(who, who.len())).or_default();
        *times += 1;
        *times
    }

    /// Forgets the places that are filled or gone.
    pub(super) fn retain(&mut self, tree: &Tree) {
        let open = |(plan, slot): &(Id, u64)| {
            tree.handle(*plan).is_some() && crate::assembly::in_slot(tree, *plan, *slot).is_none()
        };
        self.0.retain(|place, _| open(place));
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
            minutes = crate::assembly::minutes_after(times - 1);
        }
        let asm = self.asm.as_mut();
        let asm = asm.ok_or_else(|| refusal("seating-off", "the world's kinds join no parts"))?;
        let said = skip(asm, reason);
        Ok(asm.passed_for(place, minutes, now).unwrap_or(said))
    }
}

#[test]
fn i9142_a_place_with_no_way_for_some_is_open_to_the_narrowest_once() {
    use replica::kinds::sizes::Size;
    let id = |n| Id::new(replica::ids::Scope([7; 16]), n).unwrap();
    let place = (id(1), 3);
    let (usual, tall) = ((Size::Standard, 1_750), (Size::Standard, 1_950));
    let said = Stated {
        refusal: refusal("part.out-of-reach", "no way"),
        tested: None,
    };
    let mut failed = Failed::default();
    let first = [tall, tall, usual, usual];
    let then = [usual, usual, tall, tall];
    let of = |f: &Failed, free: &[Frame], passed| match f.whose(place, free, passed) {
        Whose::Anybodys => "anybody's",
        Whose::Theirs => "theirs",
        Whose::Others(_) => "others'",
    };
    assert_eq!(of(&failed, &first, false), "anybody's");
    assert_eq!(failed.went(place, &[tall, tall], said.clone(), 5), 1);
    assert_eq!(of(&failed, &first, true), "others'");
    assert_eq!(of(&failed, &then, true), "theirs");
    // Only they are free: they wait as any do.
    assert_eq!(of(&failed, &[tall, tall], true), "anybody's");
    // The others have no way either: it is passed over for everybody, and then theirs again.
    assert_eq!(failed.went(place, &[usual, usual], said.clone(), 5), 1);
    assert_eq!(of(&failed, &first, true), "anybody's");
    assert_eq!(of(&failed, &then, true), "anybody's");
    assert_eq!(of(&failed, &first, false), "others'");
    assert_eq!(failed.went(place, &[usual, usual], said.clone(), 5), 2);
    // Another part stands there now: another way.
    assert_eq!(failed.went(place, &[tall, tall], said, 6), 1);
    assert_eq!(of(&failed, &then, true), "theirs");
}
