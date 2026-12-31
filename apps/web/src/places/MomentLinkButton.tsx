import { useEffect, useLayoutEffect, useRef, useState } from 'react';
import { copyText, manualCopyHint } from '../hud/clipboard.ts';

/** The time panel's "Link to this moment" (#9874). It says Copied only when the link is on the clipboard; where the browser
 *  refuses, the link stands under the buttons, selected, to copy by hand. `link` makes it as the button is pressed. */
export function MomentLinkButton({ link }: { link: (() => string) | null }) {
  const [made, setMade] = useState<{ link: string; copied: boolean } | null>(null), field = useRef<HTMLInputElement>(null);
  useEffect(() => { if (!made?.copied) return; const t = setTimeout(() => setMade(null), 4000); return () => clearTimeout(t); }, [made]);
  useLayoutEffect(() => { if (made?.copied === false) { field.current?.focus(); field.current?.select(); } }, [made]);
  const copy = async () => { const text = link!(); setMade({ link: text, copied: await copyText(text) }); };
  return <>
    <button type="button" disabled={!link} data-moment-link={made?.link ?? ''} title="Copy a link that opens the world at this moment" onClick={() => void copy()}>{made?.copied ? 'Copied' : 'Link to this moment'}</button>
    {made?.copied === false && <label className="time-panel-by-hand"><input ref={field} aria-label="Link to this moment" value={made.link} readOnly onFocus={(e) => e.target.select()} /><span role="status">{manualCopyHint}</span></label>}
  </>;
}
