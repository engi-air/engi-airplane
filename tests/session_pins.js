// Run with: node --test tests/session_pins.js
const {test} = require('node:test');
const assert = require('node:assert/strict');
const fs = require('node:fs');
const vm = require('node:vm');
const context = {window: {EngiViews: {}}};
for (const name of ['model', 'repository']) {
  vm.runInNewContext(fs.readFileSync(`src/web/components/${name}.js`, 'utf8'), context);
}
const {sessionPin, sessionModel, repositoryModel} = context.window.EngiViews;

test('pins order live and saved conversations together and survive resume', () => {
  const snapshot = {pinnedSessions: ['codex:saved', 'codex:live']};
  const rows = [
    {id: 'codex:other'},
    {id: 'codex:live'},
    {id: 'worktree:/repo', savedSession: {id: 'saved'}},
  ];
  const ordered = rows.sort((a, b) => sessionPin(snapshot, a).pinOrder - sessionPin(snapshot, b).pinOrder);
  assert.deepEqual(ordered.map(row => row.id), ['worktree:/repo', 'codex:live', 'codex:other']);
  assert.equal(sessionPin(snapshot, ordered[0]).pinKey, 'codex:saved');
  assert.equal(sessionPin(snapshot, {id: 'codex:saved'}).pinOrder, -512);
  assert.equal(sessionPin({pinnedSessions: []}, ordered[0]).pinned, false);
});

test('worktree fallback respects path boundaries and prefers the exact conversation', () => {
  const snapshot = {pinnedSessions: ['worktree:/repo', 'codex:one']};
  assert.equal(sessionPin(snapshot, {id: 'codex:one', fullDirectory: '/repo'}).pinKey, 'codex:one');
  assert.equal(sessionPin(snapshot, {id: 'codex:two', fullDirectory: '/repo/subdir'}).pinned, true);
  assert.equal(sessionPin(snapshot, {id: 'codex:three', fullDirectory: '/repo-other'}).pinned, false);
});

test('chat headers retain diff commands without pin buttons', () => {
  const source = {id: 'codex:one', title: 'Chat', status: 'idle', branch: 'main', conversation: []};
  const presentation = {selected: true, history: {}, conversationStart: 0, pinned: true};
  const model = sessionModel(source, presentation);
  assert.ok(!model.actions.items.some(action => action.command === 'toggle-session-pin'));
  assert.equal(model.pinned, true);
  const entry = {id: 'worktree:/repo', title: 'Repo', kind: 'worktree', directory: '/repo', worktree: {available: true}};
  const worktree = repositoryModel(entry, {...presentation, session: {...source, id: entry.id}, native: false});
  assert.ok(!worktree.actions.items.some(action => action.command === 'toggle-session-pin'));
  assert.ok(worktree.actions.items.some(action => action.command === 'local-diff'));
});
