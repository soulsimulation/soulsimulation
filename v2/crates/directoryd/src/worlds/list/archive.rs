//! One archive transaction on the same conditional row as current creator and handoff authority.
use super::*;

pub const FIELD: &str = "_archive";
/// The refusal of a world whose accepted handoff is not finished: it has no creator to read.
pub const HANDOFF_PENDING: &str = "archive-handoff-pending";

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Phase {
    pub world: String,
    pub lineage: [u8; 16],
    pub zone: Id,
    pub creator: Id,
    pub creator_generation: u64,
    pub generation: u64,
    pub request: String,
    pub action: String,
    pub state: String,
}

impl Phase {
    pub fn json(&self) -> Json {
        json!({"world":self.world,"lineage":to_hex(&self.lineage),"zone":principal_text(self.zone),
            "creator":principal_text(self.creator),"creator_generation":self.creator_generation,
            "generation":self.generation,"request":self.request,"action":self.action,"state":self.state})
    }
    pub fn instance(&self) -> String {
        format!(
            "{}-{}",
            to_hex(&self.lineage),
            principal_text(self.zone).replace(':', "-")
        )
    }
}

pub(super) fn active(row: &Json) -> R<()> {
    match row.get(FIELD) {
        None => Ok(()),
        Some(value) if value.get("state").and_then(Json::as_str) == Some("active") => Ok(()),
        Some(_) => refuse(
            "world-archived",
            "the world is archived or changing archive state",
        ),
    }
}

fn read<S: Store>(store: &S, row: &Json) -> R<Phase> {
    let owner = handoff::ownership(store, row)?;
    let creator = owner.creator.ok_or_else(|| Refusal {
        name: HANDOFF_PENDING,
        detail: "finish the accepted handoff first".into(),
    })?;
    let mut phase = Phase {
        world: row["name"].as_str().unwrap_or_default().to_owned(),
        lineage: owner.lineage,
        zone: owner.zone,
        creator,
        creator_generation: owner.generation,
        generation: 0,
        request: String::new(),
        action: String::new(),
        state: "active".into(),
    };
    if let Some(value) = row.get(FIELD) {
        let text = |key| value.get(key).and_then(Json::as_str).unwrap_or_default();
        let number = |key| value.get(key).and_then(Json::as_u64);
        let state = text("state");
        let action = text("action");
        let request = text("request");
        if !["active", "archiving", "archived", "restoring"].contains(&state)
            || !["archive", "restore"].contains(&action)
            || request.len() != 64
            || from_hex(request).is_err()
            || number("generation").is_none_or(|n| n == 0)
            || number("creator_generation") != Some(owner.generation)
            || text("creator") != principal_text(creator)
        {
            return refuse(
                "archive-state-invalid",
                "archive row differs from current authority",
            );
        }
        phase.generation = number("generation").unwrap();
        phase.request = request.into();
        phase.action = action.into();
        phase.state = state.into();
    }
    Ok(phase)
}

pub fn get<S: Store>(store: &S, world: &str) -> R<Phase> {
    let (_, rows) = read_rows(store)?;
    let row = rows
        .iter()
        .find(|r| r.get("name").and_then(Json::as_str) == Some(world))
        .ok_or_else(|| Refusal {
            name: "world-missing",
            detail: "world not found".into(),
        })?;
    read(store, row)
}

pub fn pending_request<S: Store>(store: &S, request: &str) -> R<Option<Phase>> {
    let (_, rows) = read_rows(store)?;
    for row in rows {
        if row
            .get(FIELD)
            .and_then(|v| v.get("request"))
            .and_then(Json::as_str)
            == Some(request)
        {
            return read(store, &row).map(Some);
        }
    }
    Ok(None)
}

pub fn list<S: Store>(store: &S) -> R<Vec<Phase>> {
    let (_, rows) = read_rows(store)?;
    rows.iter()
        .filter(|r| r.get(FIELD).is_some())
        .map(|row| read(store, row))
        .filter(|p| p.as_ref().map_or(true, |p| p.state != "active"))
        .collect()
}

