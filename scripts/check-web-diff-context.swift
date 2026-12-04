// Component lifecycle and targeted mutations in a hidden WebKit view, using synthetic data.
import AppKit
import WebKit

let application = NSApplication.shared
application.setActivationPolicy(.prohibited)
let configuration = WKWebViewConfiguration()
configuration.websiteDataStore = .nonPersistent()
configuration.userContentController.addUserScript(WKUserScript(source: "const meta = document.createElement('meta'); meta.name='engi-assets-version'; meta.content='context-test'; document.documentElement.append(meta);", injectionTime: .atDocumentStart, forMainFrameOnly: true))
let webView = WKWebView(frame: NSRect(x: 0, y: 0, width: 460, height: 844), configuration: configuration)
let window = NSWindow(contentRect: webView.frame, styleMask: .borderless, backing: .buffered, defer: false)
window.contentView = webView
window.orderBack(nil)

final class Check: NSObject, WKNavigationDelegate {
    func webView(_ webView: WKWebView, didFinish navigation: WKNavigation!) {
        webView.callAsyncJavaScript(#"""
        const pause = (ms = 200) => new Promise(resolve => setTimeout(resolve, ms));
        const assert = (value, message) => {if (!value) throw Error(message);};
        const root = document.getElementById('engi-ui-preview'); window.engi.destroy();
        const errors = [], events = [];
        window.addEventListener('unhandledrejection', event => errors.push(String(event.reason)));
        const oldLines = Array.from({length:180}, (_, i) => `unchanged ${i + 1}\n`);
        oldLines[0] = 'START_MARKER\n'; oldLines[74] = 'MIDDLE_MARKER\n'; oldLines[179] = 'TAIL_MARKER\n';
        oldLines[52] = 'long context '+ 'x'.repeat(160)+'\n';
        const newLines = [...oldLines]; newLines[49] = 'changed 50\n'; newLines[149] = 'changed 150\n';
        const hunk = (start, changed) => `@@ -${start},7 +${start},7 @@\n` + oldLines.slice(start - 1,start + 6).map((line, i) => start+i === changed ? '-'+line+'+'+newLines[start+i-1] : ' '+line).join('');
        let patch = 'diff --git a/file.txt b/file.txt\nindex 1234567..abcdef0 100644\n--- a/file.txt\n+++ b/file.txt\n'+hunk(47,50)+hunk(147,150);
        let revision = 'a'.repeat(64), trailingContextLines = 27;
        let rejectContents = false;
        window.engi = window.EngiMonitor.mount(root, async event => {
          events.push(event);
          if (event.type === 'local_diff_contents') {
            await pause(150);
            if (rejectContents) throw Error('The file changed. Refresh local changes before expanding context.');
            return {oldFile:{name:'file.txt',contents:oldLines.join(''),cacheKey:'old'},newFile:{name:'file.txt',contents:newLines.join(''),cacheKey:'new'}};
          }
          if (event.type === 'local_diff') return {directory:'/demo',files:[{path:'file.txt',status:'M'}],selected:event.file?{path:'file.txt',patch,revision,trailingContextLines}:null};
          return true;
        }, {live:true,settings:false});
        const source = {id:'codex:context',title:'Context',appId:'engi',app:'Engi',status:'idle',directory:'/demo',authoritative:true,history:{messages:[],exhausted:true},activities:[],pullRequest:{local_changes:true,local_diff:{added:2,removed:2}}};
        window.engi.setSnapshot({sessions:[source],usage:[]}); root.querySelector('[data-command="session"]').click(); await pause();
        const open = async () => {root.querySelector('.engi-list [data-command="local-diff"]').click(); await pause(500);};
        await open();
        const dialog = root.querySelector('.engi-diff-dialog'), code = dialog.querySelector('.engi-diff-code'), scroll = dialog.querySelector('.engi-diff-scroll');
        const shadow = () => code.querySelector('diffs-container').shadowRoot;
        const viewerScript = [...document.scripts].find(script => script.src.includes('vendor/pierre-diffs.js'));
        assert(viewerScript && new URL(viewerScript.src).searchParams.get('v') === 'context-test', 'Lazy viewer has no matching asset generation');
        const loads = () => events.filter(event=>event.type==='local_diff_contents');
        assert(loads().length === 0, 'Full files loaded before expansion');
        const initialTail = shadow().querySelector('[data-separator-last] [data-engi-gap-label]');
        assert(initialTail?.textContent === '27 hidden lines', 'EOF context must have an exact count before expansion: '+initialTail?.textContent);
        assert(!shadow().textContent.includes('START_MARKER'), 'Partial diff contains hidden context');
        assert(!dialog.querySelector('[data-diff-path]'), 'Filename caption should not appear above the diff');
        const nativeExpand = shadow().querySelector('[data-expand-button]');
        assert(nativeExpand, 'Pierre expansion control is missing');
        const boundary = shadow().querySelector('[data-separator-first] [data-engi-reveal="down"]');
        assert(boundary, 'Blue context boundary is missing');
        assert(boundary.parentElement.getBoundingClientRect().height===24, 'Context separator must be compact (24px)');
        assert(Number(getComputedStyle(boundary,'::after').opacity) === 0, 'Blue boundary must appear on hover only');
        const gapBar = shadow().querySelector('[data-engi-gap-bar]');
        assert(gapBar?.textContent.includes('46 hidden lines') && !gapBar.textContent.includes('file.txt'), 'Context bar label is incorrect');
        boundary.click(); await pause(50);
        assert(!dialog.querySelector('[data-diff-context-status]').hidden, 'Context loading status is missing');
        await pause(450);
        assert(loads().length === 1 && loads()[0].revision === revision && loads()[0].source === 'all', 'Expansion did not load the matching file versions');
        assert(dialog.querySelector('.engi-diff-error').hidden, 'Context expansion failed');
        const firstExpanded = () => Number(shadow().querySelector('[data-line-type="context-expanded"][data-line]').dataset.line);
        const first = firstExpanded();
        const expandedRow = shadow().querySelector('[data-line-type="context-expanded"]');
        assert(getComputedStyle(expandedRow).backgroundColor !== 'rgba(0, 0, 0, 0)', 'Expanded context has no distinct background');
        const drag = shadow().querySelector('[data-separator-first] [data-engi-reveal="down"]');
        const pointer = (target, type, y) => target.dispatchEvent(new PointerEvent(type,{bubbles:true,composed:true,pointerId:7,button:0,clientY:y}));
        pointer(drag,'pointerdown',100);
        pointer(code,'pointermove',40); await pause();
        assert(firstExpanded() === first-3, 'Drag did not reveal three lines: '+firstExpanded());
        pointer(code,'pointermove',80); await pause();
        assert(firstExpanded() === first-1, 'Reversing drag did not retract context: '+firstExpanded());
        pointer(code,'pointerup',80); await pause();
        assert(loads().length === 1, 'Dragging refetched hydrated files');
        const cancelGrip = shadow().querySelector('[data-separator-first] [data-engi-reveal="down"]');
        pointer(cancelGrip,'pointerdown',100); pointer(code,'pointermove',60); await pause();
        pointer(code,'pointercancel',60); await pause();
        assert(firstExpanded() === first-1, 'Cancelled drag did not restore context');
        dialog.querySelector('[data-diff-close]').click(); await open(); await pause(300);
        assert(firstExpanded() === first-1 && loads().length === 2, 'Drag expansion was not restored on reopen');
        // Bring the leading separator into view before hit-testing its edges.
        scroll.scrollTop=0; await pause();
        const style = dialog.querySelector('[data-diff-option="diffStyle"]');
        style.value='split'; style.dispatchEvent(new Event('change',{bubbles:true})); await pause();
        assert(shadow().querySelectorAll('[data-separator-first] [data-engi-reveal="down"]').length >= 2, 'Split columns lack reveal boundaries');
        const bars = [...shadow().querySelectorAll('[data-separator-first] [data-engi-gap-bar]')];
        assert(bars.length === 2 && bars[0].textContent === bars[1].textContent, 'Split context labels do not match');
        assert(bars.every(bar=>bar.getBoundingClientRect().width>100), 'Context bars do not span their columns');
        const splitBoundaries = [...shadow().querySelectorAll('[data-separator-first] [data-engi-reveal="down"]')];
        const hoverBounds=splitBoundaries[0].getBoundingClientRect();
        const hoverEvent=()=>new PointerEvent('pointerover',{bubbles:true,composed:true,pointerType:'mouse',clientX:hoverBounds.left+10,clientY:hoverBounds.top+7});
        splitBoundaries[0].dispatchEvent(hoverEvent()); await pause();
        const column = grip => grip.closest('[data-code]');
        const hoveredColumn = column(splitBoundaries[0]);
        const columnBounds = hoveredColumn.getBoundingClientRect();
        const innerLeft = columnBounds.left + parseFloat(getComputedStyle(hoveredColumn).borderLeftWidth);
        const innerRight = columnBounds.right - parseFloat(getComputedStyle(hoveredColumn).borderRightWidth);
        const edgeY = splitBoundaries[0].getBoundingClientRect().top + 7;
        const gripBounds = splitBoundaries[0].getBoundingClientRect();
        assert(Math.abs(gripBounds.left-innerLeft)<1 && Math.abs(gripBounds.right-innerRight)<1,
          'Reveal line must cover the entire viewport including the gutter: '+JSON.stringify({grip:gripBounds.toJSON(),column:columnBounds.toJSON()}));
        for (const x of [innerLeft+1,innerLeft+20,innerRight-1]) {
          const edgeHit = shadow().elementFromPoint(x,edgeY);
          assert(edgeHit===splitBoundaries[0], 'Reveal edge does not reach column edge at '+x+': '+edgeHit?.outerHTML.slice(0,200)+' clientWidth='+hoveredColumn.clientWidth+' offsetWidth='+hoveredColumn.offsetWidth+' gutter='+getComputedStyle(hoveredColumn).scrollbarGutter);
        }
        assert(splitBoundaries.every(grip=>Number(getComputedStyle(grip,'::after').opacity)===(column(grip)===hoveredColumn?1:0)), 'Hover leaked into the other column');
        code.dispatchEvent(new PointerEvent('pointermove',{bubbles:true,pointerType:'mouse',clientX:-20,clientY:-20})); await pause();
        assert(splitBoundaries.every(grip=>Number(getComputedStyle(grip,'::after').opacity)===0), 'Blue hover remains after pointer moves away');
        splitBoundaries[0].dispatchEvent(hoverEvent());
        window.dispatchEvent(new Event('blur')); await pause();
        assert(splitBoundaries.every(grip=>Number(getComputedStyle(grip,'::after').opacity)===0), 'Blue hover remains after losing window focus');
        const hovered = splitBoundaries[0];
        const separatorBounds = hovered.parentElement.getBoundingClientRect();
        assert(Math.abs(hovered.getBoundingClientRect().top+7-separatorBounds.bottom)<1, 'Leading context must expand from the bottom edge of its hidden region');
        pointer(hovered,'pointerdown',100); pointer(code,'pointermove',60); await pause();
        const active = [...shadow().querySelectorAll('[data-engi-reveal][data-active]')];
        assert(active.length && active.every(grip=>column(grip)===hoveredColumn), 'Drag highlight leaked into the other column');
        assert(active.every(grip=>getComputedStyle(grip,'::after').height==='4px' && Number(getComputedStyle(grip,'::after').opacity)===1), 'Drag line changed its appearance');
        pointer(code,'pointercancel',60); await pause();
        shadow().querySelector('[data-separator-first] [data-engi-reveal="down"]').dispatchEvent(new PointerEvent('pointerout',{bubbles:true,composed:true}));
        const assertFullWidth = (grip, wrapped = false) => {
          const parent = column(grip), viewport = parent.getBoundingClientRect();
          const gutter = parent.querySelector('[data-gutter]'), content = parent.querySelector('[data-content]');
          const left = (viewport.width ? viewport.left : gutter.getBoundingClientRect().left) + parseFloat(getComputedStyle(viewport.width ? parent : gutter).borderLeftWidth);
          const right = (viewport.width ? viewport.right : content.getBoundingClientRect().right) - parseFloat(getComputedStyle(viewport.width ? parent : content).borderRightWidth);
          const bounds = grip.getBoundingClientRect();
          assert(Math.abs(bounds.left-left)<1 && Math.abs(bounds.right-right)<1, 'Reveal width changed after scroll/wrap: '+JSON.stringify({left,right,bounds:bounds.toJSON(),wrapped}));
          for (const x of [left+1,right-1]) assert(shadow().elementFromPoint(x,bounds.top+7)===grip, 'Reveal edge is not clickable at '+x);
        };
        let currentGrip = shadow().querySelector('[data-separator-first] [data-engi-reveal="down"]');
        column(currentGrip).scrollLeft=80; await pause();
        assert(column(currentGrip).scrollLeft>0, 'Horizontal scroll fixture does not overflow');
        assertFullWidth(currentGrip);
        const wrapping = dialog.querySelector('[data-diff-option="overflow"]');
        wrapping.checked=true; wrapping.dispatchEvent(new Event('change',{bubbles:true})); await pause();
        for (const grip of shadow().querySelectorAll('[data-separator-first] [data-engi-reveal="down"]')) assertFullWidth(grip,true);
        wrapping.checked=false; wrapping.dispatchEvent(new Event('change',{bubbles:true})); await pause();
        const splitGrip = shadow().querySelector('[data-separator-first] [data-engi-reveal="down"]');
        splitGrip.dispatchEvent(new KeyboardEvent('keydown',{key:'Enter',bubbles:true,composed:true})); await pause();
        assert(firstExpanded() === first-21, 'Keyboard reveal in split mode did not reveal one portion');
        // Verify actual line numbers adjacent to both fragments, rather than
        // only checking that an arbitrary number of lines appeared.
        const middleEdge = edge => shadow().querySelector(`[data-expand-index="1"] [data-engi-edge="${edge}"]`);
        let middleTop = middleEdge('top');
        scroll.scrollTop += middleTop.getBoundingClientRect().top - scroll.getBoundingClientRect().top - 100; await pause();
        const expandedInColumns = line => [...shadow().querySelectorAll('[data-code]')].every(parent => parent.querySelector(`[data-line="${line}"][data-line-type="context-expanded"]`));
        for (const [edge, delta, shown, absent] of [
          ['top',60,[54,55,56],[144,145,146]],
          ['bottom',-60,[144,145,146],[54,55,56]],
        ]) {
          const grip = middleEdge(edge), bounds = grip.parentElement.getBoundingClientRect();
          const y = grip.getBoundingClientRect().top+7;
          assert(Math.abs(y-(edge==='top'?bounds.top:bounds.bottom))<1, 'Context handle is on the wrong physical edge');
          pointer(grip,'pointerdown',y); pointer(code,'pointermove',y+delta); await pause();
          assert(shown.every(expandedInColumns), edge+' drag expanded the wrong end of the hidden range');
          assert(absent.every(line=>!expandedInColumns(line)), edge+' drag changed the opposite fragment');
          pointer(code,'pointercancel',y+delta); await pause();
        }
        const dragMiddle = async (edge, delta, cancel = false) => {
          const grip = middleEdge(edge), y = grip.getBoundingClientRect().top+7;
          const originalHost = code.querySelector('diffs-container'), originalPre = shadow().querySelector('pre');
          pointer(grip,'pointerdown',y); pointer(code,'pointermove',y+delta); await pause();
          pointer(code,cancel?'pointercancel':'pointerup',y+delta); await pause();
          assert(code.querySelector('diffs-container')===originalHost && shadow().querySelector('pre')===originalPre, 'Dragging context must preserve the renderer and existing code surface');
        };
        await dragMiddle('top',100);
        assert(expandedInColumns(54) && expandedInColumns(58) && !expandedInColumns(59), 'First drag must open five upper lines');
        await dragMiddle('top',-60,true);
        assert(expandedInColumns(58), 'Cancelling a new collapse gesture must restore the prior five lines');
        // Observe multiple collapse frames, not only the final result.
        {
          const grip = middleEdge('top'), y = grip.getBoundingClientRect().top+7;
          const originalHost = code.querySelector('diffs-container'), originalPre = shadow().querySelector('pre');
          pointer(grip,'pointerdown',y);
          for (const delta of [-20,-40,-60]) {
            pointer(code,'pointermove',y+delta); await pause(80);
            assert(code.querySelector('diffs-container')===originalHost && shadow().querySelector('pre')===originalPre, 'Collapse frame replaced the renderer');
            assert(Math.abs(middleEdge('top').getBoundingClientRect().top+7-(y+delta))<3, 'Collapse boundary jumped away from the pointer');
          }
          pointer(code,'pointerup',y-60); await pause();
        }
        assert(expandedInColumns(54) && expandedInColumns(55) && !expandedInColumns(56), 'New gesture must retract three of five previously opened upper lines');
        await dragMiddle('top',-200);
        assert(!expandedInColumns(54), 'Collapse must stop at the original upper context boundary');
        await dragMiddle('bottom',-100);
        assert(expandedInColumns(142) && expandedInColumns(146) && !expandedInColumns(141), 'First lower drag must open five lines');
        await dragMiddle('bottom',60);
        assert(expandedInColumns(145) && expandedInColumns(146) && !expandedInColumns(144), 'New lower gesture must retract three of five previously opened lines');
        dialog.querySelector('[data-diff-close]').click(); await open(); await pause(300);
        assert(expandedInColumns(145) && expandedInColumns(146), 'Partial lower expansion was not restored after closing');
        await dragMiddle('bottom',200);
        assert(!expandedInColumns(146) && !expandedInColumns(54), 'Reopened expansion must still retract, preserving the opposite edge');
        const hydratedLoads = loads().length;
        middleEdge('top').click(); await pause();
        assert(expandedInColumns(54) && expandedInColumns(73) && !expandedInColumns(146), 'Top click must append lines 54–73 to the upper fragment');
        middleEdge('bottom').click(); await pause();
        assert(expandedInColumns(127) && expandedInColumns(146) && !expandedInColumns(74), 'Bottom click must prepend lines 127–146 to the lower fragment');
        await dragMiddle('top',-100);
        assert(expandedInColumns(54) && expandedInColumns(68) && !expandedInColumns(69)
          && expandedInColumns(127) && expandedInColumns(146), 'Retracting the upper edge must preserve the already-open lower edge');
        await dragMiddle('bottom',100);
        assert(expandedInColumns(132) && expandedInColumns(146) && !expandedInColumns(131)
          && expandedInColumns(54) && expandedInColumns(68), 'Retracting the lower edge must preserve the already-open upper edge');
        // Sample every animation frame during multi-line pointer jumps. The
        // expected position follows the rendered hidden-line count, so a frame
        // with updated rows but delayed scroll correction fails this check.
        const nextFrame = () => new Promise(resolve=>requestAnimationFrame(resolve));
        let fastCollapseDrift = 0;
        for (const [edge,offset,deltas] of [['top',450,[-40,-120,-160]],['top',250,[-20,-80,-120]],['bottom',250,[40,120,160]],['top',250,[100,-20,60]]]) {
          let grip = middleEdge(edge);
          scroll.scrollTop += grip.getBoundingClientRect().top-scroll.getBoundingClientRect().top-offset; await pause();
          grip = middleEdge(edge);
          const y = grip.getBoundingClientRect().top+7;
          const hidden = () => Number(middleEdge(edge).parentElement.querySelector('[data-engi-gap-label]').textContent.match(/[\d,]+/)[0].replaceAll(',',''));
          const initialHidden = hidden();
          let sampling = true, samples = 0; const trace = [];
          const sample = () => {
            if (!sampling) return;
            const expected = y+(initialHidden-hidden())*20*(edge==='top'?1:-1);
            const actual = middleEdge(edge).getBoundingClientRect().top+7;
            fastCollapseDrift = Math.max(fastCollapseDrift,Math.abs(actual-expected));
            trace.push({hidden:hidden(),actual,expected,scroll:scroll.scrollTop});
            samples++; requestAnimationFrame(sample);
          };
          requestAnimationFrame(sample);
          pointer(grip,'pointerdown',y);
          for (const delta of deltas) { pointer(code,'pointermove',y+delta); await nextFrame(); }
          for (let i=0;i<5;i++) await nextFrame();
          pointer(code,'pointerup',y+deltas.at(-1));
          for (let i=0;i<3;i++) await nextFrame();
          sampling=false;
          assert(samples>=5 && fastCollapseDrift<3, edge+' fast gesture has a one-frame jump: '+fastCollapseDrift+'px across '+samples+' frames '+JSON.stringify(trace));
        }
        scroll.scrollTop=0; await pause();
        assert(!code.style.minHeight, 'Temporary scroll range must be reclaimed when scrolling back up');
        style.value='unified'; style.dispatchEvent(new Event('change',{bubbles:true})); await pause();
        const middleGrip = () => shadow().querySelector('[data-code] [data-expand-index="1"] [data-engi-reveal="down"]');
        let middle = middleGrip();
        scroll.scrollTop += middle.getBoundingClientRect().top - scroll.getBoundingClientRect().top - 100; await pause();
        middle = middleGrip();
        const startY = middle.getBoundingClientRect().top + 7;
        pointer(middle,'pointerdown',startY); pointer(code,'pointermove',startY-60); await pause(300);
        assert(Math.abs(middleGrip().getBoundingClientRect().top+7-(startY-60))<3, 'Blue boundary did not follow the pointer');
        pointer(code,'pointerup',startY-60); await pause();
        const allInGap = shadow().querySelector('[data-expand-index="1"] [data-engi-gap-bar]');
        allInGap.click(); await pause(300);
        assert(!shadow().querySelector('[data-expand-index="1"]'), 'Arrow control did not reveal the whole hidden region');
        style.value='split'; style.dispatchEvent(new Event('change',{bubbles:true})); await pause();
        const folds=[...shadow().querySelectorAll('[data-engi-collapse-region="1"]')];
        assert(folds.length===2 && folds.every(button=>button.parentElement.getAttribute('data-column-number')==='54'), 'Fully revealed regions need fold buttons on their first gutter row in both columns');
        const loadsBeforeFold=loads().length;
        scroll.scrollTop += folds[0].getBoundingClientRect().top-scroll.getBoundingClientRect().top-80; await pause();
        const foldTarget=shadow().querySelector('[data-engi-collapse-region="1"]');
        const foldY=foldTarget.getBoundingClientRect().top;
        foldTarget.click(); await pause(300);
        assert(Math.abs(shadow().querySelector('[data-gutter] [data-expand-index="1"]').getBoundingClientRect().top-foldY)<2, 'Folding a region must keep its start in place');
        assert(shadow().querySelector('[data-expand-index="1"]') && !expandedInColumns(54), 'Gutter fold did not restore the hidden region');
        assert(loads().length===loadsBeforeFold, 'Gutter folding refetched the file');
        shadow().querySelector('[data-expand-index="1"] [data-engi-gap-bar]').click(); await pause(300);
        assert(shadow().querySelectorAll('[data-engi-collapse-region="1"]').length===2, 'Refolding lost the per-region gutter controls');
        const wrap = dialog.querySelector('[data-diff-option="overflow"]'); wrap.checked=true; wrap.dispatchEvent(new Event('change',{bubbles:true})); await pause();
        assert(loads().length === hydratedLoads, 'Changing view options discarded hydrated contents');
        const full = dialog.querySelector('[data-diff-expand-all]'), collapse = dialog.querySelector('[data-diff-collapse-all]');
        assert(!dialog.querySelector('[data-diff-full-context]') && full.querySelector('svg') && collapse.querySelector('svg'), 'Context commands must be icon buttons');
        full.click(); await pause(300);
        assert(loads().length===hydratedLoads && scroll.scrollHeight>2000, 'Full context did not reuse the loaded files');
        scroll.scrollTop=0; await pause();
        const foldLeading=shadow().querySelector('[data-engi-collapse-region="0"]');
        assert(foldLeading && foldLeading.parentElement.getAttribute('data-column-number')==='1', 'Expand all must expose a fold button on the first context line');
        foldLeading.click(); await pause(300);
        assert(shadow().querySelector('[data-expand-index="0"]') && expandedInColumns(54), 'Folding one region after Expand all must preserve the other regions');
        full.click(); await pause(300);
        scroll.scrollTop=scroll.scrollHeight; await pause();
        assert(shadow().textContent.includes('TAIL_MARKER'), 'Trailing context is missing');
        const bottom=scroll.scrollTop;
        dialog.querySelector('[data-diff-close]').click(); await open(); await pause(300);
        assert(loads().length===hydratedLoads+1, 'Full expansion was not restored on reopen');
        assert(scroll.scrollTop>=bottom-60, 'Expanded scroll position was lost: '+scroll.scrollTop+' expected '+bottom);
        assert(shadow().textContent.includes('TAIL_MARKER'), 'Restored full context is missing');
        collapse.click(); await pause();
        assert(!shadow().querySelector('[data-line-type="context-expanded"]'), 'Collapse all must remove all expanded context, including individual gaps');
        assert(loads().length===hydratedLoads+1, 'Collapse all refetched already-loaded file contents');
        dialog.querySelector('[data-diff-close]').click(); rejectContents=true;
        await open(); full.click(); await pause(350);
        assert(!dialog.querySelector('.engi-diff-error').hidden && dialog.querySelector('.engi-diff-error').textContent.includes('file changed'), 'Stale context failure is invisible');
        dialog.querySelector('[data-diff-close]').click();
        rejectContents=false; trailingContextLines=0; revision='b'.repeat(64);
        newLines[176]='changed 177\n';
        patch='diff --git a/file.txt b/file.txt\nindex 1234567..abcdef0 100644\n--- a/file.txt\n+++ b/file.txt\n'+hunk(174,177);
        const previousLoads=loads().length;
        await open();
        assert(loads().length===previousLoads, 'Knowing EOF count must not load full context');
        for (const tail of shadow().querySelectorAll('[data-separator-last]')) {
          assert(getComputedStyle(tail).visibility==='hidden', 'Empty EOF context must not show a speculative expander');
        }
        // A region's first line can have different old/new line numbers.
        dialog.querySelector('[data-diff-close]').click(); revision='c'.repeat(64); trailingContextLines=4;
        oldLines.splice(0,oldLines.length,...Array.from({length:12},(_,i)=>`line ${i+1}\n`));
        newLines.splice(0,newLines.length,...oldLines);
        newLines.splice(2,1,'changed 3\n','inserted A\n','inserted B\n'); newLines[9]='changed 8\n';
        patch='diff --git a/file.txt b/file.txt\nindex 1234567..abcdef0 100644\n--- a/file.txt\n+++ b/file.txt\n@@ -3 +3,3 @@\n-line 3\n+changed 3\n+inserted A\n+inserted B\n@@ -8 +10 @@\n-line 8\n+changed 8\n';
        await open(); full.click(); await pause(350);
        const leftFold=shadow().querySelector('[data-deletions] [data-engi-collapse-region="1"]');
        const rightFold=shadow().querySelector('[data-additions] [data-engi-collapse-region="1"]');
        assert(leftFold?.parentElement.getAttribute('data-column-number')==='4' && rightFold?.parentElement.getAttribute('data-column-number')==='6', "Fold buttons must follow each side's first unchanged line");
        style.value='unified'; style.dispatchEvent(new Event('change',{bubbles:true})); await pause();
        const unifiedFold=shadow().querySelector('[data-engi-collapse-region="1"]');
        assert(unifiedFold, 'Unified mode is missing its context fold button');
        unifiedFold.click(); await pause(300);
        assert(shadow().querySelector('[data-expand-index="1"]'), 'Unified context fold failed');
        dialog.querySelector('[data-diff-close]').click(); revision='d'.repeat(64); trailingContextLines=7;
        newLines.splice(0,newLines.length,...oldLines); newLines[2]='changed 3\n'; newLines[4]='changed 5\n';
        patch='diff --git a/file.txt b/file.txt\nindex 1234567..abcdef0 100644\n--- a/file.txt\n+++ b/file.txt\n@@ -3 +3 @@\n-line 3\n+changed 3\n@@ -5 +5 @@\n-line 5\n+changed 5\n';
        const beforeSingleLine=loads().length;
        await open(); await pause(250);
        assert(loads().length===beforeSingleLine+1, 'A one-line gap must hydrate automatically');
        assert(shadow().querySelector('[data-content] [data-line="4"][data-line-type="context-expanded"]') && !shadow().querySelector('[data-expand-index="1"]'), 'One unchanged line must be shown instead of a folding bar');
        assert(!shadow().querySelector('[data-engi-collapse-region="1"]'), 'One-line context must not have a collapse button');
        dialog.querySelector('[data-diff-close]').click(); revision='e'.repeat(64); trailingContextLines=1;
        newLines.splice(0,newLines.length,...oldLines); newLines[10]='changed 11\n';
        patch='diff --git a/file.txt b/file.txt\nindex 1234567..abcdef0 100644\n--- a/file.txt\n+++ b/file.txt\n@@ -11 +11 @@\n-line 11\n+changed 11\n';
        await open(); await pause(250);
        assert(shadow().querySelector('[data-content] [data-line="12"][data-line-type="context-expanded"]') && !shadow().querySelector('[data-separator-last]'), 'A single trailing line must appear immediately without a folding bar');
        assert(!errors.length, 'Unhandled context error: '+errors.join(';'));
        return 'PASS: fast-collapse max drift '+fastCollapseDrift.toFixed(2)+'px; stable renderer and pointer anchoring during collapse frames, cross-gesture and reopened-context retraction, cancellation, opposite-edge preservation, proportional drag, context background and full-context expansion, retained hydration/options/scroll, matching revisions and visible stale-file errors';
        """#, arguments: [:], in: nil, in: .page) { result in
            switch result {
            case .success(let value): print(value); exit(0)
            case .failure(let error): print(error); exit(1)
            }
        }
    }
}

let check = Check()
webView.navigationDelegate = check
let root = URL(fileURLWithPath: #filePath).deletingLastPathComponent().deletingLastPathComponent()
webView.loadFileURL(root.appendingPathComponent("src/web/index.html"), allowingReadAccessTo: root)
DispatchQueue.main.asyncAfter(deadline: .now() + 40) { print("Timed out"); exit(1) }
application.run()
