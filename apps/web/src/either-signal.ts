/** A signal that stops when either does. By hand where the browser has no `AbortSignal.any` (Safari before 17.4). */
export function eitherSignal(a: AbortSignal, b: AbortSignal): AbortSignal {
  if (typeof AbortSignal.any === 'function') return AbortSignal.any([a, b]);
  const c = new AbortController();
  for (const s of [a, b]) if (s.aborted) c.abort(s.reason); else s.addEventListener('abort', () => c.abort(s.reason), { once: true, signal: c.signal });
  return c.signal;
}
