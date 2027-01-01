import {test} from 'node:test';import assert from 'node:assert/strict';
import {readWorldBootstrap,whyNoWorld,WorldBootstrapError} from '../src/start/world-discovery.ts';
const config=(key:string)=>Response.json({worldKey:key,worldPath:'/w/'+key,worldId:key+'-actual'});
test('world bootstrap still refuses HTML fallback and a different namespace after legacy cards retire',async()=>{
 await assert.rejects(()=>readWorldBootstrap(new Response('<!doctype html>App',{headers:{'content-type':'text/html'}}),'mars'),WorldBootstrapError);
 await assert.rejects(()=>readWorldBootstrap(config('eden'),'mars'),/does not match/);
 await assert.rejects(()=>readWorldBootstrap(new Response('',{status:404}),'eden'),/not connected/);
});
test('existing world namespaces and explicit prefixed bootstrap contracts remain supported',async()=>{
 for(const key of ['eden','mars','littlemartians'])assert.equal((await readWorldBootstrap(config(key),key)).worldId,key+'-actual');
 assert.equal((await readWorldBootstrap(Response.json({worldKey:'hamlet',worldPath:'/worlds/w/hamlet',worldId:'hamlet-actual'}),'hamlet','/worlds/w/hamlet')).worldId,'hamlet-actual');
});
test('a 404, a page in place of settings and another world\'s settings say there is no such world; an answer that failed says the server did not answer',async()=>{
 const said=(answer:Response)=>readWorldBootstrap(answer,'eden').then(()=>'opened',whyNoWorld);
 for(const answer of [new Response('',{status:404}),new Response('<!doctype html>App',{headers:{'content-type':'text/html'}}),config('mars')])assert.match(await said(answer),/^There is no world at this address/);
 for(const status of [500,502,503])assert.match(await said(new Response('',{status})),/^The server did not answer/);
 assert.match(whyNoWorld(new TypeError('Failed to fetch')),/^The server did not answer/);assert.equal(await said(config('eden')),'opened');
});
