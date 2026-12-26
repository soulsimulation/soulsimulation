// The time panel is a part of its own (TimePanel.tsx and what only it reads): the first picture does not need it. It is
// fetched in a quiet moment once the world is on the screen. Opened before it is here, it shows as soon as it comes.
import { Suspense, type ComponentProps } from 'react';
import { FloatRetry, lazyPart, type FailedView } from './optional-part.tsx';
import { quietly } from './quietly.ts';

const load = () => import('./TimePanel.tsx').then((m) => m.TimePanel);
/** A press outside the panel puts it away (ViewerFrame.tsx); one on its retry must not, or it would never be tried again. */
const Again: FailedView = (p) => <div style={{ display: 'contents' }} onPointerDown={(e) => e.stopPropagation()}><FloatRetry {...p} /></div>;
const Panel = lazyPart('Time', load, Again);
export const TimePanel = (props: ComponentProps<Awaited<ReturnType<typeof load>>>) => <Suspense fallback={null}><Panel {...props} /></Suspense>;
/** Fetches it ahead; one that does not come is asked for again when the panel is opened. Returns what calls it off. */
export const fetchTimePanel = () => quietly(() => void load().catch(() => {}));
