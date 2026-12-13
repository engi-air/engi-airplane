/* HTTP host; the preview continues to use its isolated mock host. */
(() => {
 'use strict';
 // Mobile keyboards can pan the visual viewport without resizing 100dvh.
 // Keep the entire app inside that viewport; only its message body scrolls.
 const viewport=window.visualViewport;
 function fitVisualViewport(){
  const style=document.documentElement.style;
  style.setProperty('--engi-viewport-height',`${viewport?.height??window.innerHeight}px`);
  style.setProperty('--engi-viewport-top',`${viewport?.offsetTop??0}px`);
 }
 viewport?.addEventListener('resize',fitVisualViewport);
 viewport?.addEventListener('scroll',fitVisualViewport);
 window.addEventListener('resize',fitVisualViewport);
 fitVisualViewport();
 let socket, retry, snapshot, stopped=false, requestSerial=0,synchronized=false;
 let failedAttempts=0,retryPaused=false;
 const interruptions=new Map();
 const pending=new Map(),commands=new Map(),historyRequests=new Map(),submissions=new Map();
 const diagnosticMode=new URLSearchParams(location.search).get('diagnostics')==='1';
 let mode='live',frozen=null,repeatTimer=null,connectionState='connecting';
 const metrics={connections:0,closes:0,packets:0,renders:0,syncErrors:0,renderErrors:0};
 let diagnostics,lastDiagnosticError='';
 function drawMetrics(){
  if(!diagnostics)return;
  const message=`${connectionState} · reconnects ${Math.max(0,metrics.connections-1)} · closes ${metrics.closes} · packets ${metrics.packets} · renders ${metrics.renders} · sync errors ${metrics.syncErrors} · render errors ${metrics.renderErrors}`;
  if(diagnostics.stats.textContent!==message)diagnostics.stats.textContent=message;
  diagnostics.error.textContent=lastDiagnosticError;diagnostics.error.hidden=!lastDiagnosticError;
 }
 function diagnosticError(error,rendering=false){
  if(rendering)metrics.renderErrors++;else metrics.syncErrors++;
  lastDiagnosticError=String(error?.message||error||'Unknown error').slice(0,200);drawMetrics();
 }
 function changeMode(next){
  if(mode==='live'&&next!=='live')frozen=snapshot;
  clearInterval(repeatTimer);repeatTimer=null;mode=next;
  if(mode==='live'){frozen=null;if(snapshot)present(snapshot);}
  else if(frozen)present(frozen);
  if(mode==='repeat')repeatTimer=setInterval(()=>{
   if(!document.hidden&&frozen&&!stopped&&gate.hidden){try{present(frozen);}catch(error){diagnosticError(error,true);}}
  },250);
  if(diagnostics)diagnostics.note.textContent=mode==='live'?'Applying live state.':mode==='freeze'?'Data frozen; WebSocket still receives updates. Responses are disabled.':'Repeating one frozen snapshot 4×/s; WebSocket stays live. Responses are disabled.';
  drawMetrics();
 }
 function installDiagnostics(){
  if(!diagnosticMode)return;
  const panel=document.createElement('section');panel.id='engi-diagnostics';panel.setAttribute('aria-label','Web diagnostics');
  const label=document.createElement('label');label.textContent='Diagnostics ';
  const select=document.createElement('select');select.id='engi-diagnostics-mode';
  for(const [value,name] of [['live','Live'],['freeze','Freeze'],['repeat','Repeat 4/s']]){
   const option=document.createElement('option');option.value=value;option.textContent=name;select.append(option);
  }
  select.value=mode;select.onchange=()=>changeMode(select.value);label.append(select);
  const reset=document.createElement('button');reset.type='button';reset.id='engi-diagnostics-reset';reset.textContent='Reset counters';reset.onclick=()=>{
   for(const key of Object.keys(metrics))metrics[key]=0;
   // The current connection is the baseline, not a reconnect after reset.
   if(socket)metrics.connections=1;
   lastDiagnosticError='';drawMetrics();
  };
  const stats=document.createElement('p');stats.id='engi-diagnostics-stats';
  const note=document.createElement('p');note.textContent='Applying live state.';
  const error=document.createElement('p');error.id='engi-diagnostics-error';error.hidden=true;
  panel.append(label,reset,stats,note,error);document.body.prepend(panel);document.body.classList.add('engi-diagnostics-enabled');
  diagnostics={stats,note,error};
  window.addEventListener('error',event=>diagnosticError(event.error||event.message,true));
  window.addEventListener('unhandledrejection',event=>diagnosticError(event.reason,true));
  const size=()=>document.documentElement.style.setProperty('--engi-diagnostics-height',`${panel.offsetHeight}px`);
  new ResizeObserver(size).observe(panel);size();drawMetrics();
 }

 const notice=document.createElement('p');notice.id='engi-remote-notice';notice.role='status';notice.hidden=true;document.body.append(notice);
 const gate=document.createElement('section');gate.id='engi-remote-gate';gate.hidden=true;
 const title=document.createElement('h1');title.textContent='Connect to Engi AIR plane';
 const detail=document.createElement('p'),again=document.createElement('button');again.textContent='Try again';again.onclick=()=>{failedAttempts=0;start();};gate.append(title,detail,again);document.body.append(gate);
 const reconnectDialog=document.createElement('dialog');reconnectDialog.id='engi-reconnect-dialog';reconnectDialog.setAttribute('aria-labelledby','engi-reconnect-title');reconnectDialog.setAttribute('aria-describedby','engi-reconnect-detail');
 const reconnectTitle=document.createElement('h2');reconnectTitle.id='engi-reconnect-title';reconnectTitle.textContent='Could not connect';
 const reconnectDetail=document.createElement('p');reconnectDetail.id='engi-reconnect-detail';reconnectDetail.textContent='Three connection attempts failed. Continue reconnecting or reload the page?';
 const reconnectActions=document.createElement('div'),keepTrying=document.createElement('button'),reloadPage=document.createElement('button');
 keepTrying.type=reloadPage.type='button';keepTrying.textContent='Continue reconnecting';reloadPage.textContent='Reload page';
 keepTrying.onclick=()=>{retryPaused=false;failedAttempts=0;reconnectDialog.close();start();};
 reloadPage.onclick=()=>location.reload();
 reconnectDialog.addEventListener('cancel',event=>event.preventDefault());
 reconnectActions.append(keepTrying,reloadPage);reconnectDialog.append(reconnectTitle,reconnectDetail,reconnectActions);document.body.append(reconnectDialog);
 function scheduleReconnect(delay,failed=true){
  if(stopped||retryPaused)return;
  clearTimeout(retry);
  if(failed)failedAttempts++;
  if(failedAttempts>=3){
   retryPaused=true;connectionState='paused';info('');drawMetrics();
   if(!reconnectDialog.open)reconnectDialog.showModal();keepTrying.focus();return;
  }
  retry=setTimeout(start,delay);
 }
 const theme=()=>matchMedia('(prefers-color-scheme: light)').matches?'light':'dark';
 const info=text=>{notice.textContent=text;notice.hidden=!text;};
 const locked=text=>{gate.hidden=false;detail.textContent=text;clearInterval(repeatTimer);repeatTimer=null;frozen=null;paint({sessions:[],usage:[],theme:theme()});};
 async function api(path,body,signal){
  const response=await fetch(path,{method:body===undefined?'GET':'POST',credentials:'same-origin',cache:'no-store',signal,headers:body===undefined?{}:{'Content-Type':'application/json'},body:body===undefined?undefined:JSON.stringify(body)});
  const data=await response.json();if(response.status===401)locked(data.error);if(!response.ok)throw Error(data.error||'Request failed.');return data;
 }
 function paint(value){window.engi.setSnapshot(value);metrics.renders++;drawMetrics();}
 function present(value){
  const readonly=mode!=='live';
  paint({...value,theme:theme(),usageResetsEnabled:!readonly,sessions:value.sessions.map(s=>({...s,
   authoritative:s.authoritative&&!readonly&&!pending.has(s.id),sending:pending.has(s.id),
   canInterrupt:s.canInterrupt&&!readonly&&!interruptions.has(s.id),interrupting:s.interrupting||interruptions.has(s.id),
   activities:s.activities.map(a=>{
    if(a.type!=='request'||!a.request)return a;
    const key=a.request?.context,submission=submissions.get(key);
    if(submission&&(a.request.error&&value.revision>submission.revision||submission.busy&&!['sending','reconciling'].includes(a.request.phase))){submissions.delete(key);}
    const current=submissions.get(key);
    if(current&&['sending','reconciling'].includes(a.request.phase))current.busy=true;
    return {...a,request:{...a.request,enabled:!readonly&&a.request.enabled,...(current?{phase:'sending',sendingControl:current.control}:{})}};
   }),
   history:historyRequests.has(s.id)?{...s.history,loading:true}:s.history}))});
 }
 function render(value){
  snapshot=value;gate.hidden=true;
  for(const [id,revision] of interruptions){const session=value.sessions.find(s=>s.id===id);if(!session||session.status!=='working'||session.interrupting||(session.stopError&&value.revision>revision))interruptions.delete(id);}
  const active=new Set(value.sessions.flatMap(s=>s.activities.filter(a=>a.type==='request'&&a.status==='pending').map(a=>a.request?.context)));
  for(const key of submissions.keys())if(!active.has(key))submissions.delete(key);
  if(mode==='live')present(value);
  else if(!frozen){frozen=value;present(value);}
  drawMetrics();
 }
 function offline(){
  synchronized=false;connectionState='offline';
  // Transport diagnostics must remain observable even with the data display frozen.
  const value=mode==='live'?snapshot:frozen;
  if(value)paint({...value,usageResetsEnabled:false,error:'Disconnected. Reconnecting…',sessions:value.sessions.map(s=>({...s,authoritative:false,canInterrupt:false,activities:s.activities.map(a=>a.type==='request'?{...a,request:{...a.request,enabled:false}}:a)}))});
  drawMetrics();
 }
 function rejectCommands(ws){for(const [id,command] of commands){if(command.socket!==ws)continue;commands.delete(id);clearTimeout(command.timer);command.reject(Error('Connection lost. The history request was not retried.'));}}
 function connect(){
  const ws=new WebSocket(`${location.protocol==='https:'?'wss:':'ws:'}//${location.host}/api/events`);socket=ws;metrics.connections++;connectionState='connecting';drawMetrics();
  ws.onopen=()=>{if(socket===ws){connectionState='connected';drawMetrics();}};
  const stream=new window.EngiStream();let resync=false,resyncTimer,wasSynchronized=false;
  const connectingTimer=setTimeout(()=>{if(socket===ws&&!wasSynchronized)ws.close();},15000);
  ws.onmessage=event=>{
   if(socket!==ws)return;
   let rendering=false;
   try{
    const message=JSON.parse(event.data);
    if(message.type==='reload'&&message.protocol===1){stopped=true;clearTimeout(retry);location.reload();return;}
    const assetVersion=message.type==='assets'?message.version:message.assetsVersion;
    const loadedVersion=document.querySelector('meta[name="engi-assets-version"]')?.content;
    if(typeof assetVersion==='string'&&loadedVersion&&assetVersion!==loadedVersion){
     stopped=true;clearTimeout(retry);location.reload();return;
    }
    if(message.type==='assets')return;
    if(message.type==='command_result'){
     const command=commands.get(message.id);if(!command||command.socket!==ws)return;
     commands.delete(message.id);clearTimeout(command.timer);
     if(message.protocol===1&&message.accepted===true)command.resolve();else command.reject(Error(message.error||'History request failed.'));
     return;
    }
    if(resync&&message.type!=='snapshot')return;
    const value=stream.receive(message);metrics.packets++;rendering=true;render(value);if(!wasSynchronized)window.engi.refreshChatObservers?.();synchronized=true;wasSynchronized=true;failedAttempts=0;clearTimeout(connectingTimer);connectionState='synchronized';resync=false;clearTimeout(resyncTimer);info('');drawMetrics();
   }catch(error){
    diagnosticError(error,rendering);offline();connectionState='resynchronizing';drawMetrics();info('Resynchronizing…');
    if(resync){ws.close();return;}
    resync=true;
    if(ws.readyState===WebSocket.OPEN)ws.send(JSON.stringify({type:'resync',protocol:1}));else ws.close();
    resyncTimer=setTimeout(()=>ws.close(),5000);
   }
  };
  ws.onclose=()=>{clearTimeout(connectingTimer);clearTimeout(resyncTimer);rejectCommands(ws);if(stopped||socket!==ws)return;metrics.closes++;offline();info('Disconnected. Reconnecting…');scheduleReconnect(2000,!wasSynchronized);};ws.onerror=()=>ws.close();
 }
 async function start(){
  if(retryPaused)return;
  clearTimeout(retry);stopped=false;const serial=++requestSerial;
  const controller=new AbortController(),timeout=setTimeout(()=>controller.abort(),15000);
  synchronized=false;if(socket){rejectCommands(socket);socket.onclose=null;socket.close();socket=null;}info('Connecting…');
  try{const value=await api('/api/snapshot',undefined,controller.signal);if(serial!==requestSerial||stopped)return;render(value);connect();}
  catch(error){if(serial!==requestSerial||stopped)return;info(error.message);if(gate.hidden){offline();scheduleReconnect(3000);}}
  finally{clearTimeout(timeout);}
 }
 function operationId(){const bytes=new Uint8Array(16);crypto.getRandomValues(bytes);return [...bytes].map(b=>b.toString(16).padStart(2,'0')).join('');}
 async function requestHistory(session,count=5,anchor=null){
  if(historyRequests.has(session))return await historyRequests.get(session);
  const ws=socket;
  if(!synchronized||!ws||ws.readyState!==WebSocket.OPEN)throw Error('Not connected. Wait for the monitor to reconnect.');
  const id=operationId();
  const promise=new Promise((resolve,reject)=>{
   const timer=setTimeout(()=>{commands.delete(id);reject(Error('History request timed out. Check the session before retrying.'));},10000);
   commands.set(id,{socket:ws,resolve,reject,timer});
   try{ws.send(JSON.stringify({type:'history',protocol:1,id,session,count,anchor}));}catch(error){commands.delete(id);clearTimeout(timer);reject(error);}
  });
  historyRequests.set(session,promise);if(snapshot)render(snapshot);
  try{return await promise;}finally{historyRequests.delete(session);if(snapshot&&synchronized)render(snapshot);}
 }
 async function send(event){
  try{
   if(['ready','size','expansion'].includes(event.type))return;
   if(mode!=='live'&&(event.type==='name_agent'||event.type==='color_agent'||event.type==='configure_agent'))throw Error('Switch Diagnostics to Live to edit an agent.');
   if(mode!=='live'&&['submit','message','history','sent_messages','latest','seen','open','activate-application','interrupt','reset-credits','settings','repository-action','pin_session'].includes(event.type)){info('Switch Diagnostics to Live to interact with the agent.');return event.forward ? false : undefined;}
   if(mode!=='live'&&event.type==='script'&&event.request?.action!=='poll')throw Error('Switch Diagnostics to Live to run or control scripts.');
   if(event.type==='observe_chats')return await api('/api/command',event);
   if(event.type==='linear_issue') { if(mode!=='live')throw Error('Switch Diagnostics to Live to load Linear tasks.'); return await api('/api/command',event); }
   if(event.type==='repository-action'||event.type==='pin_session'||event.type==='name_agent'||event.type==='color_agent'||event.type==='configure_agent')return await api('/api/command',event);
   if(event.type==='settings')return await api('/api/command',event);
   if(event.type==='copy'){
    if(navigator.clipboard)await navigator.clipboard.writeText(event.text);else{const input=document.createElement('textarea');input.value=event.text;document.body.append(input);input.select();document.execCommand('copy');input.remove();}return;
   }
   if(event.type==='link'){window.open(event.url,'_blank','noopener,noreferrer');return;}
   if(event.type==='quit'){stopped=true;synchronized=false;++requestSerial;clearTimeout(retry);if(socket){rejectCommands(socket);socket.onclose=null;socket.close();}await api('/api/logout',{});locked('Disconnected. Scan a new QR code in Settings → Web to reconnect.');info('');return;}
   if(event.type==='close'){document.activeElement?.blur();return;}
   if(event.type==='interrupt'){
    if(interruptions.has(event.session))return;
    interruptions.set(event.session,snapshot?.revision||0);if(snapshot)render(snapshot);
    try{await api('/api/command',event);}
    catch(error){interruptions.delete(event.session);if(snapshot)render(snapshot);throw error;}
    return;
   }
   if(event.type==='message'){
    if(pending.has(event.session))return false;pending.set(event.session,event.text);
    try{const delivery=api('/api/command',{...event,id:operationId()});if(snapshot)render(snapshot);await delivery;if(!event.forward)window.engi.messageResult(event.session,event.text,true,event.images);}
    catch(error){if(!event.forward)window.engi.messageResult(event.session,event.text,false,event.images);throw error;}
    finally{pending.delete(event.session);if(snapshot)render(snapshot);}return;
   }
   if(event.type==='reset-credits'){
    try{await api('/api/command',{type:'reset-credits'});}
    catch(error){if(snapshot)paint({...snapshot,theme:theme(),usageResets:{phase:'error',error:error.message}});throw error;}
    return;
   }
   if(event.type==='submit'){
    if(submissions.has(event.context))return;
    submissions.set(event.context,{control:event.control||'submit',busy:false,revision:snapshot?.revision||0});
    const {control,...command}=event;
    try{const delivery=api('/api/command',command);if(snapshot)render(snapshot);await delivery;}catch(error){submissions.delete(event.context);if(snapshot)render(snapshot);throw error;}return;
   }
   if(['sent_messages','scripts','script','local_diff','local_diff_contents','agent_activity','agent_activity_detail'].includes(event.type))return await api('/api/command',event);
   if(event.type==='history'){await requestHistory(event.session,event.count,event.anchor);return true;}
   if(['pull_request_details','refresh_pull_request','remove_auto_allow','latest','seen','open','activate-application','interrupt'].includes(event.type))await api('/api/command',event);
  }catch(error){if(['sent_messages','scripts','script','local_diff','local_diff_contents','agent_activity','agent_activity_detail'].includes(event.type))throw error;if(event.type!=='pull_request_details')info(error.message);return false;}
 }
 window.engi=window.EngiMonitor.mount(document.getElementById('engi-ui-preview'),send,{live:true,observeChats:true});
 document.querySelector('[data-command="quit"]')?.remove();
 installDiagnostics();
 matchMedia('(prefers-color-scheme: light)').addEventListener('change',()=>{const value=mode==='live'?snapshot:frozen;if(value)present(value);});
 window.addEventListener('pagehide',()=>{clearInterval(repeatTimer);repeatTimer=null;});
 window.addEventListener('pageshow',()=>{if(diagnosticMode&&mode==='repeat'&&!repeatTimer)changeMode('repeat');});
 document.addEventListener('visibilitychange',()=>{if(!document.hidden&&!stopped)start();});
 (async()=>{
  const token=new URLSearchParams(location.hash.slice(1)).get('pair');if(location.hash)history.replaceState(null,'',location.pathname+location.search);
  if(token){info('Pairing…');try{await api('/api/pair',{token,name:/iPhone/.test(navigator.userAgent)?'iPhone':/Android/.test(navigator.userAgent)?'Android browser':'Web browser'});}catch(error){locked(error.message);info('');return;}}
  await start();
 })();
})();
