/* Shared settings UI: isolated preview simulation and authenticated production adapter. */
(() => {
  'use strict';
  const esc = value => String(value ?? '').replace(/[&<>"']/g, c => ({'&':'&amp;','<':'&lt;','>':'&gt;','"':'&quot;',"'":'&#39;'}[c]));
  const art = {
    repositories:'<path d="M3 7V5a2 2 0 0 1 2-2h5l2 3h7a2 2 0 0 1 2 2v11a2 2 0 0 1-2 2H5a2 2 0 0 1-2-2V7Z"/>',
    integrations:'<path d="M8 3H3v5a3 3 0 1 1 0 6v7h7a3 3 0 1 1 6 0h5v-7a3 3 0 1 1 0-6V3h-7a3 3 0 1 1-6 0Z"/>',
    general:'<path d="m9 3 1-2h4l1 2 3 2h2l2 4-1 2v3l1 2-2 4h-2l-3 2-1 2h-4l-1-2-3-2H4l-2-4 1-2v-3L2 9l2-4h2Z"/><circle cx="12" cy="12" r="3"/>',
    applications:'<rect x="3" y="3" width="7" height="7" rx="2"/><rect x="14" y="3" width="7" height="7" rx="2"/><rect x="3" y="14" width="7" height="7" rx="2"/><rect x="14" y="14" width="7" height="7" rx="2"/>',
    agents:'<rect x="4" y="6" width="16" height="14" rx="4"/><path d="M12 2v4M1 11v4m22-4v4M8 12h.01M16 12h.01M9 16h6"/>',
    telegram:'<path d="m22 2-7 20-4-9-9-4 20-7ZM11 13 22 2"/>',
    web:'<circle cx="12" cy="12" r="9"/><ellipse cx="12" cy="12" rx="4" ry="9"/><path d="M3 12h18M5 6h14M5 18h14"/>',
    copy:'<rect x="8" y="8" width="12" height="13" rx="2"/><path d="M16 8V5a2 2 0 0 0-2-2H5a2 2 0 0 0-2 2v9a2 2 0 0 0 2 2h3"/>',
    regenerate:'<path d="M20 7a8 8 0 1 0 1 7M20 3v5h-5"/>',
    close:'<path d="m6 6 12 12M6 18 18 6"/>',
    back:'<path d="m14 6-6 6 6 6"/>',
  };
  const tokenDashboardIcon = '<span class="engi-icon engi-token-key" aria-hidden="true"><svg viewBox="0 0 24 24"><circle cx="8" cy="8" r="5"/><path d="m11.5 11.5 9 9M16 16l3-3M19 19l3-3"/></svg></span><span class="engi-icon" aria-hidden="true"><svg viewBox="0 0 24 24"><path d="M7 17 17 7M7 7h10v10"/></svg></span>';
  const icon = name => `<span class="engi-icon" aria-hidden="true"><svg viewBox="0 0 24 24">${art[name]}</svg></span>`;
  function settingsModal(product, screen) {
    const viewport = window.matchMedia('(min-width: 1100px)');
    const previousInert = new Map();
    function sync() {
      for (const [node, inert] of previousInert) node.inert = inert;
      previousInert.clear();
      const modal = !screen.hidden && viewport.matches;
      screen.querySelector('[role="tablist"]')?.setAttribute('aria-orientation', viewport.matches ? 'vertical' : 'horizontal');
      screen.setAttribute('role', modal ? 'dialog' : 'region');
      if (modal) {
        screen.setAttribute('aria-modal', 'true');
        for (const node of screen.parentElement.children) {
          if (node === screen) continue;
          previousInert.set(node, node.inert);
          node.inert = true;
        }
      } else screen.removeAttribute('aria-modal');
    }
    function trapTab(event) {
      if (event.key !== 'Tab' || screen.getAttribute('aria-modal') !== 'true') return;
      const controls = [...screen.querySelectorAll('button, input, select, textarea, a[href], [tabindex]')]
        .filter(node => !node.disabled && node.tabIndex >= 0 && node.getClientRects().length);
      const first = controls[0], last = controls.at(-1);
      if (!first) { event.preventDefault(); screen.focus(); return; }
      if (event.shiftKey && (document.activeElement === first || document.activeElement === screen)) {
        event.preventDefault(); last.focus();
      } else if (!event.shiftKey && (document.activeElement === last || document.activeElement === screen)) {
        event.preventDefault(); first.focus();
      }
    }
    viewport.addEventListener('change', sync);
    screen.addEventListener('keydown', trapTab);
    return {sync, destroy() {
      viewport.removeEventListener('change', sync);
      screen.removeEventListener('keydown', trapTab);
      for (const [node, inert] of previousInert) node.inert = inert;
    }};
  }
  function repositoryMarkup(entries, error, live, draft='', busy=false) {
    const prefix=live?'data-live-action':'data-setting-action';
    return `<h2 class="engi-integration-heading">${icon('repositories')}Repositories</h2><p class="engi-settings-help">Keep a list of local Git repositories on the host computer.</p><div class="engi-repositories">${entries.map(entry=>`<div class="engi-repository" data-render-key="repo:${esc(entry.path)}">${icon('repositories')}<span><strong>${esc(entry.name)}</strong><small>${esc(entry.path)}</small>${entry.lastScannedAt!=null?`<small>${entry.lastScannedAt===0?'Discovering worktrees…':`${entry.worktreesCount||0} worktrees · ${entry.pullRequestsCount!=null?entry.pullRequestsCount+' PRs':'Checking GitHub…'}`}</small>`:''}${entry.inventoryError?`<small>${esc(entry.inventoryError)}</small>`:''}</span><button type="button" class="engi-toggle" ${prefix}="remove-repository" data-path="${esc(entry.path)}" title="Remove from the list" aria-label="Remove ${esc(entry.name)} from the list" ${busy?'disabled':''}>×</button></div>`).join('')||'<p class="engi-settings-help">No repositories added yet.</p>'}</div><form class="engi-repository-form" ${live?'data-live-form="repository"':''}><input data-repository-path data-render-key="repository-path" aria-label="Repository folder path on the host computer" placeholder="Repository folder path" value="${esc(draft)}" maxlength="4096" ${busy?'disabled':''}><button type="submit" class="engi-action" ${busy||!draft.trim()?'disabled':''}>Add</button></form>${error?`<p class="engi-settings-help" role="status">${esc(error)}</p>`:''}`;
  }
  function suggestionMarkup(paths,live) {
    return `<div class="engi-repository-suggestions" data-render-key="repository-suggestions" role="group" aria-label="Folder suggestions">${paths.map(path=>`<button type="button" class="engi-action" ${live?'data-live-action':'data-setting-action'}="complete-repository" data-path="${esc(path)}">${icon('repositories')}<span>${esc(path)}</span></button>`).join('')}</div>`;
  }
  // QR_FIXTURES: valid QR matrices for reserved example addresses, not real pairing credentials.
  const qrFixtures = {"tuna":["111111100110000000111011001111111100000100000100110100010001000001101110101100001010011100001011101101110101110000000110011101011101101110101101001110001101001011101100000101101010000010100001000001111111101010101010101010101111111000000001001001010011101000000000101111100011011001010011101111100000000001101111001010011101101111001011100001011111001110010010110100110000101010111111100101011110011000101001001110001010110011001111010010110110101100111001000111111001111011000110101000011000010011011010111001100100100011000100100101101110100101001011110111001101011001100100010111001011101101101000111110011100101100101110110111001000100100110001111010111110001100110101010000100001110111000110100011101010110001101101001001101101111011100000110110010111110100101001000011010011111000101110100010111010101001010010111111000000000001001010011111010100010101111111100101110101001111101010110100000101011000101100111100011100101110101001101110010010111111000101110101110010101100101110010111101110101010111110001011111100100100000100101000100000101010011100111111101110000111000011110101010", "111111100010000000111011001111111100000100010100110100010001000001101110101100001010011100001011101101110101100100000110011101011101101110101101001110001101001011101100000101101010000010100001000001111111101010101010101010101111111000000001001101010011101000000000101111100011011001010011101111100100000001101111001010011101101111101010100001011111001110010010110110111000111010111111100101011110101010100001001110001010110011001110010000100010101100111001000111110101110010100110101000011000010010011010110001100100100011000100101101101110100101001011110111001001011001000110010111001011101101011010111000000100101100101110110001000000010110110001111010111110111101111101010000100001110111000111101011110110110001101101001001101101111011000000110110010111110101001011001111010011111000101110101010111010101001010010111111000000000001101000011111010100010101111111100101111101001111101010110100000101011010101100111100011100101110101001010110010010111111000101110101110111101100101110010111101110101010011110000011111100100100000100100100100010101010011100111111101111000111000011110101010"],"ngrok":["111111100100010001110001101111111100000100110111111001010001000001101110101001010111111111101011101101110101011001110001011101011101101110101100110101100001001011101100000101011111111001110001000001111111101010101010101010101111111000000001011001100100110000000000101111100000110101001011101111100011011000001100010111011001101101000010100000000100101010010010110000000001110101110001101010011110110101100100100000100011110111000010000010001111110001101111000011001111110000001000010100011111110100001000111111010011101011101100000111101101111001010010110111001011111010011001011011011001101101111100111101000101001110110110110100101011011101101100101101111100111010110110000110010010010011000111100001111010101100111001000101101100110000111110101000011100010101111010010001100100100001100101101000100001010111000010111111000000000001000001010111001100010111111111100000100110100101101010110100000101000111110011111100011111101110101110001000100000111111000101110101001101110011101010011011101110101010010000101111101101100100000100101011010001110001011100111111101001000001011011110101010", "111111100000010001110001101111111100000100100111111001010001000001101110101111010111111111101011101101110101001101110001011101011101101110101101010101100001001011101100000101010111111001110001000001111111101010101010101010101111111000000001010001100100110000000000101111100001110101001011101111100111001000101100010111011001101101000000100110000100101010010010110110010001010101110001101010011110100101100110100000100011110111000001100001000011110001101111000011001111101000001000010100011111110100001001111011010011101011101100001111101101111001010010110111001011101010011011011011011001101101001100111101010101001110110110110110111011111111101100101101111100001101110010111110010010010011000110100000100010101100111001000101100100100000111110100000011100010101111001010101100110100001100101101000100001010111000010111111000000000001100011010111001100010111111111100110110110100101101010110100000101100100110011111100011111101110101010000000100000111111000101110101000100110011101010011011101110101011010000101111101101100100000100100011010001110001011100111111101001000001011011110101010"],"local":["111111101010111011000100101111111100000100101100010001000001000001101110101110110001001110001011101101110100100100000000001101011101101110100011010101010111101011101100000101000010101010100001000001111111101010101010101010101111111000000000110111110111001100000000101000110101010000001011100100101000010010011011001000101011001010110100101111000010000001101001101000101010111010111010100001111001110010100000010101010101000010001001010011011010000000100111111011101000110110111100110000111100001100111001010110000100001010001000000101110010101101010011011101010000111000010011000100011011001001001010111111001111100111101001111111110010001010110100011101111011010101101111010111111110000000001000111000111101010101010001101001111101110011011010101110010001001001010010101101111011011110100101111010111000101010001011111110111000000001010011001101110100010000111111101100100100011000101011111100000100000001111010100100010011101110100100110101000101111110001101110100111111000000000100011010101110101100010100110111100111011100000100111100000000000010011000111111101100111100110010010100101","111111101101111100000011101111111100000100111011010110000101000001101110100100001001110110101011101101110101011000111000110001011101101110101111110010010001101011101100000101000101101101100101000001111111101010101010101010101111111000000001001111001111110100000000100010111011010111001100111111001011010001111100001111101100001101011111110011111010111001010001010100010010100010000010011001000001000001101011010010010010000101001110010001010101000111100000111100010100101111100100001000000100110101000011101110111100110010110000001010100101101010010100011010010111111011110110000011011100001110010011100111111111011111010001000011010010010000001100100101000011010000101000111000111001000111001101010010101010010010010110101110000101101010000010010110101001110001101001010101000011100110011101111101111111101101001100111111111000000001010100001010110100010111111111101000010100100000101011000100000100101001000010011100011011101110101101111010000010111111001101110100110001000111000011011101101110100100101100001111011111100100000100001000111000111010100000111111101010111011110101010011101"],"remote":["111111101011010011111101001111111100000101101010000100111001000001101110100011100011010000101011101101110101001001110010000001011101101110100110111001001100101011101100000100110111000111100101000001111111101010101010101010101111111000000001000101001101011100000000101101110010101001110100101001011011100000100000010011011001101111011111110010101011001011101111011011011011010011000101000010101001111100110101000000100011110011000000100010111100011110000110101010100100101010000111111110101110000000010010100010010001100111011100001111101111001100010100011011100110100011001000101001111111011011001001100110111111001010100110100000101001001010000000010100010010010111100110101000110101000101101100111010111111101110001001100101001011101100110010100011010010011011001000011101010010001100011010101011111101010101010010111110010000000001010010111010111100011000111111101100110010010101101010010100000101001110100010101100011110101110100000101101000111111110111101110101101011000101011100100101101110101100111000000101001101100100000100110110111100000111110001111111101100001101101101000011100","111111100111010011111101001111111100000100110111101001010101000001101110101101010101100110001011101101110101111001110010000001011101101110101000110100100001001011101100000101001101110000010001000001111111101010101010101010101111111000000001101100100010110000000000101111100101011111000010001111100111110000000000010011011001101111000010111111000110100110000010110011111001000101110011110100011111011100111111100000100011110011000110100011010001110011101011000111010110100100010001001000011000110000110001100110010001100111011100100010110010100001111001110110001100000001111100011111001001101101001001100110100111001010100110100111011000100111101101111001111111000001110110010110000011110011011111110000111110101110001001100101100010110000011111001110111111110100111010100011100100111010101100100011111100010101010010111110010000000001011111010111010100010101111111100000000100100011101010100100000101011101100010101100011110101110101011011000101010111111010101110101011101110011101010010011101110101101011000000101001101100100000100010011010001101010011100111111101010111011011011110101010"],"loopback":["111111101110100011100111101111111100000100101000111010110101000001101110100010010010010010101011101101110101000001101101100001011101101110101001111000111000101011101100000101111000011110000101000001111111101010101010101010101111111000000001001101111100111000000000100010111001011000010100111111001111000011100111100000001100001110001100110111000101001111010001010100010011001101001110101001000011101100110101011000111000000111001010000001011000010010110110111100110110111100001010010001000101110111010011011010000011110110011100000010111110001111001100011011110100101011011010001011111100001101111000110001011010111001010001010101101001011101000010010101000001110010101001110010010011000101001101001010001100000111000011111110000010100100101100001110000101110001000011010110111000100001110010110110100100100011110100111111111000000001010011000011010100010110111111101010011111011110101011000100000100011010001100101100011011101110101100000000111000111111001101110100001111010010111011011101101110100111001010110010011110100100000100100000001111110010100000111111101011100100101010000011001","111111101110100011100111101111111100000100111000111010110101000001101110100010010010010010101011101101110101100101101101100001011101101110101010111000111000101011101100000101111000011110000101000001111111101010101010101010101111111000000001001001111100111000000000100010111001011000010100111111001111010011100111100000001100001110101101110011000101001111010001010100000011111101001110101001000011101101110111011000111000100111001011000000010000010010111110111100111110110101101010010001000101110110110010011110000011110110011100001010101111001111001100011011110100101011011010001011111100001101111000110111001010111001010001010101111001011110000010010101000001010101101011000010010011000101001111001000010000000111000011111110001010110101001100001110000101110001000001010010111000100001110010110110100100100011110100111111111000000001110001000011010100010110111111101110010111011110101011000100000100001011001100101100011011101110101010111000111000111111001101110100001111010010111011011101101110100110101010110010011110100100000100101100001111110010100000111111101011100100101010000011001"]};
  window.EngiSettings = {
    mount(product, emit, layout, navigateFocus, live=false, reconcile) {
      if(live)return window.EngiLiveSettings.mount(product,emit,layout,navigateFocus,reconcile);
      const menu=product.querySelector('.engi-menu'),screen=document.createElement('section');
      screen.className='engi-settings-screen';screen.hidden=true;screen.id='engi-settings-screen';screen.tabIndex=-1;
      screen.setAttribute('aria-label','Settings');menu.append(screen);
      const modal=settingsModal(product,screen);
      const gear=product.querySelector('[data-command="settings"]');gear.setAttribute('aria-controls',screen.id);gear.setAttribute('aria-expanded','false');
      const tabs=[['general','General'],['repositories','Repositories'],['integrations','Integrations'],['web','Web']];
      const apps=new Map(),preferences={login:false,animate:true,shortcut:'',applications:{}};
      let pane='general',snapshot={},scroll=0,origin=null,timer=null,agentTimer=null,remoteTimer=null,ngrokTimer=null,tunaTimer=null,destroyed=false;
      let bot='engiairplane_demo_bot',replacing=false,username='engiairplane_demo_bot',tokenDraft='',botStage='idle',botNote='',agentBusy=false,agentNote='';
      const web={running:false,ngrok:'not_configured',ngrokExpanded:false,tokenSaved:false,tokenChanging:false,tokenDraft:'',tuna:'not_configured',tunaExpanded:false,tunaSaved:false,tunaChanging:false,tunaDraft:'',remote:'off',selected:'http://192.0.2.10:8765/',generation:0,deadline:0};
      const button=(label,action,extra='')=>`<button type="button" class="engi-action" data-setting-action="${action}" ${extra}>${label}</button>`;
      const checkbox=(id,label,detail,checked)=>`<label class="engi-setting-row engi-setting-checkbox"><input type="checkbox" data-preference="${id}" ${checked?'checked':''}><span><strong>${label}</strong><small>${detail}</small></span></label>`;
      function general() {
        return `<div class="engi-settings-section">${checkbox('login','Launch at login','Open Engi AIR plane automatically',preferences.login)}${checkbox('animate','Menu bar animation','Animate the eyes while an agent is working',preferences.animate)}</div><div class="engi-setting-row engi-shortcut-row"><span><strong>Keyboard shortcut</strong><small data-shortcut-note>Open the sessions menu from any app</small></span>${button(esc(preferences.shortcut)||'Record shortcut','record','aria-label="Record keyboard shortcut"')}${button('×','clear-shortcut',`aria-label="Clear keyboard shortcut" ${preferences.shortcut?'':'disabled'}`)}</div>`;
      }
      let repositoryDraft='';
      let repositoryEntries=[{name:'Task Board',path:'~/dev/demo/task-board'},{name:'Focus Timer',path:'~/dev/demo/focus-timer'}];
      function repositories() {
        const folders=['~/dev/','~/demo/','~/dev/demo/','~/dev/demo/task-board/','~/dev/demo/focus-timer/','~/dev/demo/expense-tracker/'];
        const query=repositoryDraft.trim(),parent=query.endsWith('/')?query:query.slice(0,query.lastIndexOf('/')+1);
        const paths=query?folders.filter(path=>path.startsWith(query)&&path!==query&&!path.slice(parent.length).replace(/\/$/,'').includes('/')).sort((a,b)=>a.length-b.length||a.localeCompare(b)).slice(0,10):[];
        return repositoryMarkup(repositoryEntries, '', false, repositoryDraft)+suggestionMarkup(paths,false);
      }
      function applications() {
        return `<h2 class="engi-integration-heading">${icon('applications')}Applications</h2><p class="engi-settings-help">Show sessions in the monitor.</p><div class="engi-settings-section">${[...apps.values()].map(app=>`<label class="engi-setting-row engi-setting-app"><img src="${esc(app.icon)}" alt="" width="24" height="24"><strong>${esc(app.name)}</strong><input type="checkbox" role="switch" aria-label="Show ${esc(app.name)} sessions" data-application="${esc(app.id)}" ${preferences.applications[app.id]===false?'':'checked'}></label>`).join('')||'<p class="engi-settings-help">No applications detected yet.</p>'}</div>`;
      }
      function integrations() {
        return `<section class="engi-integration-section" data-render-key="integration-applications">${applications()}</section><section class="engi-integration-section" data-render-key="integration-agents">${agents()}</section><section class="engi-integration-section" data-render-key="integration-github">${github()}</section><section class="engi-integration-section" data-render-key="integration-linear">${linear()}</section><section class="engi-integration-section" data-render-key="integration-telegram">${telegram()}</section>`;
      }
      function linear() {
        return `<h2 class="engi-integration-heading">${icon('integrations')}Linear</h2><p class="engi-settings-help">Connect Linear in the live monitor to read linked tasks and comments.</p>`;
      }
      function github() {
        return `<h2 class="engi-integration-heading">${icon('repositories')}GitHub</h2><p class="engi-settings-help">Connect GitHub in the live monitor to load pull requests, reviews and CI checks.</p>`;
      }
      function agents() {
        return `<h2 class="engi-integration-heading">${icon('agents')}Agents</h2><div class="engi-settings-section"><div class="engi-agent-setting"><div><strong>Codex</strong><span class="engi-agent-ready">✓ Local connection</span></div><p>CLI and older clients connect automatically. Newer VS Code extensions require one-time bridge setup; see the README.</p></div><div class="engi-agent-setting"><div><strong>Claude Code</strong><span class="engi-agent-ready">✓ Hooks installed</span></div><p>Restart Claude Code to load the hooks.</p></div></div><div class="engi-agent-actions"><p class="engi-settings-help" role="status">${esc(agentNote)}</p>${button(agentBusy?'Setting up…':'Check & set up','check-agents',agentBusy?'disabled':'')}</div>`;
      }
      function telegram() {
        if(bot&&!replacing)return `<h2 class="engi-integration-heading">${icon('telegram')}Telegram</h2><p class="engi-settings-help">Connected</p><div class="engi-bot-connected"><strong title="@${esc(bot)}">@${esc(bot)}</strong>${button('Test','test-bot')}${button('Open','open-bot')}</div>${botNote?`<p class="engi-settings-help" role="status">${esc(botNote)}</p>`:''}<div class="engi-settings-actions">${button('Change bot','change-bot')}${button('Unlink bot','unlink-bot')}</div>`;
        const busy=botStage==='checking';
        return `<h2 class="engi-integration-heading">${icon('telegram')}Telegram</h2><p class="engi-settings-intro">Set up your personal Telegram bot in a few simple steps.</p><p class="engi-settings-help">We chose personal Telegram bots over shared ones to protect your privacy. Your bot connects directly to the app running on your Mac, so your conversations never pass through our servers — only Telegram’s.</p><p class="engi-settings-help">Already have a bot? Just paste its token below.</p><div class="engi-settings-step"><strong>1. Open BotFather and send /newbot.</strong>${button('Open','botfather')}</div><div class="engi-settings-section"><h3>2. Choose your bot’s name and username</h3><div class="engi-bot-field"><label for="engi-bot-name">Bot name:</label><input id="engi-bot-name" value="Engi AIR plane" readonly>${button('Copy','copy-name')}</div><div class="engi-bot-field"><label for="engi-bot-user">Bot username:</label><input id="engi-bot-user" value="${esc(username)}" readonly>${button('↻','regenerate','aria-label="Generate another bot username"')}${button('Copy','copy-username')}</div><small>Must be unique. Regenerate if the username is taken.</small></div><form class="engi-bot-form"><h3>3. Copy the token from BotFather and paste it below.</h3><p class="engi-settings-help">Find it in BotFather’s last message.</p><div class="engi-bot-token"><input type="password" autocomplete="off" aria-label="Bot token" placeholder="Paste the entire token from BotFather" value="${esc(tokenDraft)}" required ${busy?'disabled':''}>${button('Paste','paste-token',busy?'disabled':'')}</div><small>Your bot token will be stored securely in macOS Keychain.</small>${bot?'<p class="engi-settings-help">Your current bot stays connected until you start the new bot.</p>':''}<p class="engi-bot-status engi-settings-help" role="status">${esc(botNote)}</p><div class="engi-settings-actions engi-bot-actions"><button type="submit" class="engi-action" ${busy?'disabled':''}>Connect</button>${botStage==='waiting'?button('Open bot','activate-bot'):''}${bot||replacing||botStage!=='idle'?button('Cancel','cancel-bot'):''}</div></form>`;
      }
      function urls() {return [...(web.remote==='connected'?['https://monitor-preview.example/']:[]),...(web.ngrok==='connected'?['https://ngrok-preview.example/']:[]),...(web.tuna==='connected'?['https://tuna-preview.example/']:[]),'http://192.0.2.10:8765/','http://127.0.0.1:8765/'];}
      function qrMarkup() {
        // These two demo codes alternate only to illustrate renewal, not to implement authentication.
        const grid=qrFixtures[web.selected.includes('tuna-preview')?'tuna':web.selected.includes('ngrok-preview')?'ngrok':web.selected.startsWith('https:')?'remote':web.selected.includes('127.0.0.1')?'loopback':'local'][web.generation%2],size=Math.sqrt(grid.length);
        const cells=[];for(let i=0;i<grid.length;i++)if(grid[i]==='1')cells.push(`M${i%size+4} ${Math.floor(i/size)+4}h1v1h-1z`);
        return `<svg class="engi-web-qr" viewBox="0 0 ${size+8} ${size+8}" role="img" aria-label="Demo pairing QR code for ${esc(web.selected)}"><rect width="100%" height="100%" fill="white"/><path d="${cells.join('')}" fill="black"/></svg>`;
      }
      function accessRow(name,url,status,provider='') {
        const available=urls().includes(url);
        const disclosure=provider?`<button type="button" class="engi-${provider}-disclosure" data-setting-action="toggle-${provider}" aria-label="${web[provider+'Expanded']?'Collapse':'Expand'} ${name} settings" aria-expanded="${web[provider+'Expanded']}" aria-controls="engi-${provider}-details"><span class="engi-icon" aria-hidden="true"><svg viewBox="0 0 24 24"><path d="${web[provider+'Expanded']?'m6 9 6 6 6-6':'m9 6 6 6-6 6'}"/></svg></span></button>`:'';
        return `<div class="engi-web-route"><label title="${available?esc(url):esc(name)}"><input type="radio" name="engi-web-address" ${available?`data-web-address="${esc(url)}"`:'disabled'} ${available&&web.selected===url?'checked':''}><span>${name}</span></label>${disclosure}<small class="${provider?'engi-'+provider+'-status':''}">${status}</small></div>`;
      }
      function tunaPane() {
        const caption=web.tuna==='connected'?'ready':web.tuna==='starting'?'connecting…':web.tuna==='failed'?'connection failed':'not configured';
        const editingToken=!web.tunaSaved||web.tunaChanging;
        const tokenDetails=editingToken?`<form class="engi-tuna-token"><div class="engi-tuna-token-label"><label for="engi-tuna-token">API key:</label>${web.tunaChanging?button('Cancel','cancel-tuna-token'):''}</div><div class="engi-tuna-token-row"><input id="engi-tuna-token" type="password" autocomplete="off" aria-label="Tuna API key" aria-describedby="engi-tuna-storage" placeholder="Paste API key" value="${esc(web.tunaDraft)}"><button type="button" class="engi-action engi-tuna-dashboard" data-setting-action="tuna-dashboard" aria-label="Open tuna dashboard in browser" title="Get your API key from the Tuna dashboard">${tokenDashboardIcon}</button>${button('Connect','connect-tuna',web.tuna==='starting'||!web.tunaDraft.trim()?'disabled':'')}</div><small id="engi-tuna-storage" class="engi-tuna-storage">Will be stored securely in macOS Keychain</small></form>`:`<div class="engi-tuna-saved"><span>API key: <span class="engi-tuna-storage-status">stored securely in macOS Keychain</span></span>${button('Change','change-tuna-token')}${web.tuna==='failed'?button('Reconnect','connect-tuna'):''}</div>`;
        const tuna=`<section class="engi-tuna-section">${accessRow('Tuna','https://tuna-preview.example/',caption,'tuna')}<div id="engi-tuna-details" ${web.tunaExpanded?'':'hidden'}>${tokenDetails}${web.tuna==='failed'?'<small class="engi-settings-help" role="status">Tuna connection failed. Check your account and network, then reconnect.</small>':''}</div></section>`;
        return tuna;
      }
      function webPane() {
        const remote=web.selected.startsWith('https:');
        const selectedProvider=web.selected.includes('tuna-preview')?'Tuna':web.selected.includes('ngrok-preview')?'ngrok':'Cloudflare';
        const header=`<div class="engi-web-title"><h2>Web access</h2><input type="checkbox" role="switch" data-web="running" aria-label="Enable web access" ${web.running?'checked':''}></div><p class="engi-settings-intro">Open your monitor in a browser on your phone.</p>`;
        if(!web.running)return header;
        const caption=web.ngrok==='connected'?'ready':web.ngrok==='starting'?'connecting…':web.ngrok==='failed'?'connection failed':'not configured';
        const editingToken=!web.tokenSaved||web.tokenChanging;
        const tokenDetails=editingToken?`<form class="engi-ngrok-token"><div class="engi-ngrok-token-label"><label for="engi-ngrok-token">Token:</label>${web.tokenChanging?button('Cancel','cancel-ngrok-token'):''}</div><div class="engi-ngrok-token-row"><input id="engi-ngrok-token" type="password" autocomplete="off" aria-label="ngrok authtoken" aria-describedby="engi-ngrok-storage" placeholder="Paste token" value="${esc(web.tokenDraft)}"><button type="button" class="engi-action engi-ngrok-dashboard" data-setting-action="ngrok-dashboard" aria-label="Open ngrok dashboard in browser" title="Get your authtoken from the ngrok dashboard">${tokenDashboardIcon}</button>${button('Connect','connect-ngrok',web.ngrok==='starting'||!web.tokenDraft.trim()?'disabled':'')}</div><small id="engi-ngrok-storage" class="engi-ngrok-storage">Will be stored securely in macOS Keychain</small></form>`:`<div class="engi-ngrok-saved"><span>Token: <span class="engi-ngrok-storage-status">stored securely in macOS Keychain</span></span>${button('Change','change-ngrok-token')}${web.ngrok==='failed'?button('Reconnect','connect-ngrok'):''}</div>`;
        const ngrok=`<section class="engi-ngrok-section">${accessRow('ngrok','https://ngrok-preview.example/',caption,'ngrok')}<div id="engi-ngrok-details" ${web.ngrokExpanded?'':'hidden'}>${tokenDetails}${web.ngrok==='failed'?'<small class="engi-settings-help" role="status">ngrok connection failed. Check your account and network, then reconnect.</small>':''}</div></section>`;
        return `${header}<div class="engi-web-addresses" role="group" aria-label="Connection method">${ngrok}${tunaPane()}${accessRow('Cloudflare','https://monitor-preview.example/',web.remote==='connected'?'ready':'connecting…')}${accessRow('Local network','http://192.0.2.10:8765/','ready')}${accessRow('This computer','http://127.0.0.1:8765/','ready')}</div><div class="engi-web-link-panel"><div class="engi-web-link-row"><a class="engi-web-link-url" href="${esc(web.selected)}#pair=preview-only-${web.generation%2?'b':'a'}" data-setting-action="open-web" title="${esc(web.selected)}">${esc(web.selected)}</a><button type="button" class="engi-ngrok-disclosure engi-web-link-icon" data-setting-action="copy-web" aria-label="Copy link" title="Copy link">${icon('copy')}</button></div><div class="engi-web-countdown"><progress max="120" value="120" aria-label="Pairing link time remaining"></progress><span data-web-remaining>120 sec</span><button type="button" class="engi-ngrok-disclosure engi-web-link-icon" data-setting-action="renew-web" aria-label="Generate new QR code" title="Generate new QR code">${icon('regenerate')}</button></div></div><div class="engi-web-pairing"><div>${qrMarkup()}</div><div class="engi-web-instructions"><p>${remote?'Scan with your phone’s camera.<br><br>Works outside your Wi-Fi. Traffic passes through '+selectedProvider+'.<br><br>The QR code renews automatically.':'Scan with your phone’s camera.<br><br>Same Wi-Fi network required.<br><br>Single-use link. The QR code renews automatically.'}</p></div></div><div class="engi-web-footer"><p class="engi-settings-help">0 paired browsers</p><small>Turning Web access off disconnects all browsers and stops the tunnels.</small></div>`;
      }
      function versionStatus() {
        const release=snapshot.versions?.available;
        if(release&&/^https:\/\/github\.com\/(?:melsomino|engi-air)\/engi-airplane\/releases\/tag\/[^/?#]+$/.test(release.url||''))return `<a href="${esc(release.url)}" data-setting-action="open-release">${esc(release.version)} available</a>`;
        return `<span title="${snapshot.versions?.checked_at!=null?'Up to date':'Not checked yet'}">${esc(snapshot.versions?.current||snapshot.version||'')}${snapshot.versions?.checked_at!=null?' ✓':''}</span>`;
      }
      function render(focusTab=false) {
        if(destroyed)return;
        screen.innerHTML=`<header class="engi-settings-header">${button(icon('back')+'Sessions','back','aria-label="Back to sessions"')}<button type="button" class="engi-icon-button engi-settings-close" data-setting-action="back" aria-label="Close settings">${icon('close')}</button><span>Settings</span><small class="engi-settings-version">${versionStatus()}</small></header><nav class="engi-settings-tabs" role="tablist" aria-orientation="${window.matchMedia('(min-width: 1100px)').matches?'vertical':'horizontal'}" aria-label="Settings sections">${tabs.map(([id,title])=>`<button type="button" role="tab" id="engi-settings-tab-${id}" data-pane="${id}" aria-controls="engi-settings-content" aria-selected="${pane===id}" tabindex="${pane===id?0:-1}">${icon(id)}<span>${title}</span></button>`).join('')}</nav><div class="engi-settings-body" id="engi-settings-content" role="tabpanel" aria-labelledby="engi-settings-tab-${pane}">${({general,repositories,integrations,web:webPane})[pane]()}<p class="engi-settings-feedback" role="status" aria-live="polite"></p></div>`;
        if(focusTab)screen.querySelector(`[data-pane="${pane}"]`).focus({preventScroll:true});
        updateCountdown();layout();
      }
      function feedback(text) {const node=screen.querySelector('.engi-settings-feedback');if(node)node.textContent=text;layout();}
      function notify() {emit({type:'preferences',preferences:structuredClone(preferences)});}
      function renewWeb() {web.generation++;web.deadline=performance.now()+120000;}
      function updateCountdown() {
        if(screen.hidden||pane!=='web'||!web.running)return;
        const seconds=Math.max(0,Math.ceil((web.deadline-performance.now())/1000));
        if(!seconds){renewWeb();render();return;}
        const progress=screen.querySelector('.engi-web-countdown progress'),remaining=screen.querySelector('[data-web-remaining]');
        if(progress)progress.value=Math.min(120,(web.deadline-performance.now())/1000);
        if(remaining)remaining.textContent=`${seconds} sec`;
      }
      const clock=setInterval(updateCountdown,250);
      function close() {
        if(screen.hidden)return;screen.hidden=true;modal.sync();product.classList.remove('is-settings');gear.setAttribute('aria-expanded','false');
        product.querySelector('.engi-list').inert=false;product.querySelector('.engi-list').scrollTop=scroll;layout();origin?.focus({preventScroll:true});
      }
      function finishBot() {bot=username||'engiairplane_demo_bot';replacing=false;botStage='idle';tokenDraft='';botNote='';if(pane==='integrations')render();}
      screen.addEventListener('click',event=>{
        const tab=event.target.closest('[data-pane]');if(tab){pane=tab.dataset.pane;screen.scrollTop=0;render(true);return;}
        const control=event.target.closest('[data-setting-action]');if(!control||control.disabled)return;const action=control.dataset.settingAction;
        if(action==='back')close();
        if(action==='open-release'){event.preventDefault();emit({type:'link',url:control.href});}
        if(action==='complete-repository'){repositoryDraft=control.dataset.path;render();screen.querySelector('[data-repository-path]')?.focus();}
        if(action==='remove-repository'){repositoryEntries=repositoryEntries.filter(entry=>entry.path!==control.dataset.path);render();}
        if(action==='clear-shortcut'){preferences.shortcut='';notify();render();}
        if(action==='record'){control.textContent='Press shortcut…';control.dataset.recording='true';screen.querySelector('[data-shortcut-note]').textContent='Press a shortcut. Escape cancels.';}
        if(action==='change-bot'){replacing=true;botStage='idle';botNote='';tokenDraft='';render();}
        if(action==='cancel-bot'){clearTimeout(timer);botStage='idle';botNote='';tokenDraft='';replacing=false;render();}
        if(action==='unlink-bot'){clearTimeout(timer);bot=null;replacing=false;botStage='idle';botNote='';tokenDraft='';render();}
        if(action==='regenerate'){username=`engiairplane_demo_${Math.random().toString(36).slice(2,6)}_bot`;screen.querySelector('#engi-bot-user').value=username;}
        if(action==='copy-name'||action==='copy-username')emit({type:'copy',text:action==='copy-name'?'Engi AIR plane':username});
        if(action==='paste-token') {
          const fallback=()=>feedback('Use Command-V or Control-V to paste your token.');
          if(!window.EngiNative?.readClipboard&&!navigator.clipboard?.readText)fallback();else (window.EngiNative?.readClipboard?window.EngiNative.readClipboard():navigator.clipboard.readText()).then(text=>{tokenDraft=text;const input=screen.querySelector('.engi-bot-token input');if(input){input.value=text;input.focus();}}).catch(fallback);
        }
        if(action==='check-agents'){agentBusy=true;agentNote='Checking agents…';render();clearTimeout(agentTimer);agentTimer=setTimeout(()=>{agentBusy=false;agentNote='Setup complete.';if(pane==='integrations')render();},800);}
        if(action==='test-bot'){botNote='Test notification sent.';render();}
        if(action==='open-bot'||action==='botfather')feedback(action==='botfather'?'Telegram → BotFather → /newbot (preview).':'Bot opened (preview).');
        if(action==='activate-bot'){clearTimeout(timer);finishBot();}
        if(action==='toggle-ngrok'){web.ngrokExpanded=!web.ngrokExpanded;render();}
        if(action==='ngrok-dashboard')emit({type:'link',url:'https://dashboard.ngrok.com/get-started/your-authtoken'});
        if(action==='change-ngrok-token'){web.tokenChanging=true;web.tokenDraft='';render();screen.querySelector('#engi-ngrok-token')?.focus();}
        if(action==='cancel-ngrok-token'){web.tokenChanging=false;web.tokenDraft='';render();}
        if(action==='connect-ngrok'){
          const value=web.tokenDraft.trim();
          if(!value&&(!web.tokenSaved||web.tokenChanging)){feedback('Enter your ngrok authtoken.');return;}
          web.tokenSaved=true;web.tokenChanging=false;web.tokenDraft='';web.ngrok='starting';render();clearTimeout(ngrokTimer);
          ngrokTimer=setTimeout(()=>{web.ngrok=value==='invalid'?'failed':'connected';if(web.ngrok==='connected')web.selected='https://ngrok-preview.example/';renewWeb();if(pane==='web')render();},800);
        }
        if(action==='toggle-tuna'){web.tunaExpanded=!web.tunaExpanded;render();}
        if(action==='tuna-dashboard')emit({type:'link',url:'https://my.tuna.am/api_keys?lang=en'});
        if(action==='change-tuna-token'){web.tunaChanging=true;web.tunaDraft='';render();screen.querySelector('#engi-tuna-token')?.focus();}
        if(action==='cancel-tuna-token'){web.tunaChanging=false;web.tunaDraft='';render();}
        if(action==='connect-tuna'){
          const value=web.tunaDraft.trim();
          if(!value&&(!web.tunaSaved||web.tunaChanging)){feedback('Enter your Tuna API key.');return;}
          web.tunaSaved=true;web.tunaChanging=false;web.tunaDraft='';web.tuna='starting';render();clearTimeout(tunaTimer);
          tunaTimer=setTimeout(()=>{web.tuna=value==='invalid'?'failed':'connected';if(web.tuna==='connected')web.selected='https://tuna-preview.example/';renewWeb();if(pane==='web')render();},800);
        }
        if(action==='renew-web'){renewWeb();render();}
        if(action==='open-web'){event.preventDefault();emit({type:'link',url:`${web.selected}#pair=preview-only-${web.generation%2?'b':'a'}`});}
        if(action==='copy-web')emit({type:'copy',text:`${web.selected}#pair=preview-only-${web.generation%2?'b':'a'}`});
      });
      screen.addEventListener('change',event=>{
        const input=event.target;
        if(input.dataset.preference)preferences[input.dataset.preference]=input.checked;
        if(input.dataset.application)preferences.applications[input.dataset.application]=input.checked;
        if(input.dataset.preference||input.dataset.application)notify();
        if(input.dataset.web==='running'){
          web.running=input.checked;clearTimeout(remoteTimer);clearTimeout(ngrokTimer);clearTimeout(tunaTimer);web.selected='http://192.0.2.10:8765/';
          web.remote=web.running?'starting':'off';
          if(web.running){
            renewWeb();
            remoteTimer=setTimeout(()=>{web.remote='connected';web.selected='https://monitor-preview.example/';renewWeb();if(pane==='web')render();},800);
          } else {web.deadline=0;web.ngrok='not_configured';web.tuna='not_configured';}
          if(web.running&&web.tokenSaved){web.ngrok='starting';ngrokTimer=setTimeout(()=>{web.ngrok='connected';web.selected='https://ngrok-preview.example/';renewWeb();if(pane==='web')render();},800);}
          if(web.running&&web.tunaSaved){web.tuna='starting';tunaTimer=setTimeout(()=>{web.tuna='connected';web.selected='https://tuna-preview.example/';renewWeb();if(pane==='web')render();},800);}
          render();
        }
        if(input.dataset.webAddress){web.selected=input.dataset.webAddress;render();}
      });
      screen.addEventListener('input',event=>{if(event.target.hasAttribute('data-repository-path')){repositoryDraft=event.target.value;event.target.form.querySelector('[type="submit"]').disabled=!repositoryDraft.trim();const next=document.createElement('div');next.innerHTML=repositories();screen.querySelector('.engi-repository-suggestions')?.replaceWith(next.querySelector('.engi-repository-suggestions'));}if(event.target.matches('.engi-bot-token input'))tokenDraft=event.target.value;if(event.target.matches('.engi-ngrok-token input')&&(!web.tokenSaved||web.tokenChanging)){web.tokenDraft=event.target.value;const connect=screen.querySelector('[data-setting-action="connect-ngrok"]');if(connect)connect.disabled=web.ngrok==='starting'||!web.tokenDraft.trim();}if(event.target.matches('.engi-tuna-token input')&&(!web.tunaSaved||web.tunaChanging)){web.tunaDraft=event.target.value;const connect=screen.querySelector('[data-setting-action="connect-tuna"]');if(connect)connect.disabled=web.tuna==='starting'||!web.tunaDraft.trim();}});
      screen.addEventListener('submit',event=>{
        event.preventDefault();event.stopPropagation();if(event.target.matches('.engi-repository-form')){const path=repositoryDraft.trim();if(path&&!repositoryEntries.some(entry=>entry.path===path))repositoryEntries.push({name:path.split('/').filter(Boolean).at(-1),path});repositoryDraft='';render();return;}if(event.target.matches('.engi-tuna-token')){screen.querySelector('[data-setting-action="connect-tuna"]').click();return;}if(event.target.matches('.engi-ngrok-token')){screen.querySelector('[data-setting-action="connect-ngrok"]').click();return;}if(botStage==='checking')return;
        tokenDraft=screen.querySelector('.engi-bot-token input').value;
        if(!/^\d{6,}:[\w-]{20,}$/.test(tokenDraft.trim())){botNote='Invalid token. Paste the entire token from BotFather.';render();return;}
        botStage='checking';botNote='Checking token…';render();clearTimeout(timer);
        timer=setTimeout(()=>{botStage='waiting';botNote='Waiting for bot activation…';if(pane==='integrations'){render();feedback('Bot opened (preview). Start it to finish connecting.');}},800);
      });
      screen.addEventListener('keydown',event=>{
        if(event.target.dataset.recording){
          if(event.key==='Escape'){event.preventDefault();render();}
          else if((event.metaKey||event.ctrlKey||event.altKey)&&!['Meta','Control','Alt','Shift'].includes(event.key)){event.preventDefault();preferences.shortcut=[event.ctrlKey?'⌃':'',event.altKey?'⌥':'',event.shiftKey?'⇧':'',event.metaKey?'⌘':'',event.key.toUpperCase()].join('');notify();render();}
          else if(!['Meta','Control','Alt','Shift'].includes(event.key))screen.querySelector('[data-shortcut-note]').textContent='Use Command, Control or Option with another key.';
          event.stopPropagation();return;
        }
        if(event.key==='Escape'){event.preventDefault();close();}
        if(event.key==='Tab'){
          const targets=[...screen.querySelectorAll('button:not(:disabled),input:not(:disabled)')].filter(node=>node.tabIndex>=0&&node.getClientRects().length);
          if(event.shiftKey&&event.target===targets[0]){event.preventDefault();targets.at(-1)?.focus();}
          else if(!event.shiftKey&&(event.target===targets.at(-1)||event.target===screen)){event.preventDefault();targets[0]?.focus();}
        }
        if(navigateFocus?.(event,screen)){event.stopPropagation();return;}
        if(event.target.closest('[role="tab"]')&&['Home','End'].includes(event.key)){
          event.preventDefault();let at=tabs.findIndex(([id])=>id===pane);at=event.key==='Home'?0:event.key==='End'?tabs.length-1:(at+(event.key==='ArrowRight'?1:tabs.length-1))%tabs.length;pane=tabs[at][0];render(true);
        }
        event.stopPropagation();
      });
      return {
        open(){if(!screen.hidden)return;origin=gear;scroll=product.querySelector('.engi-list').scrollTop;product.classList.add('is-settings');product.querySelector('.engi-list').inert=true;screen.hidden=false;modal.sync();screen.scrollTop=0;gear.setAttribute('aria-expanded','true');render();screen.focus({preventScroll:true});},
        close,
        update(value){snapshot=value;if(value.preferences)Object.assign(preferences,structuredClone(value.preferences));apps.clear();for(const app of value.applications||value.sessions.map(s=>({id:s.appId,name:s.app,icon:s.icon})))apps.set(app.id,app);},
        active:()=>!screen.hidden,
        destroy(){destroyed=true;clearTimeout(timer);clearTimeout(agentTimer);clearTimeout(remoteTimer);clearTimeout(ngrokTimer);clearTimeout(tunaTimer);clearInterval(clock);modal.destroy();screen.remove();},
      };
    },
  };

  // Production adapter. It uses monitor snapshots and authenticated commands;
  // none of the synthetic timers, account data or QR fixtures above are used.
  window.EngiLiveSettings = {
    mount(product, emit, layout, navigateFocus, reconcile) {
      const screen=document.createElement('section'),gear=product.querySelector('[data-command="settings"]');
      screen.className='engi-settings-screen';screen.hidden=true;screen.tabIndex=-1;screen.setAttribute('aria-label','Settings');
      product.querySelector('.engi-menu').append(screen);
      const modal=settingsModal(product,screen);
      const tabs=[['general','General'],['repositories','Repositories'],['integrations','Integrations'],['web','Web']];
      let snapshot={},pane='general',signature='',busy=false,note='',report=null,selected='',deadline=0,timer=null,destroyed=false,listScroll=0;
      let providerOpen=new Set(),providerEditing=new Set();
      const drafts={bot:'',ngrok:'',tuna:'',github:'',linear:'',linearClient:null,repository:''};
      let repositoryPaths=[],repositoryLookupTimer,repositoryLookupSerial=0;
      let username='engiairplane_'+Math.random().toString(36).slice(2,8)+'_bot';
      const settings=()=>snapshot.settings;
      const button=(label,action,extra='',key=action)=>`<button type="button" class="engi-action" data-render-key="live:${esc(key)}" data-live-action="${action}" ${busy?'disabled':''} ${extra}>${label}</button>`;
      const check=(id,label,detail,value,disabled=false)=>`<label class="engi-setting-row engi-setting-checkbox"><input type="checkbox" data-live-preference="${id}" ${value?'checked':''} ${busy||disabled?'disabled':''}><span><strong>${label}</strong><small>${detail}</small></span></label>`;
      const iconButton=(name,action,label)=>`<button type="button" class="engi-toggle engi-web-link-icon" data-live-action="${action}" data-render-key="live:${action}" title="${label}" aria-label="${label}" ${busy?'disabled':''}>${icon(name)}</button>`;
      const link=(url,label,className='')=>`<a class="${className}" href="${esc(url)}" target="_blank" rel="noopener noreferrer">${label}</a>`;
      function general() {
        const s=settings();
        return `<div class="engi-settings-section">${check('login','Launch at login','Open Engi AIR plane automatically on the host computer',s.login==='Enabled',!s.capabilities?.login||s.login==='Unavailable')}${check('animation','Menu bar animation','Animate the eyes while an agent is working',s.animation)}</div><div class="engi-setting-row"><span><strong>Keyboard shortcut</strong><small>${window.EngiNative?'Open the sessions menu from any app.':esc(s.shortcutLabel||'Not configured')+' — change this shortcut on the host computer.'}</small></span>${window.EngiNative?`<button type="button" class="engi-action" data-live-action="shortcut-record">${esc(s.shortcutLabel||'Record shortcut')}</button><button type="button" class="engi-action" data-live-action="shortcut-clear" aria-label="Clear shortcut" ${s.shortcut?'':'disabled'}>×</button>`:''}</div>${s.login==='RequiresApproval'?'<p class="engi-settings-help">Approve Launch at login in the host computer’s system settings.</p>':''}`;
      }
      function repositories() { return repositoryMarkup(settings().repositories||[],settings().repositoriesError,true,drafts.repository,busy)+suggestionMarkup(repositoryPaths,true); }
      function applications() {
        return `<h2 class="engi-integration-heading">${icon('applications')}Applications</h2><p class="engi-settings-help">Show sessions in the monitor.</p><div class="engi-settings-section">${settings().applications.map(app=>`<label class="engi-setting-row engi-setting-app">${app.icon?`<img src="${esc(app.icon)}" width="24" height="24" alt="">`:''}<strong>${esc(app.name)}</strong><input type="checkbox" role="switch" data-live-app="${esc(app.id)}" aria-label="Show ${esc(app.name)} sessions" ${app.enabled?'checked':''} ${busy?'disabled':''}></label>`).join('')||'<p class="engi-settings-help">No applications detected yet.</p>'}</div>`;
      }
      function integrations() {
        return `<section class="engi-integration-section" data-render-key="integration-applications">${applications()}</section><section class="engi-integration-section" data-render-key="integration-agents">${agents()}</section><section class="engi-integration-section" data-render-key="integration-github">${github()}</section><section class="engi-integration-section" data-render-key="integration-linear">${linear()}</section><section class="engi-integration-section" data-render-key="integration-telegram">${telegram()}</section>`;
      }
      function linear() {
        const connection = settings().linear || {};
        const clientId = drafts.linearClient ?? connection.clientId ?? '';
        const waiting = connection.authorizing === true;
        const status = waiting ? 'Waiting for Linear sign-in…' : connection.connected
          ? `Connected${connection.name ? ' as ' + esc(connection.name) : ''}` : 'Connect Linear to read tasks and comments.';
        return `<h2 class="engi-integration-heading">${icon('integrations')}Linear</h2>
          <p class="engi-settings-help">${status}</p>
          ${connection.error ? `<p class="engi-settings-help" role="status">${esc(connection.error)}</p>` : ''}
          <div class="engi-settings-actions">
            ${button(waiting ? 'Waiting for sign-in…' : 'Sign in with Linear', 'linear-oauth', busy || waiting ? 'disabled' : '')}
            ${waiting ? button('Cancel', 'linear-cancel', busy ? 'disabled' : '') : ''}
            ${connection.connected && !waiting ? button('Disconnect', 'linear-disconnect', busy ? 'disabled' : '') : ''}
          </div>
          <p class="engi-settings-help">${window.EngiNative ? 'Sign-in opens in your browser.' : 'Complete sign-in in the browser on the host computer.'} Only read access is requested.</p>
          <details class="engi-linear-oauth-setup" ${connection.clientId ? '' : 'open'}>
            <summary>OAuth application setup</summary>
            <p class="engi-settings-help">Register an OAuth application in Linear → Settings → Administration → API.
              Use this exact redirect URI: <code>http://localhost:43821/oauth/linear/callback</code>.
              Enter its public Client ID below. No client secret is needed.</p>
            <input type="text" autocomplete="off" data-live-linear-client data-render-key="linear-client-id"
              value="${esc(clientId)}" aria-label="Linear OAuth Client ID" placeholder="OAuth Client ID" maxlength="256" ${busy || waiting ? 'disabled' : ''}>
          </details>
          <details><summary>Use a personal API key instead</summary>
            <form data-live-form="linear"><div class="engi-provider-form">
              <input type="password" autocomplete="new-password" data-live-secret="linear" data-render-key="linear-token"
                aria-label="Linear API key" placeholder="Linear personal API key" maxlength="4096" ${busy || waiting ? 'disabled' : ''}>
              <button type="submit" class="engi-action" ${busy || waiting || !drafts.linear.trim() ? 'disabled' : ''}>Connect</button>
            </div></form>
          </details>
          <p class="engi-settings-help">Credentials are stored in the host computer’s system keychain.</p>`;
      }
      function github() {
        const connection = settings().github || {};
        const status = connection.connected
          ? `Connected${connection.login ? ' as @' + esc(connection.login) : ''}`
          : 'Connect GitHub to load pull requests, reviews and CI checks.';
        return `
          <h2 class="engi-integration-heading">${icon('repositories')}GitHub</h2>
          <p class="engi-settings-help">${status}</p>
          ${connection.error ? `<p class="engi-settings-help" role="status">${esc(connection.error)}</p>` : ''}
          <form data-live-form="github">
            <div class="engi-bot-token">
              <input type="password" autocomplete="new-password" data-live-secret="github"
                data-render-key="github-token" aria-label="GitHub token"
                placeholder="GitHub personal access token" maxlength="4096" ${busy ? 'disabled' : ''}>
              <button type="submit" class="engi-action" ${busy || !drafts.github.trim() ? 'disabled' : ''}>Connect</button>
            </div>
          </form>
          <div class="engi-settings-actions">
            ${button('Import from GitHub CLI', 'github-import', busy ? 'disabled' : '')}
            ${connection.connected ? button('Disconnect', 'github-disconnect', busy ? 'disabled' : '') : ''}
          </div>
          <p class="engi-settings-help">Tokens are stored in the host computer’s system keychain.
            GitHub CLI runs only when you choose Import.</p>`;
      }
      function agents() {
        const s=settings();
        return `<h2 class="engi-integration-heading">${icon('agents')}Agents</h2><div class="engi-settings-section">${s.agents.map(agent=>`<div class="engi-agent-setting"><div><strong>${esc(agent.name)}</strong><span class="${agent.failed?'':'engi-agent-ready'}">${esc(agent.status)}</span></div><p>${esc(agent.detail||agent.next)}</p></div>`).join('')||'<p class="engi-settings-help">No agents detected yet.</p>'}</div><p class="engi-settings-help" role="status">${esc(s.agentNote||'')}</p>${s.capabilities?.setup?button(s.agentBusy?'Checking…':'Check & set up','setup',s.agentBusy?'disabled':''):'<p class="engi-settings-help">Set up agents on the host computer.</p>'}`;
      }
      function botURL() {
        const bot=settings().telegram;
        return /^https:\/\/t\.me\//.test(bot.link||'')?bot.link:bot.username?'https://t.me/'+encodeURIComponent(bot.username):null;
      }
      function telegram() {
        const bot=settings().telegram;
        if(bot.connected&&!bot.settingUp)return `<h2 class="engi-integration-heading">${icon('telegram')}Telegram</h2><p class="engi-settings-help">Connected</p><div class="engi-bot-connected"><strong>@${esc(bot.username)}</strong>${button('Test','bot-test')}${botURL()?link(botURL(),'Open'):''}</div><p class="engi-settings-help">${esc(bot.text||'')}</p><div class="engi-settings-actions">${button('Change bot','bot-begin')}${button('Unlink bot','bot-disconnect')}</div>`;
        const status=/^(not connected|not configured|disabled)$/i.test(bot.text||'')?'':bot.text;
        return `<h2 class="engi-integration-heading">${icon('telegram')}Telegram</h2><p class="engi-settings-intro">Set up your personal Telegram bot in a few simple steps.</p><p class="engi-settings-help">Your bot connects directly to the app on your computer. Conversations never pass through our servers — only Telegram’s.</p><p class="engi-settings-help">Already have a bot? Paste its token below.</p><div class="engi-settings-step"><strong>1. Open BotFather and send /newbot.</strong>${link('https://t.me/BotFather?text=%2Fnewbot','Open')}</div><h3>2. Choose your bot’s name and username</h3><div class="engi-bot-field"><label>Bot name:</label><input value="Engi AIR plane" readonly>${button('Copy','copy-name')}</div><div class="engi-bot-field"><label>Bot username:</label><input value="${esc(username)}" readonly>${button('↻','regenerate','aria-label="Generate bot username"')}${button('Copy','copy-user')}</div><h3>3. Copy the token from BotFather and paste it below.</h3><p class="engi-settings-help">Find it in BotFather’s last message.</p><form data-live-form="bot"><div class="engi-bot-token"><input type="password" autocomplete="new-password" data-live-secret="bot" data-render-key="bot-token" ${busy?'disabled':''} aria-label="Bot token" placeholder="Paste the entire token from BotFather" value="${esc(drafts.bot)}" maxlength="4096">${button('Paste','paste-bot')}</div><small>The token is stored securely on the host computer.</small>${bot.connected?'<p class="engi-settings-help">Your current bot stays connected until you start the new bot.</p>':''}<p class="engi-settings-help">${esc(status||'')}</p><div class="engi-settings-actions"><button type="submit" class="engi-action" ${busy||!drafts.bot.trim()?'disabled':''}>Connect</button>${bot.settingUp?button('Cancel','bot-cancel'):''}${bot.settingUp&&botURL()?link(botURL(),'Open bot'):''}</div></form>`;
      }
      function qr() {
        const urls=report?.urls||[],index=urls.indexOf(selected),matrix=report?.qrMatrices?.[index];
        if(!matrix?.length)return '<p class="engi-settings-help">Create a new QR code to connect another browser.</p>';
        const size=matrix.length,cells=[];
        matrix.forEach((row,y)=>{for(let x=0;x<row.length;x++)if(row[x]==='1')cells.push(`M${x+4} ${y+4}h1v1h-1z`);});
        return `<svg class="engi-web-qr" viewBox="0 0 ${size+8} ${size+8}" aria-label="Pairing QR code" role="img"><rect width="100%" height="100%" fill="white"/><path d="${cells.join('')}" fill="black"/></svg>`;
      }
      function provider(name,title) {
        const data=report?.[name]||{},status=data.status||'not_configured',open=providerOpen.has(name),editing=providerEditing.has(name)||!data.tokenSaved;
        return `<section class="engi-web-addresses engi-${name}-section"><div class="engi-web-route"><span>${title}</span><button type="button" class="engi-${name}-disclosure" data-live-provider="${name}" aria-expanded="${open}" aria-controls="engi-${name}-details" aria-label="${open?'Collapse':'Expand'} ${title}"><span class="engi-icon" aria-hidden="true"><svg viewBox="0 0 24 24"><path d="${open?'m6 9 6 6 6-6':'m9 6 6 6-6 6'}"/></svg></span></button><small>${esc(status==='connected'?'ready':status.replaceAll('_',' '))}</small></div>${open?`<div id="engi-${name}-details">${data.error?`<p class="engi-settings-help">${esc(data.error)}</p>`:''}${editing?`<form class="engi-${name}-token" data-live-form="${name}"><label class="engi-${name}-token-label">Token</label><div class="engi-${name}-token-row"><input type="password" data-live-secret="${name}" data-render-key="${name}-token" ${busy?'disabled':''} autocomplete="new-password" aria-label="${title} token" value="${esc(drafts[name])}" placeholder="Paste token" maxlength="4096">${link(name==='ngrok'?'https://dashboard.ngrok.com/get-started/your-authtoken':'https://tuna.am/',tokenDashboardIcon,'engi-action engi-'+name+'-dashboard')}<button type="submit" class="engi-action" ${busy||!drafts[name].trim()?'disabled':''}>Connect</button></div><p class="engi-settings-help">Will be stored securely on the host computer.</p></form>`:`<p class="engi-settings-help">Token stored securely on the host computer. ${button('Change',`change-${name}`)}${status==='failed'?button('Reconnect',`reconnect-${name}`):''}</p>`}</div>`:''}</section>`;
      }
      function webPane() {
        const urls=report?.urls||[];
        if(report?.running===false)return '<h2>Web access is off</h2><p class="engi-settings-help">Turn it back on from the host computer.</p>';
        return `<div class="engi-setting-row engi-live-web-enable"><strong>Web access</strong><input type="checkbox" role="switch" data-live-web="stop" checked aria-label="Web access" ${busy?'disabled':''}></div><p class="engi-settings-help">Open your monitor in another browser.</p>${report?`${provider('ngrok','ngrok')}${provider('tuna','Tuna')}<div class="engi-web-addresses"><div class="engi-web-route"><span>Cloudflare</span><small>${esc(report.tunnel?.status==='connected'?'ready':report.tunnel?.status||'unavailable')}</small>${report.tunnel?.status==='failed'?button('Reconnect','cloudflare'):''}</div></div><div class="engi-settings-section engi-web-addresses">${urls.map(url=>`<label class="engi-web-route"><input type="radio" name="live-address" data-live-url="${esc(url)}" ${url===selected?'checked':''}><span>${esc(url)}</span><small>${url.includes('127.0.0.1')?'This computer':url.startsWith(report?.ngrok?.url||'!')?'ngrok tunnel':url.startsWith(report?.tuna?.url||'!')?'Tuna tunnel':url.startsWith(report?.tunnel?.url||'!')?'Cloudflare tunnel':'Local network'}</small></label>`).join('')}</div><div class="engi-web-link-panel"><div class="engi-web-link-row">${selected?link(report.pairingLinks?.[urls.indexOf(selected)]||selected,esc(selected),'engi-web-link-url'):''}${iconButton('copy','copy-link','Copy pairing link')}</div><div class="engi-web-countdown"><progress max="120" value="120"></progress><span data-live-seconds></span>${iconButton('regenerate','new-qr','New QR code')}</div></div><div class="engi-web-pairing">${qr()}<p class="engi-settings-help">Scan with your phone’s camera. The QR code renews automatically.</p></div><p class="engi-settings-help">${report.devices?.length||0} paired browsers</p>${(report.devices||[]).map(device=>`<div class="engi-setting-row"><span>${esc(device.name)}</span>${button('Revoke','revoke',`data-device="${device.id}"`,`revoke:${device.id}`)}</div>`).join('')}`:'<p class="engi-settings-help">Loading web access…</p>'}<p class="engi-settings-help">Turning Web access off disconnects all browsers and stops the tunnels. Turn it back on from the host computer.</p>`;
      }
      function textEditing(){return screen.contains(document.activeElement)&&document.activeElement.matches('input:not([type="checkbox"]):not([type="radio"])');}
      function syncToggles() {
        const s=settings();if(!s)return;
        for(const input of screen.querySelectorAll('[data-live-preference]'))input.checked=input.dataset.livePreference==='login'?s.login==='Enabled':s.animation;
        for(const input of screen.querySelectorAll('[data-live-app]'))input.checked=!!s.applications.find(app=>app.id===input.dataset.liveApp)?.enabled;
      }
      function render() {
        if(screen.hidden||destroyed)return;
        const next=document.createElement('div');
        next.innerHTML=`<header class="engi-settings-header" data-render-key="live-header">${button(icon('back')+' Sessions','back')}<button type="button" class="engi-icon-button engi-settings-close" data-live-action="back" data-render-key="live:close" aria-label="Close settings">${icon('close')}</button><span>Settings</span><small>${esc(snapshot.version||'')}</small></header><nav class="engi-settings-tabs" data-render-key="live-tabs" role="tablist" aria-orientation="${window.matchMedia('(min-width: 1100px)').matches?'vertical':'horizontal'}" aria-label="Settings sections">${tabs.map(([id,title])=>`<button type="button" data-live-pane="${id}" data-render-key="live-tab:${id}" id="engi-live-tab-${id}" role="tab" aria-selected="${id===pane}" aria-controls="engi-live-panel">${icon(id)}<span>${title}</span></button>`).join('')}</nav><div class="engi-settings-body" id="engi-live-panel" data-render-key="live-pane:${pane}" role="tabpanel" aria-labelledby="engi-live-tab-${pane}">${settings()?({general,repositories,integrations,web:webPane})[pane]():'<p class="engi-settings-help">Settings are unavailable. Update and restart the monitor on the host computer.</p>'}<p class="engi-settings-feedback" role="status">${esc(note||settings()?.error||'')}</p></div>`;
        if(reconcile)reconcile(screen,next);else screen.replaceChildren(...next.childNodes);
        for(const input of screen.querySelectorAll('[data-live-secret]'))if(input!==document.activeElement)input.value=drafts[input.dataset.liveSecret];
        updateCountdown();layout();
      }
      function updateCountdown() {
        if(screen.hidden||pane!=='web'||!report)return;
        const seconds=Math.max(0,Math.ceil((deadline-performance.now())/1000));
        const progress=screen.querySelector('progress'),label=screen.querySelector('[data-live-seconds]');
        if(progress)progress.value=Math.min(120,seconds);if(label)label.textContent=seconds+' sec';
      }
      async function command(setting) {
        if(busy)return null;
        busy=true;note='';render();
        try {const result=await emit({type:'settings',setting});if(result===false||result==null)throw Error('Could not apply settings.');return result;}
        catch(error){note=error.message;syncToggles();return null;}
        finally{busy=false;if(!destroyed)render();}
      }
      function lookupRepository() {
        clearTimeout(repositoryLookupTimer);const serial=++repositoryLookupSerial,query=drafts.repository;
        repositoryPaths=[];screen.querySelector('.engi-repository-suggestions')?.replaceChildren();
        if(!query.trim())return;
        repositoryLookupTimer=setTimeout(async()=>{
          if(destroyed||serial!==repositoryLookupSerial||screen.hidden||pane!=='repositories')return;
          try {
            const result=await emit({type:'settings',setting:{action:'repository_suggestions',query}});
            if(destroyed||serial!==repositoryLookupSerial||screen.hidden||pane!=='repositories'||drafts.repository!==query)return;
            repositoryPaths=result?.query===query&&Array.isArray(result.paths)?result.paths.slice(0,10):[];
            render();
          } catch { /* Folder browsing is optional; Add still reports validation errors. */ }
        },200);
      }
      async function webCommand(operation,extra={}) {
        const data=await command({action:'web',control:{operation,...extra}});
        if(!data||destroyed)return;
        report=data;
        if(!report.urls?.includes(selected))selected=report.urls?.find(url=>url===location.origin+'/')||report.urls?.[0]||'';
        deadline=performance.now()+1000*(report.pairingExpiresIn||0);render();
      }
      function close() {clearTimeout(repositoryLookupTimer);++repositoryLookupSerial;repositoryPaths=[];screen.hidden=true;modal.sync();product.classList.remove('is-settings');product.querySelector('.engi-list').inert=false;product.querySelector('.engi-list').scrollTop=listScroll;gear.setAttribute('aria-expanded','false');drafts.bot=drafts.ngrok=drafts.tuna=drafts.github=drafts.linear='';for(const field of screen.querySelectorAll('[data-live-secret]')){field.value='';field.removeAttribute('value');}gear.focus({preventScroll:true});layout();}
      screen.addEventListener('click',async event=>{
        const tab=event.target.closest('[data-live-pane]');if(tab){pane=tab.dataset.livePane;screen.scrollTop=0;note='';render();if(pane==='web')await webCommand('pair');return;}
        const disclosure=event.target.closest('[data-live-provider]');if(disclosure){const name=disclosure.dataset.liveProvider;providerOpen.has(name)?providerOpen.delete(name):providerOpen.add(name);render();return;}
        const control=event.target.closest('[data-live-action]');if(!control||control.disabled)return;const action=control.dataset.liveAction;
        if(action==='back'){close();return;}
        if(action==='complete-repository'){drafts.repository=control.dataset.path;repositoryPaths=[];render();const input=screen.querySelector('[data-repository-path]');if(input){input.value=drafts.repository;input.focus();}lookupRepository();}
        if(action==='remove-repository')await command({action:'repository',path:control.dataset.path,add:false});
        if(action==='setup')await command({action:'setup'});
        if(action==='github-import'||action==='github-disconnect'){
          const result=await command({action:'github',operation:action==='github-import'?'import':'disconnect'});
          if(result?.github){snapshot.settings.github=result.github;render();}
        }
        if(action==='linear-oauth'){
          const clientId = drafts.linearClient?.trim() || settings().linear?.clientId;
          if (!clientId) {
            note = 'Enter the public Client ID of your registered Linear OAuth application below.';
            render();
            const setup = screen.querySelector('.engi-linear-oauth-setup');
            if (setup) setup.open = true;
            const input = screen.querySelector('[data-live-linear-client]');
            input?.focus({preventScroll:true});
            input?.scrollIntoView({block:'center',behavior:'smooth'});
            return;
          }
          const result = await command({action:'linear_oauth',client_id:clientId || null});
          if(result?.linear){drafts.linearClient=null;snapshot.settings.linear=result.linear;render();}
        }
        if(action==='linear-cancel'){
          const result = await command({action:'linear',operation:'cancel'});
          if(result?.linear){snapshot.settings.linear=result.linear;render();}
        }
        if(action==='linear-disconnect'){
          const result=await command({action:'linear',operation:'disconnect'});
          if(result?.linear){snapshot.settings.linear=result.linear;render();}
        }
        if(action.startsWith('bot-'))await command({action:'telegram',operation:action.slice(4)});
        if(action==='regenerate'){username='engiairplane_'+Math.random().toString(36).slice(2,8)+'_bot';render();}
        if(action==='copy-name'||action==='copy-user')emit({type:'copy',text:action==='copy-name'?'Engi AIR plane':username});
        if(action==='shortcut-record'){window.EngiNative.recordShortcut();return;}
        if(action==='shortcut-clear'){emit({type:'preference',name:'shortcutClear'});return;}
        if(action==='paste-bot'){try{drafts.bot=await (window.EngiNative?.readClipboard?window.EngiNative.readClipboard():navigator.clipboard.readText());render();}catch{note='Paste the token directly into the field.';render();}}
        if(action==='new-qr')await webCommand('pair');
        if(action==='cloudflare')await webCommand('cloudflare');
        if(action==='copy-link'){const index=report?.urls?.indexOf(selected);emit({type:'copy',text:report?.pairingLinks?.[index]||selected});}
        if(action==='revoke')await webCommand('revoke',{id:Number(control.dataset.device)});
        for(const name of ['ngrok','tuna']){
          if(action===`change-${name}`){providerEditing.add(name);render();}
          if(action===`reconnect-${name}`)await webCommand(name);
        }
      });
      screen.addEventListener('input',event=>{if(event.target.hasAttribute('data-repository-path')){drafts.repository=event.target.value;event.target.form.querySelector('[type="submit"]').disabled=busy||!drafts.repository.trim();lookupRepository();}const name=event.target.dataset.liveSecret;if(name){drafts[name]=event.target.value;const submit=event.target.closest('form').querySelector('[type="submit"]');if(submit)submit.disabled=busy||!drafts[name].trim();}});
      screen.addEventListener('change',async event=>{
        const input=event.target;
        if(input.dataset.livePreference)await command({action:input.dataset.livePreference,enabled:input.checked});
        if(input.dataset.liveApp)await command({action:'application',id:input.dataset.liveApp,enabled:input.checked});
        if(input.dataset.liveUrl){selected=input.dataset.liveUrl;render();}
        if(input.dataset.liveWeb==='stop'&&!input.checked)await webCommand('stop');
      });
      screen.addEventListener('input', event => {
        if (!event.target.matches('[data-live-linear-client]')) return;
        drafts.linearClient = event.target.value;
        const connect = screen.querySelector('[data-live-action="linear-oauth"]');
        if (connect) connect.disabled = busy || settings().linear?.authorizing;
      });
      screen.addEventListener('submit',async event=>{
        event.preventDefault();event.stopPropagation();const name=event.target.dataset.liveForm;if(!name||!drafts[name].trim()||busy)return;
        if(name==='repository'){await command({action:'repository',path:drafts.repository.trim(),add:true});}
        else if(name==='github'){
          const result=await command({action:'github',operation:'connect',token:drafts.github.trim()});
          if(result?.github){drafts.github='';snapshot.settings.github=result.github;}
        }
        else if(name==='linear'){
          const result=await command({action:'linear',operation:'connect',token:drafts.linear.trim()});
          if(result?.linear){drafts.linear='';snapshot.settings.linear=result.linear;}
        }
        else if(name==='bot'){const result=await command({action:'telegram',operation:'connect',token:drafts.bot.trim()});if(result)drafts.bot='';}
        else {await webCommand(name,{token:drafts[name].trim()});if(!note){drafts[name]='';providerEditing.delete(name);}}
        render();
      });
      screen.addEventListener('keydown',event=>{if(event.key==='Escape'){event.preventDefault();close();}else navigateFocus?.(event,screen);event.stopPropagation();});
      timer=setInterval(()=>{
        if(screen.hidden||pane!=='web'||busy||!report?.running||!settings()||note)return;
        updateCountdown();
        if(deadline<=performance.now())webCommand('pair');
        else if([report.tunnel,report.ngrok,report.tuna].some(provider=>['starting','connecting'].includes(provider?.status))&&!textEditing())webCommand('status');
      },1000);
      return {
        active:()=>!screen.hidden,
        open(){listScroll=product.querySelector('.engi-list').scrollTop;product.classList.add('is-settings');product.querySelector('.engi-list').inert=true;screen.hidden=false;modal.sync();gear.setAttribute('aria-expanded','true');render();screen.focus({preventScroll:true});if(pane==='web')webCommand('pair');},
        close,
        update(value){snapshot=value;const next=JSON.stringify(value.settings);if(next!==signature){signature=next;if(!textEditing()){render();syncToggles();}}},
        destroy(){destroyed=true;clearTimeout(repositoryLookupTimer);++repositoryLookupSerial;clearInterval(timer);drafts.bot=drafts.ngrok=drafts.tuna=drafts.github=drafts.linear='';modal.destroy();screen.remove();},
      };
    },
  };

})();
