// Run with: node --test tests/message_dispatch.js
const {test} = require('node:test');
const assert = require('node:assert/strict');
const fs = require('node:fs');
const vm = require('node:vm');

for (const type of ['message', 'submit']) {
  test(`native ${type} is posted before reprojecting the conversation`, async () => {
    const calls = [];
    let send, posted;
    const monitor = {setSnapshot:() => calls.push('render'), presentation:() => ({}), applicationMenu:() => ({}), configure() {}};
    const root = {dataset:{nativeLoaded:'true'}, addEventListener() {}};
    const context = {
      window:{EngiMonitor:{mount:(root, callback) => { send = callback; return monitor; }},
        webkit:{messageHandlers:{monitor:{postMessage:value => {
          if (value.event) { calls.push('post'); posted = value; }
        }}}}, addEventListener() {}},
      document:{getElementById:() => root, addEventListener() {}},
      matchMedia:() => ({matches:true, addEventListener() {}}),
      setTimeout:() => 1, clearTimeout() {}, queueMicrotask() {},
    };
    vm.runInNewContext(fs.readFileSync('src/web/native.js', 'utf8'), context);
    context.window.EngiNative.update({sessions:[]});
    calls.length = 0;
    const delivery = send({type, session:'chat', text:'Test', context:'question'});
    assert.deepEqual(calls, ['post','render']);
    context.window.EngiNative.reply({reply:posted.id, value:true});
    await delivery;
  });

  test(`remote ${type} starts its request before reprojecting the conversation`, async () => {
    const calls = [];
    const source = fs.readFileSync('src/web/remote.js', 'utf8');
    const start = source.indexOf(' async function send(event)');
    const end = source.indexOf(' window.engi=window.EngiMonitor.mount', start);
    const context = {mode:'live', pending:new Map(), submissions:new Map(), snapshot:{revision:1},
      operationId:() => 'id', render:() => calls.push('render'),
      api:async () => { calls.push('request'); },
      window:{engi:{messageResult() {}}}, info() {},
    };
    vm.createContext(context);
    vm.runInContext(source.slice(start, end), context);
    await context.send({type, session:'chat', text:'Test', context:'question'});
    assert.deepEqual(calls.slice(0, 2), ['request','render']);
  });
}

test('forward delivery does not modify the recipient draft on success or failure', async () => {
  const source = fs.readFileSync('src/web/remote.js', 'utf8');
  const start = source.indexOf(' async function send(event)');
  const end = source.indexOf(' window.engi=window.EngiMonitor.mount', start);
  let shouldFail = false, draftUpdates = 0;
  const context = {mode:'live', pending:new Map(), submissions:new Map(), snapshot:{revision:1},
    operationId:() => 'id', render() {}, api:async () => { if (shouldFail) throw Error('offline'); },
    window:{engi:{messageResult() { draftUpdates++; }}}, info() {}};
  vm.createContext(context);
  vm.runInContext(source.slice(start, end), context);
  await context.send({type:'message', session:'chat', text:'Forwarded', images:[], forward:true});
  shouldFail = true;
  assert.equal(await context.send({type:'message', session:'chat', text:'Forwarded', images:[], forward:true}), false);
  assert.equal(draftUpdates, 0);
});
