// Trial only: prints v2/client/release.json as `pin.mjs pin` would write it: argv[2] main's file today, argv[3] the new release's own release.json
import { readFileSync } from 'node:fs';
const p = JSON.parse(readFileSync(process.argv[2])), r = JSON.parse(readFileSync(process.argv[3])), of = ({ version, sha256, bytes }) => ({ version, sha256, bytes });
console.log(JSON.stringify({ ...of(r), kit: { version: r.kit.version, protocol: r.kit.protocol }, minVersion: p.minVersion, supported: [of(p), ...p.supported] }, null, 2));
