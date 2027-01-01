//! The world's own: its sky and weather, its kinds and pins, its add-ons and points.

use super::*;

impl Clock {
    /// An envelope of the world's own, at `at` on node `node` (its sequence is set when written).
    pub(super) fn own(node: Id, at: Micros) -> Envelope {
        Envelope {
            sequence: 0,
            at,
            cause: Cause::World,
            actor: Actor::World,
            audience: Audience::Everyone,
            node,
        }
    }

    /// One fire's two entries on the world node at `at` (E6): its changes with its event, then its old timer cleared
    /// and the next set; the next goes on the due list.
    fn put_sky(&mut self, at: Micros, w: Fire) {
        let Some(h) = self.sky.as_mut() else { return };
        let Ok(id) = h.mint.mint() else {
            eprintln!("worldd: the sky's timer ids are spent");
            return;
        };
        let world = h.daylight.world;
        let mut recs = Vec::new();
        if let Some(old) = h.timers.insert(w.timer.clone(), id) {
            recs.push(TimerRec::Clear { timer: old });
        }
        recs.push(TimerRec::Set {
            timer: id,
            due: w.next,
            name: w.timer.clone(),
        });
        let _ = h.due.set(Timer {
            node: world,
            id,
            due: w.next,
            name: w.timer,
        });
        let changes = Effect {
            envelope: Clock::own(world, at),
            body: Body::Changes(recs_of(w.changes)),
            events: w.event.map(|e| vec![e]),
            rest: Rest::new(),
        };
        let timers = Effect {
            envelope: Clock::own(world, at),
            body: Body::Timers(recs),
            events: None,
            rest: Rest::new(),
        };
        self.write_own(vec![changes, timers], "the sky");
    }

    /// Whether an edit or an undo that removes the nodes `gone` (each with the operation that does) takes away a thing, or
    /// what it is in, that an act ending in this tick has entries at: worked out as the bodies stepped, written after
    /// the edits ([`Clock::write_forms`]). Refused as an edit on what changed since its check is, so the act's end is
    /// written and the edit asked again (#9728): a leave holds no place of its thing any more in its last ticks, and an
    /// end at a thing just removed would be refused by the world.
    pub(super) fn ends_there(
        &self,
        mut gone: impl Iterator<Item = (Option<usize>, Id)>,
    ) -> Result<(), Refused> {
        let tree = self.replica.tree();
        let up = |id: &Id| tree.node(tree.handle(*id)?)?.parent();
        let out = self.forms.forms.out.iter().map(|e| e.envelope.node);
        let ends: BTreeSet<Id> = out
            .flat_map(|n| std::iter::successors(Some(n), up))
            .collect();
        match gone.find(|(_, id)| ends.contains(id)) {
            Some((op, _)) => Err(Refused {
                op,
                name: "edit.stale",
                detail: "an act at it ends just now".into(),
            }),
            None => Ok(()),
        }
    }

    /// What the forms bring to rest that is worked out and not written yet: this tick's, written after the edits and the
    /// set-downs ([`Clock::write_forms`]), with the parts that crews lay down or seat in it ([`Clock::crews_parts`]). And
    /// what is written later: what waits for its walkers' maps ([`Clock::hold_solids`]), and the crews' parts whose place
    /// was chosen and that go to the line in this tick, stand in it, are with the checker's thread ([`Turns::lands`]), or
    /// are `kept` for a tick that writes a new map ([`Clock::maps_apart`]).
    pub(super) fn landing(&self, kept: &[PartChecked]) -> [Vec<crate::setdown::Landing>; 2] {
        let forms = &self.forms.forms;
        let solid = forms.map_effects.iter().flat_map(|(_, group)| group);
        let held = self.held.values().flat_map(|h| &h.first);
        let tree = self.replica.tree();
        let soon = forms.out.iter().chain(crews_effects(&self.seated));
        let asked = self.engine.iter().flat_map(|e| e.to_assemble());
        let asked = asked.filter(|r| r.step.keeps_its_place());
        let turns = self.edits.as_ref().map(|q| q.turns.borrow());
        let later = solid
            .chain(held)
            .chain(crews_effects(kept))
            .chain(asked.flat_map(|r| &r.effects))
            .chain(turns.iter().flat_map(|t| t.lands()));
        [
            crate::setdown::landing(tree, soon),
            crate::setdown::landing(tree, later),
        ]
    }

