// Add draggable reveal boundaries to Pierre's ordinary, virtualized separators.
export const contextSeparatorHeight = 24;
export const contextCSS = `
[data-separator]:not([data-separator="simple"]) { height: ${contextSeparatorHeight}px; }
[data-separator][data-expand-index] { position: relative; overflow: visible; }
[data-engi-empty-context], [data-engi-single-line-context] { visibility: hidden; pointer-events: none; }
[data-engi-gap] > [data-separator-wrapper] { display: none !important; }
[data-engi-gap-bar] {
  position: absolute; inset: 0 auto 0 var(--engi-context-left, 0px); width: var(--engi-context-width, 100cqi); z-index: 3;
  display: flex; align-items: center; padding: 0; margin: 0; border: 0;
  border-radius: 0; text-align: left; cursor: pointer; user-select: none;
  background: color-mix(in srgb, var(--diffs-bg) 92%, #fff);
  color: color-mix(in srgb, var(--diffs-fg) 82%, var(--diffs-bg));
  font: 13px/1.3 system-ui, sans-serif; white-space: nowrap;
}
[data-engi-gap-bar]:focus-visible { outline: 1px solid #299bff; outline-offset: -1px; }
[data-engi-gap-icon] { width: 52px; flex: 0 0 52px; display: flex; justify-content: center; }
[data-engi-gap-icon] svg { width: 16px; height: 20px; }
[data-engi-gap-label] { overflow: hidden; text-overflow: ellipsis; padding-right: 12px; }
[data-engi-reveal] {
  position: absolute; left: var(--engi-context-left, 0px); width: var(--engi-context-width, 100cqi); height: 14px; z-index: 4;
  cursor: ns-resize; touch-action: none; user-select: none; outline: none;
}
[data-engi-edge="top"] { top: -7px; }
[data-engi-edge="bottom"] { bottom: -7px; }
[data-engi-reveal]::after {
  content: ''; position: absolute; left: 0; right: 0; top: 5px; height: 4px;
  background: #007acc; opacity: 0;
}
[data-engi-reveal][data-hover]::after, [data-engi-reveal][data-active]::after { opacity: 1; }
[data-engi-reveal]:focus-visible { outline: 1px solid #299bff; outline-offset: -1px; }
[data-column-number] { position: relative; padding-left: calc(1ch + 18px); }
[data-disable-line-numbers] [data-column-number] { padding-left: 18px; }
[data-engi-collapse-region] {
  position: absolute; left: 0; top: 0; width: 18px; height: 20px; z-index: 4;
  display: flex; align-items: center; justify-content: center;
  border: 0; padding: 0; border-radius: 3px; cursor: pointer;
  background: transparent; color: var(--diffs-fg-number);
}
[data-engi-collapse-region]:hover, [data-engi-collapse-region]:focus-visible {
  background: color-mix(in srgb, var(--diffs-bg) 85%, var(--diffs-fg)); color: var(--diffs-fg);
}
[data-engi-collapse-region] svg { width: 12px; height: 18px; }
[data-line-type="context-expanded"] {
  background-color: color-mix(in srgb, currentColor 10%, transparent);
}
`;

