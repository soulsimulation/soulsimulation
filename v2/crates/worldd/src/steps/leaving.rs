//! A member that leaves: what it holds is braced or handed on first, and its leave is kept until then.

use super::*;

/// What answers an accepted leave across a restart: its intent, its body, its actor's key and its request.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct PendingLeaveAnswer {
    pub intent: Id,
    pub body: Id,
    pub key: Vec<u8>,
    pub request: replica::intents::Intent,
}

fn leave_answer_refusal() -> Refusal {
    refusal(
        "member.leave-answer-context",
        "a pending leave lacks its matching accepted answer context",
    )
}

/// Whether `answer` is the accepted request of the leave `ids` names: the same intent, body and activity, a leave, and
/// asked by the actor its act was made for (a Soul's own; a creator driving the body, whose act names the body as its
/// Soul).
fn leave_answer_matches(answer: &PendingLeaveAnswer, ids: &[Value]) -> bool {
    let [intent, soul, body, target] = ids else {
        return false;
    };
    let id = |v: &Value| read_id(v).ok();
    let actor = match answer.request.actor {
        Actor::Soul(s) => id(soul) == Some(s),
        _ => id(soul).is_some() && id(soul) == id(body),
    };
    id(intent) == Some(answer.intent)
        && id(body) == Some(answer.body)
        && actor
        && id(target)
            .is_some_and(|t| answer.request.target == Some(replica::intents::Target::Node(t)))
        && answer.request.verb.as_str() == "activity:leave"
        && !answer.key.is_empty()
}

impl PendingLeaveAnswer {
    pub(super) fn value(&self) -> Value {
        Value::Array(vec![
            self.intent.to_value(),
            self.body.to_value(),
            Value::Bytes(self.key.clone()),
            self.request.to_value(),
        ])
    }

    pub(super) fn read(value: &Value) -> R<Self> {
        let Value::Array(values) = value else {
            return Err(leave_answer_refusal());
        };
        let [intent, body, Value::Bytes(key), request] = values.as_slice() else {
            return Err(leave_answer_refusal());
        };
        let bytes = replica::encode::encode(request).map_err(|_| leave_answer_refusal())?;
        Ok(Self {
            intent: read_id(intent)?,
            body: read_id(body)?,
            key: key.clone(),
            request: replica::intents::Intent::read(&bytes)?,
        })
    }
}

pub(super) fn leave_ids(act: &Act) -> Vec<Value> {
    vec![
        act.id.to_value(),
        act.soul.to_value(),
        act.body.to_value(),
        act.target.unwrap_or(act.body).to_value(),
    ]
}

fn leave_from_ids(ids: &[Value]) -> R<Act> {
    let [intent, soul, body, target] = ids else {
        return Err(leave_answer_refusal());
    };
    Ok(Act {
        id: read_id(intent)?,
        soul: read_id(soul)?,
        body: read_id(body)?,
        target: Some(read_id(target)?),
        verb: Verb::Leave,
        params: BTreeMap::new(),
    })
}

pub(super) fn parked_value(records: &[(Act, Value)]) -> Value {
    let rows = records
        .iter()
        .map(|(act, answer)| Value::Array(vec![Value::Array(leave_ids(act)), answer.clone()]))
        .collect();
    Value::Array(vec![Value::Uint(1), Value::Array(rows)])
}

/// The rows of [`F_PARKED_LEAVES`], their answers unchecked: only the commit fills an empty one.
fn read_parked_shape(value: &Value) -> R<Vec<(Act, Value)>> {
    let Value::Array(top) = value else {
        return Err(leave_answer_refusal());
    };
    let [Value::Uint(1), Value::Array(records)] = top.as_slice() else {
        return Err(leave_answer_refusal());
    };
    let mut out: Vec<(Act, Value)> = Vec::new();
    for record in records {
        let Value::Array(pair) = record else {
            return Err(leave_answer_refusal());
        };
        let [Value::Array(ids), answer] = pair.as_slice() else {
            return Err(leave_answer_refusal());
        };
        let act = leave_from_ids(ids)?;
        if out.last().is_some_and(|(last, _)| last.id >= act.id) {
            return Err(leave_answer_refusal());
        }
        out.push((act, answer.clone()));
    }
    Ok(out)
}

/// The rows of [`F_PARKED_LEAVES`], each answer checked against its leave: a restart trusts nothing else.
pub(super) fn read_parked(value: &Value) -> R<Vec<(Act, PendingLeaveAnswer)>> {
    read_parked_shape(value)?
        .into_iter()
        .map(|(act, context)| {
            let answer = PendingLeaveAnswer::read(&context)?;
            if !leave_answer_matches(&answer, &leave_ids(&act)) {
                return Err(leave_answer_refusal());
            }
            Ok((act, answer))
        })
        .collect()
}

/// The leaves kept waiting on `activity`'s node, in intent order.
pub(in crate::engine) fn parked_leaves(tree: &Tree, activity: Id) -> R<Vec<Act>> {
    let Some(value) = tree
        .handle(activity)
        .and_then(|h| tree.node(h))
        .and_then(|n| n.fields().get(&F_PARKED_LEAVES))
    else {
        return Ok(Vec::new());
    };
    Ok(read_parked(value)?
        .into_iter()
        .map(|(act, _)| act)
        .collect())
}

/// The leaves kept on `activity`'s node, read by their shape alone: a row just written has no answer yet.
pub(in crate::engine) fn leaves_kept_on(tree: &Tree, activity: Id) -> Vec<Act> {
    tree.handle(activity)
        .and_then(|h| tree.node(h))
        .and_then(|n| n.fields().get(&F_PARKED_LEAVES))
        .and_then(|v| read_parked_shape(v).ok())
        .map(|rows| rows.into_iter().map(|(a, _)| a).collect())
        .unwrap_or_default()
}