    /// The creator's weather a batch asks for (#3695), checked against world time `now`: none when it sets no weather
    /// field on the world node; refused when it sets some but not all, a level is outside 0 to 100, its end is not
    /// after now, or the world has no sky.
    pub(super) fn weather_asked(
        &self,
        ops: &[edit::Op],
        now: Micros,
    ) -> Result<Option<sim::edit::weather::Asked>, Refused> {
        let tree = self.replica.tree();
        let Some(root) = tree.node(tree.root()) else {
            return Ok(None);
        };
        let world = root.id();
        let Some(asked) = sim::edit::weather::asked(ops, world) else {
            return Ok(None);
        };
        let asked = asked?;
        if self.sky.is_none() {
            return Err(Refused {
                op: None,
                name: sim::edit::weather::NO_SKY,
                detail: "this world's node has no sky".into(),
            });
        }
        sim::edit::weather::check(asked.levels, now, asked.until)?;
        let fog = root.fields().get(&replica::mood::F_FOG);
        sim::edit::weather::fog_left(ops, world, fog, asked.until)?;
        Ok(Some(asked))
    }

    /// After an undo or redo that set the weather back (#5073 follow-up): E6 takes the world node's weather as it now
    /// stands, its creator's end (none at 0) and its weather timer due at the next change the node holds (at once, if
    /// that has passed). The fields are the undo's; only the timer is written, so the node's hash stays the one the undo
    /// left and its redo is not refused as a conflict.
    pub(super) fn weather_back(&mut self, now: Micros) {
        let tree = self.replica.tree();
        let Some(f) = tree.node(tree.root()).map(|n| n.fields().clone()) else {
            return;
        };
        let Some(h) = self.sky.as_mut() else { return };
        let Some(next) = f.get(&sky::F_WEATHER_NEXT).and_then(sky::as_int) else {
            return;
        };
        h.daylight.cfg.until = f.get(&sky::F_WEATHER_UNTIL).and_then(sky::as_int);
        self.weather_at(next.max(now), now);
    }

    /// The sky's weather timer, set for `due` in place of the one it has, written at `now`.
    fn weather_at(&mut self, due: Micros, now: Micros) {
        let Some(h) = self.sky.as_mut() else { return };
        let Ok(id) = h.mint.mint() else {
            eprintln!("worldd: the sky's timer ids are spent");
            return;
        };
        let (world, name) = (
            h.daylight.world,
            Name::new(sky::T_WEATHER).expect("a constant name"),
        );
        let mut recs = Vec::new();
        if let Some(old) = h.timers.insert(name.clone(), id) {
            let _ = h.due.clear(world, old);
            recs.push(TimerRec::Clear { timer: old });
        }
        recs.push(TimerRec::Set {
            timer: id,
            due,
            name: name.clone(),
        });
        let _ = h.due.set(Timer {
            node: world,
            id,
            due,
            name,
        });
        let timers = Effect {
            envelope: Clock::own(world, now),
            body: Body::Timers(recs),
            events: None,
            rest: Rest::new(),
        };
        self.write_own(vec![timers], "the sky's weather timer");
    }

    /// After the creator's batch commits: E6's weather write (its event, and the weather timer set for its end).
    pub(super) fn put_weather(&mut self, now: Micros, w: sim::edit::weather::Asked) {
        let Some(h) = self.sky.as_mut() else { return };
        match sim::edit::weather::set(&mut h.daylight, w.kind, w.levels, now, w.until) {
            Ok(write) => self.put_sky(now, write),
            Err(r) => eprintln!("worldd: the creator's weather was not set: {}", r.name),
        }
    }

    /// The mapping this start applies, as its time effect and the zone root's fields in one part (E7b, #3516).
    pub(super) fn put_clock(&mut self, now: Micros) {
        let Some((applied, latest)) = self.clock.take() else {
            return;
        };
        let zone = self.replica.header().zone;
        let mut effects = Vec::new();
        if !applied.is_empty() {
            effects.push(Effect {
                envelope: Clock::own(zone, now),
                body: Body::Time(applied.into_iter().map(TimeEffect::Mapping).collect()),
                events: None,
                rest: Rest::new(),
            });
        }
        let sets = latest
            .fields()
            .into_iter()
            .map(|(field, to)| Change::Set {
                node: zone,
                field,
                to,
                by: None,
            })
            .collect();
        effects.push(Effect {
            envelope: Clock::own(zone, now),
            body: Body::Changes(recs_of(sets)),
            events: None,
            rest: Rest::new(),
        });
        self.write_own(effects, "the clock's mapping");
    }

