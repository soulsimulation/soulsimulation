import {NavbarMenu} from './NavbarMenu.tsx';
import {FullscreenToggle} from './FullscreenToggle.tsx';
import {ConversationChoice} from '../speech/Subtitles.tsx';
import { useCallback, useEffect, useLayoutEffect, useRef, useState, useSyncExternalStore, type CSSProperties, type RefObject } from 'react';
import {ImportCredits} from './ImportCredits.tsx';
import { createPortal } from 'react-dom';
import type { ViewportInsets, WorldViewerHandle, WorldViewerState } from '../world/WorldViewer.ts';
import { EDGE_OVERLAYS, edgeInsets } from './viewer-insets.ts';
import { requestBroadcast } from '../souls/follow-soul-request.ts';
import { arrivalMark } from '../start/arrival-marks.ts';
import { earlyArrival } from '../start/early-arrival.ts';
import { arrivalFraction, heldLabel, initialPending, reasonDelayMs, statusMessages } from './viewer-arrival.ts';
import { GRAPHICS_LOST } from '../places/explore-control.ts';
import { ArrivalLag, arrivalCatching } from '../start/arrival-catching.ts';
import { ArrivalLight } from '../start/ArrivalLight.tsx';
import type { InitialWorldProgress } from '../start/InitialWorldReadiness.ts';
import { assetBytes } from '../start/asset-bytes.ts';
import { asItWasAt, momentClock } from '../world/moment-clock.ts';
import { subscribeWorldZone, worldZone } from '../world/world-zone.ts';
import { arrivalGate } from '../gen-mesh/lazy-assets.ts';
import { TouchHints } from '../touch/hints.tsx';
import { v2History } from '../v2-engine/history.ts';
import { TICK_US } from '../v2-engine/takes.ts';
import { landingNow, linkOpening, momentTick } from '../v2-engine/moment-link.ts';
import { NOT_YET_SAID, awaitedMoment } from '../v2-engine/not-yet.ts';
import { TimePanel, fetchTimePanel } from './time-panel-part.tsx';
import { quietly } from '../start/quietly.ts';
import { session } from '../start/browser-storage.ts';
import { loadScenes, scenesPiece } from '../camera/scenes-load.ts';
import { LINK_NOTES, endLinkNote, linkPlace, linkTimeVerdict, sayLinkNote } from '../places/place-link.ts';
// X3: read at module load: Shell rewrites the landing fragment to its tab (#watch) before the scene is ready.
const landingMoment = typeof location === 'undefined' ? null : momentTick(location.hash);
/** A world time later than this (2001) is a real date: a world made on the page counts from its own beginning. */
const REAL_CLOCK_US = 1e15;
const landingPlace = typeof location === 'undefined' ? null : linkPlace(location.search);

/** Edge overlays are measured against World's actual viewport, never the window. */
export function useViewerInsets(root: RefObject<HTMLDivElement | null>, visible: boolean, layout: string): ViewportInsets {
  const [insets, setInsets] = useState<ViewportInsets>({});
  useLayoutEffect(() => {
    const frame = root.current, viewport = frame?.querySelector('.world-viewport');
    if (!frame || !viewport) return;
    const overlays = [...frame.querySelectorAll<HTMLElement>(EDGE_OVERLAYS)];
    const measure = () => {
      const origin = frame.getBoundingClientRect().top;
      const hud = frame.querySelector<HTMLElement>('.world-hud');
      if (hud) {
        const bottom = `${Math.ceil(hud.getBoundingClientRect().bottom - origin)}px`;
        if (frame.style.getPropertyValue('--app-hud-bottom') !== bottom) frame.style.setProperty('--app-hud-bottom', bottom);
      }
      const camera = frame.querySelector<HTMLElement>('.viewer-camera');
      if (camera) {
        const bottom = `${Math.ceil(camera.getBoundingClientRect().bottom - origin)}px`;
        if (frame.style.getPropertyValue('--app-camera-bottom') !== bottom) frame.style.setProperty('--app-camera-bottom', bottom);
      }
      const next = frame.classList.contains('has-advanced') ? {} : edgeInsets(viewport, overlays, visible, matchMedia('(max-width: 700px)').matches);
      setInsets(old => JSON.stringify(old) === JSON.stringify(next) ? old : next);
    };
    const observer = new ResizeObserver(measure);
    observer.observe(viewport); overlays.forEach(el => observer.observe(el));
    window.addEventListener('resize', measure); measure();
    return () => { observer.disconnect(); window.removeEventListener('resize', measure); };
  }, [root, visible, layout]);
  return insets;
}
/** #8120: how long the page says that only what is near is drawn. */
const NEAR_NOTE_MS = 6_000;
/** Said once a visit: true the first time it is asked in this tab. */
const firstNote = () => { try { const kept = session(); if (kept?.getItem('souls-near-note')) return false; kept?.setItem('souls-near-note', '1'); } catch { /* no storage: once a page */ } return true; };

