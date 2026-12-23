// Trial, never merged (#10112): adds one test to this run's own checkout.
import { appendFileSync, readFileSync } from 'node:fs';
appendFileSync('v2/crates/directoryd/src/pairing/tests.rs', readFileSync(new URL('./ending.rs', import.meta.url), 'utf8'));