    /// Step 1 for the kinds the release added (#4954, [`Config::define`]): at this start's first tick, each its world
    /// neither pins in its header nor defines yet is defined, as a creator's kind is (#3697): a `souls:kind` node at the
    /// zone's root, for everyone, its name the pin, all in one entry of the world's own. The record is left empty: the
    /// world's rules for the kind come from its entries, which keep the entry, and a copy needs only the name, so the
    /// checkpoints and the stream's snapshots do not carry each entry's bytes. The world's log before it is unchanged,
    /// and every copy (a replay, the public stream, a fork) learns the kinds from the entry. When the world refuses the
    /// one entry, each kind is written in an entry of its own, and each refused one is said by name and stays refused
    /// per act (`kind-not-in-header`), as before.
    pub(super) fn put_kinds(&mut self, now: Micros) {
        let Some((define, mut mint)) = self.define.take() else {
            return;
        };
        if !define.is_empty() {
            self.put_pins(now, define, &mut mint);
        }
        self.serve_activities();
        // Kept for the activities a creator defines later (#7309, [`Clock::define_activities`]).
        self.define = Some((Vec::new(), mint));
    }

    /// [`Clock::put_kinds`]' writing: each of `define` its world neither pins nor defines, a `souls:kind` node named by
    /// it, its ids minted by `mint`.
    fn put_pins(&mut self, now: Micros, define: Definitions, mint: &mut Minter) {
        let tree = self.replica.tree();
        let Some(root) = tree.node(tree.root()).map(|n| n.id()) else {
            return;
        };
        let header = self.replica.header();
        let mut creates = Vec::new();
        let mut names = Vec::new();
        for pin in define {
            if header.kinds.contains(&pin) || replica::kinds::defined::defines(tree, &pin) {
                continue;
            }
            let Ok(node) = mint.mint() else {
                eprintln!("worldd: the kinds added were not defined: no id left");
                return;
            };
            names.push(pin.as_str().to_owned());
            creates.push(Change::Create {
                node,
                kind: Name::new(&replica::kinds::defined::kind().0).expect("souls:kind's name"),
                pose: Pose {
                    frame: Frame {
                        node: root,
                        slot: None,
                    },
                    position: Vec3::ZERO,
                    orientation: Quat::IDENTITY,
                    support: Support::None,
                },
                audience: Audience::Everyone,
                fields: BTreeMap::from([
                    (replica::kinds::defined::NAME, Value::Text(pin)),
                    (replica::kinds::defined::ENTRY, Value::Bytes(Vec::new())),
                ]),
            });
        }
        if creates.is_empty() {
            return;
        }
        let effect = |creates: Vec<Change>| Effect {
            envelope: Clock::own(root, now),
            body: Body::Changes(recs_of(creates)),
            events: None,
            rest: Rest::new(),
        };
        let first = self.parts.len();
        if self.try_own(vec![effect(creates.clone())]).is_ok() {
            println!("kinds defined: {} [{}]", names.len(), names.join(", "));
        } else {
            let mut written = Vec::new();
            for (create, name) in creates.into_iter().zip(names) {
                match self.try_own(vec![effect(vec![create])]) {
                    Ok(()) => written.push(name),
                    Err(r) => eprintln!(
                        "worldd: the kind added {name} was not defined ({}: {}): it is refused per act",
                        r.name, r.detail
                    ),
                }
            }
            println!("kinds defined: {} [{}]", written.len(), written.join(", "));
        }
        // The edit checker's town takes the definitions too, as a set-down's commit (#6802): a creator's first place of
        // an added kind is committed on it before any other edit has rebuilt it.
        if let Some(w) = &self.walkers {
            for part in &self.parts[first..] {
                w.committed(Arc::clone(part), self.replica.version(), None);
            }
        }
    }

