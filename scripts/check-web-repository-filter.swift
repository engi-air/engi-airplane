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
 const session=(id,path,repositoryPath)=>({id,title:id,status:'idle',fullDirectory:path,directory:path,repositoryPath,authoritative:true,history:{messages:[],exhausted:true},activities:[]});
 const entry=(id,repository)=>({id,title:id,repository,repositoryName:repository==='/repo/a'?'Alpha':'Beta',kind:'worktree',directory:repository+'/saved',history:{messages:[],exhausted:true},worktree:{available:true}});
 const data={sessions:[session('active-a','/private/tmp/a-worktree','/repo/a'),session('active-b','/repo/b/src',null),session('other','/other',null)],repositoryEntries:[entry('saved-a','/repo/a'),entry('saved-b','/repo/b')],settings:{repositories:[{path:'/repo/a',name:'Alpha'},{path:'/repo/b',name:'Beta'}]},usage:[{label:'Weekly',remaining:60}]};
 window.engi=window.EngiMonitor.mount(root,()=>true,{preview:true});window.engi.setSnapshot(data);await pause(100);
 const filter=root.querySelector('.engi-repository-filter'),trigger=filter.querySelector('button'),popup=filter.querySelector('[role=dialog]');
 const choose=path=>filter.querySelector('[data-repository-choose="'+path+'"]');
 const check=path=>filter.querySelector('[data-repository-check="'+path+'"]');
 const visible=id=>{const node=root.querySelector('.engi-session-rail [data-session="'+id+'"]');return Boolean(node&&!node.hidden);};
 assert(trigger.getBoundingClientRect().right<root.querySelector('.engi-brand .engi-overview').getBoundingClientRect().left,'Filter is not on the left of the counters');
 root.querySelector('.engi-session-rail [data-session="active-a"] .engi-open').click();
 const selectedChat=window.engi.presentation().selectedSession;
 const label=filter.querySelector('[data-repository-filter-label]');
 assert(label.scrollWidth<=label.clientWidth+1,'Filter name is unnecessarily truncated');
 assert(label.textContent==='All','Default label should be All');
 assert(getComputedStyle(label).fontSize==='12px'&&filter.querySelector('.engi-icon').getBoundingClientRect().width===15,'Filter label or icons remain too small');
 const percentage=root.querySelector('.engi-usage-percent');
 for(const property of ['color','fontWeight'])assert(getComputedStyle(label)[property]===getComputedStyle(percentage)[property],'Filter and percentages differ: '+property);

 const closedTriggerBox=trigger.getBoundingClientRect();
 trigger.click();assert(!popup.hidden&&check('/repo/a').checked&&check('/repo/b').checked,'Initial selection should include all repositories');
 const popupBox=popup.getBoundingClientRect(),triggerBox=trigger.getBoundingClientRect();
 assert(Math.abs(triggerBox.top-closedTriggerBox.top)<1,'Opening shifted the filter header');
 assert(popupBox.top<=triggerBox.top&&popupBox.left<=triggerBox.left&&popupBox.right>=triggerBox.right&&popupBox.bottom>=triggerBox.bottom,'Popup does not include its trigger');
 assert(check('/repo/a').getBoundingClientRect().width>=18,'Checkbox remains too small');
 assert(getComputedStyle(check('/repo/a')).appearance==='none'&&getComputedStyle(check('/repo/a')).backgroundColor==='rgba(0, 0, 0, 0)'&&getComputedStyle(check('/repo/a')).borderTopWidth==='1px','Checkbox is not an unfilled outline');
 assert(getComputedStyle(check('/repo/a'),'::after').content!=='none','Checked outline has no tick');
 for(const button of filter.querySelectorAll('.engi-repository-filter-actions button')) {
  const style=getComputedStyle(button);
  assert(style.backgroundImage==='none'&&style.backgroundColor==='rgba(0, 0, 0, 0)'&&style.borderTopWidth==='1px','Actions are not unfilled outlines');
  assert(button.getBoundingClientRect().height===24&&style.borderRadius==='999px','Actions are not compact pills');
 }

 const reset=filter.querySelector('[data-repository-reset]').getBoundingClientRect(),apply=filter.querySelector('[data-repository-apply]').getBoundingClientRect();
 assert(apply.left>=reset.right&&apply.left-reset.right<=7,'Actions are not adjacent in left-to-right order');
 assert(reset.left>=triggerBox.right&&reset.left-triggerBox.right<=7,'Reset is not immediately after All');
 const newButton=filter.querySelector('[data-command="new-conversation"]'),newBox=newButton.getBoundingClientRect();
 assert(newButton.previousElementSibling.getAttribute('role')==='separator','New has no separator after Apply');
 assert(newBox.left>apply.right&&Math.abs(newBox.top-reset.top)<1,'New is not after Reset/Apply in the same row');
 assert(popupBox.width<newBox.right-popupBox.left+16,'Popup still has an unnecessary fixed width');
 assert(Math.abs(reset.top+reset.height/2-triggerBox.top-triggerBox.height/2)<1&&Math.abs(apply.top+apply.height/2-triggerBox.top-triggerBox.height/2)<1,'Actions are not in the All header row');
 assert(choose('/repo/a').getBoundingClientRect().height<=27,'Repository rows remain too tall');
 choose('/repo/a').click();assert(popup.hidden&&visible('active-a')&&visible('saved-a')&&!visible('active-b')&&!visible('saved-b')&&!visible('other'),'Single repository selection is incorrect');
 assert(trigger.textContent.includes('Alpha'),'Selected repository name is missing');
 trigger.click();check('/repo/b').click();assert(!popup.hidden&&visible('active-a')&&!visible('active-b'),'Checkbox applied too early or closed popup');
 assert(label.textContent==='2 of 3','Checkbox draft did not immediately update the header');
 check('/repo/a').click();assert(label.textContent==='Beta','Single draft selection did not immediately show its name');
 const held=check('/repo/b');held.focus();window.engi.setSnapshot({...data,revision:2});await pause(30);
 assert(check('/repo/b')===held&&held.checked&&!check('/repo/a').checked,'Snapshot lost checkbox draft/focus');
 filter.querySelector('[data-repository-apply]').click();assert(popup.hidden&&!visible('active-a')&&visible('active-b')&&visible('saved-b'),'Apply did not use checkbox selection');
 assert(window.engi.presentation().selectedSession===selectedChat,'Filtering changed the selected chat');
 assert(getComputedStyle(popup).backgroundColor!=='rgba(0, 0, 0, 0)','Dropdown background is transparent');
 trigger.click();filter.querySelector('[data-repository-reset]').click();assert(popup.hidden&&visible('active-a')&&visible('active-b')&&visible('saved-a')&&visible('saved-b')&&visible('other'),'Reset did not restore all repositories');
 trigger.click();choose('/repo/a').click();trigger.click();check('/repo/b').click();
 filter.querySelector('[data-repository-apply]').click();assert(label.textContent==='2 of 3','Multiple selection should show selected and total counts');
 trigger.click();filter.querySelector('[data-repository-reset]').click();assert(label.textContent==='All','Reset did not restore All label');
 trigger.click();choose('/repo/a').click();trigger.click();check('/repo/b').click();
 held.dispatchEvent(new KeyboardEvent('keydown',{key:'Escape',bubbles:true,cancelable:true}));
 assert(popup.hidden&&visible('active-a')&&!visible('active-b')&&label.textContent==='Alpha','Escape applied an uncommitted draft or kept its label');
 const saved=window.engi.presentation();window.engi.destroy();window.engi=window.EngiMonitor.mount(root,()=>true,{preview:true});window.engi.setSnapshot(data);window.engi.restorePresentation(saved);await pause(30);
 assert(!root.querySelector('.engi-session-rail [data-session="active-a"]').hidden&&root.querySelector('.engi-session-rail [data-session="active-b"]').hidden,'Reload lost repository selection');
 root.querySelector('.engi-repository-filter-trigger').click();
 return 'PASS: repository filter placement, linked worktree identity, single/multi selection, reset, cancel, snapshot and reload';
 """,arguments:[:],in:nil,in:.page){result in
 switch result {case .success(let value):print(value);web.takeSnapshot(with:nil){image,error in
 if let data=image?.tiffRepresentation,let bitmap=NSBitmapImageRep(data:data),let png=bitmap.representation(using:.png,properties:[:]){try? png.write(to:URL(fileURLWithPath:"/tmp/engi-repository-filter.png"))};exit(error==nil ? 0:1)
 };case .failure(let error):print(error);exit(1)}
}
}}
let check=Check();web.navigationDelegate=check
let root=URL(fileURLWithPath:#filePath).deletingLastPathComponent().deletingLastPathComponent()
web.loadFileURL(root.appendingPathComponent("src/web/index.html"),allowingReadAccessTo:root)
DispatchQueue.main.asyncAfter(deadline:.now()+20){print("Timed out");exit(1)}
app.run()
