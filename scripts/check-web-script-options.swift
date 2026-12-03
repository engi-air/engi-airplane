// Hidden WebKit fixture: script command and argument form.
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
 const requests=[];let run=null;
 const flag=(id,name,extra={})=>({id,name,flags:[name],takesValue:false,minValues:0,maxValues:0,choices:[],command:[],...extra});
 const value=(id,name,extra={})=>flag(id,name,{takesValue:true,minValues:1,maxValues:1,...extra});
 const schema={hasArguments:true,commandRequired:true,commands:[{path:['run'],help:'Run checks'}],options:[
   flag('verbose','--verbose',{exclusive:'verbosity'}),flag('quiet','--quiet',{exclusive:'verbosity'}),
   value('mode','--mode',{choices:['fast','safe'],defaultValue:'safe'}),
   value('file','file',{flags:[],required:true,command:['run']}),
   value('count','--count',{required:true,valueType:'int',command:['run']})
 ]};
 const data={sessions:[{id:'one',title:'One',status:'idle',directory:'/demo',authoritative:true,history:{messages:[],exhausted:true},activities:[]}],usage:[]};
 window.engi=window.EngiMonitor.mount(root,event=>{
   if(event.type==='scripts')return Promise.resolve({directory:'/demo/scripts',files:[{path:'options.py',kind:'python',role:'script',launch:schema}]});
   if(event.type==='script'){
     requests.push(event.request);
     if(event.request.action==='start'){
       run={id:'run',path:'options.py',phase:'exited',output:'Done',cursor:4,reset:true,code:0};return Promise.resolve({runs:[run]});
     }
     return Promise.resolve({runs:run?[{...run,output:'',reset:false}]:[]});
   }
   return true;
 },{preview:true});
 window.engi.setSnapshot(data);await pause(150);
 const row=root.querySelector('.engi-script-row');row.querySelector('[data-script-start]').click();await pause(60);
 const launchToggle=row.querySelector('[data-script-start]');
 const cancel=row.querySelector('[data-script-cancel]');
 assert(launchToggle.title==='Run script'&&!cancel.hidden,'Open launch panel did not show Run and Cancel');
 assert(launchToggle.getBoundingClientRect().right<=cancel.getBoundingClientRect().left,'Cancel is not right of Run');
 cancel.click();await pause(40);
 assert(!row.querySelector('form.engi-script-options')&&launchToggle.title==='Run with parameters'&&!requests.some(request=>request.action==='start'),'Top Cancel did not close the panel without running');
 launchToggle.click();await pause(40);
 const form=row.querySelector('form.engi-script-options');
 assert(form&&!requests.some(request=>request.action==='start'),'Run did not open the launch panel first');
 assert(launchToggle.disabled,'Required command did not block launch');
 const command=form.querySelector('[data-command-choice]');command.value='run';command.dispatchEvent(new Event('change',{bubbles:true}));
 const toggle=(id,checked)=>{const checkbox=form.querySelector('[data-option="'+id+'"] [data-enabled]');checkbox.checked=checked;checkbox.dispatchEvent(new Event('change',{bubbles:true}));};
 toggle('verbose',true);toggle('quiet',true);
 assert(!form.querySelector('[data-option="verbose"] [data-enabled]').checked,'Exclusive options were both enabled');
 toggle('verbose',true);toggle('mode',true);
 const mode=form.querySelector('[data-option="mode"] select');mode.value='fast';mode.dispatchEvent(new Event('change',{bubbles:true}));
 const file=form.querySelector('[aria-label="file"]');file.focus();file.value='two words.py';file.dispatchEvent(new Event('input',{bubbles:true}));
 assert(form.querySelector('[aria-label="file"]')===file&&document.activeElement===file,'Editing arguments replaced or blurred its field');
 assert(launchToggle.disabled,'Missing integer did not block launch');
 const count=form.querySelector('[aria-label="--count"]');count.value='2';count.dispatchEvent(new Event('input',{bubbles:true}));
 const extra=form.querySelector('[data-extra]');extra.value='--tag "two words"';extra.dispatchEvent(new Event('input',{bubbles:true}));
 assert(!launchToggle.disabled&&form.querySelector('[data-preview]').textContent.includes("'two words.py'"),'Valid arguments did not enable reviewed launch');
 assert(!form.querySelector('button'),'Launch panel still contains Run/Cancel buttons');
 launchToggle.click();await pause(100);
 const start=requests.find(request=>request.action==='start');
 assert(JSON.stringify(start.args)===JSON.stringify(['--verbose','--mode','fast','run','two words.py','--count','2','--tag','two words']),'Launch argv is wrong: '+JSON.stringify(start));
 assert(!row.querySelector('form.engi-script-options'),'Launch panel remained after running');
 row.querySelector('[data-script-start]').click();await pause(40);row.querySelector('[data-script-cancel]').click();
 assert(!row.querySelector('form.engi-script-options')&&requests.filter(request=>request.action==='start').length===1,'Cancel launched a process');
 window.engi.destroy();
 return 'PASS: script launch options, commands, flags, exclusive choices, values, validation, focus, argv and cancel';
 """,arguments:[:],in:nil,in:.page){result in
 switch result {case .success(let value):print(value);exit(0);case .failure(let error):print(error);exit(1)}
}
}}
let check=Check();web.navigationDelegate=check
let root=URL(fileURLWithPath:#filePath).deletingLastPathComponent().deletingLastPathComponent()
web.loadFileURL(root.appendingPathComponent("src/web/index.html"),allowingReadAccessTo:root)
DispatchQueue.main.asyncAfter(deadline:.now()+20){print("Timed out");exit(1)}
app.run()
