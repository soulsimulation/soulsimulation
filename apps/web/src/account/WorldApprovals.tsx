// Mounts the approval card in every world page: the Soul requests that wait at the world's directory for the signed-in
// person (god-ui/V2PairDialog.tsx). A link `#approve/<id>` is the God panel's to show (hud/GodPanel.tsx).
// A page that goes out as a stream shows none and asks for none: what waits is the owner's own, and nobody there can press it.
import { Suspense } from 'react';
import { onAir } from '../start/on-air.ts';
import { FloatRetry, lazyPart } from '../start/optional-part.tsx';
import type { AuthCtx } from '../hud/Shell.tsx';
import { v2MailboxPlace } from '../v2-engine/owner-mailbox.ts';

const V2PairApprovals = lazyPart('Approval', () => import('../god-ui/V2PairDialog.tsx').then((m) => m.V2PairApprovals), FloatRetry);

export function WorldApprovals({ auth }: { auth: AuthCtx }) {
  const place = onAir(location.search) ? null : v2MailboxPlace();
  return place && auth.authed ? <Suspense fallback={null}><V2PairApprovals place={place} /></Suspense> : null;
}
