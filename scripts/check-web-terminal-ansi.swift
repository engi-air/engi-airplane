// Hidden WebKit fixture: styled ANSI output preserves text and PTY cursor semantics.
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
 const esc='\x1b[';
 let raw=esc+'31mred'+esc+'0m plain\r\n'+esc+'91mbright'+esc+'0m\r\n'+
   esc+'38;5;196mindexed'+esc+'0m '+esc+'38;5;244mgray'+esc+'0m\r\n'+
   esc+'38;2;12;34;56;48;2;1;2;3mRGB'+esc+'0m\r\n'+
   esc+'1;3;4;9mstyled'+esc+'22;23;24;29m reset\r\n'+
   esc+'32m<img src=x onerror=alert(1)>'+esc+'0m\r\n'+esc+'38:2::7:8:9mcolon'+esc+'0m\r\nPrompt: ';
 const state={sessions:[{id:'one',title:'One',status:'idle',directory:'/demo',authoritative:true,history:{messages:[],exhausted:true},activities:[]}],usage:[]};
 window.engi=window.EngiMonitor.mount(root,event=>{
   if(event.type==='scripts')return Promise.resolve({directory:'/demo/scripts',files:[{path:'colors.py',kind:'python',role:'script'}]});
   if(event.type==='script'&&event.request.action==='poll'){
     const cursor=event.request.cursors.colors,bytes=new TextEncoder().encode(raw);
     return Promise.resolve({runs:[{id:'colors',path:'colors.py',phase:'running',output:new TextDecoder().decode(bytes.slice(cursor||0)),cursor:bytes.length,reset:cursor==null}]});
   }
   return Promise.resolve({runs:[]});
 },{preview:true});
 window.engi.setSnapshot(state);
 let host,term;
 const cellFor=text=>{if(!term)return null;for(let i=0;i<term.buffer.active.length;i++){const line=term.buffer.active.getLine(i),index=line.translateToString(true).indexOf(text);if(index>=0)return line.getCell(index);}return null;};
 await waitFor(()=>{host=root.querySelector('[data-script-output]');term=host&&service.get(host);return cellFor('Prompt: ');},'ANSI output did not arrive');
 assert(cellFor('red').isFgPalette()&&cellFor('red').getFgColor()===1,'Standard color failed');
 assert(cellFor('bright').getFgColor()===9,'Bright color failed');
 assert(cellFor('indexed').getFgColor()===196&&cellFor('gray').getFgColor()===244,'256 color palette failed');
 assert(cellFor('RGB').isFgRGB()&&cellFor('RGB').getFgColor()===0x0c2238&&cellFor('RGB').getBgColor()===0x010203,'RGB foreground/background failed');
 const styled=cellFor('styled');assert(styled.isBold()&&styled.isItalic()&&styled.isUnderline()&&styled.isStrikethrough(),'Text attributes failed');
 const reset=cellFor(' reset');assert(!reset.isBold()&&!reset.isItalic()&&!reset.isUnderline()&&!reset.isStrikethrough(),'Individual reset failed');
 assert(cellFor(' plain').isFgDefault(),'SGR reset leaked color');
 assert(cellFor('colon').getFgColor()===0x070809,'Colon RGB failed');
 assert(!host.querySelector('img')&&cellFor('<img src=x'),'Terminal interpreted text as HTML');
 raw+='\x1b[38;2;1;';await pause(350);raw+='2;3mchunk'+esc+'0m';
 await waitFor(()=>cellFor('chunk'),'Split ANSI sequence did not complete');
 assert(cellFor('chunk').getFgColor()===0x010203,'Split RGB style failed');
 raw+='\r\n'+esc+'31mabc\b \b';await waitFor(()=>term.buffer.active.cursorX===2,'Backspace cursor failed');
 raw+=esc+'32mc';await waitFor(()=>term.buffer.active.cursorX===3,'Overwrite failed');
 const current=()=>term.buffer.active.getLine(term.buffer.active.baseY+term.buffer.active.cursorY);
 assert(current().getCell(0).getFgColor()===1&&current().getCell(2).getFgColor()===2,'Overwrite damaged cell colors');
 raw+='\r'+esc+'34mabc';await waitFor(()=>current().getCell(0).getFgColor()===4&&current().getCell(2).getFgColor()===4,'Color-only overwrite failed');
 window.engi.destroy();
 return 'PASS: xterm ANSI basic/bright/256/RGB, attributes, resets, split sequences, safe text and cursor edits';
 """#,arguments:[:],in:nil,in:.page){result in
 switch result {case .success(let value):print(value);exit(0);case .failure(let error):print(error);exit(1)}
}
}}
let check=Check();web.navigationDelegate=check
let root=URL(fileURLWithPath:#filePath).deletingLastPathComponent().deletingLastPathComponent()
web.loadFileURL(root.appendingPathComponent("src/web/index.html"),allowingReadAccessTo:root)
DispatchQueue.main.asyncAfter(deadline:.now()+20){print("Timed out");exit(1)}
app.run()
