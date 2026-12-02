const fs = require('node:fs');
const vm = require('node:vm');
const assert = require('node:assert/strict');
const context = {window: {AAMViews: {}}};
vm.runInNewContext(fs.readFileSync('src/web/components/model.js', 'utf8'), context);
const message = (id, text, role='agent') => ({id, role, html:text});
const saved = (id, text, role='agent', fingerprint=1) => message('codex-db:'+JSON.stringify({thread:'one',item:id,fingerprint}),text,role);
const render = (history,recent) => context.window.AAMViews.sessionModel({id:'one',status:'working',conversation:recent}, {
 history:{messages:history},historyVisible:true,fileHistoryVisible:true,conversationStart:0,contexts:new Set(),counts:{},draft:''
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
