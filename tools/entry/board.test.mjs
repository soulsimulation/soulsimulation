// #8654: a face may draw a live board from a template its entry declares: whose turn it is, rows of label and number,
// a list of a link's holders. It reads only fields and links for everyone; each refusal is by name.
import test from 'node:test';
import assert from 'node:assert/strict';
import {readFileSync} from 'node:fs';
import {fileURLToPath} from 'node:url';
import * as F from './format.mjs';
import {textFacesOf} from './look.mjs';

const kind = name => JSON.parse(readFileSync(fileURLToPath(new URL(`../../content/kinds/${name}.json`, import.meta.url)), 'utf8'));
const cards = () => kind('games/card_table'), chess = () => kind('games/chess_table');
const board = e => e.looks.shape.faces[0].shows.board;
const at = 'looks.shape.faces.0.shows.board';
const refused = (entry, path, name) => {
  const errors = F.validateEntry(entry);
  assert.ok(errors.some(e => e.path === path && e.reason.startsWith(`${name}:`)), `expected ${name} at ${path}, got ${JSON.stringify(errors)}`);
};

test('#8654: the card table and the chess table each carry one board, on two faces, and pass the check', () => {
  for (const e of [cards(), chess()]) {
    assert.deepEqual(F.validateEntry(e), [], e.kind);
    assert.equal(e.looks.shape.faces.length, 2);
    assert.deepEqual(e.looks.shape.faces[1].shows, e.looks.shape.faces[0].shows, 'both sides show the same board');
    assert.deepEqual(textFacesOf(e).map(f => f.shows), ['board', 'board'], 'the page keeps a board\'s words under `board`');
  }
  // the three templates: a turn from a link of most 1, rows, a list (cards); a turn from an enum whose values name links (chess)
  assert.deepEqual(board(cards()), {turn: {link: 'turn', says: 'board_turn'}, idle: 'board_idle', rows: [{says: 'board_pile', field: 'pile'}, {says: 'board_cards', field: 'cards'}], list: {says: 'board_players', link: 'player'}});
  assert.deepEqual(board(chess()), {turn: {field: 'turn', says: 'board_turn', while: {field: 'phase', is: 'playing'}}, idle: 'board_idle'});
});

test('#8654 turn: a link that is missing, takes several or is not for everyone, an enum whose values name no links, words with no {name}', () => {
  const none = cards(); board(none).turn.link = 'dealer';
  refused(none, `${at}.turn.link`, 'kind.board-no-link');
  const many = cards(); board(many).turn.link = 'player';
  refused(many, `${at}.turn.link`, 'kind.board-turn-many');
  const hidden = cards(); hidden.links.turn.audience = {rule: 'linked', link: 'player'};
  refused(hidden, `${at}.turn.link`, 'kind.board-not-public');
  const phase = chess(); board(phase).turn.field = 'phase';
  refused(phase, `${at}.turn.field`, 'kind.board-turn-not-links');
  const side = chess(); side.links.black.audience = {rule: 'creator'};
  refused(side, `${at}.turn.field`, 'kind.board-not-public');
  const both = cards(); board(both).turn.field = 'phase';
  assert.ok(F.validateEntry(both).some(e => e.path === `${at}.turn`), 'a link and a field together are refused');
  const flat = cards(); flat.text.board_turn = 'Next player';
  refused(flat, `${at}.turn.says`, 'kind.board-turn-no-name');
  const when = chess(); board(when).turn.while.is = 'paused';
  assert.ok(F.validateEntry(when).some(e => e.path === `${at}.turn.while.is`));
});

test('#8654 rows: a field that is not for everyone is refused by name, as is one that is missing or no number', () => {
  const secret = cards(); secret.state.pile.audience = {rule: 'linked', link: 'player'};
  const errors = F.validateEntry(secret);
  const e = errors.find(x => x.path === `${at}.rows.0.field`);
  assert.ok(e && e.reason.startsWith('kind.board-not-public:') && e.reason.includes('"pile"'), JSON.stringify(errors));
  const none = cards(); board(none).rows[0].field = 'score';
  refused(none, `${at}.rows.0.field`, 'kind.board-no-field');
  const word = cards(); board(word).rows[0].field = 'phase';
  refused(word, `${at}.rows.0.field`, 'kind.board-row-not-number');
  const label = cards(); board(label).rows[0].says = 'no_such_words';
  refused(label, `${at}.rows.0.says`, 'kind.board-no-words');
  const five = cards(); board(five).rows = Array(5).fill(board(five).rows[0]);
  assert.ok(F.validateEntry(five).some(x => x.path === `${at}.rows`), 'at most four rows');
});

test('#8654 list: a link that is missing or not for everyone is refused by name; an empty board and two different boards too', () => {
  const none = cards(); board(none).list.link = 'guests';
  refused(none, `${at}.list.link`, 'kind.board-no-link');
  const hidden = cards(); hidden.links.player.audience = {rule: 'creator'};
  refused(hidden, `${at}.list.link`, 'kind.board-not-public');
  const empty = cards(); empty.looks.shape.faces.forEach(f => { f.shows = {board: {idle: 'board_idle'}}; });
  refused(empty, at, 'kind.board-empty');
  const two = cards(); two.looks.shape.faces[1].shows = {board: {rows: [{says: 'board_pile', field: 'pile'}]}};
  refused(two, 'looks.shape.faces.1.shows', 'kind.board-differs');
  const extra = cards(); board(extra).hands = {link: 'player'};
  assert.ok(F.validateEntry(extra).some(x => x.path.startsWith(at)), 'an unknown key is refused');
});