    /// #7309: after a creator's edit or its undo, the activities of its definitions are made as the start makes its
    /// entries' ([`crate::activity_kinds`]), when the definitions at the root changed: the engine takes each new one,
    /// with its role parts, and its pin is defined at the next tick as an added kind's is ([`Clock::put_kinds`]), where
    /// the served activities are written again, so the gateway hands them out with the entries. A changed definition
    /// is a new revision with an activity of its own; a kind's newest is the one served, and every revision's is known
    /// (an activity started under an older one runs on, and after a restart). An undone definition's activity is
    /// withdrawn at once (#7320): no new one is made, and each live one ends, its members let go as a leave does
    /// ([`Engine::withdraw`]); its definition and pin keep their bytes.
    pub(super) fn define_activities(&mut self, update: Option<engine::Physical>) {
        if let Some(catalog) = &update {
            self.structure = Arc::clone(&catalog.structure);
        }
        let tree = self.replica.tree();
        let fulls = definition_basis(tree);
        if fulls == self.defined_seen {
            return;
        }
        let previous = std::mem::replace(&mut self.defined_seen, fulls);
        let definitions = crate::activity_kinds::definitions(tree);
        let made = crate::activity_kinds::of_definitions(&definitions);
        let every = crate::activity_kinds::of_definitions(&crate::activity_kinds::revisions(tree));
        let Some(e) = self.engine.as_mut() else {
            return;
        };
        let new = e.add_activities(tree, &definitions, every.clone(), import_eden::GROUND);
        if let Some(catalog) = update {
            e.physical(tree, &catalog, &previous);
        }
        let names: BTreeSet<Name> = every.iter().map(|a| a.name.clone()).collect();
        let withdrawn: Vec<Name> = self.defined_kinds.difference(&names).cloned().collect();
        if !withdrawn.is_empty() {
            e.withdraw(&withdrawn);
            println!(
                "activities withdrawn from the world: {}",
                withdrawn
                    .iter()
                    .map(|a| replica::world_model::plain(a.as_str()))
                    .collect::<Vec<_>>()
                    .join(", ")
            );
        }
        self.defined_kinds = names;
        let header = self.replica.header();
        let pins: Vec<Name> = new
            .iter()
            .map(|a| a.name.clone())
            .filter(|n| !header.kinds.contains(n) && !replica::kinds::defined::defines(tree, n))
            .collect();
        if let Some((define, _)) = self.define.as_mut() {
            define.extend(pins);
        }
        self.role_parts.0 = crate::parts::Parts::read(&self.boot);
        self.role_parts.0.extend(crate::parts::Parts::read(
            &replica::rules::json::Value::Obj(definitions.clone()),
        ));
        // A kind defined or redefined may time things or stop timing them: the next tick reads them again.
        let (ends, kept) = (&mut self.entry_ends.0, &mut self.entry_ends.1);
        *ends = crate::entry_ends::Ends::read(&self.boot);
        kept.redefined(ends, &replica::rules::json::Value::Obj(definitions.clone()));
        if !new.is_empty() {
            println!(
                "activities defined in the world: {}",
                new.iter()
                    .map(|a| replica::world_model::plain(a.name.as_str()))
                    .collect::<Vec<_>>()
                    .join(", ")
            );
        }
        // Served: the start's, but in place of a defined kind's, its newest revision's.
        let defined: Vec<&str> = definitions.iter().map(|(k, _)| k.as_str()).collect();
        let kinds: Vec<replica::activity::ActivityKind> = e
            .activity_kinds()
            .into_iter()
            .filter(|k| e.knows(&k.name))
            .filter(|k| {
                made.iter().any(|m| m.name == k.name)
                    || !replica::world_model::plain(k.name.as_str())
                        .strip_suffix("_activity")
                        .is_some_and(|base| defined.contains(&base))
            })
            .collect();
        // Served again only when what it is made from changed: a definition with no activity (a chair) serves nothing.
        let from = kinds
            .iter()
            .map(|k| k.name.as_str().to_owned())
            .chain(
                definitions
                    .iter()
                    .filter(|(d, _)| {
                        made.iter().any(|m| {
                            replica::world_model::plain(m.name.as_str()) == format!("{d}_activity")
                        })
                    })
                    .map(|(d, e)| format!("{d}={}", e.to_json())),
            )
            .collect::<Vec<_>>()
            .join("\n");
        if from != self.served_from {
            self.served_from = from;
            self.serve_again = Some((definitions, kinds));
        }
    }

    /// [`Clock::define_activities`]' served activities, written once their pins are defined.
    fn serve_activities(&mut self) {
        if let (Some(again), Some(tx)) = (self.serve_again.take(), &self.served_activities) {
            let _ = tx.send(again);
        }
    }

    /// Step 1 at a start's first tick: how fast a walk, a jog and a run go from now on, on the world's root
    /// ([`replica::paces::F_PACES`], #8641), when this start was asked for other paces than the root says. A world never
    /// asked for any, or asked for the engine's own before it had others, writes none.
    pub(super) fn put_paces(&mut self, now: Micros) {
        let Some(asked) = self.paces_asked.take() else {
            return;
        };
        let tree = self.replica.tree();
        let Some(root) = tree.node(tree.root()) else {
            return;
        };
        let own = sim::gaits::Paces::default().mm();
        if replica::paces::read(root.fields()).map(|had| had.unwrap_or(own)) == Ok(asked.mm()) {
            return;
        }
        let world = root.id();
        let set = Effect {
            envelope: Clock::own(world, now),
            body: Body::Changes(recs_of(vec![Change::Set {
                node: world,
                field: replica::paces::F_PACES,
                to: replica::paces::value(asked.mm(), now),
                by: None,
            }])),
            events: None,
            rest: Rest::new(),
        };
        self.write_own(vec![set], "the world's paces");
    }

