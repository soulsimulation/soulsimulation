import { writeFileSync } from 'node:fs';
import { loadConfigFromFile, mergeConfig } from 'vite';
export default async (env) => {
  const { config } = await loadConfigFromFile(env, 'vite.config.ts');
  return mergeConfig(config, { plugins: [{ name: 'sizes', generateBundle(_, b) {
    const out = {}; for (const [f, c] of Object.entries(b)) if (c.type === 'chunk') out[f] = { bytes: c.code.length, modules: Object.fromEntries(Object.entries(c.modules).map(([m, x]) => [m.replace(/^.*?\/(work\/.*?\/)?(?=(apps|mars|packages|node_modules)\/)/, ''), x.renderedLength])) };
    writeFileSync(process.env.SIZES, JSON.stringify(out));
  } }] });
};
