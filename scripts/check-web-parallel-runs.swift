// Hidden WebKit fixture: interactive script terminal and process controls.
import AppKit
import WebKit
let app=NSApplication.shared;app.setActivationPolicy(.prohibited)
let web=WKWebView(frame:NSRect(x:0,y:0,width:1400,height:900))
let window=NSWindow(contentRect:web.frame,styleMask:.borderless,backing:.buffered,defer:false);window.contentView=web
final class Check:NSObject,WKNavigationDelegate{
func webView(_ web:WKWebView,didFinish navigation:WKNavigation!){
web.callAsyncJavaScript(#"""
 const pause=ms=>new Promise(resolve=>setTimeout(resolve,ms));
 const assert=(condition,message)=>{if(!condition)throw Error(message);};
 const waitFor=async(condition,message)=>{for(let i=0;i<100;i++){if(condition())return;await pause(40);}throw Error(message);};
 const root=document.getElementById('engi-ui-preview');window.engi.destroy();
 const original=window.EngiViews.createScriptTerminals;let service;
 window.EngiViews.createScriptTerminals=environment=>(service=original(environment));
 const runs=new Map(),commands=[];let serial=0;
 const snapshot=(run,cursor)=>{const bytes=new TextEncoder().encode(run.output);return {...run,output:new TextDecoder().decode(bytes.slice(cursor||0)),cursor:bytes.length,reset:cursor==null};};
 const data={sessions:[{id:'one',title:'One',status:'idle',directory:'/parallel',authoritative:true,history:{messages:[],exhausted:true},activities:[]}],usage:[]};
 window.engi=window.EngiMonitor.mount(root,event=>{
   if(event.type==='scripts')return Promise.resolve({directory:'/parallel',files:[{path:'same.py',kind:'python',role:'script'}]});
   if(event.type!=='script')return true;
   const request=event.request;commands.push(request);
   if(request.action==='list')return Promise.resolve({runs:[...runs.values()].map(run=>({...run,output:''}))});
   if(request.action==='poll')return Promise.resolve({runs:[...runs.values()].map(run=>snapshot(run,request.cursors?.[run.id]))});
   if(request.action==='start'){
     const run={id:'run-'+(++serial),session:'one',path:'same.py',phase:'running',code:null,output:'Started '+serial+'\r\n'};runs.set(run.id,run);
     return new Promise(resolve=>setTimeout(()=>resolve({runs:[snapshot(run)]}),serial===1?80:5));
   }
   const run=runs.get(request.run);assert(run,'Command targeted the script path instead of a run ID');
   if(request.action==='input')run.output+=request.data;
   if(request.action==='stop'){run.phase='exited';run.code=run.id==='run-3'?7:0;}
   if(request.action==='remove')runs.delete(request.run);
   return Promise.resolve({runs:[]});
 },{preview:true});
 window.engi.setSnapshot(data);root.querySelector('[data-panel-tab="scripts"]').click();
 await waitFor(()=>root.querySelector('.engi-run-groups [data-script-start]'),'Launcher missing');
 const launcher=root.querySelector('.engi-run-groups [data-script-start]');
 launcher.click();assert(!launcher.disabled,'Running script disables another start');launcher.click();
 const row=id=>root.querySelector('.engi-script-run[data-run-id="'+id+'"]');
 await waitFor(()=>row('run-1')&&row('run-2'),'Two concurrent starts did not create separate terminals');
 const host1=row('run-1').querySelector('[data-script-output]'),host2=row('run-2').querySelector('[data-script-output]');
 const first=service.get(host1),second=service.get(host2);
 assert(first!==second,'Two runs share xterm');
 const screen=term=>Array.from({length:term.buffer.active.length},(_,i)=>term.buffer.active.getLine(i)?.translateToString(true)||'').join(' ');
 first.input('first');second.input('second');
 await waitFor(()=>screen(first).includes('first')&&screen(second).includes('second'),'Independent input did not arrive');
 assert(!screen(first).includes('second')&&!screen(second).includes('first'),'Terminal output crossed between runs');
 assert(root.querySelector('[data-panel-tab="scripts"] [data-runs-running]').textContent==='2','Run count must include both instances');
 row('run-1').querySelector('[data-script-stop]').click();
 await waitFor(()=>!row('run-1').querySelector('[data-script-remove]').hidden,'First run did not stop');
 assert(runs.get('run-2').phase==='running'&&service.get(host2)===second,'Stopping first run disrupted second');
 launcher.click();await waitFor(()=>row('run-3'),'Third terminal missing');
 row('run-3').querySelector('[data-script-stop]').click();
 await waitFor(()=>!row('run-3').querySelector('[data-script-remove]').hidden,'Nonzero exit did not arrive');
 const counts=root.querySelector('[data-panel-tab="scripts"] .engi-run-counts');
 const phases=['running','succeeded','failed'];
 for(const phase of phases)assert(counts.querySelector('[data-runs-'+phase+']').textContent==='1'&&!counts.querySelector('[data-runs-'+phase+']').hidden,'Incorrect '+phase+' count');
 const colors=phases.map(phase=>getComputedStyle(counts.querySelector('[data-runs-'+phase+']')).color);
 assert(new Set(colors).size===3,'Run outcome colors are not distinct');
 const rail=root.querySelector('.engi-session-rail [data-session="one"] .engi-run-counts');
 for(const phase of phases)assert(rail.querySelector('[data-runs-'+phase+']').textContent==='1','Session-list outcome differs from Run tab');
 row('run-1').querySelector('[data-script-remove]').click();
 await waitFor(()=>!row('run-1')&&!service.get(host1),'First terminal was not removed');
 assert(row('run-2')&&service.get(host2)===second,'Removing first terminal removed second');
 second.input('still running');await waitFor(()=>screen(second).includes('still running'),'Remaining terminal lost input');
 assert(commands.filter(command=>command.action==='start').length===3,'Extra or missing starts');
 window.engi.destroy();window.EngiViews.createScriptTerminals=original;
 return 'PASS: concurrent same-script starts, out-of-order replies, separate xterm/input/output, counters, targeted stop and removal';
 """#,arguments:[:],in:nil,in:.page){result in
 switch result {case .success(let value):print(value);exit(0);case .failure(let error):print(error);exit(1)}
}
}}
let check=Check();web.navigationDelegate=check
let root=URL(fileURLWithPath:#filePath).deletingLastPathComponent().deletingLastPathComponent()
web.loadFileURL(root.appendingPathComponent("src/web/index.html"),allowingReadAccessTo:root)
DispatchQueue.main.asyncAfter(deadline:.now()+40){print("Timed out");exit(1)}
app.run()