/// Fills each new leave's answer in `effects` from `lookup` (the open request of that intent), as part of the same
/// commit that keeps it: a whole batch is checked before any of it changes.
pub fn append_member_leave_answers(
    effects: &mut [Effect],
    mut lookup: impl FnMut(Id) -> Option<PendingLeaveAnswer>,
) -> R<()> {
    let mut filled = Vec::new();
    for (index, effect) in effects.iter().enumerate() {
        let replica::effects::Body::Changes(changes) = &effect.body else {
            continue;
        };
        for (at, change) in changes.iter().enumerate() {
            let replica::effects::Change::Set {
                field: F_PARKED_LEAVES,
                to,
                ..
            } = &change.change
            else {
                continue;
            };
            let mut records = read_parked_shape(to)?;
            for (act, context) in &mut records {
                let answer = if *context == Value::Array(Vec::new()) {
                    lookup(act.id).ok_or_else(leave_answer_refusal)?
                } else {
                    PendingLeaveAnswer::read(context)?
                };
                if !leave_answer_matches(&answer, &leave_ids(act)) {
                    return Err(leave_answer_refusal());
                }
                *context = answer.value();
            }
            filled.push((index, at, parked_value(&records)));
        }
    }
    for (index, at, value) in filled {
        if let replica::effects::Body::Changes(changes) = &mut effects[index].body
            && let replica::effects::Change::Set { to, .. } = &mut changes[at].change
        {
            *to = value;
        }
    }
    Ok(())
}

/// The answers of every leave kept waiting in `tree` (a restart's), each checked against its leave. A row that does
/// not read is named and set aside: its activity keeps what it holds, and the world starts.
pub fn pending_member_leave_answers(tree: &Tree) -> Vec<PendingLeaveAnswer> {
    let mut answers = Vec::new();
    let mut todo = vec![tree.root()];
    while let Some(handle) = todo.pop() {
        if let Some(children) = tree.children(handle) {
            todo.extend_from_slice(children);
        }
        let Some(value) = tree
            .node(handle)
            .and_then(|n| n.fields().get(&F_PARKED_LEAVES))
        else {
            continue;
        };
        match read_parked(value) {
            Ok(found) => answers.extend(found.into_iter().map(|(_, answer)| answer)),
            Err(error) => eprintln!("worldd: {}: {}", error.name, error.detail),
        }
    }
    answers
}

/// Why the leave waits of one who holds a standing part that is not braced, while its build brings what braces it.
const LEAVE_BRACING: &str = "member.leave-bracing";

/// How long a refused way out of its place is kept while the crew stands where it stood, µs.
pub(super) const UNSEAT_AGAIN: Micros = 1_000_000;

/// The same as [`LEAVE_BRACING`] in an activity that takes its plan apart: it goes once nothing hangs any more in what it
/// holds and somebody else has hold of that, or it lies (#7793).
const LEAVE_UNLOADING: &str = "member.leave-unloading";

/// How long a build in which a holder's leave waits goes on with nothing in a crew's hands, between one part brought
/// into its place and the next, µs of world time ([`Engine::decide_bracing`]).
pub(super) const BRACING_MOST: Micros = 60_000_000;

/// How long after that a leave is met as if nothing could brace the part, before the build tries again: time to begin
/// to lay the part down where there is room.
pub(super) const BRACING_RESTS: Micros = 10_000_000;

impl Engine {
    /// A current construction scope, distinct from the ordinary crew that owns the grips.
    pub(super) fn scope(&self, tree: &Tree, parent: Id) -> Option<(Id, &[Member])> {
        let (_, kind, members) = self.activities.memberships().find(|x| x.0 == parent)?;
        let n = tree.node(tree.handle(parent)?)?;
        if self.activities.started(parent)
            && self.member_mode(kind) == Some("assembly")
            && n.fields().get(&sim::activity::F_MEMBER_SCOPE) == Some(&Value::Uint(1))
        {
            Some((self.build_parent(tree, parent)?, members))
        } else {
            None
        }
    }

    /// Whether build `parent` stands still for a member's leave: one waits, and the build does not go on to bring what
    /// lets it go ([`Engine::decide_bracing`]).
    pub(super) fn scope_leaving(&self, tree: &Tree, parent: Id) -> bool {
        self.goes_on_with(parent).is_none() && self.leave_pending(tree, parent)
    }

    fn leave_pending(&self, tree: &Tree, parent: Id) -> bool {
        let pending = |a| {
            self.held
                .get(&a)
                .is_some_and(|acts| acts.iter().any(|act| act.verb == Verb::Leave))
                || !parked_leaves(tree, a).is_ok_and(|v| v.is_empty())
        };
        pending(parent)
            || self
                .activities
                .ids()
                .into_iter()
                .any(|a| member_parent(tree, a) == Some(parent) && pending(a))
    }

    /// The places build `parent` goes on to fill while a leave waits, if it does.
    pub(super) fn goes_on_with(&self, parent: Id) -> Option<&BTreeSet<u64>> {
        let b = self.bracing.get(&parent)?;
        (!b.places.is_empty()).then_some(&b.places)
    }

