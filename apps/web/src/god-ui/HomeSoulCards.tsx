// #2466: My Souls' cards (photo, else initials, and name) and a Soul's modal: its body idling on the left
// (HomeSoulBody.tsx, loaded on open; the picture shows until it is drawn), and on the right its name, age, description
// and the worlds it lives in. A world opens at the Soul's link with the camera following it. The modal closes on Esc,
// the backdrop or the close button. Loaded beside the read by HomeSouls.tsx.
import { Suspense, useEffect, useRef, useState } from 'react';
import { Nothing, lazyPart } from '../start/optional-part.tsx';
import { BASE } from '../start/base-path.ts';
import { userAuthHeaders } from '../account/auth-session.ts';
import { retireQuestion } from '../souls/soul-retire.ts';
import { soulFragment } from '../souls/soul-link.ts';
import { grantOf, retireThroughDirectory } from './home-portraits.ts';
import type { HomeSoul } from './HomeSouls.tsx';

const loadBody = () => import('./HomeSoulBody.tsx');
const SoulBody = lazyPart('Body', () => loadBody().then((m) => m.default), Nothing);   // #6356: a failure keeps the picture

/** The world opened at its Soul link, asking the camera to follow the Soul (Shell.tsx reads `follow`). */
export function followLink(worldUrl: string, soulId: string) {
  const u = new URL(worldUrl, location.origin); u.searchParams.set('follow', '1'); u.hash = soulFragment(soulId);
  return u.pathname + u.search + u.hash;
}
/** #9693: why the Soul of an archived world is offline, in the words its owner's own agent uses too (the Soul client). */
export const archivedText = (name: string) => `This world is archived: it was taken down on purpose, and nothing is broken. ${name === 'Unnamed Soul' ? 'Your Soul' : name} is not retired, and nothing of it is lost. `
  + "It can go on there if the world is restored: ask the world's creator, or the site's operator, who can restore it.";
/** Whether every world the Soul lives in is archived: it is offline for that reason. */
export const isAway = (soul: Pick<HomeSoul, 'worlds'>) => soul.worlds.length > 0 && soul.worlds.every((w) => w.archived);
const DAY = 86_400_000;
export function bornText(bornAt: number, now = Date.now()) {
  const days = Math.max(0, Math.floor((now - bornAt) / DAY));
  const date = new Date(bornAt).toLocaleDateString(undefined, { year: 'numeric', month: 'short', day: 'numeric' });
  return `Born ${date} · ${days === 0 ? 'today' : days === 1 ? '1 day old' : `${days} days old`}`;
}

/** The Soul's photo, or its initials on a colour from its id (as SoulAvatar draws them on a world page). */
function SoulPicture({ soul }: { soul: HomeSoul }) {
  const [failed, setFailed] = useState(false);
  if (soul.photoUrl && !failed) return <img className="hs-photo" src={soul.photoUrl} alt="" width={256} height={256} loading="lazy" decoding="async" onError={() => setFailed(true)} />;
  let hash = 0; for (const c of soul.id) hash = (hash * 31 + c.charCodeAt(0)) >>> 0;
  return <span className="hs-photo hs-initials" style={{ background: `hsl(${hash % 360} 38% 46%)` }} aria-hidden="true">{soul.name.split(/\s+/).slice(0, 2).map((n) => n[0]).join('')}</span>;
}

export default function HomeSoulCards({ souls }: { souls: HomeSoul[] }) {
  const [open, setOpen] = useState<HomeSoul | null>(null);
  const [retired, setRetired] = useState<ReadonlySet<string>>(new Set());   // here, just now: the next visit lists them no more
  return <>
    <div className="lh-cards hs-cards">
      {souls.map((s) => (
        <button key={s.id} type="button" className="lh-card hs-card" data-home-soul={s.id} title={s.name} onClick={() => setOpen(s)} onPointerEnter={() => { if (s.body) void loadBody(); }}>
          <SoulPicture soul={s} />
          <span className="lh-label-over"><span className="hs-name">{s.name}</span>{isAway(s) && <span className="hs-away">{retired.has(s.id) ? 'Retired' : 'World archived'}</span>}</span>
        </button>
      ))}
    </div>
    {open && <SoulModal soul={open} onClose={() => setOpen(null)} retired={retired.has(open.id)} onRetired={() => setRetired((was) => new Set(was).add(open.id))} />}
  </>;
}

