// Run with: node --test tests/merged_agent_messages.js
const {test} = require('node:test');
const assert = require('node:assert/strict');
const fs = require('node:fs');
const vm = require('node:vm');
const context = {window:{EngiViews:{}}};
vm.runInNewContext(fs.readFileSync('src/web/components/model.js', 'utf8'), context);
const {mergeAgentMessages} = context.window.EngiViews;

test('merges by time without confusing identical IDs from different agents', () => {
  const result = mergeAgentMessages([
    {id:'a', label:'Agent 1', messages:[{id:'same', startedAt:'2026-01-01T10:00:00Z'}, {id:'later', startedAt:'2026-01-01T10:02:00Z'}]},
    {id:'b', label:'Agent 2', messages:[{id:'same', startedAt:'2026-01-01T10:01:00Z'}]},
  ]);
  assert.deepEqual(Array.from(result, item => item.agentId), ['a','b','a']);
  assert.notEqual(result[0]._key, result[1]._key);
  assert.equal(result[2].latest, true);
});

test('interleaves saved histories using projected timestamps', () => {
  const {sessionModel} = context.window.EngiViews;
  const stream = (id, times) => {
    const history = {messages:times.map((time, index) => ({id:`${id}${index}`,role:'agent',html:id,startedAt:`2026-01-01T10:0${time}:00Z`}))};
    const model = sessionModel({id,title:id,status:'idle',conversation:[]},
      {selected:true,history,historyVisible:true,fileHistoryVisible:true,conversationStart:0,contexts:[],counts:{}});
    return {id,label:id,messages:model.messages.items};
  };
  assert.deepEqual(Array.from(mergeAgentMessages([stream('a',[0,2]),stream('b',[1,3])]), item => item.id), ['a0','b0','a1','b1']);
});

test('keeps the original order of each agent even with missing or inconsistent times', () => {
  const result = mergeAgentMessages([
    {id:'a', messages:[{id:'first'}, {id:'second', startedAt:'2026-01-01T10:00:00Z'}]},
    {id:'b', messages:[{id:'third', startedAt:'2026-01-01T09:00:00Z'}]},
  ]);
  assert.deepEqual(Array.from(result.filter(item => item.agentId === 'a'), item => item.id), ['first','second']);
});

test('shows the recipient once for consecutive user messages to the same agent', () => {
  const at = minute => `2026-01-01T10:0${minute}:00Z`;
  const result = mergeAgentMessages([
    {id:'a', label:'Agent 1', messages:[{id:'a1',role:'user',startedAt:at(0)}, {id:'a2',role:'user',startedAt:at(1)},
      {id:'a3',role:'agent',startedAt:at(2)}, {id:'a4',role:'user',startedAt:at(3)}, {id:'a5',role:'user',startedAt:at(5)}]},
    {id:'b', label:'Agent 2', messages:[{id:'b1',role:'user',startedAt:at(4)}, {id:'b2',role:'user',startedAt:at(6)}]},
  ]);
  assert.deepEqual(Array.from(result, item => [item.id,item.showAgentLabel]),
    [['a1',true],['a2',false],['a3',true],['a4',true],['b1',true],['a5',true],['b2',true]]);
});
