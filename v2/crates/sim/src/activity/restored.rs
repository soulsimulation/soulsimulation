//! Activities read again from a checkpoint: what each held is claimed again, or it ends with the reason.

use replica::activity::F_AGREED;

use super::*;

impl Activities {
    /// The activities of `tree` after a restart, read from their nodes and membership links: each started one takes
    /// its members' role claims again through `c`, all or none for that activity. One whose claims cannot all be
    /// taken again holds none and ends alone at the first tick ([`Activities::finish`]), each member leaving by the
    /// ordinary leave, unless a node is under it (then it is only named); the others are restored. A node that does
    /// not read as an activity, and an activity of a kind with no entry, are left in the tree. Each of these is named
    /// in [`Activities::take_unrestored`]. A member whose link is not in the tree is dropped. No move is restored,
    /// since none is stored. One agreed to and not started waits for its members again (#8136).
    pub fn restore(
        header: Header,
        rules: Rules,
        kinds: Vec<ActivityKind>,
        tree: &Tree,
        c: &mut Controller,
    ) -> R<Activities> {
        let state = tree.to_state();
        let mut a = Activities::new(header, rules, state.next, kinds);
        let mut agreed = Vec::new();
        for (id, n) in &state.nodes {
            // A kind already given a stand-in here (#7732) is still one with no entry.
            if !a.kinds.contains_key(&n.kind) || a.withdrawn.contains(&n.kind) {
                // An activity (its rules say so, or members are linked to it) whose kind has no entry.
                let activity = a
                    .rules
                    .kinds
                    .get(n.kind.as_str())
                    .is_some_and(|k| k.owner == "activity")
                    || tree.links_at(*id).iter().any(|e| {
                        tree.link(e.link)
                            .is_some_and(|(ty, ends, ..)| ty.as_str() == MEMBER && ends[1] == *id)
                    });
                if activity {
                    let why = Refusal {
                        name: "activity-kind-unknown",
                        detail: n.kind.as_str().to_owned(),
                    };
                    a.unrestored.push((*id, n.kind.clone(), why));
                    // #7732: its members, as the node and the tree link them, are taken out of it at the first step
                    // by its kind's stand-in, as from one of a withdrawn kind; none takes a claim, none is invented.
                    a.let_go_unknown(tree, *id, n);
                }
                continue;
            }
            let mut node = match Node::from_fields(&n.fields) {
                Ok(node) => node,
                Err(r) => {
                    a.unrestored.push((*id, n.kind.clone(), r));
                    // #7728: its members, as the tree links them, are taken out of it at the first step, as from one
                    // of a withdrawn kind; none takes its role's claims, and none is invented.
                    let members = linked_members(tree, *id, &a.kinds[&n.kind]);
                    if members.is_empty() {
                        continue;
                    }
                    let under = parent(tree, *id).unwrap_or(*id);
                    let bound = a.binds(tree, &n.kind, under);
                    let revision = match n.fields.get(&replica::activity::F_REVISION) {
                        Some(Value::Uint(r)) => *r,
                        _ => 0,
                    };
                    a.unreadable.insert(*id);
                    a.live.insert(
                        *id,
                        Live {
                            kind: n.kind.clone(),
                            audience: n.audience,
                            node: Node {
                                revision,
                                state: State::Started,
                                expires: 0,
                                members,
                                pairs: Vec::new(),
                            },
                            drivers: BTreeMap::new(),
                            moves: BTreeMap::new(),
                            bound,
                            under,
                            under_kind: kind_of(tree, under),
                        },
                    );
                    continue;
                }
            };
            let links: BTreeSet<Id> = tree.links_at(*id).iter().map(|e| e.link).collect();
            node.members.retain(|m| links.contains(&m.link));
            // #6491: a member gone with its link is no one's partner (its place is free; nobody else moves).
            a.pair(&n.kind, &mut node);
            let mut drivers = BTreeMap::new();
            let under = parent(tree, *id).unwrap_or(*id);
            let bound = a.binds(tree, &n.kind, under);
            let members_only = n.fields.get(&F_MEMBER_SCOPE) == Some(&Value::Uint(1));
            if members_only && node.state == State::Started {
                a.member_scopes.insert(*id);
            }
            if node.state == State::Proposed && n.fields.get(&F_AGREED) == Some(&Value::Uint(1)) {
                agreed.push(*id);
            }
            if node.state == State::Started && !members_only {
                let kind = &a.kinds[&n.kind];
                // 0.135 R1: an activity whose roles' moves did not come back is over (a touch, a hold, and any kind
                // the engine plays as one); the first tick ends it.
                if !kind.beat && kind.roles.iter().any(|r| r.mv.is_some()) {
                    a.ending.insert(*id);
                    // (nor does a list go on: none of it is left)
                    a.step.insert(*id, usize::MAX);
                }
                let mut failed = None;
                for m in &node.members {
                    let claimed = kind
                        .role(&m.role)
                        .ok_or_else(|| Refusal {
                            name: "role-unknown",
                            detail: m.role.as_str().to_owned(),
                        })
                        .and_then(|role| c.claim(m.body, &shape_of(kind, role, bound)));
                    match claimed {
                        Ok(d) => {
                            drivers.insert(m.body, d);
                        }
                        Err(r) => {
                            failed = Some(r);
                            break;
                        }
                    }
                }
                if let Some(r) = failed {
                    // A member that cannot hold its role is not in the activity: it holds nothing and ends alone at
                    // the first tick. Not one with a node under it (a thing riding it): its end would take that
                    // node out with it, so it is only named and holds nothing, its members free to leave it.
                    for (b, d) in std::mem::take(&mut drivers) {
                        let _ = c.release(b, d);
                    }
                    let under_it = tree
                        .handle(*id)
                        .and_then(|h| tree.children(h))
                        .is_some_and(|k| !k.is_empty());
                    if under_it {
                        a.ending.remove(id);
                    } else {
                        a.ending.insert(*id);
                    }
                    a.unrestored.push((*id, n.kind.clone(), r));
                } else {
                    // Fields apart (`kind` borrows the kinds): as [`Activities::hold`].
                    let held = if talk(&n.kind) {
                        &mut a.talking
                    } else {
                        &mut a.holding
                    };
                    held.extend(drivers.keys().map(|b| (*b, *id)));
                }
            }
            a.live.insert(
                *id,
                Live {
                    kind: n.kind.clone(),
                    audience: n.audience,
                    node,
                    drivers,
                    moves: BTreeMap::new(),
                    bound,
                    under,
                    under_kind: kind_of(tree, under),
                },
            );
        }
        a.agreed_before(agreed);
        let dancing = a.dancing();
        a.resumed = !dancing.is_empty();
        // #12188: what their members have begun since they dance is not in the log, so none is walked up to its partner.
        a.own = (dancing.iter())
            .flat_map(|d| a.live[d].node.members.iter().map(|m| (*d, m.body)))
            .collect();
        Ok(a)
    }

