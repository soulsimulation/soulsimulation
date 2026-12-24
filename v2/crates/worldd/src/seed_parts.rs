//! A new world's first log records. Its import was one part, whatever its size, and the ground's tiles are most of it:
//! on a square of 4 km they pass what a log record holds, so the world could not be made. Past [`MOST`] the tiles
//! follow in parts of their own, each a rows change that adds them after the last ([`Change::Rows`]'s `len`). The world
//! read from the log is the same, and a smaller world's log is the one part it was.

use replica::effects::{Body, Change, ChangeRec, Effect, Envelope, Part, Refusal, Rest};
use replica::encode::{Value, encoded_len};
use replica::tree::in_blocks;

/// The most bytes one of these parts takes, but for what else the import holds and a tile more: under a gateway's
/// frame (`gatewayd`'s `FRAME_MOST`), as every other part a world writes.
pub const MOST: usize = 12 << 20;

/// `import`, the import's part, as the records a new world's log begins with.
pub fn of(import: Vec<u8>) -> Result<Vec<Vec<u8>>, Refusal> {
    split(import, MOST)
}

fn split(import: Vec<u8>, most: usize) -> Result<Vec<Vec<u8>>, Refusal> {
    if import.len() <= most {
        return Ok(vec![import]);
    }
    let mut first = Part::read(&import)?;
    // What the first part holds besides fields of tiles: they have the rest of its room.
    let mut other = import.len();
    let mut room = 0;
    let mut later: Vec<Effect> = Vec::new();
    for pass in 0..2 {
        for e in &mut first.effects {
            let at = e.envelope;
            let Body::Changes(changes) = &mut e.body else {
                continue;
            };
            for c in changes {
                let Change::Create { node, fields, .. } = &mut c.change else {
                    continue;
                };
                for (field, v) in fields.iter_mut().filter(|(n, v)| in_blocks(**n, v)) {
                    if pass == 0 {
                        other -= encoded_len(v);
                        room = most.saturating_sub(other);
                        continue;
                    }
                    let Value::Array(rows) = v else { continue };
                    let mut stood = run(rows, room);
                    room -= rows[..stood]
                        .iter()
                        .map(encoded_len)
                        .sum::<usize>()
                        .min(room);
                    let rest = rows.split_off(stood);
                    let mut rest = rest.as_slice();
                    while !rest.is_empty() {
                        let n = run(rest, most);
                        stood += n;
                        later.push(Effect {
                            envelope: Envelope { node: *node, ..at },
                            body: Body::Changes(vec![ChangeRec {
                                change: Change::Rows {
                                    node: *node,
                                    field: *field,
                                    rows: rest[..n].to_vec(),
                                    len: Some(stood as u64),
                                },
                                rest: Rest::new(),
                            }]),
                            events: None,
                            rest: Rest::new(),
                        });
                        rest = &rest[n..];
                    }
                }
            }
        }
    }
    let next = first.effects.len() as u64;
    let header = first.header.clone();
    let mut parts = vec![Part::of_effects(header.clone(), first.effects)?];
    for (k, mut e) in later.into_iter().enumerate() {
        e.envelope.sequence = next + k as u64;
        parts.push(Part::of_effects(header.clone(), vec![e])?);
    }
    Ok(parts.iter().map(|p| p.stored().to_vec()).collect())
}

/// How many of `rows`, from the first, take at most `most` bytes: one at least, so that every part brings the rest on.
fn run(rows: &[Value], most: usize) -> usize {
    let mut bytes = 0;
    let fit = rows.iter().take_while(|r| {
        bytes += encoded_len(r);
        bytes <= most
    });
    fit.count().max(1)
}

#[cfg(test)]
mod tests {
    use super::*;
    use replica::apply::Replica;
    use replica::effects::{Actor, Cause, FIXTURE_HEADER, fixture_bytes};
    use replica::ids::Id;
    use replica::pose::{Frame, Pose, Quat, Support, Vec3};
    use replica::world_model::Audience;
    use std::collections::BTreeMap;

    const TILES: u64 = 25;

    /// An import of one ground with `n` tiles of 3 KB, and the replica it is applied to.
    fn import(n: u64) -> (Replica, Id, Vec<u8>) {
        let replica = Replica::start(&fixture_bytes(FIXTURE_HEADER).unwrap()).unwrap();
        let h = replica.header();
        let (root, ground) = (h.zone, Id::new(h.zone.scope(), 10).unwrap());
        let tile = |k| {
            let bytes = vec![k as u8; 3_000];
            Value::Array(vec![
                Value::Uint(k % 8),
                Value::Uint(k / 8),
                Value::Bytes(bytes),
            ])
        };
        let change = Change::Create {
            node: ground,
            kind: h.kinds[0].clone(),
            pose: Pose {
                frame: Frame {
                    node: root,
                    slot: None,
                },
                position: Vec3::ZERO,
                orientation: Quat::IDENTITY,
                support: Support::Surface {
                    surface: root,
                    height: 0,
                },
            },
            audience: Audience::Everyone,
            fields: BTreeMap::from([
                (1, Value::Uint(7)),
                (TILES, Value::Array((0..n).map(tile).collect())),
            ]),
        };
        let e = Effect {
            envelope: Envelope {
                sequence: 0,
                at: 0,
                cause: Cause::World,
                actor: Actor::World,
                audience: Audience::Everyone,
                node: root,
            },
            body: Body::Changes(vec![ChangeRec {
                change,
                rest: Rest::new(),
            }]),
            events: None,
            rest: Rest::new(),
        };
        let part = Part::of_effects(h.hash().to_bytes(), vec![e]).unwrap();
        (replica, ground, part.stored().to_vec())
    }

    #[test]
    fn a_large_ground_is_read_from_several_records_as_from_one() {
        let (one, ground, part) = import(64);
        let fields = |r: &Replica| {
            let t = r.tree();
            t.node(t.handle(ground).unwrap()).unwrap().fields().clone()
        };
        let mut whole = one.frozen();
        whole.apply_bytes(&part).unwrap();
        for most in [20_000, 50_000, 100_000] {
            let parts = split(part.clone(), most).unwrap();
            println!(
                "{} bytes in parts of {:?}",
                part.len(),
                parts.iter().map(Vec::len).collect::<Vec<_>>()
            );
            assert!(parts.len() > part.len() / most);
            // A row's head and a part's own take a little beside the rows.
            assert!(parts.iter().all(|p| p.len() <= most + 300));
            let mut r = one.frozen();
            for p in &parts {
                r.apply_bytes(p).unwrap();
            }
            assert_eq!(fields(&r), fields(&whole));
        }
    }

    /// Every world there is today has a log that begins as it did.
    #[test]
    fn an_import_that_fits_is_the_one_part_it_was() {
        let (_, _, part) = import(64);
        assert_eq!(split(part.clone(), part.len()).unwrap(), vec![part.clone()]);
        assert_eq!(of(part.clone()).unwrap(), vec![part]);
    }
}
