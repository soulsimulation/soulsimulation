// This diagnostic is a separate test. Use the existing fixture's setup,
// admission and effect assertions verbatim. Stop its clock at the first seat.
import {readFileSync,writeFileSync} from 'node:fs'
import assert from 'node:assert/strict'
const file='v2/crates/worldd/tests/edit_served/member_bay.rs'
const src=readFileSync(file,'utf8')
const begin=src.indexOf('fn run_build(')
const end=src.indexOf('        if placed.len() == n && children.keys()',begin)
assert(begin>0&&end>begin)
const prefix=src.slice(begin,end)
assert(prefix.includes('let mut log = std::fs::File::open(w.dir.join("log"))'))
assert(!prefix.includes('pass(&w,'))
const hook=`
#[test]
fn first_seated_frame_only() {
    first_frame(
        "edge",
        "construction/deck_single",
        "25b40358da65b4dfdf6399146e89ae2353ba07c4364900533e7a4f65f3443d1f",
        13,
        24,
        false,
    );
}

${prefix.replace('fn run_build(', 'fn first_frame(').replace('joints: usize, handoff: bool','_joints: usize, handoff: bool')}        if !placed.is_empty() {
            assert_eq!(placed.len(), 1);
            let (&slot, &load) = placed.first_key_value().unwrap();
            assert_eq!(slot_kind(&slots[slot as usize - 1].1), "mars:rack_upright_12ft");
            assert!(finished.contains(&load));
            assert_eq!(joined_ids.len(), 4);
            assert_eq!(lifted, BTreeSet::from([load]));
            assert_eq!(
                phases[&load],
                ["souls:lift", "souls:set-down", "souls:raise", "souls:raised"]
            );
            let out = PathBuf::from(std::env::var_os("FRAME_OUT").unwrap());
            std::fs::write(out.join("before"), &base).unwrap();
            let n = std::fs::copy(w.dir.join("log"), out.join("after")).unwrap();
            assert_eq!(n, cursor.offset);
            return;
        }
        assert!(world_since(&w, progress) < Duration::from_secs(90));
        pass(&w, Duration::from_millis(50));
    }
}
`
writeFileSync(file,src+hook)
