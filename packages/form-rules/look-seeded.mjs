// The varied look a Soul has by itself, drawn from its id (#7620), in one plain module. The page dresses a Soul with no
// look of its own so (apps/web/src/humanoid/look-seeded.ts); the client fills in with it what an owner did not say when
// they set a look (#11487). No imports: the client carries this file byte for byte (tools/kit/pack.mjs).
// A change to a table or to the order of the draws changes how living Souls look: apps/web/test/humanoid-look-module.test.ts holds them to the page's.
//
// The tables below are those of core/humanoid@2 (packages/world-compiler/src/core-kit/humanoid2.ts), in its order; the test compares them.

const OUTFIT = ['adventurer', 'beach', 'casual-hoodie', 'farmer', 'king', 'spacesuit', 'suit', 'swat', 'woman-adventurer', 'woman-formal',
  'woman-medieval', 'woman-punk', 'woman-scifi', 'woman-soldier', 'woman-suit', 'woman-witch', 'woman-worker', 'worker'];
export const PARTS = {
  face: ['open', 'pierced', 'soft', ...OUTFIT],
  hair: ['short', 'mohawk', 'bob', 'adventurer', 'beach', 'casual-hoodie', 'king', 'suit', 'woman-adventurer', 'woman-formal', 'woman-medieval', 'woman-punk',
    'woman-scifi', 'woman-soldier', 'woman-suit', 'woman-witch', 'woman-worker', 'worker', 'bald', 'crop', 'buzz', 'receding', 'side-shave', 'pixie',
    'textured-top', 'slick-back', 'curly-top', 'halo', 'afro', 'cornrows', 'shaved', 'shag', 'mullet', 'chin-bob', 'bob-bangs', 'wavy-bob',
    'curly-shoulder', 'mid-wavy', 'long-straight', 'long-wavy', 'very-long', 'curtain', 'half-up', 'man-bun', 'top-knot', 'high-bun', 'messy-bun',
    'two-buns', 'ponytail-low', 'slick-pony', 'braids-two', 'braid', 'locs', 'short-locs', 'spiky', 'tousled', 'quiff', 'side-part'],
  top: ['shirt', 'jacket', 'tank', ...OUTFIT],
  bottom: ['jeans', 'ripped', 'slacks', ...OUTFIT],
  shoes: ['sneakers', 'boots', 'flats', ...OUTFIT],
};
export const RANGES = {height: [1.5, 2], weight: [0.8, 1.6], shoulders: [0.88, 1.15], chest: [0.88, 1.2], hips: [0.88, 1.2],
  faceWidth: [0.88, 1.12], faceLength: [0.9, 1.1], jaw: [0.85, 1.15], build: [0.88, 1.1]};
/** The other settings of a look: what each takes. With the tables above they are every setting there is. */
const PATTERNS = ['plain', 'stripes', 'checks', 'knit', 'floral', 'paisley', 'tiedye', 'camo', 'dots', 'print', 'animal'];
export const CHOICES = {preset: ['none', 'casual', 'punk', 'woman'], frame: ['masc', 'fem'], hairTexture: ['straight', 'wavy', 'curly', 'coily'],
  hairTone: ['solid', 'tips', 'roots', 'streaks', 'top'],
  hat: ['none', 'cap', 'beanie', 'sunhat', 'bucket', 'bandana', 'headband', 'helmet', 'brim', 'headwrap'],
  glasses: ['none', 'round', 'square', 'shades', 'aviator', 'bold'], bag: ['none', 'backpack', 'satchel'], pattern: PATTERNS, bottomPattern: PATTERNS,
  facialHair: ['none', 'stubble', 'mustache', 'handlebar', 'walrus', 'goatee', 'vandyke', 'soulpatch', 'chinstrap', 'muttonchops', 'beard'],
  scarf: ['none', 'scarf'], gloves: ['none', 'gloves'], mask: ['none', 'cloth'], jewellery: ['none', 'earrings', 'necklace', 'both'],
  sleeves: ['auto', 'long', 'elbow', 'short', 'none'], hem: ['auto', 'crop', 'regular', 'tunic'], legs: ['auto', 'long', 'knee', 'shorts'],
  feet: ['shoes', 'sandals', 'bare'], legFit: ['regular', 'slim', 'wide'], skirt: ['none', 'mini', 'knee', 'midi', 'maxi'], overshirt: ['none', 'open']};
