// Hidden local WebKit fixture: directions follow live layout rather than DOM order.
import AppKit
import WebKit
let app=NSApplication.shared;app.setActivationPolicy(.prohibited)
let web=WKWebView(frame:NSRect(x:0,y:0,width:460,height:844))
let window=NSWindow(contentRect:web.frame,styleMask:.borderless,backing:.buffered,defer:false);window.contentView=web
final class Check:NSObject,WKNavigationDelegate {
func webView(_ web:WKWebView,didFinish navigation:WKNavigation!) {
web.callAsyncJavaScript("""
const root=document.getElementById('engi-ui-preview');window.engi.destroy();
const commands=[];window.engi=window.EngiMonitor.mount(root,event=>commands.push(event),{preview:true});
window.engi.setSnapshot({animate:false,sessions:[],usage:[]});
const group=document.createElement('div');root.querySelector('.engi-product').append(group);
const make=(name,x,y)=>{const button=document.createElement('button');button.type='button';button.className='engi-action';button.textContent=name;Object.assign(button.style,{position:'fixed',left:x+'px',top:y+'px',width:'80px',height:'40px',margin:'0'});group.append(button);return button;};
const a=make('Start',20,200),far=make('Far',20,500),right=make('Right',140,200),near=make('Near',20,280);
const press=(node,key)=>{node.focus({preventScroll:true});const event=new KeyboardEvent('keydown',{key,bubbles:true,cancelable:true});node.dispatchEvent(event);return event;};
press(a,'ArrowDown');if(document.activeElement!==near)throw Error('Down used source order rather than the nearest row');
press(a,'ArrowRight');if(document.activeElement!==right)throw Error('Right did not select the adjacent control');
press(near,'ArrowUp');if(document.activeElement!==a)throw Error('Up selected wrong column');
press(right,'ArrowLeft');if(document.activeElement!==a)throw Error('Left selected wrong row');
press(a,'ArrowLeft');if(document.activeElement!==a)throw Error('Focus wrapped at the boundary');
near.disabled=true;press(a,'ArrowDown');if(document.activeElement!==far)throw Error('Disabled control not skipped');
near.disabled=false;near.style.left='250px';near.style.top='500px';right.style.left='20px';right.style.top='280px';
press(a,'ArrowDown');if(document.activeElement!==right)throw Error('Changed layout was not remeasured');
const editor=document.createElement('textarea');editor.className='engi-compose-input';editor.value='first\\nsecond';group.append(editor);
Object.assign(editor.style,{position:'fixed',left:'20px',top:'600px',width:'80px',height:'40px'});
editor.setSelectionRange(2,2);const arrow=press(editor,'ArrowUp');if(arrow.defaultPrevented||document.activeElement!==editor)throw Error('Arrow stole the text editor caret');
const send=make('Send',20,550);send.dataset.focus='compose-send';send.tabIndex=-1;
editor.value='';const emptyArrow=press(editor,'ArrowUp');if(!emptyArrow.defaultPrevented||document.activeElement!==far)throw Error('Empty editor did not navigate or selected composer Send');
// The next row/column wins, then perpendicular proximity within that group.
const backgroundButtons = [...root.querySelectorAll('button:enabled')].filter(button => !group.contains(button));
for (const button of backgroundButtons) button.disabled = true;
for (const direction of ['ArrowLeft', 'ArrowRight', 'ArrowUp', 'ArrowDown']) {
  for (const element of group.children) element.hidden = true;
  const horizontal = direction === 'ArrowLeft' || direction === 'ArrowRight';
  const backwards = direction === 'ArrowLeft' || direction === 'ArrowUp';
  const sourceForward = backwards ? 370 : 20;
  const anchorForward = backwards ? 20 : 370;
  const nearForward = backwards ? 240 : 150;
  const place = (name, forward, cross) => {
    const element = make(name, horizontal ? forward : cross, horizontal ? cross : forward);
    element.style.width = '40px';
    element.style.height = '40px';
    return element;
  };
  const source = place('Source', sourceForward, 200);
  const farAligned = place('Far aligned', anchorForward, 200);
  const anchor = place('Nearest row anchor', nearForward, 280);
  press(source, direction);
  if (document.activeElement !== (horizontal ? farAligned : anchor)) throw Error(direction + ' selected the wrong row/column');
  if (horizontal) farAligned.hidden = true;
  const overlapping = place('Same row closer across', nearForward + (backwards ? -25 : 25), horizontal ? 245 : 225);
  press(source, direction);
  if (document.activeElement !== overlapping) throw Error(direction + ' did not choose the nearest perpendicular control in the anchor row/column');
  const outside = place('Transitive overlap only', nearForward + (backwards ? -50 : 50), horizontal ? 240 : 200);
  press(source, direction);
  if (document.activeElement !== overlapping) throw Error(direction + ' grew the group transitively');
  overlapping.disabled = true;
  press(source, direction);
  if (document.activeElement !== anchor) throw Error(direction + ' failed to skip a disabled group member');
  anchor.disabled = true;
  press(source, direction);
  if (document.activeElement !== outside) throw Error(direction + ' did not advance to the next available row/column');
  for (const element of group.children) element.hidden = true;
  const usageSource = place('Usage fallback source', sourceForward, 200);
  const regular = place('Regular candidate', anchorForward, 260);
  const usage = document.createElement('div');
  usage.className = 'engi-usage-windows';
  group.append(usage);
  const usageButton = place('Usage candidate', nearForward, 200);
  usage.append(usageButton);
  press(usageSource, direction);
  if (document.activeElement !== regular) throw Error(direction + ' preferred usage over another directional candidate');
  regular.disabled = true;
  press(usageSource, direction);
  if (document.activeElement !== usageButton) throw Error(direction + ' did not fall back to usage');
  regular.disabled = false;
  regular.style[horizontal ? 'left' : 'top'] = (backwards ? 430 : 0) + 'px';
  press(usageSource, direction);
  if (document.activeElement !== usageButton) throw Error(direction + ' let a candidate in the opposite direction block usage');
  const reverse = {ArrowLeft: 'ArrowRight', ArrowRight: 'ArrowLeft', ArrowUp: 'ArrowDown', ArrowDown: 'ArrowUp'}[direction];
  regular.hidden = true;
  press(usageButton, reverse);
  if (document.activeElement !== usageSource) throw Error(direction + ' could not leave usage');
}
for (const button of backgroundButtons) button.disabled = false;
group.remove();
window.engi.setSnapshot({animate:false,sessions:[{id:'session',title:'Session',app:'Test',status:'idle',directory:'/demo',expanded:false,activities:[]}],usage:[]});
const header=root.querySelector('.engi-open');press(header,'ArrowRight');
if(header.getAttribute('aria-expanded')!=='false'||commands.some(event=>event.type==='expansion'))throw Error('Right expanded the header instead of navigating');
const dots=root.querySelector('.engi-session-menu-toggle');
press(dots,'ArrowLeft');if(document.activeElement!==header)throw Error('Left from session dots did not select the title');
press(header,'ArrowUp');if(!document.activeElement.matches('.engi-tools button'))throw Error('Toolbar buttons are not arrow-focusable');
// Fixed toolbar is unavailable until the main list reaches its top.
const list=root.querySelector('.engi-list');
const spacer=document.createElement('div');spacer.style.height='1800px';list.append(spacer);
list.scrollTop=10;
if(list.scrollTop<2)throw Error('List scroll fixture failed');
press(header,'ArrowUp');
if(document.activeElement.closest('.engi-brand'))throw Error('Jumped to the fixed toolbar before scrolling to the top');
if(list.scrollTop>1)throw Error('Up at the first content control did not reach the top');
press(header,'ArrowUp');
if(!document.activeElement.matches('.engi-tools button'))throw Error('Toolbar unavailable after scrolling to the top');
return 'PASS: fixed header scroll gate, same-row horizontal priority, four directions, row/column groups, usage fallback and exit, forward row/column priority, perpendicular selection, disabled controls, live layout, editor keys and header navigation';
""",arguments:[:],in:nil,in:.page) { result in
switch result {case .success(let value):print(value);exit(0);case .failure(let error):print(error);exit(1)}
}
}
}
let check=Check();web.navigationDelegate=check
let root=URL(fileURLWithPath:#filePath).deletingLastPathComponent().deletingLastPathComponent()
web.loadFileURL(root.appendingPathComponent("src/web/index.html"),allowingReadAccessTo:root)
DispatchQueue.main.asyncAfter(deadline:.now()+20){print("Timed out");exit(1)}
app.run()
