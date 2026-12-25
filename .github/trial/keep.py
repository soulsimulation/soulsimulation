# In the trial's tree: the test of two hundred digs at the size real grounds have, and it keeps what it made in N54_KEEP.
import re
p='v2/tools/archive/tests/large_ground.rs';s=open(p).read()
a='const CELLS: i64 = 16;';assert s.count(a)==1;open(p,'w').write(s.replace(a,'const CELLS: i64 = 64;'))
p='v2/tools/archive/tests/large_ground/dug.rs';s=open(p).read()
a='const WIDE: i64 = 7;';assert s.count(a)==1;s=s.replace(a,'const WIDE: i64 = 4;')
a='''    let _ = std::fs::remove_dir_all(&fork.dir);
}''';assert s.count(a)==1
s=s.replace(a,'''    let keep = std::path::PathBuf::from(std::env::var("N54_KEEP").expect("a folder"));
    for d in ["minutes", "own"] {
        std::fs::create_dir_all(keep.join(d)).expect("makes");
    }
    std::fs::write(keep.join("header"), header.stored()).expect("writes");
    for (start, key, _) in &day.bundles {
        let stored = store.get(key).expect("get").expect("there").bytes;
        let body = bundle_body(&stored).expect("inflates");
        println!("KEPT the minute at {start}: {} bytes stored, {} unpacked", stored.len(), body.len());
        std::fs::write(keep.join(format!("minutes/{start:020}")), body).expect("writes");
    }
    let mut hill = by_place(&rows);
    for (n, (at, place, up)) in dug.iter().enumerate() {
        hill.insert(*place, tile(*place, *up));
        let all = encode(&Value::Array(hill.values().cloned().collect())).expect("bytes");
        std::fs::write(keep.join(format!("own/{n:03}-{at}")), all).expect("writes");
    }
    let _ = std::fs::remove_dir_all(&fork.dir);
}''')
open(p,'w').write(s)