export const LIMITS = {beardLength: [0, 1], headSize: [0.94, 1.08], walkSpeed: [0.9, 1.4]};
const HAIR_NAMES = ['black', 'dark-brown', 'brown', 'light-brown', 'auburn', 'ginger', 'copper', 'strawberry-blond', 'blond', 'platinum', 'grey',
  'salt-pepper', 'white', 'purple', 'pink', 'blue', 'green', 'red', 'teal'];
const CLOTH_NAMES = ['taupe', 'petrol', 'rust', 'mustard', 'purple', 'forest', 'green', 'plum', 'teal', 'khaki', 'red', 'cream', 'navy', 'olive', 'pink',
  'charcoal', 'white', 'brown', 'sky', 'terracotta', 'steel-blue', 'moss', 'lavender', 'dark-teal', 'black', 'grey', 'denim', 'orange'];
/** The colour settings, each with the names it takes beside `#rrggbb` (look.ts COLOR_NAMES has their colours). */
export const COLOURS = {
  skin: ['porcelain', 'fair', 'light', 'light-medium', 'medium', 'tan', 'brown', 'dark-brown', 'deep', 'deepest', 'rosy', 'olive', 'golden'],
  eyes: ['dark-brown', 'brown', 'hazel', 'green', 'blue', 'grey'], hair1: HAIR_NAMES, hair2: HAIR_NAMES, brows: HAIR_NAMES, beard: HAIR_NAMES,
  ...Object.fromEntries(['top1', 'top2', 'bottom1', 'shoes1', 'soles', 'accent', 'gear', 'accessory'].map(k => [k, CLOTH_NAMES]))};
