// #11506: the kinds Build's Place offers, as tiles: a small picture over the kind's name (kind-pictures.ts draws it, off
// screen, once its tile is in view). A kind without a picture, and every kind until the pictures' code is here or where it
// does not come, is its name.
import { useEffect, useLayoutEffect, useRef, useState } from 'react';
import type { WorldModel } from '@souls/world-compiler';
import { loadAlone } from '../quietly.ts';
import type { CatalogueKind } from '../v2-engine/creator-catalogue.ts';
import type { KindPictures, Page } from './kind-pictures.ts';

const world = () => (window as unknown as { __soulsEntity?: { renderer?: Page['renderer']; layer?: { model?: WorldModel | null } } }).__soulsEntity;
/** One finger, small screen: only what is in view and a screen around it is kept. */
const small = () => typeof matchMedia === 'function' && matchMedia('(pointer: coarse)').matches;
const said = (bytes: number) => (bytes ? `${(bytes / 1e6).toFixed(1)} MB` : 'model');

const RECENT = 'souls.build.placed';
/** The kinds this creator placed last in this browser, the last first. */
export const placedLast = (): string[] => { try { const v: unknown = JSON.parse(localStorage.getItem(RECENT) ?? '[]'); return Array.isArray(v) ? v.filter((k): k is string => typeof k === 'string').slice(0, 8) : []; } catch { return []; } };
export const notePlaced = (kind: string): void => { const k = kind.split('@')[0]!; try { localStorage.setItem(RECENT, JSON.stringify([k, ...placedLast().filter((x) => x !== k)].slice(0, 8))); } catch { /* private mode: the order goes without it */ } };

export function KindTiles({ kinds, kind, more, total, q, entries, onPick }: { kinds: readonly CatalogueKind[]; kind: string; more: number; total: number; q: string; entries: readonly unknown[] | null; onPick: (kind: string) => void }) {
  const list = useRef<HTMLDivElement>(null), [pictures, setPictures] = useState<KindPictures | null>(null), [, drawn] = useState(0);
  useEffect(() => {
    let gone = false, made: KindPictures | null = null, end = () => {};
    void loadAlone(() => import('./kind-pictures.ts')).then((m) => {
      const w = world(); if (gone || !w?.renderer) return;
      made = new m.KindPictures({ renderer: w.renderer, model: () => world()?.layer?.model }, small() ? 0 : m.SPARE);
      end = made.listen(() => drawn((n) => n + 1)); setPictures(made);
      (window as unknown as { __kindPictures?: KindPictures }).__kindPictures = made; // for a check in a real browser
    }).catch(() => {});
    return () => { gone = true; end(); made?.dispose(); };
  }, []);
  useEffect(() => { if (pictures) { pictures.entries = entries; pictures.again(); } }, [pictures, entries]);
  const names = kinds.map((k) => k.kind).join();
  // another search begins at its first kinds
  useLayoutEffect(() => { list.current?.scrollTo?.(0, 0); }, [names]);
  // what is in view, and a screen around it
  useEffect(() => {
    const box = list.current; if (!pictures || !box) return;
    let turn = 0;
    const look = () => {
      turn = 0; const r = box.getBoundingClientRect(), seen: string[] = [], near: string[] = [];
      for (const el of box.querySelectorAll<HTMLElement>('[data-build-pick]')) {
        const t = el.getBoundingClientRect(), k = el.dataset.buildPick!;
        if (t.bottom > r.top && t.top < r.bottom) seen.push(k); else if (t.bottom > r.top - r.height && t.top < r.bottom + r.height) near.push(k);
      }
      pictures.want(seen, near);
    };
    const soon = () => { turn ||= requestAnimationFrame(look); };
    look(); box.addEventListener('scroll', soon, { passive: true }); addEventListener('resize', soon);
    return () => { cancelAnimationFrame(turn); box.removeEventListener('scroll', soon); removeEventListener('resize', soon); };
  }, [pictures, names]);
  return <div ref={list} className="gp-build-kinds" role="listbox" aria-label="kinds to place" data-build-kinds={total} data-build-hits={kinds.length + more}>
    {kinds.map((k) => {
      const p = pictures?.get(k.kind);
      return <button type="button" key={k.kind} role="option" aria-selected={k.kind === kind} data-build-pick={k.kind} data-picture={p?.url ? 'drawn' : undefined}
        className={'gp-btn gp-kind' + (k.kind === kind ? ' gp-armed' : '')} title={k.card || k.kind} onClick={() => onPick(k.kind)}>
        {p?.url && <img src={p.url} alt="" draggable={false} />}
        <span>{k.name}</span>{p?.bytes !== undefined && <small>{said(p.bytes)}</small>}
      </button>;
    })}
    {more > 0 && <span className="gp-dim">and {more} more: type to narrow</span>}
    {total > 0 && !kinds.length && <span className="gp-dim">No kind matches “{q}”.</span>}
  </div>;
}
