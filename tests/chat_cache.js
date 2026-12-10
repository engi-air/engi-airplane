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

test('transcript and live identities do not duplicate either side of a conversation', () => {
  const question = 'Could that fix duplicates?';
  const answer = 'Partially. The previous fix retains recent messages.';
  const saved = [message('1:2:30:40:50', question, {role:'user'}), message('1:2:50:60:70', answer)];
  const live = [message('rollout-message:01a25a42-1c99-7262-bc9a-bb9cbd83bb0a', question, {role:'user'}),
    message('rollout-message:msg_answer', answer)];
  const source = {id:'chat', title:'Chat', status:'idle', conversation:live};
  const first = sessionModel(source, {...presentation, history:{messages:[]}});
  const tail = rememberVisibleTail(first.messages.items, [], live);
  const loaded = sessionModel(source, {...presentation, history:{messages:saved}, retainedTail:tail});
  assert.deepEqual(Array.from(loaded.messages.items, item => item.html), saved.map(item => item.html));
  const cachedSaved = rememberVisibleTail(loaded.messages.items);
  const missingPage = sessionModel(source, {...presentation, history:{messages:[]}, retainedTail:cachedSaved});
  assert.deepEqual(Array.from(missingPage.messages.items, item => item.html), saved.map(item => item.html));
});

test('alias pairing preserves separate identical user inputs and reserves exact matches', () => {
  const saved = [message('1:2:30:40:50', 'Again', {role:'user'}), message('1:2:50:60:70', 'Again', {role:'user'})];
  const live = message('rollout-message:01a25a42-1c99-7262-bc9a-bb9cbd83bb0a', 'Again', {role:'user'});
  const result = mergeVisibleTail(saved, [saved[0], live]);
  assert.equal(result.length, 2);
  assert.equal(result[0].id, saved[0].id);
  assert.equal(result[1].id, saved[1].id);
  const distinct = [message('rollout-message:msg_first', 'Again', {role:'user'}),
    message('rollout-message:msg_second', 'Again', {role:'user'})];
  assert.equal(mergeVisibleTail(distinct, distinct).length, 2);
});

test('streamed transcript content replaces the same storage position when its hash changes', () => {
  const old = message('1:2:30:40:50', 'Part');
  const updated = message('1:2:30:40:99', 'Part and the rest');
  const result = mergeVisibleTail([updated], [old]);
  assert.equal(result.length, 1);
  assert.equal(result[0].html, updated.html);
});

test('an older transcript window cannot be appended below a newer saved head', () => {
  const saved = index => message(`1:2:${index}:4:5`, `Message ${index}`);
  const newer = [saved(100), saved(110)];
  const old = [saved(10), saved(20)];
  assert.deepEqual(Array.from(mergeVisibleTail(newer, old), item => item.id), newer.map(item => item.id));
  const source = {id:'chat', status:'idle', conversation:old};
  const model = sessionModel(source, {...presentation, history:{messages:newer}});
  assert.deepEqual(Array.from(model.messages.items, item => item.id), [...old, ...newer].map(item => item.id));
});

test('unmatched older live messages stay before their next saved anchor', () => {
  const old = message('rollout-message:old', 'Older live message');
  const anchor = message('rollout-message:anchor', 'Anchor');
  const newest = message('rollout-message:newest', 'Newest');
  const history = [message('1:2:30:4:5', 'Anchor'), message('1:2:40:4:5', 'Newest')];
  const source = {id:'chat', status:'idle', conversation:[old, anchor, newest]};
  const result = sessionModel(source, {...presentation, history:{messages:history}});
  assert.deepEqual(Array.from(result.messages.items, item => item.html), [old, anchor, newest].map(item => item.html));
});

test('older cache entries stay before later saved messages when only part of the window overlaps', () => {
  const saved = index => message(`1:2:${index}:4:5`, `Message ${index}`);
  const primary = [saved(30), saved(50), saved(70)];
  const tail = [saved(30), saved(40)];
  assert.deepEqual(Array.from(mergeVisibleTail(primary, tail), item => item.id), [30,40,50,70].map(index => saved(index).id));
});

test('unrelated cached IDs without chronology cannot resurrect messages below the current head', () => {
  const current = [message('current', 'New answer')];
  const old = [message('old', 'An old answer')];
  assert.deepEqual(Array.from(mergeVisibleTail(current, old), item => item.id), ['current']);
});

test('paging backwards and switching through stale snapshots preserves a chronological newest suffix', () => {
  const saved = index => message(`1:2:${index}:4:5`, `Message ${index}`);
  let cache = [];
  for (const [from, to] of [[90,100], [85,100], [95,105], [80,105], [100,110], [105,115]]) {
    const history = Array.from({length:to-from+1}, (_, offset) => saved(from+offset));
    const displayed = mergeVisibleTail(history, cache);
    const positions = Array.from(displayed, item => Number(item.id.split(':')[2]));
    assert.deepEqual(positions, [...new Set(positions)].sort((a,b) => a-b));
    assert.equal(positions.at(-1), to);
    cache = rememberVisibleTail(displayed);
    assert.ok(cache.length <= 10);
    const stale = history.slice(0, -3);
    const duringRefresh = mergeVisibleTail(stale, cache);
    assert.equal(duringRefresh.at(-1).id, saved(to).id);
  }
});

test('multiple new live messages append in order when there is no shared saved anchor', () => {
  const old = message('1:2:10:4:5', 'Older saved');
  const recent = [message('rollout-message:one', 'New question', {role:'user',startedAt:'2026-12-09T12:00:00Z'}),
    message('rollout-message:two', 'New answer', {startedAt:'2026-12-09T12:00:01Z'})];
  const source = {id:'chat', status:'idle', conversation:recent};
  const result = sessionModel(source, {...presentation, history:{messages:[old]}});
  assert.deepEqual(Array.from(result.messages.items, item => item.html), [old, ...recent].map(item => item.html));
});

test('many overlapping storage windows always retain ascending unique positions', () => {
  const saved = index => message(`1:2:${index}:4:5`, `Message ${index}`);
  let seed = 41;
  const random = () => { seed = (seed * 1664525 + 1013904223) >>> 0; return seed / 4294967296; };
  for (let sample = 0; sample < 1000; sample++) {
    const primary = [], tail = [];
    for (let index = 0; index < 60; index++) {
      if (random() < 0.25) primary.push(saved(index));
      if (random() < 0.15) tail.push(saved(index));
    }
    const result = mergeVisibleTail(primary, tail);
    const positions = Array.from(result, item => Number(item.id.split(':')[2]));
    assert.deepEqual(positions, [...new Set(positions)].sort((a,b) => a-b));
    assert.equal(positions.at(-1), Math.max(...primary.concat(tail.slice(-10)).map(item => Number(item.id.split(':')[2]))));
  }
});

test('a later identical user message is not mistaken for an earlier transport alias', () => {
  const old = message('rollout-message:msg_old', 'Again', {role:'user',startedAt:'2026-12-09T12:00:00Z'});
  const current = message('rollout-message:01a25a42-1c99-7262-bc9a-bb9cbd83bb0a', 'Again',
    {role:'user',startedAt:'2026-12-09T12:00:30Z'});
  const source = {id:'chat', status:'idle', conversation:[current]};
  const result = sessionModel(source, {...presentation, history:{messages:[old]}});
  assert.deepEqual(Array.from(result.messages.items, item => item.id), [old.id, current.id]);
});
