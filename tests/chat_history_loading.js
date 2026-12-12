// Run with: node --test tests/chat_history_loading.js
const {test} = require('node:test');
const assert = require('node:assert/strict');
const fs = require('node:fs');
const vm = require('node:vm');
const source = fs.readFileSync('src/web/monitor.js', 'utf8');
function section(start, end) { return source.slice(source.indexOf(start), source.indexOf(end, source.indexOf(start))); }
function fixture() {
  const events = [], tasks = [];
  const context = {
    options:{observeChats:true}, destroyed:false, selectedSession:'chat', snapshot:{},
    folderGroups:new Map(),
    document:{hidden:false}, settings:{active:() => false}, product:{querySelectorAll:() => []},
    expanded:new Set(), expandedRepositoryEntries:new Set(), historyLoads:new Map(),
    historyFailures:new Set(), automaticHistoryPaused:new Set(), histories:new Set(['chat']),
    accumulating:new Set(), recentStarts:new Map(),
    queueMicrotask:callback => tasks.push(callback), emit:event => { events.push(event); return true; },
    setTimeout:() => 1, clearTimeout:() => {}, seen:() => {}, conversationStart:() => 0,
    sessionNode:() => null, readingPosition:() => null, restoreReadingPosition:() => {},
  };
  vm.createContext(context);
  vm.runInContext(section('    function historyPage(', '    function loadAtTop('), context);
  vm.runInContext(section('    let observedChats =', '    function observerVisibilityChanged('), context);
  context.setSnapshot = () => context.reportObservedChats();
  return {context, events, flush:() => { while (tasks.length) tasks.shift()(); }};
}

test('selected chat is observed before requesting older messages, even outside the list DOM', () => {
  const f = fixture();
  f.context.previousMessages({id:'chat', conversation:[], history:{messages:[{id:'one'}], exhausted:false}});
  assert.deepEqual(f.events.map(event => event.type), ['observe_chats','history']);
  assert.equal(f.events[0].selected, 'chat');
  assert.deepEqual(Array.from(f.events[0].sessions), ['chat']);
  assert.ok(f.context.historyLoads.has('chat'));
  f.flush();
  assert.equal(f.events.length, 2, 'queued observer update must not repeat or cancel the history request');
});

test('all agents of the open task are observed before requesting their history', () => {
  const f = fixture();
  f.context.folderGroups.set('chat', {members:[{id:'chat'}, {id:'sibling'}]});
  f.context.flushObservedChats();
  assert.deepEqual(Array.from(f.events[0].sessions), ['chat','sibling']);
  assert.equal(f.events[0].selected, 'chat');
});

test('a completed load with an unchanged page does not turn into a false timeout', () => {
  const f = fixture();
  const history = {messages:[{id:'one'}], exhausted:false, loading:false};
  const load = {page:f.context.historyPage({history}), finished:false};
  f.context.historyLoads.set('chat', load);
  f.context.observeHistoryLoad('chat', {...history, loading:true});
  assert.equal(load.finished, false);
  f.context.observeHistoryLoad('chat', history);
  assert.equal(load.finished, true);
});

test('an unrelated snapshot cannot prematurely complete a pending load', () => {
  const f = fixture();
  const history = {messages:[{id:'one'}], exhausted:false, loading:false};
  const load = {page:f.context.historyPage({history}), finished:false};
  f.context.historyLoads.set('chat', load);
  f.context.observeHistoryLoad('chat', history);
  assert.equal(load.finished, false);
});
