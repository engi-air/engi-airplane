/* In-process WKWebView adapter. No HTTP, browser pairing, or agent authority. */
(() => {
  'use strict';
  const root=document.getElementById('engi-ui-preview'), pending=new Map(), messages=new Map(), submissions=new Map();
  let state=null, saved=null, configured={}, serial=0, lastSize=0, menuSignature="";
  const post=value=>window.webkit.messageHandlers.monitor.postMessage(value);
  const checkpointPresentation=()=>{
    if(!window.engi||!state||saved)return;
    const menu=window.engi.applicationMenu(), signature=JSON.stringify(menu);
    if(signature!==menuSignature){menuSignature=signature;post({native:'application-menu',value:menu});}
    const value=window.engi.presentation();value.pendingMessages=[...messages];post({native:'presentation',value});
  };
  function request(event){
    const id='wk-'+Date.now().toString(36)+'-'+(++serial);
    if(event.type==='size'){
      const height=Math.round(event.height),key=height+":"+event.ready;if(key===lastSize)return Promise.resolve(true);lastSize=key;
    }
    if(event.type==='submit')submissions.set(event.context,{control:event.control||'submit',busy:false,revision:state?.revision||0});
    if(event.type==='message')messages.set(id,{session:event.session,text:event.text,images:event.images || [],forward:Boolean(event.forward)});
    const result = new Promise((resolve,reject)=>{
      const timer=setTimeout(()=>{pending.delete(id);reject(new Error('Monitor did not acknowledge the command.'));},30000);
      pending.set(id,{resolve,reject,timer,event});post({id,event});
    });
    // Admit the command before projecting a potentially long conversation.
    if(event.type==='submit'||event.type==='message')render();
    checkpointPresentation();
    return result;
  }
  function showError(error){
    let note=root.querySelector('.engi-native-error');
    if(!note){note=document.createElement('p');note.className='engi-native-error';note.setAttribute('role','alert');root.querySelector('.engi-brand').append(note);}
    note.textContent=error.message||String(error);
  }
  function send(event){
    if (event.type === 'recent-launchers') {
      post({native: 'recent-launchers', value: event.entries});
      return Promise.resolve(true);
    }
    if (event.type === 'window-drag') {
      post({native: 'window-drag'});
      return Promise.resolve(true);
    }
    const promise=request(event);
    // History failures are rendered beside that session's paging controls.
    if(!['history','pull_request_details','sent_messages','scripts','script','local_diff','local_diff_contents','agent_activity','agent_activity_detail'].includes(event.type))promise.catch(showError);
    return promise;
  }
  function render(){
    if(!state||!window.engi)return;
    // Restore drafts before settling deliveries received while this page reloaded.
    if(!saved) for(const [id,message] of messages){
      const result=state.messageDeliveries?.[id];
      if(result&&result.phase!=='sending'){
        messages.delete(id);if(!message.forward)window.engi.messageResult(message.session,message.text,result.phase==='sent',message.images);
        if(result.error)showError(new Error(result.error));
      }
    }
    const sending=new Set([...messages.values()].map(m=>m.session));
    const theme=matchMedia('(prefers-color-scheme: light)').matches?'light':'dark';
    window.engi.setSnapshot({...state,theme,sessions:state.sessions.map(s=>({...s,sending:sending.has(s.id),activities:(s.activities||[]).map(a=>{
      if(!a.request)return a;
      let pending=submissions.get(a.request.context);
      if(pending&&((a.request.error&&state.revision>pending.revision)||(pending.busy&&!['sending','reconciling'].includes(a.request.phase)))){submissions.delete(a.request.context);pending=null;}
      if(pending&&['sending','reconciling'].includes(a.request.phase))pending.busy=true;
      return pending?{...a,request:{...a.request,phase:'sending',sendingControl:pending.control}}:a;
    })}))});
  }
  window.EngiNative={
    update(value){
      if(value.delta){
        if(!state||(value.baseRevision!==undefined&&value.baseRevision!==state.revision)){send({type:'resync'});return;}
        const rows=new Map(state.sessions.map(s=>[s.id,s]));
        for(const change of value.sessions||[])rows.set(change.id,{...(rows.get(change.id)||{id:change.id}),...change.fields});
        const order=value.order||state.sessions.map(s=>s.id);
        state={...state,...value,sessions:order.map(id=>rows.get(id)).filter(Boolean)};
        delete state.delta;delete state.order;
      }else state=value;
      const first=!root.dataset.nativeLoaded;
      render();
      if(first){root.dataset.nativeLoaded="true";root.querySelector(".engi-product").focus({preventScroll:true});}
      const restoredSelection = saved?.selectedSession;
      if(saved){const restore=saved;saved=null;window.engi.restorePresentation(restore);render();}
      if(configured.pending){
        const initial = configured.pending;delete configured.pending;
        // A restored chat takes precedence over an old native focus command.
        if(restoredSelection)delete initial.focusSession;
        window.engi.configure(initial);
      }
      checkpointPresentation();
    },
    reply(value){
      const job=pending.get(value.reply);if(!job)return;pending.delete(value.reply);clearTimeout(job.timer);
      if(value.error){
        if(job.event.type==='message'){const message=messages.get(value.reply);messages.delete(value.reply);if(message&&!message.forward)window.engi.messageResult(message.session,message.text,false,message.images);render();}
        if(job.event.context)submissions.delete(job.event.context);render();
        job.reject(new Error(value.error));
      }else job.resolve(value.value);
    },
    restore(value){if(!value||!Array.isArray(value.expanded))return;saved=value;for(const [id,message] of value.pendingMessages||[])messages.set(id,message);if(state){saved=null;window.engi.restorePresentation(value);render();}},
    configure(value){if(state)window.engi.configure(value);else configured.pending={...(configured.pending||{}),...value};},
    menuCommand(value){
      if(value.id==='updates'){
        request({type:'check_updates'}).then(
          versions=>post({native:'update-check-result',value:versions}),
          error=>post({native:'update-check-result',value:{error:error.message}}));
        return;
      }
      Promise.resolve(window.engi.performMenuCommand(value)).catch(showError);
      queueMicrotask(checkpointPresentation);
    },
    escape(){document.activeElement?.dispatchEvent(new KeyboardEvent("keydown",{key:"Escape",bubbles:true}));},
    recordShortcut(){const button=root.querySelector('[data-live-action="shortcut-record"]');if(button)button.textContent='Press shortcut…';return send({type:'shortcut-record'});},
    readClipboard:()=>request({type:'clipboard'}),
    readClipboardImages:()=>request({type:'clipboard-images'}),
  };
  window.engi=window.EngiMonitor.mount(root,send,{live:true,native:true,observeChats:true,onPresentationChange:checkpointPresentation});
  for(const type of ['input','change','click','scroll'])root.addEventListener(type,()=>queueMicrotask(checkpointPresentation),true);
  matchMedia('(prefers-color-scheme: light)').addEventListener('change',render);
  document.addEventListener('keydown',event=>{if(!event.defaultPrevented&&event.key==='Escape'&&!root.querySelector('.is-settings')&&!root.classList.contains('engi-session-mode')){event.preventDefault();send({type:'close'});}});
  window.addEventListener('pagehide',checkpointPresentation);
  post({native:'ready'});
})();