    /// #9983: whether build `parent` goes on although a leave waits, and with which places: decided once a pass, and as
    /// laying down what a leaving member holds is refused, which alone begins it ([`Engine::braced_instead`]), so that
    /// every reader has one answer. It does when each leave that waits is that of somebody who holds a standing part not
    /// braced yet that could not be laid down, the members, the leaving ones among them, are enough to brace it, what
    /// braces it lies ready or is in a crew's hands, and no crew brings a standing part back or down. For
    /// [`BRACING_MOST`] at most in which nothing goes on: then a leave is met as if nothing could, and only when it still
    /// waits after [`BRACING_RESTS`] does the build go on again.
    pub(super) fn decide_bracing(&mut self, tree: &Tree, parent: Id, now: Micros) {
        if !self.bracing.contains_key(&parent) {
            return;
        }
        if !self.leave_pending(tree, parent) {
            self.bracing.remove(&parent);
            return;
        }
        let crews: Vec<Id> = (self.activities.ids().into_iter())
            .filter(|&a| member_parent(tree, a) == Some(parent))
            .collect();
        let in_hand = crews.iter().any(|a| {
            self.carries.contains_key(a)
                || self.taking.contains_key(a)
                || self.raising.contains_key(a)
                || self.asm.as_ref().is_some_and(|s| s.busy(*a))
        });
        let filled = self.scope(tree, parent).map_or(0, |(plan, _)| {
            let parts = tree.handle(plan).and_then(|h| tree.children(h));
            let parts = parts.unwrap_or(&[]).iter();
            parts
                .filter(|h| tree.node(**h).is_some_and(|n| n.slot().is_some()))
                .count()
        });
        let out = (self.activities.memberships())
            .any(|(a, kind, _)| a == parent && self.member_takes_apart(kind));
        let places = match out {
            true => self.takes_what_hangs(tree, parent, &crews),
            false => self.brings_what_braces(tree, parent, &crews),
        };
        if let Some(b) = self.bracing.get_mut(&parent) {
            b.read(places, in_hand, filled, now);
        }
    }

    /// The places whose parts brace what those hold who are leaving build `parent`, when it can bring them
    /// ([`Engine::decide_bracing`]). `crews`: its crews.
    fn brings_what_braces(&self, tree: &Tree, parent: Id, crews: &[Id]) -> Option<BTreeSet<u64>> {
        let (plan, members) = self.scope(tree, parent)?;
        let asm = self.asm.as_ref()?;
        // One that stands only while held and comes down cannot be braced any more. Another part set down short of its
        // place, as each in hand is after a restart, is taken up again.
        let stands = |a: &Id| {
            // What it holds: the stock name it was given is cleared as it takes the part up.
            let part = holds_on(tree, *a).map(|h| h.load);
            let part = part.or_else(|| named_load(tree, *a));
            let part = part.and_then(|p| tree.node(tree.handle(p)?));
            part.is_none_or(|n| asm.structure().stands(plain(n.kind().as_str())))
        };
        let down = |a: &Id| {
            self.raise_down(*a)
                || asm.returning(*a)
                || self.carry_landings.contains_key(a)
                || self.carries.get(a).is_some_and(Carry::lowering)
        };
        if crews.iter().filter(|a| stands(a)).any(down) {
            return None;
        }
        let leaving = self.refused_leavers(tree, parent, crews)?;
        let site = tree.node(tree.handle(plan)?)?;
        let ground = tree.handle(site.parent()?)?;
        let claims = crews.iter().filter_map(|a| named_load(tree, *a)).collect();
        let loose = self.loose_stock(tree, ground, (plan, members), &claims);
        // A part a crew has taken on for its place is as good as lying ready: the last of its kind lies nowhere else.
        let ready = |place: u64| {
            let has = crews
                .iter()
                .find(|a| goal_of(tree, **a) == Some((plan, place)));
            match has.and_then(|a| self.activities.members(*a)) {
                Some(crew) => Some(crew.len() as u64),
                None => self.lies_for(&loose, site.kind(), place, None),
            }
        };
        let mut places = BTreeSet::new();
        for body in leaving {
            let place = self.place_held_by(tree, plan, crews, body)?;
            let left = asm.structure().to_brace(tree, plan, place);
            if left.is_empty() {
                continue;
            }
            let ours = |b: Id| members.iter().any(|m| m.body == b);
            let hands = asm
                .structure()
                .hands_to_brace(tree, plan, place, ready, ours)?;
            if hands > members.len() as u64 {
                return None;
            }
            places.extend(left);
        }
        // All of it, or none: with only some of it in, the part could neither stand by itself nor be laid down any more.
        let kinds = &self.rules.kinds.get(site.kind().as_str())?.slots;
        let has = |place: &u64| {
            let of = |a: &Id| goal_of(tree, *a) == Some((plan, *place));
            crews.iter().any(of)
        };
        let to_bring = places.iter().filter(|p| !has(p)).map(|p| kinds.get(p));
        let to_bring: Vec<_> = to_bring.collect::<Option<_>>()?;
        if !each_has_its_own(to_bring.into_iter(), &loose) {
            return None;
        }
        (!places.is_empty()).then_some(places)
    }

    /// Who is leaving build `parent`, once each of their leaves was refused the laying down of what they hold: none while
    /// that is still judged of one.
    pub(super) fn refused_leavers(
        &self,
        tree: &Tree,
        parent: Id,
        crews: &[Id],
    ) -> Option<BTreeSet<Id>> {
        let mut leaves: Vec<(Id, Id)> = Vec::new();
        for a in crews.iter().chain([&parent]) {
            let held = self.held.get(a).into_iter().flatten();
            leaves.extend(
                held.filter(|x| x.verb == Verb::Leave)
                    .map(|x| (x.id, x.body)),
            );
            leaves.extend(parked_leaves(tree, *a).ok()?.iter().map(|x| (x.id, x.body)));
        }
        // While it is still judged whether one's part can be laid down, nothing is begun.
        let refused = &self.bracing.get(&parent)?.refused;
        let all = leaves.iter().all(|(leave, _)| refused.contains(leave));
        all.then(|| leaves.into_iter().map(|(_, body)| body).collect())
    }