    /// Step 1 at a start's first tick, after the sky has caught up: the rules of its own the world goes by from now on, on
    /// its root ([`replica::addons::F_ADDONS`], #10895), where they are not those the root names; the weather is then asked
    /// again at once. A world never given a rule writes none.
    pub(super) fn put_addon(&mut self, now: Micros) {
        use replica::addons::{F_ADDONS, Question, read, value};
        let crate::addons::Sets { weather, pace, act } = std::mem::take(&mut self.addon_next);
        if weather.is_none() && pace.is_none() && act.is_none() {
            return;
        }
        let tree = self.replica.tree();
        let Some(root) = tree.node(tree.root()) else {
            return;
        };
        let mut held = read(root.fields()).unwrap_or_default();
        let (weather, pace) = (weather.map(Option::unzip), pace.map(Option::unzip));
        let act = act.map(Option::unzip);
        if let Some((named, _)) = &weather {
            held.set(Question::Weather, named.clone(), now);
        }
        if let Some((named, _)) = &pace {
            held.set(Question::Pace, named.clone(), now);
        }
        if let Some((named, _)) = &act {
            held.set(Question::Act, named.clone(), now);
        }
        let world = root.id();
        let set = Effect {
            envelope: Clock::own(world, now),
            body: Body::Changes(recs_of(vec![Change::Set {
                node: world,
                field: F_ADDONS,
                to: value(&held),
                by: None,
            }])),
            events: None,
            rest: Rest::new(),
        };
        // The root is what holds: a rule it does not name does not run.
        if let Err(r) = self.try_own(vec![set]) {
            eprintln!("worldd: add-on: the world keeps the rules it had: {r}");
            return;
        }
        let cal = self.sky.as_ref().map(|h| h.daylight.cfg.cal.clone());
        if let Some((named, rule)) = pace {
            self.addon.set(Question::Pace, named, now, cal.as_ref());
            let unloaded = rule.as_ref().and_then(|r| r.unloaded());
            self.addon.tell(Question::Pace, None, unloaded);
            if let Some(b) = self.bodies.as_mut() {
                b.pace_rule = rule;
            }
        }
        if let Some((named, rule)) = act {
            self.addon.set(Question::Act, named, now, cal.as_ref());
            let unloaded = rule.as_ref().and_then(|r| r.unloaded());
            self.addon.tell(Question::Act, None, unloaded);
            self.forms.rule = rule;
        }
        if let Some((named, rule)) = weather
            && let Some(h) = self.sky.as_mut()
        {
            h.daylight.set_rule(rule);
            self.addon.set(Question::Weather, named, now, cal.as_ref());
            self.weather_at(now, now);
            self.fire_sky(now);
        }
    }

    /// After the sky's timers: how the world's own rule did for the day it was last asked for, when that has changed.
    fn tell_addon(&mut self) {
        if let Some(h) = &self.sky
            && let Some((day, failed)) = h.daylight.ruled()
        {
            (self.addon).tell(replica::addons::Question::Weather, Some(day), failed);
        }
    }

    /// After the world's own rule for `question` was asked for walks (#11543) or acts (#11558): why it failed for one, if
    /// it did.
    pub(super) fn tell_failed(
        &mut self,
        question: replica::addons::Question,
        failed: Option<String>,
        now: Micros,
    ) {
        if let Some(why) = failed {
            let cal = self.sky.as_ref().map(|h| &h.daylight.cfg.cal);
            let day = cal.and_then(|c| c.local(now).ok());
            let day = day.map(|l| l.div_euclid(sky::DAY_US));
            self.addon.tell(question, day, Some(&why));
        }
    }

    /// #11558: what a rule of the world's own has against the thing that the Soul of `a` says yes to as somebody hands it
    /// over: it comes into its hands as one it takes does.
    pub(super) fn gift_ruled_out(
        &self,
        tree: &replica::tree::Tree,
        a: &engine::Act,
        now: Micros,
    ) -> Option<Told> {
        if a.verb != engine::Verb::Accept || self.forms.rule.is_none() {
            return None;
        }
        let thing = self.engine.as_ref()?.gives_to(a.target?, a.body, now)?;
        let bodies = self.bodies.as_ref();
        (self.forms).rule_says(tree, bodies, (a.body, thing, thing), ("accept", 1), now)
    }