/** Why the page takes no look with this setting, in words, or null: it draws nothing of a look with one wrong setting. */
export function settingRefused(k, v) {
  const has = (table) => Object.hasOwn(table, k), list = has(PARTS) ? PARTS[k] : has(CHOICES) ? CHOICES[k] : null;
  if (list) return list.includes(v) ? null : `${k} is one of ${list.join(', ')}`;
  const range = has(RANGES) ? RANGES[k] : has(LIMITS) ? LIMITS[k] : null;
  if (range) return typeof v === 'number' && v >= range[0] && v <= range[1] ? null : `${k} is a number from ${range.join(' to ')}`;
  if (!has(COLOURS)) return `${String(k).slice(0, 40)} is no setting of a look`;
  const named = typeof v === 'string' && COLOURS[k].includes(v.trim().toLowerCase().replace(/[\s_]+/g, '-'));
  return named || (typeof v === 'string' && /^#[0-9a-f]{6}$/.test(v)) ? null : `${k} is #rrggbb or one of ${COLOURS[k].join(', ')}`;
}
/** Faces with headgear of their own, never drawn; and the plain faces and hair of the first kit. */
export const HEADGEAR = new Set(['farmer', 'king', 'spacesuit', 'swat', 'worker', 'woman-medieval', 'woman-witch', 'woman-worker']);
export const PLAIN = {face: ['open', 'pierced', 'soft'], hair: ['short', 'mohawk', 'bob', 'bald']};
const ACCESSORY = '#a03a3a';
const KIT_HAIR = PARTS.hair.slice(0, PARTS.hair.indexOf('bald') + 1), RECIPE_HAIR = PARTS.hair.slice(PARTS.hair.indexOf('bald') + 1);

/** mulberry32, the page's own `rng`; and the seed of a Soul's id, its `seedOf` (look.ts; the test holds both equal). */
const rng = (seed) => {
  let a = seed >>> 0;
  return () => { a = (a + 0x6d2b79f5) >>> 0; let t = a; t = Math.imul(t ^ (t >>> 15), t | 1); t ^= t + Math.imul(t ^ (t >>> 7), t | 61); return ((t ^ (t >>> 14)) >>> 0) / 4294967296; };
};
export function seedOf(id) { let h = 2166136261; for (const b of new TextEncoder().encode(id)) { h ^= b; h = Math.imul(h, 16777619) >>> 0; } return h; }
const round = (v, step) => +(Math.round(v / step) * step).toFixed(4);

const SKIN = ['#f3d4bc', '#ebc29f', '#dcae86', '#cead86', '#c99a6e', '#b97750', '#a8683f', '#8f5b3f', '#7a4a30', '#64391f', '#4e2c1a', '#3b2216'];
const HAIR = ['#1d1714', '#2b1d14', '#3d2617', '#4f3320', '#6b4428', '#8a5a33', '#a8743f', '#c49a5f', '#ddc28e', '#8e8a85', '#cfccc6', '#7c2a14'];
const DYED = ['#7c0f1f', '#2c4f8c', '#2f6b4f', '#b04a8a', '#5b3c8c', '#d07a2a'];
const EYES = ['#31251c', '#4a3020', '#5e4a2a', '#3e5a3a', '#3f5f7a', '#5a6670'];
const CLOTH = ['#969083', '#356477', '#bd623c', '#c58a2e', '#7855a8', '#26382e', '#4e8664', '#784f75', '#307589', '#c0a554', '#a03a3a', '#e0d8c8',
  '#2d3a52', '#6e7b4c', '#d9a6a0', '#3a3a3a', '#f0eee6', '#8c6b4a', '#5f8fb0', '#b5654a', '#4b6b8a', '#9a9a52', '#c9b8d8', '#1f4f4f'];
const BOTTOMS = ['#333f47', '#26384a', '#303b43', '#45415e', '#3d4d3c', '#4b433b', '#596353', '#9e6238', '#2a2a2e', '#6b5a48', '#8a8f96', '#1f2f45'];
const SHOES = ['#7d2734', '#242424', '#3f3f3f', '#4c352d', '#2c3538', '#e0d8c8', '#8c6b4a', '#2d3a52', '#a03a3a', '#f0eee6'];
const SOLES = ['#b4b4b4', '#e8e4dc', '#242424', '#6b5a48'];
const GEAR = ['#3c5a6e', '#7d5a3a', '#4e6b3c', '#a8743f', '#3a3a3a', '#8c3a3a', '#d0c6a8', '#2d3a52', '#c58a2e', '#5b3c8c'];
const ACCENT = ['#af8749', '#c5a154', '#adb7bc', '#2a2a2a', '#8c3a3a'];
/** Share of seeded looks with a recipe hairstyle (the rest take a kit hairstyle), and the weights per frame. */
const SEEDED_RECIPE_SHARE = 0.75;
export const SEEDED_RECIPE_HAIR = {
  masc: [['crop', 3], ['buzz', 2], ['receding', 2], ['textured-top', 2.5], ['slick-back', 1.2], ['curly-top', 1.5], ['halo', 0.6], ['afro', 0.8], ['cornrows', 0.5], ['shaved', 1.2], ['side-shave', 0.3],
    ['man-bun', 0.6], ['locs', 0.4], ['short-locs', 0.4], ['mullet', 0.4], ['shag', 0.3], ['mid-wavy', 0.3], ['curly-shoulder', 0.3], ['slick-pony', 0.2], ['top-knot', 0.2], ['long-straight', 0.15],
    ['spiky', 1], ['tousled', 1.8], ['quiff', 1], ['side-part', 1.2]],
  fem: [['pixie', 2], ['crop', 0.6], ['side-shave', 0.6], ['curly-top', 0.6], ['halo', 1.2], ['afro', 0.8], ['cornrows', 0.6], ['buzz', 0.25],
    ['long-straight', 1.6], ['long-wavy', 1.6], ['mid-wavy', 1.3], ['wavy-bob', 1], ['chin-bob', 1], ['curly-shoulder', 1], ['curtain', 0.9], ['ponytail-low', 0.9], ['very-long', 0.6],
    ['shag', 0.6], ['bob-bangs', 0.6], ['half-up', 0.6], ['messy-bun', 0.6], ['high-bun', 0.5], ['braid', 0.5], ['braids-two', 0.5], ['slick-pony', 0.3], ['locs', 0.5], ['short-locs', 0.3],
    ['two-buns', 0.2], ['man-bun', 0.15], ['top-knot', 0.15], ['mullet', 0.1], ['tousled', 0.4], ['spiky', 0.15], ['quiff', 0.15], ['side-part', 0.2]],
};
/** Styles an older look's hair thins to (masc), and the styles whose look depends on a tight curl. */
const THINNING = ['receding', 'shaved', 'buzz', 'crop', 'side-part', 'slick-back'];
const CURLED = new Set(['afro', 'halo', 'curly-top', 'curly-shoulder', 'cornrows', 'locs', 'short-locs']);
/** Seeded clothes: everyday kit parts mostly, work and costume parts now and then (every value is still drawn). */
const EVERYDAY_TOP = [['shirt', 6], ['tank', 3], ['jacket', 2.5], ['casual-hoodie', 3], ['suit', 1.2], ['beach', 1.5], ['woman-formal', 1.2], ['woman-suit', 1], ['woman-punk', 1], ['adventurer', 0.6], ['woman-adventurer', 0.6], ['worker', 0.4], ['woman-worker', 0.4], ['farmer', 0.4]];
const EVERYDAY_BOTTOM = [['jeans', 6], ['slacks', 3.5], ['ripped', 1.5], ['beach', 1.5], ['casual-hoodie', 1.5], ['suit', 1.2], ['woman-formal', 1], ['woman-suit', 1], ['woman-punk', 0.8], ['adventurer', 0.6], ['woman-adventurer', 0.6], ['worker', 0.4], ['woman-worker', 0.4], ['farmer', 0.4]];
const EVERYDAY_SHOES = [['sneakers', 6], ['boots', 3], ['flats', 2.5], ['casual-hoodie', 1.5], ['suit', 1.2], ['beach', 1], ['woman-formal', 1], ['woman-suit', 0.8], ['woman-punk', 0.8], ['adventurer', 0.8], ['woman-adventurer', 0.6], ['worker', 0.5], ['woman-worker', 0.4], ['farmer', 0.4]];
const COSTUME = 0.04;
const pickW = (r, items) => { let x = r() * items.reduce((a, [, w]) => a + w, 0); for (const [v, w] of items) { if ((x -= w) < 0) return v; } return items[items.length - 1][0]; };
const pick = (r, items) => items[Math.floor(r() * items.length) % items.length];
const GREYS = ['#8e8a85', '#b5b0a8', '#cfccc6', '#6f6a64', '#5c5853', '#dcdad5'];
const lighten = (hex, k) => '#' + [1, 3, 5].map(i => Math.min(255, Math.round(parseInt(hex.slice(i, i + 2), 16) * k + 18)).toString(16).padStart(2, '0')).join('');
const darken = (hex, k) => '#' + [1, 3, 5].map(i => Math.round(parseInt(hex.slice(i, i + 2), 16) * k).toString(16).padStart(2, '0')).join('');
/** A complete, varied, plausible look from a seed (births and `body look --random`). Owner choices override;
 *  the stored params are the truth, never the seed. `frame` given: that frame, the rest drawn for it. One pass over the whole range: body (height 1.50–2.00 m by frame,
 *  weight 0.8–1.6 with the girths following it), face shape, an age that greys and thins hair, hair style, curl and
 *  tone, facial hair, everyday garments cut and layered by shape, patterns, and props. */
export function appearanceFromSeed(seed, {frame: given} = {}) {
  // seeds are mixed first (murmur3's finaliser): neighbouring seeds' first draws are otherwise correlated in mulberry32
  let h = seed >>> 0; h ^= h >>> 16; h = Math.imul(h, 0x85ebca6b); h ^= h >>> 13; h = Math.imul(h, 0xc2b2ae35); h ^= h >>> 16;
  const r = rng(h);
  const n = () => Math.sqrt(-2 * Math.log(1 - r())) * Math.cos(2 * Math.PI * r());
  const clamp = (k, v) => { const [least, most] = RANGES[k]; return Math.min(most, Math.max(least, v)); };
  const num = (k, v, step = 0.01) => round(clamp(k, v), step);
  const drawn = r() < 0.5 ? 'masc' : 'fem', frame = given ?? drawn, masc = frame === 'masc', fem = !masc;
  // body: heights by frame; weight mostly 0.88–1.15, a quarter fuller (to 1.6), a few slight; girths follow weight
  const height = num('height', masc ? 1.77 + 0.075 * n() : 1.65 + 0.07 * n());
  const fuller = r(), weight = num('weight', fuller < 0.25 ? 1.22 + 0.14 * Math.abs(n()) : fuller < 0.3 ? 0.86 + 0.03 * n() : 1.01 + 0.06 * n()), heavy = Math.max(0, weight - 1);
  const shoulders = num('shoulders', (masc ? 1.04 : 0.96) + 0.035 * n() + 0.08 * heavy);
  const chest = num('chest', (masc ? 1.02 : 1.03) + 0.035 * n() + 0.3 * heavy), hips = num('hips', (masc ? 0.98 : 1.06) + 0.035 * n() + 0.3 * heavy);
  const faceWidth = num('faceWidth', 1 + 0.03 * n() + 0.1 * heavy), faceLength = num('faceLength', 1 + 0.03 * n()), jaw = num('jaw', (masc ? 1.03 : 0.96) + 0.04 * n());
  const build = num('build', 0.97 + r() * 0.06), headSize = round(0.98 + r() * 0.04, 0.005);
  // skin and an age: about one look in five is older (grey hair, thinning on masc, more glasses)
  const skinAt = Math.floor(r() * SKIN.length) % SKIN.length, skin = SKIN[skinAt], deep = skinAt >= 7, older = r() < 0.2;
  const natural = deep && r() < 0.85 ? HAIR.slice(0, 4) : HAIR.filter(h => !GREYS.includes(h));
  const hair1 = older && r() < 0.75 ? pick(r, GREYS) : r() < 0.1 ? pick(r, DYED) : pick(r, natural);
  // hair: mostly recipe styles (with curl), the rest the kit's for the frame
  const kitFem = KIT_HAIR.filter(v => v.startsWith('woman-') && !HEADGEAR.has(v)), kitMasc = KIT_HAIR.filter(v => !v.startsWith('woman-') && !PLAIN.hair.includes(v) && v !== 'bald' && !HEADGEAR.has(v));
  const kitHair = pickW(r, fem ? [['bob', 4], ['short', 1.5], ['mohawk', 0.7], ['bald', 0.4], ...kitFem.map(v => [v, 0.8])] : [['short', 4], ['bob', 0.8], ['mohawk', 1.2], ['bald', 1.2], ...kitMasc.map(v => [v, 0.8])]);
  const recipe = r() < SEEDED_RECIPE_SHARE, thinning = masc && older && r() < 0.6;
  const style = thinning ? pick(r, THINNING) : pickW(r, (fem ? SEEDED_RECIPE_HAIR.fem : SEEDED_RECIPE_HAIR.masc).filter(([v]) => RECIPE_HAIR.includes(v)));
  const hair = recipe || thinning ? style : kitHair;
  const curl = pickW(r, deep ? [['straight', 25], ['wavy', 15], ['curly', 25], ['coily', 35]] : [['straight', 58], ['wavy', 24], ['curly', 12], ['coily', 6]]);
  const hairTexture = !RECIPE_HAIR.includes(hair) ? 'straight' : CURLED.has(hair) && curl === 'straight' ? 'curly' : curl;
  const toned = !older && r() < 0.12, hairTone = toned ? pick(r, ['tips', 'roots', 'streaks', 'top']) : 'solid';
  const hair2 = toned ? (r() < 0.5 ? lighten(hair1, 1.4) : pick(r, DYED)) : hair1;
  const face = pickW(r, fem ? [['soft', 3], ['open', 0.6], ...PARTS.face.filter(v => v.startsWith('woman-') && !HEADGEAR.has(v)).map(v => [v, 0.8])]
    : [['open', 3], ['pierced', 1.2], ...PARTS.face.filter(v => !v.startsWith('woman-') && !PLAIN.face.includes(v) && !HEADGEAR.has(v)).map(v => [v, 0.8])]);
  // facial hair (masc): about 45 % bare, 20 % stubble, 25 % beards of varied length, 10 % the other styles; its colour is
  // apart from the hair 15 % of the time (greyer or lighter), on older looks grey half the time
  const facialHair = masc ? pickW(r, [['none', 45], ['stubble', 20], ['beard', 25], ['mustache', 1.5], ['handlebar', 1], ['walrus', 1], ['goatee', 1.5], ['vandyke', 1.5], ['soulpatch', 1], ['chinstrap', 1.2], ['muttonchops', 1.3]]) : 'none';
  const beardLength = facialHair === 'beard' ? round(r() ** 1.5, 0.05) : 0.35, apart = facialHair !== 'none' && r() < (older ? 0.5 : 0.15);
  const beard = apart ? (r() < 0.6 ? pick(r, GREYS) : lighten(hair1, 1.35)) : hair1;
  // clothes: everyday parts, a few costume parts, colours from the cloth palette
  const costume = (k, pool) => r() < COSTUME ? pick(r, PARTS[k].filter(v => !pool.some(([p]) => p === v))) : pickW(r, pool);
  const top = costume('top', EVERYDAY_TOP), bottom = costume('bottom', EVERYDAY_BOTTOM), shoes = costume('shoes', EVERYDAY_SHOES);
  const top1 = pick(r, CLOTH); let top2 = pick(r, CLOTH); if (top2 === top1) top2 = CLOTH[(CLOTH.indexOf(top1) + 7) % CLOTH.length];
  const pattern = pickW(r, [['plain', 48], ['stripes', 10], ['checks', 8], ['knit', 5], ['floral', 5], ['print', 6], ['camo', 3], ['dots', 3], ['paisley', 2], ['tiedye', 2], ['animal', 1]]);
  const bottomPattern = r() < 0.1 ? pick(r, ['stripes', 'checks', 'floral', 'camo', 'dots', 'animal']) : 'plain';
  const skirt = fem ? pickW(r, [['none', 5], ['mini', 0.6], ['knee', 1], ['midi', 1], ['maxi', 0.5]]) : 'none';
  const legs = skirt !== 'none' ? 'shorts' : pickW(r, [['auto', 7], ['shorts', 1.4], ['knee', 0.5]]); // bare legs under a skirt
  const look = {preset: 'none', frame, face, hair, top, bottom, shoes,
    hat: pickW(r, [['none', 30], ['cap', 3], ['beanie', 2.5], ['sunhat', 1], ['bucket', 1.2], ['bandana', 0.8], ['headband', 0.8], ['helmet', 0.4], ['brim', 1], ['headwrap', fem ? 1.2 : 0.3]]),
    glasses: pickW(r, [['none', older ? 4 : 10], ['round', 1.2], ['square', 1.2], ['shades', 0.8], ['aviator', 0.5], ['bold', 0.8]]),
    bag: pickW(r, [['none', 6], ['backpack', 2], ['satchel', 1.5]]), pattern, bottomPattern,
    sleeves: pickW(r, [['auto', 6], ['short', 1.8], ['long', 1], ['none', 0.6], ['elbow', 0.4]]),
    hem: pickW(r, [['auto', 9], ['crop', fem ? 0.8 : 0.1], ['tunic', 0.4]]), legs,
    feet: pickW(r, legs === 'shorts' ? [['shoes', 5], ['sandals', 1.5], ['bare', 0.2]] : [['shoes', 14], ['sandals', 0.6], ['bare', 0.1]]),
    legFit: pickW(r, [['regular', 7], ['slim', 1.2], ['wide', 1]]), skirt, overshirt: r() < 0.1 ? 'open' : 'none',
    shoulders, chest, hips, weight, faceWidth, faceLength, jaw, facialHair, beardLength, beard, hairTexture, hair2, hairTone,
    scarf: 'none', gloves: 'none', mask: 'none', jewellery: pickW(r, [['none', 8], ['earrings', fem ? 1.8 : 0.5], ['necklace', 0.6], ['both', fem ? 0.4 : 0]]), accessory: ACCESSORY,
    headSize, height, build, walkSpeed: 1.35,
    skin, hair1, brows: darken(hair1, 0.8), eyes: pick(r, EYES), top1, top2, bottom1: pick(r, BOTTOMS), shoes1: pick(r, SHOES), soles: pick(r, SOLES), accent: pick(r, ACCENT), gear: pick(r, GEAR)};
  if (r() < 0.06) { look.scarf = 'scarf'; look.accessory = pick(r, CLOTH); }
  return look;
}
