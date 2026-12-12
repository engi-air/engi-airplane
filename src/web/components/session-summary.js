/* Compact session card used only by the split index. */
(() => {
  'use strict';
  window.EngiViews.createSessionSummary = function createSessionSummary(environment) {
    const {equal, updatePart} = window.EngiViews.core;
    const updateHeader = window.EngiViews.createSessionHeader(environment, {summary: true});
    const updateApproval = window.EngiViews.createApproval(environment);
    const updateAgents = window.EngiViews.createAgentChips({rows:true, updateApproval});
    let shapeId = 0;
    function addSelectionShape(root) {
      const svg = document.createElementNS('http://www.w3.org/2000/svg', 'svg');
      const id = `engi-card-${++shapeId}`;
      svg.classList.add('engi-card-selection');
      svg.setAttribute('aria-hidden', 'true');
      svg.innerHTML = `<defs>
        <linearGradient id="${id}-request" x1="0" y1="0" x2="1" y2="0"><stop class="engi-card-request-start"/><stop class="engi-card-request-end" offset="1"/></linearGradient>
        <filter id="${id}-shadow" x="-80%" y="-80%" width="260%" height="260%" color-interpolation-filters="sRGB">
          <feComponentTransfer in="SourceAlpha" result="silhouette"><feFuncA type="discrete" tableValues="0 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1"/></feComponentTransfer>
          <feGaussianBlur in="silhouette" stdDeviation="12"/><feOffset dy="12" result="blur"/>
          <feComposite in="blur" in2="silhouette" operator="out" result="outside"/>
          <feFlood flood-color="#05020f" flood-opacity=".34"/><feComposite in2="outside" operator="in" result="shadow"/>
          <feMerge><feMergeNode in="shadow"/><feMergeNode in="SourceGraphic"/></feMerge>
        </filter></defs><path class="engi-card-shape" filter="url(#${id}-shadow)"/>`;
      svg.style.setProperty('--engi-request-fill', `url(#${id}-request)`);
      root.prepend(svg);
      const observer = new ResizeObserver(() => {
        if (!svg.isConnected) { observer.disconnect(); return; }
        const width = root.offsetWidth, height = root.offsetHeight;
        if (!width || !height) return;
        const right = width - 1, middle = height / 2, bottom = height - 1;
        svg.setAttribute('viewBox', `0 0 ${width + 14} ${height}`);
        svg.querySelector('path').setAttribute('d', `M 12 .5 H ${right - 12} Q ${right} .5 ${right} 12 V ${middle - 25} C ${right} ${middle - 18} ${right + 1} ${middle - 13} ${right + 5} ${middle - 9} L ${right + 14} ${middle} L ${right + 5} ${middle + 9} C ${right + 1} ${middle + 13} ${right} ${middle + 18} ${right} ${middle + 25} V ${bottom - 12} Q ${right} ${bottom} ${right - 12} ${bottom} H 12 Q .5 ${bottom} .5 ${bottom - 12} V 12 Q .5 .5 12 .5 Z`);
      });
      observer.observe(root);
    }
    return function update(root, model, previous = null) {
      if (equal(model, previous)) return;
      if (previous && model.id !== previous.id) previous = null;
      updateHeader(root, model, previous);
      if (!root.querySelector(':scope > .engi-card-selection')) addSelectionShape(root);
      root.dataset.component = 'session-summary';
      updatePart(root, 'summary-request', model.agents?.length ? null : model.approval || null,
        previous?.approval, updateApproval);
      updatePart(root, 'folder-agents', model.agents?.length ? model.agents : null,
        previous?.agents, updateAgents);
    };
  };
})();
