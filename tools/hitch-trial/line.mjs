// One browser at a time: here the machine has one job only.
import { cpus } from 'node:os';
const nap = (ms) => new Promise((r) => setTimeout(r, ms)), spent = () => cpus().reduce((a, { times: t }) => [a[0] + t.idle, a[1] + t.idle + t.user + t.sys + t.nice + t.irq], [0, 0]);
export async function idle(ms = 4000) { const a = spent(); await nap(ms); const b = spent(); return (b[0] - a[0]) / Math.max(1, b[1] - a[1]); }
export async function take() { return { release() {} }; }
