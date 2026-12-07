// Run with: node --test tests/linear_panel.js
const {test} = require('node:test');
const assert = require('node:assert/strict');
const fs = require('node:fs');
const vm = require('node:vm');
function fixture(emit = async () => {}) {
  const context = {window:{EngiViews:{}}, queueMicrotask};
  for (const name of ['core', 'linear', 'right-panel']) {
    vm.runInNewContext(fs.readFileSync(`src/web/components/${name}.js`, 'utf8'), context);
  }
  context.window.EngiViews.runPanelModel = () => ({files:[]});
  const elements = new Map();
  const root = {innerHTML:'', querySelector(selector) {
    if (!elements.has(selector)) elements.set(selector, {
      value:'', innerHTML:'', textContent:'', hidden:false, events:{}, classList:{toggle(){}},
      removeAttribute(){}, addEventListener(name, fn){this.events[name] = fn;},
      replaceChildren(){this.innerHTML = '';},
    });
    return elements.get(selector);
  }};
  const update = context.window.EngiViews.createLinearPanel({icon:() => '', emit});
  return {update, root, views:context.window.EngiViews};
}
const tick = () => new Promise(resolve => setImmediate(resolve));
const model = (extra = {}) => ({session:'codex:one', source:{id:'codex:one'}, connection:{connected:true}, bindings:{}, active:true, hints:[], ...extra});

test('loads on selection and reopening but never polls on identical snapshots', async () => {
  const calls = [];
  const {update, root} = fixture(async event => calls.push(event));
  update(root, model()); await tick();
  update(root, model()); await tick();
  assert.equal(calls.length, 1);
  assert.equal(calls[0].type, 'linear_issue');
  update(root, model({active:false}));
  update(root, model()); await tick();
  assert.equal(calls.length, 2);
});

test('switching sessions during a request still loads the newly selected task', async () => {
  const calls = [], replies = [];
  const {update, root} = fixture(event => {calls.push(event); return new Promise(resolve => replies.push(resolve));});
  update(root, model()); await tick();
  update(root, model({session:'codex:two', source:{id:'codex:two'}}));
  replies.shift()(); await tick();
  assert.deepEqual(calls.map(call => call.session), ['codex:one', 'codex:two']);
  replies.shift()(); await tick();
});

test('disconnected panel does not request tasks; saved links follow resumed conversations', async () => {
  const calls = [];
  const {update, root, views} = fixture(async event => calls.push(event));
  update(root, model({connection:{connected:false}})); await tick();
  assert.equal(calls.length, 0);
  assert.match(root.querySelector('[data-linear-notice]').textContent, /Connect Linear/);
  const snapshot = {sessions:[], repositoryEntries:[{id:'worktree:/repo', savedSession:{id:'one'}}],
    linear:{connection:{connected:true}, bindings:{'codex:one':'ENG-123'}, selections:{'worktree:/repo':'ENG-123'}, issues:{'ENG-123':{loading:true}}}};
  const panel = views.rightPanelModel(snapshot, 'worktree:/repo', {tab:'linear'});
  assert.equal(panel.tabs.find(tab => tab.selected)._key, 'linear');
  assert.equal(panel.linear.identifier, 'ENG-123');
  assert.equal(panel.linear.entry.loading, true);
});


test('reconnecting the same Linear account reloads a cleared cache', async () => {
  const calls = [];
  const {update, root} = fixture(async event => calls.push(event));
  update(root, model({connection:{connected:true,name:'Tester',method:'oauth',revision:1}})); await tick();
  update(root, model({connection:{connected:true,name:'Tester',method:'oauth',revision:2}})); await tick();
  assert.equal(calls.length, 2);
});