export function createContextControls(container, callbacks) {
  let gesture, hover, hoverPoint, frame, pendingAnchor, geometryFrame, activeShadow, suppressClick = false, clickTimer;
  let anchorQueued = false, contextHydrated = false;
  const listeners = [];
  const columns = new Set();
  function updateGeometry() {
    geometryFrame = undefined;
    if (!activeShadow) return;
    for (const column of activeShadow.querySelectorAll('[data-code]')) {
      const gutter = column.querySelector('[data-gutter]');
      const content = column.querySelector('[data-content]');
      if (!gutter || !content) continue;
      const gutterBounds = gutter.getBoundingClientRect();
      const viewport = column.getBoundingClientRect();
      // Wrapped split columns use display:contents, so their two grid cells
      // supply the bounds. Scrolling columns use their visible viewport.
      const edgeStyle = getComputedStyle(viewport.width ? column : gutter);
      const endStyle = getComputedStyle(viewport.width ? column : content);
      const left = (viewport.width ? viewport.left : gutterBounds.left) + parseFloat(edgeStyle.borderLeftWidth);
      const right = (viewport.width ? viewport.right : content.getBoundingClientRect().right) - parseFloat(endStyle.borderRightWidth);
      for (const [name, value] of [
        ['--engi-context-left', `${left - gutterBounds.left - parseFloat(getComputedStyle(gutter).borderLeftWidth)}px`],
        ['--engi-context-width', `${right - left}px`],
      ]) {
        if (gutter.style.getPropertyValue(name) !== value) gutter.style.setProperty(name, value);
      }
      if (!columns.has(column)) {
        columns.add(column);
        column.addEventListener('scroll', scheduleGeometry, {passive: true});
      }
    }
    refreshHover();
    for (const column of columns) if (!column.isConnected) {
      column.removeEventListener('scroll', scheduleGeometry); columns.delete(column);
    }
  }
  function commitAnchor() {
    anchorQueued = false;
    if (!pendingAnchor || !contextHydrated || !activeShadow) return;
    const anchor = pendingAnchor;
    pendingAnchor = undefined;
    const grip = [...activeShadow.querySelectorAll(`[data-expand-index="${anchor.hunk}"] [data-engi-reveal="${anchor.direction}"]`)].find(grip => matchesBoundary(anchor, grip));
    if (!grip) { callbacks.scrollBy(0); return; }
    const sign = anchor.edge === 'top' ? 1 : -1;
    const desiredY = anchor.boundaryY + sign * anchor.count * anchor.lineHeight;
    callbacks.scrollBy(grip.getBoundingClientRect().top + 7 - desiredY);
  }
  function scheduleAnchor() {
    if (anchorQueued) return;
    anchorQueued = true;
    // A microtask runs after Pierre's entire synchronous render/scroll repair,
    // before this frame is painted. A separate rAF exposes intermediate rows.
    queueMicrotask(commitAnchor);
  }
  function scheduleGeometry() {
    if (!geometryFrame) geometryFrame = requestAnimationFrame(updateGeometry);
  }
  const resizeObserver = new ResizeObserver(scheduleGeometry);
  resizeObserver.observe(container);

  function listen(type, handler) {
    container.addEventListener(type, handler, true);
    listeners.push([type, handler]);
  }
  function gripFrom(event) {
    return event.composedPath().find(node => node instanceof Element && node.hasAttribute('data-engi-reveal'));
  }
  function collapseFrom(event) {
    return event.composedPath().find(node => node instanceof Element && node.hasAttribute('data-engi-collapse-region'));
  }
  function clearHover() { hoverPoint = undefined; hover = undefined; paintHover(); }
  function trackHover(event) {
    if (gesture || event.pointerType === 'touch') { clearHover(); return; }
    hoverPoint = {x: event.clientX, y: event.clientY};
    refreshHover();
  }
  function refreshHover() {
    const hit = hoverPoint && activeShadow?.elementFromPoint(hoverPoint.x, hoverPoint.y);
    const grip = hit instanceof Element ? hit.closest('[data-engi-reveal]') : null;
    hover = grip ? {hunk: grip.parentElement.dataset.expandIndex, direction: grip.dataset.engiReveal, column: columnOf(grip)} : undefined;
    paintHover();
  }
  function toggleFrom(event) {
    return event.composedPath().find(node => node instanceof Element && node.hasAttribute('data-engi-gap-bar'));
  }
  function columnOf(element) {
    const column = element.closest('[data-code]');
    if (column?.hasAttribute('data-additions')) return 'additions';
    if (column?.hasAttribute('data-deletions')) return 'deletions';
    return 'unified';
  }
  function matchesBoundary(state, grip) {
    return Boolean(state && String(state.hunk) === grip.parentElement.dataset.expandIndex
      && state.direction === grip.dataset.engiReveal && state.column === columnOf(grip));
  }
  function stop(event) { event.preventDefault(); event.stopImmediatePropagation(); }
  function update() {
    frame = undefined;
    if (!gesture || !gesture.dragged) return;
    const sign = gesture.edge === 'top' ? 1 : -1;
    const count = Math.max(-gesture.opened, Math.round(sign * (gesture.y - gesture.startY) / gesture.lineHeight));
    if (count === gesture.count) return;
    const previousCount = gesture.count;
    gesture.count = count;
    pendingAnchor = {...gesture};
    callbacks.resize(gesture.baseline, gesture.hunk, gesture.direction, count, previousCount);
  }
  function finish(event, cancel = false, intercept = true) {
    if (!gesture || (event.pointerId != null && event.pointerId !== gesture.pointerId)) return;
    if (intercept) stop(event);
    if (frame) { cancelAnimationFrame(frame); frame = undefined; }
    if (cancel) {
      if (gesture.count) {
        const previousCount = gesture.count;
        gesture.count = 0;
        pendingAnchor = {...gesture};
        callbacks.resize(gesture.baseline, gesture.hunk, gesture.direction, 0, previousCount);
      }
    }
    else if (gesture.dragged) update();
    else callbacks.expand(gesture.hunk, gesture.direction);
    const pointerId = gesture.pointerId;
    gesture = undefined; clearHover();
    callbacks.endDrag(Boolean(pendingAnchor));
    callbacks.decorate();
    if (container.hasPointerCapture?.(pointerId)) container.releasePointerCapture(pointerId);
    suppressClick = true;
    clearTimeout(clickTimer);
    clickTimer = setTimeout(() => { suppressClick = false; }, 0);
  }
  function paintHover() {
    for (const host of container.querySelectorAll('diffs-container')) {
      for (const grip of host.shadowRoot?.querySelectorAll('[data-engi-reveal]') || []) {
        grip.toggleAttribute('data-hover', matchesBoundary(hover, grip));
      }
    }
  }
  listen('pointerover', trackHover);
  listen('pointerleave', clearHover);
  const outsideMove = event => { if (hover && !container.contains(event.target)) clearHover(); };
  const onBlur = event => { clearHover(); if (gesture) finish(event, true, false); };
  document.addEventListener('pointermove', outsideMove, true);
  window.addEventListener('blur', onBlur);
  listen('pointerdown', event => {
    if (collapseFrom(event)) { stop(event); return; }
    const grip = gripFrom(event);
    if (!grip || event.button !== 0 || gesture) return;
    stop(event);
    pendingAnchor = undefined; clearHover();
    const separator = grip.parentElement;
    const row = separator.getRootNode().querySelector('[data-line]');
    const lineHeight = row ? parseFloat(getComputedStyle(row).lineHeight) : 20;
    const baseline = callbacks.snapshot(Number(separator.dataset.expandIndex), grip.dataset.engiReveal);
    gesture = {pointerId: event.pointerId, column: columnOf(grip), hunk: Number(separator.dataset.expandIndex),
      direction: grip.dataset.engiReveal, edge: grip.dataset.engiEdge, boundaryY: grip.getBoundingClientRect().top + 7, startY: event.clientY, y: event.clientY,
      lineHeight: Number.isFinite(lineHeight) ? lineHeight : 20,
      count: 0, dragged: false, opened: baseline.opened, baseline: baseline.operations};
    try { container.setPointerCapture(event.pointerId); } catch { /* Synthetic test events have no active pointer. */ }
    callbacks.decorate();
  });
  listen('pointermove', event => {
    if (!gesture) { trackHover(event); return; }
    if (event.pointerId !== gesture.pointerId) return;
    stop(event);
    gesture.y = event.clientY;
    if (Math.abs(gesture.y - gesture.startY) >= 4) gesture.dragged = true;
    if (!frame) frame = requestAnimationFrame(update);
  });
  listen('pointerup', event => finish(event));
  listen('pointercancel', event => finish(event, true));
  listen('lostpointercapture', event => finish(event, true));
  const cancelOnEscape = event => { if (event.key === 'Escape' && gesture) finish(event, true); };
  document.addEventListener('keydown', cancelOnEscape, true);
  listen('keydown', event => {
    const grip = gripFrom(event);
    if (!grip || !['Enter', ' '].includes(event.key)) return;
    stop(event);
    callbacks.expand(Number(grip.parentElement.dataset.expandIndex), grip.dataset.engiReveal);
  });
  listen('click', event => {
    const fold = collapseFrom(event);
    if (fold) { stop(event); clearHover(); callbacks.collapseRegion(Number(fold.dataset.engiCollapseRegion)); return; }
    const grip = gripFrom(event), toggle = toggleFrom(event);
    if (!grip && !toggle && !suppressClick) return;
    stop(event);
    if (toggle && !suppressClick) callbacks.expand(Number(toggle.parentElement.dataset.expandIndex), 'both', Infinity);
    if (grip && !suppressClick) callbacks.expand(Number(grip.parentElement.dataset.expandIndex), grip.dataset.engiReveal);
  });
  function decorateExpandedRegions(shadow) {
    const keep = new Set();
    for (const region of callbacks.expandedRegions()) {
      for (const column of shadow.querySelectorAll('[data-code]')) {
        const line = column.hasAttribute('data-deletions') ? region.oldLine : region.newLine;
        const content = column.querySelector(`[data-content] [data-line="${line}"][data-line-type="context-expanded"]`);
        if (!content) continue;
        const row = column.querySelector(`[data-gutter] [data-line-index="${content.dataset.lineIndex}"]`);
        if (!row) continue;
        let button = row.querySelector('[data-engi-collapse-region]');
        if (!button) {
          button = document.createElement('button'); button.type = 'button';
          button.innerHTML = '<svg viewBox="0 0 16 24" fill="none" stroke="currentColor" stroke-width="1.5" aria-hidden="true"><path d="m4 5 4 4 4-4M4 19l4-4 4 4"/></svg>';
          row.append(button);
        }
        button.dataset.engiCollapseRegion = String(region.hunk);
        const label = `Collapse this context (${region.length} lines)`;
        button.title = label; button.setAttribute('aria-label', label); keep.add(button);
      }
    }
    for (const button of shadow.querySelectorAll('[data-engi-collapse-region]')) if (!keep.has(button)) button.remove();
  }
  return {
    resetHover: clearHover,
    decorate(shadow, hydrated = true, rendered = false) {
      if (!shadow) return;
      activeShadow = shadow; contextHydrated = hydrated;
      for (const separator of shadow.querySelectorAll('[data-expand-index]')) {
        if (!/^\d+$/.test(separator.dataset.expandIndex)) continue;
        const trailing = separator.hasAttribute('data-separator-last') ? callbacks.trailingContext?.() : undefined;
        separator.toggleAttribute('data-engi-empty-context', trailing === 0);
        separator.toggleAttribute('data-engi-single-line-context', callbacks.isSingleLineRegion(Number(separator.dataset.expandIndex)));
        if (['line-info', 'line-info-basic'].includes(separator.dataset.separator)) {
          separator.setAttribute('data-engi-gap', '');
          // The gutter's overlay spans its entire code column. Create it on
          // both sides: Pierre normally hides its own label on the right.
          if (separator.closest('[data-gutter]')) {
            let bar = separator.querySelector('[data-engi-gap-bar]');
            if (!bar) {
              bar = document.createElement('button'); bar.type = 'button';
              bar.setAttribute('data-engi-gap-bar', '');
              bar.title = 'Show all hidden lines';
              bar.innerHTML = '<span data-engi-gap-icon><svg viewBox="0 0 16 24" fill="none" stroke="currentColor" stroke-width="1.5" aria-hidden="true"><path d="m4 8 4-4 4 4M4 16l4 4 4-4"/></svg></span><span data-engi-gap-label></span>';
              separator.append(bar);
            }
            const nativeLabel = separator.querySelector('[data-unmodified-lines]')?.textContent || '';
            const label = Number.isSafeInteger(trailing) && trailing >= 0
              ? `${trailing} hidden ${trailing === 1 ? 'line' : 'lines'}`
              : nativeLabel.replace(/unmodified/g, 'hidden') || 'Hidden lines';
            bar.querySelector('[data-engi-gap-label]').textContent = label;
            bar.setAttribute('aria-label', label + '. Show all');
          }
        }
        // A single overlay starts at the gutter and spans the visible column.
        // Separate gutter/content strips leave a gap behind the number gutter.
        if (!separator.closest('[data-gutter]')) continue;
        const directions = [];
        if (!separator.hasAttribute('data-separator-first')) directions.push('up');
        if (!separator.hasAttribute('data-separator-last')) directions.push('down');
        for (const direction of directions) {
          let grip = separator.querySelector(`[data-engi-reveal="${direction}"]`);
          if (!grip) {
            grip = document.createElement('div');
            // Pierre's "up" grows from the start of the hidden range:
            // append below the upper fragment. "down" grows from its end:
            // prepend above the lower fragment. Keep visual edges explicit.
            grip.dataset.engiReveal = direction;
            grip.dataset.engiEdge = direction === 'up' ? 'top' : 'bottom';
            grip.setAttribute('role', 'button'); grip.tabIndex = 0;
            const label = `Click or drag to show more ${direction === 'up' ? 'below' : 'above'}`;
            grip.title = label; grip.setAttribute('aria-label', label);
            separator.append(grip);
          }
          grip.toggleAttribute('data-hover', matchesBoundary(hover, grip));
          grip.toggleAttribute('data-active', matchesBoundary(gesture, grip));
        }
      }
      decorateExpandedRegions(shadow);
      updateGeometry(); refreshHover();
      if (rendered && hydrated && pendingAnchor) scheduleAnchor();
    },
    destroy() {
      if (frame) cancelAnimationFrame(frame);
      anchorQueued = false;
      if (geometryFrame) cancelAnimationFrame(geometryFrame);
      resizeObserver.disconnect();
      for (const column of columns) column.removeEventListener('scroll', scheduleGeometry);
      columns.clear(); activeShadow = undefined;
      clearTimeout(clickTimer);
      document.removeEventListener('keydown', cancelOnEscape, true);
      document.removeEventListener('pointermove', outsideMove, true);
      window.removeEventListener('blur', onBlur);
      for (const [type, handler] of listeners) container.removeEventListener(type, handler, true);
      gesture = undefined; pendingAnchor = undefined;
    },
  };
}
