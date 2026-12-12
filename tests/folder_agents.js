// Run with: node --test tests/folder_agents.js
const {test} = require('node:test');
const assert = require('node:assert/strict');
const fs = require('node:fs');
const vm = require('node:vm');
const context = {window:{EngiViews:{}}};
vm.runInNewContext(fs.readFileSync('src/web/components/model.js', 'utf8'), context);
const {groupFolderSessions, sessionModel} = context.window.EngiViews;
const source = (id, fullDirectory = '/projects/one', status = 'idle') => ({id, fullDirectory, title:'one', status});

function fixture() {
  const choices = new Map(), numbering = new Map();
  return (sources, selected = null) => groupFolderSessions(sources, selected, choices, numbering);
}

test('same full directory consolidates, equal folder names in different paths stay separate', () => {
  const group = fixture()([source('a'), source('b', '/projects/one/'), source('c', '/other/one')]);
  assert.equal(group.get('a'), group.get('b'));
  assert.notEqual(group.get('a'), group.get('c'));
  assert.deepEqual(Array.from(group.get('a').agents, agent => agent.label), ['Agent 1','Agent 2']);
  assert.equal(group.get('c').agents.length, 1);
  assert.equal(group.get('c').agents[0].label, 'Agent');
});

test('selecting a chip changes the representative and is remembered when leaving the chat', () => {
  const group = fixture(), sources = [source('a'), source('b')];
  assert.equal(group(sources).get('a').current, 'a');
  const selected = group(sources, 'b').get('a');
  assert.equal(selected.current, 'b');
  assert.deepEqual(Array.from(selected.agents, agent => [agent.id,agent.selected]), [['a',false],['b',true]]);
  assert.equal(group(sources).get('a').current, 'b');
  assert.equal(group([source('a')]).get('a').current, 'a');
});

test('numbers survive reordered snapshots, missing agents and newly discovered sessions', () => {
  const group = fixture();
  group([source('b'),source('c')]);
  group([source('c')]);
  const agents = group([source('a'),source('c'),source('b')]).get('a').agents;
  assert.deepEqual(Array.from(agents, agent => [agent.id,agent.label]), [['b','Agent 1'],['c','Agent 2'],['a','Agent 3']]);
});

test('resuming a saved thread preserves its number despite the worktree alias changing', () => {
  const group = fixture();
  group([{...source('worktree:one'),savedSession:{id:'thread'}}, source('codex:other')]);
  const saved = group([{...source('worktree:one'),savedSession:{id:'thread'}}, source('codex:other')]).get('worktree:one');
  const label = saved.agents.find(agent => agent.id === 'worktree:one').label;
  const resumed = group([source('codex:thread'),source('codex:other')], 'codex:thread').get('codex:thread');
  assert.equal(resumed.agents.find(agent => agent.id === 'codex:thread').label, label);
});

test('a working or waiting sibling remains visible in folder and chip statuses', () => {
  const group = fixture();
  assert.equal(group([source('a'),source('b', '/projects/one', 'working')], 'a').get('a').status, 'working');
  const waiting = group([source('a'),{...source('b'),request:{context:'question'}}], 'a').get('a');
  assert.equal(waiting.status, 'request');
  assert.equal(waiting.agents.find(agent => agent.id === 'b').status, 'request');
});

test('folder grouping does not merge conversation identities, text or drafts', () => {
  const group = fixture()([source('a'),source('b')], 'b');
  const models = ['a','b'].map(id => sessionModel({...source(id), conversation:[{id:`message:${id}`,role:'user',html:id}]},
    {selected:id === 'b', history:{}, conversationStart:0, draft:`draft:${id}`, agents:group.get(id).agents}));
  assert.deepEqual(models.map(model => model.id), ['a','b']);
  assert.deepEqual(models.map(model => model.messages.items[0].html), ['a','b']);
  assert.deepEqual(models.map(model => model.composer.value), ['draft:a','draft:b']);
});

test('named Engi agents use their names on chips while keeping stable agent order', () => {
  const group = fixture()([source('a'), {...source('b'),appId:'engi',title:'Reviewer'}], 'b').get('a');
  assert.deepEqual(Array.from(group.agents, agent => agent.label), ['Agent 1','Reviewer']);
});

test('Engi names override conversation titles and survive saved-session aliases', () => {
  const choices = new Map(), numbering = new Map(), names = {'codex:thread':'Ревьюер'};
  const saved = {...source('worktree:one'), savedSession:{id:'thread'}, title:'Provider title'};
  let groups = groupFolderSessions([saved], null, choices, numbering, names);
  assert.equal(groups.get(saved.id).agents[0].label, 'Ревьюер');
  groups = groupFolderSessions([source('codex:thread')], 'codex:thread', choices, numbering, names);
  assert.equal(groups.get('codex:thread').agents[0].label, 'Ревьюер');
  assert.equal(names['codex:thread'], 'Ревьюер');
});

test('each agent receives only its own request and cleared requests do not linger', () => {
  const {agentRequestRows} = context.window.EngiViews;
  const agents = [{id:'a'},{id:'b'}];
  const requests = [{id:'a',approval:{id:'a',request:{context:'question-a'}}},
    {id:'b',approval:{id:'b',request:{context:'question-b'}}}];
  const rows = agentRequestRows(agents, requests, null);
  assert.deepEqual(Array.from(rows, row => [row.id,row.approval.request.context]), [['a','question-a'],['b','question-b']]);
  const refreshed = agentRequestRows(rows, [{id:'a',approval:null},requests[1]], null);
  assert.equal(refreshed[0].approval, null);
  assert.equal(refreshed[1].approval.request.context, 'question-b');
  const selected = agentRequestRows(agents, requests, 'a');
  assert.equal(selected[0].approval, null, 'the current chat already displays this request');
  assert.equal(selected[1].approval.request.context, 'question-b');
  assert.equal(agents[0].approval, undefined);
});

test('request controls route to their agent even when the folder card represents another session', () => {
  const source = fs.readFileSync('src/web/monitor.js', 'utf8');
  const start = source.indexOf('    const sessionFor = node =>');
  const end = source.indexOf('    const words =', start);
  const routing = {snapshot:{sessions:[{id:'a'},{id:'b'}]}};
  vm.createContext(routing);
  vm.runInContext(source.slice(start, end) + '\nglobalThis.resolveSession = sessionFor;', routing);
  const control = {closest:selector => selector === '[data-request-session]'
    ? {dataset:{requestSession:'b'}} : {dataset:{session:'a'}}};
  assert.equal(routing.resolveSession(control).id, 'b');
  const ordinary = {closest:selector => selector === '[data-request-session]' ? null : {dataset:{session:'a'}}};
  assert.equal(routing.resolveSession(ordinary).id, 'a');
});
