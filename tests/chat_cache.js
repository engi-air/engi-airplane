// Run with: node --test tests/chat_cache.js
const {test} = require('node:test');
const assert = require('node:assert/strict');
const fs = require('node:fs');
const vm = require('node:vm');
const context = {window:{EngiViews:{}}};
vm.runInNewContext(fs.readFileSync('src/web/components/model.js', 'utf8'), context);
vm.runInNewContext(fs.readFileSync('src/web/components/repository.js', 'utf8'), context);
const {compactChatCache, sessionModel} = context.window.EngiViews;

test('inactive saved and live history drops old payloads while retaining pagination', () => {
  const messages = Array.from({length:10000}, (_, index) => ({id:`m${index}`, role:'agent', html:`<p>${index}</p>`}));
  const active = {id:'codex:one', title:'Chat', status:'idle', conversation:messages,
    history:{messages, exhausted:true, loading:true, error:null}};
  const inactive = compactChatCache(active);
  assert.equal(inactive.history.messages.length, 10);
  assert.equal(inactive.conversation.length, 10);
  assert.equal(inactive.history.messages[0].id, 'm9990');
  assert.equal(inactive.history.messages.at(-1), messages.at(-1));
  assert.equal(inactive.history.exhausted, false);
  assert.equal(inactive.history.loading, false);
  assert.equal(active.history.messages.length, 10000);
  assert.equal(active.history.exhausted, true);
  assert.equal(compactChatCache(inactive), inactive);
  const card = sessionModel(inactive, {selected:false, history:inactive.history, historyVisible:true, conversationStart:0});
  assert.equal(card.messages.items.length, 1);
  assert.equal(card.messages.items[0].html, '<p>9999</p>');
});

test('small caches preserve their exhausted and loading state', () => {
  const source = {history:{messages:[{id:'one'}], exhausted:true, loading:false}};
  assert.equal(compactChatCache(source), source);
});

const {mergeVisibleTail, rememberVisibleTail} = context.window.EngiViews;
const message = (id, html = id, extra = {}) => ({id, role:'agent', html:`<p>${html}</p>`, ...extra});
const presentation = {selected:true, historyVisible:true, fileHistoryVisible:true, conversationStart:0};

test('switching away and back retains messages already displayed ahead of saved history', () => {
  const visible = ['one','two','three','four'].map(id => message(id));
  const source = {id:'chat', title:'Chat', status:'idle', conversation:[], history:{messages:visible}};
  const selected = sessionModel(source, {...presentation, history:source.history});
  const tail = rememberVisibleTail(selected.messages.items);
  const stale = {...source, history:{messages:visible.slice(0, 2)}};
  const reopened = sessionModel(stale, {...presentation, history:stale.history, retainedTail:tail});
  assert.deepEqual(Array.from(reopened.messages.items, item => item.id), ['one','two','three','four']);
  const refreshed = sessionModel(source, {...presentation, history:source.history, retainedTail:tail});
  assert.deepEqual(Array.from(refreshed.messages.items, item => item.id), ['one','two','three','four']);
});

test('new messages follow a cached suffix and stale streaming text cannot shorten it', () => {
  const tail = [message('one'), message('two', 'Complete answer', {updatedAt:'2026-12-09T12:00:02Z'})];
  const stale = [message('one'), message('two', 'Complete', {updatedAt:'2026-12-09T12:00:01Z'}), message('three')];
  const result = mergeVisibleTail(stale, tail);
  assert.deepEqual(Array.from(result, item => item.id), ['one','two','three']);
  assert.equal(result[1].html, '<p>Complete answer</p>');
  const final = mergeVisibleTail([message('one'), message('two', 'Corrected', {updatedAt:'2026-12-09T12:00:03Z'})], tail);
  assert.equal(final[1].html, '<p>Corrected</p>');
});

test('a newer non-overlapping saved head supersedes the older ten-message cache', () => {
  const saved = ordinal => message('codex-db:' + JSON.stringify({thread:'chat',item:`id${ordinal}`,ordinal}));
  const tail = rememberVisibleTail(Array.from({length:50}, (_, index) => saved(index)));
  assert.equal(tail.length, 10);
  const current = [saved(100),saved(101)];
  assert.equal(mergeVisibleTail(current, tail), current);
});

test('provider acknowledgements replace cached local echoes without duplicating them', () => {
  const local = message('monitor-input:one', 'hello', {role:'user',text:'hello',startedAt:'2026-12-09T12:00:00Z'});
  const actual = message('rollout-message:one', 'hello', {role:'user',text:'hello',startedAt:'2026-12-09T12:00:01Z'});
  const merged = mergeVisibleTail([actual], [local]);
  assert.equal(merged.length, 1);
  assert.equal(merged[0].id, actual.id);
});

test('saved inactive conversations also retain their displayed tail on reopening', () => {
  const {repositoryModel} = context.window.EngiViews;
  const messages = ['one','two','three'].map(id => message(id));
  const entry = {id:'worktree:chat', title:'Chat', directory:'/project', savedSession:{id:'chat'}};
  const props = {...presentation, session:{...entry, status:'idle', conversation:[]}};
  const first = repositoryModel(entry, {...props, history:{messages}});
  const tail = rememberVisibleTail(first.messages.items);
  const reopened = repositoryModel(entry, {...props, history:{messages:messages.slice(0, 1)}, retainedTail:tail});
  assert.deepEqual(Array.from(reopened.messages.items, item => item.id), ['one','two','three']);
});

test('equal update timestamps cannot roll back partially streamed text', () => {
  const updatedAt = '2026-12-09T12:00:00Z';
  const complete = message('one', 'Complete answer', {updatedAt});
  const tail = rememberVisibleTail([complete], [], [complete]);
  const stale = message('one', 'Complete', {updatedAt});
  const result = mergeVisibleTail([stale], tail);
  assert.equal(result[0].html, complete.html);
  const remembered = rememberVisibleTail(result, tail, [stale]);
  assert.equal(mergeVisibleTail([stale], remembered)[0].html, complete.html);
});
