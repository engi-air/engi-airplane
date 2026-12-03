// Hidden WebKit fixture: right-panel scripts are scoped to the selected session.
import AppKit
import WebKit
let app=NSApplication.shared;app.setActivationPolicy(.prohibited)
let web=WKWebView(frame:NSRect(x:0,y:0,width:1400,height:900))
let window=NSWindow(contentRect:web.frame,styleMask:.borderless,backing:.buffered,defer:false);window.contentView=web
final class Check:NSObject,WKNavigationDelegate{
func webView(_ web:WKWebView,didFinish navigation:WKNavigation!){
web.callAsyncJavaScript("""
 const pause=ms=>new Promise(resolve=>setTimeout(resolve,ms));
 const assert=(condition,message)=>{if(!condition)throw Error(message);};
 const root=document.getElementById('engi-ui-preview');window.engi.destroy();
 const requests=[];
 const data={sessions:[{id:'one',title:'One',status:'idle',directory:'~/demo/one',fullDirectory:'/Users/test/demo/one',authoritative:true,history:{messages:[],exhausted:true},activities:[],pullRequest:{pull_request:{number:42,url:'https://github.com/demo/repo/pull/42',title:'Demo PR'}}},{id:'two',title:'Two',status:'idle',directory:'/demo/two',authoritative:true,history:{messages:[],exhausted:true},activities:[]}],usage:[]};
 window.engi=window.EngiMonitor.mount(root,event=>{
   if(event.type!=='scripts')return true;
   requests.push(event.session);
   return Promise.resolve({directory:event.session==='one'?'/Users/test/demo/one':'/demo/two',files:event.session==='one'?[{path:'build.sh',kind:'shell',description:'Build the project.',role:'script',roleReason:'Contains top-level executable statements'},{path:'nested/check.py',kind:'python',description:'Shared checks.',role:'library',roleReason:'Definitions only'},{path:'run.py',kind:'python',description:'Run checks.',role:'script',launch:{hasArguments:true,options:[],commands:[]}},{path:'unknown.sh',kind:'shell',role:'unknown'},{path:'make:Makefile:build',label:'build',group:'Makefile',kind:'make',description:'Build application',role:'script'}]:[]});
 },{preview:true});
 data.sessions[0].status='working';data.sessions[1].status='finished';
 window.engi.setSnapshot(data);await pause(100);
 const overview=root.querySelector('.engi-brand .engi-overview');
 const counts=[...overview.children];
 assert(counts.length===1&&counts[0].dataset.state==='working'&&counts.every(node=>node.textContent==='1'),'Menubar counters missing or out of order');
 assert(!overview.querySelector('[data-state="finished"]'),'Finished count remains');
 assert(overview.parentElement===root.querySelector('.engi-brand .engi-usage-windows').parentElement,'Counters and usage are not in the same row');
 const panel=root.querySelector('.engi-pull-request-panel');
 const tab=key=>panel.querySelector('[data-panel-tab="'+key+'"]');
 assert(tab('pull-request')&&tab('scripts'),'PR and Scripts tabs are not both available');
 assert(tab('pull-request').getAttribute('aria-selected')==='true'&&requests.length===0,'Scripts loaded before selecting the tab');
 tab('scripts').click();await pause(80);
 assert(tab('scripts').textContent.trim()==='Run','Tab was not renamed Run');
 assert(tab('scripts').getAttribute('aria-selected')==='true','Scripts tab is not selected');
 const runView=panel.querySelector('.engi-run-view'),prView=panel.querySelector('.engi-pull-request-view');
 assert(prView.hidden&&!runView.hidden&&prView.inert&&!runView.inert,'Panel did not switch to scripts');
 assert(tab('scripts').getAttribute('aria-controls')===runView.id&&runView.getAttribute('aria-labelledby')===tab('scripts').id,'Run tab has no accessible content relationship');
 assert(panel.querySelectorAll('.engi-script-row').length===4&&panel.textContent.includes('run.py')&&!panel.textContent.includes('nested/check.py'),'Script names are missing');
 assert(!panel.querySelector('.engi-pr-panel-details').getClientRects().length,'PR details remain in the scripts header');
 const groups=[...panel.querySelectorAll('.engi-run-group')];
 assert(groups.length===2&&groups[0].querySelector('h3').textContent==='scripts/'&&groups[1].querySelector('h3').textContent==='Makefile','Launcher groups missing or out of order');
 assert(groups[1].querySelector('span[data-script-path]').textContent==='build'&&groups[1].textContent.includes('Build application')&&groups[1].querySelector('[data-script-icon]').hidden,'Make target presentation is wrong');
 assert(groups.every(group=>group.tagName==='DETAILS'&&group.open),'Groups are not expandable');
 groups[0].querySelector('summary').click();assert(!groups[0].open,'Group did not collapse');
 window.engi.setSnapshot({...data,revision:2});await pause(30);assert(!groups[0].open,'Update reopened collapsed group');
 groups[0].querySelector('summary').click();assert(groups[0].open,'Group did not expand');
 const directory=panel.querySelector('.engi-scripts-directory'),toolbar=runView.querySelector('.engi-pull-request-panel-toolbar');
 assert(directory.textContent==='~/demo/one'&&directory.title==='/Users/test/demo/one','Scripts path did not abbreviate the home directory');
 assert(toolbar.contains(directory)&&!directory.hidden,'Scripts path is not beside Refresh');
 const pathBounds=directory.getBoundingClientRect(),refreshBounds=toolbar.querySelector('.engi-pr-panel-refresh').getBoundingClientRect();
 assert(Math.abs(pathBounds.top+pathBounds.height/2-refreshBounds.top-refreshBounds.height/2)<=1,'Scripts path and Refresh are not vertically aligned');

 assert(panel.textContent.includes('Build the project.')&&panel.textContent.includes('Run checks.'),'Script descriptions are missing');
 assert(!panel.querySelector('[data-script-kind]')&&!panel.textContent.includes('Shell · Script'),'Script type captions remain');
 const shellIcon=panel.querySelector('[data-script-path="build.sh"] [data-script-icon]');
 const pythonIcon=panel.querySelector('[data-script-path="run.py"] [data-script-icon]');
 assert(shellIcon?.getAttribute('aria-label')==='Shell'&&pythonIcon?.getAttribute('aria-label')==='Python'&&shellIcon.innerHTML!==pythonIcon.innerHTML,'Shell/Python icons are missing or identical');
 const direct=panel.querySelector('[data-script-path="build.sh"] [data-script-start]');
 const configured=panel.querySelector('[data-script-path="run.py"] [data-script-start]');
 assert(direct.title==='Run script'&&configured.title==='Run with parameters'&&direct.innerHTML!==configured.innerHTML,'Direct and parameterized launch icons are not distinct');
 const scriptRow=panel.querySelector('.engi-script-row');
 tab('pull-request').click();assert(!prView.hidden&&runView.hidden,'PR view did not return');
 tab('scripts').click();await pause(60);
 assert(panel.querySelector('.engi-script-row')===scriptRow&&panel.querySelector('.engi-run-view')===runView,'Switching tabs remounted Run content');
 assert(requests.length===1,'Switching tabs rereads cached scripts');
 runView.querySelector('.engi-pr-panel-refresh').click();
 assert(!directory.hidden&&directory.textContent==='~/demo/one','Refresh hid the scripts folder');
 assert(!panel.textContent.includes('Loading scripts'),'Refresh showed redundant loading text');
 await pause(80);
 assert(requests.length===2,'Refresh did not reload scripts');
 root.querySelector('.engi-session-rail [data-session="two"] .engi-open').click();await pause(80);
 assert(requests.at(-1)==='two'&&panel.querySelectorAll('.engi-script-row').length===0,'Switching sessions kept another session scripts');
 assert(panel.querySelector('.engi-scripts-note').textContent==='No launchers found','Empty script list has no explanation');
 assert(!tab('pull-request')&&tab('scripts'),'Session without a PR lost its scripts tab');
 return 'PASS: Scripts tab, selected session, lazy loading, cache, refresh and empty folder';
 """,arguments:[:],in:nil,in:.page){result in
 switch result {case .success(let value):print(value);exit(0);case .failure(let error):print(error);exit(1)}
}
}}
let check=Check();web.navigationDelegate=check
let root=URL(fileURLWithPath:#filePath).deletingLastPathComponent().deletingLastPathComponent()
web.loadFileURL(root.appendingPathComponent("src/web/index.html"),allowingReadAccessTo:root)
DispatchQueue.main.asyncAfter(deadline:.now()+20){print("Timed out");exit(1)}
app.run()
