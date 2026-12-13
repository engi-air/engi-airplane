// Delivery arriving during a native frontend reload must settle the restored draft.
const {test} = require('node:test');
const assert = require('node:assert/strict');
const fs = require('node:fs');
const vm = require('node:vm');

for (const sent of [true, false]) {
  test(`restored attachments ${sent ? 'clear after confirmed delivery' : 'remain after failed delivery'}`, () => {
    const image = 'data:image/png;base64,fixture';
    let images = [];
    const calls = [];
    const monitor = {
      setSnapshot() {},
      applicationMenu: () => ({}),
      presentation: () => ({expanded: [], imageDrafts: [['chat', images]]}),
      restorePresentation: value => { images = value.imageDrafts[0][1]; },
      messageResult: (session, text, delivered, attachments) => {
        calls.push({session, delivered});
        if (delivered) images = images.filter(url => !attachments.includes(url));
      },
      configure() {},
    };
    const root = {dataset: {}, addEventListener() {}, querySelector: () => ({focus() {}, append() {}})};
    const context = {
      window: {
        addEventListener() {},
        EngiMonitor: {mount: () => monitor},
        webkit: {messageHandlers: {monitor: {postMessage() {}}}},
      },
      document: {getElementById: () => root, addEventListener() {}},
      matchMedia: () => ({matches: true, addEventListener() {}}),
      setTimeout, clearTimeout, queueMicrotask,
    };
    vm.runInNewContext(fs.readFileSync('src/web/native.js', 'utf8'), context);
    context.window.EngiNative.restore({
      expanded: [], imageDrafts: [['chat', [image]]],
      pendingMessages: [['pending', {session: 'chat', text: '', images: [image]}]],
    });
    context.window.EngiNative.update({
      sessions: [], messageDeliveries: {pending: {phase: sent ? 'sent' : 'failed'}},
    });
    assert.deepEqual(images, sent ? [] : [image]);
    assert.equal(calls.length, 1);
    assert.equal(calls[0].delivered, sent);
  });
}

test('a restored forwarded delivery leaves recipient drafts untouched', () => {
  let draftUpdates = 0;
  const monitor = {setSnapshot() {}, applicationMenu:() => ({}), presentation:() => ({}),
    restorePresentation() {}, messageResult() { draftUpdates++; }, configure() {}};
  const root = {dataset:{}, addEventListener() {}, querySelector:() => ({focus() {}, append() {}})};
  const context = {window:{addEventListener() {}, EngiMonitor:{mount:() => monitor},
    webkit:{messageHandlers:{monitor:{postMessage() {}}}}},
    document:{getElementById:() => root, addEventListener() {}},
    matchMedia:() => ({matches:true, addEventListener() {}}), setTimeout, clearTimeout, queueMicrotask};
  vm.runInNewContext(fs.readFileSync('src/web/native.js', 'utf8'), context);
  context.window.EngiNative.restore({pendingMessages:[['pending', {session:'chat', text:'Forwarded', images:[], forward:true}]]});
  context.window.EngiNative.update({sessions:[], messageDeliveries:{pending:{phase:'sent'}}});
  assert.equal(draftUpdates, 0);
});