/** #9902: a Soul whose world is archived is retired here, since its world's page, where every other one is, does not
 *  open. The same question, asked once; only the owner's yes retires it, and a restored world is told of it at its start. */
function RetireAway({ name, grant, onRetired }: { name: string; grant: string; onRetired: () => void }) {
  const [asking, setAsking] = useState(false), [busy, setBusy] = useState(false), [note, setNote] = useState('');
  const go = async () => {
    if (busy) return;
    setBusy(true); setNote('');
    if (await userAuthHeaders().then((headers) => retireThroughDirectory(BASE, headers, grant)).catch(() => false)) { onRetired(); return; }
    setNote('Not retired. Try again in a moment.'); setBusy(false);
  };
  // on a phone the card scrolls: the question comes into view with its two buttons, not cut off above them
  const box = useRef<HTMLDivElement>(null);
  useEffect(() => { if (asking) box.current?.scrollIntoView?.({ block: 'nearest' }); }, [asking, note]);
  return <div ref={box} className="hs-retire" data-retire={asking ? 'asking' : 'offered'}>
    {asking ? <><p role="alert">{retireQuestion(name)}</p>
      <button type="button" disabled={busy} data-retire-yes="1" onClick={() => void go()}>Retire for good</button><button type="button" disabled={busy} onClick={() => { setNote(''); setAsking(false); }}>Keep {name}</button></>
      : <button type="button" onClick={() => setAsking(true)}>Retire {name}</button>}
    {note && <p role="status">{note}</p>}
  </div>;
}

export function SoulModal({ soul, onClose, retired = false, onRetired = () => {} }: { soul: HomeSoul; onClose: () => void; retired?: boolean; onRetired?: () => void }) {
  const grant = isAway(soul) ? grantOf(soul) : null;
  const close = useRef<HTMLButtonElement>(null), closing = useRef(onClose); closing.current = onClose;
  useEffect(() => {
    const back = document.activeElement as HTMLElement | null; close.current?.focus();
    const esc = (e: KeyboardEvent) => { if (e.key === 'Escape') closing.current(); };
    addEventListener('keydown', esc);
    return () => { removeEventListener('keydown', esc); back?.focus?.(); };
  }, []);
  const [bodyFailed, setBodyFailed] = useState(false);
  return (
    <div className="lh-backdrop hs-backdrop" onMouseDown={(e) => { if (e.target === e.currentTarget) onClose(); }}>
      <div className="hs-modal" role="dialog" aria-modal="true" aria-labelledby="hs-modal-name" data-soul-modal={soul.id}>
        <button ref={close} type="button" className="hs-close" aria-label="Close" data-soul-modal-close="1" onClick={onClose}>×</button>
        {/* the picture shows until the body is drawn over it (or instead of it: no humanoid look, no WebGL) */}
        <div className="hs-stage">
          <SoulPicture soul={soul} />
          {soul.body && !bodyFailed && <Suspense fallback={null}><SoulBody look={soul.body.params} name={soul.name} onFail={() => setBodyFailed(true)} /></Suspense>}
        </div>
        <div className="hs-details">
          <h2 id="hs-modal-name">{soul.name}</h2>
          {soul.bornAt !== null && <p className="hs-age dim">{bornText(soul.bornAt)}</p>}
          {soul.description && <p className="hs-desc">{soul.description}</p>}
          {retired ? <p className="hs-retired" role="status">{soul.name} is retired and has left for good.</p> : <><h3 className="lh-label">{soul.worlds.length === 1 ? 'World' : 'Worlds'}</h3>
          <ul className="hs-worlds">
            {soul.worlds.map((w) => (
              <li key={w.slug}>{w.archived ? <div className="hs-archived" data-archived-world={w.slug}><span>{w.name}</span><span className="hs-go">Archived</span><p>{archivedText(soul.name)}</p></div>
                : <a href={followLink(w.url, soul.id)} data-follow-world={w.slug}><span>{w.name}</span><span className="hs-go">Follow {soul.name} →</span></a>}</li>
            ))}
          </ul></>}
          {grant && !retired && <RetireAway key={soul.id} name={soul.name} grant={grant} onRetired={onRetired} />}
        </div>
      </div>
    </div>
  );
}
