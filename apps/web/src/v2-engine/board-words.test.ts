// #8654: a live board drawn from a recorded stream: the card table and the chess table say whose turn it is by the
// name of the holder's body, and the name changes on the next published play.
import { test } from 'node:test';
import assert from 'node:assert/strict';
import { readFileSync } from 'node:fs';
import { boardOf, boardWords } from './board-words.ts';
import { CreatorKinds, entityId } from './creator-kinds.ts';
import { followedText } from './followed-text.ts';

const read = (f: string) => JSON.parse(readFileSync(new URL(f, import.meta.url), 'utf8'));
const entry = (f: string) => read(`../../../../content/kinds/${f}.json`);
type Row = { id: string; kind: string; links?: [string, string][]; fields?: Record<number, unknown>; soul?: string; name?: string };
const steps = read('./board-words.fixture.json').steps as { label: string; rows: Row[] }[];
const Q = 1 << 30;
const bytes = (v: unknown) => new TextEncoder().encode(JSON.stringify(v));
const REV: Record<string, string> = { 'eden:card_table': '@1220aa', 'eden:chess_table': '@1220bb' };

/** The page's layer fed the recorded rows step by step; what each table's board was last told to draw. */
function played() {
  const heard = new Map<string, string | null | undefined>();
  const k = new CreatorKinds(undefined, undefined, (e, f, w) => heard.set(`${e} ${f}`, w));
  const layer = { seq: 1, model: { entities: new Map<string, { id: string }>(), defs: new Map<string, unknown>() } };
  const node = (r: Row) => ({ parent: 'root', pos: [0, 0, 0], rot: [Q, 0, 0, 0], slot: null, ...r, kind: r.kind + (REV[r.kind] ?? '@1220cc') });
  const defs = [{ id: 'root', kind: 'souls:world', parent: null, pos: [0, 0, 0], rot: [Q, 0, 0, 0], slot: null },
    ...[['card_table', 'games/card_table'], ['chess_table', 'games/chess_table']].map(([name, f]) => ({ id: `entry:eden:${name}${REV[`eden:${name}`]}`, kind: 'souls:kind', parent: 'root', pos: [0, 0, 0], rot: [Q, 0, 0, 0], slot: null, defines: `eden:${name}${REV[`eden:${name}`]}`, entry: bytes(entry(f)) }))];
  let seq = 1;
  const pass = (rows: Row[]) => { k.apply([...(seq === 1 ? defs : []), ...rows.map(node)] as Parameters<typeof k.apply>[0], []); k.next(layer, seq++); };
  const at = (label: string) => { const s = steps.find((x) => x.label === label); assert.ok(s, label); pass(s.rows); };
  const table = (kind: string) => steps[0].rows.find((r) => r.kind === kind)!.id;
  return { at, feed: pass, cards: () => heard.get(`${entityId(table('eden:card_table'))} board`), chess: () => heard.get(`${entityId(table('eden:chess_table'))} board`) };
}

test('#8654: the card table draws whose turn it is from the recorded stream, and the name changes on the next play', () => {
  const p = played();
  p.at('start');
  assert.equal(p.cards(), 'No round on\nPile: 0\nPack: 52', 'before a round: the idle words and the rows');
  p.at('cards dealt');
  assert.equal(p.cards(), 'Ada\'s turn\nPile: 0\nPack: 42\nPlayers: ▸ Ada, Basil');
  p.at('cards first play');
  assert.equal(p.cards(), 'Basil\'s turn\nPile: 1\nPack: 42\nPlayers: Ada, ▸ Basil', 'the next published play: the other name, and the pile');
  p.at('cards second play');
  assert.equal(p.cards()!.split('\n')[0], 'Ada\'s turn');
  p.at('cards left');
  assert.equal(p.cards(), 'No round on\nPile: 2\nPack: 50', 'nobody holds the turn: no name is drawn');
});

