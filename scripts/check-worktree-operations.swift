// Exercise real repository buttons and confirmation UI without executing Git.
import AppKit
import WebKit
let app=NSApplication.shared;app.setActivationPolicy(.prohibited)
let web=WKWebView(frame:NSRect(x:0,y:0,width:460,height:844))
let window=NSWindow(contentRect:web.frame,styleMask:.borderless,backing:.buffered,defer:false);window.contentView=web
final class Check:NSObject,WKNavigationDelegate {
func webView(_ web:WKWebView,didFinish navigation:WKNavigation!) {
web.callAsyncJavaScript("""
 const pause=ms=>new Promise(resolve=>setTimeout(resolve,ms)),assert=(ok,text)=>{if(!ok)throw Error(text);};
 const root=document.getElementById('engi-ui-preview');window.engi.destroy();const commands=[];
 let snapshot={animate:false,sessions:[],usage:[],repositoryEntries:[{id:'wt',kind:'worktree',title:'feature',repository:'/demo',repositoryName:'Demo',directory:'/demo-feature',branch:'feature',worktree:{available:true,locked:false,local:{dirty:true,ahead:1,added:3,removed:2,binaryFiles:[]}},pullRequests:[{number:7,title:'Merged change',url:'https://github.com/example/demo/pull/7',base:'main',state:'merged',draft:false}]}]};
 const plan={id:'bound-plan',candidate:'wt',operation:'commit',title:'Commit changes',path:'/demo-feature',branch:'feature',head:'abc',files:[{path:'src/main.rs',status:' M'}],choices:[{id:'commit',title:'Commit reviewed changes',destructive:false}],messageRequired:true};
 window.engi=window.EngiMonitor.mount(root,event=>{commands.push(event);},{live:true,settings:false});window.engi.setSnapshot(snapshot);await pause(50);
 root.querySelector('[data-repository-toggle]').click();root.querySelector('[data-operation="commit"]').click();assert(commands.at(-1).type==='repository-action'&&commands.at(-1).request.candidate==='wt'&&commands.at(-1).request.operation==='commit','Commit skipped the server preview');
 assert(!root.querySelector('dialog.engi-repository-operation').open,'Frontend fabricated a live plan');
 snapshot={...snapshot,repositoryAction:{phase:'preview',plan}};window.engi.setSnapshot(snapshot);await pause(40);
 const dialog=root.querySelector('dialog.engi-repository-operation');assert(dialog.open&&dialog.textContent.includes('src/main.rs'),'Confirmed file list missing');
 assert(dialog.querySelector('[data-repository-choice]').disabled,'Empty commit message allowed');
 const input=dialog.querySelector('textarea');input.value='Reviewed change';input.dispatchEvent(new Event('input',{bubbles:true}));
 assert(!dialog.querySelector('[data-repository-choice]').disabled,'Commit message did not enable confirmation');
 window.engi.setSnapshot(snapshot);assert(dialog.querySelector('textarea')===input&&input.value==='Reviewed change','Snapshot replaced the commit editor');
 dialog.querySelector('[data-repository-choice]').click();assert(commands.at(-1).request.action==='confirm'&&commands.at(-1).request.id==='bound-plan'&&commands.at(-1).request.message==='Reviewed change','Confirmation was not bound to the server plan');
 window.engi.setSnapshot({...snapshot,repositoryAction:{phase:'running',plan}});assert(dialog.querySelector('[data-repository-cancel]').disabled&&!dialog.querySelector('[data-repository-choice]'),'Execution controls were still active');
 window.engi.setSnapshot({...snapshot,repositoryAction:{phase:'done',message:'Reviewed files staged',error:'Commit failed'}});assert(dialog.textContent.includes('Reviewed files staged')&&dialog.textContent.includes('Commit failed'),'Partial result was lost');dialog.querySelector('[data-repository-cancel]').click();assert(commands.at(-1).request.action==='cancel','Close did not dismiss operation state');
 window.engi.setSnapshot({...snapshot,repositoryAction:{phase:''}});assert(!dialog.open,'Finished operation dialog did not close');
 assert(root.querySelector('.engi-header-pr-status .is-pr-merged[aria-label="Merged"]'),'Closed/merged state was hidden');
 window.engi.destroy();window.engi=window.EngiMonitor.mount(root,()=>{}, {preview:true});window.engi.setSnapshot(snapshot);
 root.querySelector('[data-repository-toggle]').click();root.querySelector('[data-operation="discard"]').click();const mock=root.querySelector('dialog.engi-repository-operation');assert(mock.open&&mock.querySelectorAll('[data-repository-choice]').length===2,'Discard scopes not available in prototype');mock.querySelector('[data-repository-cancel]').click();assert(!mock.open,'Prototype cancel failed');
 return 'PASS: server-bound confirmation, reviewed files, message validation, stable editor, running lockout, partial outcome, merged state and mock discard scopes';
""",arguments:[:],in:nil,in:.page){result in switch result {case .success(let value):print(value);exit(0);case .failure(let error):print("FAIL \(error)");exit(1)}}
}}
let check=Check();web.navigationDelegate=check
let root=URL(fileURLWithPath:FileManager.default.currentDirectoryPath,isDirectory:true)
web.loadFileURL(root.appendingPathComponent("src/web/index.html"),allowingReadAccessTo:root)
DispatchQueue.main.asyncAfter(deadline:.now()+20){print("Timed out");exit(1)}
app.run()
