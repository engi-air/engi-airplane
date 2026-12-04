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
 const waitFor=async(condition,message)=>{for(let attempt=0;attempt<80;attempt++){if(condition())return;await pause(50);}assert(false,message);};
 const root=document.getElementById('engi-ui-preview');window.engi.destroy();
 const original=window.EngiViews.createScriptTerminals;let service;
 window.EngiViews.createScriptTerminals=environment=>(service=original(environment));
 const requests=[];let run=null,serial=0,typed='';
 const snapshot=cursor=>{const bytes=new TextEncoder().encode(run.output);return {...run,output:new TextDecoder().decode(bytes.slice(cursor||0)),cursor:bytes.length,reset:cursor==null};};
 const data={sessions:[{id:'two',title:'Unopened',status:'idle',directory:'/other',activities:[]},{id:'one',title:'One',status:'idle',directory:'/demo',pullRequest:{pull_request:{number:1,title:'Example',url:'https://github.com/example/repo/pull/1',state:'open'}},authoritative:true,history:{messages:[],exhausted:true},activities:[]}],usage:[]};
 window.engi=window.EngiMonitor.mount(root,event=>{
   if(event.type==='scripts')return Promise.resolve({directory:'/demo/scripts',files:[{path:'hello.py',kind:'python',description:'Interactive hello.',role:'script'}]});
   if(event.type!=='script')return true;
   const request=event.request;requests.push(request);
   if(request.action==='list')return Promise.resolve({runs:[{id:'existing',session:'two',path:'existing.sh',phase:'running'},...(run?[{...run,session:'one',output:''}]:[])]});
   if(request.action==='start'){
     run={id:'run-'+(++serial),path:'hello.py',phase:'running',code:null,output:'Hello!\r\nEnter a line: '};
     typed='';return Promise.resolve({runs:[snapshot()]});
   }
   if(request.action==='poll')return Promise.resolve({runs:run?[snapshot(request.cursors[run.id])]:[]});
   if(request.action==='resize'||request.action==='input_bytes')return Promise.resolve({runs:[]});
   if(request.action==='stop'){run.phase='exited';return Promise.resolve({runs:[]});}
   if(request.action==='remove'){run=null;return Promise.resolve({runs:[]});}
   if(request.action==='input'){
     if(request.data.startsWith('\x1b['))return Promise.resolve({runs:[]});
     if(request.data==='q'){run.output+='Goodbye!\r\n';run.phase='exited';run.code=0;}
     else if(request.data==='r'){typed='';run.output+='\r\nEnter a line: ';}
     else if(request.data==='\x7f'){typed=typed.slice(0,-1);run.output+='\b \b';}
     else if(request.data==='\r')run.output+='\r\nYou entered: '+typed+'\r\nr retry, q quit: ';
     else {typed+=request.data;run.output+=request.data;}
     return new Promise(resolve=>setTimeout(()=>resolve({runs:[]}),20));
   }
 },{preview:true});
 window.engi.setSnapshot(data);root.querySelector('.engi-session-rail [data-session="one"] .engi-open').click();root.querySelector('[data-panel-tab="scripts"]').click();await waitFor(()=>root.querySelector('[data-script-start]'),'Script row did not load');
 await waitFor(()=>root.querySelector('.engi-session-rail [data-session="two"] [data-runs-running]')?.textContent==='1','Unopened session did not discover existing runs');
 assert(!requests.some(request=>request.action==='poll'&&request.session==='two'),'Discovery loaded unopened terminal output');
 const row=root.querySelector('.engi-script-row');row.querySelector('[data-script-start]').click();
 await waitFor(()=>service.get(root.querySelector('.engi-script-runs [data-script-output]'))?.buffer.active.getLine(1)?.translateToString(true).includes('Enter a line:'),'Terminal did not start');
 let terminalRow=root.querySelector('.engi-script-run');
 const host=terminalRow.querySelector('[data-script-output]'),term=service.get(host);
 assert(!row.querySelector('[data-script-stop]')&&!row.querySelector('[data-script-output]'),'Launcher still contains process controls');
 assert(terminalRow.querySelector('[data-script-remove]').hidden,'Running terminal offers removal');
 const tabCounts=()=>root.querySelector('[data-panel-tab="scripts"] .engi-run-counts');
 const railCounts=()=>root.querySelector('.engi-session-rail [data-session="one"] .engi-run-counts');
 assert(tabCounts()?.querySelector('[data-runs-running]').textContent==='1','Run tab has no running count');
 assert(railCounts()?.querySelector('[data-runs-running]').textContent==='1','Session list has no running count');
 assert(getComputedStyle(tabCounts().querySelector('[data-runs-running]')).color!==getComputedStyle(tabCounts().querySelector('[data-runs-succeeded]')).color,'Running count is not green');
 const screen=()=>Array.from({length:term.buffer.active.length},(_,i)=>term.buffer.active.getLine(i)?.translateToString(true)||'').join('\n');
 const caret=()=>term.buffer.active.cursorX;
 assert(host.getBoundingClientRect().top>terminalRow.querySelector('.engi-script-run-heading').getBoundingClientRect().bottom,'Terminal is not beneath its heading');
 assert(terminalRow.getBoundingClientRect().top<row.getBoundingClientRect().top,'Terminal is not above launchers');
 term.focus();const editor=term.textarea;
 term.input('Привет');await waitFor(()=>screen().includes('Привет'),'Cyrillic echo did not arrive');const x=caret();
 term.input('\x7f');await waitFor(()=>caret()===x-1,'Cyrillic Backspace lost cursor position');
 term.input('т');await waitFor(()=>caret()===x,'Retyping lost cursor position');
 term.input('\r');await waitFor(()=>screen().includes('You entered: Привет'),'Line did not reach script');
 assert(term.textarea===editor&&document.activeElement===editor,'Output refresh replaced or blurred input');
 root.querySelector('[data-panel-tab="pull-request"]').click();
 const priorPolls=requests.filter(request=>request.action==='poll').length;
 await waitFor(()=>requests.filter(request=>request.action==='poll').length>priorPolls,'Running terminal stopped polling outside Run');
 root.querySelector('[data-panel-tab="scripts"]').click();
 root.querySelector('[data-panel-tab="pull-request"]').click();
 root.querySelector('[data-panel-tab="scripts"]').click();await pause(100);
 assert(service.get(host)===term&&term.textarea===editor&&screen().includes('You entered: Привет'),'Tab switch remounted the terminal or lost its output');
 term.focus();
 run.output+='\x1b[?1049h\x1b[2J\x1b[H\x1b[1;32mTUI\x1b[0m\x1b[2;4Hitem';
 await waitFor(()=>term.buffer.active.type==='alternate'&&term.buffer.active.getLine(1)?.translateToString(true)==='   item','Alternate-screen TUI did not render');
 assert(term.buffer.active.cursorX===7&&term.buffer.active.cursorY===1,'TUI cursor coordinates are wrong');
 assert(term.buffer.active.getLine(0).getCell(0).isBold()&&term.buffer.active.getLine(0).getCell(0).getFgColor()===2,'TUI formatting is missing');
 run.output+='\x1b[?1000h\x1b[?1006h';await waitFor(()=>term.modes.mouseTrackingMode!=='none','TUI mouse mode was not enabled');
 const surface=host.querySelector('.xterm-screen'),bounds=surface.getBoundingClientRect();
 surface.dispatchEvent(new MouseEvent('mousedown',{bubbles:true,button:0,buttons:1,clientX:bounds.left+10,clientY:bounds.top+10}));
 document.dispatchEvent(new MouseEvent('mouseup',{bubbles:true,button:0,clientX:bounds.left+10,clientY:bounds.top+10}));
 await waitFor(()=>requests.some(request=>request.action==='input'&&request.data.startsWith('\x1b[<')),'Mouse event did not reach PTY');
 const oldRows=term.rows;host.style.height='360px';
 await waitFor(()=>term.rows>oldRows&&requests.some(request=>request.action==='resize'&&request.rows===term.rows&&request.columns===term.cols),'Terminal resize did not reach PTY');
 run.output+='\x1b[?1000l\x1b[?1049l';await waitFor(()=>term.buffer.active.type==='normal'&&screen().includes('You entered: Привет'),'Leaving TUI did not restore normal screen');
 term.input('q');await waitFor(()=>terminalRow.querySelector('[data-script-status]').textContent==='Exited · 0','Exit did not arrive');
 assert(!terminalRow.querySelector('[data-script-remove]').hidden,'Exited terminal has no remove button');
 assert(tabCounts()?.querySelector('[data-runs-succeeded]').textContent==='1'&&tabCounts().querySelector('[data-runs-running]').hidden,'Run tab did not update stopped count');
 assert(railCounts()?.querySelector('[data-runs-succeeded]').textContent==='1','Session list did not update stopped count');
 terminalRow.querySelector('[data-script-remove]').click();
 await waitFor(()=>!root.querySelector('.engi-script-run')&&!service.get(host),'Remove did not dispose terminal');
 assert(!tabCounts()&&!railCounts(),'Removed terminal retained counters');
 await pause(350);window.engi.setSnapshot(data);await pause(100);
 assert(!root.querySelector('.engi-script-run')&&!row.querySelector('[data-script-start]').hidden,'Removed terminal reappeared or Run disappeared');
 row.querySelector('[data-script-start]').click();await waitFor(()=>run?.id==='run-2','Restart did not arrive');
 terminalRow=root.querySelector('.engi-script-run');terminalRow.querySelector('[data-script-stop]').click();await waitFor(()=>terminalRow.querySelector('[data-script-status]').textContent==='Stopped','Stop did not arrive');
 const count=requests.length;window.engi.destroy();await pause(350);
 assert(requests.length===count&&!service.get(host),'Destroy did not dispose xterm/polling');
 return 'PASS: xterm PTY input, Unicode/Backspace, focus, alternate-screen TUI, mouse, resize, exit and disposal';
 """#,arguments:[:],in:nil,in:.page){result in
 switch result {case .success(let value):print(value);exit(0);case .failure(let error):print(error);exit(1)}
}
}}
let check=Check();web.navigationDelegate=check
let root=URL(fileURLWithPath:#filePath).deletingLastPathComponent().deletingLastPathComponent()
web.loadFileURL(root.appendingPathComponent("src/web/index.html"),allowingReadAccessTo:root)
DispatchQueue.main.asyncAfter(deadline:.now()+40){print("Timed out");exit(1)}
app.run()
