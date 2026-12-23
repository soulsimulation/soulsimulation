// A labelled sheet of pictures, drawn by the browser the run already has (#9590): no image library and no font file.
import { readFileSync, writeFileSync } from 'node:fs';

export async function sheet(browser, out, cells, { columns, width, ratio }) {
  const ctx = await browser.newContext(), tab = await ctx.newPage();
  try {
    const h = Math.round(width * ratio), rows = Math.ceil(cells.length / columns);
    await tab.evaluate(([w, hh]) => { const c = document.createElement('canvas'); c.width = w; c.height = hh; const g = c.getContext('2d'); g.fillStyle = '#141414'; g.fillRect(0, 0, w, hh); g.imageSmoothingQuality = 'high'; window.S = { c, g }; }, [columns * width, rows * h]);
    for (const [i, cell] of cells.entries()) await tab.evaluate(async ({ png, label, x, y, w, h }) => {
      const im = new Image(); im.src = `data:image/png;base64,${png}`; await im.decode();
      const { g } = window.S, px = Math.max(18, Math.round(w / 42)); g.drawImage(im, x, y, w, h);
      g.font = `600 ${px}px system-ui, Helvetica, Arial, sans-serif`; g.textBaseline = 'middle';
      g.fillStyle = 'rgba(0,0,0,.78)'; g.fillRect(x, y, Math.min(w, g.measureText(label).width + px * 1.4), px * 1.9); g.fillStyle = '#fff'; g.fillText(label, x + px * 0.7, y + px, w - px);
      g.fillStyle = '#141414'; if (x) g.fillRect(x - 1, y, 2, h);
    }, { png: readFileSync(cell.file).toString('base64'), label: cell.label, x: (i % columns) * width, y: Math.floor(i / columns) * h, w: width, h });
    writeFileSync(out, Buffer.from((await tab.evaluate(() => window.S.c.toDataURL('image/png'))).split(',')[1], 'base64'));
  } finally { await ctx.close(); }
}