    /// Step 1, at this start's first tick (#5068): what the world's default body is made of, on the world's root
    /// ([`replica::bodies::F_DEFAULT_FAMILY`]): the kind and the family this start gives a joining Soul's body
    /// ([`Join`]), so a view reads which slot is which hand from the world. Written only when the root does not hold
    /// exactly that, so a restart of an unchanged world writes nothing; a world that births no bodies writes none.
    pub(super) fn put_family(&mut self, now: Micros) {
        if std::mem::replace(&mut self.family_put, true) {
            return;
        }
        let Some(l) = self.life.as_ref() else { return };
        let to = replica::bodies::default_family(&l.kind, &l.family);
        let tree = self.replica.tree();
        let Some(root) = tree.node(tree.root()) else {
            return;
        };
        let field = replica::bodies::F_DEFAULT_FAMILY;
        if root.fields().get(&field) == Some(&to) {
            return;
        }
        let world = root.id();
        let set = Effect {
            envelope: Clock::own(world, now),
            body: Body::Changes(recs_of(vec![Change::Set {
                node: world,
                field,
                to,
                by: None,
            }])),
            events: None,
            rest: Rest::new(),
        };
        self.write_own(vec![set], "the default body's family");
    }

    /// Step 1 at a start's first tick: where the world's host puts new Souls ([`Join::entry`], `world.json`'s arrival
    /// else its entry) on the world's root ([`replica::arrival::F_POINT`], #6723), so a creator's copy holds it.
    /// Written only when the root does not hold exactly that, so a restart of an unchanged world writes nothing; a
    /// world that births no bodies writes none.
    pub(super) fn put_point(&mut self, now: Micros) {
        if std::mem::replace(&mut self.point_put, true) {
            return;
        }
        let Some(l) = self.life.as_ref() else { return };
        let to = replica::arrival::point_value(l.at.1);
        let tree = self.replica.tree();
        let Some(root) = tree.node(tree.root()) else {
            return;
        };
        let field = replica::arrival::F_POINT;
        if root.fields().get(&field) == Some(&to) {
            return;
        }
        let world = root.id();
        let set = Effect {
            envelope: Clock::own(world, now),
            body: Body::Changes(recs_of(vec![Change::Set {
                node: world,
                field,
                to,
                by: None,
            }])),
            events: None,
            rest: Rest::new(),
        };
        self.write_own(vec![set], "where the host puts new Souls");
    }

    /// Step 1 at a start's first tick, in a world its operator had turned ([`Config::turn`], #10197): the word on its root
    /// that its tiles are in blocks from here on ([`replica::tree::F_IN_BLOCKS`]), or in one piece again.
    pub(super) fn put_blocks(&mut self, now: Micros) {
        let Some(turn) = self.turn.take() else { return };
        if turn.written {
            self.turned = Some((turn, 0, None));
            return;
        }
        let world = self.replica.tree();
        let Some(world) = world.node(world.root()).map(|n| n.id()) else {
            return;
        };
        let set = Effect {
            envelope: Clock::own(world, now),
            body: Body::Changes(recs_of(vec![Change::Set {
                node: world,
                field: replica::tree::F_IN_BLOCKS,
                to: match turn.blocks {
                    true => replica::tree::mark(),
                    false => replica::tree::unmark(),
                },
                by: None,
            }])),
            events: None,
            rest: Rest::new(),
        };
        if let Err(why) = self.try_own(vec![set]) {
            let _ = turn.told.send(Turned::Refused(why.to_string()));
            return;
        }
        let _ = (turn.point)("written");
        let _ = turn.told.send(Turned::Written(self.records));
        self.turned = Some((turn, self.records, None));
    }

    /// After [`Clock::put_blocks`]: a checkpoint in the new form is due as soon as its record is on the disk, and is told
    /// when it is there too.
    pub(super) fn turned(&mut self, durable: u64) {
        let (Some((turn, record, before)), Some(c)) = (&mut self.turned, &mut self.checkpoints)
        else {
            return;
        };
        if durable <= *record {
            return;
        }
        match before {
            None => {
                let _ = (turn.point)("logged");
                *before = Some(c.stats().taken);
                c.soon();
            }
            Some(n) if c.stats().written > *n => {
                let _ = turn.told.send(Turned::OnDisk);
                self.turned = None;
            }
            Some(_) => {}
        }
    }

