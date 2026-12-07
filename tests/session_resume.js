// Run with: node --test tests/session_resume.js
const {test} = require('node:test');
const assert = require('node:assert/strict');
const fs = require('node:fs');
const vm = require('node:vm');
function fixture() {
  const timers = new Map();
  let now = 0, serial = 0, refreshes = 0;
  const context = {window:{EngiViews:{}},
    setTimeout(callback, delay) { const id = ++serial; timers.set(id, {at:now + delay, callback}); return id; },
    clearTimeout(id) { timers.delete(id); },
  };
  for (const name of ['model', 'session-header']) {
    vm.runInNewContext(fs.readFileSync(`src/web/components/${name}.js`, 'utf8'), context);
  }
  const gate = context.window.EngiViews.createResumeAvailability(() => refreshes++);
  return {gate, model:context.window.EngiViews.sessionModel,
    refreshes:() => refreshes,
    advance(ms) {
      now += ms;
      for (const [id, timer] of timers) if (timer.at <= now) { timers.delete(id); timer.callback(); }
    },
  };
}
const failed = {id:'codex:thread', failure:'Stopped with error', authoritative:false};

test('brief connection gaps never expose Resume and cancel their delayed refresh', () => {
  const f = fixture();
  assert.equal(f.gate.update(failed, true), false);
  f.advance(100);
  assert.equal(f.gate.update({...failed, authoritative:true}, true), false);
  f.advance(3000);
  assert.equal(f.refreshes(), 0);
  assert.equal(f.gate.update(failed, true), false);
});

test('a consistently disconnected failed session exposes Resume after the grace period', () => {
  const f = fixture();
  f.gate.update(failed, true);
  f.advance(2000);
  assert.equal(f.gate.update(failed, true), false);
  f.advance(1000);
  assert.equal(f.gate.update(failed, true), true);
  assert.equal(f.refreshes(), 1);
  const presentation = {selected:true, splitMode:true, history:{}, conversationStart:0};
  const source = {...failed, title:'Chat', conversation:[], status:'error'};
  const resumable = ready => f.model(source, {...presentation, resumeReady:ready}).actions.items.some(action => action.command === 'resume-session');
  assert.equal(resumable(false), false);
  assert.equal(resumable(true), true);
});

test('leaving, removing or destroying a chat cancels pending Resume updates', () => {
  const f = fixture();
  f.gate.update(failed, true);
  f.gate.update(failed, false);
  f.advance(3000);
  assert.equal(f.refreshes(), 0);
  f.gate.update(failed, true);
  f.gate.retain(new Set());
  f.advance(3000);
  assert.equal(f.refreshes(), 0);
  f.gate.update(failed, true);
  f.gate.dispose();
  f.advance(3000);
  assert.equal(f.refreshes(), 0);
});
