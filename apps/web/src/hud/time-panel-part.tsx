// The time panel is a part of its own (TimePanel.tsx and what only it reads): the first picture does not need it. It is
// fetched in a quiet moment once the world is on the screen. Opened before it is here, it shows as soon as it comes, and
// the clock says meanwhile that it is on its way (`coming`). One that does not come never reloads the page by itself.
import { Suspense, useEffect, type ComponentProps } from 'react';
import { lazyPart, type FailedView } from '../start/optional-part.tsx';
import { loadAlone, quietly } from '../start/quietly.ts';

const load = () => loadAlone(() => import('./TimePanel.tsx')).then((m) => m.TimePanel);
/** A pressed panel that did not come: one line, and the page loaded anew if the viewer wants. Put away and pressed again, it is asked for again.
 *  A press outside the panel puts it away (ViewerFrame.tsx); one on this line must not. */
const Missing: FailedView = ({ name, retry }) => {
  useEffect(() => retry, []);
  return <div style={{ display: 'contents' }} onPointerDown={(e) => e.stopPropagation()}>
    <button type="button" className="part-retry part-retry-float" data-part-failed={name} onClick={() => location.reload()}>The time controls did not load · Reload the page</button></div>;
};
const Panel = lazyPart('Time', load, Missing);
type Props = ComponentProps<Awaited<ReturnType<typeof load>>> & { coming: (is: boolean) => void };
function Coming({ say }: { say: (is: boolean) => void }) { useEffect(() => { say(true); return () => say(false); }, [say]); return null; }
export const TimePanel = ({ coming, ...props }: Props) => <Suspense fallback={<Coming say={coming} />}><Panel {...props} /></Suspense>;
/** Fetches it ahead. One that does not come changes nothing: it is asked for again when the panel is opened. Returns what calls it off. */
export const fetchTimePanel = () => quietly(() => void load().catch(() => {}));