/// The supervisor uses this only for the matching instance, never another world's failure. While an accepted handoff
/// is being finished the world has no creator to read a [`Phase`] for, but its row says all the same whether it is
/// archived: blocked if so, else refused [`HANDOFF_PENDING`], which so says that the world is active.
pub fn instance_blocked<S: Store>(store: &S, lineage: &[u8; 16], zone: Id) -> R<bool> {
    let (_, rows) = read_rows(store)?;
    for row in rows {
        if row.get("lineage").and_then(Json::as_str) == Some(to_hex(lineage).as_str())
            && row.get("zone").and_then(Json::as_str) == Some(principal_text(zone).as_str())
        {
            let phase = match read(store, &row) {
                Err(e) if e.name == HANDOFF_PENDING && active(&row).is_err() => return Ok(true),
                phase => phase?,
            };
            return Ok(matches!(phase.state.as_str(), "archiving" | "archived"));
        }
    }
    Ok(false)
}

pub fn begin<S: Store>(
    store: &S,
    world: &str,
    who: Option<Id>,
    confirmation: &str,
    restore: bool,
) -> R<Phase> {
    begin_if(store, world, who, confirmation, restore, || Ok(()))
}

/// [`begin`], asking `check` last, just before the row is marked (and again whenever the write is tried again): its
/// refusal leaves the row as it was. An archive or restore already under way is given back without asking.
fn begin_if<S: Store>(
    store: &S,
    world: &str,
    who: Option<Id>,
    confirmation: &str,
    restore: bool,
    check: impl Fn() -> R<()>,
) -> R<Phase> {
    let (etag, rows) = read_rows(store)?;
    let (_, phase) = write_rows(store, etag, rows, |rows| {
        let row = rows
            .iter_mut()
            .find(|r| r.get("name").and_then(Json::as_str) == Some(world))
            .ok_or_else(|| Refusal {
                name: "world-missing",
                detail: "world not found".into(),
            })?;
        let mut phase = read(store, row)?;
        if !restore {
            if row.get("ready") == Some(&Json::Bool(false)) {
                return refuse("archive-world-starting", "world creation must finish first");
            }
            if who != Some(phase.creator) {
                return refuse("not-the-creator", "only the current creator");
            }
            if confirmation != world {
                return refuse("archive-confirmation", "type the exact world name");
            }
            if offered(row) {
                return refuse(
                    "archive-handoff-pending",
                    "cancel the offered handoff first",
                );
            }
            if matches!(phase.state.as_str(), "archiving" | "archived") {
                return Ok(phase);
            }
            if phase.state != "active" {
                return refuse("archive-pending", "restore is pending");
            }
        } else {
            if phase.action == "restore" && matches!(phase.state.as_str(), "restoring" | "active") {
                return Ok(phase);
            }
            if phase.state != "archived" {
                return refuse("archive-not-archived", "archive must finish first");
            }
        }
        check()?;
        phase.generation = phase.generation.checked_add(1).ok_or_else(|| Refusal {
            name: "archive-generation",
            detail: "archive generation exhausted".into(),
        })?;
        phase.action = if restore { "restore" } else { "archive" }.into();
        phase.state = if restore { "restoring" } else { "archiving" }.into();
        phase.request = to_hex(&sha256(
            format!(
                "{}:{}:{}:{}",
                world, phase.action, phase.generation, phase.creator_generation
            )
            .as_bytes(),
        ));
        row[FIELD] = phase.json();
        Ok(phase)
    })?;
    Ok(phase)
}

/// Whether `row` holds a handoff offer that can still be accepted: one past its expiry stands in nobody's way (as
/// `begin_handoff` refuses it, `handoff-expired`).
fn offered(row: &Json) -> bool {
    row.get("_handoff_offer")
        .and_then(|offer| offer.get("expires"))
        .and_then(Json::as_u64)
        .is_some_and(|expires| crate::accounts::serve::now() < expires)
}

/// How many Souls live in a world ([`http::operator_souls`]): all of them, and those of other people than its creator.
/// The operator's test Souls do not count.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Living {
    pub souls: u64,
    pub others: u64,
}

