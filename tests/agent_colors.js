// Run with: node --test tests/agent_colors.js
const {test} = require('node:test');
const assert = require('node:assert/strict');
const fs = require('node:fs');
const vm = require('node:vm');

test('local colors migrate once without replacing monitor colors', async () => {
  const source = fs.readFileSync('src/web/monitor.js', 'utf8');
  const start = source.indexOf('    const migratedAgentColors = new Set();');
  const end = source.indexOf('    const newDialog', start);
  const calls = [], writes = [];
  const context = {agentColors:{'codex:one':'#aabbcc','codex:two':'#112233'}, options:{},
    defaultAgentColors:['#c5a5f2'], snapshot:{}, validAgentColor:value => /^#[0-9a-f]{6}$/i.test(value || ''),
    localStorage:{setItem:(key, value) => writes.push([key, value])},
    emit:event => { calls.push(event); return Promise.resolve(true); }, console};
  vm.createContext(context);
  vm.runInContext(source.slice(start, end), context);
  const value = {sessions:[{id:'codex:one'}, {id:'codex:two'}], agentColors:{'codex:two':'#abcdef'}};
  context.migrateAgentColors(value);
  context.migrateAgentColors(value);
  await new Promise(resolve => setImmediate(resolve));
  assert.deepEqual(JSON.parse(JSON.stringify(calls)), [{type:'color_agent',session:'codex:one',color:'#aabbcc',only_if_unset:true}]);
  assert.equal(context.agentColors['codex:one'], undefined);
  assert.equal(context.agentColors['codex:two'], '#112233');
  assert.equal(writes.length, 1);
});

test('a failed migration can be retried on a later update', async () => {
  const source = fs.readFileSync('src/web/monitor.js', 'utf8');
  const start = source.indexOf('    const migratedAgentColors = new Set();');
  const end = source.indexOf('    const newDialog', start);
  let attempts = 0;
  const context = {agentColors:{'codex:one':'#aabbcc'}, options:{}, snapshot:{}, defaultAgentColors:['#c5a5f2'],
    validAgentColor:value => /^#[0-9a-f]{6}$/i.test(value || ''), localStorage:{setItem() {}},
    emit:() => ++attempts === 1 ? Promise.reject(new Error('offline')) : Promise.resolve(true), console:{warn() {}}};
  vm.createContext(context);
  vm.runInContext(source.slice(start, end), context);
  const value = {sessions:[{id:'codex:one'}], agentColors:{}};
  context.migrateAgentColors(value);
  await new Promise(resolve => setImmediate(resolve));
  assert.equal(context.agentColors['codex:one'], '#aabbcc');
  context.migrateAgentColors(value);
  await new Promise(resolve => setImmediate(resolve));
  assert.equal(attempts, 2);
  assert.equal(context.agentColors['codex:one'], undefined);
});
