const fs = require('node:fs');
const vm = require('node:vm');
const assert = require('node:assert/strict');
const context = {window: {EngiViews: {}}};
vm.runInNewContext(fs.readFileSync('src/web/components/model.js', 'utf8'), context);
const message = (id, text, role='agent') => ({id, role, html:text});
const saved = (id, text, role='agent', fingerprint=1) => message('codex-db:'+JSON.stringify({thread:'one',item:id,fingerprint}),text,role);
const render = (history,recent) => context.window.EngiViews.sessionModel({id:'one',status:'working',conversation:recent}, {
 selected:true, history:{messages:history},historyVisible:true,fileHistoryVisible:true,conversationStart:0,contexts:new Set(),counts:{},draft:''
}).messages.items;
const history=[saved('msg_old','old'),saved('msg_gap','missing interval'),saved('msg_live','streaming')];
let result=render(history,[message('rollout-message:msg_old','old'),message('rollout-message:msg_live','streaming updated'),message('rollout-message:msg_new','new')]);
assert.deepEqual(Array.from(result,item=>item.html),['old','missing interval','streaming updated','new']);
assert.equal(result[2].id,history[2].id);
result=render([saved('msg_first','same','user'),saved('msg_second','same','user')],[message('rollout-message:msg_second','same','user'),message('rollout-message:msg_third','same','user')]);
assert.equal(result.length,3,'Repeated identical inputs must remain separate');
result=render([saved('msg_user','hello','user')],[message('rollout-message:01a2225d-a2ee-72f2-9106-31d2928007ff','hello','user')]);
assert.equal(result.length,1,'Mirrored input must not duplicate');
console.log('PASS: refreshed history fills gaps, retains streaming text and preserves repeated messages');

const project = context.window.EngiViews.sessionModel;
const source = {id:'list', status:'idle', conversation:[message('recent','newest')]};
const presentation = {selected:false, history:{messages:[message('old','older')]},
  historyVisible:true, fileHistoryVisible:true, conversationStart:0, contexts:[], counts:{}, draft:''};
const summary = project(source, presentation);
assert.deepEqual(Array.from(summary.messages.items, item => item.html), ['newest']);
assert.equal(summary.messages.previous, null);
assert.equal(summary.messages.latest, null);
assert.deepEqual(Array.from(project(source, {...presentation, selected:true}).messages.items, item => item.html), ['older','newest']);
vm.runInNewContext(fs.readFileSync('src/web/components/repository.js', 'utf8'), context);
const savedEntry = {id:'saved', title:'Saved chat', directory:'/demo', kind:'resume', savedSession:{id:'saved-thread'}};
const repositoryPresentation = {...presentation, session:{...source,id:'saved'},
  history:{messages:[message('saved-old','saved older'),message('saved-new','saved newest')]}};
const repository = context.window.EngiViews.repositoryModel;
assert.deepEqual(Array.from(repository(savedEntry, repositoryPresentation).messages.items, item => item.html), ['saved newest']);
assert.deepEqual(Array.from(repository(savedEntry, {...repositoryPresentation,selected:true}).messages.items, item => item.html), ['saved older','saved newest']);
console.log('PASS: active and saved list cards show only the latest message; chats retain full history');

const withImage = {startedAt:'2026-12-03T08:12:33.931Z',id:'rollout-message:msg_image',role:'user',text:'Question\n',html:'<p>Question</p><p><img src="/api/image/chat/one"></p>'};
const textEcho = {startedAt:'2026-12-03T08:12:33.932Z',id:'rollout-message:01a2225d-a2ee-72f2-9106-31d2928007ff',role:'user',text:'Question',html:'<p>Question</p>'};
result=render([withImage],[textEcho]);
assert.equal(result.length,1,'Image input and text-only echo must pair');
assert.equal(result[0].html,withImage.html,'Text echo must not erase the attachment');
result=render([textEcho],[withImage]);
assert.equal(result.length,1);
assert.equal(result[0].html,withImage.html);
const differentImage={...textEcho,html:'<p>Question</p><p><img src="/api/image/chat/two"></p>'};
assert.equal(render([withImage],[differentImage]).length,2,'Distinct attachments must remain distinct');
assert.equal(render([withImage,{...withImage,id:'rollout-message:msg_repeat'}],[textEcho]).length,2,'Repeated image inputs must pair one-to-one');
console.log('PASS: image/text echoes retain attachments without collapsing distinct or repeated inputs');

assert.equal(render([withImage],[{...textEcho,startedAt:'2026-12-03T08:13:33.932Z'}]).length,2,'A later repeated text input must not merge with an old image input');

const automaticDecision=message('monitor-auto-allow:old-ticket','Allowed once automatically.','user');
const literal=message('ordinary-user','Allowed once automatically.','user');
for(const newest of ['first update','second update']) {
  const messages=render([saved('old','older'),automaticDecision,literal],
    [automaticDecision,literal,message('newest',newest)]);
  assert(!messages.some(item=>item.id?.startsWith('monitor-auto-allow:')),'Permission acknowledgement leaked into conversation history');
  assert(messages.some(item=>item.id==='ordinary-user'),'Literal user text was hidden');
  assert.equal(messages.at(-1).html,newest,'Old automatic acknowledgement displaced the newest message');
}
console.log('PASS: automatic permission records stay out of chat across history updates');