    /// The place of `plan` whose part `body` stands holding in one of `crews`, with nothing on its way there.
    fn place_held_by(&self, tree: &Tree, plan: Id, crews: &[Id], body: Id) -> Option<u64> {
        let crew = self.activities.holder(body).filter(|a| crews.contains(a))?;
        let holds = holds_on(tree, crew).filter(|h| h.phase == grips::HELD)?;
        if self.crew_busy(crew) || self.carries.contains_key(&crew) || holds.of(body).is_none() {
            return None;
        }
        let part = tree.node(tree.handle(holds.load)?)?;
        part.slot().filter(|_| part.parent() == Some(plan))
    }

    /// [`Engine::brings_what_braces`] for an activity that takes its plan apart (#7793): the places whose parts would
    /// fall with what those hold who are leaving, and the places of what they hold, while enough of the others have
    /// their hands free. Those parts come out in the usual order; with nothing left there one of the others takes hold
    /// of the standing part too, for it is their next work, and the leaver goes.
    fn takes_what_hangs(&self, tree: &Tree, parent: Id, crews: &[Id]) -> Option<BTreeSet<u64>> {
        let (plan, members) = self.scope(tree, parent)?;
        let leaving = self.refused_leavers(tree, parent, crews)?;
        let keeps = self.asm.as_ref()?.structure().keeps(tree, plan)?;
        let mut places = BTreeSet::new();
        let mut hangs = false;
        for body in &leaving {
            let place = self.place_held_by(tree, plan, crews, *body)?;
            let kept = keeps.get(&place)?;
            hangs |= !kept.is_empty();
            places.extend(kept);
            places.insert(place);
        }
        let holds = |a: Id| holds_on(tree, a).is_some_and(|h| h.phase == grips::HELD);
        let works = |m: &&Member| {
            !leaving.contains(&m.body) && !self.activities.holder(m.body).is_some_and(holds)
        };
        let needs = if hangs { 2 } else { 1 };
        (members.iter().filter(works).count() >= needs).then_some(places)
    }

    /// #9983: laying down the part that crew `activity` holds was refused as its member's leave `leave` asked it: that
    /// leave waits until the part is braced instead, when its build can go on to do so. Why it waits, then.
    fn braced_instead(
        &mut self,
        live: &Tree,
        activity: Id,
        leave: Id,
        now: Micros,
    ) -> Option<Refusal> {
        let parent = member_parent(live, activity)?;
        let begun = self
            .bracing
            .entry(parent)
            .or_insert_with(|| Bracing::new(now));
        begun.refused.insert(leave);
        self.decide_bracing(live, parent, now);
        self.until_braced(live, activity, leave)
    }

    /// Why leave `leave` of crew `activity` waits while its build goes on to brace the part it holds
    /// ([`Engine::braced_instead`]). None when it does not.
    fn until_braced(&self, live: &Tree, activity: Id, leave: Id) -> Option<Refusal> {
        let parent = member_parent(live, activity)?;
        self.goes_on_with(parent)?;
        let part = show(holds_on(live, activity)?.load);
        let begun = self.bracing.get(&parent)?;
        let out = (self.activities.memberships())
            .any(|(a, kind, _)| a == parent && self.member_takes_apart(kind));
        let (name, words) = match out {
            true => (
                LEAVE_UNLOADING,
                format!(
                    "you hold {part}. The others take out what still hangs in it, and then one of them takes hold of it too, or it is laid down: you go then"
                ),
            ),
            false => (
                LEAVE_BRACING,
                format!(
                    "you hold {part}, which falls until it is braced. The others are bringing what braces it: you go as soon as it is in"
                ),
            ),
        };
        begun.refused.contains(&leave).then(|| refusal(name, words))
    }

    /// #9983: whether member `a`'s leave of crew `activity` waits on until its part is braced: then it is kept, the
    /// member holding on. Not before laying the part down was refused: where it can be, it is laid down as ever.
    pub(in crate::engine) fn leaves_once_braced(
        &mut self,
        live: &Tree,
        activity: Id,
        a: &Act,
        now: Micros,
    ) -> R<bool> {
        let Some(why) = self.until_braced(live, activity, a.id) else {
            return Ok(false);
        };
        let mut tree = live.frozen();
        let request = a.target.unwrap_or(activity);
        self.keep_parked_leave(&mut tree, request, a, now)?;
        self.leave_waits.insert(a.id, request);
        // Told so before, it is told again only once a part is in hand: a build that tries again and again and gets no
        // further does not say its two reasons in turn.
        let told = self.leave_said.get(&a.id);
        let told = told.is_some_and(|s| s.was_told(why.name));
        let parent = member_parent(live, activity);
        let moves = parent
            .and_then(|p| self.bracing.get(&p))
            .is_some_and(|b| b.in_hand);
        if !told || moves {
            self.say_leave_wait(&mut tree, activity, a.id, Some(&why), now);
        }
        self.collect(None);
        Ok(true)
    }

    /// The follower moves under their own join even when the front asked for the walk.
    /// A pending departure prevents new work, but a Follow already in flight
    /// still belongs to the same member while both memberships stand.
    pub fn follower_join(&self, tree: &Tree, body: Id, soul: Id) -> Option<(Id, Id)> {
        let crew = self.activities.holder(body)?;
        let parent = member_parent(tree, crew)?;
        let (_, parents) = self.scope(tree, parent)?;
        let m = self
            .activities
            .everyone(crew)?
            .iter()
            .find(|m| m.body == body && m.soul == soul)?;
        (self.activities.started(crew) && parents.iter().any(|p| same_join(p, m)))
            .then_some((crew, m.intent))
    }

