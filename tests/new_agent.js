// Run with: node --test tests/new_agent.js
const {test} = require('node:test');
const assert = require('node:assert/strict');
const fs = require('node:fs');
const vm = require('node:vm');

test('new agent sends its folder, chosen name and model and opens only the new conversation', async () => {
  const source = fs.readFileSync('src/web/monitor.js', 'utf8');
  const start = source.indexOf('    async function createNewConversation(');
  const end = source.indexOf("    newButton.addEventListener('click'", start);
  const requests = [], opened = [], warnings = [];
  const context = {newBusy:false, newButton:{}, newAgentName:{}, newAgentMode:true,
    options:{}, newConversationError() {}, newDialog:{querySelectorAll:() => [],close() {}},
    snapshot:{sessions:[{id:'codex:existing'},{id:'codex:new'}]},
    emit:async request => { requests.push(request); return {session:'codex:new', colorError:'Disk full'}; },
    showAgentColorWarning:message => warnings.push(message),
    openSession:id => opened.push(id), newConversationId:null,
  };
  vm.createContext(context);
  vm.runInContext(source.slice(start, end), context);
  await context.createNewConversation('/project', {name:'Reviewer', color:'#aabbcc', model:'chosen-model', reasoning:'high'});
  assert.deepEqual(JSON.parse(JSON.stringify(requests)), [{type:'settings',setting:{
    action:'new_conversation',directory:'/project',name:'Reviewer',color:'#aabbcc',model:'chosen-model',reasoning:'high'}}]);
  assert.deepEqual(opened, ['codex:new']);
  assert.deepEqual(warnings, ['Disk full']);
  requests.length = 0;
  await context.createNewConversation('/project', {name:'Reviewer',model:''});
  assert.equal(requests.length, 0, 'model discovery must complete before creating a thread');
});

test('the plus chip is a folder launch action, not an existing session switch', () => {
  const context = {window:{EngiViews:{core:{equal:(a,b) => a === b,
    updateList(root, model, previous, render) {
      root.buttons = model.map(agent => {
        const button = {dataset:{}, style:{}, classList:{add() {}}, attributes:{},
          setAttribute(name, value) { this.attributes[name] = value; }};
        render(button, agent); return button;
      });
    }}}}};
  vm.runInNewContext(fs.readFileSync('src/web/components/session-header.js', 'utf8'), context);
  const root = {setAttribute() {}};
  context.window.EngiViews.createAgentChips()(root, [
    {_key:'one',id:'codex:existing',label:'Agent 1',color:'#aabbcc',selected:true,status:'idle'},
    {_key:'add-agent',add:true,label:'+',title:'Add agent to chat',directory:'/project'},
  ]);
  assert.equal(root.buttons[0].dataset.agentSession, 'codex:existing');
  assert.equal(root.buttons[0].style.color, '#aabbcc');
  assert.equal(root.buttons[1].dataset.command, 'new-folder-agent');
  assert.equal(root.buttons[1].dataset.agentDirectory, '/project');
  assert.equal(root.buttons[1].dataset.agentSession, undefined);
});

test('changing models retains only supported reasoning efforts and uses the advertised default', () => {
  const source = fs.readFileSync('src/web/monitor.js', 'utf8');
  const start = source.indexOf('    function selectNewAgentModel(');
  const end = source.indexOf('    async function openNewAgent(', start);
  const nodes = new Map();
  const node = selector => {
    if (!nodes.has(selector)) nodes.set(selector, {children:[],
      replaceChildren() { this.children = []; }, append(child) { this.children.push(child); }});
    return nodes.get(selector);
  };
  const context = {newAgentModel:'', newAgentReasoning:'high', newAgentModels:[
    {id:'deep',name:'Deep',defaultReasoning:'medium',reasoning:[{id:'medium'},{id:'high'}]},
    {id:'fast',name:'Fast',defaultReasoning:'low',reasoning:[{id:'low'}]},
    {id:'plain',name:'Plain',reasoning:[]},
  ], newDialog:{querySelector:node, querySelectorAll:() => []},
  document:{createElement:() => ({dataset:{},setAttribute() {}})}};
  vm.createContext(context);
  vm.runInContext(source.slice(start, end), context);
  context.selectNewAgentModel('deep');
  assert.equal(context.newAgentReasoning, 'high');
  context.selectNewAgentModel('fast');
  assert.equal(context.newAgentReasoning, 'low');
  assert.equal(node('[data-new-reasoning-options]').children.length, 1);
  context.selectNewAgentModel('plain');
  assert.equal(context.newAgentReasoning, '');
  assert.equal(node('[data-new-reasoning-section]').hidden, true);
  context.selectNewAgentModel('deep');
  assert.equal(context.newAgentReasoning, 'medium');
});
