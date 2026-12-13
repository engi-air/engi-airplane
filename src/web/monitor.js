/* Shared monitor UI. Host adapters provide snapshots and receive typed commands. */
(() => {
  'use strict';
  const paths = {
    close:'<path d="m6 6 12 12M18 6 6 18"/>',
    'wrap-lines':'<path d="M3 5h18M3 10h13a4 4 0 0 1 0 8h-4m3-3-3 3 3 3M3 15h4"/>',
    'line-numbers':'<g fill="currentColor" stroke="none" font-size="6" font-family="ui-monospace,monospace"><text x="2" y="7">1</text><text x="2" y="14">2</text><text x="2" y="21">3</text></g><path d="M9 5h12M9 12h12M9 19h12"/>',
    'diff-unified':'<rect x="3" y="3" width="18" height="18" rx="2"/><path d="M7 8h10M7 12h10M7 16h10"/>',
    'diff-split':'<rect x="3" y="3" width="18" height="18" rx="2"/><path d="M12 3v18M6 8h3m-3 4h3m6-4h3m-3 4h3"/>',
    'collapse-terminal':'<path d="M21 3l-8 8m0-7v7h7M3 21l8-8m-7 0h7v7"/>',
    'expand-terminal':'<path d="M14 3h7v7m0-7-8 8M10 21H3v-7m0 7 8-8"/>',
    'context-expand':'<path d="M4 3h16M4 21h16M12 5v14m-4-10 4-4 4 4m-8 6 4 4 4-4"/>',
    'context-collapse':'<path d="M4 12h16M12 3v6m-4-4 4 4 4-4M12 21v-6m-4 4 4-4 4 4"/>',
    diff:'<path d="M14 2H6a2 2 0 0 0-2 2v16a2 2 0 0 0 2 2h12a2 2 0 0 0 2-2V8Z M14 2v6h6 M8 12h8 M12 9v6 M8 18h8"/>',
    play:'<path d="m8 4 12 8-12 8Z" fill="currentColor" stroke="none"/>',
    'play-options':'<path d="m3 4 10 8-10 8Z" fill="currentColor" stroke="none"/><g fill="currentColor" stroke="none"><circle cx="16" cy="19" r="1"/><circle cx="19" cy="19" r="1"/><circle cx="22" cy="19" r="1"/></g>',
    stop:'<rect x="6" y="6" width="12" height="12" rx="1"/>',
    edit:'<path d="m15 4 5 5M4 20l5-1L21 7a2 2 0 0 0-5-5L4 14Z"/>',
    trash:'<path d="M3 6h18M9 6V3h6v3M5 6l1 15h12l1-15M10 10v7m4-7v7"/>',
    commit:'<circle cx="12" cy="12" r="4"/><path d="M2 12h6m8 0h6"/>',
    undo:'<path d="m8 3-5 5 5 5M3 8h10a7 7 0 0 1 0 14"/>',
    'folder-missing':'<path d="M20 20H4a2 2 0 0 1-2-2V6a2 2 0 0 1 2-2h4l2 3h10a2 2 0 0 1 2 2v9a2 2 0 0 1-2 2Z"/><path d="m10 11 6 6m0-6-6 6"/>',
    vscode:'<path fill="#23a9f2" stroke="none" d="m17 2 5 2v16l-5 2-10-8-4 3-2-1V8l2-1 4 3Zm0 5-7 5 7 5ZM3 10v4l2-2Z"/>',
    comments:'<path d="M20 15a3 3 0 0 1-3 3H8l-5 3V6a3 3 0 0 1 3-3h11a3 3 0 0 1 3 3Z"/><circle cx="7" cy="10" r=".8" fill="currentColor"/><circle cx="11.5" cy="10" r=".8" fill="currentColor"/><circle cx="16" cy="10" r=".8" fill="currentColor"/>',
    clock:'<circle cx="12" cy="12" r="9"/><path d="M12 6v6l4 2"/>',
    refresh:'<path d="M20 7v5h-5M4 17v-5h5M6 6a8 8 0 0 1 14 6M18 18A8 8 0 0 1 4 12"/>',
    plus:'<path d="M12 4v16M4 12h16"/>',
    dot:'<circle cx="12" cy="12" r="4" fill="currentColor" stroke="none"/>',
    pull:'<circle cx="6" cy="5" r="2"/><circle cx="6" cy="19" r="2"/><circle cx="18" cy="19" r="2"/><path d="M6 7v10M18 17V9a4 4 0 0 0-4-4h-2m3-3-3 3 3 3"/>',
    github:'<path d="M9 19c-4.3 1.4-4.3-2.5-6-3m12 6v-3.87a3.37 3.37 0 0 0-.94-2.61c3.14-.35 6.44-1.54 6.44-7a5.44 5.44 0 0 0-1.5-3.78 5.07 5.07 0 0 0-.09-3.77S17.73.62 15 2.43a13.38 13.38 0 0 0-7 0C5.27.62 4.09.97 4.09.97A5.07 5.07 0 0 0 4 4.74a5.44 5.44 0 0 0-1.5 3.78c0 5.42 3.3 6.61 6.44 7A3.37 3.37 0 0 0 8 18.13V22"/>',
    'arrow-left':'<path d="M19 12H5m6-6-6 6 6 6"/>',
    'log-out':'<path d="M9 5H5a2 2 0 0 0-2 2v10a2 2 0 0 0 2 2h4M15 8l4 4-4 4M8 12h11"/>',
    'arrow-right':'<path d="M5 12h14m-6-6 6 6-6 6"/>',
    'arrow-up':'<path d="M12 19V5m-6 6 6-6 6 6"/>',
    'arrow-down':'<path d="M12 5v14m-6-6 6 6 6-6"/>',
    'history-previous':'<path d="M12 17V4m-6 6 6-6 6 6"/><circle cx="12" cy="21" r="1.3" fill="currentColor" stroke="none"/>',
    'history-latest':'<path d="M12 3v14m-6-6 6 6 6-6M5 21h14"/>',
    'chevron-up':'<path d="m5 15 7-7 7 7"/>',
    'chevron-right':'<path d="m9 5 7 7-7 7"/>', 'chevron-down':'<path d="m5 9 7 7 7-7"/>',
    "github-pr-merged":"<g transform=\"scale(1.5)\" fill=\"currentColor\" stroke=\"none\"><path d=\"M5.45 5.154A4.25 4.25 0 0 0 9.25 7.5h1.378a2.251 2.251 0 1 1 0 1.5H9.25A5.734 5.734 0 0 1 5 7.123v3.505a2.25 2.25 0 1 1-1.5 0V5.372a2.25 2.25 0 1 1 1.95-.218ZM4.25 13.5a.75.75 0 1 0 0-1.5.75.75 0 0 0 0 1.5Zm8.5-4.5a.75.75 0 1 0 0-1.5.75.75 0 0 0 0 1.5ZM5 3.25a.75.75 0 1 0 0 .005V3.25Z\"/></g>",
    "github-pr-closed":"<g transform=\"scale(1.5)\" fill=\"currentColor\" stroke=\"none\"><path d=\"M3.25 1A2.25 2.25 0 0 1 4 5.372v5.256a2.251 2.251 0 1 1-1.5 0V5.372A2.251 2.251 0 0 1 3.25 1Zm9.5 5.5a.75.75 0 0 1 .75.75v3.378a2.251 2.251 0 1 1-1.5 0V7.25a.75.75 0 0 1 .75-.75Zm-2.03-5.273a.75.75 0 0 1 1.06 0l.97.97.97-.97a.748.748 0 0 1 1.265.332.75.75 0 0 1-.205.729l-.97.97.97.97a.751.751 0 0 1-.018 1.042.751.751 0 0 1-1.042.018l-.97-.97-.97.97a.749.749 0 0 1-1.275-.326.749.749 0 0 1 .215-.734l.97-.97-.97-.97a.75.75 0 0 1 0-1.06ZM2.5 3.25a.75.75 0 1 0 1.5 0 .75.75 0 0 0-1.5 0ZM3.25 12a.75.75 0 1 0 0 1.5.75.75 0 0 0 0-1.5Zm9.5 0a.75.75 0 1 0 0 1.5.75.75 0 0 0 0-1.5Z\"/></g>",
    "github-review-approved":"<g transform=\"scale(1.5)\" fill=\"currentColor\" stroke=\"none\"><path d=\"M13.78 4.22a.75.75 0 0 1 0 1.06l-7.25 7.25a.75.75 0 0 1-1.06 0L2.22 9.28a.751.751 0 0 1 .018-1.042.751.751 0 0 1 1.042-.018L6 10.94l6.72-6.72a.75.75 0 0 1 1.06 0Z\"/></g>",
    "github-review-changes":"<g transform=\"scale(1.5)\" fill=\"currentColor\" stroke=\"none\"><path d=\"M1 1.75C1 .784 1.784 0 2.75 0h7.586c.464 0 .909.184 1.237.513l2.914 2.914c.329.328.513.773.513 1.237v9.586A1.75 1.75 0 0 1 13.25 16H2.75A1.75 1.75 0 0 1 1 14.25Zm1.75-.25a.25.25 0 0 0-.25.25v12.5c0 .138.112.25.25.25h10.5a.25.25 0 0 0 .25-.25V4.664a.25.25 0 0 0-.073-.177l-2.914-2.914a.25.25 0 0 0-.177-.073ZM8 3.25a.75.75 0 0 1 .75.75v1.5h1.5a.75.75 0 0 1 0 1.5h-1.5v1.5a.75.75 0 0 1-1.5 0V7h-1.5a.75.75 0 0 1 0-1.5h1.5V4A.75.75 0 0 1 8 3.25Zm-3 8a.75.75 0 0 1 .75-.75h4.5a.75.75 0 0 1 0 1.5h-4.5a.75.75 0 0 1-.75-.75Z\"/></g>",
    'github-pr-draft':'<circle cx="6" cy="5" r="2"/><circle cx="6" cy="19" r="2"/><path d="M6 7v10"/><circle cx="18" cy="5" r="1.5"/><circle cx="18" cy="12" r="1.5"/><circle cx="18" cy="19" r="1.5"/>',
    'github-review-pending':'<circle cx="12" cy="12" r="4" fill="currentColor" stroke="none"/>',
    "github-review-waiting":"<g transform=\"scale(1.5)\" fill=\"currentColor\" stroke=\"none\"><path d=\"M8 0a8 8 0 1 1 0 16A8 8 0 0 1 8 0ZM1.5 8a6.5 6.5 0 1 0 13 0 6.5 6.5 0 0 0-13 0Zm7-3.25v2.992l2.028.812a.75.75 0 0 1-.557 1.392l-2.5-1A.751.751 0 0 1 7 8.25v-3.5a.75.75 0 0 1 1.5 0Z\"/></g>",
    'circle-check':'<circle cx="12" cy="12" r="9"/><path d="m8 12 3 3 5-6"/>',
    'github-ci-passed':'<circle cx="12" cy="12" r="11" fill="currentColor" stroke="none"/><path d="m7 12 3.5 3.5 6.5-7" fill="none" stroke="white" stroke-linecap="round" stroke-linejoin="round"/>',
    check:'<path d="m20 6-11 11-5-5"/>', x:'<path d="m6 6 12 12M6 18 18 6"/>',
    robot:'<rect x="4" y="6" width="16" height="13" rx="4"/><path d="M12 3v3M1 10v5m22-5v5"/><circle cx="9" cy="12" r="1"/><circle cx="15" cy="12" r="1"/>',
    'robot-sleeping':'<rect x="4" y="6" width="16" height="13" rx="4"/><path d="M1 10v5m22-5v5M8 12h2m4 0h2" stroke-linecap="round"/>',
    code:'<path d="m8 7-5 5 5 5m8-10 5 5-5 5m-3-12-2 14"/>',
    folder:'<path d="M20 20H4a2 2 0 0 1-2-2V6a2 2 0 0 1 2-2h4l2 3h10a2 2 0 0 1 2 2v9a2 2 0 0 1-2 2Z"/>',
    branch:'<path d="M6 3v12m12-6a9 9 0 0 1-9 9"/><circle cx="6" cy="18" r="3"/><circle cx="18" cy="6" r="3"/>',
    cpu:'<rect x="4" y="4" width="16" height="16" rx="2"/><rect x="8" y="8" width="8" height="8"/><path d="M9 1v3m6-3v3M9 20v3m6-3v3M1 9h3m-3 6h3m16-6h3m-3 6h3"/>',
    python:'<path fill="#3776ab" stroke="none" d="M12 2H8a3 3 0 0 0-3 3v3h7v1H4a3 3 0 0 0-3 3v3a3 3 0 0 0 3 3h2v-4a3 3 0 0 1 3-3h6a3 3 0 0 0 3-3V5a3 3 0 0 0-3-3Z"/><path fill="#ffd343" stroke="none" d="M12 22h4a3 3 0 0 0 3-3v-3h-7v-1h8a3 3 0 0 0 3-3V9a3 3 0 0 0-3-3h-1v4a3 3 0 0 1-3 3H9a3 3 0 0 0-3 3v3a3 3 0 0 0 3 3Z"/><circle cx="8.5" cy="5" r="1" fill="white" stroke="none"/><circle cx="15.5" cy="19" r="1" fill="white" stroke="none"/>',
    search:'<circle cx="10.5" cy="10.5" r="6.5"/><path d="m16 16 5 5"/>',
    terminal:'<path d="m4 6 4 4-4 4m8 4h8"/>', copy:'<rect x="8" y="8" width="13" height="13" rx="2"/><path d="M16 8V5a2 2 0 0 0-2-2H5a2 2 0 0 0-2 2v9a2 2 0 0 0 2 2h3"/>',
    person:'<circle cx="12" cy="7" r="4"/><path d="M4 21v-2a8 8 0 0 1 16 0v2"/>',
    chat:'<path d="M14 14H6l-4 4V5a2 2 0 0 1 2-2h10a2 2 0 0 1 2 2v7a2 2 0 0 1-2 2Z"/><path d="M8 17v1a2 2 0 0 0 2 2h8l4 3V10a2 2 0 0 0-2-2h-1"/>',
    message:'<path d="M21 15a2 2 0 0 1-2 2H7l-5 4V5a2 2 0 0 1 2-2h15a2 2 0 0 1 2 2Z"/>',
    sparkles:'<path d="m12 3 2.5 6.5L21 12l-6.5 2.5L12 21l-2.5-6.5L3 12l6.5-2.5ZM3 2v4M1 4h4"/>',
    power:'<path d="M12 2v10m-6.4-7.4a9 9 0 1 0 12.8 0"/>',
    settings:'<path d="m9 3 1-2h4l1 2 3 2 2 0 2 4-1 2v3l1 2-2 4-2 0-3 2-1 2h-4l-1-2-3-2H4l-2-4 1-2v-3L2 9l2-4h2Z"/><circle cx="12" cy="12" r="3"/>',
    linear:'<circle cx="12" cy="12" r="9"/><path d="m5 7 12 12M3 11l10 10M8 4l12 12"/>',
    pin:'<path d="M16 9V4l1-1H7l1 1v5l-3 3v2h6v7m2-7h6v-2l-3-3Z"/>',
    more:'<circle cx="5" cy="12" r="1" fill="currentColor"/><circle cx="12" cy="12" r="1" fill="currentColor"/><circle cx="19" cy="12" r="1" fill="currentColor"/>',
    info:'<circle cx="12" cy="12" r="9"/><path d="M12 11v6m0-10h.01"/>',
    'circle-alert':'<circle cx="12" cy="12" r="10"/><path d="M12 7v6m0 4h.01"/>',
    chart:'<rect x="2" y="13" width="3.5" height="8" rx="1"/><rect x="9" y="7" width="3.5" height="14" rx="1"/><path d="M16 11v10h4V11"/><circle cx="18" cy="3.5" r="2.2"/>'
  };
  const esc = value => String(value ?? '').replace(/[&<>"']/g, c => ({'&':'&amp;','<':'&lt;','>':'&gt;','"':'&quot;',"'":'&#39;'}[c]));
  const icon = name => name === 'engi'
    ? '<span class="engi-icon engi-engi-icon" aria-hidden="true"></span>'
    : `<span class="engi-icon" aria-hidden="true"><svg viewBox="0 0 24 24">${paths[name] || paths.message}</svg></span>`;
  const image = url => /^data:image\/(png|jpeg|svg\+xml);base64,[A-Za-z0-9+/=]+$/.test(url || '') || (location.protocol==='engi-resource:'&&/^\/api\/application\/[A-Za-z0-9_-]+$/.test(url||'')) ? url : '';
  function safeHTML(html) {
    const template = document.createElement('template'); template.innerHTML = html || '';
    const allowed = new Set(['P','BR','STRONG','B','EM','I','CODE','PRE','UL','OL','LI','BLOCKQUOTE','H1','H2','H3','H4','HR','A','TABLE','THEAD','TBODY','TR','TH','TD','DEL','IMG']);
    for (const element of Array.from(template.content.querySelectorAll('*'))) {
      const dark=element.getAttribute('data-code-dark'),light=element.getAttribute('data-code-light');
      const language=element.tagName==='PRE'?element.getAttribute('data-code-language'):null;
      const syntax=element.tagName==='SPAN'&&element.parentElement?.tagName==='CODE'&&element.parentElement.parentElement?.tagName==='PRE'&&/^[0-9a-f]{6}$/.test(dark||'')&&/^[0-9a-f]{6}$/.test(light||'');
      if (!syntax && !allowed.has(element.tagName)) { element.replaceWith(document.createTextNode(element.textContent)); continue; }
      for (const attribute of Array.from(element.attributes)) if (!(element.tagName === 'A' && attribute.name === 'href' && (/^(https?:|mailto:)/i.test(attribute.value) || /^\/api\/(?:image|source)\/[A-Za-z0-9_-]+\/[A-Za-z0-9_-]+$/.test(attribute.value))) && !(element.tagName === 'IMG' && attribute.name === 'src' && /^\/api\/image\/[A-Za-z0-9_-]+\/[A-Za-z0-9_-]+$/.test(attribute.value))) element.removeAttribute(attribute.name);
      if(language&&Array.from(language).length<=64&&!/[\x00-\x1f\x7f]/.test(language))element.setAttribute('data-code-language',language);
      if(syntax){element.className='engi-code-token';element.style.setProperty('--engi-code-dark','#'+dark);element.style.setProperty('--engi-code-light','#'+light);}
    }
    return template.innerHTML;
  }
  // Legacy settings and the repository operation dialog still reconcile markup.
  // Session cards and quota components use data-driven updaters in components/.
  const stableParts = new Set(['engi-row','engi-detail','engi-clip','engi-detail-content','engi-messages','engi-latest','engi-meta','engi-pr','engi-composer','engi-work-status','engi-session-body','engi-session-footer']);
  function nodeKey(node) {
    if(node.nodeType!==Node.ELEMENT_NODE)return null;
    if(node.hasAttribute('data-render-key'))return node.getAttribute('data-render-key');
    if(node.hasAttribute('data-focus'))return 'focus:'+node.getAttribute('data-focus');
    return [...node.classList].find(name=>stableParts.has(name))||null;
  }
  function compatible(a,b) { return a.nodeType===b.nodeType&&a.nodeName===b.nodeName&&nodeKey(a)===nodeKey(b); }
  function patchNode(node,next) {
    if(node.nodeType!==Node.ELEMENT_NODE) {
      if(node.nodeValue!==next.nodeValue)node.nodeValue=next.nodeValue;
      return;
    }
    if(node.matches('.engi-composer')&&node.classList.contains('is-inline'))next.classList.add('is-inline');
    for(const attr of [...node.attributes]) {
      // These attributes belong to live layout/focus, not snapshot markup.
      if(attr.name==='data-initial-keyboard-focus'||(attr.name==='style'&&node.matches('.engi-session,.engi-row,.engi-compose-input,.engi-previous,.engi-message-dot,.engi-user-marker')))continue;
      if(attr.name==='hidden'&&node.matches('.engi-command-expand'))continue;
      if(!next.hasAttribute(attr.name))node.removeAttribute(attr.name);
    }
    for(const attr of next.attributes) {
      if(attr.name==='hidden'&&node.matches('.engi-command-expand'))continue;
      if(node.getAttribute(attr.name)!==attr.value)node.setAttribute(attr.name,attr.value);
    }
    // Input values, selections and IME composition are owned by the editor.
    if(!node.matches('input,textarea')&&!(node.matches('.engi-open-title')&&node.textContent===next.textContent))patchChildren(node,next);
  }
  function placeNode(parent,node,before) {
    if(node===before)return;
    if(typeof parent.moveBefore==='function'&&node.isConnected&&parent.isConnected){parent.moveBefore(node,before);return;}
    const focused=node.contains(document.activeElement)?document.activeElement:null;
    const selection=focused&&'selectionStart' in focused?[focused.selectionStart,focused.selectionEnd]:null;
    parent.insertBefore(node,before);
    if(focused&&document.activeElement!==focused){focused.focus({preventScroll:true});if(selection&&selection[0]!==null)try{focused.setSelectionRange(...selection);}catch{}}
  }
  function patchChildren(parent,next) {
    const remaining=new Set(parent.childNodes);
    let cursor=parent.firstChild;
    for(const child of next.childNodes) {
      const key=nodeKey(child);
      const match=cursor&&remaining.has(cursor)&&compatible(cursor,child)?cursor:
        [...remaining].find(node=>compatible(node,child)&&(key!==null||nodeKey(node)===null));
      const node=match||child.cloneNode(true);
      if(match){remaining.delete(match);patchNode(match,child);}
      if(node!==cursor)parent.insertBefore(node,cursor);
      cursor=node.nextSibling;
    }
    for(const node of remaining)node.remove();
  }
  function text(node,value) { if(node.textContent!==value)node.textContent=value; }
  const renderedHTML = new WeakMap();
  function patchHTML(node,html) {
    if(renderedHTML.get(node)===html)return;
    const template=document.createElement('template');template.innerHTML=html;
    patchChildren(node,template.content);renderedHTML.set(node,html);
  }
  // Rasterize a bounded two-tile period once. Resizing a document-wide filtered
  // SVG on every disclosure frame can invalidate a huge mobile GPU surface.
  function prepareBackdrop(product,ready) {
    const source=product.querySelector('.engi-mesh');
    const svg=source.cloneNode(true),ns='http://www.w3.org/2000/svg';
    svg.setAttribute('xmlns',ns);svg.setAttribute('width','460');svg.setAttribute('height','2000');svg.setAttribute('viewBox','0 0 460 2000');
    const tiles=svg.querySelector('.engi-mesh-tiles');
    tiles.replaceChildren(...[-1,0,1,2].map(index=>{
      const use=document.createElementNS(ns,'use');use.setAttribute('href','#engi-mesh-art-0');
      use.setAttribute('transform',Math.abs(index)%2?`translate(460 ${index*1000}) scale(-1 1)`:`translate(0 ${index*1000})`);return use;
    }));
    svg.querySelector(':scope > rect').setAttribute('height','2000');
    const filter=document.createElementNS(ns,'filter');filter.id='engi-raster-soft';
    filter.setAttribute('x','-20%');filter.setAttribute('y','-10%');filter.setAttribute('width','140%');filter.setAttribute('height','120%');
    const blur=document.createElementNS(ns,'feGaussianBlur');blur.setAttribute('stdDeviation','14');filter.append(blur);svg.querySelector('defs').append(filter);
    const layer=document.createElementNS(ns,'g');layer.setAttribute('filter','url(#engi-raster-soft)');
    for(const child of [...svg.children])if(child.tagName!=='defs')layer.append(child);
    svg.append(layer);
    const image=new Image();
    image.onload=()=>{
      if(!source.isConnected)return;
      try {
        const canvas=document.createElement('canvas');canvas.width=460;canvas.height=2000;
        const context=canvas.getContext('2d');if(!context)return;
        context.drawImage(image,0,0);
        const raster=document.createElement('div');raster.className='engi-mesh-raster';raster.setAttribute('aria-hidden','true');
        raster.style.backgroundImage=`url("${canvas.toDataURL('image/png')}")`;
        source.replaceWith(raster);ready();
      } catch { /* Keep the original artwork if this browser cannot rasterize SVG. */ }
    };
    image.src='data:image/svg+xml;charset=utf-8,'+encodeURIComponent(new XMLSerializer().serializeToString(svg));
  }
  function focusRect(node) {
    return (node.matches('input[type="radio"]')?node.closest('.engi-answer'):node)?.getBoundingClientRect();
  }
  function nearestFocus(current, targets, direction) {
    const source = focusRect(current);
    if (!source) return null;

    const sourceX = (source.left + source.right) / 2;
    const sourceY = (source.top + source.bottom) / 2;
    const horizontal = direction === 'ArrowLeft' || direction === 'ArrowRight';
    const candidates = [];

    for (const element of targets) {
      if (element === current) continue;
      const rect = focusRect(element);
      if (!rect || !rect.width || !rect.height) continue;

      const centerX = (rect.left + rect.right) / 2;
      const centerY = (rect.top + rect.bottom) / 2;
      let gap;
      let forward;
      let cross;

      switch (direction) {
        case 'ArrowUp':
          gap = source.top - rect.bottom;
          forward = sourceY - centerY;
          cross = Math.max(0, rect.left - sourceX, sourceX - rect.right);
          break;
        case 'ArrowDown':
          gap = rect.top - source.bottom;
          forward = centerY - sourceY;
          cross = Math.max(0, rect.left - sourceX, sourceX - rect.right);
          break;
        case 'ArrowLeft':
          gap = source.left - rect.right;
          forward = sourceX - centerX;
          cross = Math.max(0, rect.top - sourceY, sourceY - rect.bottom);
          break;
        case 'ArrowRight':
          gap = rect.left - source.right;
          forward = centerX - sourceX;
          cross = Math.max(0, rect.top - sourceY, sourceY - rect.bottom);
          break;
        default:
          return null;
      }

      if (gap < -0.5 || forward <= 0.5) continue;
      candidates.push({
        element,
        usage: element.closest('.engi-usage-windows') !== null,
        gap: Math.max(0, gap),
        crossDistance: cross,
        sameRow: rect.top < source.bottom - 0.5 && rect.bottom > source.top + 0.5,
        crossCenterDistance: horizontal
          ? Math.abs(centerY - sourceY)
          : Math.abs(centerX - sourceX),
        forwardStart: horizontal ? rect.left : rect.top,
        forwardEnd: horizontal ? rect.right : rect.bottom,
      });
    }

    // Usage controls are a fallback only after checking the requested direction.
    const regularCandidates = candidates.filter(candidate => !candidate.usage);
    const preferred = regularCandidates.length ? regularCandidates : candidates;
    // Left/right stays in the current visual row whenever it has a neighbor.
    const sameRow = horizontal ? preferred.filter(candidate => candidate.sameRow) : [];
    const available = sameRow.length ? sameRow : preferred;

    // First find the nearest nonoverlapping row/column along the arrow.
    // Keep its bounds fixed: overlapping neighbors must not grow it transitively.
    const anchor = available.reduce((nearest, candidate) => {
      if (!nearest || candidate.gap < nearest.gap ||
          (candidate.gap === nearest.gap &&
           (candidate.crossDistance < nearest.crossDistance ||
            (candidate.crossDistance === nearest.crossDistance &&
             candidate.crossCenterDistance < nearest.crossCenterDistance)))) {
        return candidate;
      }
      return nearest;
    }, null);
    if (!anchor) return null;

    let best = null;
    for (const candidate of available) {
      const overlapsAnchor = candidate.forwardStart < anchor.forwardEnd &&
        candidate.forwardEnd > anchor.forwardStart;
      if (!overlapsAnchor) continue;
      if (!best || candidate.crossDistance < best.crossDistance ||
          (candidate.crossDistance === best.crossDistance &&
           (candidate.crossCenterDistance < best.crossCenterDistance ||
            (candidate.crossCenterDistance === best.crossCenterDistance &&
             candidate.gap < best.gap)))) {
        best = candidate;
      }
    }
    return best?.element ?? null;
  }

  function mount(root, send, options = {}) {
    root.classList.add('engi-initial-render');
    root.classList.add('engi-inset-composer');
    root.classList.add('engi-user-timeline');
    root.classList.toggle('engi-preview-lighter-quota',options.live!==true&&new URLSearchParams(location.search).get('quota')==='light');
    root.classList.add('engi-preview-compact-hovers');
    root.innerHTML = '<div class="engi-stage"><div class="engi-product"></div></div>';
    const product = root.querySelector('.engi-product');
    product.append(document.getElementById('engi-shell').content.cloneNode(true)); product.tabIndex = -1;
    product.querySelector('.engi-overview').remove();
    product.querySelector('.engi-usage-windows').remove();
    const headerMetrics = document.createElement('div');
    const updateHeaderMetrics = window.EngiViews.createHeaderMetrics({quotaStyle});
    let headerMetricsModel = {counts: {}, usage: {windows: []}};
    updateHeaderMetrics(headerMetrics, headerMetricsModel);
    root.classList.add('engi-preview-stacked-header');
    {
      const brand=product.querySelector('.engi-brand');
      const statusRow = document.createElement('div');
      statusRow.className = 'engi-brand-status';
      statusRow.append(headerMetrics);
      brand.append(statusRow);
      const menu=brand.closest('.engi-menu'),backdrop=menu.querySelector('.engi-backdrop');
      const wave=brand.querySelector('.engi-wave');
      if(wave){wave.classList.add('engi-scrolling-header-wave');backdrop.append(wave);}
      menu.insertBefore(brand,menu.querySelector('.engi-list'));
    }
    if(options.native||(options.live!==true&&new URLSearchParams(location.search).get('pin')==='true')){
      const pin=document.createElement('button');pin.type='button';pin.className='engi-icon-button engi-preview-unpin';pin.dataset.command='preview-pin';pin.setAttribute('aria-label','Detach window from menu bar');pin.title='Detach window from menu bar';pin.innerHTML=icon('pin');product.querySelector('.engi-tools').append(pin);
    }
    product.querySelector('[data-command="settings"]').innerHTML = icon('settings');
    product.querySelector('[data-command="quit"]').innerHTML = icon('power');
    const list = product.querySelector('.engi-list'), groups = product.querySelector('.engi-session-groups');
    const sessionControls = document.createElement('footer');
    sessionControls.className = 'engi-session-controls';
    sessionControls.setAttribute('aria-label', 'Monitor controls');
    sessionControls.append(product.querySelector('[data-command="quit"]'), product.querySelector('[data-command="settings"]'));
    const newButton = document.createElement('button');
    newButton.type = 'button';
    newButton.className = 'engi-action engi-new-button';
    newButton.dataset.command = 'new-conversation';
    newButton.textContent = 'Add';
    newButton.title = 'Add Codex conversation';
    list.after(sessionControls);
    const sessionRail = document.createElement('nav');
    sessionRail.className = 'engi-session-rail';
    sessionRail.setAttribute('aria-label', 'Sessions');
    sessionRail.hidden = true;
    list.before(sessionRail);
    sessionRail.addEventListener('click', event => {
      const card = event.target.closest('.engi-session-summary');
      if (!card) return;
      if (event.target.closest('[data-part="summary-request"],[data-part="agent-request"]')) return;
      const control = event.target.closest('a, button, input, textarea, select, label');
      if (control && !control.matches('.engi-open')) return;
      event.stopPropagation();
      openSession(card.dataset.session);
    });
    const splitViewport = window.matchMedia('(min-width: 1100px)');
    let splitMode = splitViewport.matches;
    let compactPullRequest = false;
    let railModels = [];
    const chatPositions = new Map();
    root.classList.toggle('engi-split-mode', splitMode);
    function updateSplitMode() {
      splitMode = splitViewport.matches;
      if (splitMode) { compactPullRequest = false; root.classList.remove('engi-pr-mode'); }
      root.classList.toggle('engi-split-mode', splitMode);
      updateSplitWidth();
      setSnapshot(snapshot);
      if (splitMode) updateRightPanel.resume();
      else updateRightPanel.pause();
    }
    splitViewport.addEventListener('change', updateSplitMode);
    const splitMenu = list.closest('.engi-menu');
    let rightPanelWidth = 280;
    splitMenu.style.setProperty('--engi-pr-panel-width', `${rightPanelWidth}px`);
    const rightPanel = document.createElement('aside');
    splitMenu.append(rightPanel);
    const detailFailures = new Map();
    let rightPanelTab = 'pull-request';
    const scriptListings = new Map();
    const recentLaunchesKey = 'engi.recentLaunchers.v1';
    const recentLaunches = new Map();
    const recentDirectory = directory => directory.replace(/\/+$/, '') || '/';
    try {
      const saved = Array.isArray(window.EngiSavedRecentLaunchers) ? window.EngiSavedRecentLaunchers
        : JSON.parse(localStorage.getItem(recentLaunchesKey)) || [];
      for (const [directory, entries] of saved) {
        if (typeof directory !== 'string' || !Array.isArray(entries)) continue;
        const launches = new Map();
        for (const entry of entries) {
          const launch = typeof entry === 'string' ? {path: entry, args: []} : entry;
          if (typeof launch?.path !== 'string' || !Array.isArray(launch.args) || !launch.args.every(arg => typeof arg === 'string')) continue;
          if (!launches.has(launch.path)) launches.set(launch.path, {path: launch.path, args: launch.args, state: launch.state && typeof launch.state === 'object' ? launch.state : null});
        }
        recentLaunches.set(recentDirectory(directory), [...launches.values()].slice(0, 5));
      }
    } catch {}
    if (options.native && recentLaunches.size && !Array.isArray(window.EngiSavedRecentLaunchers)) {
      Promise.resolve(emit({type: 'recent-launchers', entries: [...recentLaunches].slice(-50)})).catch(() => {});
    }
    function rememberLauncher(directory, path, args, state) {
      directory = recentDirectory(directory);
      const launches = [{path, args: [...args], state}, ...(recentLaunches.get(directory) || []).filter(previous => previous.path !== path)].slice(0, 5);
      recentLaunches.delete(directory);
      recentLaunches.set(directory, launches);
      const entries = [...recentLaunches].slice(-50);
      try { localStorage.setItem(recentLaunchesKey, JSON.stringify(entries)); } catch {}
      if (options.native) {
        window.EngiSavedRecentLaunchers = entries;
        Promise.resolve(emit({type: 'recent-launchers', entries})).catch(() => {});
      }
    }
    function scriptSource() {
      const session = snapshot.sessions.find(session => session.id === selectedSession);
      const entry = snapshot.repositoryEntries?.find(entry => entry.id === selectedSession);
      return session?.fullDirectory || session?.directory || entry?.directory || '';
    }
    function requestScripts(force = false) {
      const id = selectedSession, source = scriptSource();
      if (!id || destroyed) return;
      const cached = scriptListings.get(id);
      if (cached?.source === source && (cached.loading || !force)) return;
      const pending = {...(cached?.source === source ? cached : {}), source,
        files: cached?.source === source ? cached.files : [], loading: true, error: null};
      scriptListings.set(id, pending);
      renderRepositoryEntries();
      Promise.resolve().then(() => emit({type: 'scripts', session: id})).then(listing => {
        if (!listing || !Array.isArray(listing.files)) throw Error('Could not load scripts');
        if (destroyed || scriptListings.get(id) !== pending) return;
        scriptListings.set(id, {...listing, source, loading: false});
        if (selectedSession === id) renderRepositoryEntries();
      }).catch(error => {
        if (destroyed || scriptListings.get(id) !== pending) return;
        scriptListings.set(id, {...pending, loading: false, error: error.message || String(error)});
        if (selectedSession === id) renderRepositoryEntries();
      });
    }

    const scriptRuns = new Map(), scriptInputQueues = new Map(), scriptRunSummaries = new Map();
    let scriptSummaryReadAt = 0, scriptStartSerial = 0;
    let scriptPollTimer = null, scriptPollPending = false, scriptPollEpoch = 0;
    function runsForSession(id) {
      if (!scriptRuns.has(id)) scriptRuns.set(id, new Map());
      return scriptRuns.get(id);
    }
    function runCounts(id) {
      const runs = new Map([...(scriptRunSummaries.get(id) || []), ...(scriptRuns.get(id) || [])]);
      if (!runs.size) return null;
      const counts = {running: 0, succeeded: 0, failed: 0};
      for (const run of runs.values()) {
        const status = run.phase !== 'exited' ? 'running' : run.code === 0 ? 'succeeded' : 'failed';
        counts[status]++;
      }
      return counts;
    }
    function applyScriptRuns(id, reply, complete = false, pendingKey = null) {
      if (!reply || !Array.isArray(reply.runs)) throw Error('Could not read the script terminal');
      const runs = runsForSession(id), received = new Set();
      let changed = false;
      for (const update of reply.runs) {
        received.add(update.id);
        const previous = (pendingKey && runs.get(pendingKey)) || runs.get(update.id);
        const different = !previous || Boolean(pendingKey) || Boolean(update.output) || update.reset ||
          Object.entries(update).some(([key, value]) => key !== 'output' && key !== 'reset' &&
            !window.EngiViews.core.equal(previous[key], value));
        if (!different) continue;
        changed = true;
        const raw = ((update.reset || previous?.id !== update.id ? '' : previous.raw || '') + update.output).slice(-131072);
        const outputStart = update.cursor - new TextEncoder().encode(update.output).length;
        if (pendingKey) runs.delete(pendingKey);
        runs.set(update.id, {...previous, ...update, key: previous?.key || update.id, raw, outputStart});
      }
      if (complete) for (const [runId, run] of runs) {
        if (run.phase === 'running' && !received.has(run.id)) {
          changed = true;
          runs.set(runId, {...run, phase: 'exited', error: 'The script process is no longer available'});
        }
      }
      return changed;
    }
    function scriptsPanelVisible() {
      return !destroyed && (!document.hidden || options.preview) && (splitMode || compactPullRequest) &&
        currentRightPanelModel?.tabs?.some(tab => tab._key === 'scripts' && tab.selected);
    }
    function scriptPollSessions() {
      if (destroyed || (document.hidden && !options.preview)) return [];
      const ids = new Set(scriptsPanelVisible() && selectedSession ? [selectedSession] : []);
      for (const [id, runs] of scriptRuns) {
        if ([...runs.values()].some(run => run.phase === 'running')) ids.add(id);
      }
      if (!ids.size && (snapshot.sessions.length || snapshot.repositoryEntries?.length)) ids.add(null);
      return [...ids];
    }
    function ensureScriptPolling(delay = 0) {
      if (!scriptPollSessions().length || scriptPollPending || scriptPollTimer !== null) return;
      scriptPollTimer = setTimeout(pollScriptRuns, delay);
    }
    let scriptSummarySignature = null;
    function pollScriptRuns() {
      let changed = false;
      scriptPollTimer = null;
      const ids = scriptPollSessions(), epoch = scriptPollEpoch;
      if (!ids.length) return;
      scriptPollPending = true;
      const readSummaries = async () => {
        if (Date.now() - scriptSummaryReadAt < 2000) return;
        scriptSummaryReadAt = Date.now();
        try {
          const reply = await emit({type: 'script', request: {action: 'list'}});
          if (destroyed || epoch !== scriptPollEpoch || !Array.isArray(reply?.runs)) return;
          const signature = JSON.stringify(reply.runs.map(run => [run.id, run.session, run.phase, run.code, run.error])
            .sort((a, b) => String(a[0]).localeCompare(String(b[0]))));
          if (signature === scriptSummarySignature) return;
          scriptSummarySignature = signature;
          changed = true;
          scriptRunSummaries.clear();
          for (const run of reply.runs) {
            if (!scriptRunSummaries.has(run.session)) scriptRunSummaries.set(run.session, new Map());
            scriptRunSummaries.get(run.session).set(run.id, run);
          }
          for (const [id, runs] of scriptRuns) {
            const summary = scriptRunSummaries.get(id);
            for (const [runId, run] of runs) {
              const current = summary?.get(runId);
              if (current?.id === run.id) runs.set(runId, {...run, phase: current.phase, code: current.code, error: current.error});
              else if (!current && run.phase !== 'starting') runs.delete(runId);
            }
            if (!runs.size) scriptRuns.delete(id);
          }
        } catch { /* Retain the last summary and retry on the next poll. */ }
      };
      Promise.all([readSummaries(), ...ids.filter(Boolean).map(async id => {
        const cursors = Object.fromEntries([...runsForSession(id).values()].filter(run => run.id).map(run => [run.id, run.cursor]));
        try {
          const reply = await emit({type: 'script', request: {action: 'poll', session: id, cursors}});
          if (!destroyed && epoch === scriptPollEpoch) changed = applyScriptRuns(id, reply, true) || changed;
        } catch (error) {
          if (destroyed || epoch !== scriptPollEpoch) return;
          for (const [runId, run] of runsForSession(id)) {
            if (run.phase === 'running' && run.error !== (error.message || String(error))) {
              changed = true;
              runsForSession(id).set(runId, {...run, error: error.message || String(error)});
            }
          }
        }
      })]).then(() => {
        if (changed && !destroyed && epoch === scriptPollEpoch) renderRepositoryEntries();
      }).finally(() => {
        scriptPollPending = false;
        const active = [...scriptRuns.values()].some(runs => [...runs.values()].some(run => run.phase === 'running'));
        ensureScriptPolling(active || scriptsPanelVisible() ? 250 : 2000);
      });
    }
    function scriptAction(action, target, args = [], sessionId = selectedSession) {
      const id = sessionId, runs = runsForSession(id);
      const previous = action === 'start' ? null : runs.get(target);
      const path = action === 'start' ? target : previous?.path;
      if (!path) return Promise.resolve();
      const key = action === 'start' ? `pending-${++scriptStartSerial}` : target;
      const directory = scriptSource();
      const launchState = scriptLaunchStates.get(launchKey(path)) || {};
      const savedState = JSON.parse(JSON.stringify({command: launchState.command || '', extra: launchState.extra || '',
        enabled: launchState.enabled || {}, values: launchState.values || {}}));
      const request = {action, session: id};
      if (action === 'remove') {
        if (previous.phase !== 'exited') return Promise.resolve();
        scriptPollEpoch++;
        if (!previous.id) {
          runs.delete(key);
          renderRepositoryEntries();
          return Promise.resolve();
        }
      }
      if (action === 'start') {
        scriptPollEpoch++;
        request.path = path;
        request.args = args;
        runs.set(key, {key, path, args, phase: 'starting', text: '', raw: ''});
        renderRepositoryEntries();
      } else {
        if (!previous.id) return Promise.resolve();
        request.run = previous.id;
      }
      return Promise.resolve().then(() => emit({type: 'script', request})).then(reply => {
        if (destroyed) return;
        applyScriptRuns(id, reply, false, action === 'start' ? key : null);
        if (action === 'start' && reply.runs.some(run => run.path === path && run.id && !run.error)) rememberLauncher(directory, path, args, savedState);
        if (action === 'remove' && runs.get(key)?.id === previous.id) {
          runs.delete(key);
          scriptRunSummaries.get(id)?.delete(key);
          scriptSizes.delete(previous.id);
        }
        if (selectedSession === id) renderRepositoryEntries();
        ensureScriptPolling(0);
      }).catch(error => {
        if (destroyed) return;
        const run = runs.get(key) || {key, path};
        runs.set(key, {...run, phase: action === 'start' ? 'exited' : run.phase, error: error.message || String(error)});
        if (selectedSession === id) renderRepositoryEntries();
      });
    }
    function sendScriptInput(runId, data, binary = false, id = selectedSession) {
      const run = runsForSession(id).get(runId);
      if (!run?.id || run.phase !== 'running' || !data) return;
      // Preserve keystroke order even when HTTP responses arrive out of order.
      let queued = scriptInputQueues.get(run.id) || Promise.resolve();
      let chunk = binary ? [] : '';
      const send = value => {
        queued = queued.then(() => {
          return emit({type: 'script', request: {action: binary ? 'input_bytes' : 'input', session: id, run: run.id, data: value}});
        }).catch(error => {
          const current = runsForSession(id).get(runId);
          if (!destroyed && current?.id === run.id) {
            runsForSession(id).set(runId, {...current, error: error.message || String(error)});
            if (selectedSession === id) renderRepositoryEntries();
          }
        });
      };
      for (const character of data) {
        if (binary) chunk.push(character); else chunk += character;
        if (chunk.length >= 1024) { send(chunk); chunk = binary ? [] : ''; }
      }
      if (chunk.length) send(chunk);
      scriptInputQueues.set(run.id, queued);
      queued.finally(() => { if (scriptInputQueues.get(run.id) === queued) scriptInputQueues.delete(run.id); });
    }
    function scriptVisibilityChanged() { ensureScriptPolling(); }
    document.addEventListener('visibilitychange', scriptVisibilityChanged);

    const scriptLaunchStates = new Map();
    const launchKey = path => `${selectedSession}\0${path}`;
    function launchScript(path, recent = null) {
      if (scriptLaunchStates.get(launchKey(path))?.open) {
        confirmScriptLaunch(path);
        return;
      }
      const script = scriptListings.get(selectedSession)?.files.find(script => script.path === path);
      if (!script?.launch?.hasArguments && !script?.launch?.options?.length && !script?.launch?.commands?.length && !recent?.args?.length) return scriptAction('start', path);
      const optionIds = new Set((script?.launch?.options || []).map(option => option.id));
      const incompatible = recent?.state && Object.keys({...recent.state.enabled, ...recent.state.values})
        .some(id => !optionIds.has(id));
      const restored = recent ? !incompatible && recent.state || {
        extra: (recent.args || []).map(arg => JSON.stringify(arg)).join(' '),
      } : scriptLaunchStates.get(launchKey(path));
      scriptLaunchStates.set(launchKey(path), {...restored, open: true, origin: recent ? 'recent' : 'list'});
      renderRepositoryEntries();
    }
    function editScriptLaunch(path, change) {
      const key = launchKey(path), state = scriptLaunchStates.get(key) || {};
      const next = {...state, ...change, enabled: {...state.enabled}, values: {...state.values}};
      if (change.option != null) {
        if (change.enabled != null) {
          next.enabled[change.option] = change.enabled;
          const script = scriptListings.get(selectedSession)?.files.find(script => script.path === path);
          const option = script?.launch?.options.find(option => option.id === change.option);
          if (change.enabled && option?.exclusive) for (const other of script.launch.options) {
            if (other.id !== option.id && other.exclusive === option.exclusive) next.enabled[other.id] = false;
          }
        }
        if (change.value != null) next.values[change.option] = change.value;
      }
      scriptLaunchStates.set(key, next);
      renderRepositoryEntries();
    }
    function confirmScriptLaunch(path) {
      const script = scriptListings.get(selectedSession)?.files.find(script => script.path === path);
      if (!script) return;
      const state = scriptLaunchStates.get(launchKey(path)) || {};
      const form = window.EngiViews.scriptLaunchModel(script, state);
      if (form.error) return;
      scriptLaunchStates.set(launchKey(path), {...state, open: false});
      scriptAction('start', path, form.argv);
    }
    const scriptSizes = new Map();
    function resizeScript(id, runId, columns, rows) {
      const run = runsForSession(id).get(runId);
      if (!run?.id || run.phase !== 'running') return;
      columns = Math.max(2, Math.min(500, columns)); rows = Math.max(2, Math.min(200, rows));
      const key = `${run.id}:${columns}:${rows}`;
      if (scriptSizes.get(run.id) === key) return;
      scriptSizes.set(run.id, key);
      Promise.resolve(emit({type: 'script', request: {action: 'resize', session: id, run: run.id, columns, rows}})).catch(error => {
        scriptSizes.delete(run.id);
        if (!destroyed && runsForSession(id).get(runId)?.id === run.id) {
          runsForSession(id).set(runId, {...runsForSession(id).get(runId), error: error.message || String(error)});
        }
      });
    }
    const scriptTerminals = window.EngiViews.createScriptTerminals({
      icon, parent: product,
      stop: (id, runId) => scriptAction('stop', runId, [], id),
      input: (id, runId, data, binary) => sendScriptInput(runId, data, binary, id), resize: resizeScript,
    });
    const diffDialog = window.EngiViews.createDiffDialog(product, {icon, emit: message => emit(message)});
    const updateRightPanel = window.EngiViews.createRightPanel({icon, safeHTML, terminals: scriptTerminals,
      emit: message => emit(message),
      isAgentVisible: id => !destroyed && (splitMode || compactPullRequest) && rightPanelTab === 'agent' &&
        (selectedSession === id || Boolean(folderGroups.get(selectedSession)?.members.some(member => member.id === id))),
      openAgentDiff: file => {
        const entry = (snapshot.repositoryEntries || []).find(entry => entry.id === selectedSession);
        const source = snapshot.sessions.find(session => session.id === selectedSession)
          || (entry ? repositorySession(entry) : null);
        if (!source) return;
        const directory = (source.fullDirectory || source.directory || '').replace(/\/$/, '');
        const relative = file.startsWith(directory + '/') ? file.slice(directory.length + 1) : file;
        diffDialog.open(source, relative);
      },
      refreshPullRequest: () => requestPullRequestDetails(true),
      openSettings: () => settings.open(),
      refreshRun: () => requestScripts(true),
      runScript: launchScript,
      editScriptLaunch, confirmScriptLaunch,
      cancelScriptLaunch: path => editScriptLaunch(path, {open:false}),
      stopScript: path => scriptAction('stop', path),
      removeTerminal: path => scriptAction('remove', path),
      scriptInput: sendScriptInput,
      selectTab: tab => {
        rightPanelTab = tab;
        renderRepositoryEntries();
      },
    });
    function openRightPanel(tab = rightPanelTab) {
      if (!selectedSession) return;
      const model = window.EngiViews.rightPanelModel(snapshot, selectedSession, {tab});
      if (!model.tabs.length) return;
      rightPanelTab = model.tabs.find(item => item.selected)._key;
      if (!splitMode) {
        chatPositions.set(selectedSession, readingPosition(sessionNode(selectedSession)));
        compactPullRequest = true;
        root.classList.add('engi-pr-mode');
        document.activeElement?.blur();
      }
      setSnapshot(snapshot);
      updateRightPanel.resume();
      rightPanel.querySelector('.engi-right-panel-view:not([hidden]) .engi-pr-back')?.focus({preventScroll: true});
    }
    function openPullRequest() {
      if (!selectedSession || !window.EngiViews.rightPanelModel(snapshot, selectedSession).items.length) return;
      openRightPanel('pull-request');
    }
    function backToChat() {
      updateRightPanel.pause();
      compactPullRequest = false;
      root.classList.remove('engi-pr-mode');
      setSnapshot(snapshot);
      requestAnimationFrame(() => {
        restoreReadingPosition(sessionNode(selectedSession), chatPositions.get(selectedSession), false);
        sessionNode(selectedSession)?.querySelector('.engi-chat-back')?.focus({preventScroll: true});
      });
    }
    function requestPullRequestDetails(force) {
      const item = currentRightPanelModel?.items[0];
      if (!selectedSession || !item) return;
      const url = item.pullRequest.pullRequest.pull_request.url;
      detailFailures.delete(url);
      const failed = error => {
        detailFailures.set(url, error?.message || 'Could not load pull request details. Try refreshing.');
        if (!destroyed) setSnapshot(snapshot);
      };
      Promise.resolve(emit({type: 'pull_request_details', session: selectedSession, force}))
        .then(accepted => { if (accepted === false) failed(); }, failed);
    }
    let pendingCommentsUrl = null;
    function scrollPullRequestComments() {
      const current = currentRightPanelModel?.items[0];
      if (!current || current.pullRequest.pullRequest.pull_request.url !== pendingCommentsUrl) return;
      const discussion = rightPanel.querySelector('[data-discussion-heading]');
      if (!discussion) return;
      pendingCommentsUrl = null;
      const scroller = rightPanel.querySelector('.engi-pull-request-list');
      scroller.scrollTop += discussion.getBoundingClientRect().top - scroller.getBoundingClientRect().top;
    }
    let detailsSelection = null;
    let currentRightPanelModel = {items: [], tabs: [], scripts: {files: []}, loading: true};
    updateRightPanel(rightPanel, currentRightPanelModel);
    function createDivider(label, className) {
      const divider = document.createElement('div');
      divider.className = `engi-split-divider ${className}`;
      divider.tabIndex = 0;
      divider.setAttribute('role', 'separator');
      divider.setAttribute('aria-label', label);
      divider.setAttribute('aria-orientation', 'vertical');
      splitMenu.append(divider);
      return divider;
    }
    const splitDivider = createDivider('Resize session list', 'engi-session-divider');
    const prDivider = createDivider('Resize pull request panel', 'engi-pr-divider');
    let splitRatio = 0.42;
    try {
      const saved = Number(localStorage.getItem('engi.splitRatio'));
      if (saved > 0 && saved < 1) splitRatio = saved;
      const savedWidth = Number(localStorage.getItem('engi.prPanelWidth'));
      if (savedWidth >= 240 && savedWidth <= 2000) rightPanelWidth = savedWidth;
    } catch { /* Storage may be unavailable in an embedded view. */ }

    function updateSplitWidth() {
      if (!splitMode) return;
      const width = splitMenu.clientWidth;
      if (!width) return;
      const right = Math.max(240, Math.min(rightPanelWidth, width - 320 - 400));
      const left = Math.max(320, Math.min(width - 400 - right, width * splitRatio));
      for (const [property, value] of [['--engi-split-width', left], ['--engi-pr-panel-width', right]]) {
        if (splitMenu.style.getPropertyValue(property) !== `${value}px`) {
          splitMenu.style.setProperty(property, `${value}px`);
          scheduleLayout();
        }
      }
      for (const [divider, minimum, maximum, value] of [
        [splitDivider, 320, width - 400 - right, left],
        [prDivider, 240, width - left - 400, right],
      ]) {
        divider.setAttribute('aria-valuemin', String(Math.round(minimum / width * 100)));
        divider.setAttribute('aria-valuemax', String(Math.round(maximum / width * 100)));
        divider.setAttribute('aria-valuenow', String(Math.round(value / width * 100)));
      }
    }
    function saveSplitWidth() {
      try {
        localStorage.setItem('engi.splitRatio', String(splitRatio));
        localStorage.setItem('engi.prPanelWidth', String(rightPanelWidth));
      } catch { /* Optional preferences. */ }
    }
    function moveSplitDivider(clientX) {
      const bounds = splitMenu.getBoundingClientRect();
      const right = rightPanel.getBoundingClientRect().width;
      const left = Math.max(320, Math.min(bounds.width - 400 - right, clientX - bounds.left));
      splitRatio = left / bounds.width;
      updateSplitWidth();
    }
    function movePrDivider(clientX) {
      const bounds = splitMenu.getBoundingClientRect();
      const left = sessionRail.getBoundingClientRect().width;
      rightPanelWidth = Math.max(240, Math.min(bounds.width - left - 400, bounds.right - clientX));
      updateSplitWidth();
    }
    function bindDivider(divider, move, limits, reset) {
      let pointer = null;
      divider.addEventListener('pointerdown', event => {
        if (event.button !== 0) return;
        event.preventDefault();
        closeSessionMenus();
        pointer = event.pointerId;
        divider.setPointerCapture(pointer);
        root.classList.add('engi-resizing-split');
        divider.focus({preventScroll: true});
      });
      divider.addEventListener('pointermove', event => {
        if (event.pointerId === pointer) move(event.clientX);
      });
      const finish = event => {
        if (event.pointerId !== pointer) return;
        pointer = null;
        root.classList.remove('engi-resizing-split');
        saveSplitWidth();
      };
      for (const event of ['pointerup', 'pointercancel', 'lostpointercapture']) divider.addEventListener(event, finish);
      divider.addEventListener('keydown', event => {
        if (!['ArrowLeft', 'ArrowRight', 'Home', 'End'].includes(event.key)) return;
        event.preventDefault();event.stopPropagation();
        const [minimum, maximum] = limits();
        const bounds = divider.getBoundingClientRect();
        move(event.key === 'Home' ? minimum : event.key === 'End' ? maximum
          : bounds.left + bounds.width / 2 + (event.key === 'ArrowLeft' ? -20 : 20));
        saveSplitWidth();
      });
      divider.addEventListener('dblclick', () => { reset(); updateSplitWidth(); saveSplitWidth(); });
    }
    bindDivider(splitDivider, moveSplitDivider, () => {
      const bounds = splitMenu.getBoundingClientRect();
      return [bounds.left + 320, bounds.right - 400 - rightPanel.getBoundingClientRect().width];
    }, () => { splitRatio = 0.42; });
    bindDivider(prDivider, movePrDivider, () => {
      const bounds = splitMenu.getBoundingClientRect();
      return [bounds.left + sessionRail.getBoundingClientRect().width + 400, bounds.right - 240];
    }, () => { rightPanelWidth = 280; });
    const splitResizeObserver = new ResizeObserver(updateSplitWidth);
    splitResizeObserver.observe(splitMenu);
    const repositoryRows=document.createElement('section');repositoryRows.className='engi-repository-entries';repositoryRows.setAttribute('aria-label','Inactive worktrees and pull requests');groups.after(repositoryRows);
    const defaultAgentColors = ['#c5a5f2', '#72cdd4', '#e9a47f', '#9dcd8f', '#e79fbd', '#e0c270'];
    const validAgentColor = value => /^#[0-9a-f]{6}$/i.test(value || '');
    const paletteColors = [...defaultAgentColors, '#8eaff4', '#bccc83', '#ff928c', '#aeb4c6'];
    const colorPickerMarkup = attribute => `<fieldset class="engi-agent-color-field"><legend>Color</legend><div class="engi-agent-palette" role="group" aria-label="Agent color">
      ${paletteColors.map(color => `<button type="button" class="engi-agent-swatch" data-agent-swatch="${color}" style="--engi-swatch:${color}" aria-label="${color}" aria-pressed="false"></button>`).join('')}
      <label class="engi-agent-custom-color">Custom…<input type="color" ${attribute} aria-label="Custom agent color" value="#c5a5f2"></label>
    </div></fieldset>`;
    function setAgentPickerColor(dialog, color) {
      const picker = dialog.querySelector('.engi-agent-color-field');
      const input = picker.querySelector('input[type="color"]');
      input.value = validAgentColor(color) ? color : defaultAgentColors[0];
      for (const button of picker.querySelectorAll('[data-agent-swatch]'))
        button.setAttribute('aria-pressed', String(button.dataset.agentSwatch.toLowerCase() === input.value.toLowerCase()));
      picker.classList.toggle('is-custom', !paletteColors.includes(input.value.toLowerCase()));
    }
    function wireAgentPicker(dialog) {
      const picker = dialog.querySelector('.engi-agent-color-field');
      picker.addEventListener('click', event => {
        const swatch = event.target.closest('[data-agent-swatch]');
        if (swatch) setAgentPickerColor(dialog, swatch.dataset.agentSwatch);
      });
      picker.querySelector('input[type="color"]').addEventListener('input', event => setAgentPickerColor(dialog, event.target.value));
    }

    let agentColors = {};
    try { agentColors = JSON.parse(localStorage.getItem('engi.agentColors')) || {}; } catch {}
    const migratedAgentColors = new Set();
    const agentColor = (identity, number) => snapshot.agentColors?.[identity] || agentColors[identity] || defaultAgentColors[(number - 1) % defaultAgentColors.length];
    function migrateAgentColors(value) {
      if (!value.agentColors || options.preview) return;
      for (const source of [...value.sessions, ...(value.repositoryEntries || [])]) {
        const identity = source.savedSession?.id ? `codex:${source.savedSession.id}` : source.id;
        if (value.agentColors[identity] || migratedAgentColors.has(identity) || !validAgentColor(agentColors[identity])) continue;
        migratedAgentColors.add(identity);
        Promise.resolve().then(() => emit({type:'color_agent', session:source.id, color:agentColors[identity], only_if_unset:true})).then(accepted => {
          if (accepted === false) throw new Error('Could not migrate agent color');
          delete agentColors[identity];
          try { localStorage.setItem('engi.agentColors', JSON.stringify(agentColors)); } catch {}
        }).catch(error => {
          migratedAgentColors.delete(identity);
          console.warn('Could not migrate agent color:', error);
        });
      }
    }
    const newDialog = document.createElement('dialog');
    newDialog.className = 'engi-repository-operation engi-new-conversation';
    newDialog.setAttribute('aria-labelledby', 'engi-new-title');
    newDialog.innerHTML = `
      <h2 id="engi-new-title">Choose a folder</h2>
      <p data-new-intro>Start a new Codex conversation. Existing conversations stay open.</p>
      <form data-new-form>
        <input data-new-directory aria-label="Folder on the host computer" autocomplete="off" placeholder="~/projects/example" maxlength="4096" required>
        <div data-new-folders class="engi-new-folders"></div>
        <div data-new-agent-fields hidden>
          <label>Name<input data-new-agent-name autocomplete="off" maxlength="120" placeholder="Agent name"></label>
          ${colorPickerMarkup('data-new-agent-color')}
          <label>Model</label>
          <details class="engi-new-model-picker" data-new-model-picker>
            <summary><span data-new-model-caption>Loading models…</span>${icon('chevron-down')}</summary>
            <div data-new-models role="listbox" aria-label="Model" popover="auto"></div>
          </details>
          <div data-new-reasoning-section hidden>
            <label>Reasoning</label>
            <details class="engi-new-model-picker" data-new-reasoning-picker>
              <summary><span data-new-reasoning-caption></span>${icon('chevron-down')}</summary>
              <div data-new-reasoning-options role="listbox" aria-label="Reasoning effort" popover="auto"></div>
            </details>
          </div>
        </div>
        <p data-new-error role="alert" hidden></p>
        <div class="engi-repository-confirm-choices">
          <button type="submit" class="engi-action">Choose</button>
          <button type="button" class="engi-action" data-new-cancel>Cancel</button>
        </div>
      </form>`;
    product.append(newDialog);
    wireAgentPicker(newDialog);
    function positionAgentMenu(dialog) {
      const picker = dialog.querySelector('.engi-new-model-picker[open]');
      const menu = picker?.querySelector('[role="listbox"]');
      if (!menu?.matches(':popover-open')) return;
      const anchor = picker.querySelector('summary').getBoundingClientRect();
      const gap = 6, margin = 8;
      const below = Math.max(0, innerHeight - anchor.bottom - gap - margin);
      const above = Math.max(0, anchor.top - gap - margin);
      const desired = menu.matches('[data-new-models],[data-edit-models]') ? 240 : 220;
      const openAbove = below < desired && above > below;
      menu.style.width = `${Math.min(anchor.width, innerWidth - margin * 2)}px`;
      menu.style.left = `${Math.max(margin, Math.min(anchor.left, innerWidth - menu.offsetWidth - margin))}px`;
      menu.style.maxHeight = `${Math.min(desired, openAbove ? above : below)}px`;
      menu.style.top = `${openAbove ? anchor.top - gap - menu.offsetHeight : anchor.bottom + gap}px`;
    }
    function wireAgentPickers(dialog) {
      const position = () => positionAgentMenu(dialog);
      for (const picker of dialog.querySelectorAll('.engi-new-model-picker')) {
        const menu = picker.querySelector('[role="listbox"]');
        picker.addEventListener('toggle', () => {
          if (!picker.open || !dialog.open) {
            if (menu.matches(':popover-open')) menu.hidePopover();
            return;
          }
          for (const other of dialog.querySelectorAll('.engi-new-model-picker')) if (other !== picker) other.open = false;
          if (!menu.matches(':popover-open')) menu.showPopover();
          position();
        });
        menu.addEventListener('toggle', event => {
          if (event.newState === 'closed' && !menu.matches(':popover-open')) picker.open = false;
        });
      }
      dialog.addEventListener('scroll', position);
    }
    wireAgentPickers(newDialog);
    const positionNewAgentMenu = () => positionAgentMenu(newDialog);
    window.addEventListener('resize', positionNewAgentMenu);
    const newDirectory = newDialog.querySelector('[data-new-directory]');
    let newFolderLookup = 0, newFolderTimer = null, newConversationId = null, newBusy = false;
    let newAgentMode = false, newAgentModel = '', newAgentReasoning = '', newAgentModels = [], newModelLookup = 0;
    const newAgentName = newDialog.querySelector('[data-new-agent-name]');
    function setNewAgentMode(agent, directory = '') {
      newAgentMode = agent;
      newAgentModel = ''; newAgentReasoning = ''; newAgentModels = [];
      newDialog.querySelector('[data-new-reasoning-section]').hidden = true;
      newDirectory.hidden = agent;
      newDirectory.readOnly = agent;
      newDialog.querySelector('[data-new-folders]').hidden = agent;
      newDialog.querySelector('[data-new-agent-fields]').hidden = !agent;
      newAgentName.required = agent;
      newAgentName.disabled = !agent;
      newDialog.querySelector('#engi-new-title').textContent = agent ? 'Add agent to chat' : 'Choose a folder';
      newDialog.querySelector('[data-new-intro]').textContent = agent ? directory.replace(/^\/Users\/[^/]+(?=\/|$)/, '~') :
        'Start a new Codex conversation. Existing conversations stay open.';
      const submit = newDialog.querySelector('[type="submit"]');
      submit.textContent = agent ? 'Start' : 'Choose';
      submit.disabled = agent;
    }
    function selectNewAgentModel(id) {
      const model = newAgentModels.find(model => model.id === id);
      if (!model) return;
      newAgentModel = id;
      newDialog.querySelector('[data-new-model-caption]').textContent = model.name;
      for (const option of newDialog.querySelectorAll('[data-new-agent-model]')) {
        option.setAttribute('aria-selected', String(option.dataset.newAgentModel === id));
      }
      newDialog.querySelector('[data-new-model-picker]').open = false;
      const efforts = model.reasoning || [];
      newDialog.querySelector('[data-new-reasoning-section]').hidden = !efforts.length;
      newAgentReasoning = efforts.find(effort => effort.id === newAgentReasoning)?.id ||
        efforts.find(effort => effort.id === model.defaultReasoning)?.id || efforts[0]?.id || '';
      const choices = newDialog.querySelector('[data-new-reasoning-options]');
      choices.replaceChildren();
      for (const effort of efforts) {
        const button = document.createElement('button');
        button.type = 'button'; button.className = 'engi-new-model-option';
        button.dataset.newAgentReasoning = effort.id;
        button.textContent = effort.id[0].toUpperCase() + effort.id.slice(1);
        button.title = effort.description || '';
        button.setAttribute('role', 'option');
        button.setAttribute('aria-selected', String(effort.id === newAgentReasoning));
        choices.append(button);
      }
      newDialog.querySelector('[data-new-reasoning-caption]').textContent = newAgentReasoning
        ? newAgentReasoning[0].toUpperCase() + newAgentReasoning.slice(1) : '';
      newDialog.querySelector('[data-new-reasoning-picker]').open = false;
    }
    async function openNewAgent(directory) {
      if (newBusy || !directory) return;
      const serial = ++newModelLookup;
      clearTimeout(newFolderTimer); ++newFolderLookup;
      setNewAgentMode(true, directory);
      newDirectory.value = directory;
      const group = folderGroups.get(selectedSession);
      setAgentPickerColor(newDialog, defaultAgentColors[(group?.agents.length || 0) % defaultAgentColors.length]);
      newAgentName.value = `Agent ${(folderAgentNumbers.get(group?.key)?.length || group?.members.length || 0) + 1}`;
      newDialog.querySelector('[data-new-model-caption]').textContent = 'Loading models…';
      const models = newDialog.querySelector('[data-new-models]');
      models.replaceChildren();
      newDialog.querySelector('[data-new-model-picker]').open = false;
      newConversationError(''); newDialog.showModal(); newAgentName.focus(); newAgentName.select();
      try {
        const result = await emit({type:'settings',setting:{action:'agent_models'}});
        if (serial !== newModelLookup || !newDialog.open || !newAgentMode) return;
        if (!result?.models?.length) throw Error('No models are available.');
        const current = snapshot.sessions.find(session => session.id === selectedSession)?.model || '';
        const preferred = result.models.find(model => current === model.id || current.startsWith(model.id + ' ')) ||
          result.models.find(model => model.default) || result.models[0];
        newAgentModels = result.models;
        newAgentReasoning = current.startsWith(preferred.id) ? current.slice(preferred.id.length).trim().toLowerCase() : '';
        for (const model of result.models) {
          const button = document.createElement('button');
          button.type = 'button'; button.className = 'engi-new-model-option';
          button.dataset.newAgentModel = model.id; button.textContent = model.name;
          button.setAttribute('role', 'option'); button.setAttribute('aria-selected', String(model.id === newAgentModel));
          models.append(button);
        }
        selectNewAgentModel(preferred.id);
        newDialog.querySelector('[type="submit"]').disabled = false;
      } catch (error) {
        if (serial !== newModelLookup || !newDialog.open) return;
        newDialog.querySelector('[data-new-model-caption]').textContent = 'Models unavailable';
        newConversationError(error.message || 'Could not load models.');
      }
    }
    function newConversationError(message) {
      const error = newDialog.querySelector('[data-new-error]');
      error.textContent = message || '';
      error.hidden = !message;
    }
    function showAgentColorWarning(message) {
      const dialog = document.createElement('dialog');
      dialog.className = 'engi-repository-operation';
      dialog.innerHTML = '<h2>Agent created</h2><p role="alert"></p><button type="button" class="engi-action">Close</button>';
      dialog.querySelector('p').textContent = `The agent was created, but its color could not be saved: ${message}`;
      dialog.querySelector('button').addEventListener('click', () => dialog.close());
      dialog.addEventListener('close', () => dialog.remove(), {once:true});
      product.append(dialog);
      dialog.showModal();
    }
    function lookupNewFolders() {
      clearTimeout(newFolderTimer);
      const serial = ++newFolderLookup, query = newDirectory.value;
      const folders = newDialog.querySelector('[data-new-folders]');
      folders.replaceChildren();
      if (!query.trim() || options.preview) return;
      newFolderTimer = setTimeout(async () => {
        try {
          const result = await emit({type:'settings',setting:{action:'repository_suggestions',query}});
          if (destroyed || serial !== newFolderLookup || !newDialog.open) return;
          for (const path of result?.paths || []) {
            const button = document.createElement('button');
            button.type = 'button'; button.className = 'engi-action';
            button.textContent = path; button.dataset.newFolder = path;
            folders.append(button);
          }
        } catch { /* A complete path can still be submitted. */ }
      }, 150);
    }
    async function createNewConversation(directory, agent = null) {
      if (newBusy || !directory.trim() || (agent && (!agent.name || !agent.model))) return;
      if (options.preview) { newConversationError('Preview only: this would open a new Codex conversation in the selected folder.'); return; }
      newBusy = true; newButton.disabled = true; newConversationError('');
      for (const button of newDialog.querySelectorAll('button')) button.disabled = true;
      newAgentName.disabled = true;
      try {
        const result = await emit({type:'settings',setting:{action:'new_conversation',directory:directory.trim(),...(agent || {})}});
        if (!result?.session) throw Error('Could not open the conversation.');
        newConversationId = result.session;
        newDialog.close();
        if (snapshot.sessions.some(session => session.id === newConversationId)) {
          const id = newConversationId; newConversationId = null; openSession(id);
        }
        if (result.colorError) showAgentColorWarning(result.colorError);
      } catch (error) {
        newConversationError(error.message || 'Could not open the conversation.');
        if (!newDialog.open) { newDirectory.value = directory; newDialog.showModal(); }
      }
      finally {
        newBusy = false; newButton.disabled = false;
        for (const button of newDialog.querySelectorAll('button')) button.disabled = false;
        newAgentName.disabled = !newAgentMode;
      }
    }
    newButton.addEventListener('click', () => {
      closeRepositoryFilter();
      ++newModelLookup; setNewAgentMode(false);
      newConversationError(''); newDirectory.value = '~/';
      newDialog.showModal(); newDirectory.focus(); lookupNewFolders();
    });
    newDirectory.addEventListener('input', lookupNewFolders);
    newDialog.addEventListener('submit', event => { event.preventDefault(); event.stopPropagation(); createNewConversation(newDirectory.value, newAgentMode ? {name:newAgentName.value.trim(),color:newDialog.querySelector('[data-new-agent-color]').value,model:newAgentModel,...(newAgentReasoning ? {reasoning:newAgentReasoning} : {})} : null); });
    newDialog.addEventListener('click', event => {
      const model = event.target.closest('[data-new-agent-model]');
      if (model) selectNewAgentModel(model.dataset.newAgentModel);
      const reasoning = event.target.closest('[data-new-agent-reasoning]');
      if (reasoning) {
        newAgentReasoning = reasoning.dataset.newAgentReasoning;
        newDialog.querySelector('[data-new-reasoning-caption]').textContent = reasoning.textContent;
        for (const option of newDialog.querySelectorAll('[data-new-agent-reasoning]')) option.setAttribute('aria-selected', String(option === reasoning));
        newDialog.querySelector('[data-new-reasoning-picker]').open = false;
      }
      if (event.target.closest('[data-new-cancel]')) newDialog.close();
      const folder = event.target.closest('[data-new-folder]');
      if (folder) createNewConversation(folder.dataset.newFolder);
    });
    newDialog.addEventListener('close', () => { if (!newDialog.open) {
      for (const picker of newDialog.querySelectorAll('.engi-new-model-picker')) {
        picker.open = false;
        const menu = picker.querySelector('[role="listbox"]');
        if (menu.matches(':popover-open')) menu.hidePopover();
      }
      clearTimeout(newFolderTimer); ++newFolderLookup; ++newModelLookup;
    } });
    newDialog.addEventListener('keydown', event => event.stopPropagation());
    const imageViewer = document.createElement('dialog');
    imageViewer.className = 'engi-image-viewer';
    imageViewer.setAttribute('aria-label', 'Image preview');
    imageViewer.tabIndex = -1;
    imageViewer.innerHTML = `<button type="button" class="engi-icon-button" aria-label="Close image preview" title="Close">${icon('close')}</button><img alt="Agent image">`;
    product.append(imageViewer);
    imageViewer.querySelector('button').addEventListener('click', () => imageViewer.close());
    imageViewer.addEventListener('keydown', event => event.stopPropagation());
    imageViewer.addEventListener('click', event => {
      event.stopPropagation();
      if (event.target === imageViewer) {
        const box = imageViewer.getBoundingClientRect();
        if (event.clientX < box.left || event.clientX > box.right || event.clientY < box.top || event.clientY > box.bottom) imageViewer.close();
      }
    });
    imageViewer.addEventListener('close', () => imageViewer.querySelector('img').removeAttribute('src'));
    function previewImage(url) {
      const stored = /^\/api\/image\/[A-Za-z0-9_-]+\/[A-Za-z0-9_-]+$/.test(url || '');
      const inline = /^data:image\/(png|jpeg|webp);base64,[A-Za-z0-9+/=]+$/.test(url || '');
      if (!stored && !inline) return;
      imageViewer.querySelector('img').src = url;
      if (!imageViewer.open) imageViewer.showModal();
      imageViewer.focus({preventScroll:true});
    }
    const sourceViewer = document.createElement('dialog');
    sourceViewer.className = 'engi-source-viewer';
    sourceViewer.tabIndex = -1;
    sourceViewer.setAttribute('aria-label', 'File preview');
    sourceViewer.innerHTML = `<header><div><strong data-source-title>Preview</strong><small data-source-path></small></div><button type="button" class="engi-icon-button" aria-label="Close source preview" title="Close">${icon('close')}</button></header><div class="engi-source-body" role="region" aria-label="Source code"></div>`;
    product.append(sourceViewer);
    let sourceRequest = 0;
    sourceViewer.querySelector('button').addEventListener('click', () => sourceViewer.close());
    sourceViewer.addEventListener('keydown', event => event.stopPropagation());
    sourceViewer.addEventListener('click', event => event.stopPropagation());
    sourceViewer.addEventListener('close', () => { ++sourceRequest; });
    async function previewSource(url) {
      const match = /^\/api\/source\/([A-Za-z0-9_-]+)\/([A-Za-z0-9_-]+)$/.exec(url || '');
      if (!match) return;
      const decode = value => {
        const encoded = value.replace(/-/g, '+').replace(/_/g, '/');
        return new TextDecoder().decode(Uint8Array.from(atob(encoded + '='.repeat((4 - encoded.length % 4) % 4)), char => char.charCodeAt(0)));
      };
      const serial = ++sourceRequest;
      const body = sourceViewer.querySelector('.engi-source-body');
      sourceViewer.querySelector('[data-source-title]').textContent = 'Preview';
      sourceViewer.querySelector('[data-source-path]').textContent = '';
      body.textContent = 'Loading…';
      if (!sourceViewer.open) sourceViewer.showModal();
      sourceViewer.focus({preventScroll:true});
      try {
        const source = await emit({type:'settings',setting:{action:'read_source',session:decode(match[1]),target:decode(match[2])}});
        if (serial !== sourceRequest || !sourceViewer.open) return;
        if (source.image) {sourceViewer.close();previewImage(source.image);return;}
        sourceViewer.querySelector('[data-source-title]').textContent = source.path.split('/').pop() + (source.line ? `:${source.line}` : '');
        sourceViewer.querySelector('[data-source-path]').textContent = source.path.replace(/^\/Users\/[^/]+(?=\/)/, '~');
        const lines = source.text.split('\n');
        const target = Math.max(1, Math.min(source.line || 1, lines.length));
        const fragment = document.createDocumentFragment();
        let selected = null;
        for (const [index, text] of lines.entries()) {
          const row = document.createElement('div');
          row.className = 'engi-source-line';
          const number = document.createElement('span'); number.textContent = index + 1;
          const code = document.createElement('code'); code.textContent = text || ' ';
          row.append(number, code); fragment.append(row);
          if (index + 1 === target) { row.classList.add('is-target'); selected = row; }
        }
        body.replaceChildren(fragment);
        requestAnimationFrame(() => { if (serial === sourceRequest) selected?.scrollIntoView({block:'center'}); });
      } catch (error) {
        if (serial === sourceRequest) body.textContent = error.message || 'Could not open source file.';
      }
    }
    const repositoryDialog=document.createElement('dialog');repositoryDialog.className='engi-repository-operation';repositoryDialog.setAttribute('aria-labelledby','engi-repository-operation-title');product.append(repositoryDialog);
    const agentNameDialog = document.createElement('dialog');
    agentNameDialog.className = 'engi-repository-operation';
    agentNameDialog.setAttribute('aria-labelledby', 'engi-agent-name-title');
    agentNameDialog.innerHTML = `<h2 id="engi-agent-name-title">Edit agent</h2>
      <form data-agent-name-form><input data-agent-name-input aria-label="Agent name" maxlength="120" required autocomplete="off">
      ${colorPickerMarkup('data-agent-name-color')}
      <div data-edit-agent-settings hidden>
        <div data-edit-model-section><label>Model <span class="engi-send-spinner" data-edit-model-spinner aria-hidden="true" hidden></span></label>
        <details class="engi-new-model-picker" data-edit-model-picker><summary><span data-edit-model-caption></span>${icon('chevron-down')}</summary><div data-edit-models role="listbox" aria-label="Model" popover="auto"></div></details>
        </div>
        <div data-edit-reasoning-section><label>Reasoning <span class="engi-send-spinner" data-edit-reasoning-spinner aria-hidden="true" hidden></span></label><details class="engi-new-model-picker" data-edit-reasoning-picker><summary><span data-edit-reasoning-caption></span>${icon('chevron-down')}</summary><div data-edit-reasoning-options role="listbox" aria-label="Reasoning effort" popover="auto"></div></details></div>
        <p data-edit-model-note class="engi-status-note" role="status" hidden></p>
      </div>
      <p data-agent-name-error role="alert" hidden></p><div class="engi-dialog-actions">
      <button type="submit" class="engi-action" data-agent-name-save>Save</button>
      <button type="button" class="engi-action" data-agent-name-cancel>Cancel</button></div></form>`;
    product.append(agentNameDialog);
    wireAgentPicker(agentNameDialog);
    wireAgentPickers(agentNameDialog);
    const positionEditAgentMenu = () => positionAgentMenu(agentNameDialog);
    window.addEventListener('resize', positionEditAgentMenu);
    let agentNameTarget = null;
    let editModels = [], editModel = '', editEffort = '', editModelDirty = false, editLookup = 0;
    function setEditPickerDisabled(name, disabled) {
      const picker = agentNameDialog.querySelector(`[data-edit-${name}-picker]`);
      picker.inert = disabled;
      picker.setAttribute('aria-disabled', String(disabled));
      if (disabled) picker.open = false;
    }
    function selectEditModel(id, userChanged = false) {
      const model = editModels.find(item => item.id === id);
      if (!model) return;
      editModel = id;
      if (userChanged) editModelDirty = true;
      agentNameDialog.querySelector('[data-edit-model-caption]').textContent = model.name;
      for (const option of agentNameDialog.querySelectorAll('[data-edit-agent-model]'))
        option.setAttribute('aria-selected', String(option.dataset.editAgentModel === id));
      agentNameDialog.querySelector('[data-edit-model-picker]').open = false;
      const efforts = model.reasoning || [];
      setEditPickerDisabled('reasoning', !efforts.length);
      editEffort = efforts.find(item => item.id === editEffort)?.id ||
        efforts.find(item => item.id === model.defaultReasoning)?.id || efforts[0]?.id || '';
      const list = agentNameDialog.querySelector('[data-edit-reasoning-options]');
      list.replaceChildren();
      for (const effort of efforts) {
        const button = document.createElement('button');
        button.type = 'button'; button.className = 'engi-new-model-option';
        button.dataset.editAgentReasoning = effort.id;
        button.textContent = effort.id[0].toUpperCase() + effort.id.slice(1);
        button.title = effort.description || '';
        button.setAttribute('role', 'option'); button.setAttribute('aria-selected', String(effort.id === editEffort));
        list.append(button);
      }
      agentNameDialog.querySelector('[data-edit-reasoning-caption]').textContent = editEffort ? editEffort[0].toUpperCase() + editEffort.slice(1) : '—';
      agentNameDialog.querySelector('[data-edit-reasoning-picker]').open = false;
    }
    async function loadEditModels(source, target) {
      const serial = ++editLookup, settings = agentNameDialog.querySelector('[data-edit-agent-settings]');
      const note = agentNameDialog.querySelector('[data-edit-model-note]');
      settings.hidden = false;
      editModels = []; editModel = ''; editEffort = source.reasoningEffort || ''; editModelDirty = false;
      const modelSection = agentNameDialog.querySelector('[data-edit-model-section]');
      const reasoning = agentNameDialog.querySelector('[data-edit-reasoning-section]');
      modelSection.hidden = !source.canConfigureAgent; reasoning.hidden = !source.canConfigureAgent;
      for (const name of ['model','reasoning']) {
        setEditPickerDisabled(name, true);
        agentNameDialog.querySelector(`[data-edit-${name}-spinner]`).hidden = !source.canConfigureAgent;
      }
      agentNameDialog.querySelector('[data-edit-model-caption]').textContent = source.model || source.modelId || '—';
      agentNameDialog.querySelector('[data-edit-reasoning-caption]').textContent = editEffort ? editEffort[0].toUpperCase() + editEffort.slice(1) : '—';
      note.hidden = false;
      if (!source.canConfigureAgent) {
        note.textContent = 'Model and reasoning can be changed for agents started by Engi.';
        return;
      }
      note.textContent = 'Loading models…';
      try {
        const result = await emit({type:'settings',setting:{action:'agent_models'}});
        if (serial !== editLookup || agentNameTarget !== target || !agentNameDialog.open) return;
        if (!result?.models?.length) throw Error('No models are available.');
        editModels = [...result.models];
        if (source.modelId && !editModels.some(item => item.id === source.modelId)) {
          editModels.unshift({id:source.modelId, name:source.model || source.modelId,
            reasoning:source.reasoningEffort ? [{id:source.reasoningEffort}] : []});
        }
        const list = agentNameDialog.querySelector('[data-edit-models]');
        list.replaceChildren();
        for (const model of editModels) {
          const button = document.createElement('button'); button.type = 'button'; button.className = 'engi-new-model-option';
          button.dataset.editAgentModel = model.id; button.textContent = model.name;
          button.setAttribute('role', 'option'); list.append(button);
        }
        const preferred = editModels.find(item => item.id === source.modelId) || editModels.find(item => item.default) || editModels[0];
        selectEditModel(preferred.id);
        setEditPickerDisabled('model', false);
        note.textContent = 'Changes apply to the next turn.';
      } catch (error) {
        if (serial === editLookup && agentNameTarget === target) note.textContent = error.message || 'Could not load models.';
      } finally {
        if (serial === editLookup && agentNameTarget === target) {
          for (const name of ['model','reasoning']) agentNameDialog.querySelector(`[data-edit-${name}-spinner]`).hidden = true;
        }
      }
    }
    agentNameDialog.addEventListener('keydown', event => event.stopPropagation());
    agentNameDialog.addEventListener('click', event => {
      const model = event.target.closest('[data-edit-agent-model]');
      if (model) { selectEditModel(model.dataset.editAgentModel, true); return; }
      const effort = event.target.closest('[data-edit-agent-reasoning]');
      if (effort) { editEffort = effort.dataset.editAgentReasoning; editModelDirty = true; selectEditModel(editModel); return; }
      if (event.target.closest('[data-agent-name-cancel]') && !agentNameTarget?.pending) agentNameDialog.close();
    });
    agentNameDialog.addEventListener('close', () => {
      ++editLookup;
      for (const picker of agentNameDialog.querySelectorAll('.engi-new-model-picker')) {
        picker.open = false;
        const menu = picker.querySelector('[role="listbox"]');
        if (menu.matches(':popover-open')) menu.hidePopover();
      }
    });
    agentNameDialog.addEventListener('cancel', event => { if (agentNameTarget?.pending) event.preventDefault(); });
    agentNameDialog.addEventListener('submit', event => {
      event.preventDefault();
      event.stopPropagation();
      if (!agentNameTarget || agentNameTarget.pending) return;
      const input = agentNameDialog.querySelector('[data-agent-name-input]');
      const name = input.value.trim();
      if (!name || Array.from(name).length > 120 || /[\u0000-\u001f\u007f-\u009f]/u.test(name)) return;
      const target = agentNameTarget;
      target.pending = true;
      agentNameDialog.querySelector('[data-agent-name-save]').disabled = true;
      const error = agentNameDialog.querySelector('[data-agent-name-error]');
      error.hidden = true;
      const color = agentNameDialog.querySelector('[data-agent-name-color]').value;
      const settings = editModelDirty ? {model:editModel, effort:editEffort || null,
        label:editModels.find(item => item.id === editModel)?.name || editModel} : null;
      let modelSaved = false, colorSaved = false;
      Promise.resolve().then(() => settings ? emit({type:'configure_agent', session:target.id, model:settings.model, effort:settings.effort}) : true).then(accepted => {
        if (accepted === false) throw new Error('Could not save model settings');
        modelSaved = Boolean(settings);
        return emit({type:'color_agent', session:target.id, color});
      }).then(accepted => {
        if (accepted === false) throw new Error('Could not save agent color');
        colorSaved = true;
        return emit({type:'name_agent', session:target.id, name});
      }).then(accepted => {
        if (accepted === false) throw new Error('Could not save agent name');
        if (agentNameTarget !== target) return;
        delete agentColors[target.key];
        try { localStorage.setItem('engi.agentColors', JSON.stringify(agentColors)); } catch {}
        setSnapshot({...snapshot, sessions:settings ? snapshot.sessions.map(session => session.id === target.id ? {...session,
          modelId:settings.model, reasoningEffort:settings.effort,
          model:settings.label + (settings.effort ? ' ' + settings.effort[0].toUpperCase() + settings.effort.slice(1) : '')} : session) : snapshot.sessions,
          agentNames:{...(snapshot.agentNames || {}), [target.key]:name}, agentColors:{...(snapshot.agentColors || {}), [target.key]:color}});
        agentNameTarget = null;
        agentNameDialog.close();
      }).catch(failure => {
        if (agentNameTarget !== target) return;
        target.pending = false;
        agentNameDialog.querySelector('[data-agent-name-save]').disabled = false;
        const saved = [modelSaved ? 'Model settings' : '', colorSaved ? 'Color' : ''].filter(Boolean).join(' and ');
        error.textContent = `${saved ? `${saved} saved. ` : ''}${failure?.message || 'Could not save agent name'}`;
        error.hidden = false;
      });
    });
    let previewRepositoryOperation=null,operationMessage='';
    let renameTarget = null;
    let readyTarget = null;
    function closeReady() {
      if (readyTarget?.pending) return;
      readyTarget = null;
      repositoryDialog.close();
      requestRepository({action: 'cancel'});
    }
    repositoryDialog.addEventListener('click', event => {
      if (event.target.closest('[data-ready-cancel]')) { closeReady(); return; }
      if (!event.target.closest('[data-ready-confirm]') || !readyTarget || readyTarget.pending) return;
      readyTarget.pending = true;
      readyTarget.error = null;
      readyTarget.operation = crypto.randomUUID();
      const request = {action: 'ready_pull_request', id: readyTarget.operation, url: readyTarget.url};
      Promise.resolve(requestRepository(request)).catch(error => {
        if (!readyTarget) return;
        readyTarget.pending = false;
        readyTarget.error = error?.message || 'Could not mark pull request ready';
        renderRepositoryOperation();
      });
      renderRepositoryOperation();
    });
    function closeRename() {
      if (renameTarget?.pending) return;
      renameTarget = null;
      repositoryDialog.close();
      requestRepository({action: 'cancel'});
    }
    repositoryDialog.addEventListener('submit', event => {
      if (!event.target.matches('[data-rename-form]')) return;
      event.preventDefault();
      event.stopPropagation();
      if (!renameTarget || renameTarget.pending) return;
      const name = renameTarget.name.trim();
      if (!name || Array.from(name).length > 200) return;
      renameTarget.pending = true;
      renameTarget.error = null;
      renameTarget.operation = crypto.randomUUID();
      const request = {action: 'rename', id: renameTarget.operation, session: renameTarget.session, name};
      Promise.resolve(requestRepository(request)).catch(error => {
        if (!renameTarget) return;
        renameTarget.pending = false;
        renameTarget.error = error?.message || 'Could not rename conversation';
        renderRepositoryOperation();
      });
      renderRepositoryOperation();
    });
    repositoryDialog.addEventListener('input', event => {
      if (!event.target.matches('[data-rename-name]') || !renameTarget) return;
      renameTarget.name = event.target.value;
      const button = repositoryDialog.querySelector('[data-rename-save]');
      button.disabled = !renameTarget.name.trim() || Array.from(renameTarget.name.trim()).length > 200;
    });
    repositoryDialog.addEventListener('click', event => {
      if (!event.target.closest('[data-rename-cancel]')) return;
      event.stopPropagation();
      closeRename();
    });
    const chatLaunchMenu = document.createElement('div');
    chatLaunchMenu.className = 'engi-session-actions-popover engi-chat-launch-menu';
    chatLaunchMenu.setAttribute('popover', 'auto');
    chatLaunchMenu.setAttribute('role', 'menu');
    chatLaunchMenu.setAttribute('aria-label', 'Open conversation');
    chatLaunchMenu.innerHTML = `
      <button type="button" class="engi-session-menu-item" role="menuitem" data-chat-launch="monitor">${icon('engi')}<span>Resume</span></button>
      <button type="button" class="engi-session-menu-item" role="menuitem" data-chat-launch="monitor-new">${icon('plus')}<span>New chat</span></button>`;
    product.append(chatLaunchMenu);
    const forwardMenu = document.createElement('div');
    forwardMenu.className = 'engi-session-actions-popover engi-forward-menu';
    forwardMenu.setAttribute('popover', 'auto');
    forwardMenu.setAttribute('role', 'menu');
    forwardMenu.setAttribute('aria-label', 'Forward message');
    product.append(forwardMenu);
    let forwardMessage = null;
    let forwardTrigger = null;
    forwardMenu.addEventListener('toggle', event => {
      if (event.newState === 'closed' && !forwardMenu.matches(':popover-open')) {
        forwardTrigger?.setAttribute('aria-expanded', 'false');
        forwardTrigger = null;
        forwardMessage = null;
      }
    });
    function openForwardMenu(trigger, keyboard = false) {
      const message = trigger.closest('.engi-message');
      const group = folderGroups.get(selectedSession);
      if (!message || !group) return;
      const content = message.querySelector('.engi-user-card, [data-bind="content"]');
      const text = message._engiForwardText ?? content?.innerText ?? '';
      const imageSources = [...(content?.querySelectorAll('img') || [])];
      forwardMessage = {group:group.key, text, imageSources};
      forwardMenu.replaceChildren();
      for (const agent of folderAgentModels(selectedSession)) {
        const member = group.members.find(source => source.id === agent.id);
        if (!member || tailKey(member) === message._engiForwardAuthor) continue;
        const session = snapshot.sessions.find(source => source.id === agent.id);
        const entry = snapshot.repositoryEntries?.find(source => source.id === agent.id);
        const available = session ? !session.request && !session.sending &&
          (session.authoritative !== false ? ['idle','finished','error'].includes(session.status) : Boolean(session.failure)) :
          Boolean(entry?.directory && entry.worktree?.available !== false && !repositoryLaunchPending && snapshot.repositoryAction?.phase !== 'opening');
        const button = document.createElement('button');
        button.type = 'button'; button.className = 'engi-session-menu-item';
        button.setAttribute('role', 'menuitem'); button.dataset.forwardAgent = agent.id;
        button.disabled = !available || (!text.trim() && !imageSources.length) || Array.from(text).length > 16000;
        const label = document.createElement('span'); label.textContent = `Forward ${agent.label}`;
        button.append(label);
        if (!available) button.title = 'Agent cannot receive a message right now';
        else if (button.disabled) button.title = 'This message cannot be forwarded';
        forwardMenu.append(button);
      }
      const error = document.createElement('p'); error.className = 'engi-status-note';
      error.dataset.forwardError = ''; error.setAttribute('role', 'alert'); error.hidden = true;
      forwardMenu.append(error);
      if (!forwardMenu.querySelector('button')) return;
      closeSessionMenus();
      forwardMenu.showPopover();
      const anchor = trigger.getBoundingClientRect(), rect = forwardMenu.getBoundingClientRect();
      const viewport = window.visualViewport;
      const left = viewport?.offsetLeft || 0, top = viewport?.offsetTop || 0;
      const width = viewport?.width || innerWidth, height = viewport?.height || innerHeight;
      forwardMenu.style.left = `${Math.max(left + 8, Math.min(anchor.right - rect.width, left + width - rect.width - 8))}px`;
      forwardMenu.style.top = `${Math.max(top + 8, Math.min(anchor.top, top + height - rect.height - 8))}px`;
      forwardTrigger = trigger;
      trigger.setAttribute('aria-expanded', 'true');
      if (keyboard) forwardMenu.querySelector('button:not(:disabled)')?.focus({preventScroll:true});
    }
    async function forwardImage(image) {
      if (/^data:image\/(png|jpeg|webp);base64,[A-Za-z0-9+/=]+$/.test(image.src)) return image.src;
      try {
        const response = await fetch(image.src);
        if (!response.ok) throw new Error('Could not read the message image.');
        const blob = await response.blob();
        return await new Promise((resolve, reject) => {
          const reader = new FileReader();
          reader.onload = () => resolve(reader.result);
          reader.onerror = () => reject(new Error('Could not read the message image.'));
          reader.readAsDataURL(blob);
        });
      } catch {
        if (image.decode) await image.decode();
        if (!image.naturalWidth || !image.naturalHeight || image.naturalWidth * image.naturalHeight > 16000000)
          throw new Error('Could not read the message image.');
        const canvas = document.createElement('canvas');
        canvas.width = image.naturalWidth; canvas.height = image.naturalHeight;
        canvas.getContext('2d').drawImage(image, 0, 0);
        return canvas.toDataURL('image/png');
      }
    }
    forwardMenu.addEventListener('click', async event => {
      event.stopPropagation();
      const button = event.target.closest('[data-forward-agent]');
      const forward = forwardMessage;
      const opener = forwardTrigger;
      if (!button || button.disabled || !forward || folderGroups.get(selectedSession)?.key !== forward.group) return;
      const buttons = [...forwardMenu.querySelectorAll('button')];
      const previouslyDisabled = buttons.map(item => item.disabled);
      for (const item of buttons) item.disabled = true;
      const error = forwardMenu.querySelector('[data-forward-error]'); error.hidden = true;
      let launching = null;
      try {
        const images = await Promise.all(forward.imageSources.map(forwardImage));
        if (forwardMessage !== forward) return;
        if (images.length > 4 || images.some(url => !/^data:image\/(png|jpeg|webp);base64,[A-Za-z0-9+/=]+$/.test(url)) ||
            images.reduce((total, url) => total + atob(url.split(',')[1]).length, 0) > 4 * 1024 * 1024)
          throw new Error('Forward up to 4 images totaling at most 4 MB.');
        if (folderGroups.get(selectedSession)?.key !== forward.group) throw new Error('The task has changed.');
        const id = button.dataset.forwardAgent;
        const session = snapshot.sessions.find(source => source.id === id);
        const entry = snapshot.repositoryEntries?.find(source => source.id === id);
        if (session?.failure && session.authoritative === false && !session.request && !session.sending) {
          if (!options.preview) { repositoryLaunchPending = id; repositoryLaunchPreserveDraft = true; launching = id; }
          const delivery = requestRepository({action:'resume_session', session:id, message:forward.text, images});
          setSnapshot(snapshot);
          if (await delivery === false) throw new Error('Could not forward the message.');
        } else if (session && !session.request && !session.sending && session.authoritative !== false && ['idle','finished','error'].includes(session.status)) {
          const accepted = await emit({type:'message', session:id, text:forward.text, images, forward:true});
          if (accepted === false) throw new Error('Could not forward the message.');
        } else if (entry?.directory && entry.worktree?.available !== false && !repositoryLaunchPending && snapshot.repositoryAction?.phase !== 'opening') {
          if (!options.preview) { repositoryLaunchPending = id; repositoryLaunchPreserveDraft = true; launching = id; }
          const delivery = requestRepository({action:'start', candidate:id, message:forward.text, images});
          renderRepositoryEntries();
          if (await delivery === false) throw new Error('Could not forward the message.');
        } else throw new Error('Agent cannot receive a message right now.');
        if (forwardMenu.matches(':popover-open')) forwardMenu.hidePopover();
        forwardMessage = null;
      } catch (failure) {
        if (launching && repositoryLaunchPending === launching) {
          repositoryLaunchPending = null;
          repositoryLaunchObserved = false;
          repositoryLaunchPreserveDraft = false;
          setSnapshot({...snapshot,sessions:snapshot.sessions.map(session =>
            session.id === launching && session.authoritative === false && session.failure ? {...session,sending:false} : session)});
        }
        error.textContent = failure?.message || 'Could not forward the message.'; error.hidden = false;
        buttons.forEach((item, index) => { item.disabled = previouslyDisabled[index]; });
        if (!forwardMenu.matches(':popover-open') && opener?.isConnected && folderGroups.get(selectedSession)?.key === forward.group) {
          forwardMessage = forward;
          forwardTrigger = opener;
          forwardMenu.showPopover();
          opener.setAttribute('aria-expanded', 'true');
        }
      }
    });
    let chatLaunchTrigger = null;
    let chatLaunchCandidate = null;
    let chatLaunchWasOpen = false;
    product.addEventListener('pointerdown', event => {
      chatLaunchWasOpen = event.target.closest('[data-repository-action="choose_chat"]') === chatLaunchTrigger && chatLaunchMenu.matches(':popover-open');
    }, true);
    chatLaunchMenu.addEventListener('toggle', event => {
      chatLaunchTrigger?.setAttribute('aria-expanded', String(event.newState === 'open'));
    });
    chatLaunchMenu.addEventListener('click', event => {
      event.stopPropagation();
      const button = event.target.closest('[data-chat-launch]');
      if (!button || button.disabled || !chatLaunchCandidate || newBusy || snapshot.repositoryAction?.phase === 'opening') return;
      const candidate = chatLaunchCandidate;
      const entry = (snapshot.repositoryEntries || []).find(row => row.id === candidate);
      closeSessionMenus();
      if (!entry?.directory || entry.worktree?.available === false) return;
      if (button.dataset.chatLaunch === 'monitor-new') {
        createNewConversation(entry.directory);
      } else {
        requestRepository({action:'open', candidate, target:'monitor'});
      }
    });
    function openChatLaunchMenu(trigger, entry, keyboard) {
      const wasOpen = keyboard ? chatLaunchMenu.matches(':popover-open') && chatLaunchTrigger === trigger : chatLaunchWasOpen;
      closeSessionMenus();
      if (wasOpen) return;
      chatLaunchTrigger = trigger;
      chatLaunchCandidate = entry.id;
      trigger.setAttribute('aria-haspopup', 'menu');
      trigger.setAttribute('aria-expanded', 'true');
      for (const button of chatLaunchMenu.querySelectorAll('button')) button.disabled = newBusy || snapshot.repositoryAction?.phase === 'opening';
      chatLaunchMenu.showPopover();
      const anchor = trigger.getBoundingClientRect();
      const rect = chatLaunchMenu.getBoundingClientRect();
      const viewport = window.visualViewport;
      const left = viewport?.offsetLeft || 0, top = viewport?.offsetTop || 0;
      const width = viewport?.width || window.innerWidth, height = viewport?.height || window.innerHeight;
      chatLaunchMenu.style.left = `${Math.max(left + 8, Math.min(anchor.right - rect.width, left + width - rect.width - 8))}px`;
      chatLaunchMenu.style.top = `${Math.max(top + 8, Math.min(anchor.bottom + 4, top + height - rect.height - 8))}px`;
      if (keyboard) chatLaunchMenu.querySelector('button').focus({preventScroll:true});
    }
    repositoryDialog.addEventListener('cancel',event=>{event.preventDefault();if(readyTarget){closeReady();return;}if(renameTarget){closeRename();return;}if(!repositoryDialog.querySelector('[data-repository-cancel]')?.disabled)requestRepository({action:'cancel'});});
    repositoryDialog.addEventListener('input',event=>{if(event.target.hasAttribute('data-repository-message')){operationMessage=event.target.value;repositoryDialog.querySelectorAll('[data-repository-choice]').forEach(button=>button.disabled=!operationMessage.trim());}event.stopPropagation();});
    repositoryDialog.addEventListener('keydown',event=>event.stopPropagation());
    repositoryDialog.addEventListener('click',event=>{event.stopPropagation();const button=event.target.closest('button, input.engi-only-latest');if(!button||button.disabled)return;if(button.hasAttribute('data-repository-cancel'))requestRepository({action:'cancel'});if(button.dataset.repositoryChoice){button.disabled=true;const status=options.preview?previewRepositoryOperation:snapshot.repositoryAction;requestRepository({action:'confirm',id:status.plan.id,option:button.dataset.repositoryChoice,message:operationMessage});}});
    const expandedRepositoryEntries=new Set(),repositoryHistoryMode=new Set(),repositoryHistoryRequested=new Set(),repositoryHistoryErrors=new Map(),repositorySources=new Map();
    const repositoryStarting = new Set(), repositoryDrafts = new Map();
    let repositoryLaunchPending = null, repositoryLaunchObserved = false, repositoryLaunchPreserveDraft = false;
    function needsInitialRepositoryHistory(entry) {
      const history = entry?.history;
      return Boolean(entry?.savedSession && !repositoryHistoryRequested.has(entry.id) &&
        !history?.messages?.length && !history?.loading);
    }
    repositoryRows.addEventListener('click', event => {
      const disclosure = event.target.closest('[data-repository-toggle]');
      if (disclosure) {
        const id = disclosure.dataset.repositoryToggle;
        const entry = (snapshot.repositoryEntries || []).find(row => row.id === id);
        if (expandedRepositoryEntries.has(id)) {
          expandedRepositoryEntries.delete(id);
        } else {
          expandedRepositoryEntries.add(id);
          if (!entry?.history?.messages?.length && !entry?.history?.loading) {
            repositoryHistoryRequested.delete(id);
            repositoryHistoryErrors.delete(id);
          }
          if (needsInitialRepositoryHistory(entry)) loadRepositoryHistory(entry, 1);
        }
        renderRepositoryEntries();
        scheduleLayout();
        return;
      }
      const historyButton = event.target.closest('[data-repository-history]');
      if (historyButton) {
        const entry = (snapshot.repositoryEntries || []).find(row => row.id === historyButton.dataset.candidate);
        if (!entry) return;
        if (historyButton.dataset.repositoryHistory === 'latest') {
          automaticHistoryPaused.add(entry.id);
          if (repositoryHistoryMode.has(entry.id)) {
            repositoryHistoryMode.delete(entry.id);
            repositoryMessageStarts.delete(entry.id);
          } else {
            repositoryHistoryMode.add(entry.id);
            repositoryMessageStarts.set(entry.id, entry.history?.messages?.at(-1)?.id);
          }
        } else {
          automaticHistoryPaused.delete(entry.id);
          repositoryHistoryMode.add(entry.id);
          const hiddenMessages = repositoryMessageStarts.has(entry.id);
          repositoryMessageStarts.delete(entry.id);
          if (!hiddenMessages || (entry.history?.messages?.length || 0) <= 1) loadRepositoryHistory(entry, 5);
        }
        renderRepositoryEntries();
        scheduleLayout();
        return;
      }
      const button = event.target.closest('[data-repository-action]');
      if (!button || button.disabled) return;
      event.stopPropagation();
      const request = {action: button.dataset.repositoryAction, candidate: button.dataset.candidate};
      if (request.action === 'choose_chat') {
        const entry = (snapshot.repositoryEntries || []).find(row => row.id === request.candidate);
        if (entry?.savedSession) openChatLaunchMenu(button, entry, event.detail === 0);
        return;
      }
      if (request.action === 'plan') request.operation = button.dataset.operation;
      if (request.action === 'open') request.target = button.dataset.target;
      if (request.action === 'open' && request.target === 'monitor') {
        const entry = (snapshot.repositoryEntries || []).find(row => row.id === request.candidate);
        if (entry && !entry.savedSession) {
          repositoryStarting.add(entry.id);
          expandedRepositoryEntries.add(entry.id);
          renderRepositoryEntries();
          scheduleLayout();
          return;
        }
      }
      requestRepository(request);
    });
    const chatReadStates = new Map();
    const chatReadKeys = new Map();
    const unreadStorageKey = 'engi.chatReadStates.v1';
    function restoreChatReadStates(rows, force = false) {
      if (!Array.isArray(rows)) return;
      for (const [key, state] of rows.slice(-512)) {
        if (typeof key !== 'string' || !state || !Array.isArray(state.ids) ||
            !state.ids.every(id => typeof id === 'string') || state.ids.length > 200 ||
            !Number.isSafeInteger(state.count) || state.count < 0 ||
            !Number.isFinite(state.time) || !Number.isFinite(state.savedAt)) continue;
        if (force || (chatReadStates.get(key)?.savedAt || 0) <= state.savedAt) {
          chatReadStates.set(key, {...state, ids: [...state.ids]});
        }
      }
    }
    if (options.live && !options.preview) {
      try { restoreChatReadStates(JSON.parse(localStorage.getItem(unreadStorageKey))); } catch {}
    }
    function saveChatReadStates() {
      if (!options.live || options.preview) return;
      try { localStorage.setItem(unreadStorageKey, JSON.stringify([...chatReadStates].slice(-512))); } catch {}
    }
    function unreadMessageId(message) {
      const id = message.id || '';
      if (id.startsWith('codex-db:')) {
        try {
          const cursor = JSON.parse(id.slice('codex-db:'.length));
          return `codex-db:${cursor.thread}:${cursor.item}`;
        } catch {}
      }
      const parts = id.split(':');
      if (parts.length === 5 && parts.every(part => /^\d+$/.test(part))) return parts.slice(0, 4).join(':');
      return id;
    }
    function updateChatReadState(id, key, messages, selected, savedConversation = false) {
      chatReadKeys.set(id, key);
      const incoming = messages.filter(message => message.role === 'agent' &&
        message.id && (message.html || message.text || message.images?.length));
      const state = chatReadStates.get(key);
      if (savedConversation && !incoming.length) return false;
      const ids = incoming.map(unreadMessageId);
      const time = incoming.reduce((latest, message) => Math.max(latest, Date.parse(message.startedAt) || 0), state?.time || 0);
      let count = state?.count || 0;
      if (state && !selected) {
        const known = new Set(state.ids);
        let boundary = -1;
        for (let index = 0; index < ids.length; index++) if (known.has(ids[index])) boundary = index;
        for (let index = 0; index < incoming.length; index++) {
          if (known.has(ids[index])) continue;
          const newer = boundary >= 0 ? index > boundary :
            state.time ? (Date.parse(incoming[index].startedAt) || 0) > state.time : true;
          if (newer) count++;
        }
      }
      if (selected) count = 0;
      // An empty transient snapshot must not erase the last observed boundary.
      const nextIds = ids.length ? ids.slice(-200) : state?.ids || [];
      if (state && count === state.count && time === state.time &&
          nextIds.length === state.ids.length && nextIds.every((id, index) => id === state.ids[index])) return false;
      chatReadStates.set(key, {ids: nextIds, time, count, savedAt: Date.now()});
      return true;
    }
    function observeChatMessages(value) {
      let changed = false;
      const all = [...value.sessions, ...(value.repositoryEntries || [])];
      const selected = all.find(source => source.id === selectedSession);
      const directory = (selected?.fullDirectory || selected?.directory || '').replace(/\/+$/, '');
      const taskIsOpen = source => Boolean(selected) && (source.id === selectedSession ||
        Boolean(directory) && (source.fullDirectory || source.directory || '').replace(/\/+$/, '') === directory);
      for (const session of value.sessions) {
        const messages = (session.activities || []).filter(activity => activity.type === 'message');
        changed = updateChatReadState(session.id, session.id, messages, taskIsOpen(session)) || changed;
      }
      for (const entry of value.repositoryEntries || []) {
        if (!entry.savedSession) continue;
        changed = updateChatReadState(entry.id, 'codex:' + entry.savedSession.id,
          entry.history?.messages || [], taskIsOpen(entry), true) || changed;
      }
      if (changed) saveChatReadStates();
    }
    function markChatRead(id) {
      const key = chatReadKeys.get(id) || id;
      const state = chatReadStates.get(key);
      if (state) {
        chatReadStates.set(key, {...state, count: 0, savedAt: Date.now()});
        saveChatReadStates();
      }
    }
    function chatUnreadCount(id) {
      return chatReadStates.get(chatReadKeys.get(id) || id)?.count || 0;
    }
    const acknowledgedCompletions = new Map();
    const imageDrafts = new Map();
    const imageErrors = new Map();
    const maxImageBytes = 4 * 1024 * 1024;
    let imageSerial = 0;
    const imageUrls = id => (imageDrafts.get(id) || []).map(image => image.url);
    const imageModels = id => (imageDrafts.get(id) || []).map(image => ({id: image.id, src: image.preview}));
    const expanded = new Set(), contexts = new Set(), histories = new Set();
    const initializedSessions = new Set();
    let overviewCounts = null;
    const titleHighlights = new WeakMap();
    const historyInitialized = new Set();
    const recentStarts = new Map();
    // Append mode retains messages already shown, including those evicted from live snapshots.
    const accumulating = new Set();
    const visibleChatTails = new Map();
    const folderChoices = new Map(), folderAgentNumbers = new Map();
    let folderGroups = new Map();
    function folderAgentModels(id) {
      const group = folderGroups.get(id);
      return (group?.agents || []).map(agent => {
        const source = group.members.find(member => member.id === agent.id);
        const identity = source?.savedSession?.id ? `codex:${source.savedSession.id}` : agent.id;
        return {...agent, color:agentColor(identity, agent.number)};
      });
    }
    function decorateFolderModel(model) {
      const group = folderGroups.get(model.id);
      model.compactChat = !splitMode;
      model.agents = folderAgentModels(model.id);
      if (model.approval) {
        const agent = model.agents.find(item => item.id === model.id);
        if (agent) model.approval = {...model.approval, agentLabel:agent.label, agentColor:agent.color};
      }
      const source = group?.members.find(member => member.id === model.id);
      model.agentDirectory = source?.fullDirectory || source?.directory || null;
      if (group && !model.selected) {
        model.status = group.status;
        if (group.agents.length) model.metadata = model.metadata.filter(item => item._key !== 'cpu');
        model.hasDraft ||= group.members.some(member =>
          (drafts.get(member.id) || repositoryDrafts.get(member.id) || '').trim() || imageDrafts.get(member.id)?.length);
        const pins = group.members.map(member => window.EngiViews.sessionPin(snapshot, member)).filter(pin => pin.pinned);
        if (pins.length) { model.pinned = true; model.pinOrder = Math.min(...pins.map(pin => pin.pinOrder)); }
      }
      return model;
    }
    function consolidateFolderChat(model) {
      const group = folderGroups.get(model.id);
      if (!model.selected || !group || !group.agents.length) return;
      const progressAgents = group.agents.flatMap(agent => {
        const source = group.members.find(member => member.id === agent.id);
        if (!source || source.status !== 'working' || source.request) return [];
        const identity = tailKey(source);
        return [{id:identity, label:agent.label, color:agentColor(identity, agent.number),
          progress:source.interrupting ? 'Stopping…' : source.progress?.trim() || 'Thinking…'}];
      });
      if (progressAgents.length) model.progress = {...model.progress, agents:progressAgents};
      else if (model.progress) model.progress = {...model.progress, agents:[]};
      if (group.agents.length < 2) {
        model.messages = {...model.messages, items:model.messages.items.map(item => ({...item,
          forwardable:Boolean(item.id && item.role === 'user'), agentId:tailKey(group.members.find(member => member.id === group.agents[0].id))}))};
        return;
      }
      const streams = [], seen = new Set(), failures = [];
      let loading = false;
      const agents = [...group.agents].sort((a, b) =>
        Number(!snapshot.sessions.some(session => session.id === a.id)) -
        Number(!snapshot.sessions.some(session => session.id === b.id)));
      for (const agent of agents) {
        const source = group.members.find(member => member.id === agent.id);
        if (!source) continue;
        const identity = tailKey(source);
        if (seen.has(identity)) continue;
        seen.add(identity);
        const failure = repositoryHistoryErrors.get(source.id) || source.history?.error ||
          (historyFailures.has(source.id) ? 'Could not load earlier messages.' : null);
        if (failure) failures.push({id:source.id, label:agent.label, error:failure});
        loading ||= Boolean(source.history?.loading || (historyLoads.get(source.id) && !historyLoads.get(source.id).finished));
        let items;
        if (source.id === model.id) items = model.messages.items;
        else if (snapshot.sessions.some(session => session.id === source.id)) {
          const sibling = window.EngiViews.sessionModel(source, {
            selected:true, expanded:true, history:source.history || {}, historyVisible:true,
            fileHistoryVisible:true, conversationStart:0, draft:'', contexts:[], counts:{},
            retainedTail:visibleChatTails.get(identity),
          });
          items = sibling.messages.items;
        } else {
          items = window.EngiViews.mergeVisibleTail(source.history?.messages || [], visibleChatTails.get(identity)).map((message, index) => ({
            ...message, _key:`message:${message.id || index}`, history:true,
          }));
        }
        items = items.filter(item => item.id);
        if (source.id !== model.id) {
          visibleChatTails.set(identity, window.EngiViews.rememberVisibleTail(items, visibleChatTails.get(identity), source.conversation));
        }
        streams.push({id:identity, label:agent.label, color:agentColor(identity, agent.number), messages:items});
      }
      const items = window.EngiViews.mergeAgentMessages(streams);
      if (items.length) model.messages = {...model.messages, items:items.map(item => ({
        ...item, id:JSON.stringify([item.agentId, item.id]), history:true,
        forwardable:Boolean(item.id && (item.role === 'user' || group.agents.some(agent => {
          const member = group.members.find(source => source.id === agent.id);
          return member && tailKey(member) !== item.agentId;
        }))),
      }))};
      if (failures.length || loading) model.messages = {...model.messages, note:{loading:loading && !failures.length, failures}};
    }
    function isFolderRepresentative(id) {
      const group = folderGroups.get(id);
      return !group || group.current === id;
    }
    function matchesFolder(id) {
      const group = folderGroups.get(id);
      return !group || group.members.some(member =>
        snapshot.sessions.some(session => session.id === member.id) ? matches(member) : matchesRepositoryEntry(member));
    }
    const tailKey = source => source.savedSession?.id ? `codex:${source.savedSession.id}` : source.id;
    const repositoryMessageStarts = new Map();
    const historyLoads = new Map(), automaticHistoryPaused = new Set(), historyFailures = new Set();
    const mutedHistoryScroll = new WeakSet();
    const chatScrollPositions = new WeakMap();
    const chatClips = new WeakMap();
    const chatFillAttempts = new WeakMap();
    const composerHistory = new WeakMap();
    const inputHistoryErrors = new Map();
    const historySignatures = new Map(), drafts = new Map(), composerSizes = new WeakMap();
    let snapshot = {sessions:[],usage:[],version:'',loading:true}, query = '', counter = 0, composing = false, resetsExpanded = false, resetsPendingGeneration = null;
    let layoutPending = false, destroyed = false, selectedSession = null, listQuery = '', listScroll = 0, listReading = null;
    const resumeAvailability = window.EngiViews.createResumeAvailability(() => {
      if (!destroyed) setSnapshot(snapshot);
    });
    const emit = message => send(message);
    let repositorySelection = null, repositoryDraft = null, repositoryOptionsKey = '';
    if (options.live && !options.preview) {
      try {
        const saved = JSON.parse(localStorage.getItem('engi-repository-filter'));
        if (Array.isArray(saved)) repositorySelection = new Set(saved.filter(path => typeof path === 'string'));
      } catch {}
    }
    const repositoryFilter = document.createElement('div');
    repositoryFilter.className = 'engi-repository-filter';
    repositoryFilter.innerHTML = `<button type="button" class="engi-repository-filter-trigger" aria-haspopup="dialog" aria-expanded="false">${icon('folder')}<span data-repository-filter-label>All</span>${icon('chevron-down')}</button>
      <div class="engi-repository-filter-popup" role="dialog" aria-label="Filter repositories" hidden>
        <div class="engi-repository-filter-header"><div class="engi-repository-filter-actions"><button type="button" class="engi-action" data-repository-reset>Reset</button><button type="button" class="engi-action" data-repository-apply>Apply</button></div></div>
        <div class="engi-repository-filter-options"></div>
      </div>`;
    const repositoryActions = repositoryFilter.querySelector('.engi-repository-filter-actions');
    const newSeparator = document.createElement('span');
    newSeparator.className = 'engi-repository-action-separator';
    newSeparator.setAttribute('role', 'separator');
    newSeparator.setAttribute('aria-orientation', 'vertical');
    repositoryActions.append(newSeparator, newButton);
    product.querySelector('.engi-brand-status').prepend(repositoryFilter);
    const repositoryTrigger = repositoryFilter.querySelector('.engi-repository-filter-trigger');
    const repositoryPopup = repositoryFilter.querySelector('.engi-repository-filter-popup');
    function repositoryKey(source) {
      if (source.repositoryPath || typeof source.repository === 'string') return source.repositoryPath || source.repository;
      const directory = source.fullDirectory || source.directory || '';
      const known = (snapshot.settings?.repositories || []).filter(repository =>
        directory === repository.path || directory.startsWith(repository.path + '/'));
      return known.sort((left, right) => right.path.length - left.path.length)[0]?.path || '__other__';
    }
    function repositoryOptions() {
      const repositories = new Map((snapshot.settings?.repositories || []).map(repository => [repository.path, {key:repository.path, name:repository.name}]));
      for (const source of [...snapshot.sessions, ...(snapshot.repositoryEntries || [])]) {
        const key = repositoryKey(source);
        if (!repositories.has(key)) repositories.set(key, {key, name:key === '__other__' ? 'Other sessions' : source.repositoryName || key.split('/').filter(Boolean).at(-1)});
      }
      return [...repositories.values()].sort((left, right) => left.name.localeCompare(right.name));
    }
    function repositoryMatches(source) {
      return repositorySelection === null || repositorySelection.has(repositoryKey(source));
    }
    function closeRepositoryFilter(focus = false) {
      const hadDraft = repositoryDraft !== null;
      repositoryDraft = null;
      if (repositoryTrigger.parentElement !== repositoryFilter) repositoryFilter.prepend(repositoryTrigger);
      repositoryFilter.classList.remove('is-open');
      repositoryPopup.hidden = true;
      repositoryTrigger.setAttribute('aria-expanded', 'false');
      if (hadDraft) renderRepositoryFilter();
      if (focus) repositoryTrigger.focus({preventScroll:true});
    }
    function applyRepositoryFilter(selection) {
      const repositories = repositoryOptions();
      repositorySelection = selection !== null && repositories.every(repository => selection.has(repository.key)) ? null : selection;
      if (options.live && !options.preview) {
        try { localStorage.setItem('engi-repository-filter', JSON.stringify(repositorySelection === null ? null : [...repositorySelection])); } catch {}
      }
      closeRepositoryFilter(true);
      applyFilter(false);
      reportObservedChats();
    }
    function renderRepositoryFilter() {
      const repositories = repositoryOptions();
      const signature = JSON.stringify(repositories);
      if (signature !== repositoryOptionsKey) {
        repositoryOptionsKey = signature;
        repositoryFilter.querySelector('.engi-repository-filter-options').replaceChildren(...repositories.map(repository => {
          const row = document.createElement('div');row.className = 'engi-repository-filter-option';
          const checkbox = document.createElement('input');checkbox.type = 'checkbox';checkbox.dataset.repositoryCheck = repository.key;
          checkbox.setAttribute('aria-label', repository.name);
          const name = document.createElement('button');name.type = 'button';name.dataset.repositoryChoose = repository.key;name.textContent = repository.name;
          if (repository.key !== '__other__') name.title = repository.key;
          row.append(checkbox, name);return row;
        }));
      }
      const selected = repositoryDraft || repositorySelection;
      for (const checkbox of repositoryFilter.querySelectorAll('[data-repository-check]')) checkbox.checked = selected === null || selected.has(checkbox.dataset.repositoryCheck);
      const names = repositories.filter(repository => selected?.has(repository.key)).map(repository => repository.name);
      const all = selected === null || names.length === repositories.length;
      repositoryFilter.querySelector('[data-repository-filter-label]').textContent = all ? 'All' : names.length === 1 ? names[0] : `${names.length} of ${repositories.length}`;
      repositoryTrigger.title = all ? 'All repositories' : names.join(', ') || 'No repositories selected';
      repositoryTrigger.classList.toggle('has-filter', !all);
      repositoryFilter.style.cssText = quotaStyle(snapshot.usage?.[0]?.remaining ?? null);
    }
    repositoryFilter.addEventListener('click', event => {
      event.stopPropagation();
      if (event.target.closest('.engi-repository-filter-trigger')) {
        if (!repositoryPopup.hidden) {closeRepositoryFilter(true);return;}
        repositoryDraft = new Set(repositorySelection ?? repositoryOptions().map(repository => repository.key));
        renderRepositoryFilter();
        repositoryPopup.querySelector('.engi-repository-filter-header').prepend(repositoryTrigger);
        repositoryFilter.classList.add('is-open');repositoryPopup.hidden = false;repositoryTrigger.setAttribute('aria-expanded', 'true');
        repositoryPopup.querySelector('[data-repository-check]')?.focus({preventScroll:true});return;
      }
      const choose = event.target.closest('[data-repository-choose]');
      if (choose) applyRepositoryFilter(new Set([choose.dataset.repositoryChoose]));
      else if (event.target.closest('[data-repository-reset]')) applyRepositoryFilter(null);
      else if (event.target.closest('[data-repository-apply]')) applyRepositoryFilter(new Set(repositoryDraft));
    });
    repositoryFilter.addEventListener('change', event => {
      const checkbox = event.target.closest('[data-repository-check]');
      if (!checkbox || !repositoryDraft) return;
      if (checkbox.checked) repositoryDraft.add(checkbox.dataset.repositoryCheck);
      else repositoryDraft.delete(checkbox.dataset.repositoryCheck);
      renderRepositoryFilter();
    });
    repositoryFilter.addEventListener('keydown', event => {
      if (event.key === 'Escape' && !repositoryPopup.hidden) {event.preventDefault();event.stopPropagation();closeRepositoryFilter(true);}
    });
    function dismissRepositoryFilter(event) {
      if (!repositoryFilter.contains(event.target)) closeRepositoryFilter();
    }
    document.addEventListener('pointerdown', dismissRepositoryFilter);

    function closeSessionMenus(restoreFocus = false) {
      for (const menu of product.querySelectorAll('.engi-session-actions-popover:popover-open')) {
        menu.hidePopover();
        const trigger = menu === chatLaunchMenu ? chatLaunchTrigger : menu === forwardMenu ? forwardTrigger : menu.parentElement.querySelector('[data-session-menu-toggle]');
        trigger?.setAttribute('aria-expanded', 'false');
        if (restoreFocus) trigger?.focus({preventScroll: true});
      }
    }
    function openSessionMenu(trigger, keyboard = false) {
      const menu = trigger.parentElement.querySelector('[popover]');
      const wasOpen = menu.matches(':popover-open');
      closeSessionMenus();
      if (wasOpen) return;
      const viewport = window.visualViewport;
      const bounds = {
        left: viewport?.offsetLeft || 0,
        top: viewport?.offsetTop || 0,
        width: viewport?.width || window.innerWidth,
        height: viewport?.height || window.innerHeight,
      };
      const anchor = trigger.getBoundingClientRect();
      const inset = 6;
      let top = Math.max(bounds.top, anchor.top - inset);
      menu.style.maxWidth = `${Math.max(0, bounds.width - 16)}px`;
      menu.style.paddingTop = `${Math.max(0, anchor.top - top - 1)}px`;
      menu.querySelector('[data-session-menu-close]').style.top = menu.style.paddingTop;
      menu.style.maxHeight = `${Math.max(44, bounds.top + bounds.height - top - 8)}px`;
      menu.showPopover();
      const firstItem = menu.querySelector('.engi-session-menu-item');
      const closeButton = menu.querySelector('[data-session-menu-close]');
      const centerOffset = firstItem ? (firstItem.getBoundingClientRect().height - closeButton.getBoundingClientRect().height) / 2 : 0;
      top = Math.max(bounds.top, anchor.top - inset - centerOffset);
      const paddingTop = Math.max(0, anchor.top - top - 1 - centerOffset);
      menu.style.paddingTop = `${paddingTop}px`;
      closeButton.style.top = `${paddingTop + centerOffset}px`;
      menu.style.maxHeight = `${Math.max(44, bounds.top + bounds.height - top - 8)}px`;
      const rect = menu.getBoundingClientRect();
      menu.style.top = `${top}px`;
      menu.style.left = `${Math.max(bounds.left + 8, Math.min(anchor.right + inset - rect.width, bounds.left + bounds.width - rect.width - 8))}px`;
      trigger.setAttribute('aria-expanded', 'true');
      if (keyboard) menu.querySelector('.engi-session-menu-item:enabled')?.focus({preventScroll: true});
    }
    const dismissMenusForResize = () => {closeSessionMenus();closeRepositoryFilter();};
    let menuPointerIntent = null;
    product.addEventListener('pointerdown', event => {
      const button = event.target.closest('[data-session-menu-toggle], [data-session-menu-close]');
      if (!button) { menuPointerIntent = null; return; }
      const owner = button.closest('.engi-session-actions');
      const menu = owner.querySelector('[popover]');
      menuPointerIntent = {
        menu,
        dismiss: button.hasAttribute('data-session-menu-close') || menu.matches(':popover-open'),
        time: performance.now(),
      };
    }, true);
    window.addEventListener('resize', dismissMenusForResize);
    window.visualViewport?.addEventListener('resize', dismissMenusForResize);
    product.addEventListener('scroll', event => {
      if (!event.target.closest('.engi-session-actions-popover')) closeSessionMenus();
    }, true);
    product.addEventListener('click', event => {
      const pointerIntent = menuPointerIntent;
      menuPointerIntent = null;
      if (event.target.closest('[data-session-menu-close]')) {
        event.preventDefault();
        event.stopImmediatePropagation();
        closeSessionMenus(event.detail === 0);
        return;
      }
      const trigger = event.target.closest('[data-session-menu-toggle]');
      if (trigger) {
        event.preventDefault();
        const menu = trigger.parentElement.querySelector('[popover]');
        // Native popover light-dismiss may run before click, or a tap may land
        // on the trigger underneath the close button. Keep the original intent.
        if (pointerIntent?.menu === menu && pointerIntent.dismiss && performance.now() - pointerIntent.time < 1500) {
          event.stopImmediatePropagation();
          closeSessionMenus();
          return;
        }
        openSessionMenu(trigger, event.detail === 0);
      } else if (event.target.closest('.engi-session-menu-item:enabled')) {
        closeSessionMenus();
      } else if (!event.target.closest('.engi-session-actions-popover')) {
        closeSessionMenus();
      }
    }, true);
    const settings = options.settings === false ? {active:()=>false,update:()=>{},open:()=>{},close:()=>{},destroy:()=>{}} : window.EngiSettings.mount(product, emit, scheduleLayout, navigateFocus, options.live===true&&!options.preview, patchChildren);
    if(options.settings === false) product.querySelector('[data-command="settings"]').hidden = true;
    let viewModel = {sessions: [], repositoryEntries: [], usage: null};
    let focusUpdatePending = false;
    let initialRenderFrame = null;
    let initialRenderTimer = null;

    function finishInitialRender() {
      if (initialRenderFrame !== null) cancelAnimationFrame(initialRenderFrame);
      clearTimeout(initialRenderTimer);
      initialRenderFrame = initialRenderTimer = null;
      if (destroyed) return;

      // Commit the final restored geometry while transitions are still disabled.
      // Enabling them afterward must not animate from an earlier collapsed state.
      product.getBoundingClientRect();
      root.classList.remove('engi-initial-render');
    }

    function scheduleInitialRenderCompletion() {
      if (!root.classList.contains('engi-initial-render') || snapshot.loading === true) return;
      if (initialRenderFrame !== null) cancelAnimationFrame(initialRenderFrame);
      clearTimeout(initialRenderTimer);
      initialRenderFrame = requestAnimationFrame(finishInitialRender);
      // Hidden WKWebViews can defer animation frames until the window is shown.
      initialRenderTimer = setTimeout(finishInitialRender, 50);
    }

    const sessionEnvironment = {
      icon, image, safeHTML, highlight,
      statusMarkup: status, requestMarkup, progressMarkup,
    };
    const updateSessionCard = window.EngiViews.createSession(sessionEnvironment);
    const updateChat = window.EngiViews.createChat(sessionEnvironment);
    const updateSessionSummary = window.EngiViews.createSessionSummary(sessionEnvironment);
    function updateSessionView(root, model, previous = null) {
      const update = model.selected ? updateChat : updateSessionCard;
      update(root, model, previous);
    }
    const sessionFor = node => snapshot.sessions.find(session => session.id ===
      (node.closest('[data-request-session]')?.dataset.requestSession || node.closest('.engi-session')?.dataset.session));
    const words = () => query.toLowerCase().split(/\s+/u).filter(Boolean);
    const matches = session => repositoryMatches(session) && words().every(word =>
      `${window.EngiViews.sessionHeading(session)} ${session.title}`.toLowerCase().includes(word));
    const matchesRepositoryEntry = entry => repositoryMatches(entry) && words().every(word => [entry.title,entry.repositoryName,entry.directory,entry.branch,...(entry.pullRequests||[]).flatMap(pr=>[String(pr.number),pr.title,pr.base])].filter(Boolean).join(' ').toLowerCase().includes(word));
    function status(session) {
      if (['idle', 'working', 'finished'].includes(session.status)) return '';
      const label = {working:'Working',finished:'Finished (unseen)',request:'Needs response',error:'Stopped with error',unknown:'Unknown status'}[session.status] || 'Unknown status';
      let art = '<circle cx="12" cy="12" r="10"/><path class="engi-cutout" d="M11 5h2v9h-2Zm0 11h2v3h-2Z"/>';
      return `<span class="engi-state" data-status="${esc(session.status)}" aria-label="${label}" title="${esc(session.failure || label)}"><span class="engi-icon"><svg viewBox="0 0 24 24">${art}</svg></span></span>`;
    }
    function commandBlock(text, key, caption) {
      if (!text) return '';
      const id = `engi-code-${++counter}`, isExpanded = contexts.has(key);
      const label = isExpanded ? 'Hide command' : 'Show command';
      return `<div class="engi-command-heading"><button type="button" class="engi-action engi-command-expand engi-command-disclosure" data-context="${esc(key)}" tabindex="-1" aria-controls="${id}" aria-expanded="${isExpanded}" aria-label="${label}"><span class="engi-command-label">${esc(caption)}</span><span class="engi-command-chevron">${icon('chevron-down')}</span></button></div><div class="engi-command-wrap" ${isExpanded ? '' : 'hidden'}><pre id="${id}" class="engi-command ${isExpanded ? 'is-expanded' : ''}"><code>${esc(text)}</code></pre></div>`;
    }
    function requestMarkup(session) {
      const request = session.request; if (!request) return '';
      const disabled = !request.enabled, busy = request.phase === 'sending' || request.phase === 'reconciling';
      const off = disabled || busy ? 'disabled' : '';
      const sendingControl = key => busy && request.sendingControl === key;
      const sendingIcon = key => sendingControl(key) ? '<span class="engi-send-spinner" aria-hidden="true"></span>' : '';
      let controls = '';
      if (request.questions?.some(question => !question.freeform && !question.choices.length)) {
        return `<div class="engi-question"><p class="engi-question-title">${esc(request.body)}</p><button type="button" class="engi-action" data-command="open">Answer in editor…</button></div>`;
      }
      if (request.questions?.length) {
        const single = request.questions.length === 1;
        controls += `<form class="engi-question-form ${single ? 'engi-single' : ''}" data-context="${esc(request.context)}" data-enabled="${!disabled && !busy}">${request.questions.map((q,index) => {
          const own = options.native&&!q.secret?`<textarea rows="1" class="engi-custom" aria-label="Your own answer" placeholder="Your own answer" data-question="${esc(q.id)}" data-focus="custom:${esc(q.id)}" autocomplete="off" ${off}></textarea>`:`<input type="${q.secret ? 'password' : 'text'}" class="engi-custom" aria-label="Your own answer" placeholder="Your own answer" data-question="${esc(q.id)}" data-focus="custom:${esc(q.id)}" autocomplete="off" ${off}>`;
          const choices = q.choices.map((choice,i) => single
            ? `<input type="radio" name="q-${index}-${esc(session.id)}" value="${esc(choice.label)}" ${i === 0 ? 'checked' : ''} hidden ${off}><button type="button" class="engi-action" data-preset="${esc(choice.label)}" data-question="${esc(q.id)}" data-focus="choice:${index}:${i}" ${off} aria-busy="${sendingControl(`choice:${q.id}:${choice.label}`)}">${sendingIcon(`choice:${q.id}:${choice.label}`)}${esc(choice.label)}</button>${choice.description ? `<p class="engi-answer-description">${esc(choice.description)}</p>` : ''}`
            : `<label class="engi-answer"><input type="radio" name="q-${index}-${esc(session.id)}" value="${esc(choice.label)}" data-focus="choice:${index}:${i}" ${i === 0 ? 'checked' : ''} ${off}><span class="engi-answer-text">${esc(choice.label)}</span></label>${choice.description ? `<p class="engi-answer-description">${esc(choice.description)}</p>` : ''}`).join('');
          return `<fieldset data-question="${esc(q.id)}"><legend class="engi-question-title">${esc(q.title)}</legend>${choices}${q.freeform ? `<div class="${single ? 'engi-single-own' : ''}"><label class="engi-answer"><input type="radio" name="q-${index}-${esc(session.id)}" value="custom" data-own="true" tabindex="-1" data-focus="own:${index}" ${single ? 'hidden' : ''} ${off}>${own}</label>${single ? `<button type="submit" class="engi-action engi-primary" data-focus="submit" ${off} aria-busy="${sendingControl('submit')}">${sendingIcon('submit')}Send answer</button>` : ''}</div>` : ''}</fieldset>`;
        }).join('')}${single && request.questions[0].freeform ? '' : `<button type="submit" class="engi-action engi-primary engi-send" data-focus="submit" ${off} aria-busy="${sendingControl('submit')}">${sendingIcon('submit')}Send answer</button>`}</form>`;
      } else controls += `<p class="engi-question-title">${esc(request.body)}</p>`;
      const commandAction = request.command ? (request.actions || []).find(action => !action.detail && (action.primary || /^allow once$/i.test(action.label))) : null;
      if(!commandAction) controls += commandBlock(request.command, `${session.id}:${request.context}:command`, 'Command');
      const immediate = (request.actions || []).filter(action => !action.detail), scoped = (request.actions || []).filter(action => action.detail);
      const button = action => `<button type="button" class="engi-action ${action.primary ? 'engi-primary' : ''}" data-response="${esc(action.id)}" data-focus="action:${esc(action.id)}" ${off} aria-busy="${sendingControl(`action:${action.id}`)}">${sendingIcon(`action:${action.id}`)}${esc(action.label)}</button>`;
      const scopedButton = action => {
        const key=`${session.id}:${request.context}:${action.id}:scope`, open=contexts.has(key), id=`engi-scope-${++counter}`;
        return `<div class="engi-action-detail"><div class="engi-scope-row engi-action ${action.primary?'engi-primary':''} engi-command-split">${button({...action,primary:false})}<button type="button" class="engi-scope-toggle" data-scope="${esc(key)}" tabindex="-1" aria-controls="${id}" aria-expanded="${open}" aria-label="${open?'Hide':'Show'} command scope">${icon('chevron-down')}</button></div><pre id="${id}" class="engi-command is-expanded" ${open?'':'hidden'}><code>${esc(action.detail)}</code></pre></div>`;
      };
      const commandButton = action => {
        const key=`${session.id}:${request.context}:command`, open=contexts.has(key), id=`engi-code-${++counter}`;
        return `<div class="engi-action-detail"><div class="engi-scope-row engi-action ${action.primary?'engi-primary':''} engi-command-split">${button({...action,primary:false})}<button type="button" class="engi-command-expand" data-context="${esc(key)}" tabindex="-1" aria-controls="${id}" aria-expanded="${open}" aria-label="${open?'Hide':'Show'} command">${icon('chevron-down')}</button></div><div class="engi-command-wrap" ${open?'':'hidden'}><pre id="${id}" class="engi-command ${open?'is-expanded':''}"><code>${esc(request.command)}</code></pre></div></div>`;
      };
      const ordered=root.classList.contains('engi-preview-compact-hovers')?(request.actions||[]):[...immediate,...scoped];
      controls += `<div class="engi-actions">${ordered.map(action=>action===commandAction?commandButton(action):action.detail?scopedButton(action):button(action)).join('')}</div>`;
      if (!request.actions?.length && !request.questions?.length) controls += '<button type="button" class="engi-action" data-command="open">Answer in editor…</button>';
      const note = busy ? (request.sendingControl ? '' : request.phase === 'sending' ? 'Sending…' : 'Checking delivery…') : request.error || (!request.enabled ? 'Waiting for a live connection to the agent.' : '');
      return `<div class="engi-question ${request.questions?.length ? '' : 'engi-approval'}" data-render-key="request:${esc(request.context)}"><span class="engi-request-mark" aria-hidden="true">${icon('circle-alert')}</span>${controls}${note ? `<p class="engi-status-note" data-bind="delivery-note" role="status">${esc(note)}</p>` : ''}</div>`;
    }
    function progressMarkup(session) {
      const text=Array.from(typeof session.progress==='string'&&session.progress.trim()?session.progress:'Working…').slice(0,512).join('');
      if(session.status!=='working'||session.request)return options.preview&&session.interrupted?'<p class="engi-preview-interrupted" role="status">Interrupted</p>':'';
      const caption=session.interrupting?'Stopping…':text;
      const progress=`<p class="engi-work-status" title="${esc(caption)}"><span class="engi-work-text">${esc(caption)}</span></p>`;
      return `<div class="engi-preview-work-row${session.interrupting ? ' is-stopping' : ''}">${progress}</div>`;
    }
    function conversationStart(session) {
      const messages=session.conversation||[];
      if(!histories.has(session.id))return Math.max(0,messages.length-1);
      if(recentStarts.has(session.id))return Math.max(0,messages.findIndex(m=>m.id===recentStarts.get(session.id)));
      return 0;
    }
    function updateFormValidity(form) {
      const button=form.querySelector('button[type="submit"]');if(!button)return;
      const valid=Array.from(form.querySelectorAll('fieldset')).every(fieldset=>{
        const selected=fieldset.querySelector('input[type="radio"]:checked');
        return selected && (!selected.dataset.own || !!fieldset.querySelector('.engi-custom')?.value.trim());
      });
      for(const preset of form.querySelectorAll('[data-preset]')){
        const selected=preset.closest('fieldset').querySelector('input[type="radio"]:checked');
        preset.setAttribute('aria-pressed',String(!!selected&&!selected.dataset.own&&selected.value===preset.dataset.preset));
      }
      button.disabled=form.dataset.enabled!=='true'||!valid;
    }
    function preserve(node) {
      if (!node) return null;
      return {context:node.querySelector('.engi-question-form')?.dataset.context, focus:node.contains(document.activeElement) ? document.activeElement.dataset.focus : null,
        inputs:Array.from(node.querySelectorAll('.engi-question-form input, .engi-question-form textarea')).map(input => ({key:input.dataset.focus,value:input.value,checked:input.checked,start:input.selectionStart,end:input.selectionEnd}))};
    }
    function restore(node, saved) {
      if (!saved || saved.context !== node.querySelector('.engi-question-form')?.dataset.context) return;
      for (const input of node.querySelectorAll('.engi-question-form input, .engi-question-form textarea')) {
        const old = saved.inputs.find(item => item.key === input.dataset.focus); if (!old) continue;
        if(input.value!==old.value)input.value=old.value; if(input.checked!==old.checked)input.checked=old.checked;
        if (old.start !== null && (input.selectionStart!==old.start||input.selectionEnd!==old.end)) try { input.setSelectionRange(old.start,old.end); } catch {}
      }
      const focus = Array.from(node.querySelectorAll('[data-focus]')).find(item => item.dataset.focus === saved.focus);
      if (focus && !focus.disabled && document.activeElement!==focus) focus.focus({preventScroll:true});
    }
    function renderHeaderMetrics() {
      const model = {counts: overviewCounts || {}, usage: viewModel.usage || {windows: []}};
      updateHeaderMetrics(headerMetrics, model, headerMetricsModel);
      headerMetricsModel = model;
    }
    function renderUsageResets(render = true) {
      let summary = snapshot.usageResets;
      if (summary && resetsPendingGeneration !== null) {
        if ((summary.generation || 0) >= resetsPendingGeneration || summary.phase === 'error') {
          resetsPendingGeneration = null;
        } else {
          summary = {...summary, phase: 'loading', credits: null, availableCount: null};
        }
      }
      const windows = snapshot.usage?.length ? snapshot.usage : summary
        ? [{label: 'usage', remaining: null, reset: '—'}] : [];
      const date = value => new Date(value * 1000).toLocaleString('en-GB', {
        day: 'numeric', month: 'short', year: 'numeric', hour: '2-digit', minute: '2-digit',
      });
      const model = {
        windows: windows.map((window, index) => ({
          _key: `${window.label}:${index}`,
          label: window.label,
          remaining: window.remaining ?? null,
          reset: Number.isFinite(window.resetsAt)
            ? new Date(window.resetsAt * 1000).toLocaleString('en-GB', {
              day: 'numeric', month: 'short', hour: '2-digit', minute: '2-digit',
            }) : window.reset || '',
          panelId: 'engi-reset-list',
          resetsDisabled: snapshot.usageResetsEnabled === false,
          resets: index === 0 && summary ? {
            expanded: resetsExpanded,
            loading: summary.phase === 'idle' || summary.phase === 'loading',
            error: summary.phase === 'error'
              ? summary.error || 'Could not load usage limit resets. Close and reopen to retry.' : null,
            availableCount: summary.availableCount ?? null,
            resets: (summary.credits || []).map((credit, creditIndex) => ({
              _key: `${credit.expiresAt}:${credit.title}:${creditIndex}`,
              title: credit.title || 'Usage reset',
              expiration: credit.expiresAt == null ? 'No expiration' : date(credit.expiresAt),
            })),
          } : null,
        })),
      };
      viewModel = {...viewModel, usage: model};
      if (render) renderHeaderMetrics();
    }
    function quotaStyle(remaining){
      if(remaining===null||!Number.isFinite(remaining))return '';
      remaining=Math.max(0,Math.min(100,remaining));
      const stops=[[0,[255,48,61]],[30,[255,126,52]],[40,[246,198,58]],[50,[146,180,221]],[60,[130,177,230]],[100,[68,143,247]]];
      const upper=stops.findIndex(([percent])=>remaining<=percent);
      const [start,from]=stops[Math.max(0,upper-1)],[end,to]=stops[Math.max(1,upper)];
      const fraction=(remaining-start)/(end-start);
      const color=from.map((channel,index)=>Math.round(channel+(to[index]-channel)*fraction)).join(' ');
      return `--engi-quota-color:${color};--engi-quota-text-color:${remaining<=50?`rgb(${color})`:'light-dark(#776385,#c0afd8)'};--engi-quota-text-weight:${remaining<=40?'700':'400'}`;
    }
    function sessionNode(id) { return [...groups.children, ...repositoryRows.children].find(node=>node.dataset.session===id); }
    function atChatBottom(body) {
      return body.scrollHeight - body.clientHeight - body.scrollTop <= 1;
    }
    function rememberChatScroll(body, following = atChatBottom(body)) {
      chatScrollPositions.set(body, {
        following, top: body.scrollTop, height: body.scrollHeight, viewport: body.clientHeight,
      });
    }
    function chatFollowsBottom(body) {
      const saved = chatScrollPositions.get(body);
      if (!saved) return atChatBottom(body);
      // A direct scroll changes the offset; a resize can change the bottom
      // without changing the offset. Only the former cancels following.
      if (saved.height === body.scrollHeight && saved.viewport === body.clientHeight &&
          Math.abs(saved.top - body.scrollTop) > 1) {
        rememberChatScroll(body);
      }
      return chatScrollPositions.get(body).following;
    }
    function scrollChatToBottom(body) {
      body.scrollTop = body.scrollHeight;
      rememberChatScroll(body, true);
    }
    function releaseChatBottom(body) {
      rememberChatScroll(body, false);
      const load = historyLoads.get(body.closest('.engi-session')?.dataset.session);
      if (load) load.bottom = false;
    }
    function readingPosition(node) {
      const body=node?.querySelector('.engi-session-body');
      if(!body||!selectedSession)return null;
      const viewport=body.getBoundingClientRect();
      const anchor=Array.from(body.querySelectorAll('.engi-message[data-render-key]')).find(message=>message.getBoundingClientRect().bottom>viewport.top+1);
      return {key:anchor?.dataset.renderKey,offset:anchor?anchor.getBoundingClientRect().top-viewport.top:0,top:body.scrollTop,height:body.scrollHeight,
        atBottom:chatFollowsBottom(body),
        followsLatest:body.scrollHeight-body.clientHeight-body.scrollTop <= body.clientHeight * 0.25};
    }
    function restoreReadingPosition(node, position, bottom=false) {
      const body=node?.querySelector('.engi-session-body');if(!body)return;
      if(bottom || position?.atBottom){scrollChatToBottom(body);return;}
      if(!position)return;
      const anchor=Array.from(body.querySelectorAll('.engi-message[data-render-key]')).find(message=>message.dataset.renderKey===position.key);
      if(anchor)body.scrollTop+=anchor.getBoundingClientRect().top-body.getBoundingClientRect().top-position.offset;
      else body.scrollTop=position.top+Math.max(0,body.scrollHeight-position.height);
      rememberChatScroll(body, false);
    }
    function historyPage(session) { return JSON.stringify([session.history?.messages?.map(message=>message.id)||[],!!session.history?.exhausted]); }
    function clearHistoryLoad(id) {
      const load=historyLoads.get(id);if(load)clearTimeout(load.timer);
      historyLoads.delete(id);
    }
    function observeHistoryLoad(id, history) {
      const load = historyLoads.get(id);
      if (load && !history?.error) load.errorCleared = true;
      if (load && history?.loading) load.started = true;
      if (load && !history?.loading && (load.started || historyPage({history}) !== load.page ||
          (history?.error && (load.errorCleared || history.error !== load.initialError)))) load.finished = true;
      return load;
    }
    function previousMessages(session,{bottom=false,automatic=false}={}) {
      if(!session||historyLoads.has(session.id)||session.history?.loading)return;
      if(automatic&&(automaticHistoryPaused.has(session.id)||historyFailures.has(session.id)||session.history?.error))return;
      const retrying = !automatic && Boolean(historyFailures.has(session.id) || session.history?.error);
      if(!automatic){automaticHistoryPaused.delete(session.id);historyFailures.delete(session.id);}
      seen(session);
      const wasHistory=histories.has(session.id),start=conversationStart(session);
      if(wasHistory&&!accumulating.has(session.id)&&start===0&&session.history?.exhausted&&!retrying)return;
      accumulating.delete(session.id);
      if(!recentStarts.has(session.id)&&session.conversation[start])recentStarts.set(session.id,session.conversation[start].id);
      let count=5;
      if(start>0){const cached=Math.min(count,start);recentStarts.set(session.id,session.conversation[start-cached].id);count-=cached;}
      histories.add(session.id);
      const position=selectedSession===session.id?readingPosition(sessionNode(session.id)):null;
      let load;
      if(count>0&&(!session.history?.exhausted||retrying)){
        load={page:historyPage(session),bottom,finished:false,initialError:session.history?.error,errorCleared:!session.history?.error,timer:null};historyLoads.set(session.id,load);
        load.timer=setTimeout(()=>{
          if(historyLoads.get(session.id)!==load)return;
          clearHistoryLoad(session.id);historyFailures.add(session.id);setSnapshot(snapshot);
        },15000);
      }
      setSnapshot(snapshot);
      if(selectedSession===session.id)restoreReadingPosition(sessionNode(session.id),wasHistory?position:null,bottom);
      if(load){
        flushObservedChats();
        const anchor=session.conversation?.find(message=>!message.id.startsWith('monitor-'))?.id;
        const result=emit({type:'history',session:session.id,count,anchor});
        if(result&&typeof result.then==='function')Promise.resolve(result).then(accepted=>{
          if(accepted===false&&historyLoads.get(session.id)===load){clearHistoryLoad(session.id);historyFailures.add(session.id);setSnapshot(snapshot);}
        },()=>{if(historyLoads.get(session.id)===load){clearHistoryLoad(session.id);historyFailures.add(session.id);setSnapshot(snapshot);}});
      }
    }
    function loadAtTop(body,gesture=false) {
      if(compactPullRequest||!selectedSession||body.closest('.engi-session')?.dataset.session!==selectedSession)return;
      if(gesture)automaticHistoryPaused.delete(selectedSession);
      if(body.scrollTop>48)return;
      const group = folderGroups.get(selectedSession);
      for (const member of group?.members || []) {
        if (member.id === selectedSession) continue;
        const sibling = snapshot.sessions.find(session => session.id === member.id);
        if (sibling) {
          previousMessages(sibling,{automatic:true});
        } else if (member.savedSession && !member.history?.loading && !historyLoads.has(member.id) &&
            !member.history?.exhausted && !repositoryHistoryErrors.has(member.id)) {
          repositoryHistoryMode.add(member.id);
          repositoryMessageStarts.delete(member.id);
          loadRepositoryHistory(member, 5);
        }
      }
      const session = snapshot.sessions.find(session=>session.id===selectedSession);
      if (session) { previousMessages(session,{automatic:true}); return; }
      const entry = (snapshot.repositoryEntries || []).find(entry => entry.id === selectedSession);
      if (!entry?.savedSession || automaticHistoryPaused.has(entry.id) || entry.history?.loading || historyLoads.has(entry.id) ||
          entry.history?.error || repositoryHistoryErrors.has(entry.id)) return;
      const hiddenMessages = !repositoryHistoryMode.has(entry.id) || repositoryMessageStarts.has(entry.id);
      repositoryHistoryMode.add(entry.id);
      repositoryMessageStarts.delete(entry.id);
      if (!hiddenMessages || (entry.history?.messages?.length || 0) <= 1) loadRepositoryHistory(entry, 5);
      renderRepositoryEntries();
      scheduleLayout();
    }
    function fillChatViewport(body) {
      if (compactPullRequest || !selectedSession || body.clientHeight <= 0 ||
          body.scrollHeight > body.clientHeight + 1 || historyLoads.has(selectedSession)) return;
      const session = snapshot.sessions.find(session => session.id === selectedSession);
      const source = session || (snapshot.repositoryEntries || []).find(entry => entry.id === selectedSession);
      if (!source || source.history?.loading) return;
      // A short page may not produce a scroll event. Request the next page once
      // per visible boundary; unchanged responses must not create a request loop.
      const boundary = JSON.stringify([selectedSession, historyPage(source), body.clientHeight,
        [...body.querySelectorAll('.engi-message')].map(message => message.dataset.renderKey)]);
      if (chatFillAttempts.get(body) === boundary) return;
      chatFillAttempts.set(body, boundary);
      const id = selectedSession;
      queueMicrotask(() => {
        if (!destroyed && selectedSession === id && body.isConnected) loadAtTop(body);
      });
    }
    function presentationChanged() {
      queueMicrotask(() => { if (!destroyed) options.onPresentationChange?.(); });
    }
    function compactChatCache(id) {
      const source = snapshot.sessions.find(row => row.id === id) || (snapshot.repositoryEntries || []).find(row => row.id === id);
      if (!source) return false;
      const trimmed = (source.history?.messages?.length || 0) > 10 ||
        (source.conversation?.length || 0) > 10;
      if (trimmed) chatPositions.delete(id);
      clearHistoryLoad(id);
      recentStarts.delete(id);
      repositoryMessageStarts.delete(id);
      return trimmed;
    }
    function loadFolderHistories(id) {
      const selectedGroup = folderGroups.get(id);
      for (const member of selectedGroup?.members || []) {
        if (member.id === id) continue;
        const sibling = snapshot.sessions.find(session => session.id === member.id);
        if (sibling && !histories.has(sibling.id) && !sibling.history?.loading) {
          queueMicrotask(() => { if (!destroyed && folderGroups.get(selectedSession)?.key === selectedGroup.key) previousMessages(sibling,{automatic:true}); });
        } else if (!sibling && member.savedSession && needsInitialRepositoryHistory(member)) {
          repositoryHistoryRequested.add(member.id);
          queueMicrotask(() => { if (!destroyed && folderGroups.get(selectedSession)?.key === selectedGroup.key) loadRepositoryHistory(member, 5); });
        }
      }
    }
    function openSession(id) {
      if (selectedSession === id) return;
      if (compactPullRequest) { compactPullRequest = false; root.classList.remove('engi-pr-mode'); }
      const session = snapshot.sessions.find(session => session.id === id);
      const entry = (snapshot.repositoryEntries || []).find(entry => entry.id === id);
      if (!session && !entry) return;
      const currentGroup = folderGroups.get(selectedSession);
      if (currentGroup && currentGroup === folderGroups.get(id)) {
        const position = readingPosition(sessionNode(selectedSession));
        presentationChanged();
        closeSessionMenus();
        selectedSession = id;
        setSnapshot(snapshot);
        loadFolderHistories(id);
        restoreReadingPosition(sessionNode(id), position);
        return;
      }
      presentationChanged();
      closeSessionMenus();
      if (selectedSession) markChatRead(selectedSession);
      markChatRead(id);
      if (selectedSession && !compactChatCache(selectedSession)) {
        chatPositions.set(selectedSession, readingPosition(sessionNode(selectedSession)));
      }
      automaticHistoryPaused.delete(id);
      const restoreChat = () => {
        const position = chatPositions.get(id);
        restoreReadingPosition(sessionNode(id), position, !position || position.followsLatest);
      };
      if (!session) {
        if (!selectedSession) { listQuery = query; listScroll = list.scrollTop; }
        selectedSession = id;
        query = '';
        root.classList.add('engi-session-mode');
        expandedRepositoryEntries.add(id);
        setSnapshot(snapshot);
        loadFolderHistories(id);
        if (needsInitialRepositoryHistory(entry)) loadRepositoryHistory(entry, 1);
        restoreChat();
        return;
      }
      if(!selectedSession){listQuery=query;listScroll=list.scrollTop;}
      listReading={id,history:histories.has(id),start:recentStarts.get(id),accumulating:accumulating.has(id)};
      selectedSession=id;query='';root.classList.add('engi-session-mode');
      automaticHistoryPaused.delete(id);
      // Commit the complete chat header before history loading can return early.
      setSnapshot(snapshot);
      loadFolderHistories(id);
      const visibleCount=(session.history?.messages?.length||0)+session.conversation.slice(conversationStart(session)).length;
      if(!accumulating.has(id)&&(!histories.has(id)||(visibleCount<=1&&!session.history?.exhausted))&&!session.history?.loading)previousMessages(session,{bottom:true});
      else {seen(session);histories.add(id);setSnapshot(snapshot);}
      restoreChat();
    }
    function backToSessions() {
      if (compactPullRequest) { backToChat(); return; }
      if(!selectedSession)return;
      const id=selectedSession;
      if (splitMode) {
        sessionRail.querySelector(`[data-session="${CSS.escape(id)}"] .engi-open`)?.focus({preventScroll: true});
        return;
      }
      markChatRead(id);
      clearHistoryLoad(id);automaticHistoryPaused.add(id);
      if(listReading?.id===id){
        if(listReading.history)histories.add(id);else histories.delete(id);
        if(listReading.accumulating)accumulating.add(id);else accumulating.delete(id);
        if(listReading.start===undefined)recentStarts.delete(id);else recentStarts.set(id,listReading.start);
      }
      listReading=null;document.activeElement?.blur();
      compactChatCache(id);
      selectedSession=null;query=listQuery;root.classList.remove('engi-session-mode');
      presentationChanged();
      setSnapshot(snapshot);
      list.scrollTop = listScroll;
      layoutBackdrop(product);
      requestAnimationFrame(()=>{Array.from(groups.children).find(node=>node.dataset.session===id)?.querySelector('.engi-open')?.focus({preventScroll:true});});
    }
    let observedChats = null, observationScheduled = false, observerVisible = true;
    function reportObservedChats() {
      if (!options.observeChats || observationScheduled || destroyed) return;
      observationScheduled = true;
      queueMicrotask(() => {
        observationScheduled = false;
        flushObservedChats();
      });
    }
    function flushObservedChats() {
      if (!options.observeChats || destroyed) return;
      const visible = observerVisible && !document.hidden && !settings.active();
      const candidates = [...product.querySelectorAll('.engi-list .engi-session:not([hidden])')]
        .map(node => node.dataset.session)
        .filter(id => expanded.has(id) || expandedRepositoryEntries.has(id));
      if (selectedSession) {
        const members = folderGroups.get(selectedSession)?.members.map(member => member.id) || [];
        candidates.unshift(selectedSession, ...members.filter(id => id !== selectedSession));
      }
      const sessions = visible ? [...new Set(candidates)].slice(0, 32).sort() : [];
      const selected = selectedSession;
      const signature = JSON.stringify([selected, sessions]);
      if (signature === observedChats) return;
      for (const id of historyLoads.keys()) {
        if (!sessions.includes(id)) clearHistoryLoad(id);
      }
      observedChats = signature;
      Promise.resolve(emit({type:'observe_chats',sessions,selected})).catch(() => {
        if (observedChats === signature) observedChats = null;
      });
    }
    function observerVisibilityChanged() { reportObservedChats(); }
    if (options.observeChats) {
      document.addEventListener('visibilitychange', observerVisibilityChanged);
      product.addEventListener('click', reportObservedChats);
    }
    function setSnapshot(value) {
      if (value.repositoryAction?.phase === 'opening') repositoryLaunchObserved = true;
      else if (repositoryLaunchObserved || value.repositoryAction?.error ||
        (repositoryLaunchPending && !value.repositoryEntries?.some(entry => entry.id === repositoryLaunchPending) && !value.sessions?.some(session => session.id === repositoryLaunchPending))) {
        if (repositoryLaunchObserved && repositoryLaunchPending && !value.repositoryAction?.error && !repositoryLaunchPreserveDraft) {
          discardImageDraft(repositoryLaunchPending);
          repositoryDrafts.delete(repositoryLaunchPending);
          drafts.delete(repositoryLaunchPending);
          repositoryStarting.delete(repositoryLaunchPending);
        }
        repositoryLaunchPending = null;
        repositoryLaunchObserved = false;
        repositoryLaunchPreserveDraft = false;
      }
      if (!value || !Array.isArray(value.sessions)) return;
      migrateAgentColors(value);
      observeChatMessages(value);
      const selectedSource = [...value.sessions, ...(value.repositoryEntries || [])].find(source => source.id === selectedSession);
      const selectedDirectory = (selectedSource?.fullDirectory || selectedSource?.directory || '').replace(/\/+$/, '');
      const inSelectedFolder = source => Boolean(selectedDirectory) &&
        (source.fullDirectory || source.directory || '').replace(/\/+$/, '') === selectedDirectory;
      const project = session => {
        if (session.id !== selectedSession && !inSelectedFolder(session)) session = window.EngiViews.compactChatCache(session);
        const activities = (session.activities || []).filter(activity =>
          activity.type !== 'message' || window.EngiViews.isConversationMessage(activity)).sort((a,b) => a.startedAt.localeCompare(b.startedAt) || (a.id < b.id ? -1 : a.id > b.id ? 1 : 0));
        const message = activities.findLast(a => a.type === 'message' && a.role === 'agent');
        const request = activities.find(a => a.type === 'request' && a.status === 'pending');
        const action = activities.findLast(a => a.type === 'action' && a.current);
        let conversation=activities.filter(a=>a.type==='message'&&((a.html||a.text||'').trim()));
        if (session.id !== selectedSession && !inSelectedFolder(session)) conversation = conversation.slice(-10);
        const status = session.status === 'finished'
          ? 'idle' : session.status;
        return {...session, sending:Boolean(session.sending || repositoryLaunchPending === session.id || (value.repositoryAction?.phase === 'opening' && selectedSession === session.id)), status, activities, conversation, html:message?.html || (message?.text ? `<p>${esc(message.text)}</p>` : ''), request:request?.request || null, progress:action?.text || null};
      };
      snapshot = {...value,sessions:value.sessions.map(project), repositoryEntries:(value.repositoryEntries || []).map(entry =>
        entry.id === selectedSession || inSelectedFolder(entry) ? entry : window.EngiViews.compactChatCache(entry))};
      folderGroups = window.EngiViews.groupFolderSessions(
        [...snapshot.sessions, ...(snapshot.repositoryEntries || [])], selectedSession, folderChoices, folderAgentNumbers, snapshot.agentNames || {});
      if (newConversationId && snapshot.sessions.some(session => session.id === newConversationId)) {
        const id = newConversationId; newConversationId = null;
        queueMicrotask(() => { if (!destroyed) openSession(id); });
      }
      if(selectedSession&&!snapshot.sessions.some(session=>session.id===selectedSession)&&
        !(snapshot.repositoryEntries || []).some(entry => entry.id === selectedSession)){
        selectedSession=null;query=listQuery;compactPullRequest=false;root.classList.remove('engi-session-mode','engi-pr-mode');
        requestAnimationFrame(()=>list.scrollTop=listScroll);
      }
      const update=product.querySelector('.engi-update-link');
      const release=value.versions?.available;
      const releaseUrl=typeof release?.url==='string'&&/^https:\/\/github\.com\/(?:melsomino|engi-air)\/engi-airplane\/releases\/tag\/[^/?#]+$/.test(release.url);
      const currentVersion=product.querySelector('.engi-version');
      currentVersion.hidden=false;
      text(currentVersion, snapshot.versions?.current || snapshot.version || '');
      update.hidden=!releaseUrl;
      text(update, '');
      if (releaseUrl) {
        const label = `Update available: ${release.version}. Open release on GitHub`;
        update.href = release.url;
        update.title = label;
        update.setAttribute('aria-label', label);
        currentVersion.title = 'Installed version';
      } else {
        const checked = !release && value.versions?.checked_at != null;
        currentVersion.title = checked ? 'Up to date' : 'Not checked yet';
        update.removeAttribute('href');
        update.removeAttribute('title');
        update.removeAttribute('aria-label');
      }
      settings.update(value);renderRepositoryOperation();
      const theme = snapshot.theme || 'dark';
      if (root.style.colorScheme !== theme) root.style.colorScheme = theme;
      if (root.dataset.theme !== theme) root.dataset.theme = theme;
      product.classList.toggle('reduce-motion',snapshot.animate === false);
      const ids = new Set(snapshot.sessions.map(session => session.id));
      const tailKeys = new Set([...snapshot.sessions, ...(snapshot.repositoryEntries || [])].map(tailKey));
      for (const key of visibleChatTails.keys()) if (!tailKeys.has(key)) visibleChatTails.delete(key);
      resumeAvailability.retain(ids);
      for (const node of groups.querySelectorAll('.engi-session')) if (!ids.has(node.dataset.session)) { initializedSessions.delete(node.dataset.session); expanded.delete(node.dataset.session); drafts.delete(node.dataset.session); clearHistoryLoad(node.dataset.session); automaticHistoryPaused.delete(node.dataset.session); historyFailures.delete(node.dataset.session); recentStarts.delete(node.dataset.session); accumulating.delete(node.dataset.session); histories.delete(node.dataset.session); acknowledgedCompletions.delete(node.dataset.session); historyInitialized.delete(node.dataset.session); node.remove(); }
      const nodes=new Map([...groups.querySelectorAll('.engi-session')].map(node=>[node.dataset.session,node]));
      const previousSessions = new Map(viewModel.sessions.map(session => [session._key, session]));
      const nextSessions = [];
      const counts = snapshot.sessions.reduce((counts, session) => {
        const state = session.request || session.status === 'request' ? 'waiting' : session.status;
        counts[state] = (counts[state] || 0) + 1;
        return counts;
      }, {});
      let cursor = groups.firstElementChild;
      for (const session of [...snapshot.sessions].sort((a, b) =>
        window.EngiViews.sessionPin(snapshot, a).pinOrder - window.EngiViews.sessionPin(snapshot, b).pinOrder)) {
        if (session.expanded && !initializedSessions.has(session.id)) expanded.add(session.id);
        if (session.request && !historySignatures.has(session.id + ':' + session.request.context)) { expanded.add(session.id); historySignatures.set(session.id + ':' + session.request.context,true); }
        if(!historyInitialized.has(session.id)){
          historyInitialized.add(session.id);
          if(session.history?.show||session.history?.messages?.length||session.history?.loading||session.history?.exhausted||session.history?.error){
            histories.add(session.id);
            if(session.conversation.length)recentStarts.set(session.id,session.conversation[0].id);
          }
        }
        let node=nodes.get(session.id);
        const load = observeHistoryLoad(session.id, session.history);
        const position=selectedSession===session.id?readingPosition(node):null;
        const history = {
          ...session.history,
          loading: session.history?.loading || Boolean(load && !load.finished),
        };
        const model = window.EngiViews.sessionModel(session, {
          ...window.EngiViews.sessionPin(snapshot, session),
          resumeReady: resumeAvailability.update(session, selectedSession === session.id),
          native: options.native === true,
          splitMode,
          selected: selectedSession === session.id,
          expanded: expanded.has(session.id),
          history,
          retainedTail: visibleChatTails.get(tailKey(session)),
          historyVisible: histories.has(session.id),
          fileHistoryVisible: histories.has(session.id) && !accumulating.has(session.id) && conversationStart(session) === 0,
          conversationStart: conversationStart(session),
          draft: drafts.get(session.id) || '',
          images: imageModels(session.id),
          imageError: imageErrors.get(session.id),
          inputHistoryError: inputHistoryErrors.get(session.id),
          composerFocused: node?.querySelector('.engi-compose-input') === document.activeElement,
          filter: query,
          preview: options.preview === true,
          historyError: history.error || (historyFailures.has(session.id)
            ? 'Could not load earlier messages.' : null),
          chatSettingsOpen: contexts.has('chat-settings:' + session.id),
          counts,
          contexts: [...contexts],
        });
        if (selectedSession === session.id) {
          const key = tailKey(session);
          visibleChatTails.set(key, window.EngiViews.rememberVisibleTail(model.messages.items, visibleChatTails.get(key), session.conversation));
        }
        decorateFolderModel(model);
        consolidateFolderChat(model);
        model.runCounts = runCounts(session.id);
        const saved = preserve(node);
        if (!node) node = document.createElement('article');
        updateSessionView(node, model, previousSessions.get(session.id) || null);
        placeNode(groups, node, cursor);
        cursor = node.nextElementSibling;
        restore(node, saved);
        nextSessions.push(model);
        initializedSessions.add(session.id);
        if(selectedSession===session.id) {
          const previous = previousSessions.get(session.id);
          const oldLatest = previous?.messages.items.at(-1);
          const newLatest = model.messages.items.at(-1);
          const latestChanged = oldLatest && newLatest &&
            (oldLatest.id !== newLatest.id || oldLatest.html !== newLatest.html);
          const newRequest = !compactPullRequest && model.approval &&
            (!previous?.approval || model.approval.request.context !== previous.approval.request.context);
          restoreReadingPosition(node, position, load?.bottom || newRequest || (position?.followsLatest && latestChanged));
        }
        if(load?.finished)clearHistoryLoad(session.id);
      }
      viewModel = {...viewModel, sessions: nextSessions};
      renderUsageResets(false);
      const note=product.querySelector('.engi-list > .engi-status-note');text(note,snapshot.error || '');note.hidden=!snapshot.error;
      product.querySelectorAll('.engi-question-form').forEach(updateFormValidity);
      applyFilter(false); scheduleLayout();
      if (snapshot.focusSession && !settings.active()) reveal(snapshot.focusSession,true);
      scheduleInitialRenderCompletion();
      reportObservedChats();
      if (splitMode && !selectedSession) {
        const first = snapshot.sessions[0] || snapshot.repositoryEntries?.[0];
        if (first) openSession(first.id);
      }
    }
    function highlight(element,title) {
      const key=JSON.stringify([title,query]);if(titleHighlights.get(element)===key)return;titleHighlights.set(element,key);
      let folded='', position=0; const offsets=[], ranges=[];
      for (const character of title) { const lower=character.toLowerCase(); for(let i=0;i<lower.length;i++) offsets.push([position,position+character.length]);folded+=lower;position+=character.length; }
      for(const word of words()) for(let at=folded.indexOf(word);at!==-1;at=folded.indexOf(word,at+1)) ranges.push([offsets[at][0],offsets[at+word.length-1][1]]);
      ranges.sort((a,b)=>a[0]-b[0]||a[1]-b[1]);const merged=[];
      for(const range of ranges) {const last=merged.at(-1);if(last&&range[0]<=last[1])last[1]=Math.max(last[1],range[1]);else merged.push([...range]);}
      const fragment=document.createDocumentFragment();position=0;
      for(const [start,end] of merged) {fragment.append(document.createTextNode(title.slice(position,start)));const mark=document.createElement('mark');mark.textContent=title.slice(start,end);fragment.append(mark);position=end;}
      fragment.append(document.createTextNode(title.slice(position)));element.replaceChildren(fragment);
    }
    function keyboardFocus(element) {
      if(!element)return; element.setAttribute('data-initial-keyboard-focus','');
      element.addEventListener('blur',()=>element.removeAttribute('data-initial-keyboard-focus'),{once:true});
      element.focus({preventScroll:true,focusVisible:true});
    }
    function loadRepositoryHistory(entry, count, {retry = false} = {}) {
      const history = entry.history;
      if (historyLoads.has(entry.id) || history?.loading ||
          (!retry && history?.exhausted && (count !== 1 || history.messages?.length))) return;
      repositoryHistoryRequested.add(entry.id);
      repositoryHistoryErrors.delete(entry.id);
      const load = {page: historyPage(entry), bottom: count === 1, finished: false,
        initialError: history?.error, errorCleared: !history?.error, timer: null};
      const failed = error => {
        if (historyLoads.get(entry.id) !== load) return;
        clearHistoryLoad(entry.id);
        repositoryHistoryErrors.set(entry.id, error?.message || 'Could not load saved messages. Try again.');
        setSnapshot(snapshot);
        scheduleLayout();
      };
      load.timer = setTimeout(failed, 15000);
      historyLoads.set(entry.id, load);
      setSnapshot(snapshot);
      flushObservedChats();
      Promise.resolve(emit({type:'history',session:entry.id,count})).then(accepted => {
        if (accepted === false) failed();
      }, failed);
    }
    function repositorySession(entry) {
      const pr=entry.pullRequests?.[0],local=entry.worktree?.local;
      return {id:entry.id,title:entry.title,canRename:Boolean(entry.savedSession),status:'idle',activities:[],conversation:[],
        directory:entry.directoryLabel||entry.directory,fullDirectory:entry.directory,branch:entry.branch,
        history:entry.history,pullRequest:{pull_request:{number:pr?.number||0,title:pr?.title||'',url:pr?.url||'',base:pr?.base,state:pr?.state,draft:pr?.draft,ci:pr?.ci,review:pr?.details?.review,new_comments:pr?.details?.newComments===true,
          local_changes:local?.dirty===true,local_diff:local?{ahead:local.ahead,added:local.added,removed:local.removed}:null}},authoritative:false};
    }
    function renderRepositoryEntries() {
      viewModel.sessions = viewModel.sessions.map(previous => {
        const model = {...previous, runCounts: runCounts(previous.id), agents:window.EngiViews.agentRequestRows(
          previous.agents || [], [...viewModel.sessions, ...viewModel.repositoryEntries], selectedSession)};
        const node = sessionNode(model.id);
        if (node) updateSessionView(node, model, previous);
        return model;
      });
      const entries=(snapshot.repositoryEntries||[]).filter(entry => entry.id === selectedSession || matchesFolder(entry.id));
      repositoryRows.hidden = !entries.length || Boolean(selectedSession &&
        !entries.some(entry => entry.id === selectedSession));
      for(const entry of entries) {
        const source=entry.savedSession?.id;
        if(repositorySources.has(entry.id)&&repositorySources.get(entry.id)!==source){clearHistoryLoad(entry.id);repositoryHistoryRequested.delete(entry.id);repositoryHistoryMode.delete(entry.id);repositoryMessageStarts.delete(entry.id);}
        repositorySources.set(entry.id,source);
        observeHistoryLoad(entry.id, entry.history);
        if((expandedRepositoryEntries.has(entry.id) || selectedSession === entry.id) && needsInitialRepositoryHistory(entry)) {
          repositoryHistoryRequested.add(entry.id);queueMicrotask(()=>loadRepositoryHistory(entry,1));
        }
      }
      const models = entries.map(entry => window.EngiViews.repositoryModel(entry, {
        ...window.EngiViews.sessionPin(snapshot, entry),
        native: options.native === true,
        session: repositorySession(entry),
        history: {...entry.history, loading: entry.history?.loading || Boolean(historyLoads.get(entry.id) && !historyLoads.get(entry.id).finished)},
        opening: snapshot.repositoryAction?.phase === 'opening' || repositoryLaunchPending === entry.id,
        starting: repositoryStarting.has(entry.id),
        draft: repositoryDrafts.get(entry.id) || '',
        images: imageModels(entry.id),
        imageError: imageErrors.get(entry.id),
        inputHistoryError: inputHistoryErrors.get(entry.id),
        retainedTail: visibleChatTails.get(tailKey(entry)),
        historyVisible: repositoryHistoryMode.has(entry.id),
        messageStart: repositoryMessageStarts.get(entry.id),
        hideEarlierMessages: repositoryMessageStarts.has(entry.id),
        historyError: repositoryHistoryErrors.get(entry.id) || null,
        expanded: expandedRepositoryEntries.has(entry.id) || selectedSession === entry.id,
        selected: selectedSession === entry.id,
      }));
      models.sort((a, b) => a.pinOrder - b.pinOrder);
      for (const model of models) {
        decorateFolderModel(model);
        consolidateFolderChat(model);
        model.agents = window.EngiViews.agentRequestRows(model.agents, [...viewModel.sessions, ...models], selectedSession);
        model.runCounts = runCounts(model.id);
        if (model.id === selectedSession) {
          const entry = entries.find(entry => entry.id === model.id);
          const key = tailKey(entry);
          visibleChatTails.set(key, window.EngiViews.rememberVisibleTail(model.messages.items, visibleChatTails.get(key)));
        }
      }
      const reading = entries.some(entry => entry.id === selectedSession)
        ? readingPosition(sessionNode(selectedSession)) : null;
      const load = historyLoads.get(selectedSession);
      window.EngiViews.core.updateList(repositoryRows, models, viewModel.repositoryEntries, updateSessionView, 'article');
      if (reading) restoreReadingPosition(sessionNode(selectedSession), reading, load?.bottom);
      for (const entry of entries) if (historyLoads.get(entry.id)?.finished) clearHistoryLoad(entry.id);
      viewModel = {...viewModel, repositoryEntries: models};
      for (const node of repositoryRows.children) {
        node.hidden = selectedSession ? node.dataset.session !== selectedSession :
          !isFolderRepresentative(node.dataset.session) || !matchesFolder(node.dataset.session);
      }
      renderSessionRail();
      product.querySelectorAll('.engi-question-form').forEach(updateFormValidity);
      ensureScriptPolling();
      if (splitMode || compactPullRequest) {
        const cachedScripts = scriptListings.get(selectedSession);
        const model = window.EngiViews.rightPanelModel(snapshot, selectedSession, {
          tab: rightPanelTab,
          agents: folderAgentModels(selectedSession),
          scripts: cachedScripts?.source === scriptSource() ? cachedScripts : undefined,
        });
        model.scripts = {...model.scripts, files: model.scripts.files.map(file => ({
          ...file, session: selectedSession,
          launchOrigin: scriptLaunchStates.get(launchKey(file.path))?.origin || 'list',
          launchForm: scriptLaunchStates.get(launchKey(file.path))?.open
            ? window.EngiViews.scriptLaunchModel(file, scriptLaunchStates.get(launchKey(file.path))) : null,
        }))};
        model.scripts.recent = recentLaunches.get(recentDirectory(scriptSource())) || [];
        const runTab = model.tabs.find(tab => tab._key === 'scripts');
        if (runTab) runTab.runCounts = runCounts(selectedSession);
        model.scripts.terminals = [...runsForSession(selectedSession).values()].map(run => ({
          ...(model.scripts.files.find(file => file.path === run.path) || {path: run.path, kind: run.path.endsWith('.py') ? 'python' : 'shell'}),
          session: selectedSession, run,
        }));
        if (model.tabs.some(tab => tab._key === 'scripts' && tab.selected)) queueMicrotask(() => {
          requestScripts();
          ensureScriptPolling();
        });
        for (const item of model.items) {
          const failure = detailFailures.get(item.pullRequest.pullRequest.pull_request.url);
          if (failure) { item.detailsError = failure; item.detailsLoading = false; }
        }
        updateRightPanel(rightPanel, model, currentRightPanelModel);
        currentRightPanelModel = model;
        if (pendingCommentsUrl && !model.items.some(item => item.pullRequest.pullRequest.pull_request.url === pendingCommentsUrl)) {
          pendingCommentsUrl = null;
        }
        scrollPullRequestComments();
        const selection = model.items.length ? `${selectedSession}:${model.items[0]._key}` : null;
        if (selection !== detailsSelection) {
          detailsSelection = selection;
          if (selection) queueMicrotask(() => {
            if (!destroyed && (splitMode || compactPullRequest) && detailsSelection === selection) {
              requestPullRequestDetails(false);
            }
          });
        }
      } else {
        detailsSelection = null;
      }
      return entries.filter(matchesRepositoryEntry).length;
    }
    function renderSessionRail() {
      sessionRail.hidden = !splitMode;
      if (!splitMode) return;
      // Requests stay in the selected chat; other sessions expose them in the rail.
      const allModels = [...viewModel.sessions, ...viewModel.repositoryEntries];
      const folderOrder = new Map();
      for (const [index, model] of allModels.entries()) {
        const key = folderGroups.get(model.id)?.key || model._key;
        if (!folderOrder.has(key)) folderOrder.set(key, index);
      }
      const summaries = allModels.filter(model => isFolderRepresentative(model.id)).map(model => decorateFolderModel({...model, selected:false})).sort((a, b) =>
        a.pinOrder - b.pinOrder || folderOrder.get(folderGroups.get(a.id)?.key || a._key) - folderOrder.get(folderGroups.get(b.id)?.key || b._key)).map(model => ({
        _key: folderGroups.get(model.id)?.key || model._key, id: model.id, title: model.title, filter: query, agents:window.EngiViews.agentRequestRows(model.agents, [...viewModel.sessions, ...viewModel.repositoryEntries], selectedSession),
        pinned: model.pinned, pinOrder: model.pinOrder,
        status: folderGroups.get(model.id)?.status || model.status, stopError: model.stopError, expanded: true, selected: false,
        repository: model.repository || null, metadata: model.metadata,
        pullRequest: model.pullRequest, hasDraft: model.hasDraft, runCounts: runCounts(model.id), unreadCount: (folderGroups.get(model.id)?.members || [{id:model.id}]).reduce((total, member) => total + chatUnreadCount(member.id), 0), actions: null, overview: null, rules: null,
        approval: model.id === selectedSession ? null : model.approval,
      }));
      window.EngiViews.core.updateList(sessionRail, summaries, railModels, updateSessionSummary, 'article');
      railModels = summaries;
      sessionRail.querySelectorAll('.engi-question-form').forEach(updateFormValidity);
      for (const article of sessionRail.children) {
        article.hidden = !matchesFolder(article.dataset.session);
        const current = folderGroups.get(article.dataset.session)?.members.some(member => member.id === selectedSession) || article.dataset.session === selectedSession;
        article.classList.toggle('is-current', current);
        const title = article.querySelector('.engi-open');
        if (current) title.setAttribute('aria-current', 'true');
        else title.removeAttribute('aria-current');
      }
    }
    function repositoryOpenPreview(request) {
      const entry=(snapshot.repositoryEntries||[]).find(row=>row.id===request.candidate);
      if(request.target==='monitor')return 'Preview only: Codex would '+(entry?.savedSession?'resume the saved conversation':'start a new conversation')+' in Engi, without opening Terminal.';
      if(request.target!=='terminal')return 'Preview only: the selected folder would open in VS Code.';
      return 'Preview only: Terminal would run '+(entry?.savedSession?'codex resume '+entry.savedSession.id:'codex')+' in '+(entry?.directory||'the selected folder')+'.';
    }
    function requestRepository(request) {
      if(options.preview){
        if(request.action==='cancel')previewRepositoryOperation=null;
        else if(request.action==='confirm')previewRepositoryOperation={phase:'done',message:'Preview only: no files or Git data were changed.'};
        else if(request.action==='ready_pull_request')previewRepositoryOperation={phase:'ready',operationId:request.id};
        else if(request.action==='rename')previewRepositoryOperation={phase:'renamed',operationId:request.id};
        else if(request.action==='resume_session')previewRepositoryOperation={phase:'done',message:'Preview only: resume this conversation.'};
        else if(request.action==='open_session')previewRepositoryOperation={phase:'done',message:request.target==='terminal'?'Preview only: resume this conversation in Terminal.':'Preview only: open this workspace in VS Code.'};
        else if(request.action==='start')previewRepositoryOperation={phase:'done',message:'Preview only: the first message would start a Codex conversation in Engi.'};
        else if(request.action==='open'||request.action==='refresh')previewRepositoryOperation={phase:'done',message:request.action==='open'?repositoryOpenPreview(request):'Preview only: repository data refreshed.'};
        else if(request.action==='plan'){
          const entry=(snapshot.repositoryEntries||[]).find(row=>row.id===request.candidate);if(!entry)return;
          const choices=request.operation==='delete'?[{id:'worktree',title:'Remove worktree only',destructive:true},{id:'branch',title:'Remove worktree and local branch',destructive:true}]:request.operation==='discard'?[{id:'keep_new',title:'Discard changes; keep new files',destructive:true},{id:'delete_new',title:'Discard changes and listed new files',destructive:true}]:[{id:request.operation,title:request.operation==='commit'?'Commit reviewed changes':'Create worktree',destructive:false}];
          previewRepositoryOperation={phase:'preview',plan:{id:'preview-'+request.candidate+'-'+request.operation,candidate:entry.id,operation:request.operation,title:request.operation==='create'?'Create or restore worktree':request.operation==='delete'?'Remove worktree':request.operation==='commit'?'Commit changes':'Discard uncommitted changes',path:entry.directory||entry.repository+'--'+entry.branch,branch:entry.branch,head:'preview',files:request.operation==='commit'||request.operation==='discard'?[{path:'src/main.rs',status:' M'}]:[],choices,messageRequired:request.operation==='commit'}};
        }
        renderRepositoryOperation();return;
      }
      return emit({type:'repository-action',request});
    }
    function renderRepositoryOperation() {
      const status=options.preview?previewRepositoryOperation:snapshot.repositoryAction;
      if (readyTarget) {
        const current = readyTarget.pending && status?.operationId === readyTarget.operation;
        if (current && status?.phase === 'ready') {
          readyTarget = null;
          repositoryDialog.close();
          return;
        }
        if (current && status?.phase === 'done' && status.error) {
          readyTarget.pending = false;
          readyTarget.error = status.error;
        }
        const busy = readyTarget.pending;
        patchHTML(repositoryDialog, `
          <h2 id="engi-repository-operation-title">Mark pull request ready for review?</h2>
          <p>${esc(readyTarget.url)}</p>
          <p>This removes Draft status and makes the pull request ready for review.</p>
          ${readyTarget.error ? `<p role="alert">${esc(readyTarget.error)}</p>` : ''}
          <div class="engi-repository-confirm-choices">
            <button type="button" class="engi-action" data-ready-confirm ${busy ? 'disabled' : ''}>${busy ? 'Updating…' : 'Ready for review'}</button>
            <button type="button" class="engi-action" data-ready-cancel ${busy ? 'disabled' : ''}>Cancel</button>
          </div>
        `);
        if (!repositoryDialog.open) {
          repositoryDialog.showModal();
          repositoryDialog.querySelector('[data-ready-cancel]').focus();
        }
        return;
      }
      if (renameTarget) {
        const current = renameTarget.pending && status?.operationId === renameTarget.operation;
        if (current && status?.phase === 'renamed') {
          renameTarget = null;
          repositoryDialog.close();
          return;
        }
        if (current && status?.phase === 'done' && status.error) {
          renameTarget.pending = false;
          renameTarget.error = status.error;
        }
        const busy = renameTarget.pending;
        patchHTML(repositoryDialog, `
          <h2 id="engi-repository-operation-title">Rename conversation</h2>
          <form data-rename-form>
            <input type="text" data-rename-name data-focus="rename-name" aria-label="Conversation name"
              value="${esc(renameTarget.name)}" required ${busy ? 'disabled' : ''} autocomplete="off">
            ${renameTarget.error ? `<p role="alert">${esc(renameTarget.error)}</p>` : ''}
            <div class="engi-repository-confirm-choices">
              <button type="submit" class="engi-action" data-rename-save ${busy || !renameTarget.name.trim() ? 'disabled' : ''}>${busy ? 'Saving…' : 'Save'}</button>
              <button type="button" class="engi-action" data-rename-cancel ${busy ? 'disabled' : ''}>Cancel</button>
            </div>
          </form>
        `);
        if (!repositoryDialog.open) {
          repositoryDialog.showModal();
          const input = repositoryDialog.querySelector('[data-rename-name]');
          input.focus();
          input.select();
        }
        return;
      }
      if (['renaming', 'renamed', 'ready'].includes(status?.phase)) {
        if (repositoryDialog.open) repositoryDialog.close();
        return;
      }
      if(!status?.phase&&!status?.error){if(repositoryDialog.open)repositoryDialog.close();return;}
      const plan=status.plan,busy=['planning','running','opening'].includes(status.phase),key=plan?.id||status.phase;
      if(repositoryDialog.dataset.plan!==key){operationMessage='';repositoryDialog.dataset.plan=key;}
      patchHTML(repositoryDialog,`<h2 id="engi-repository-operation-title">${esc(plan?.title||(status.phase==='opening'?'Opening Codex conversation':'Worktree operation'))}</h2>${busy?'<p role="status">Working…</p>':''}${plan?`<p>${esc(plan.path)}</p>${plan.branch?`<p>Branch: ${esc(plan.branch)}</p>`:''}${plan.head?`<p>HEAD: ${esc(plan.head)}</p>`:''}${plan.remoteBranch?`<p>Origin branch: ${esc(plan.remoteBranch)}</p>`:''}${plan.originHead?`<p>Origin HEAD: ${esc(plan.originHead)}</p>`:''}${(plan.warnings||[]).map(text=>`<p class="engi-repository-warning">${esc(text)}</p>`).join('')}${plan.files?.length?`<pre class="engi-repository-file-list">${plan.files.map(file=>esc(file.status+'  '+(file.oldPath?file.oldPath+' → ':'')+file.path)).join('\n')}</pre>`:''}${plan.messageRequired&&status.phase==='preview'?`<textarea data-repository-message rows="2" aria-label="Commit message" placeholder="Commit message" ${busy?'disabled':''}>${esc(operationMessage)}</textarea>`:''}${status.phase!=='preview'?'':`<div class="engi-repository-confirm-choices">${plan.choices.map(choice=>`<button type="button" class="engi-action${choice.destructive?' is-destructive':''}" data-repository-choice="${esc(choice.id)}" ${plan.messageRequired&&!operationMessage.trim()?'disabled':''}>${esc(choice.title)}</button>`).join('')}</div>`}`:''}${status.message?`<p>${esc(status.message)}</p>`:''}${status.error?`<p role="alert" class="engi-repository-warning">${esc(status.error)}</p>`:''}<button type="button" class="engi-action" data-repository-cancel ${busy?'disabled':''}>${status.phase==='done'?'Close':'Cancel'}</button>`);
      if(!repositoryDialog.open){repositoryDialog.showModal();repositoryDialog.querySelector('[data-repository-cancel]')?.focus();}
    }
    function applyFilter(moveFocus=true) {
      renderRepositoryFilter();
      let count=0;const counts={waiting:0,working:0,finished:0,idle:0,unknown:0};
      for(const article of groups.querySelectorAll('.engi-session')) {
        const session=snapshot.sessions.find(session=>session.id===article.dataset.session);
        const hidden = selectedSession ? session.id !== selectedSession : !isFolderRepresentative(session.id) || !matchesFolder(session.id);
        if (article.hidden !== hidden) article.hidden = hidden;
        highlight(article.querySelector('.engi-open-title'),window.EngiViews.sessionHeading(session));
        if (!article.hidden) count++;
        article.classList.toggle('engi-session-first', !article.hidden && count === 1);
        if(repositoryMatches(session)&&(selectedSession||!article.hidden)){const state=session.request||session.status==='request'?'waiting':session.status;counts[Object.hasOwn(counts,state)?state:'unknown']++;}
      }
      const status=product.querySelector('.engi-filter-status');text(status,query?`Filter: ${query}`:'');status.hidden=!query;
      const candidateCount=renderRepositoryEntries();
      const empty=product.querySelector('.engi-filter-empty');empty.hidden=!!count||(!selectedSession&&candidateCount>0);text(empty,snapshot.loading?'Loading sessions…':query.trim()||repositorySelection!==null?'No matching sessions':'No open sessions');
      overviewCounts = counts;
      renderHeaderMetrics();
      const chatRow = selectedSession && !splitMode
        ? sessionNode(selectedSession)?.querySelector('.engi-chat-overview') : null;
      const metricsHost = chatRow || product.querySelector('.engi-brand-status');
      if (headerMetrics.parentElement !== metricsHost) metricsHost.append(headerMetrics);
      const overview = headerMetrics.querySelector('.engi-overview');
      overview.title = [...overview.children].map(node => node.title).join(' · ') +
        (counts.unknown ? `\nStatus unavailable: ${counts.unknown}` : '');
      if(document.activeElement.closest('.engi-session[hidden]'))document.activeElement.blur();
      if(moveFocus && (!product.contains(document.activeElement)||document.activeElement===product))keyboardFocus(product.querySelector('.engi-session:not([hidden]) .engi-open')||product);
      scheduleLayout();
    }
    function reveal(id,answer=false) {
      const node=Array.from(groups.querySelectorAll('.engi-session')).find(node=>node.dataset.session===id);if(!node)return;
      if (splitMode && selectedSession !== id) openSession(id);
      query='';expanded.add(id);setSnapshot(snapshot);
      requestAnimationFrame(()=>{const target=answer?node.querySelector('.engi-action:not(:disabled), .engi-answer input:not([data-own]):not(:disabled)'):null;keyboardFocus(target||node.querySelector('.engi-open'));(target||node).scrollIntoView({block:'nearest'});});
    }
    function scheduleLayout() {
      if(layoutPending)return;layoutPending=true;
      let ran=false,timer;
      const run=()=>{if(ran)return;ran=true;clearTimeout(timer);layoutPending=false;if(!destroyed)layout();};
      // Batch visible work once per frame, with a fallback for occluded WebKit views.
      if(document.hidden)queueMicrotask(run);else {requestAnimationFrame(run);timer=setTimeout(run,50);}
    }
    const approvalSizes = new WeakMap();
    function approvalRows(rectangles) {
      const rows = [];
      for (const rect of rectangles) {
        if (!rect.width || !rect.height) continue;
        let row = rows.find(item => Math.abs(item.top - rect.top) < 1);
        if (!row) { row = {top:rect.top, left:rect.left, right:rect.right}; rows.push(row); }
        else { row.left = Math.min(row.left, rect.left); row.right = Math.max(row.right, rect.right); }
      }
      return rows;
    }
    function approvalTitleRows(title) {
      const walker = document.createTreeWalker(title, NodeFilter.SHOW_TEXT);
      const rectangles = [];
      while (walker.nextNode()) {
        const range = document.createRange(); range.selectNodeContents(walker.currentNode);
        rectangles.push(...range.getClientRects());
      }
      return approvalRows(rectangles);
    }
    function approvalTitleLines(title) {
      const walker = document.createTreeWalker(title, NodeFilter.SHOW_TEXT);
      const lines = [];
      let words = 0;
      while (walker.nextNode()) {
        const node = walker.currentNode;
        for (const match of node.data.matchAll(/\S+/gu)) {
          if (++words > 256) return null;
          const range = document.createRange();
          range.setStart(node, match.index); range.setEnd(node, match.index + match[0].length);
          for (const rect of range.getClientRects()) {
            let line = lines.find(item => Math.abs(item.top - rect.top) < 1);
            if (!line) { line = {top:rect.top, words:[]}; lines.push(line); }
            line.words.push(match[0]);
          }
        }
      }
      return lines.sort((a, b) => a.top - b.top).map(line => line.words.join(' '));
    }
    function approvalActionRows(actions) {
      if (!actions) return [];
      const controls = [...actions.children].flatMap(element =>
        getComputedStyle(element).display === 'contents' ? [...element.children] : [element]);
      return approvalRows(controls.filter(element => element.classList.contains('engi-action'))
        .flatMap(element => [...element.getClientRects()]));
    }
    function fitApprovals() {
      for (const card of product.querySelectorAll('.engi-approval')) {
        if (!card.getClientRects().length) continue;
        const title = card.querySelector(':scope > .engi-question-title');
        if (!title) continue;
        const key = JSON.stringify([card.parentElement.clientWidth, card.textContent,
          [...card.querySelectorAll('[aria-expanded]')].map(node => node.getAttribute('aria-expanded'))]);
        const previous = approvalSizes.get(card);
        if (previous?.key === key && card.style.width === previous.width) continue;
        card.style.removeProperty('width');
        // Expanded command details need their available reading width.
        if (!card.querySelector('[aria-expanded="true"]')) {
          const range = document.createRange();
          range.selectNodeContents(title);
          let contentWidth = Math.max(0, ...Array.from(range.getClientRects(), rect => rect.width));
          const actions = card.querySelector(':scope > .engi-actions');
          if (actions) {
            const bounds = [...actions.children].filter(node => node.getClientRects().length).map(node => node.getBoundingClientRect());
            if (bounds.length) contentWidth = Math.max(contentWidth, Math.max(...bounds.map(rect => rect.right)) - Math.min(...bounds.map(rect => rect.left)));
          }
          const style = getComputedStyle(card);
          const inset = ['paddingLeft', 'paddingRight', 'borderLeftWidth', 'borderRightWidth'].reduce((sum, name) => sum + parseFloat(style[name]), 0);
          card.style.width = Math.ceil(contentWidth + inset + 1) + 'px';
          // A title containing the agent name has several inline fragments.
          // Measure the resulting balanced lines together, then trim empty space
          // only when the title and action buttons keep their existing line counts.
          const titleRows = approvalTitleRows(title), actionRows = approvalActionRows(actions);
          const compact = Math.ceil(Math.max(0, ...[...titleRows, ...actionRows].map(row => row.right - row.left)) + inset + 1);
          const fitted = card.style.width;
          if (compact < card.getBoundingClientRect().width - 1) {
            const lines = approvalTitleLines(title);
            if (lines) {
              card.style.width = compact + 'px';
              if (!window.EngiViews.core.equal(approvalTitleLines(title), lines) || approvalActionRows(actions).length !== actionRows.length) card.style.width = fitted;
            }
          }
        }
        approvalSizes.set(card, {key, width: card.style.width});
      }
    }
    function clipChatAtComposer(body) {
      const composer = body.closest('.engi-session').querySelector('.engi-composer');
      if (!composer?.getClientRects().length) {
        body.style.removeProperty('clip-path');
        chatClips.delete(body);
        return;
      }
      const viewport = body.getBoundingClientRect();
      const panel = composer.getBoundingClientRect();
      const rounded = value => Math.round(value * 100) / 100;
      const fadeBottom = rounded(Math.max(0, viewport.bottom - (panel.top + panel.height / 2))) + 'px';
      if (body.style.getPropertyValue('--engi-composer-fade-bottom') !== fadeBottom) {
        body.style.setProperty('--engi-composer-fade-bottom', fadeBottom);
      }
      const width = rounded(viewport.width);
      const left = rounded(Math.max(0, panel.left - viewport.left));
      const right = rounded(Math.min(width, panel.right - viewport.left));
      const bottom = rounded(Math.min(viewport.height, panel.bottom - viewport.top));
      const radius = rounded(Math.min(parseFloat(getComputedStyle(composer).borderBottomLeftRadius) || 0,
        panel.height / 2, (right - left) / 2));
      const geometry = [width, left, right, bottom, radius].join(':');
      if (chatClips.get(body) === geometry) return;
      // The scroll surface ends along the panel's lower rounded contour.
      // Its corner gaps and the space below it cannot expose scrolling text.
      const shoulder = rounded(bottom - radius);
      const path = `M0 0 H${width} V${shoulder} H${right} ` +
        `A${radius} ${radius} 0 0 1 ${rounded(right - radius)} ${bottom} ` +
        `H${rounded(left + radius)} A${radius} ${radius} 0 0 1 ${left} ${shoulder} H0 Z`;
      body.style.clipPath = `path('${path}')`;
      chatClips.set(body, geometry);
    }
    function layoutBackdrop(scene, panel = false) {
      const backdrop = scene.querySelector('.engi-backdrop');
      const sceneList = scene.querySelector('.engi-list');
      const brandHeight = scene.querySelector('.engi-brand').offsetHeight;
      const overlap = Math.max(0, -parseFloat(getComputedStyle(sceneList).marginTop) || 0);
      const height = panel ? scene.querySelector('.engi-menu').clientHeight
        : sceneList.scrollHeight + brandHeight - overlap;
      const offset = panel ? 0 : -sceneList.scrollTop;
      const setStyle = (element, name, value) => {
        if (element.style.getPropertyValue(name) !== value) element.style.setProperty(name, value);
      };
      setStyle(scene, '--engi-sticky-header-height', `${brandHeight}px`);
      setStyle(scene, '--engi-footer-height', `${scene.querySelector('.engi-footer').offsetHeight}px`);
      setStyle(backdrop, 'height', `${height}px`);
      setStyle(backdrop, 'transform', `translate3d(0px, ${offset}px, 0px)`);
      const mesh = backdrop.querySelector('.engi-mesh');
      if (mesh) {
        const logical = height * 460 / Math.max(backdrop.clientWidth, 1);
        const viewBox = `0 0 460 ${logical}`;
        if (mesh.getAttribute('viewBox') !== viewBox) mesh.setAttribute('viewBox', viewBox);
        const rect = mesh.querySelector(':scope > rect');
        if (rect.getAttribute('height') !== String(logical)) rect.setAttribute('height', String(logical));
        const tiles = mesh.querySelector('.engi-mesh-tiles');
        const count = Math.max(1, Math.ceil(logical / 1000));
        if (tiles.children.length !== count) tiles.replaceChildren(...Array.from({length:count}, (_, index) => {
          const use = document.createElementNS('http://www.w3.org/2000/svg', 'use');
          use.setAttribute('href', '#engi-mesh-art-0');
          use.setAttribute('transform', index % 2 ? `translate(460 ${index * 1000}) scale(-1 1)` : `translate(0 ${index * 1000})`);
          return use;
        }));
      }
      return height;
    }
    function layout() {
      const chatBody = selectedSession ? sessionNode(selectedSession)?.querySelector('.engi-session-body') : null;
      const followsLatest = chatBody && chatFollowsBottom(chatBody);
      if (chatBody !== observedChatBody) {
        if (observedChatBody) {
          observedChatBody.style.removeProperty('clip-path');
          chatClips.delete(observedChatBody);
        }
        chatResize.disconnect();
        observedChatBody = chatBody;
        if (chatBody) {
          for (const node of [chatBody, chatBody.querySelector('.engi-messages'), sessionNode(selectedSession).querySelector('.engi-row'), sessionNode(selectedSession).querySelector('.engi-session-context'), sessionNode(selectedSession).querySelector('.engi-session-footer')]) {
            if (node) chatResize.observe(node);
          }
        }
      }
      // Tool headers can resize after asynchronous PR details arrive, in
      // compact mode as well as split. Measure before either layout path exits.
      const headers = new Set(rightPanel.querySelectorAll('.engi-right-panel-heading,.engi-pull-request-panel-heading'));
      for (const header of observedToolHeaders) if (!headers.has(header)) toolsResize.unobserve(header);
      for (const header of headers) if (!observedToolHeaders.has(header)) toolsResize.observe(header);
      observedToolHeaders = headers;
      const setGeometry = (node, name, value) => {
        if (node.style.getPropertyValue(name) !== value) node.style.setProperty(name, value);
      };
      const tabs = rightPanel.querySelector('.engi-right-panel-heading');
      const tools = rightPanel.querySelector('.engi-right-panel-view:not([hidden]) > .engi-pull-request-panel-heading');
      setGeometry(rightPanel, '--engi-tools-tabs-height', (tabs?.offsetHeight || 0) + 'px');
      setGeometry(rightPanel, '--engi-tools-header-height', ((tabs?.offsetHeight || 0) + (tools?.offsetHeight || 0)) + 'px');
      setGeometry(product, '--engi-session-controls-height', product.querySelector('.engi-session-controls').offsetHeight + 'px');
      if (settings.active()) {
        const screen=product.querySelector('.engi-settings-screen'),backdrop=product.querySelector('.engi-backdrop');
        backdrop.style.height=Math.max(screen.scrollHeight,screen.clientHeight)+'px';
        backdrop.style.transform='translate3d(0,0,0)';
        emit({type:'size',height:screen.scrollHeight,ready:true});return;
      }
      if (compactPullRequest && !splitMode) {
        layoutBackdrop(product, true);
        emit({type:'size', height:splitMenu.getBoundingClientRect().height, ready:snapshot.loading!==true});
        return;
      }
      fitApprovals();
      // Read geometry first. Apply only changed values after the whole pass,
      // so one session's style writes cannot force layout for the next one.
      const writes = [];
      const setStyle = (node, name, value) => {
        if (node.style.getPropertyValue(name) !== value) writes.push(() => node.style.setProperty(name, value));
      };
      setStyle(product, '--engi-sticky-header-height', product.querySelector('.engi-brand').offsetHeight+'px');
      // Settle editors before measuring their footers, so the first frame uses
      // the same message viewport as the swipe preview.
      for(const input of product.querySelectorAll('.engi-compose-input')) {if(input.getClientRects().length)resizeComposer(input);}
      for(const article of product.querySelectorAll('.engi-session:not([hidden]):not(.engi-session-summary),.engi-repository-entry:not([hidden])')) {
        if(!article.getClientRects().length)continue;
        const row=article.querySelector('.engi-row'), title=row.querySelector('.engi-open'), box=row.getBoundingClientRect();
        setStyle(row, '--engi-title-highlight-width',Math.max(0,title.getBoundingClientRect().right-box.left-29+12)+'px');
        setStyle(article, '--engi-header-height',box.height+'px');
        const contextHeight = article.querySelector('.engi-session-context')?.getBoundingClientRect().height || 0;
        setStyle(article, '--engi-chat-header-height', (box.height + contextHeight) + 'px');
        const footerHeight=selectedSession===article.dataset.session&&article.querySelector('.engi-composer')?article.querySelector('.engi-session-footer').getBoundingClientRect().height:0;
        setStyle(article, '--engi-session-footer-height',footerHeight+'px');
      }
      // Apply geometry before choosing the final scroll offset.
      for (const write of writes.splice(0)) write();
      if (chatBody) clipChatAtComposer(chatBody);
      if (followsLatest) scrollChatToBottom(chatBody);
      else if (chatBody) rememberChatScroll(chatBody, false);
      if (chatBody) {
        const shortcut = sessionNode(selectedSession).querySelector('.engi-scroll-latest');
        const distanceToLatest = chatBody.scrollHeight - chatBody.clientHeight - chatBody.scrollTop;
        const hidden = distanceToLatest <= chatBody.clientHeight * 0.25;
        if (shortcut && shortcut.hidden !== hidden) shortcut.hidden = hidden;
      }
      for(const button of product.querySelectorAll('.engi-command-expand')) button.hidden=false;
      const height = layoutBackdrop(product);
      for (const write of writes) write();
      const natural=Math.min(1200,Math.ceil(height));
      emit({type:'size',height:natural,ready:snapshot.loading!==true});
      if (chatBody) fillChatViewport(chatBody);
    }
    function resizeComposer(input) {
      const width=input.getBoundingClientRect().width;
      let style=getComputedStyle(input);
      const sizeKey=()=>JSON.stringify([width,input.value,style.font,style.lineHeight,style.padding,style.borderWidth,style.boxSizing,style.letterSpacing,style.wordSpacing]);
      let key=sizeKey();const cached=composerSizes.get(input);if(cached?.key===key)return false;
      {
        const form=input.closest('.engi-composer');
        let inline=false;
        if(input.value.trim()&&!/[\r\n]/.test(input.value)){
          const text=document.createElement('span');text.textContent=input.value;
          Object.assign(text.style,{position:'absolute',visibility:'hidden',pointerEvents:'none',whiteSpace:'pre',font:style.font,letterSpacing:style.letterSpacing,wordSpacing:style.wordSpacing});
          const reserve = Number(getComputedStyle(form).getPropertyValue('--engi-compose-inline-reserve')) || 58;
          form.append(text);inline=text.getBoundingClientRect().width<=width-reserve;text.remove();
        }
        // Reserve a send row only after measuring the text. A new draft is
        // otherwise briefly styled as multiline before this layout pass.
        form.classList.toggle('is-inline', inline);
        form.classList.toggle('is-multiline', Boolean(input.value.trim()) && !inline);
        style=getComputedStyle(input);key=sizeKey();
      }
      // Measure off-flow: collapsing the live field even momentarily can move the
      // scroll anchor or clamp scrollTop during the disclosure's ResizeObserver ticks.
      const measure=input.cloneNode(false);measure.removeAttribute('id');measure.removeAttribute('data-focus');
      measure.setAttribute('aria-hidden','true');measure.tabIndex=-1;measure.value=input.value;
      Object.assign(measure.style,{position:'absolute',visibility:'hidden',pointerEvents:'none',height:'0px',minHeight:'0px',width:width+'px',flex:'none'});
      input.parentElement.append(measure);
      const height=Math.max(32,measure.scrollHeight);measure.remove();
      const changed=input.style.height!==height+'px';if(changed)input.style.height=height+'px';
      composerSizes.set(input,{key});return changed;
    }
    let observedChatBody = null;
    const chatResize = new ResizeObserver(scheduleLayout);
    let observedToolHeaders = new Set();
    const toolsResize = new ResizeObserver(scheduleLayout);
    const resize=new ResizeObserver(scheduleLayout);resize.observe(list);resize.observe(product.querySelector('.engi-footer'));resize.observe(groups);
    list.addEventListener('scroll',()=>{product.querySelector('.engi-backdrop').style.transform=`translate3d(0,${-list.scrollTop}px,0)`;},{passive:true});
    product.addEventListener('mousedown', event => {
      if (event.button === 0 && event.target.closest('.engi-session-footer .engi-agent-chip') &&
          document.activeElement?.matches('.engi-compose-input')) {
        // Keep the editor focused until click switches the recipient; blurring it
        // during mouse-down can re-render the chat before mouse-up reaches the chip.
        event.preventDefault();
      }
      if (!options.native || !root.classList.contains('engi-preview-detached') || event.button !== 0) return;
      const header = event.target.closest('.engi-brand, .engi-settings-header');
      const chatHeader = root.classList.contains('engi-session-mode') && event.target.closest('.engi-row');
      if (!header && !chatHeader) return;
      if (event.target.closest('button, a, input, textarea, select, [contenteditable="true"]')) return;
      event.preventDefault();
      emit({type: 'window-drag'});
    });
    product.addEventListener('pointerdown',event=>{product.querySelectorAll('[data-initial-keyboard-focus]').forEach(node=>node.removeAttribute('data-initial-keyboard-focus'));if(event.target.closest('.engi-command-expand,.engi-scope-toggle'))event.preventDefault();});
    function seen(session) {
      if (session?.status !== 'finished' || session.completion == null) return;
      const generation = session.completion;
      acknowledgedCompletions.set(session.id, generation);
      const rollback = () => {
        if (acknowledgedCompletions.get(session.id) !== generation) return;
        acknowledgedCompletions.delete(session.id);
        setSnapshot({...snapshot, sessions: snapshot.sessions.map(current =>
          current.id === session.id && current.completion === generation && current.status === 'idle'
            ? {...current, status: 'finished'} : current)});
      };
      // Reflect the click immediately while the host acknowledges this exact completion.
      setSnapshot(snapshot);
      Promise.resolve(emit({type: 'seen', session: session.id, generation}))
        .then(accepted => { if (accepted === false) rollback(); }, rollback);
    }
    product.addEventListener('click',event=>{
      if(event.target.closest('.engi-settings-screen'))return;
      const messageMenu = event.target.closest('[data-message-menu]');
      if (messageMenu) { openForwardMenu(messageMenu, event.detail === 0); return; }
      const renameAgent = event.target.closest('[data-rename-agent]');
      if (renameAgent) {
        const id = renameAgent.dataset.renameAgent;
        const group = folderGroups.get(id);
        const source = group?.members.find(member => member.id === id);
        const agent = group?.agents.find(member => member.id === id);
        if (!source || !agent) return;
        agentNameTarget = {id, key:source.savedSession?.id ? `codex:${source.savedSession.id}` : id, pending:false};
        agentNameDialog.querySelector('[data-agent-name-input]').value = agent.label;
        setAgentPickerColor(agentNameDialog, agentColor(agentNameTarget.key, agent.number));
        agentNameDialog.querySelector('[data-agent-name-error]').hidden = true;
        agentNameDialog.querySelector('[data-agent-name-save]').disabled = false;
        agentNameDialog.showModal();
        agentNameDialog.querySelector('[data-agent-name-input]').focus();
        loadEditModels(source, agentNameTarget);
        return;
      }
      const addAgent = event.target.closest('[data-command="new-folder-agent"]');
      if (addAgent) { openNewAgent(addAgent.dataset.agentDirectory); return; }
      const agentChip = event.target.closest('[data-agent-session]');
      if (agentChip) { openSession(agentChip.dataset.agentSession); return; }
      if(event.target.closest('[data-command="preview-pin"]')){emit({type:options.native?'pin':'preview-pin'});return;}
      if(event.target.closest('[data-command="reset-credits"]:enabled')){
        resetsExpanded=!resetsExpanded;
        const requestReset=resetsExpanded&&snapshot.usageResets?.phase!=='loading';
        if(resetsExpanded){const current=snapshot.usageResets||{};resetsPendingGeneration=(current.generation||0)+(current.phase==='loading'?0:1);}
        else resetsPendingGeneration=null;
        renderUsageResets();scheduleLayout();
        if(requestReset)emit({type:'reset-credits'});
        return;
      }

      if(event.target.closest('[data-command="settings"]')){settings.open();return;}
      const scope = event.target.closest('.engi-scope-toggle');
      const expander = event.target.closest('.engi-command-expand');
      if (scope || expander) {
        const key = scope ? scope.dataset.scope : expander.dataset.context;
        if (contexts.has(key)) contexts.delete(key);
        else contexts.add(key);
        setSnapshot(snapshot);
        return;
      }
      if (event.target.closest('[data-command="open-pr"]')) { openPullRequest(); return; }
      if (event.target.closest('[data-command="pr-back"]')) { backToChat(); return; }
      const sourceLink = event.target.closest('a')?.getAttribute('href');
      if (/^\/api\/source\/[A-Za-z0-9_-]+\/[A-Za-z0-9_-]+$/.test(sourceLink || '')) {event.preventDefault();previewSource(sourceLink);return;}
      const linkedImage = event.target.closest('a')?.getAttribute('href') || event.target.closest('.engi-message img')?.getAttribute('src');
      if (/^\/api\/image\/[A-Za-z0-9_-]+\/[A-Za-z0-9_-]+$/.test(linkedImage || '')) {event.preventDefault();previewImage(linkedImage);return;}
      const link=event.target.closest('a');if(link){event.preventDefault();if(/^(https?:|mailto:)/i.test(link.href))emit({type:'link',url:link.href});return;}
      const button=event.target.closest('button, input.engi-only-latest');if(!button||button.disabled)return;
      if (button.hasAttribute('data-remove-image')) {
        const id = button.closest('.engi-session')?.dataset.session;
        const images = imageDrafts.get(id) || [];
        const removed = images.find(image => image.id === button.dataset.removeImage);
        if (removed) URL.revokeObjectURL(removed.preview);
        imageDrafts.set(id, images.filter(image => image !== removed));
        refreshImageDraft(id);
        return;
      }
      const session=sessionFor(button), command=button.dataset.command;
      if (command === 'toggle-session-pin') {
        const id = button.closest('.engi-session')?.dataset.session;
        const source = session || (snapshot.repositoryEntries || []).find(entry => entry.id === id);
        if (!source || button.disabled) return;
        const pin = folderGroups.get(id)?.members.map(member => window.EngiViews.sessionPin(snapshot, member)).find(pin => pin.pinned) ||
          window.EngiViews.sessionPin(snapshot, source);
        if (options.preview) {
          const keys = snapshot.pinnedSessions || [];
          setSnapshot({...snapshot, pinnedSessions: pin.pinned
            ? keys.filter(key => key !== pin.pinKey) : [...keys, pin.pinKey]});
          return;
        }
        button.disabled = true;
        Promise.resolve(emit({type: 'pin_session', session: pin.pinKey, pinned: !pin.pinned}))
          .catch(error => { button.title = error.message || 'Could not save pinned session'; })
          .finally(() => { button.disabled = false; });
        return;
      }
      if (command === 'local-diff') {
        const id = button.closest('.engi-session')?.dataset.session;
        const entry = (snapshot.repositoryEntries || []).find(entry => entry.id === id);
        const source = session || (entry ? repositorySession(entry) : null);
        if (source) diffDialog.open(source);
        return;
      }
      if (button.hasAttribute('data-pr-comments')) {
        const url = button.dataset.prUrl;
        if (!splitMode && !compactPullRequest) {
          if (!selectedSession) { emit({type: 'link', url}); return; }
          openPullRequest();
        }
        pendingCommentsUrl = url;
        const id = button.closest('.engi-session')?.dataset.session;
        if (id && id !== selectedSession) openSession(id);
        scrollPullRequestComments();
        return;
      }
      if (command === 'ready-pr') {
        readyTarget = {url: button.dataset.prUrl, pending: false, error: null};
        renderRepositoryOperation();
        return;
      }
      if (command === 'rename') {
        const id = button.closest('.engi-session')?.dataset.session;
        const source = session || (snapshot.repositoryEntries || []).find(entry => entry.id === id);
        if (!source || (!session && !source.savedSession) || (session && !session.canRename)) return;
        renameTarget = {session: id, name: source.title, pending: false, error: null};
        renderRepositoryOperation();
        return;
      }
      if (command === 'resume-session') {
        if (session && !session.authoritative && snapshot.repositoryAction?.phase !== 'opening') {
          requestRepository({action:'resume_session',session:session.id});
        }
        return;
      }
      if(command==='session'){openSession(session.id);return;}
      else if(command==='session-back'){backToSessions();return;}
      else if(command==='chat-settings'){if(selectedSession!==session.id)openSession(session.id);const key='chat-settings:'+session.id;if(contexts.has(key))contexts.delete(key);else contexts.add(key);setSnapshot(snapshot);return;}
      else if(command==='refresh-pr'){emit({type:'refresh_pull_request',session:session.id});return;}
      else if(command==='remove-auto-allow'){emit({type:'remove_auto_allow',session:session.id,rule:button.dataset.rule});return;}
      else if(command==='toggle'){seen(session);if(expanded.has(session.id))expanded.delete(session.id);else expanded.add(session.id);setSnapshot(snapshot);emit({type:'expansion',sessions:[...expanded]});}
      else if(command==='open'){seen(session);emit({type:'open',session:session.id});}
      else if(command==='open-vscode'||command==='open-terminal') {
        if(session?.appId==='engi')requestRepository({action:'open_session',session:session.id,target:command==='open-vscode'?'vscode':'terminal'});
        return;
      }
      else if(command==='activate-application')emit({type:'activate-application',session:session.id});
      else if(command==='seen')seen(session);
      else if(command==='leave-session'){
        if(session?.appId==='engi')requestRepository({action:'leave',session:session.id});
        return;
      }
      else if(command==='interrupt'){if(session?.status==='working'&&!session.request&&!session.interrupting&&(options.preview||session.canInterrupt))emit({type:'interrupt',session:session.id});return;}
      else if(command==='history') {
        const id = button.dataset.historySession;
        const target = id ? snapshot.sessions.find(row => row.id === id) : session;
        if (target) previousMessages(target);
        else if (id) {
          const entry = (snapshot.repositoryEntries || []).find(row => row.id === id);
          if (entry?.savedSession) {
            repositoryHistoryErrors.delete(id);
            automaticHistoryPaused.delete(id);
            loadRepositoryHistory(entry, 5, {retry:true});
          }
        }
      }
      else if(command==='scroll-latest'){
        seen(session);const body=button.closest('.engi-session').querySelector('.engi-session-body');
        mutedHistoryScroll.add(body);scrollChatToBottom(body);
        requestAnimationFrame(()=>mutedHistoryScroll.delete(body));
      }
      else if(command==='latest'){
        if (!histories.has(session.id)) {
          histories.add(session.id);
          accumulating.add(session.id);
          const latest = session.conversation.at(-1);
          if (latest) recentStarts.set(session.id, latest.id);
          automaticHistoryPaused.add(session.id);
          seen(session);
          setSnapshot(snapshot);
        } else {
          clearHistoryLoad(session.id);
          automaticHistoryPaused.add(session.id);
          seen(session);
          histories.delete(session.id);
          accumulating.delete(session.id);
          recentStarts.delete(session.id);
          setSnapshot(snapshot);
          emit({type:'latest',session:session.id});
        }
      }
      else if(command)emit({type:command});
      if(button.dataset.response)emit({type:'submit',session:session.id,context:session.request.context,action:button.dataset.response,control:`action:${button.dataset.response}`});
      if(button.dataset.preset!==undefined)emit({type:'submit',session:session.id,context:session.request.context,answers:{[button.dataset.question]:[button.dataset.preset]},control:`choice:${button.dataset.question}:${button.dataset.preset}`});
    });
    function discardImageDraft(id) {
      for (const image of imageDrafts.get(id) || []) URL.revokeObjectURL(image.preview);
      imageDrafts.delete(id);
      imageErrors.delete(id);
    }
    function refreshImageDraft(id) {
      imageErrors.delete(id);
      setSnapshot(snapshot);
    }
    function imagePreview(url) {
      const [prefix, encoded] = url.split(',');
      const bytes = Uint8Array.from(atob(encoded), character => character.charCodeAt(0));
      return URL.createObjectURL(new Blob([bytes], {type: prefix.slice(5, prefix.indexOf(';'))}));
    }
    function addImageUrls(id, urls) {
      const existing = imageDrafts.get(id) || [];
      const all = [...existing.map(image => image.url), ...urls];
      if (all.length > 4) throw new Error('Attach up to 4 images.');
      if (all.some(url => !/^data:image\/(png|jpeg|webp);base64,[A-Za-z0-9+/=]+$/.test(url))) {
        throw new Error('Paste a PNG, JPEG or WebP image.');
      }
      const size = all.reduce((total, url) => total + atob(url.split(',')[1]).length, 0);
      if (size > maxImageBytes) throw new Error('Images must total at most 4 MB.');
      imageDrafts.set(id, [...existing, ...urls.map(url => ({id: 'image-' + (++imageSerial), url, preview: imagePreview(url)}))]);
      refreshImageDraft(id);
    }
    product.addEventListener('paste', async event => {
      const input = event.target.closest('.engi-compose-input');
      if (!input || input.disabled) return;
      const id = input.closest('.engi-session')?.dataset.session;
      if (!id) return;
      const files = [...(event.clipboardData?.files || [])].filter(file => file.type.startsWith('image/'));
      const nativeFallback = window.EngiNative?.readClipboardImages && ((!files.length && !event.clipboardData?.getData('text/plain')) || files.some(file => !['image/png','image/jpeg','image/webp'].includes(file.type)));
      if (!files.length && !nativeFallback) return;
      event.preventDefault();
      try {
        if (!nativeFallback && (files.length > 4 || files.reduce((sum, file) => sum + file.size, 0) > maxImageBytes)) {
          throw new Error('Attach up to 4 images totaling at most 4 MB.');
        }
        const urls = !nativeFallback ? await Promise.all(files.map(file => new Promise((resolve, reject) => {
          const reader = new FileReader();
          reader.onload = () => resolve(reader.result);
          reader.onerror = () => reject(new Error('Could not read the pasted image.'));
          reader.readAsDataURL(file);
        }))) : await window.EngiNative.readClipboardImages();
        if (!destroyed && urls.length) addImageUrls(id, urls);
      } catch (error) {
        imageErrors.set(id, error.message || String(error));
        setSnapshot(snapshot);
      }
    });
    product.addEventListener('input',event=>{if(event.target.matches('.engi-custom')){if(event.target.tagName==='TEXTAREA'){event.target.style.height='0px';event.target.style.height=Math.max(31,event.target.scrollHeight)+'px';scheduleLayout();}event.target.setCustomValidity('');event.target.closest('.engi-answer').querySelector('input[type="radio"]').checked=true;updateFormValidity(event.target.closest('form'));}});
    product.addEventListener('input', event => {
      if (!event.target.matches('.engi-compose-input')) return;
      composerHistory.delete(event.target);
      inputHistoryErrors.delete(event.target.closest('.engi-session')?.dataset.session);
      const session = sessionFor(event.target);
      if (!session) {
        const id = event.target.closest('.engi-session')?.dataset.session;
        const entry = (snapshot.repositoryEntries || []).find(entry => entry.id === id);
        if (entry?.directory && entry.worktree?.available !== false) {
          repositoryDrafts.set(id, event.target.value);
          renderRepositoryEntries();
          scheduleLayout();
        }
        return;
      }
      drafts.set(session.id, event.target.value);
      setSnapshot(snapshot);
    });
    function updateComposerFocus(event) {
      if (!event.target.matches('.engi-compose-input') || focusUpdatePending) return;
      focusUpdatePending = true;
      queueMicrotask(() => {
        focusUpdatePending = false;
        if (!destroyed) setSnapshot(snapshot);
      });
    }
    product.addEventListener('focusin', updateComposerFocus);
    product.addEventListener('focusout', updateComposerFocus);
    product.addEventListener('change',event=>{if(event.target.matches('input[type="radio"]')){event.target.closest('fieldset').querySelector('.engi-custom')?.setCustomValidity('');updateFormValidity(event.target.closest('form'));}});
    product.addEventListener('submit',event=>{
      if(event.target.matches('.engi-composer')) {
        event.preventDefault();const form=event.target, session=sessionFor(form), text=form.querySelector('.engi-compose-input').value;
        const images = imageUrls(form.closest('.engi-session')?.dataset.session);
        if (!session) {
          const candidate = form.closest('.engi-session')?.dataset.session;
          const entry = (snapshot.repositoryEntries || []).find(entry => entry.id === candidate);
          if (!entry?.directory || entry.worktree?.available === false || repositoryLaunchPending || snapshot.repositoryAction?.phase === 'opening' || (!text.trim() && !images.length) || Array.from(text).length > 16000) return;
          if (!options.preview) repositoryLaunchPending = candidate;
          requestRepository({action: 'start', candidate, message: text, images});
          renderRepositoryEntries();
          return;
        }
        if (session.failure && session.authoritative === false && !session.request && !session.sending &&
            (text.trim() || images.length) && Array.from(text).length <= 16000) {
          if (!options.preview) repositoryLaunchPending = session.id;
          requestRepository({action:'resume_session',session:session.id,message:text,images});
          setSnapshot(snapshot);
          return;
        }
        if(!session.request&&!session.sending&&['idle','finished','error'].includes(session.status)&&session.authoritative!==false&&(text.trim()||images.length)&&Array.from(text).length<=16000) {
          if(selectedSession===session.id&&!histories.has(session.id)){
            const current=session.conversation?.[conversationStart(session)];
            if(current)recentStarts.set(session.id,current.id);
            histories.add(session.id);}
          if(!options.live&&!options.preview)drafts.delete(session.id);emit({type:'message',session:session.id,text,images});
          setSnapshot(snapshot);
        }
        return;
      }
      event.preventDefault();const form=event.target,session=sessionFor(form),answers={};let valid=true;
      for(const fieldset of form.querySelectorAll('fieldset')){const chosen=fieldset.querySelector('input[type="radio"]:checked'),custom=fieldset.querySelector('.engi-custom');if(!chosen||(chosen.dataset.own&&!custom.value.trim())){valid=false;if(custom){custom.setCustomValidity('Enter your own answer or select an option.');custom.reportValidity();}else keyboardFocus(fieldset.querySelector('input'));}else answers[fieldset.dataset.question]=[chosen.dataset.own?custom.value:chosen.value];}
      if(valid)emit({type:'submit',session:session.id,context:session.request.context,answers,control:'submit'});
    });
    product.addEventListener('scroll', event => {
      if (!event.target.matches('.engi-session-body')) return;
      chatFollowsBottom(event.target);
      if (atChatBottom(event.target)) rememberChatScroll(event.target, true);
      scheduleLayout();
      if (!mutedHistoryScroll.has(event.target)) loadAtTop(event.target);
    }, true);
    product.addEventListener('wheel', event => {
      const body = event.target.closest('.engi-session-body');
      if (!body || event.shiftKey || Math.abs(event.deltaY) < Math.abs(event.deltaX)) return;
      if (event.deltaY) releaseChatBottom(body);
      if (event.deltaY < 0) loadAtTop(body, true);
    }, {passive: true});
    product.addEventListener('mousedown', event => {
      const body = event.target.closest('.engi-session-body');
      if (body && event.button === 0) releaseChatBottom(body);
    });
    let touchY = null;
    let screenSwipe = null;
    let pageTransition = null;
    const reducedPageMotion = window.matchMedia('(prefers-reduced-motion: reduce)');

    let pagePreview = null;
    let pagePreviewStyles = null;

    function previewChatModel(sessionId) {
      const session = snapshot.sessions.find(item => item.id === sessionId);
      if (session) return decorateFolderModel(window.EngiViews.sessionModel(session, {
          ...window.EngiViews.sessionPin(snapshot, session),
          native: options.native === true,
        retainedTail:visibleChatTails.get(tailKey(session)),
        selected:true, expanded:true, splitMode:false, history:session.history || {},
        historyVisible:true, fileHistoryVisible:true, conversationStart:0,
        draft:drafts.get(sessionId) || '', images:imageModels(sessionId),
        imageError:imageErrors.get(sessionId), inputHistoryError:inputHistoryErrors.get(sessionId),
        composerFocused:false, counts:overviewCounts || {}, contexts:[...contexts], preview:options.preview === true,
      }));
      const entry = snapshot.repositoryEntries?.find(item => item.id === sessionId);
      return entry && decorateFolderModel(window.EngiViews.repositoryModel(entry, {
        ...window.EngiViews.sessionPin(snapshot, entry),
        native: options.native === true,
        session:repositorySession(entry), retainedTail:visibleChatTails.get(tailKey(entry)), history:entry.history || {}, selected:true, expanded:true,
        historyVisible:true, draft:repositoryDrafts.get(sessionId) || '', images:imageModels(sessionId),
      }));
    }
    function removePagePreview() {
      pagePreview?.host.remove();
      pagePreview = null;
    }
    function clonePageShell(source) {
      const clone = source.cloneNode(false);
      if (source.nodeType !== Node.ELEMENT_NODE) return clone;
      if (source.matches('.engi-session-groups,.engi-repository-entries,.engi-right-panel')) return clone;
      for (const child of source.childNodes) clone.append(clonePageShell(child));
      if (source.matches('input,textarea,select')) clone.value = source.value;
      if ('checked' in source) clone.checked = source.checked;
      return clone;
    }
    function showPagePreview(swipe, distance) {
      const target = swipe.page === 'sessions' || swipe.page === 'panel' ? 'chat'
        : distance > 0 ? 'sessions' : 'panel';
      if (pagePreview?.target !== target) {
        removePagePreview();
        // A separate, inert render shows the neighboring screen without selecting
        // a chat, marking messages read, loading history or starting terminals.
        const bounds = root.getBoundingClientRect();
        const host = document.createElement('div');
        host.className = 'engi-page-preview';
        host.inert = true;
        host.setAttribute('aria-hidden', 'true');
        Object.assign(host.style, {position:'fixed', left:`${bounds.left}px`, top:`${bounds.top}px`,
          width:`${bounds.width}px`, height:`${bounds.height}px`, overflow:'hidden',
          pointerEvents:'none', zIndex:'20'});
        const shadow = host.attachShadow({mode:'open'});
        const styles = document.createElement('style');
        if (pagePreviewStyles === null) pagePreviewStyles = [...document.styleSheets].map(sheet => {
          try { return [...sheet.cssRules].map(rule => rule.cssText).join('\n'); }
          catch { return ''; }
        }).join('\n');
        styles.textContent = pagePreviewStyles;
        const screen = document.createElement('div');
        Object.assign(screen.style, {width:'100%', height:'100%'});
        const preview = root.cloneNode(false);
        preview.classList.remove('engi-page-dragging', 'engi-page-turning', 'engi-split-mode');
        preview.classList.add('engi-initial-render');
        preview.classList.toggle('engi-session-mode', target !== 'sessions');
        preview.classList.toggle('engi-pr-mode', target === 'panel');
        Object.assign(preview.style, {width:'100%', height:'100%', minHeight:'0'});
        const stage = clonePageShell(product.closest('.engi-stage'));
        preview.append(stage);
        const previewProduct = preview.querySelector('.engi-product');
        previewProduct.style.removeProperty('translate');
        const previewGroups = preview.querySelector('.engi-session-groups');
        const previewRepositories = preview.querySelector('.engi-repository-entries');
        if (target === 'chat') {
          const model = previewChatModel(swipe.session);
          if (!model) return;
          previewGroups.replaceChildren();
          previewRepositories.replaceChildren();
          const article = document.createElement('article');
          updateChat(article, model);
          const parent = model.repository ? previewRepositories : previewGroups;
          parent.hidden = false;
          parent.append(article);
          if (!model.repository) previewRepositories.hidden = true;
          const metrics = preview.querySelector('.engi-header-metrics') || headerMetrics.cloneNode(true);
          article.querySelector('.engi-chat-overview')?.append(metrics);
        } else if (target === 'sessions') {
          const metrics = preview.querySelector('.engi-header-metrics') || headerMetrics.cloneNode(true);
          preview.querySelector('.engi-brand-status').append(metrics);
          for (const [parent, models] of [
            [previewGroups, viewModel.sessions],
            [previewRepositories, viewModel.repositoryEntries || []],
          ]) {
            parent.replaceChildren();
            parent.hidden = false;
            for (const current of models) {
              if (!isFolderRepresentative(current.id) || !matchesFolder(current.id)) continue;
              const isExpanded = current.repository ? expandedRepositoryEntries.has(current.id) : expanded.has(current.id);
              const model = {...current, selected:false, expanded:isExpanded, overview:null,
                messages:{...current.messages, selected:false, items:current.messages.items.slice(-1)}, progress:current.progress ? {...current.progress, selected:false} : null};
              const article = document.createElement('article');
              updateSessionCard(article, model);
              parent.append(article);
            }
            if (parent === previewRepositories) parent.hidden = !parent.childElementCount;
          }
        } else {
          const panel = preview.querySelector('.engi-right-panel');
          const cached = scriptListings.get(swipe.session);
          const model = window.EngiViews.rightPanelModel(snapshot, swipe.session, {
            tab:rightPanelTab, scripts:cached?.source === scriptSource() ? cached : undefined,
          });
          model.scripts.recent = recentLaunches.get(recentDirectory(scriptSource())) || [];
          window.EngiViews.createRightPanel({icon, safeHTML,
            terminals:{update() {}, prune() {}, remove() {}},
          })(panel, model);
        }
        screen.append(preview);
        shadow.append(styles, screen);
        root.append(host);
        for (const input of preview.querySelectorAll('.engi-compose-input')) {
          if (input.getClientRects().length) resizeComposer(input);
        }
        const previewList = preview.querySelector('.engi-list');
        previewProduct.style.setProperty('--engi-session-controls-height', previewProduct.querySelector('.engi-session-controls').offsetHeight + 'px');
        if (target === 'sessions') previewList.scrollTop = listScroll;
        if (target === 'chat') {
          const article = preview.querySelector('.engi-list .engi-session');
          const body = article.querySelector('.engi-session-body');
          const footer = article.querySelector('.engi-session-footer');
          article.style.setProperty('--engi-session-footer-height', `${footer.getBoundingClientRect().height}px`);
          const heading = article.querySelector('.engi-row').getBoundingClientRect().height;
          const details = article.querySelector('.engi-session-context')?.getBoundingClientRect().height || 0;
          article.style.setProperty('--engi-header-height', `${heading}px`);
          article.style.setProperty('--engi-chat-header-height', `${heading + details}px`);
          const position = chatPositions.get(swipe.session);
          clipChatAtComposer(body);
          body.scrollTop = position && !position.followsLatest ? position.top : body.scrollHeight;
        }
        if (target === 'panel') {
          const panel = preview.querySelector('.engi-right-panel');
          const tabs = panel.querySelector('.engi-right-panel-heading')?.offsetHeight || 0;
          const toolbar = panel.querySelector('.engi-right-panel-view:not([hidden]) > .engi-pull-request-panel-heading')?.offsetHeight || 0;
          panel.style.setProperty('--engi-tools-tabs-height', tabs + 'px');
          panel.style.setProperty('--engi-tools-header-height', (tabs + toolbar) + 'px');
        }
        layoutBackdrop(previewProduct, target === 'panel');
        pagePreview = {host, screen, target, width:bounds.width};
      }
      const offset = distance + (distance < 0 ? pagePreview.width : -pagePreview.width);
      pagePreview.screen.style.translate = `${offset}px 0px`;
    }
    function resetPageDrag() {
      removePagePreview();
      product.style.removeProperty('translate');
      root.classList.remove('engi-page-dragging');
    }
    function settlePageDrag() {
      if (pageTransition) return;
      if (!product.style.translate && !pagePreview) { resetPageDrag(); return; }
      void finishPageDrag(null, false);
    }
    function turnPage(swipe, distance) {
      if (!pagePreview) {
        showPagePreview(swipe, distance);
        product.style.translate = `${distance}px 0px`;
      }
      return finishPageDrag(swipe, true);
    }
    async function finishPageDrag(swipe, commit) {
      const neighbor = pagePreview;
      const from = product.style.translate || '0px 0px';
      const distance = parseFloat(from) || 0;
      const direction = distance < 0 ? -1 : 1;
      const width = product.getBoundingClientRect().width;
      const animations = [];
      const transition = {cancel: () => animations.forEach(animation => animation.cancel())};
      pageTransition = transition;
      root.classList.add('engi-page-turning');
      let timeout;
      let completionFrame;
      try {
        if (!reducedPageMotion.matches) {
          const remaining = commit ? Math.max(0, width - Math.abs(distance)) : Math.abs(distance);
          const duration = Math.max(70, Math.min(220, Math.round(220 * remaining / width)));
          const options = {duration, easing:'ease-out', fill:'forwards'};
          animations.push(product.animate([
            {translate:from}, {translate:commit ? `${direction * width}px 0px` : '0px 0px'},
          ], options));
          if (neighbor) animations.push(neighbor.screen.animate([
            {translate:neighbor.screen.style.translate},
            {translate:commit ? '0px 0px' : `${-direction * neighbor.width}px 0px`},
          ], options));
          // Both existing screens continue from the last drag position. A bound
          // also lets a hidden WebKit window finish without animation frames.
          await Promise.race([
            Promise.all(animations.map(animation => animation.finished)),
            new Promise(resolve => { timeout = setTimeout(resolve, duration + 80); }),
          ]);
          animations.forEach(animation => animation.finish());
        }
        if (destroyed || pageTransition !== transition) return;
        if (commit) {
          if (swipe.page === 'sessions') openSession(swipe.session);
          else if (swipe.page === 'panel') backToChat();
          else if (direction > 0) backToSessions();
          else openRightPanel();
          // The neighbor now covers the viewport. Reveal the real destination
          // underneath it, without introducing another entry animation.
          animations[0]?.cancel();
          product.style.removeProperty('translate');
          layout();
          clearTimeout(timeout);
          await new Promise(resolve => {
            timeout = setTimeout(resolve, 80);
            completionFrame = requestAnimationFrame(resolve);
          });
        }
      } catch (error) {
        if (error.name !== 'AbortError') throw error;
      } finally {
        clearTimeout(timeout);
        if (completionFrame !== undefined) cancelAnimationFrame(completionFrame);
        animations.forEach(animation => animation.cancel());
        if (pageTransition === transition) {
          pageTransition = null;
          resetPageDrag();
          root.classList.remove('engi-page-turning');
        }
      }
    }
    product.addEventListener('touchstart', event => {
      if (pageTransition) return;
      touchY = event.touches[0]?.clientY ?? null;
      screenSwipe = null;
      resetPageDrag();
      const body = event.target.closest('.engi-session-body');
      if (body) releaseChatBottom(body);
      if (splitMode || pageTransition || settings.active() || event.touches.length !== 1 ||
          event.target.closest('a,input,textarea,select,[contenteditable="true"],.engi-script-terminal') ||
          (event.target.closest('button') && !event.target.closest('.engi-open')) ||
          !window.getSelection().isCollapsed) return;
      const card = event.target.closest('.engi-list .engi-session');
      const page = compactPullRequest ? 'panel' : selectedSession ? 'chat' : 'sessions';
      const surface = page === 'panel' ? event.target.closest('.engi-right-panel-view')
        : page === 'chat' ? body : card;
      if (!surface) return;
      // A horizontal scroller, such as a code block or table, owns its gesture.
      for (let element = event.target; element && element !== surface; element = element.parentElement) {
        if (element.scrollWidth > element.clientWidth + 2 &&
            /auto|scroll/.test(getComputedStyle(element).overflowX)) return;
      }
      const touch = event.touches[0];
      screenSwipe = {page, session: selectedSession || card.dataset.session,
        id: touch.identifier, x: touch.clientX, y: touch.clientY,
        started: performance.now(), horizontal: false};
    }, {passive: true});
    product.addEventListener('touchmove', event => {
      if (screenSwipe) {
        const touch = [...event.touches].find(touch => touch.identifier === screenSwipe.id);
        if (event.touches.length !== 1 || !touch) { screenSwipe = null; settlePageDrag(); }
        else {
          const x = touch.clientX - screenSwipe.x, y = touch.clientY - screenSwipe.y;
          if (!screenSwipe.horizontal && Math.max(Math.abs(x), Math.abs(y)) > 12) {
            if (Math.abs(x) > Math.abs(y) * 1.5) screenSwipe.horizontal = true;
            else { screenSwipe = null; settlePageDrag(); }
          }
          if (screenSwipe?.horizontal) {
            if (event.cancelable) event.preventDefault();
            const atEdge = (screenSwipe.page === 'sessions' && x > 0) ||
              (screenSwipe.page === 'panel' && x < 0);
            if (atEdge) removePagePreview();
            else showPagePreview(screenSwipe, x);
            product.style.translate = `${atEdge ? x * 0.15 : x}px 0px`;
            root.classList.add('engi-page-dragging');
            return;
          }
        }
      }
      const y = event.touches[0]?.clientY, body = event.target.closest('.engi-session-body');
      if (body && touchY !== null && y > touchY) loadAtTop(body, true);
      touchY = y ?? null;
    }, {passive: false});
    product.addEventListener('touchend', event => {
      const swipe = screenSwipe;
      screenSwipe = null;
      touchY = null;
      const touch = swipe && [...event.changedTouches].find(touch => touch.identifier === swipe.id);
      const validPage = swipe && (swipe.page === 'sessions' ? !selectedSession
        : selectedSession === swipe.session && compactPullRequest === (swipe.page === 'panel'));
      if (!touch || event.touches.length || splitMode || settings.active() || !validPage ||
          performance.now() - swipe.started > 1000 || !window.getSelection().isCollapsed) {
        settlePageDrag(); return;
      }
      const x = touch.clientX - swipe.x, y = touch.clientY - swipe.y;
      if (Math.abs(x) < 64 || Math.abs(x) <= Math.abs(y) * 1.5 ||
          (swipe.page === 'sessions' && x > 0) || (swipe.page === 'panel' && x < 0)) {
        settlePageDrag(); return;
      }
      if (event.cancelable) event.preventDefault();
      void turnPage(swipe, x);
    }, {passive: false});
    product.addEventListener('touchcancel', () => {
      screenSwipe = null; touchY = null; settlePageDrag();
    }, {passive: true});
    product.addEventListener('compositionstart',()=>composing=true);product.addEventListener('compositionend',()=>composing=false);
    function applyRecalledInput(input, state) {
      if (state.index >= state.items.length && !state.exhausted) {
        readOlderInputs(input, state);
        return;
      }
      state.index = Math.min(state.index, state.items.length - 1);
      state.value = state.items[state.index] || '';
      const draftsForSession = snapshot.sessions.some(session => session.id === state.session) ? drafts : repositoryDrafts;
      draftsForSession.set(state.session, state.value);
      setSnapshot(snapshot);
      input.setSelectionRange(state.value.length, state.value.length);
      if (state.index < 0 && state.items.length) composerHistory.delete(input);
    }
    function readOlderInputs(input, state) {
      if (state.loading) return;
      state.loading = true;
      inputHistoryErrors.delete(state.session);
      const current = () => composerHistory.get(input) === state && input.isConnected &&
        selectedSession === state.session && input.value === state.value;
      Promise.resolve().then(() => emit({type:'sent_messages',session:state.session,before:state.cursor})).then(page => {
        if (!current()) {
          if (composerHistory.get(input) === state) composerHistory.delete(input);
          return;
        }
        if (!page || !Array.isArray(page.items) || page.items.some(text => typeof text !== 'string')) {
          throw new Error('Could not read sent messages. Press ↑ to retry.');
        }
        if (!page.exhausted && (!page.cursor || page.cursor === state.cursor)) {
          throw new Error('Sent-message history did not advance. Press ↑ to retry.');
        }
        state.items.push(...page.items);
        state.cursor = page.cursor;
        state.exhausted = Boolean(page.exhausted);
        state.loading = false;
        applyRecalledInput(input, state);
      }).catch(error => {
        if (!current()) {
          if (composerHistory.get(input) === state) composerHistory.delete(input);
          return;
        }
        state.loading = false;
        state.index = Math.min(state.index, state.items.length - 1);
        inputHistoryErrors.set(state.session, error?.message || 'Could not read sent messages. Press ↑ to retry.');
        setSnapshot(snapshot);
      });
    }
    function recallSentMessage(event) {
      const input = event.target;
      if (event.shiftKey || event.altKey || event.ctrlKey || event.metaKey ||
          input.selectionStart !== input.selectionEnd) return;
      let state = composerHistory.get(input);
      if (state && input.value !== state.value) {
        composerHistory.delete(input);
        state = null;
      }
      if (!state && (input.value || event.key === 'ArrowDown')) return;
      if (!state) {
        state = {session: selectedSession, items: [], index: -1, value: '', cursor: null, exhausted: false, loading: false};
        composerHistory.set(input, state);
      }
      event.preventDefault();
      state.index = Math.max(-1, state.index + (event.key === 'ArrowUp' ? 1 : -1));
      if (state.index < 0 && state.loading) {
        composerHistory.delete(input);
        return;
      }
      applyRecalledInput(input, state);
    }
    function navigateFocus(event,scope) {
      if(!['ArrowUp','ArrowDown','ArrowLeft','ArrowRight'].includes(event.key)||event.shiftKey||event.altKey||event.ctrlKey||event.metaKey||event.isComposing)return false;
      const editing=event.target.matches('input:not([type="radio"]):not([type="checkbox"]),textarea,[contenteditable="true"]');
      if(editing&&(event.target.value??event.target.textContent)!=='')return false;
      const session = selectedSession ? sessionNode(selectedSession) : null;
      const scroller = scope === product ? (session?.querySelector('.engi-session-body') || list) : null;
      const pinnedHeaders = scope === product
        ? [product.querySelector('.engi-brand'), session?.querySelector('.engi-row')].filter(Boolean)
        : [];
      const targets=Array.from(scope.querySelectorAll('button:not([data-focus="compose-send"]),button[data-command="interrupt"],.engi-compose-input,.engi-answer input:not([data-own]),.engi-answer textarea,[data-auto-allow],.engi-only-latest,.engi-settings-screen input:not([type="hidden"])')).filter(node=>!node.matches(':disabled')&&node.getClientRects().length&&getComputedStyle(node).visibility!=='hidden'&&!node.closest('[hidden],[inert]'))
        .filter(node => !scroller || scroller.scrollTop <= 1 || !pinnedHeaders.some(header => header.contains(node) && !header.contains(event.target)));
      const current=targets.includes(event.target)?event.target:null;
      const regularTargets = targets.filter(node => !node.closest('.engi-usage-windows'));
      const initialTargets = regularTargets.length ? regularTargets : targets;
      const next = current
        ? nearestFocus(current, targets, event.key)
        : (['ArrowUp', 'ArrowLeft'].includes(event.key) ? initialTargets.at(-1) : initialTargets[0]);
      event.preventDefault();
      if(next){keyboardFocus(next);next.scrollIntoView({block:'nearest',inline:'nearest'});}
      else if (event.key === 'ArrowUp' && scroller?.scrollTop > 1) scroller.scrollTop = 0;
      return true;
    }
    product.addEventListener('keydown',event=>{
      const menu = product.querySelector('.engi-session-actions-popover:popover-open');
      if (menu && event.key === 'Escape') {
        event.preventDefault();
        event.stopPropagation();
        closeSessionMenus(true);
        return;
      }
      if (menu?.contains(event.target)) {
        if (event.key === 'ArrowLeft') { event.preventDefault(); closeSessionMenus(true); return; }
        if (event.key === 'ArrowRight') { event.preventDefault(); return; }
        if (['ArrowDown', 'ArrowUp', 'Home', 'End'].includes(event.key)) {
          event.preventDefault();
          const items = [...menu.querySelectorAll('.engi-session-menu-item:enabled')];
          const index = items.indexOf(document.activeElement);
          const next = event.key === 'Home' ? 0 : event.key === 'End' ? items.length - 1
            : (index + (event.key === 'ArrowDown' ? 1 : -1) + items.length) % items.length;
          items[next]?.focus({preventScroll: true});
          return;
        }
        if (event.key === 'Tab') { closeSessionMenus(true); return; }
        if (event.key.length === 1 && ![' ', 'Enter'].includes(event.key)) return;
      }
      if(settings.active())return;
      if(event.target.matches('[data-command="preview-pin"]')&&['Enter',' '].includes(event.key)){event.preventDefault();event.target.click();return;}
      if(resetsExpanded&&event.key==='Escape'){event.preventDefault();resetsExpanded=false;resetsPendingGeneration=null;renderUsageResets();product.querySelector('[data-command="reset-credits"]')?.focus({preventScroll:true});return;}
      if(event.target.matches('[data-command="reset-credits"]')&&['Enter',' '].includes(event.key)){event.preventDefault();event.target.click();return;}
      const editing=event.target.matches('input[type="text"],input[type="password"],textarea,[contenteditable="true"]');
      if(event.isComposing||composing)return;
      if(selectedSession&&event.key==='Escape'){event.preventDefault();backToSessions();return;}
      if (selectedSession && event.target.matches('.engi-compose-input') &&
          event.target.closest('.engi-session')?.dataset.session === selectedSession &&
          ['ArrowUp', 'ArrowDown'].includes(event.key)) {
        recallSentMessage(event);
        return;
      }
      if(editing&&event.key==='Enter'){if(event.target.matches('.engi-compose-input,textarea.engi-custom')&&(event.shiftKey||(options.native&&(event.altKey||event.ctrlKey))))return;event.preventDefault();if(event.target.matches('.engi-compose-input'))event.target.closest('form').requestSubmit();else event.target.closest('.engi-answer')?.querySelector('input[type="radio"]').click();return;}
      if(editing&&(!['ArrowUp','ArrowDown','ArrowLeft','ArrowRight'].includes(event.key)||event.target.value!==''))return;
      if(event.metaKey||event.ctrlKey||event.altKey)return;
      if(event.key==='Escape'){event.preventDefault();if(query){query='';applyFilter();}else emit({type:'close'});return;}
      if(event.key==='Backspace'&&!editing){event.preventDefault();const chars=typeof Intl.Segmenter==='function'?Array.from(new Intl.Segmenter(undefined,{granularity:'grapheme'}).segment(query),item=>item.segment):Array.from(query);chars.pop();query=chars.join('');applyFilter();return;}
      if(event.target.matches('input[type="radio"],[data-auto-allow],.engi-only-latest')&&(event.key==='Enter'||event.key===' ')){event.preventDefault();event.target.click();return;}
      if(['Enter',' '].includes(event.key)&&event.target.matches('[data-preset]')){
        event.preventDefault();
        const fieldset=event.target.closest('fieldset');
        const radio=Array.from(fieldset.querySelectorAll('input[type="radio"]')).find(input=>!input.dataset.own&&input.value===event.target.dataset.preset);
        if(radio&&!radio.disabled){radio.checked=true;updateFormValidity(fieldset.closest('form'));}
        return;
      }
      if(['Enter',' '].includes(event.key)&&event.target.matches('button')){
        event.preventDefault();if(!event.target.disabled)event.target.click();return;
      }
      if(!selectedSession&&!editing&&Array.from(event.key).length===1&&!/[\u0000-\u001f\u007f-\u009f\uf700-\uf8ff]/u.test(event.key)){event.preventDefault();query+=event.key;applyFilter();return;}
      if(!['ArrowUp','ArrowDown','ArrowLeft','ArrowRight'].includes(event.key)||event.shiftKey)return;
      navigateFocus(event,product);

    });
    function visibility(visible,focusSession){observerVisible=visible;reportObservedChats();product.classList.toggle('is-inactive',!visible);if(!visible){closeSessionMenus();closeRepositoryFilter();settings.close();document.activeElement.blur();query='';applyFilter(false);}else{if(focusSession)reveal(focusSession,true);else requestAnimationFrame(()=>keyboardFocus(product.querySelector('.engi-session:not([hidden]) .engi-open')));}}
    prepareBackdrop(product,scheduleLayout);
    applyFilter(false);
    function messageResult(id, text, sent, images = []) {
      const input = sessionNode(id)?.querySelector('.engi-compose-input');
      if (input) composerHistory.delete(input);
      inputHistoryErrors.delete(id);
      if (sent && images.length) {
        const remaining = (imageDrafts.get(id) || []).filter(image => {
          if (!images.includes(image.url)) return true;
          URL.revokeObjectURL(image.preview);
          return false;
        });
        imageDrafts.set(id, remaining);
      }
      if (sent && drafts.get(id) === text) drafts.delete(id);
      if (!sent) drafts.set(id, text);
      setSnapshot(snapshot);
    }
    function showHistory(id){if(options.preview){histories.add(id);setSnapshot(snapshot);}}
    function presentation(){
      return {repositoryFilter:repositorySelection === null ? null : [...repositorySelection],chatReadStates:[...chatReadStates].slice(-512),imageDrafts:[...imageDrafts].map(([id, images]) => [id, images.map(image => image.url)]),accumulating:[...accumulating],repositoryMessageStarts:[...repositoryMessageStarts],expanded:[...expanded],histories:[...histories],contexts:[...contexts],drafts:[...drafts],recentStarts:[...recentStarts],selectedSession,query,listScroll:list.scrollTop,repositoryExpanded:[...expandedRepositoryEntries],repositoryHistory:[...repositoryHistoryMode],repositoryStarting:[...repositoryStarting],repositoryDrafts:[...repositoryDrafts],settings:settings.active(),settingsPane:product.querySelector('[data-live-pane][aria-selected="true"]')?.dataset.livePane,
        forms:[...groups.children].map(node=>{const value=preserve(node);if(value){value.focus=null;value.inputs=value.inputs.filter(item=>!node.querySelector(`[data-focus="${CSS.escape(item.key||'')}"]`)?.matches('[type="password"]'));}return [node.dataset.session,value];})};
    }
    function restorePresentation(value){
      if(!value||!Array.isArray(value.expanded))return;
      root.classList.add('engi-initial-render');
      if (Object.hasOwn(value, 'repositoryFilter')) repositorySelection = Array.isArray(value.repositoryFilter) ? new Set(value.repositoryFilter) : null;
      restoreChatReadStates(value.chatReadStates, true);
      for(const [set,items] of [[accumulating,value.accumulating],[expanded,value.expanded],[histories,value.histories],[contexts,value.contexts],[expandedRepositoryEntries,value.repositoryExpanded],[repositoryHistoryMode,value.repositoryHistory]]){set.clear();for(const item of items||[])set.add(item);}
      for (const images of imageDrafts.values()) for (const image of images) URL.revokeObjectURL(image.preview);
      imageDrafts.clear();
      for (const [id, urls] of value.imageDrafts || []) {
        try { addImageUrls(id, urls); } catch { imageErrors.set(id, 'Could not restore image attachments.'); }
      }
      drafts.clear();for(const [id,text] of value.drafts||[])drafts.set(id,text);
      repositoryStarting.clear();for(const id of value.repositoryStarting||[])repositoryStarting.add(id);
      repositoryDrafts.clear();for(const [id,text] of value.repositoryDrafts||[])repositoryDrafts.set(id,text);
      repositoryMessageStarts.clear();for(const [id,start] of value.repositoryMessageStarts||[])repositoryMessageStarts.set(id,start);
      recentStarts.clear();for(const [id,start] of value.recentStarts||[])recentStarts.set(id,start);
      query=value.query||'';setSnapshot(snapshot);
      if(value.selectedSession&&[...snapshot.sessions,...(snapshot.repositoryEntries||[])].some(s=>s.id===value.selectedSession))openSession(value.selectedSession);
      for(const [id,saved] of value.forms||[]){const node=[...groups.children].find(n=>n.dataset.session===id);if(node)restore(node,saved);}
      requestAnimationFrame(()=>{list.scrollTop=value.listScroll||0;});
      if(value.settings){settings.open();if(value.settingsPane)product.querySelector(`[data-live-pane="${CSS.escape(value.settingsPane)}"]`)?.click();}
    }
    function configure(value){
      let geometryChanged = false;
      if (typeof value.detached === 'boolean') {
        geometryChanged = root.classList.contains('engi-preview-detached') !== value.detached;
        root.classList.toggle('engi-preview-detached', value.detached);
        if (options.native) {
          const pin = product.querySelector('[data-command="preview-pin"]');
          const label = value.detached ? 'Pin to menu bar' : 'Detach window from menu bar';
          if (pin.title !== label) pin.title = label;
          if (pin.getAttribute('aria-label') !== label) pin.setAttribute('aria-label', label);
        }
      }
      for (const [field, property] of [
        ['windowControlsInset', '--engi-window-controls-inset'],
        ['windowControlsCenterY', '--engi-window-controls-center-y'],
      ]) {
        if (Number.isFinite(value[field]) && value[field] >= 0) {
          const next = `${value[field]}px`;
          if (root.style.getPropertyValue(property) !== next) {
            root.style.setProperty(property, next);
            geometryChanged = true;
          }
        }
      }
      if (geometryChanged) scheduleLayout();
      if(value.settings===true)settings.open();else if(value.settings===false)settings.close();
      if(Number.isInteger(value.settingsTab))product.querySelectorAll('[data-live-pane]')[value.settingsTab]?.click();
      if(value.clearFocus||value.resignEditing)document.activeElement?.blur();
      if(value.focusSession)reveal(value.focusSession,true);
    }
    function selectedMenuContext() {
      const source = snapshot.sessions.find(row => row.id === selectedSession) ||
        (snapshot.repositoryEntries || []).find(row => row.id === selectedSession);
      const model = [...viewModel.sessions, ...viewModel.repositoryEntries].find(row => row.id === selectedSession);
      return {source, actions:model?.actions?.items || []};
    }
    function applicationMenu() {
      const {source, actions} = selectedMenuContext();
      const items = [];
      for (const action of actions) {
        if (['session', 'session-back'].includes(action.command)) continue;
        if (action.repositoryAction === 'choose_chat') {
          items.push({id:'resume', title:'Resume', enabled:!action.disabled});
        } else {
          items.push({id:`action:${action._key}`, title:action.label, enabled:!action.disabled, separator:Boolean(action.separator)});
        }
      }
      if (source && (source.fullDirectory || source.directory)) {
        items.splice(items[0]?.title === 'Resume' ? 1 : 0, 0, {id:'new-chat', title:'New Chat', enabled:!newBusy});
      }
      if (source) {
        const pin = window.EngiViews.sessionPin(snapshot, source);
        items.push({id:'pin-session', title:pin.pinned ? 'Unpin Session' : 'Pin Session', separator:true});
      }
      const panel = selectedSession ? window.EngiViews.rightPanelModel(snapshot, selectedSession, {tab:rightPanelTab}) : null;
      return {session:items, view:[
        {id:'sessions', title:'Sessions', checked:!selectedSession},
        {id:'chat', title:'Chat', enabled:Boolean(source), checked:Boolean(source) && !compactPullRequest},
        {id:'right-panel', title:'Right Panel', enabled:Boolean(panel?.tabs.length)},
        {id:'right-panel-tabs', title:'Right Panel Tab', enabled:Boolean(panel?.tabs.length), separator:true,
          children:(panel?.tabs || []).map(tab => ({id:`tab:${tab._key}`, title:({'pull-request':'Pull Request',scripts:'Run',agent:'Agent',linear:'Linear'})[tab._key] || tab.label, checked:tab.selected}))},
      ]};
    }
    function performMenuCommand(command) {
      const {source, actions} = selectedMenuContext();
      if (command.id === 'add-repository' && command.directory) {
        return emit({type:'settings',setting:{action:'repository',path:command.directory,add:true}});
      }
      if (command.id === 'quit') return emit({type:'quit'});
      if (command.id === 'sessions') { backToSessions(); return; }
      if (command.id === 'chat' && source) { backToChat(); return; }
      if (command.id === 'right-panel') { openRightPanel(); return; }
      if (command.id.startsWith('tab:')) { openRightPanel(command.id.slice(4)); return; }
      if (!source) return;
      if (command.id === 'new-chat') { createNewConversation(source.fullDirectory || source.directory); return; }
      if (command.id === 'resume' && source.savedSession) {
        return requestRepository({action:'open',candidate:source.id,target:'monitor'});
      }
      if (command.id === 'pin-session') {
        const pin = window.EngiViews.sessionPin(snapshot, source);
        return emit({type:'pin_session',session:pin.pinKey,pinned:!pin.pinned});
      }
      const action = actions.find(item => `action:${item._key}` === command.id);
      if (!action || action.disabled) return;
      const button = [...(sessionNode(selectedSession)?.querySelectorAll('.engi-session-actions button') || [])].find(button =>
        action.command ? button.dataset.command === action.command :
          button.dataset.repositoryAction === action.repositoryAction && button.dataset.target === action.target && button.dataset.operation === action.operation);
      button?.click();
    }
    function destroy() {
      if (imageViewer.open) imageViewer.close();
      if (sourceViewer.open) sourceViewer.close();
      resumeAvailability.dispose();
      clearTimeout(newFolderTimer); ++newFolderLookup;
      if (options.observeChats) {
        document.removeEventListener('visibilitychange', observerVisibilityChanged);
        product.removeEventListener('click', reportObservedChats);
        Promise.resolve(emit({type:'observe_chats',sessions:[]})).catch(() => {});
      }
      closeSessionMenus();
      for (const id of imageDrafts.keys()) discardImageDraft(id);
      window.removeEventListener('resize', dismissMenusForResize);
      window.removeEventListener('resize', positionNewAgentMenu);
      window.removeEventListener('resize', positionEditAgentMenu);
      window.visualViewport?.removeEventListener('resize', dismissMenusForResize);
      destroyed = true;
      screenSwipe = null;
      resetPageDrag();
      pageTransition?.cancel?.();
      document.removeEventListener('pointerdown', dismissRepositoryFilter);
      clearTimeout(scriptPollTimer);
      scriptTerminals.dispose();
      document.removeEventListener('visibilitychange', scriptVisibilityChanged);
      if (initialRenderFrame !== null) cancelAnimationFrame(initialRenderFrame);
      clearTimeout(initialRenderTimer);
      splitResizeObserver.disconnect();
      splitViewport.removeEventListener('change', updateSplitMode);
      root.classList.remove('engi-initial-render', 'engi-session-mode', 'engi-split-mode', 'engi-resizing-split', 'engi-pr-mode');
      for (const id of historyLoads.keys()) clearHistoryLoad(id);
      resize.disconnect();
      chatResize.disconnect();
      toolsResize.disconnect();
      observedToolHeaders.clear();
      updateRightPanel.dispose();
      diffDialog.destroy();
      settings.destroy();
    }

    return {
      applicationMenu,
      performMenuCommand,
      refreshChatObservers() { observedChats = null; reportObservedChats(); },
      presentation,
      restorePresentation,
      configure,
      setSnapshot,
      reveal,
      visibility,
      messageResult,
      showHistory,
      expanded: () => [...expanded],
      destroy,
    };
  }
  window.EngiMonitor = {mount};
})();
