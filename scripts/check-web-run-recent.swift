// Recent launchers are bounded, persistent and scoped to the selected directory.
import AppKit
import WebKit
let app=NSApplication.shared;app.setActivationPolicy(.prohibited)
let web=WKWebView(frame:NSRect(x:0,y:0,width:1400,height:900))
let window=NSWindow(contentRect:web.frame,styleMask:.borderless,backing:.buffered,defer:false);window.contentView=web
final class Check:NSObject,WKNavigationDelegate{
func webView(_ web:WKWebView,didFinish navigation:WKNavigation!){
web.callAsyncJavaScript("""
 const pause=()=>new Promise(resolve=>setTimeout(resolve,40));
 const assert=(condition,message)=>{if(!condition)throw Error(message);};
 const root=document.getElementById('engi-ui-preview');window.engi.destroy();
 localStorage.removeItem('engi.recentLaunchers.v1');
 const terminals=window.EngiViews.createScriptTerminals;
 window.EngiViews.createScriptTerminals=()=>({update(){},prune(){},remove(){},dispose(){}});
 let serial=0,fail=false,lastArgs=null;
 const files=Array.from({length:7},(_,index)=>({path:'hello-'+index+'.sh',kind:'shell',role:'script',description:'Script '+index}));
 const data={sessions:[{id:'one',title:'One',status:'idle',directory:'/project',fullDirectory:'/project',authoritative:true,history:{messages:[],exhausted:true},activities:[]}],usage:[]};
 const reply=event=>{
   if(event.type==='scripts')return Promise.resolve({directory:data.sessions[0].directory,files});
   if(event.type==='script'&&event.request.action==='start'){
     if(fail)return Promise.reject(Error('Start failed'));
     lastArgs=event.request.args;
     return Promise.resolve({runs:[{id:'run-'+(++serial),path:event.request.path,session:event.request.session,phase:'exited',code:0,output:'',raw:'',cursor:0,reset:true}]});
   }
   if(event.type==='script')return Promise.resolve({runs:[]});
   return true;
 };
 const mount=async()=>{
   window.engi=window.EngiMonitor.mount(root,reply,{preview:true});window.engi.setSnapshot(data);
   root.querySelector('[data-panel-tab="scripts"]').click();
   for(let i=0;i<80&&!root.querySelector('.engi-run-groups [data-script-start]');i++)await pause();
 };
 const recent=()=>[...root.querySelectorAll('.engi-run-recent .engi-script-row')].map(row=>row.dataset.scriptPath);
 const launch=async index=>{
   root.querySelector('.engi-run-groups [data-script-path="hello-'+index+'.sh"] [data-script-start]').click();await pause();
 };
 await mount();assert(!recent().length,'Recent starts nonempty');
 for(let index=0;index<7;index++)await launch(index);
 assert(recent().join(',')==='hello-6.sh,hello-5.sh,hello-4.sh,hello-3.sh,hello-2.sh','Recent must contain the last five different launchers: '+recent());
 assert(root.querySelector('.engi-scripts-panel').firstElementChild.classList.contains('engi-script-runs') && root.querySelector('.engi-script-runs').nextElementSibling.classList.contains('engi-run-recent'),'Run order must be terminals, Recent, other launchers');
 await launch(4);
 assert(recent().join(',')==='hello-4.sh,hello-6.sh,hello-5.sh,hello-3.sh,hello-2.sh','Relaunch did not reorder/deduplicate Recent');
 fail=true;await launch(0);fail=false;
 assert(!recent().includes('hello-0.sh'),'Failed launch entered Recent');
 root.querySelector('.engi-run-recent [data-script-path="hello-2.sh"] [data-script-start]').click();await pause();
 assert(recent()[0]==='hello-2.sh','Recent row cannot launch a script');
 window.engi.destroy();await mount();
 assert(recent()[0]==='hello-2.sh'&&recent().length===5,'Recent was not restored after remount');
 files[2].launch={hasArguments:true,options:[],commands:[]};
 root.querySelector('.engi-run-view .engi-pr-panel-refresh').click();await pause();
 await launch(2);
 const extra=root.querySelector('.engi-run-groups [data-script-path="hello-2.sh"] [data-extra]');
 assert(extra,'Parameterized launcher did not open its form');
 extra.value="--mode 'two words' ''";extra.dispatchEvent(new Event('input',{bubbles:true}));
 await launch(2);
 assert(JSON.stringify(lastArgs)===JSON.stringify(['--mode','two words','']),'Launch arguments were not parsed');
 assert(root.querySelector('.engi-run-recent [data-script-arguments]').textContent.includes('two words'),'Recent does not show saved parameters');
 window.engi.destroy();data.sessions[0].id='new-session';await mount();
 assert(recent()[0]==='hello-2.sh','Another session in the same folder lost Recent');
 const repeat=root.querySelector('.engi-run-recent [data-script-path="hello-2.sh"] [data-script-start]');
 assert(repeat.title==='Run with parameters','Recent should offer the parameter panel');
 lastArgs=null;repeat.click();await pause();
 assert(lastArgs===null,'Recent started before confirming parameters');
 const restoredExtra=root.querySelector('.engi-run-recent [data-extra]');
 assert(restoredExtra?.value===extra.value,'Recent did not restore the last parameter form across sessions');
 assert(!root.querySelector('.engi-run-groups .engi-script-options'),'Recent also opened the regular launcher form');
 restoredExtra.value="--mode 'edited words'";restoredExtra.dispatchEvent(new Event('input',{bubbles:true}));
 repeat.click();await pause();
 assert(JSON.stringify(lastArgs)===JSON.stringify(['--mode','edited words']),'Confirm did not start with the edited parameters');
 data.sessions[0].fullDirectory=data.sessions[0].directory='/other';window.engi.setSnapshot(data);await pause();await pause();
 assert(!recent().length,'Different project inherited recent launchers');
 window.engi.destroy();window.EngiViews.createScriptTerminals=terminals;
 localStorage.removeItem('engi.recentLaunchers.v1');
 return 'PASS: five recent launchers, MRU order, deduplication, retry, saved argument boundaries, failed starts, persistence, cross-session reuse and project isolation';
 """,arguments:[:],in:nil,in:.page){result in
 switch result {case .success(let value):print(value);exit(0);case .failure(let error):print(error);exit(1)}
}
}}
let check=Check();web.navigationDelegate=check
let root=URL(fileURLWithPath:#filePath).deletingLastPathComponent().deletingLastPathComponent()
web.loadFileURL(root.appendingPathComponent("src/web/index.html"),allowingReadAccessTo:root)
DispatchQueue.main.asyncAfter(deadline:.now()+20){print("Timed out");exit(1)}
app.run()