    /// Step 1 for the world node's sky (E6, #3369): a first start's settings and first light, date and weather at
    /// world time `now`; then each of its timers due before the next tick's start, fired at its due time against what
    /// the node announces then, in K9's order. Nothing runs between changes, so a world that catches up 48 hours
    /// writes what one stepped writes.
    pub(super) fn fire_sky(&mut self, now: Micros) {
        let Some(h) = self.sky.as_mut() else { return };
        if std::mem::take(&mut h.first) {
            let world = h.daylight.world;
            let sets = h
                .daylight
                .cfg
                .fields()
                .into_iter()
                .map(|(field, to)| Change::Set {
                    node: world,
                    field,
                    to,
                    by: None,
                })
                .collect();
            let started = h.daylight.start(now);
            let settings = Effect {
                envelope: Clock::own(world, now),
                body: Body::Changes(recs_of(sets)),
                events: None,
                rest: Rest::new(),
            };
            self.write_own(vec![settings], "the sky's settings");
            match started {
                Ok(writes) => {
                    for w in writes {
                        self.put_sky(now, w);
                    }
                }
                Err(r) => eprintln!("worldd: the sky did not start: {r}"),
            }
        }
        let before = now + self.tick_us;
        loop {
            let Some(h) = self.sky.as_mut() else { return };
            let Some(t) = h.due.fire(before) else { return };
            let tree = self.replica.tree();
            let announced = tree.node(tree.root()).and_then(|n| Sky::read(n.fields()));
            let Some(announced) = announced else {
                eprintln!(
                    "worldd: the world node announces no sky; {} not fired",
                    t.name.as_str()
                );
                continue;
            };
            match h.daylight.fire(&t.name, t.due, &announced) {
                // One due between this tick and the next is written now, at this tick's time: what the tick writes after
                // it is never earlier (#10251).
                Ok(w) => {
                    self.put_sky(t.due.min(now), w);
                    self.tell_addon();
                }
                Err(r) => eprintln!("worldd: the sky's {} did not fire: {r}", t.name.as_str()),
            }
        }
    }

    /// Step 1 for loose things (F10b, #3476): each end due before the next tick's start, written at its due time, or at
    /// this tick's when that is earlier (#10251: what the tick writes after it is never earlier).
    pub(super) fn fire_loose(&mut self, now: Micros) {
        let before = now + self.tick_us;
        while let Some(mut e) = self.loose.next(self.replica.tree(), before) {
            e.envelope.at = e.envelope.at.min(now);
            self.write_own(vec![e], "a loose thing's end");
        }
    }