/// The operator's archive of `world` (#8083), for root on the world's own machine: the same mark on the same row as the
/// creator's, begun in the name of its current creator. With `asked` `None` it only looks: the row as it is and, for an
/// active world, how many Souls live there. With the typed name and the number of Souls the operator was told, it marks
/// the row; the Souls are counted again right before the mark, so one that came or left since is refused
/// `archive-souls-changed` with the new number (its detail). An archive already begun is given back as it is, so the
/// same command goes on from there.
pub fn operator<S: Store>(
    store: &S,
    world: &str,
    asked: Option<(&str, u64)>,
    living: impl Fn() -> R<Living>,
) -> R<(Phase, Option<Living>)> {
    let (_, rows) = read_rows(store)?;
    let mut named = rows
        .iter()
        .filter(|r| r.get("name").and_then(Json::as_str) == Some(world));
    let row = named.next().ok_or_else(|| Refusal {
        name: "world-missing",
        detail: "world not found".into(),
    })?;
    if named.next().is_some() {
        return refuse("archive-name-several", "more than one world has this name");
    }
    let phase = read(store, row)?;
    if let Some((confirmation, told)) = asked {
        let check = || {
            let souls = living()?.souls;
            if souls != told {
                return refuse("archive-souls-changed", souls.to_string());
            }
            Ok(())
        };
        let who = Some(phase.creator);
        let begun = begin_if(store, world, who, confirmation, false, check)?;
        return Ok((begun, None));
    }
    if row.get("ready") == Some(&Json::Bool(false)) {
        return refuse("archive-world-starting", "world creation must finish first");
    }
    if offered(row) {
        return refuse(
            "archive-handoff-pending",
            "cancel the offered handoff first",
        );
    }
    let souls = if phase.state == "active" {
        Some(living()?)
    } else {
        None
    };
    Ok((phase, souls))
}

/// A refusal of [`operator`] as the supervisor prints it.
pub fn refused(e: &Refusal) -> Json {
    json!({"refused": e.name, "detail": e.detail})
}

/// How many Souls live in `world`, asked of the directory at `base` on this machine ([`http::operator_souls`]). It is
/// asked, not read from the files: the directory holds its account store under SQLite's exclusive lock while it runs,
/// and that store alone says which account the creator is and who owns the Souls brought over. `archive-souls-unknown`
/// when there is no number to be had.
pub fn living_at(base: &str, world: &str) -> R<Living> {
    let agent: ureq::Agent = ureq::Agent::config_builder()
        .http_status_as_error(false)
        .timeout_global(Some(std::time::Duration::from_secs(3)))
        .build()
        .into();
    let answer = agent
        .post(&format!("{base}{}", http::OPERATOR_SOULS))
        .header("content-type", "application/json")
        .send(json!({ "world": world }).to_string().as_bytes());
    let text = answer
        .map_err(|e| e.to_string())
        .and_then(|mut a| a.body_mut().read_to_string().map_err(|e| e.to_string()))
        .or_else(|e| refuse("archive-souls-unknown", e))?;
    let value: Json = serde_json::from_str(&text).unwrap_or(Json::Null);
    let number = |key| value.get(key).and_then(Json::as_u64);
    match (number("souls"), number("others")) {
        (Some(souls), Some(others)) => Ok(Living { souls, others }),
        _ => refuse(
            "archive-souls-unknown",
            value
                .get("refused")
                .and_then(Json::as_str)
                .unwrap_or("no number in the directory's answer"),
        ),
    }
}

/// An operation's acknowledgement cannot commit over a changed owner, request or generation.
pub fn finish<S: Store>(store: &S, expected: &Phase) -> R<Phase> {
    let (etag, rows) = read_rows(store)?;
    let (_, phase) = write_rows(store, etag, rows, |rows| {
        let row = rows
            .iter_mut()
            .find(|r| r.get("name").and_then(Json::as_str) == Some(expected.world.as_str()))
            .ok_or_else(|| Refusal {
                name: "world-missing",
                detail: "world not found".into(),
            })?;
        let mut current = read(store, row)?;
        let target = if expected.action == "archive" {
            "archived"
        } else {
            "active"
        };
        if current.request != expected.request
            || current.generation != expected.generation
            || current.creator != expected.creator
            || current.creator_generation != expected.creator_generation
        {
            return refuse("archive-stale", "archive operation changed");
        }
        if current.state == target {
            return Ok(current);
        }
        if current != *expected {
            return refuse("archive-stale", "archive phase changed");
        }
        current.state = target.into();
        row[FIELD] = current.json();
        Ok(current)
    })?;
    Ok(phase)
}

