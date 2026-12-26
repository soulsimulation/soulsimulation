// The time panel is a part of its own (TimePanel.tsx and what only it reads): the first picture does not need it. It is
// fetched in a quiet moment once the world is on the screen. Opened before it is here, it shows as soon as it comes.
import { Suspense, type ComponentProps } from 'react';
import { FloatRetry, lazyPart } from './optional-part.tsx';
import { quietly } from './quietly.ts';

const load = () => import('./TimePanel.tsx').then((m) => m.TimePanel);
const Panel = lazyPart('Time', load, FloatRetry);
export const TimePanel = (props: ComponentProps<Awaited<ReturnType<typeof load>>>) => <Suspense fallback={null}><Panel {...props} /></Suspense>;
/** Fetches it ahead; one that does not come is asked for again when the panel is opened. Returns what calls it off. */
export const fetchTimePanel = () => quietly(() => void load().catch(() => {}));