    /// A joined place walk has no open receipt. Cancel the matching live walk only,
    /// never a subsequent move that now owns that body's legs.
    pub fn stop_member_walk(
        &mut self,
        live: &Tree,
        b: &mut crate::bodies::Bodies,
        crew: Id,
        walk: Id,
        why: Refusal,
        now: Micros,
    ) {
        let Some((a, body)) = b.place_walks().into_iter().find(|&(a, body)| {
            crew == a && b.moving(body) == Some(walk) && self.join_current(a, body, walk)
        }) else {
            return;
        };
        let Ok(mut tree) = self.member_tree(live) else {
            return;
        };
        if member_parent(&tree, a).is_none() {
            return;
        };
        b.retain_place_walks(|id, worker, joined| (id, worker, joined) != (a, body, Some(walk)));
        if b.moving(body) == Some(walk) {
            return;
        }
        let mut reason = BuildWait::Refused(why.clone(), None);
        if self
            .led
            .get(&a)
            .is_some_and(|led| led.walk == walk && led.front == body)
            && let Some(goal) = self.led.remove(&a).and_then(|l| l.goal)
        {
            reason = BuildWait::Held(walk, goal, why);
        }
        self.build_wait(&mut tree, a, Some(reason), now);
    }

    /// Working authority follows the current grips and the part in the carry slot.
    /// The optional stock name is cleared at pickup.
    pub(super) fn working_part(
        &self,
        tree: &Tree,
        c: &Controller,
        crew: Id,
        now: Micros,
    ) -> Option<Carried<'_>> {
        self.carried_part(tree, c, crew, self.working(c, crew, now))
    }

    /// [`Self::working_part`], with `busy` saying whether the crew is at other work now.
    fn carried_part(
        &self,
        tree: &Tree,
        c: &Controller,
        crew: Id,
        busy: bool,
    ) -> Option<Carried<'_>> {
        let parent = member_parent(tree, crew)?;
        let (plan, parents) = self.scope(tree, parent)?;
        let members = self.activities.members(crew)?;
        let carry = self.carries.get(&crew)?;
        let goal = goal_of(tree, crew)?;
        let holds = holds_on(tree, crew)?;
        if goal.0 != plan
            || busy
            || !self.activities.started(crew)
            || self.kept.contains_key(&crew)
            || self.scope_leaving(tree, parent)
            || holds.phase != grips::CARRY
            || holds.load != carry.board
            || crate::assembly::in_slot(tree, crew, sim::activity::carry::SLOT) != Some(carry.board)
            || named_load(tree, crew).is_some_and(|p| p != carry.board)
            || holds.holds.len() != members.len()
            || members.iter().any(|m| {
                private(tree, plan, carry.board, m.soul)
                    || c.carried(m.body)
                    || self.activities.holder(m.body) != Some(crew)
                    || !parents.iter().any(|p| same_join(p, m))
                    || !holds.holds.iter().any(|h| h.body == m.body)
                    || c.body(m.body).is_none_or(|b| {
                        b.pose.frame.node != carry.ground || b.pose.frame.slot.is_some()
                    })
            })
        {
            return None;
        }
        self.asm
            .as_ref()?
            .goal_admits(tree, &self.rules, plan, goal.1, Some(carry.board))
            .ok()?;
        Some((carry, members, goal))
    }

    pub fn member_follow_arrival(
        &self,
        tree: &Tree,
        c: &Controller,
        town: &mut sim::walk::town::Town,
        k: &Keeps,
        _now: Micros,
    ) -> bool {
        let Some(admit) = self
            .asm
            .as_ref()
            .and_then(|a| a.approaches.get(&k.activity))
        else {
            return false;
        };
        // #8717 part 1b: a landing being judged moves nothing, so it does not change where a carrier is to stand. The
        // verdict is kept for the very pose that was judged ([`Engine::judge_landing`]). Were the carrier's order
        // changed while the judging lasts and changed back after it, the carrier would step to its place anew, the
        // load would turn with it by a little, and the verdict would never be for the pose the set-down is asked at.
        let busy = self.moving_work(c, k.activity);
        let Some((carry, members, goal)) = self.carried_part(tree, c, k.activity, busy) else {
            return false;
        };
        self.led.get(&k.activity) == Some(&k.led)
            && admit.goal == goal
            && admit.part == carry.board
            && members
                .first()
                .is_some_and(|m| m.body == k.front && m.intent == k.led.walk)
            && members
                .iter()
                .any(|m| m.body == k.walker && m.soul == k.soul)
            && members
                .iter()
                .map(|m| m.intent)
                .eq(admit.joins.iter().copied())
            // A feed hint guides only the walk. Settling Follow on this supported goal
            // never admits the subsequent load sweep or placement.
            && match admit.approach {
                crate::assembly::Approach::Passage(_)=>false,
                crate::assembly::Approach::Straight(p) => arrived_at(c,town,k.front,carry.ground,p,k.led.goal),
                crate::assembly::Approach::Feed(p,q) => guide(carry,p,q).is_ok_and(|(at,_)|arrived_at(c,town,k.front,carry.ground,at,k.led.goal)),
            }
    }

    pub(in crate::engine) fn leave_child(&self, tree: &Tree, a: &Act) -> Option<Id> {
        let parent = a.target?;
        let child = self.activities.holder(a.body)?;
        if member_parent(tree, child)? != parent {
            return None;
        }
        let (_, parents) = self.scope(tree, parent)?;
        self.activities
            .everyone(child)?
            .iter()
            .any(|m| {
                m.body == a.body && m.soul == a.soul && parents.iter().any(|p| same_join(p, m))
            })
            .then_some(child)
    }

    pub(in crate::engine) fn working(&self, c: &Controller, child: Id, now: Micros) -> bool {
        self.judging(child, now) || self.moving_work(c, child)
    }

    /// [`Self::working`] but for a landing being judged, which is work that moves neither the crew nor its load.
    fn moving_work(&self, c: &Controller, child: Id) -> bool {
        self.crew_busy(child)
            || self.finishing_holds.contains_key(&child)
            || self.carry_commits.contains_key(&child)
            || self.carry_landings.contains_key(&child)
            || self.riding.iter().any(|(a, _)| *a == child)
            || self
                .carries
                .get(&child)
                .is_some_and(|k| k.lifting() || k.lowering() || self.turning_crew(c, child))
    }

    pub(in crate::engine) fn turning_crew(&self, c: &Controller, crew: Id) -> bool {
        self.activities
            .members(crew)
            .is_some_and(|ms| ms.iter().any(|m| c.on_activity_track(m.body, crew)))
    }

    /// Read before the last member's leave removes the scope. A different target (including
    /// the working crew) cannot satisfy a departure, even for the same body.
    pub(super) fn departures(&self, tree: &Tree, target: Id, body: Id, soul: Id) -> Vec<Act> {
        if member_parent(tree, target).is_none() && self.scope(tree, target).is_none() {
            return vec![];
        }
        if !self
            .activities
            .everyone(target)
            .is_some_and(|ms| ms.iter().any(|m| (m.body, m.soul) == (body, soul)))
        {
            return vec![];
        }
        tree.handle(target)
            .and_then(|h| tree.node(h))
            .and_then(|n| n.fields().get(&F_PARKED_LEAVES))
            .and_then(|v| read_parked_shape(v).ok())
            .unwrap_or_default()
            .into_iter()
            .map(|(a, _)| a)
            .filter(|a| a.target == Some(target) && (a.body, a.soul) == (body, soul))
            .collect()
    }

    /// Clear each request under its own cause before the last leave can remove the
    /// scope. A restart at a checkpoint may have no earlier entries for its receipt.
    pub(in crate::engine) fn leave_member(
        &mut self,
        tree: &mut Tree,
        c: &mut Controller,
        ask: Ask,
        body: Id,
        parent: Id,
    ) -> R<Micros> {
        let requests = self.departures(tree, parent, body, ask.soul);
        let saved = (!requests.is_empty()).then(|| (tree.frozen(), self.activities.stream.len()));
        for a in &requests {
            let start = self.activities.stream.len();
            self.clear_parked_leave(tree, parent, a, ask.at);
            for e in &mut self.activities.stream[start..] {
                e.envelope.cause = Cause::Intent(a.id);
                e.envelope.actor = Actor::Soul(a.soul);
            }
        }
        self.activities.next = tree.next();
        let (moves, due, mint) = (&mut self.moves, &mut self.due, &mut self.mint);
        let left = self
            .activities
            .leave(tree, c, moves, due, mint, ask, body, parent);
        if left.is_err() {
            if let Some((old, start)) = saved {
                *tree = old;
                self.activities.next = tree.next();
                self.activities.stream.truncate(start);
            }
            return left;
        }
        for a in requests {
            self.leave_waits.remove(&a.id);
            if let Some(acts) = self.held.get_mut(&parent) {
                acts.retain(|x| x.id != a.id);
            }
            self.rerun.retain(|x| x.id != a.id);
            self.answered.push(a.id);
        }
        left
    }

    /// Keeps member `a`'s leave of `activity` waiting for its safe moment: written on the activity's node under the
    /// leave's own cause (once), and held until what it waits for ends ([`Engine::hold`]). Only the row's own entries
    /// go out with it; refused, nothing of it is kept.
    pub(in crate::engine) fn keep_parked_leave(
        &mut self,
        tree: &mut Tree,
        activity: Id,
        a: &Act,
        now: Micros,
    ) -> R<()> {
        let mut records = match tree
            .handle(activity)
            .and_then(|h| tree.node(h))
            .and_then(|n| n.fields().get(&F_PARKED_LEAVES))
        {
            Some(value) => read_parked_shape(value)?,
            None => Vec::new(),
        };
        // Written once: the rows already there keep their answers; the new row's is filled at its commit.
        if !records.iter().any(|(old, _)| old.id == a.id) {
            records.push((a.clone(), Value::Array(Vec::new())));
            records.sort_by_key(|(act, _)| act.id);
            let start = self.activities.stream.len();
            if let Err(r) = self.set_goal(
                tree,
                now,
                activity,
                vec![(F_PARKED_LEAVES, parked_value(&records))],
            ) {
                self.activities.stream.truncate(start);
                return Err(r);
            }
            let row: Vec<Effect> = self.activities.stream.drain(start..).collect();
            self.push(row, Some((a.id, a.soul)));
        }
        if !self
            .held
            .get(&activity)
            .is_some_and(|acts| acts.iter().any(|h| h.id == a.id))
        {
            self.hold(activity, a);
        }
        self.kept_leaves.insert(a.id);
        self.note_required(tree, a, Some(now));
        Ok(())
    }

    /// Member `a`'s leave of `activity` has gone through: its waiting row, if any, is cleared from the node. A row that
    /// cannot be cleared here is named and left: the leave's answer clears it ([`Engine::kept_leave_ended`]).
    pub(in crate::engine) fn clear_parked_leave(
        &mut self,
        tree: &mut Tree,
        activity: Id,
        a: &Act,
        now: Micros,
    ) {
        let start = self.activities.stream.len();
        let cleared = (|| -> R<()> {
            let Some(value) = tree
                .handle(activity)
                .and_then(|h| tree.node(h))
                .and_then(|n| n.fields().get(&F_PARKED_LEAVES))
            else {
                return Ok(());
            };
            let mut records = read_parked_shape(value)?;
            let count = records.len();
            records.retain(|(act, _)| act.id != a.id);
            if records.len() != count {
                self.set_goal(
                    tree,
                    now,
                    activity,
                    vec![(F_PARKED_LEAVES, parked_value(&records))],
                )?;
            }
            Ok(())
        })();
        if let Err(r) = cleared {
            self.activities.stream.truncate(start);
            eprintln!(
                "worldd: a kept leave's row on {} was not cleared: {r}",
                show(activity)
            );
        }
    }

    /// Whether crew `activity`'s part is on its way (taken, set in, turning) or a step of it waits for its commit.
    pub(in crate::engine) fn crew_busy(&self, activity: Id) -> bool {
        self.taking.contains_key(&activity)
            || (self.raising.contains_key(&activity) && !self.raise_parked(activity))
            || self
                .asm
                .as_ref()
                .is_some_and(|s| s.busy(activity) || s.ready.iter().any(|r| r.activity == activity))
    }

    /// The fifth order for a holder: member `a`'s leave of crew `activity`, whose part would stand held by too few
    /// (B18) or is turning, is accepted and kept ([`Engine::keep_parked_leave`]), the member holding on meanwhile
    /// (no holder is invented), and asked again each tick. Its safe step, if any, is taken under the leave: `step` on
    /// the crew's part, as its holder would ask it (an unseat: a lone holder lays the part down beside its place, a crew
    /// takes it out; a lower: a part stopped held standing turns down). Its commit is not the leave's answer: the
    /// leave goes through once the part rests, and is answered then. A step refused is said once by the world on the
    /// crew (`souls:member-waiting`) and tried again at the next ask, so a leave stalled by what is in the way goes
    /// through once it clears; its Soul may cancel it, and then it stays a member, holding.
    #[allow(clippy::too_many_arguments)]
    pub(in crate::engine) fn holder_leave_step(
        &mut self,
        live: &Tree,
        c: &mut Controller,
        slots: &mut Slots,
        town: &sim::walk::town::Town,
        activity: Id,
        a: &Act,
        step: Option<Verb>,
        now: Micros,
    ) -> R<()> {
        let mut tree = live.frozen();
        let request = a.target.unwrap_or(activity);
        self.keep_parked_leave(&mut tree, request, a, now)?;
        self.leave_waits.insert(a.id, request);
        let Some(verb) = step else {
            return Ok(());
        };
        // The part it holds: what its crew's grips name (a turning part), else the part its node is under.
        let part = holds_on(live, activity).map(|h| h.load).or_else(|| {
            live.handle(activity)
                .and_then(|h| live.node(h))
                .and_then(|n| n.parent())
        });
        let Some(part) = part else {
            let why = Refusal {
                name: "part.missing",
                detail: format!("no part found that {} holds", show(activity)),
            };
            self.say_leave_wait(&mut tree, activity, a.id, Some(&why), now);
            self.collect(None);
            return Ok(());
        };
        let act = Act {
            id: a.id,
            soul: a.soul,
            body: a.body,
            verb,
            target: Some(activity),
            params: BTreeMap::from([(1, part.to_value())]),
        };
        // Prepared, its step is not yet done: what was said stands until its commit ([`Engine::kept_step_done`]).
        // #9983: a part that cannot be laid down is held on to while the others brace it, and nothing is begun while
        // that is still judged.
        // #7794: one lay-down of a crew at a time: the last is still to be written or refused.
        if verb == Verb::Unseat && self.laying.contains(&activity) {
            return Ok(());
        }
        let close = self.nobody_takes_over(live, activity);
        let mut done = self.act(live, c, slots, town, &act, now);
        let mut braced = None;
        if verb == Verb::Unseat && done.is_err() {
            braced = self.braced_instead(live, activity, a.id, now);
            // #7794: with nobody to take it over it is asked once more, by what really lies in the way, unless it was so
            // already.
            if braced.is_none() && !close && self.nobody_takes_over(live, activity) {
                done = self.act(live, c, slots, town, &act, now);
            }
        }
        if let Err(why) = done {
            let mut why = braced.unwrap_or(why);
            if why.name == "support.none" && self.nobody_takes_over(live, activity) {
                why.detail += "; next: somebody joins, for two with free hands take that out first";
            }
            self.say_leave_wait(&mut tree, activity, a.id, Some(&why), now);
            self.collect(None);
        } else if let Some(parent) = member_parent(live, activity)
            && let Some(b) = self.bracing.get_mut(&parent)
        {
            b.refused.remove(&a.id);
        }
        Ok(())
    }

    /// Says on crew `activity` why kept leave `intent`'s step waits (`souls:member-waiting`), once per reason and what
    /// is in the way, into the activities' stream ([`Engine::leaves_to_tell`]: whose leaves it is said of, and when
    /// again); `why` None, after a reason was said, says that this leave waits no more (an empty reason). Its members
    /// are told it, as every one of them may read it ([`Engine::wait_told`]).
    pub(in crate::engine) fn say_leave_wait(
        &mut self,
        tree: &mut Tree,
        activity: Id,
        intent: Id,
        why: Option<&Refusal>,
        now: Micros,
    ) {
        let (told, leaving) = match why {
            Some(r) => {
                let tested = self.leave_tested(tree, activity, r);
                let of = (activity, intent);
                let Some(leaving) = self.leaves_to_tell(tree, of, (r.name, tested), now) else {
                    return;
                };
                (self.wait_told(tree, activity, r, tested), leaving)
            }
            None => {
                let Some(leaving) = self.leave_goes_on(tree, activity, intent) else {
                    return;
                };
                (wait_told::Told::over(), leaving)
            }
        };
        if let Err(r) = self.say_wait(tree, activity, now, &told, &leaving, (false, None)) {
            eprintln!("worldd: why a leave waits was not said: {r}");
        }
        // #9201: a joined build stands still while one of its members' leaves waits: the build says that reason too,
        // and takes it back with it. #9983: not while it goes on to brace what the member holds; then only what it said
        // of this leave before is taken back.
        if let Some(parent) =
            member_parent(tree, activity).filter(|p| self.build_parent(tree, *p).is_some())
        {
            if why.is_some_and(|r| [LEAVE_BRACING, LEAVE_UNLOADING].contains(&r.name)) {
                let said = self.leave_said.get(&intent);
                let of_it = matches!(self.build_waits.get(&parent), Some(BuildWait::Refused(r, _))
                    if said.is_some_and(|s| s.was_told(r.name)));
                if of_it {
                    self.build_wait(tree, parent, None, now);
                }
                return;
            }
            let wait = why.map(|r| BuildWait::Refused(r.clone(), None));
            self.build_wait(tree, parent, wait, now);
        }
    }

    /// The commit of kept leave `intent`'s own safe step: written (`why` None) or refused for `why`, at its commit or
    /// its track's end. It is not the leave's answer: a refusal is said on its crew once, as a refused preparation is
    /// ([`Engine::holder_leave_step`]), and its step is tried again at the next ask; once written, a reason said is
    /// taken back. None when `intent` is no kept leave waiting (the caller answers it as usual); else the entries to
    /// write.
    pub fn kept_step_done(
        &mut self,
        live: &Tree,
        intent: Id,
        why: Option<&Refusal>,
        now: Micros,
    ) -> Option<Vec<Effect>> {
        // Kept on its crew still (its commit may already have let it run again).
        let activity = *self.leave_waits.get(&intent)?;
        if !parked_leaves(live, activity).is_ok_and(|ls| ls.iter().any(|l| l.id == intent)) {
            return None;
        }
        let start = self.activities.stream.len();
        let mut tree = live.frozen();
        self.say_leave_wait(&mut tree, activity, intent, why, now);
        Some(self.activities.stream.drain(start..).collect())
    }

    /// Whether leave `intent` was kept on an activity's node: however its request ends, its row goes with its answer.
    pub fn leave_kept(&self, intent: Id) -> bool {
        self.kept_leaves.contains(&intent)
    }

    /// Kept leave `intent`'s request has ended (answered, refused, cancelled, or its Soul withdrawn): it is held no
    /// more, and its row, where a node in `live` still has it, is cleared under its own cause. The entries to write in
    /// the same part as its answer.
    pub fn kept_leave_ended(&mut self, live: &Tree, intent: Id, now: Micros) -> Vec<Effect> {
        self.departures.forget(intent);
        self.kept_leaves.remove(&intent);
        for acts in self.held.values_mut() {
            acts.retain(|a| a.id != intent);
        }
        self.held.retain(|_, acts| !acts.is_empty());
        self.rerun.retain(|a| a.id != intent);
        self.leave_waits.remove(&intent);
        let mut tree = live.frozen();
        let mut out = Vec::new();
        let mut body = None;
        for activity in self.activities.ids() {
            // Read by shape only: a row whose answer does not read is cleared too.
            let row = tree
                .handle(activity)
                .and_then(|h| tree.node(h))
                .and_then(|n| n.fields().get(&F_PARKED_LEAVES))
                .and_then(|v| read_parked_shape(v).ok());
            let Some(a) =
                row.and_then(|rows| rows.into_iter().map(|(a, _)| a).find(|l| l.id == intent))
            else {
                continue;
            };
            let start = self.activities.stream.len();
            self.clear_parked_leave(&mut tree, activity, &a, now);
            out.extend(self.activities.stream.drain(start..).map(|mut e| {
                e.envelope.cause = Cause::Intent(a.id);
                e.envelope.actor = Actor::Soul(a.soul);
                e
            }));
            body = Some(a.body);
        }
        let start = self.activities.stream.len();
        self.leave_wait_ended(&mut tree, intent, body, now);
        out.extend(self.activities.stream.drain(start..));
        out
    }

    /// Whether leave `intent` is kept waiting on some activity: its request stays open past the act's deadline. So does
    /// one whose wait ended in the tick before, which runs again in this one (#9559).
    pub fn member_leave_pending(&self, tree: &Tree, intent: Id) -> bool {
        self.held.iter().any(|(activity, acts)| {
            acts.iter().any(|a| a.id == intent && a.verb == Verb::Leave)
                && parked_leaves(tree, *activity).is_ok_and(|ls| ls.iter().any(|l| l.id == intent))
        }) || self.kept_leaves.contains(&intent) && self.rerun.iter().any(|a| a.id == intent)
    }

    /// After a restart, each leave kept waiting is held again and asked again each tick ([`Engine::reruns`]) against
    /// the world as it is now, once any load its crew still carried has been set down by the restart. Each row is
    /// known as kept, a member's or not, so its request's end clears it.
    pub(in crate::engine) fn restore_member_leaves(&mut self, tree: &Tree) {
        for activity in self.activities.ids() {
            let leaves = match parked_leaves(tree, activity) {
                Ok(leaves) => leaves,
                Err(error) => {
                    eprintln!("worldd: {}: {}", error.name, error.detail);
                    continue;
                }
            };
            for a in leaves {
                self.kept_leaves.insert(a.id);
                let member = self
                    .activities
                    .everyone(activity)
                    .is_some_and(|m| m.iter().any(|m| m.body == a.body && m.soul == a.soul));
                if member && a.target == Some(activity) {
                    self.hold(activity, &a);
                    self.leave_waits.insert(a.id, activity);
                    self.note_required(tree, &a, None);
                }
            }
        }
    }
}
