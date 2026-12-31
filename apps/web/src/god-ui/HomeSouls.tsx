// #2466: the homepage's My Souls: the signed-in person's own Souls in this launcher's worlds (GET /__sim/my-souls.json,
// tools/world-launcher/my-souls.mjs), below the worlds and only when there are some. This part is what the homepage
// bundle carries: the read and the section's frame. The cards and their modal are a chunk loaded beside the read
// (HomeSoulCards.tsx), and the 3D body in the modal another (HomeSoulBody.tsx), loaded when a modal opens.
import { Suspense, useEffect, useState } from 'react';
import { lazyPart } from '../start/optional-part.tsx';
import { BASE } from '../start/base-path.ts';
import { useSession, userAuthHeaders } from '../account/auth-session.ts';
import { loadAlone } from '../start/quietly.ts';
import './home-souls.css';

/** A world a Soul lives in: `url` opens it; an archived one (#9693) has none. */
export type HomeWorld = { slug: string; name: string; url: string; archived?: undefined } | { slug: string; name: string; url: null; archived: true };
export type HomeSoul = { id: string; name: string; description: string; bornAt: number | null; photoUrl: string | null;
  body: { family: 'humanoid'; model?: string; params: Record<string, unknown> } | null; worlds: HomeWorld[] };
const loadCards = () => import('./HomeSoulCards.tsx');
const Cards = lazyPart('My Souls', () => loadCards().then((m) => m.default));   // #6356: its own boundary

/** Per viewer: how many cards the last visit showed, so the section holds its place while the list loads (no shift). */
const HELD = 'soul.home-souls';
const readHeld = () => { try { return Math.min(24, Math.max(0, Number(localStorage.getItem(HELD)) || 0)); } catch { return 0; } };
const writeHeld = (n: number) => { try { if (n) localStorage.setItem(HELD, String(n)); else localStorage.removeItem(HELD); } catch { /* private mode: the section appears when it loads */ } };
const Hold = ({ n }: { n: number }) => <div className="lh-cards hs-cards">{Array.from({ length: n }, (_, i) => <span key={i} className="lh-card hs-card hs-hold" aria-hidden="true" />)}</div>;

/** The account's Souls (my-souls/1), or null without a token: signed in but its token not given yet (Clerk still
 *  settling) asks nothing, where it used to ask unsigned and log a 401 on the home page (first day, 27 Nov); the effect
 *  asks again when the session changes. `whole` (#9875): false when some Souls could not be read, so that a list with
 *  none is not taken for having none. A 401 is one that could not be read, too: the page asks with a sign-in it holds, and
 *  the launcher answers so when its own check of that sign-in fails or takes too long (creator-auth.mjs). */
export async function readMySouls(headers: Record<string, string>, get: typeof fetch = fetch): Promise<{ souls: HomeSoul[]; whole: boolean } | null> {
  if (!headers.authorization) return null;
  try {
    const r = await get(`${BASE}/__sim/my-souls.json`, { headers });
    const d = r.ok ? await r.json() : null;
    if (Array.isArray(d?.souls)) return { souls: d.souls as HomeSoul[], whole: d.whole !== false };
  } catch { /* the site did not answer */ }
  return { souls: [], whole: false };
}

export function HomeSouls() {
  const session = useSession();
  const [souls, setSouls] = useState<HomeSoul[] | null>(null);
  const [held, setHeld] = useState(readHeld), [unread, setUnread] = useState(false), [asking, setAsking] = useState(false), [asked, setAsked] = useState(0);
  useEffect(() => {
    if (!session.authed) { setSouls(null); setUnread(false); setAsking(false); if (session.ready && session.mode !== 'none') writeHeld(0); return; }
    let live = true;
    setAsking(true);
    void loadCards();
    void (async () => {
      try {
        const headers = await userAuthHeaders(), read = await readMySouls(headers), list = read?.souls;
        if (live && read) { setSouls(read.souls); setUnread(!read.whole); if (read.whole) { writeHeld(read.souls.length); setHeld(read.souls.length); } }
        // #7598, #7620: a Soul with no kept photo gets its portrait drawn from its look (or its seeded one), shown and kept (home-portraits.ts)
        if (live && list?.some((s) => !s.photoUrl && s.bornAt === null)) void loadAlone(() => import('./home-portraits.ts')).then((k) => k.keepHomePortraits(list, k.drawWithKit,
          k.keepThroughDirectory(BASE, headers), (id, url) => { if (live) setSouls((now) => now?.map((s) => (s.id === id ? { ...s, photoUrl: url } : s)) ?? now); }));
      } catch { if (live) { setSouls((now) => now ?? []); setUnread(true); } }
      if (live) setAsking(false);
    })();
    return () => { live = false; };
  }, [session.authed, session.ready, session.label, asked]);
  // while the list loads, the cards the last visit showed hold their place (a signed-in person, or a sign-in still settling)
  const holding = souls === null && held > 0 && (session.authed || !session.ready);
  if (!holding && !souls?.length && !unread) return null;
  const places = unread ? Math.max(0, held - (souls?.length ?? 0)) : 0;   // those of the last visit that this answer lacks
  return (
    <div className="hs" role="region" aria-labelledby="hs-h" data-my-souls={souls ? souls.length : 'loading'}>
      <div className="lh-list-head"><h2 className="lh-h" id="hs-h">My Souls {souls && !unread && <span className="lh-count">{souls.length}</span>}</h2></div>
      {unread && <p className="hs-unread" role="status">{souls?.length ? 'Some of your Souls could not be read just now.' : 'Your Souls could not be read just now.'}{' '}
        <button type="button" className="lh-signin" data-my-souls-again="1" disabled={asking} onClick={() => setAsked((n) => n + 1)}>{asking ? 'Trying…' : 'Try again'}</button></p>}
      {souls ? !!souls.length && <Suspense fallback={<Hold n={souls.length} />}><Cards souls={souls} /></Suspense> : <Hold n={held} />}
      {places > 0 && <Hold n={places} />}
    </div>
  );
}
