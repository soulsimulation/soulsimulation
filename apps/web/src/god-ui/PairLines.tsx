// The lines of V2PairDialog.tsx, in a part of their own: most pages never have one to show.
import { clip, type WaitingPair } from './V2PairDialog.tsx';

/** #11909: the requests only their code tells whose they are, each with its code. Small, at the page's corner, on a page
 *  whose person asked for nothing; `large`, where the card comes up, on one that waits for its agent. It covers nothing
 *  either way. */
export function PairLines({ asking, large, onOpen, onClose }: { asking: readonly WaitingPair[]; large: boolean; onOpen(w: WaitingPair): void; onClose(w: WaitingPair): void }) {
  return <section className={`ap-lines${large ? ' ap-lines-large' : ''}`} data-pair-lines={large ? 'large' : 'small'} aria-label="New Souls asking on your network">
    <p className="ap-lines-ask" role="status">{large ? 'Which of these codes does your agent show you? Compare the code: others on your network are asking too.'
      : asking.every((w) => w.soul || w.former) ? 'An agent on your network asks to connect a Soul. Is it yours?' : 'An agent on your network asks to make a new Soul. Is it yours?'}</p>
    <ul>{asking.slice(0, 4).map((w) => <li key={w.code} data-pair-line={w.code}>
      <span className="ap-lines-who">{clip(w.name ?? '', w.soul || w.former ? 'A Soul' : 'A new Soul')}</span>
      <span>Does your agent show you <b>{w.code}</b>?</span>
      <button type="button" className="ap-btn" data-pair-mine={w.code} onClick={() => onOpen(w)}>It is mine</button>
      <button type="button" className="ap-lines-close" data-pair-line-close={w.code} aria-label={`Not mine: close ${w.code}`} onClick={() => onClose(w)}>×</button>
    </li>)}</ul>
  </section>;
}
