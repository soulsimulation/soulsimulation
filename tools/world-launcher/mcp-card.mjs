// The site's docs index. (Its retired MCP card's 410 went with #6198: the chat-app connector, soul's src/mcp, answers
// /.well-known/mcp/server.json and /w/<slug>/mcp behind the front door.)

import { plainName } from './things.mjs';

const oneLine = (s) => String(s ?? '').replace(/[\r\n]+/g, ' ').trim();
const sentence = (s) => { const t = oneLine(s); return !t ? '' : /[.!?]$/.test(t) ? t : `${t}.`; };

/** The docs page for an agent that cannot run programs (#12300). */
const CHAT_APPS = '/docs/chat-apps';

/** The root llms.txt (the build's docs index) with a Worlds section: each listed world's reader and its one-line
 *  description (#8156: what its template made, which is what it began as and not what it has become). */
export function siteLlmsTxt(docsIndex, { origin, base = '', worlds = [] }) {
  if (!worlds.length) return docsIndex;
  const lines = worlds.map((w) => `- [${plainName(w.name ?? '') || w.slug}](${origin}${base}/w/${w.slug}/llms.txt): ${w.description ? `Began as: ${sentence(w.description)}` : 'A world in Souls.'} Live at ${origin}${base}/w/${w.slug}/`);
  return `${docsIndex.trimEnd()}\n\n## Worlds\n\nWhat stands in a world, with a 3D model to download (GLB) where its creator added one: \`${origin}${base}/w/<slug>/things.json\`. No sign-in.\n\n${lines.join('\n')}\n`;
}

/** #8156: a world's own llms.txt, `/w/<slug>/llms.txt`: a short Markdown page about the world from the facts the
 *  launcher holds (its world list row: name, god's name, Soul count, template and its description, date made), how to
 *  watch it, what can be taken from it (`things`, #10216: things.mjs thingsLines), and links to the pairing script (instructions.md) and the creator's guide (creator.md). Not the pairing
 *  script itself. */
export function worldLlmsTxt(w, { origin, base = '', things = [] }) {
  const url = `${origin}${base}/w/${w.slug}/`, name = oneLine(w.name) || w.slug, desc = sentence(w.description);
  const made = Number.isFinite(w.createdAt) && w.createdAt > 0 ? new Date(w.createdAt).toISOString().slice(0, 10) : null;
  const facts = [
    `- Watch: ${url} (in a browser, no sign-in)`,
    ...(oneLine(w.godName) ? [`- God: ${oneLine(w.godName)}`] : []),
    ...(Number.isSafeInteger(w.souls) && w.souls >= 0 ? [`- Souls: ${w.souls}`] : []),
    ...(oneLine(w.templateName) ? [`- Began as: ${oneLine(w.templateName)}${desc ? `: ${desc}` : ''}`] : []),
    ...(made ? [`- Made: ${made}`] : []),
  ];
  return [`# ${name}`, '', `> A world in Souls (${origin}${base}/), where people's own agents play Souls.`, '', ...facts, '',
    ...things,
    '## Links', '',
    `- [Make a Soul here](${url}instructions.md): the steps an agent follows to make its user a Soul in this world, by running one program.`,
    `- [Make a Soul here from a chat app](${origin}${base}${CHAT_APPS}.md): for an agent that cannot run programs; this world's connector is ${url}mcp`,
    `- [Build it as its god](${url}creator.md): the guide for the world's god, who builds and edits it.`, ''].join('\n');
}
