// Synthetic backend responses drive the production settings view. No live services.
import AppKit
import WebKit
let app=NSApplication.shared;app.setActivationPolicy(.prohibited)
let web=WKWebView(frame:NSRect(x:0,y:0,width:460,height:844))
let window=NSWindow(contentRect:web.frame,styleMask:.borderless,backing:.buffered,defer:false);window.contentView=web
final class Check:NSObject,WKNavigationDelegate {
func webView(_ web:WKWebView,didFinish navigation:WKNavigation!) {
web.callAsyncJavaScript("""
const pause=ms=>new Promise(resolve=>setTimeout(resolve,ms));
const root=document.getElementById('engi-ui-preview');window.engi.destroy();
const commands=[],errors=[];window.addEventListener('error',event=>errors.push(String(event.error||event.message)));window.addEventListener('unhandledrejection',event=>errors.push(String(event.reason)));
const data={animate:false,version:'test',remote:true,sessions:[{id:'live',title:'Real session',app:'Terminal',status:'idle',directory:'/demo',authoritative:true,expanded:true,activities:[]}],usage:[],settings:{login:'Enabled',animation:true,capabilities:{login:true,setup:true},applications:[{id:'terminal',name:'Terminal',enabled:true}],agents:[{id:'claude',name:'Claude Code',status:'Not installed',detail:'Hooks missing',failed:true}],agentBusy:false,telegram:{connected:true,username:'real_test_bot',settingUp:false,paired:true,text:'Connected',link:null}}};
const report={running:true,urls:['http://192.0.2.55:8765/'],pairingLinks:['http://192.0.2.55:8765/#pair=synthetic'],pairingExpiresIn:120,qrMatrices:[['10','01']],devices:[],ngrok:{status:'not_configured',tokenSaved:false},tuna:{status:'not_configured',tokenSaved:false},tunnel:{status:'connected'}};
window.engi=window.EngiMonitor.mount(root,async event=>{
 if(event.type!=='settings')return;
 commands.push(event.setting);
 if(event.setting.action==='animation')data.settings.animation=event.setting.enabled;
 if(event.setting.action==='telegram'&&event.setting.operation==='begin')data.settings.telegram.settingUp=true;
 if(event.setting.action==='repository_suggestions')return {query:event.setting.query,paths:['/host/repositories/a/','/host/repositories/longer/']};
 if(event.setting.action==='web')return structuredClone(report);
 setTimeout(()=>window.engi.setSnapshot(data),0);return {accepted:true};
},{live:true});window.engi.setSnapshot(data);await pause(100);
const input=root.querySelector('.engi-compose-input');input.value='Keep draft';input.dispatchEvent(new Event('input',{bubbles:true}));
root.querySelector('[data-command="settings"]').click();
if(root.querySelectorAll('[data-live-pane]').length!==4)throw Error('Live settings tabs missing');
let animation=root.querySelector('[data-live-preference="animation"]');animation.checked=false;animation.dispatchEvent(new Event('change',{bubbles:true}));await pause(100);
if(!commands.some(c=>c.action==='animation'&&c.enabled===false)||root.querySelector('[data-live-preference="animation"]')!==animation)throw Error('Animation command or stable DOM failed');
root.querySelector('[data-live-pane="repositories"]').click();let repository=root.querySelector('[data-repository-path]');repository.value='/host/repositories/';repository.dispatchEvent(new Event('input',{bubbles:true}));await pause(300);if(root.querySelectorAll('.engi-repository-suggestions button').length!==2)throw Error('Folder suggestions missing');root.querySelector('.engi-repository-suggestions button').click();if(root.querySelector('[data-repository-path]').value!=='/host/repositories/a/')throw Error('Choosing a folder did not update the editor');repository=root.querySelector('[data-repository-path]');repository.value='/host/repositories/demo';repository.dispatchEvent(new Event('input',{bubbles:true}));repository.form.requestSubmit();await pause(100);if(!commands.some(c=>c.action==='repository'&&c.add&&c.path==='/host/repositories/demo'))throw Error('Repository add command missing');
root.querySelector('[data-live-pane="integrations"]').click();if([...root.querySelectorAll('.engi-integration-section')].map(section=>section.dataset.renderKey).join(',')!=='integration-applications,integration-agents,integration-telegram')throw Error('Integration sections missing or out of order');const application=root.querySelector('[data-live-app="terminal"]');application.checked=false;application.dispatchEvent(new Event('change',{bubbles:true}));await pause(100);
if(!commands.some(c=>c.action==='application'&&c.id==='terminal'&&c.enabled===false))throw Error('App visibility command missing');
root.querySelector('[data-live-pane="integrations"]').click();if(!root.querySelector('.engi-settings-body').textContent.includes('Hooks missing'))throw Error('Synthetic agent status leaked into live settings');
root.querySelector('[data-live-pane="integrations"]').click();if(!root.querySelector('.engi-settings-body').textContent.includes('@real_test_bot'))throw Error('Actual bot identity missing');
root.querySelector('[data-live-action="bot-begin"]').click();await pause(100);
const token=root.querySelector('[data-live-secret="bot"]');token.focus();token.value='synthetic-token';token.dispatchEvent(new Event('input',{bubbles:true}));token.setSelectionRange(4,4);
data.settings.agentNote='Background update';window.engi.setSnapshot(data);await pause(50);
if(root.querySelector('[data-live-secret="bot"]')!==token||token.value!=='synthetic-token'||token.selectionStart!==4)throw Error('Snapshot replaced the token editor');
token.closest('form').requestSubmit();await pause(100);if(!commands.some(c=>c.action==='telegram'&&c.operation==='connect'&&c.token==='synthetic-token'))throw Error('Token was not sent to the real command adapter');
root.querySelector('[data-live-pane="web"]').click();await pause(100);
if(!commands.some(c=>c.action==='web'&&c.control.operation==='pair'))throw Error('Pairing request missing');
if(!root.querySelector('.engi-settings-body').textContent.includes('192.0.2.55')||root.querySelector('.engi-web-qr')?.getAttribute('viewBox')!=='0 0 10 10')throw Error('Server address or real QR matrix not rendered');
root.querySelector('[data-live-action="back"]').click();
if(root.querySelector('.engi-compose-input')!==input||input.value!=='Keep draft'||root.querySelector('.engi-settings-screen').hidden!==true)throw Error('Settings lost session/draft state');
if(errors.length)throw Error('Unexpected UI error: '+errors.join('; '));
root.querySelector('[data-command="settings"]').click();await pause(50);
return 'PASS: four live tabs with stacked integrations, real settings commands, authoritative statuses, stable editor, server QR and draft retention';
""",arguments:[:],in:nil,in:.page){result in switch result{case .success(let value):print(value);web.takeSnapshot(with:nil){image,error in
if let data=image?.tiffRepresentation,let bitmap=NSBitmapImageRep(data:data),let png=bitmap.representation(using:.png,properties:[:]){try? png.write(to:URL(fileURLWithPath:"/tmp/engi-live-web-settings.png"))};exit(error==nil ? 0:1)
};case .failure(let error):print(error);exit(1)}}
}
}
let check=Check();web.navigationDelegate=check
let root=URL(fileURLWithPath:#filePath).deletingLastPathComponent().deletingLastPathComponent()
web.loadFileURL(root.appendingPathComponent("src/web/index.html"),allowingReadAccessTo:root)
DispatchQueue.main.asyncAfter(deadline:.now()+25){print("Timed out");exit(1)}
app.run()