/** VF2 (Gene): one "your camera" (drag orbits, right-drag pans, scroll zooms to the pointer, WASD/QE/RF keys;
 * WorldRtsCamera), and a split camera control beside Live: current state / one-click switching, modes and help. */
export function ViewerFrame({ handle, state, dt, navigationOpen, onNavigationChange, worldTime, connected = true, connecting = false, worldName, followName, selectedName, slots, initial }: { handle: WorldViewerHandle | null; state: WorldViewerState | null; dt: number; navigationOpen: boolean; onNavigationChange: (open: boolean) => void; onNavigationOpen?: () => void; worldTime?: string; worldMinutes?: number | null; connected?: boolean; connecting?: boolean; worldName?: string; followName?: string | null; selectedName?: string | null; slots?: { status: HTMLElement | null; camera: HTMLElement | null }; initial?: InitialWorldProgress | null }) {
  const [cameraNote, setCameraNote] = useState('');
  const zone = useSyncExternalStore(subscribeWorldZone, worldZone, worldZone);   // #1649: a real-time world's own time zone
  const [hourOpen, setHourOpen] = useState(false), [hourComing, setHourComing] = useState(false);
  const hourButton = useRef<HTMLButtonElement>(null);
  const hourPanel = useRef<HTMLDivElement>(null);
  // like the music and camera menus: a click anywhere else, or Escape, puts the time panel away
  useEffect(() => {
    if (!hourOpen) return;
    const away = (e: PointerEvent) => { const t = e.target as Node; if (!hourPanel.current?.contains(t) && !hourButton.current?.contains(t)) setHourOpen(false); };
    const esc = (e: KeyboardEvent) => { if (e.key === 'Escape') { setHourOpen(false); hourButton.current?.focus(); } };
    document.addEventListener('pointerdown', away); document.addEventListener('keydown', esc);
    return () => { document.removeEventListener('pointerdown', away); document.removeEventListener('keydown', esc); };
  }, [hourOpen]);
  // X3: a moved world's link to a moment. Opened, the page seeks that moment once and plays from there.
  const opened = useRef(false), readAhead = useRef(false);
  // Until it lands, the arrival card stays up and the pill says Loading…: the present is never shown first. It lifts
  // anyway when the world keeps no history, or a while after a seek that found nothing, so a link never holds the page.
  const [landing, setLanding] = useState(landingMoment !== null), [seeked, setSeeked] = useState(false);
  // until then the view does not yet list what its first picture needs (moment-link.ts mayListOpening)
  useLayoutEffect(() => { linkOpening.awaitsPast = landing; return () => { linkOpening.awaitsPast = false; }; }, [landing]);
  // A link's seek does not wait for the live stream: the moment is read from the world's history, and the page's first
  // picture is then the recording's (LiveWorld's arrival takes whichever take it is given first). Opened cold on
  // soul.game, the stream starts at its last checkpoint (Eden: an hour back) and reached now 10 to 11 s in, and the
  // seek waited for that; now it leaves as soon as the view and the history are there, about 1 s in. The world's now a
  // seek is never past is then the wall clock's (moment-link.ts landingNow); a world whose clock is its own waits for
  // the stream's clock to reach the moment or now: the stream's own word, since nothing is drawn until the seek is in.
  const open = () => {
    if (opened.current || !handle) return;
    const drawn = state?.shownTick != null && !state.loading, h = v2History();
    if (landingMoment === null) { if (drawn) { opened.current = true; setLanding(false); } return; }
    // REC3: a world without a moved world's history plays its last hour; a time it does not keep, or one not yet
    // reached, opens live and says so once (place-link.ts)
    if (!h) {
      if (!drawn) return;
      opened.current = true;
      const verdict = linkTimeVerdict(landingMoment, state!.shownTick!, Date.now() * 1000, false, 3600 / dt);
      if (verdict !== 'seek') { sayLinkNote(verdict === 'future' ? LINK_NOTES.future : LINK_NOTES.noHistory); setLanding(false); return; }
      void handle.seek(landingMoment).finally(() => setSeeked(true));
      return;
    }
    // #3358: the moment's bundle is read ahead, at once, so a seek that has to wait for the stream only applies it
    if (!readAhead.current) { readAhead.current = true; void h.prepare(landingMoment, null, true).catch(() => {}); }
    const now = landingNow(drawn ? state!.shownTick : handle.streamNow?.() ?? null, landingMoment, Date.now() * 1000);
    if (now === null) return;
    opened.current = true;
    if (linkTimeVerdict(landingMoment, now, Date.now() * 1000, true, 0) === 'future') { sayLinkNote(LINK_NOTES.future); setLanding(false); return; }
    void handle.seek(landingMoment, now).finally(() => setSeeked(true));
  };
  const openNow = useRef(open); openNow.current = open;
  useEffect(() => { openNow.current(); }, [handle, state?.shownTick, state?.loading]);
  // the history is known a moment after the view is (use-v2-souls.ts sets it as the stream starts), with no render to say so
  useEffect(() => {
    if (landingMoment === null) return;
    const id = setInterval(() => { openNow.current(); if (opened.current) clearInterval(id); }, 100);
    return () => clearInterval(id);
  }, []);
  useEffect(() => {
    if (!landing) return;
    if (seeked && state?.presentation === 'history') { setLanding(false); return; }
    // #12168: a moment that is not there yet comes by itself: the world opens meanwhile and says so until then
    const coming = seeked ? awaitedMoment() : null;
    if (coming) {
      setLanding(false); sayLinkNote(NOT_YET_SAID);
      void coming.then((shown) => { endLinkNote(NOT_YET_SAID); if (shown === false) sayLinkNote(LINK_NOTES.noHistory); });
      return;
    }
    const id = setTimeout(() => { if (seeked) sayLinkNote(LINK_NOTES.noHistory); setLanding(false); }, seeked ? 2000 : 60_000);
    return () => clearTimeout(id);
  }, [landing, seeked, state?.presentation]);
  const help = useRef<HTMLDivElement>(null);
  const unavailable = !!state?.unavailableReason;
  const current = state?.shownTick != null && !state.loading && !unavailable;
  // VF1: arriving = no frame drawn yet. It gets one calm card (not warnings); a drawn view that stops being
  // current says why only once that lasts (transient gaps never flash), and the pill never says "Held".
  const reason = state?.unavailableReason ?? null;
  const blocked = !!reason && /graphics|3D|stream is not available/.test(reason);
  const drawnOnce = useRef(false);
  if (state?.shownTick != null && !state.loading) drawnOnce.current = true;
  const arriving = !blocked && (landing || !state || state.shownTick == null || (state.loading && !drawnOnce.current));
  useEffect(() => arriving ? undefined : fetchTimePanel(), [arriving]);   // the panel's own part, before anybody asks for it
  // REC3: `?place=<id>` frames that place once the world is drawn: an id or a name from Explore's list (a world with
  // its own list is searched for it). A place the world does not have, or a link's place it cannot read, opens the
  // world as usual and says so (`?at=` is framed by LiveWorld with the arrival camera).
  const placeTried = useRef(false), placeTimer = useRef<ReturnType<typeof setInterval> | undefined>(undefined);
  useEffect(() => () => clearInterval(placeTimer.current), []);
  useEffect(() => {
    if (arriving || !handle || placeTried.current || !landingPlace || 'at' in landingPlace) return;
    placeTried.current = true;
    if ('bad' in landingPlace) { sayLinkNote(landingPlace.bad); return; }
    const want = landingPlace.place, name = want.toLowerCase();
    handle.searchLocations?.(want);
    let tries = 0;
    const id = placeTimer.current = setInterval(() => {
      const hit = handle.locations?.().find((l) => l.id === want || l.id === 'context:' + want || l.label.toLowerCase() === name);
      if (hit && handle.frameLocation?.(hit.id)) { clearInterval(id); handle.searchLocations?.(''); return; }
      if (++tries >= 40) { clearInterval(id); handle.searchLocations?.(''); sayLinkNote(LINK_NOTES.unknownPlace); }
    }, 250);
  }, [arriving, handle]);
  const [settledReason, setSettledReason] = useState<string | null>(null);
  useEffect(() => {
    if (!reason || arriving) { setSettledReason(null); return; }
    const id = setTimeout(() => setSettledReason(reason), reasonDelayMs(reason, settledReason, blocked));
    return () => clearTimeout(id);
  }, [reason, arriving, blocked]); // eslint-disable-line react-hooks/exhaustive-deps -- the line shown when the reason changed
  // The card also carries the initial-assets progress (the world stays hidden until those assets are ready), so it
  // stays until they are, and steps aside when they fail: the viewer's own Retry is then the only thing to show.
  // Without such a gate (world-engine worlds) the bar follows the actual asset downloads while the card shows.
  const preparing = initialPending(initial);
  // lane PERF: a new world's card also waits for the GLBs nearest the arrival (gen-mesh/lazy-assets.ts, ≤ 30 s), so the
  // first view is the world, not bare ground filling in; old worlds never plan an eager set, so this is false there
  const assetsNear = useSyncExternalStore(arrivalGate.subscribe, arrivalGate.pending, arrivalGate.pending);
  // P7 lever D: a phone's new world drawn before the live data came: only the nearest assets still hold the card
  const early = useSyncExternalStore(earlyArrival.subscribe, earlyArrival.shown, earlyArrival.shown);
  if (early) drawnOnce.current = true;
  const others = !early && (arriving || preparing), card = (others || assetsNear) && initial?.stage !== 'failed';
  useEffect(() => { if (!others) arrivalGate.ready(); }, [others]);   // #10759: from here on the card waits for models placed later, for a short while only
  // P7d: a world already drawn before this page part came shows no light (index.html's boot light finishes that arrival).
  // #1166: the light plays once; it never returns over a world it has dissolved into.
  const [arrivalShown, setArrivalShown] = useState(() => !earlyArrival.shown());
  const lightGone = useRef(earlyArrival.shown());
  const [shot] = useState(() => /[?&]shot=/.test(location.search));
  useEffect(() => { if (card) { if (!lightGone.current) setArrivalShown(true); return; } arrivalMark('card-done'); }, [card]);
  const arrivalGone = useCallback(() => { lightGone.current = true; setArrivalShown(false); }, []);
  // The bar counts bytes (asset-bytes.ts: every asset fetch, total known up front), never files; it only moves forward
  // and is full once the world is ready. Without a byte total yet, the older measures stand in.
  const bytes = useSyncExternalStore(assetBytes.subscribe.bind(assetBytes), () => assetBytes.snapshot(), () => assetBytes.snapshot());
  // new worlds learn their total from the snapshot a moment after the first downloads start: no bar until then
  // #1266: one progress for the bar and the light: bytes, then preparation, and 100% only once the world is drawn
  const measured = !card ? (arrivalShown ? 1 : null) : arrivalFraction({ card, bytes, initial, downloads: state?.assetDownloads, arriving });
  const peak = useRef(0);  // a file fetched again after an abort restarts its count: the bar (and its MB) hold, never step back
  if (!card) peak.current = 0;
  const progress = measured === null ? null : card ? (peak.current = Math.max(peak.current, Math.min(1, measured))) : measured;
  const lost = !connected && !arriving;
  const live = current && state?.presentation === 'live' && connected;
  const status = blocked && state?.shownTick == null ? 'View unavailable'
    : arriving || state!.loading ? 'Loading…'
    : lost ? 'Reconnecting…'
    : settledReason ? heldLabel(settledReason)
    : state!.presentation === 'history' ? 'Earlier' : 'Live';
  // #892: a glide to a Soul (flyToSoul) is Follow on its way, not your camera (no "Free" flash between two Souls)
  const kind = state?.cameraMode === 'follow' || state?.flyingTo ? 'follow' : state?.cameraMode === 'manual' ? 'yours' : 'broadcast';
  // #10946: Broadcast's scenes as channels, once the world is drawn and nothing is before it; loaded in a quiet moment
  const scenesDue = kind === 'broadcast' && !arriving && !arrivalShown && !!handle, [scenes, setScenes] = useState(scenesPiece);
  useEffect(() => { if (!scenesDue || scenes) return; let here = true; const off = quietly(() => { void loadScenes().then((m) => { if (here && m) setScenes(m); }); }); return () => { here = false; off(); }; }, [scenesDue, !scenes]); // eslint-disable-line
  // Touch gestures on phones/tablets, read when the help is shown (the window may have been resized since).
  const touch = navigationOpen && (() => { try { return matchMedia('(pointer: coarse)').matches || matchMedia('(max-width: 700px)').matches; } catch { return false; } })();
  const close = () => { onNavigationChange(false); setCameraNote(''); document.querySelector<HTMLElement>('.camera-menu .navbar-menu-trigger')?.focus(); };
  // VF6 (Gene: "if you touch WASD you break out of that mode so it's intuitive"): a short cue when Follow starts,
  // and a shorter one when a move key (or ×) hands the camera back to you.
  const [followCue, setFollowCue] = useState<'' | 'follow' | 'free' | 'held'>('');
  // #1316: a pull out (zoom out, drag round) keeps the viewer's view; a cue says so once, and how to hand it back.
  const held = kind === 'follow' && !!state?.followHeld;
  const lastKind = useRef(kind), lastHeld = useRef(held);
  useEffect(() => {
    const was = lastKind.current, wasHeld = lastHeld.current; lastKind.current = kind; lastHeld.current = held;
    if (kind === was && held === wasHeld) return;
    const cue = held && !wasHeld ? 'held' : kind === was ? '' : kind === 'follow' ? 'follow' : was === 'follow' && kind === 'yours' ? 'free' : '';
    setFollowCue(cue); if (!cue) return;
    const id = setTimeout(() => setFollowCue(''), cue === 'free' ? 2500 : 5000); return () => clearTimeout(id);
  }, [kind, held]);
  const coarse = (() => { try { return matchMedia('(pointer: coarse)').matches; } catch { return false; } })();
  useEffect(() => {
    if (!navigationOpen) return;
    handle?.releaseInput?.(); help.current?.focus();
    const key = (e: KeyboardEvent) => { if (e.key === 'Escape') { e.preventDefault(); close(); } };
    addEventListener('keydown', key); return () => removeEventListener('keydown', key);
  }, [navigationOpen, handle, onNavigationChange]);
  const toBroadcast = () => { setCameraNote(''); scenesPiece()?.channels.automatic(); requestBroadcast(); handle?.setCameraMode('broadcast'); };
  const yourCamera = () => { setCameraNote(''); if (handle?.setManualNavigation) handle.setManualNavigation('orbit'); else handle?.setCameraMode('manual'); };
  // VF3 (Gene): the status and the camera chip live in the top bar (Shell's slots); nothing sits at the bottom of the screen.
  // Gene (24 Nov): the top bar holds ONE time control, the pill ("● Live", or "● Earlier · <clock of the moment shown>").
  // Everything else about time is in the panel it opens (TimePanel.tsx).
  const v2 = !!v2History(), liveAt = useRef<{ us: number; at: number } | null>(null);
  const shownTick = state?.shownTick ?? null;
  const recorded = state?.presentation === 'history';
  // a moved world's tick is world time in µs since the epoch: its clock is the real time of the moment shown
  const shownMs = v2 && shownTick != null ? shownTick * TICK_US / 1000 : null;
  const clock = shownMs !== null ? momentClock(shownMs, zone) : worldTime?.split(' · ').slice(-1)[0] ?? '';
  // the world's time now: the wall's where its clock is real, else the last live moment's, run on since
  if (shownMs !== null && !recorded && !state?.loading) liveAt.current = { us: shownMs * 1000, at: performance.now() };
  const nowUs = () => { const l = liveAt.current, wall = Date.now() * 1000; return shownMs !== null && shownMs * 1000 > REAL_CLOCK_US ? wall : l ? l.us + (performance.now() - l.at) * 1000 : (shownMs ?? 0) * 1000; };
  // #10378: the world keeps only the first minute of its oldest hours: a moment after it is shown as that minute left it
  const wasUs = recorded && shownMs !== null ? v2History()?.asItWasAt(shownMs * 1000) ?? null : null;
  const was = wasUs !== null ? asItWasAt(wasUs / 1000, shownMs!, zone) : '';
  // 27 Nov: a cold arrival's first picture is the stream's checkpoint, up to an hour back: Catching up until it is at
  // now, once (arrival-catching.ts); later lags say why through the reasons above, as before
  const drawnAt = useRef<number | null>(null), reachedNow = useRef(false), lag = useRef<ArrivalLag | null>(null);
  if (shownMs !== null && !state?.loading) drawnAt.current ??= performance.now();
  // N8: and while the picture still gains on the clock (arrival-catching.ts ArrivalLag), so Live waits for it to be at now
  const gaining = v2 && !recorded && !arriving && shownMs !== null && !reachedNow.current && (lag.current ??= new ArrivalLag()).gaining(performance.now(), Date.now() - shownMs);
  const catchingUp = v2 && !recorded && !arriving && shownMs !== null && !reachedNow.current
    && arrivalCatching(shownMs, Date.now(), performance.now() - (drawnAt.current ?? performance.now()), gaining);
  if (shownMs !== null && !arriving && !state?.loading && !catchingUp) reachedNow.current = true;
  const pillText = arriving || state?.loading || lost || settledReason ? status : catchingUp ? 'Catching up' : recorded ? was || clock ? `Earlier · ${was || clock}` : 'Earlier' : 'Live';
  // #7958: the arrival's last hops as the page's own marks (sim:catching-up, sim:live): the time to Live the release's
  // look waits for, split by tools/page/speed/time-to-live.mjs
  useEffect(() => { if (pillText === 'Catching up') arrivalMark('catching-up'); else if (pillText === 'Live' && connected) arrivalMark('live'); }, [pillText, connected]);
  // #8120: what is missing is said, once a visit, for NEAR_NOTE_MS
  const nearOnly = !arriving && !!state?.nearOnly, [nearNote, setNearNote] = useState(false);
  useEffect(() => { if (!nearOnly || !firstNote()) return; setNearNote(true); const t = setTimeout(() => setNearNote(false), NEAR_NOTE_MS); return () => clearTimeout(t); }, [nearOnly]);
  // #8082: while the stream notice shows, it is the row's one message and the pill shows nothing
  const line = statusMessages(pillText, settledReason, lost);
  const pillClass = arriving || state?.loading ? 'loading' : lost || settledReason || !current || !connected ? 'warn' : catchingUp ? 'loading' : recorded ? 'recorded' : 'ok';
  const panelPlace = (): CSSProperties => {
    const r = hourButton.current?.getBoundingClientRect(), top = r?.height ? r.bottom + 8 : 60;  // a phone's pill is hidden behind the menu
    return innerWidth <= 700 ? { top, left: 16, right: 16, width: 'auto' } : { top, left: Math.max(16, Math.min((r?.left ?? 16) - 4, innerWidth - 380)) };
  };
  const statusBlock = <div className="viewer-history" data-viewer-navigation={state?.manualNavigation ?? ''} data-viewer-input={state?.inputOwned ?? false} data-viewer-mode={state?.cameraMode ?? ''} data-viewer-presentation={state?.presentation ?? ''} data-viewer-tick={state?.shownTick ?? ''} data-viewer-selection={state?.selection.soulId ?? state?.selection.entityId ?? ''} data-viewer-ready={!!handle}>
      <div className="row viewer-status">
        {line.pill !== null && <button ref={hourButton} type="button" className="time-pill" disabled={arriving} aria-expanded={hourOpen} aria-busy={hourComing} aria-haspopup="dialog" aria-label={`${pillText}: time controls`} title="Time: go back, pause, play, share this moment" onClick={() => setHourOpen(!hourOpen)}>
          <span className={pillClass} data-viewer-status data-viewer-live={live && !catchingUp}>{line.pill}{hourComing && ' …'}</span>
        </button>}
        {hourOpen && !arriving && line.pill !== null && createPortal(<TimePanel coming={setHourComing} handle={handle} state={state} zone={zone} dt={dt} worldClock={worldTime} was={was} nowUs={nowUs} style={panelPlace()} panel={hourPanel} />, document.body)}
        {line.reason && <span role="status" className="warn viewer-reason" title={line.reason}>{line.reason}</span>}
        {/* 0.156: a context the browser never restores (a GPU runner's) left the view paused for good: one plain way out */}
        {settledReason && GRAPHICS_LOST.test(settledReason) && <button type="button" className="graphics-reload" data-graphics-reload onClick={() => location.reload()}>Graphics were reset · Reload</button>}
      </div>
      {/* #6333: the art note hangs under the pill, out of the row, so its coming and going moves nothing in the top bar */}
      {!arriving&&!!state?.assetDownloads?.pending&&<span className="asset-download-note" role="status" title="Actual asset downloads; the world stays usable while art arrives.">Art {state.assetDownloads.loaded}/{state.assetDownloads.total}</span>}
    </div>;
  // #893: phones get the camera menu as a bottom sheet; Follow appears when a Soul is selected.
  const phoneSheet = coarse || (() => { try { return matchMedia('(max-width: 700px)').matches; } catch { return false; } })();
  const followable = state?.selection.soulId ?? null;
  // #6333: the chip says the camera it will be from the first paint (disabled while arriving): a "Loading" label swapped
  // for "Broadcast" at live and moved everything after it
  // #7518: the label shares a cell with a hidden "Broadcast" (CSS content, not text), so Broadcast and Free are one width and the change moves nothing after it
  const cameraLabel=kind==='follow'?`Following ${followName??(!state?.selection.soulId&&state?.selection.entityId?'a thing':'a Soul')}`:kind==='yours'?'Free':'Broadcast';
  const cameraAction=kind==='broadcast'?'Switch to Free camera':'Return to Broadcast';
  const cameraBlock=<div className="viewer-camera-chip camera-split" data-camera={kind} data-follow-soul={kind==='follow'?state?.selection.soulId??'':undefined}>
    <button type="button" className="camera-main" disabled={!handle||arriving} aria-label={`${cameraLabel}: ${cameraAction}`} title={cameraAction} data-tooltip={cameraAction} onClick={()=>kind==='broadcast'?yourCamera():toBroadcast()}>
      <svg viewBox="0 0 20 20" aria-hidden="true"><path d="M3 6.5h3l1.4-2h5.2l1.4 2h3v9.5H3z" fill="none" stroke="currentColor" strokeWidth="1.5"/><circle cx="10" cy="11" r="3" fill="none" stroke="currentColor" strokeWidth="1.5"/></svg><span className="camera-label"><span className={kind==='follow'?'viewer-following-label':undefined}>{cameraLabel}</span></span>
    </button>
    <NavbarMenu label="Camera modes and help" className="camera-menu" sheet={phoneSheet} trigger={<span aria-hidden="true">⌄</span>}>
      {dismiss=><><button type="button" aria-pressed={kind==='broadcast'} disabled={!handle||arriving} onClick={()=>{toBroadcast();dismiss();}}>Broadcast</button>
      <button type="button" aria-pressed={kind==='yours'} disabled={!handle||arriving} onClick={()=>{yourCamera();dismiss();}}>Free</button>
      {phoneSheet&&kind!=='follow'&&followable&&state?.flyingTo!==followable&&<button type="button" disabled={!handle||arriving||state?.presentation==='history'} onClick={()=>{handle?.flyToSoul?.(followable,{chip:coarse});dismiss();}}>Follow {selectedName ?? 'this Soul'}</button>}
      {held&&followable&&<button type="button" disabled={!handle||arriving||state?.presentation==='history'} onClick={()=>{handle?.flyToSoul?.(followable,{chip:coarse});dismiss();}}>Follow {followName ?? 'this Soul'} again</button>}
      {kind==='follow'&&<button type="button" onClick={()=>{yourCamera();dismiss();}}>Stop following</button>}
      <ConversationChoice/>
      <button type="button" onClick={()=>{dismiss();onNavigationChange(true);}}>Camera controls</button><FullscreenToggle/></>}
    </NavbarMenu>
  </div>;
  return <>
    {!arriving && <TouchHints />}
    {arrivalShown && !blocked && initial?.stage !== 'failed' && <ArrivalLight title={worldName ?? ''} progress={progress} done={!card} card={card} instant={shot} onGone={arrivalGone} />}
    {followCue && !arriving && <div className="viewer-follow-hint" role="status" aria-live="polite" data-cue={followCue}>{followCue === 'held'
      ? <>Your view of <b>{followName ?? 'the Soul'}</b> stays put · <b>Follow</b> again to let the camera frame them</>
      : followCue === 'follow'
      ? coarse ? <>Following <b>{followName ?? 'a Soul'}</b> · swipe for the next Soul · tap the ground to take over</> : <>Following <b>{followName ?? 'a Soul'}</b> · drag to look around, scroll to zoom · press <kbd>W</kbd><kbd>A</kbd><kbd>S</kbd><kbd>D</kbd> to look around freely</>
      : <>Your camera · <b>Return to Broadcast</b> is top left</>}</div>}
    {nearNote && !followCue && <div className="viewer-follow-hint" role="status" data-near-only>Distant details are left out on this phone.</div>}
    {scenesDue && scenes && <scenes.SceneLine phone={phoneSheet} />}
    {navigationOpen && <div className="camera-help-scrim" onPointerDown={e => { if (e.target === e.currentTarget) close(); }}>
      <div className="camera-help" role="dialog" aria-modal="true" aria-labelledby="camera-help-title" tabIndex={-1} ref={help}>
        <button type="button" className="camera-help-close" aria-label="Close" title="Close (Esc)" onClick={close}><span aria-hidden="true">×</span></button>
        <h2 id="camera-help-title">Camera</h2>
        <p><b>Broadcast</b> directs itself, cutting between Souls and whatever is happening. Any drag, scroll or move key gives you the camera; <b>the camera button</b> (top left, beside Live) returns it.</p>
        {touch ? <><h3>Touch</h3><ul className="camera-keys"><li><span>Swipe sideways in Broadcast</span><span>the next scene</span></li></ul>
          <ul className="camera-keys"><li><span>Thumb, lower left</span><span>walk (hold still first to keep walking)</span></li><li><span>One finger</span><span>look around in place</span></li><li><span>Pinch</span><span>glide toward or away</span></li><li><span>Two fingers up · down</span><span>rise · lower</span></li><li><span>Double-tap</span><span>go there, or into the building</span></li><li><span>Tap a Soul or its name plate</span><span>follow it</span></li><li><span>Swipe sideways while following</span><span>the next Soul</span></li><li><span>Tap the ground while following</span><span>your camera, there</span></li></ul></> : <><h3>Mouse</h3>
          <ul className="camera-keys"><li><span>Drag</span><span>turn around what you press</span></li><li><span>Right-drag</span><span>look around in place</span></li><li><span>Scroll</span><span>zoom toward the pointer</span></li><li><span>Double-click</span><span>go there, or into the building</span></li><li><span>Click a name plate</span><span>meet that Soul</span></li></ul>
          <h3>Keyboard</h3>
          <ul className="camera-keys"><li><span><kbd>W</kbd><kbd>A</kbd><kbd>S</kbd><kbd>D</kbd></span><span>forward · back · sideways, staying level</span></li><li><span>← → in Broadcast</span><span>the scene before · the next scene</span></li><li><span>← → · ↑ ↓</span><span>turn · look up and down</span></li><li><span><kbd>Q</kbd><kbd>E</kbd></span><span>lower · raise</span></li><li><span><kbd>R</kbd><kbd>F</kbd></span><span>raise · lower, too</span></li><li><span><kbd>Shift</kbd></span><span>faster</span></li><li><span><kbd>Alt</kbd></span><span>slow precision movement</span></li></ul></>}
        <p className="camera-help-follow"><b>Follow</b> a Soul from its card{touch ? ' (or tap it)' : ''}: the camera stays on it. Drag orbits around it, scroll zooms{touch ? ', pinch zooms' : ''}. {touch ? 'Tap the ground or choose Free to stop following' : 'Right-drag, a navigation key, or Free stops following'}, right where you are.</p>
        <div className="camera-help-actions">
          <button type="button" disabled={kind === 'broadcast' || !handle} onClick={() => { toBroadcast(); close(); }}>Back to broadcast</button>
          <button type="button" disabled={kind === 'broadcast' || !current || !handle?.resetView} onClick={() => setCameraNote(handle?.resetView?.() ? '' : 'The current view could not be reset.')}>Reset view</button>
        </div>
        {cameraNote && <p role="status">{cameraNote}</p>}
        <ImportCredits />
      </div>
    </div>}
    {slots ? <>{slots.status && createPortal(statusBlock, slots.status)}{slots.camera && createPortal(cameraBlock, slots.camera)}</>
      : <div className="viewer-bottom">{statusBlock}{cameraBlock}</div>}
  </>;
}