    /// E14b: the links [`acts::Acts::untie`] ends, one world entry at each link's node, in this tick.
    pub(super) fn untie(&mut self, now: Micros) {
        let acts::Untied {
            links: ends,
            leaves,
            why,
            written,
        } = self
            .forms
            .untie(self.replica.tree(), self.bodies.as_ref(), now);
        if ends.is_empty() {
            return;
        }
        let tree = self.replica.tree();
        // #6608: a thing whose last holder has gone is left as its own leave leaves it (a played thing falls silent):
        // its fields set in the same tick, once none of the tie's links is left at it after these.
        let gone: BTreeSet<Id> = ends.iter().map(|(_, l)| *l).collect();
        let left: Vec<Effect> = leaves
            .into_iter()
            .filter(|q| {
                !tree.links_at(q.node).iter().any(|e| {
                    !gone.contains(&e.link) && q.links.iter().any(|t| t == tree.ty(e).as_str())
                })
            })
            .filter_map(|q| {
                // In the thing's own audience, as its own leave writes it (a set in another is refused).
                let audience = tree.handle(q.node).and_then(|h| tree.node(h))?.audience();
                Some((q, audience))
            })
            .map(|(q, audience)| Effect {
                envelope: Envelope {
                    sequence: 0,
                    at: now,
                    cause: Cause::World,
                    actor: Actor::World,
                    audience,
                    node: q.node,
                },
                body: Body::Changes(
                    q.sets
                        .into_iter()
                        .map(|(field, to)| ChangeRec {
                            change: Change::Set {
                                node: q.node,
                                field,
                                to,
                                by: None,
                            },
                            rest: Rest::new(),
                        })
                        .collect(),
                ),
                events: None,
                rest: Rest::new(),
            })
            .collect();
        // #7943: a near role's member gone beyond its reach is told why
        // (#9221: or why a link held only about the thing ended)
        // #8136: that is for this member alone, in an entry of its own at its body: an entry at the thing that changes
        // nothing is sent to nobody (`views::subscription`), and the others stay. One with no body is not there to hear.
        let told: Vec<Effect> = ends
            .iter()
            .filter_map(|(node, link)| {
                let (body, why) = *why.get(link)?;
                tree.handle(body)?;
                let mut e = taken_down(tree, body, *link, now)?;
                e.envelope.audience = replica::world_model::Audience::Of(body);
                e.body = Body::Changes(Vec::new());
                e.events = Some(vec![replica::effects::Event {
                    name: Name::new(sim::activity::ENDED).expect("a name"),
                    fields: BTreeMap::from([
                        (1, node.to_value()),
                        (2, Value::Text(Name::new(why).expect("a name"))),
                    ]),
                    changes: Vec::new(),
                    rest: Rest::new(),
                }]);
                Some(e)
            })
            .collect();
        let plain = |(node, link): &(Id, Id)| taken_down(tree, *node, *link, now);
        let mut unlinks: Vec<Effect> = ends.iter().filter_map(plain).collect();
        self.forms.record_membership(tree, &mut unlinks);
        if written.is_empty() {
            self.write_own(unlinks, "links left with their place");
        } else {
            // #8297: a thing whose own leave passes a link on or takes back what it gave is left as that leave leaves
            // it, the other links only taken down. Refused, every link is still taken down: none stays with one gone.
            let taken = acts::unlinked(&written);
            let mut effects = written;
            effects.extend(
                ends.iter()
                    .filter(|(_, l)| !taken.contains(l))
                    .filter_map(plain),
            );
            self.forms.record_membership(tree, &mut effects);
            if let Err(r) = self.try_own(effects) {
                eprintln!(
                    "worldd: leave-unwritten: things left by another act keep what they gave, their links only taken down: {r}"
                );
                self.write_own(unlinks, "links left with their place");
            }
        }
        if !told.is_empty() {
            self.write_own(told, "members told why they are out");
        }
        // Their own part, after the unlinks: a set refused never keeps a link alive.
        if !left.is_empty() {
            self.write_own(left, "things left as their own leave leaves them");
        }
    }

    /// After step 4 (F10b, #3476): each thing the tick's acts made loose gets its end, each made kept loses it.
    pub(super) fn set_loose(&mut self, now: Micros) {
        if self.loose.idle() {
            return;
        }
        let mut nodes = Ends::touched(&self.effects);
        nodes.extend(self.unlinked.drain(..));
        let timers = self.loose.after(self.replica.tree(), nodes, now);
        if !timers.is_empty() {
            self.write_own(timers, "loose things' timers");
        }
    }

    /// After the tick's acts: the refill of each stock that is low and has none on its way ([`crate::refill`]).
    pub(super) fn set_refills(&mut self, now: Micros) {
        let timers = (self.forms).refills(self.replica.tree(), &self.effects, now);
        self.set_timers(timers, "a stock's refill");
    }

    /// After the tick's acts: what the things that begin something by themselves begin ([`crate::reacts`]).
    pub(super) fn set_reactions(&mut self, now: Micros) {
        let (tree, bodies) = (self.replica.tree(), self.bodies.as_ref());
        let timers = (self.forms).reactions(tree, bodies, &self.effects, now);
        self.set_timers(timers, "a reaction");
    }

    /// Writes `timers`, the world's own for `what`, and has the forms fire them.
    pub(super) fn set_timers(&mut self, timers: Vec<Effect>, what: &str) {
        if timers.is_empty() {
            return;
        }
        if self.try_own(timers.clone()).is_ok() {
            self.forms.effect_timers(&timers);
            return;
        }
        // One the world refuses takes no other's with it.
        for one in timers.chunks(1) {
            match self.try_own(one.to_vec()) {
                Ok(()) => self.forms.effect_timers(one),
                Err(r) => eprintln!("worldd: {what} was not set: {r}"),
            }
        }
    }

    /// After the tick's acts: where each thing the world itself moves goes on, written when that changes (#10179).
    pub(super) fn roams(&mut self, now: Micros) {
        let (Some(b), Some(e)) = (self.bodies.as_mut(), self.engine.as_ref()) else {
            return;
        };
        let tree = self.replica.tree();
        let loads = |b: &Bodies| e.carried_loads(tree, &b.runner.controller);
        let entries = e.place_entries();
        let out = self
            .roaming
            .tick(tree, b, &entries, loads, &self.effects, now);
        if !out.is_empty() {
            let mut roaming = std::mem::take(&mut self.roaming);
            roaming.write(out, |effects| self.try_own(effects));
            self.roaming = roaming;
        }
    }
}
