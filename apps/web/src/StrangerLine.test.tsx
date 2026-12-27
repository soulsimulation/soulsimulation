import test from 'node:test';import assert from 'node:assert/strict';import React from 'react';import {renderToStaticMarkup} from 'react-dom/server';
import {StrangerLine,StrangerLineView,awakeCount,strangerText} from './StrangerLine.tsx';
import type {Body} from './soul-state.ts';
const base={worldName:'Eden',awake:3,signedOut:true,following:false,drawn:true};
const html=(p:Partial<typeof base>={})=>renderToStaticMarkup(<StrangerLineView {...base} {...p}/>);
const body=(state:Body['state'])=>({state} as Body);

test('A1: signed out with three awake Souls: the sentence and a link to #join; signed in or not yet known: nothing',()=>{
  const out=html();
  assert.match(out,/<b>Eden<\/b> · live · 3 Souls awake, each run by its owner(&#x27;|')s own AI agent/);
  assert.match(out,/<a href="#join">Get a Soul<\/a>/);
  assert.equal(html({signedOut:false}),'');  // Shell passes auth.ready&&!auth.authed: signed in and unknown are both false
});
test('A2: nobody awake gives the second wording and the home link; one awake Soul is singular',()=>{
  const none=html({awake:0});
  assert.match(none,/<b>Eden<\/b> · nobody is awake here right now · <a href="\/">See other worlds<\/a>/);
  assert.doesNotMatch(none,/#join|· live/);
  assert.match(html({awake:1}),/live · 1 Soul awake, run by its owner(&#x27;|')s own AI agent/);
  assert.deepEqual(strangerText('Eden',2).link,{href:'#join',label:'Get a Soul'});
});
test('A3: with Follow on, nothing is rendered',()=>{assert.equal(html({following:true}),'');});
test('a world not drawn shows nothing, the name stays text, and the line waits for the card',()=>{
  assert.equal(html({drawn:false}),'');
  assert.match(html({worldName:'<i>x</i>'}),/<b>&lt;i&gt;x&lt;\/i&gt;<\/b>/);
  assert.equal(renderToStaticMarkup(<StrangerLine {...base}/>),'');  // before card-done, nothing
});
test('awakeCount: asleep and zombie do not count; idle and unknown do',()=>{
  const bodies=new Map([['a',body('asleep')],['z',body('zombie')],['i',body('idle')],['w',body('awake')]]);
  assert.equal(awakeCount(['a','z','i','w','unknown'].map(id=>({id})),bodies),3);
  assert.equal(awakeCount([],bodies),0);
});

test('awakeCount reads the state in the record of the Soul, where the new engine puts it (#11093); a newer event wins',()=>{
  const soul=(id:string,state:Body['state'],since=0)=>({id,body:{state,doing:null,since}});
  const all=[soul('a','asleep'),soul('b','asleep'),soul('c','zombie')];
  assert.equal(awakeCount(all,new Map()),0);
  assert.match(html({awake:awakeCount(all,new Map())}),/nobody is awake here right now/);
  assert.equal(awakeCount([...all,soul('d','idle'),soul('e','awake')],new Map()),2);
  assert.equal(awakeCount([soul('a','asleep',5)],new Map([['a',{state:'awake',doing:null,since:9} as Body]])),1);
});
