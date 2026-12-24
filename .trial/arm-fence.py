import sys
M='crates/supervisor/src/moving.rs'; O='tools/ops/src/world.rs'
A={
 # the fence claims first and checks what it got
 'fence':[(M,"    dir.claim_where(lineage, zone, |next| {\n        if next.epoch","    let rec = dir.world(lineage, zone)?;\n    if rec.current().map_or(0, |t| t.epoch) != source_epoch || rec.mark != sealed.records.checked_sub(1) {\n        return refuse(\"fence-moved\", \"\");\n    }\n    let claim = dir.claim(lineage, zone)?;\n    if claim.takeover.epoch != source_epoch + 1 {\n        return refuse(\"claimed-by-another\", \"\");\n    }\n    if source_epoch < u64::MAX {\n        return Ok(claim);\n    }\n    dir.claim_where(lineage, zone, |next| {\n        if next.epoch")],
 # the restore claims first and checks what it got
 'restore':[(O,"    let claim = d.claim_where(&lineage, zone, |next| {\n        if next.from.max(first) > records {","    let early = d.claim(&lineage, zone)?;\n    if early.takeover.from.max(first) > records {\n        return refuse(\"restore-gap\", \"\");\n    }\n    let claim = d.claim_where(&lineage, zone, |next| {\n        if next.from.max(first) > records {")],
}
for p,a,b in A[sys.argv[1]]:
    s=open(p).read(); assert s.count(a)==1,(sys.argv[1],s.count(a)); open(p,'w').write(s.replace(a,b))
