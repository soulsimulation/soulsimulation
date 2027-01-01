// #6356: an optional part of the page (God Mode, sign-in, a Soul's day, a dialog, an advanced panel, a camera chunk) is
// its own chunk, and its import can reject (retry-import.ts: tried once more, then reported through client-errors.ts). A
// failed load or render stays in the part's own boundary, which shows at most a quiet retry in its place. The world
// and everything else on the page go on; only an error outside every part reaches the root (boot-boundary.tsx).
import { Component, lazy, useState, type ComponentType, type ReactNode } from 'react';
import { report, scriptName } from './client-errors.ts';
import { pageAnew } from './quietly.ts';
import { errorText, importFailure, retryImport } from './retry-import.ts';

/** What a failed part shows in its place: `retry` loads and draws it again. `again`: that was pressed once and it failed again, as on the day of a
 *  release, when its old name may be gone: then the page loaded anew brings it. */
export type FailedProps = { name: string; retry: () => void; again?: boolean };
export type FailedView = ComponentType<FailedProps>;
const press = ({ retry, again }: FailedProps) => again ? pageAnew : retry, says = ({ name, again }: FailedProps) => `${name} did not load · ${again ? 'Reload the page' : 'Try again'}`;

/** The default: one small button where the part would be. */
export function QuietRetry(p: FailedProps) {
  return <button type="button" className="part-retry" data-part-failed={p.name} onClick={press(p)}>{says(p)}</button>;
}
/** The same button kept in view at the foot of the screen, for a part with no place of its own in the page's flow (a
 *  dialog, the sign-in bridge). */
export function FloatRetry(p: FailedProps) {
  return <button type="button" className="part-retry part-retry-float" data-part-failed={p.name} onClick={press(p)}>{says(p)}</button>;
}
/** Nothing in the part's place (it has its own stand-in, such as a picture). */
export const Nothing: FailedView = () => null;

type BoundaryProps = { name: string; again?: boolean; failed?: FailedView; onRetry: () => void; children: ReactNode };
/** One part's error boundary: a failed load or render shows `failed` (default QuietRetry) instead of reaching the root. */
export class PartBoundary extends Component<BoundaryProps, { failed: boolean }> {
  override state = { failed: false };
  static getDerivedStateFromError() { return { failed: true }; }
  override componentDidCatch(e: unknown) {
    if (importFailure(e)) return;   // a failed import, reported by retryImport
    report('js', `${this.props.name}: ${errorText(e)}`, e instanceof Error ? scriptName(String(e.stack ?? '').split('\n').slice(1).join(' ')) || this.props.name : this.props.name);
  }
  override render() {
    if (!this.state.failed) return this.props.children;
    const Failed = this.props.failed ?? QuietRetry;
    return <Failed name={this.props.name} retry={this.props.onRetry} again={this.props.again} />;
  }
}

/** React.lazy for an optional part: the import is retried once (retryImport), and the part renders inside its own
 *  PartBoundary. Its retry loads the part afresh (a rejected lazy stays rejected) and remounts it. `name` is what a
 *  visitor reads in the retry ("God Mode did not load") and what the report names. Mount it under a Suspense as
 *  before; the Suspense shows while it loads, the boundary when it fails. */
export function lazyPart<P extends object>(name: string, load: () => Promise<ComponentType<P>>, failed?: FailedView): ComponentType<P> {
  const make = () => lazy(() => retryImport(name, load).then((c) => ({ default: c })));
  let Inner = make();
  function Part(props: P) {
    const [tries, setTries] = useState(0);
    const retry = () => { Inner = make(); setTries((n) => n + 1); };
    const Current = Inner;
    return <PartBoundary key={tries} name={name} again={tries > 0} failed={failed} onRetry={retry}><Current {...props} /></PartBoundary>;
  }
  Part.displayName = `Part(${name})`;
  return Part;
}