/// After an uncertain final acknowledgement, physical containment may have completed. Keep the same restore
/// request pending rather than reporting an active row whose exact protected fence is still installed.
pub fn retry_restore<S: Store>(store: &S, world: &str, request: &str) -> R<Phase> {
    let (etag, rows) = read_rows(store)?;
    let (_, phase) = write_rows(store, etag, rows, |rows| {
        let row = rows
            .iter_mut()
            .find(|r| r.get("name").and_then(Json::as_str) == Some(world))
            .ok_or_else(|| Refusal {
                name: "world-missing",
                detail: "world not found".into(),
            })?;
        let mut phase = read(store, row)?;
        if phase.action != "restore"
            || phase.request != request
            || !["active", "restoring"].contains(&phase.state.as_str())
        {
            return refuse("archive-stale", "restore request changed");
        }
        phase.state = "restoring".into();
        row[FIELD] = phase.json();
        Ok(phase)
    })?;
    Ok(phase)
}

/// Root-owned local fence bytes are private materialization, not mutable ownership authority.
pub fn check_fence(bytes: &[u8], instance: &str) -> R<()> {
    let v: Json = serde_json::from_slice(bytes)
        .or_else(|_| refuse("archive-fence-invalid", "malformed local archive fence"))?;
    if v.get("format").and_then(Json::as_str) != Some("souls/archive-fence/1")
        || v.get("instance").and_then(Json::as_str) != Some(instance)
        || !v
            .get("request")
            .and_then(Json::as_str)
            .is_some_and(|r| r.len() == 64 && from_hex(r).is_ok())
    {
        return refuse(
            "archive-fence-invalid",
            "local archive fence identity differs",
        );
    }
    refuse("world-archived", "the local archive fence is installed")
}

/// Whether an archive of `world` would get past [`begin`]'s own refusals of its row (a world still being made, an
/// offered handoff, a pending acceptance, an archive or restore under way): only such an archive is held for the
/// Souls living there (#5006), so every other one is refused by its own name, as before.
pub(super) fn would_begin<S: Store>(store: &S, world: &str) -> bool {
    let Ok((_, rows)) = read_rows(store) else {
        return false;
    };
    let Some(row) = rows
        .iter()
        .find(|r| r.get("name").and_then(Json::as_str) == Some(world))
    else {
        return false;
    };
    row.get("ready") != Some(&Json::Bool(false))
        && !offered(row)
        && read(store, row).is_ok_and(|p| p.state == "active")
}

/// Asks the placement of the machine `row` names (its host agent's `request`, #6591) to run archive request
/// `request`; `archive-unavailable` when there is no host agent or it does not take it. → the name of the refusal
/// that stopped the request's last run, when the host agent has one (#7507): the asker sees which step failed, not a
/// bare pending. A name not of a refusal's form is given as `archive-refused`.
pub(super) fn enqueue(
    hosts: Option<&crate::host::Hosts>,
    row: Option<&Json>,
    request: &str,
) -> R<Option<String>> {
    let hosts = hosts.ok_or_else(|| Refusal {
        name: "archive-unavailable",
        detail: "archive initializer is not configured".into(),
    })?;
    let machine = row.and_then(|r| r.get("machine")).and_then(Json::as_str);
    hosts
        .call(machine, "request", &serde_json::json!({"request": request}))
        .map(|answer| {
            answer.get("last_refused").map(|name| {
                name.as_str()
                    .filter(|n| {
                        (2..=64).contains(&n.len())
                            && n.bytes()
                                .all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || b == b'-')
                    })
                    .unwrap_or("archive-refused")
                    .to_owned()
            })
        })
        .or_else(|e| {
            refuse(
                "archive-unavailable",
                format!("archive initializer is unavailable: {e}"),
            )
        })
}
