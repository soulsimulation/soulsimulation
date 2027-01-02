import { test } from 'node:test';
import assert from 'node:assert/strict';
import { renderToStaticMarkup } from 'react-dom/server';
import { joinPrompt } from '../start/join-prompt.ts';
import { OnAirLines, localTime, minuteLeft } from './OnAirLines.tsx';

test('a stream says that it is live, when, and how one joins the world it shows; nothing in it can be pressed', () => {
  const at = Date.UTC(2027, 0, 1, 23, 45, 59, 400);
  assert.equal(localTime(at, 'America/Los_Angeles'), '3:45 PM PST'); assert.equal(minuteLeft(at), 600, 'then the next minute');
  assert.equal(joinPrompt('Eden'), 'Go to soul.game and create a Soul in the world Eden');
  const html = renderToStaticMarkup(<OnAirLines world="Pond village" live/>);
  assert.match(html, /<b>Live<\/b> \d+:\d\d [AP]M/); assert.match(html, /To join this world with your agent, prompt this:/);
  assert.match(html, /on-air-prompt">Go to soul\.game and create a Soul in the world Pond village</); assert.doesNotMatch(html, /<(a|button)\b/);
  assert.doesNotMatch(renderToStaticMarkup(<OnAirLines world="Eden" live={false}/>), /Live/, 'a picture of the past is not live');
});