    /// #7773: `activity` is a crew that [`Activities::restore`] gave no claims back, one of its members' having failed.
    /// Each member's are taken again on their own: one whose claims come back goes on in it as it was; each other is
    /// let go by the world ([`Activities::withdrawing`]), and never by [`Activities::finish`], which ends a touch that
    /// is over by its members' own leaves and would drop what they hold. One not started, one whose members take no
    /// claims there, one of roles with moves (over at a restart) and one that did not read are left as they are.
    pub fn reclaim(&mut self, activity: Id, c: &mut Controller) {
        if self.unreadable.contains(&activity)
            || self.unknown.contains(&activity)
            || self.member_scopes.contains(&activity)
            || !self.started(activity)
        {
            return;
        }
        let Some(l) = self.live.get_mut(&activity) else {
            return;
        };
        let kind = &self.kinds[&l.kind];
        if !l.drivers.is_empty() || !kind.beat && kind.roles.iter().any(|r| r.mv.is_some()) {
            return;
        }
        let mut out = BTreeSet::new();
        for m in &l.node.members {
            let driver = kind
                .role(&m.role)
                .and_then(|role| c.claim(m.body, &shape_of(kind, role, l.bound)).ok());
            match driver {
                Some(d) => {
                    l.drivers.insert(m.body, d);
                }
                None => {
                    out.insert(m.body);
                }
            }
        }
        let held = if talk(&l.kind) {
            &mut self.talking
        } else {
            &mut self.holding
        };
        held.extend(l.drivers.keys().map(|b| (*b, activity)));
        self.ending.remove(&activity);
        self.unclaimed.insert(activity, out);
    }

    /// What the restart did not bring back whole, read once: each activity node, its kind and why. A started
    /// activity named here holds nothing, and ends at the first tick unless a node is under it; any other is left in
    /// the tree. The world takes a crew's claims again member by member ([`Activities::reclaim`]).
    pub fn take_unrestored(&mut self) -> Vec<(Id, Name, Refusal)> {
        std::mem::take(&mut self.unrestored)
    }
}