test('#8654: a body whose name has not arrived is named as the page names it, never by the idle words', () => {
  const p = played();
  const unnamed = (label: string) => steps.find((s) => s.label === label)!.rows.map((r) => (r.name === 'Ada' ? (({ name: _n, ...rest }) => rest)(r) : r));
  p.feed(unnamed('start')); p.feed(unnamed('cards dealt'));
  assert.equal(p.cards(), 'Soul 0\'s turn\nPile: 0\nPack: 42\nPlayers: ▸ Soul 0, Basil');
});

test('#8654: the chess table draws the side to move by its holder\'s name, only while a game is played', () => {
  const p = played();
  p.at('start');
  assert.equal(p.chess(), 'No game on', 'the field says white from the start, but no game is on');
  p.at('chess begun');
  assert.equal(p.chess(), 'Ada\'s turn');
  p.at('chess after white');
  assert.equal(p.chess(), 'Basil\'s turn');
  p.at('chess resigned');
  assert.equal(p.chess(), 'No game on');
});

test('#8654: a board reads nothing that is not for everyone, names nobody it cannot name, and a display may follow it', () => {
  const cards = entry('games/card_table');
  const b = boardOf(cards)!;
  assert.deepEqual(Object.keys(b).sort(), ['idle', 'list', 'rows', 'turn']);
  // the page's own guard, should an unchecked entry reach it: what is kept from some is never read
  const kept = structuredClone(cards); kept.state.pile.audience = { rule: 'linked', link: 'player' }; kept.links.turn.audience = { rule: 'creator' }; kept.links.player.audience = { rule: 'creator' };
  assert.deepEqual(boardOf(kept), { idle: 'No round on', rows: [{ label: 'Pack', field: 28, dflt: 52 }] });
  // the looks file's shape (vite.config.ts `boardFacts`): state, links and the words the board names
  const looked = { state: cards.state, links: cards.links, text: Object.fromEntries(Object.entries(cards.text).filter(([key]) => key.startsWith('board_'))), looks: { shape: cards.looks.shape } };
  assert.deepEqual(boardOf(looked), b);
  const dealt = steps.find((s) => s.label === 'cards dealt')!.rows, table = dealt.find((r) => r.kind === 'eden:card_table')!;
  const names = new Map(steps[0].rows.filter((r) => r.soul).map((r) => [r.soul!, r.name!]));
  const nameOf = (end: string) => names.get(`soul-${end.replace('.', '-')}`) ?? null;
  // a holder whose body this viewer's stream does not hold is not named; the round is on, so the idle words are not
  // drawn either: the rows alone
  assert.equal(boardWords(table, b, () => null), 'Pile: 0\nPack: 42');
  // a name is drawn as one piece of a line: no line break, no bar, no turn mark of its own, and it is no command to
  // `replace` ($& would repeat the match, $' the rest)
  const as = (name: string) => boardWords(table, b, (e) => (nameOf(e) === 'Ada' ? name : nameOf(e)))!.split('\n');
  assert.equal(as('A|da\nB')[0], 'A da B\'s turn');
  assert.equal(as('$& $\' $$ $1')[0], '$& $\' $$ $1\'s turn');
  assert.equal(as('▸ Ada')[3], 'Players: ▸ Ada, Basil', 'one mark, the board\'s');
  assert.equal(boardWords(table, b, (e) => (nameOf(e) === 'Basil' ? '▸ Basil' : nameOf(e)))!.split('\n')[3], 'Players: ▸ Ada, Basil', 'a name cannot mark itself');
  const long = as('👩‍🚀'.repeat(30))[0];
  assert.ok(long.endsWith('…\'s turn') && !/[\ud800-\udbff](?![\udc00-\udfff])/.test(long), 'cut at a whole character, with an ellipsis');
  // #9130: a display linked to the table shows field `board` of it
  const follow = { key: 'follows.board', link: 'follows', field: 'board' };
  const display = { id: 'w.9', kind: 'eden:wall_display@1', links: [['eden:follows', table.id]] as [string, string][] };
  const got = followedText(display, follow as Parameters<typeof followedText>[1], (id) => (id === table.id ? table : undefined), () => ({ board: b }), nameOf);
  assert.equal(got.words, 'Ada\'s turn\nPile: 0\nPack: 42\nPlayers: ▸ Ada, Basil');
});
