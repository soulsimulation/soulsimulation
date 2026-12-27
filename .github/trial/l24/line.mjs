// A hosted machine has one job and one browser: nobody to wait for.
import { cpus } from 'node:os';
const spent = () => cpus().reduce((a, { times: t }) => [a[0] + t.idle, a[1] + t.idle + t.user + t.sys + t.nice + t.irq], [0, 0]);
export async function idle(ms = 4000) { const a = spent(); await new Promise((r) => setTimeout(r, ms)); const b = spent(); return (b[0] - a[0]) / Math.max(1, b[1] - a[1]); }
export const take = async () => ({ release() {} });
