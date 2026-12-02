(() => {
  'use strict';

  window.AAMViews.createUsage = function createUsage({quotaStyle}) {
    const {equal, updateList, updatePart} = window.AAMViews.core;

    function updateReset(root, model, previous = null) {
      if (previous === null) {
        root.className = 'aam-reset-row';
        root.innerHTML = '<span data-bind="title"></span><span class="aam-reset-expiry"></span>';
      }
      if (previous === null || model.title !== previous.title) {
        root.querySelector('[data-bind="title"]').textContent = model.title;
      }
      if (previous === null || model.expiration !== previous.expiration) {
        root.querySelector('.aam-reset-expiry').textContent = model.expiration;
      }
    }

    function updateLoading(root, model, previous = null) {
      if (previous !== null) return;
      root.className = 'aam-resets-loading';
      root.setAttribute('role', 'status');
      root.innerHTML = `
        <span class="aam-resets-spinner" aria-hidden="true"></span>
        <span>Loading usage limit resets…</span>
      `;
    }

    function updateResetPanel(root, model, previous = null) {
      if (equal(model, previous)) return;
      if (previous === null) {
        root.className = 'aam-reset-list';
        root.setAttribute('aria-label', 'Usage limit resets');
        root.innerHTML = `
          <h3><span class="aam-reset-heading">Usage limit resets <span class="aam-reset-count"></span></span><span>Expires</span></h3>
          <template data-slot="loading"></template>
          <p data-bind="error" role="alert"></p>
          <p data-bind="empty"></p>
          <template data-slot="rows-end"></template>
        `;
      }
      if (previous === null || model.expanded !== previous.expanded) {
        root.hidden = !model.expanded;
      }
      if (previous === null || model.loading !== previous.loading) {
        root.setAttribute('aria-busy', String(model.loading));

      }
      updatePart(root, 'loading', model.loading ? {} : null,
        previous?.loading ? {} : null, updateLoading);
      const ready = !model.loading && !model.error;
      root.querySelector('h3').hidden = !ready;
      const count = root.querySelector('.aam-reset-count');
      const countText = Number.isInteger(model.availableCount) ? `${model.availableCount} available` : '';
      if (count.textContent !== countText) count.textContent = countText;

      const error = root.querySelector('[data-bind="error"]');
      if (previous === null || model.error !== previous.error) {
        error.textContent = model.error || '';
        error.hidden = !model.error;
      }
      const empty = root.querySelector('[data-bind="empty"]');
      empty.hidden = !ready || model.resets.length !== 0;
      const emptyText = model.availableCount === 0 ? 'No resets available.' : 'Expiration details unavailable.';
      if (empty.textContent !== emptyText) empty.textContent = emptyText;

      updateList(root, ready ? model.resets : [],
        previous && !previous.loading && !previous.error ? previous.resets : [],
        updateReset, 'div', root.querySelector('[data-slot="rows-end"]'));
    }

    function updateResetButton(root, model, previous = null) {
      if (previous === null) {
        root.type = 'button';
        root.className = 'aam-usage-trigger';
        root.dataset.command = 'reset-credits';
        root.dataset.renderKey = 'quota-trigger';
        root.setAttribute('aria-controls', model.panelId);
      }
      if (previous === null || model.expanded !== previous.expanded) {
        const label = model.expanded ? 'Hide usage limit resets' : 'Show usage limit resets';
        root.setAttribute('aria-expanded', String(model.expanded));
        root.setAttribute('aria-label', label);
        root.title = label;
      }
      if (previous === null || model.disabled !== previous.disabled) root.disabled = model.disabled;
    }

    function updateQuota(root, model, previous = null) {
      if (equal(model, previous)) return;
      if (previous === null) {
        root.className = 'aam-usage-slot';
        root.innerHTML = `
          <div class="aam-usage">
            <template data-slot="resets"></template>
            <div class="aam-usage-main">
              <span class="aam-usage-name"></span>
              <div class="aam-usage-track" role="progressbar" aria-valuemin="0" aria-valuemax="100"><span></span></div>
              <span class="aam-usage-percent"></span>
            </div>
            <span class="aam-usage-date"></span>
            <template data-slot="reset-button"></template>
          </div>
        `;
      }
      const quota = root.querySelector('.aam-usage');
      quota.classList.toggle('is-showing-resets', model.resets?.expanded === true);
      if (previous === null || model.label !== previous.label || model.remaining !== previous.remaining || model.reset !== previous.reset) {
        quota.setAttribute('role', 'group');
        quota.setAttribute('aria-label', `Codex ${model.label}: ${model.remaining === null ? 'unavailable' : `${model.remaining}% remaining`}${model.reset ? `, ${model.reset}` : ''}`);
      }
      if (previous === null || model.label !== previous.label) {
        quota.querySelector('.aam-usage-name').textContent = `Codex ${model.label}`;
        quota.querySelector('.aam-usage-track').setAttribute('aria-label', `${model.label} remaining`);
      }
      if (previous === null || model.remaining !== previous.remaining) {
        quota.style.cssText = quotaStyle(model.remaining);
        const track = quota.querySelector('.aam-usage-track');
        if (model.remaining === null) track.removeAttribute('aria-valuenow');
        else track.setAttribute('aria-valuenow', String(model.remaining));
        track.firstElementChild.style.width = `${Math.max(0, Math.min(100, model.remaining || 0))}%`;
        quota.querySelector('.aam-usage-percent').textContent = model.remaining === null ? '—' : `${model.remaining}%`;
      }
      if (previous === null || model.reset !== previous.reset) {
        quota.querySelector('.aam-usage-date').textContent = model.reset;
      }
      quota.classList.toggle('aam-usage-resets', model.resets !== null);
      updatePart(quota, 'resets', model.resets, previous?.resets, updateResetPanel, 'section');
      const panel = quota.querySelector('[data-part="resets"]');
      if (panel) panel.id = model.panelId;
      updatePart(quota, 'reset-button', model.resets ? {
        panelId: model.panelId,
        expanded: model.resets.expanded,
        disabled: model.resetsDisabled,
      } : null, previous?.resets ? {
        panelId: previous.panelId,
        expanded: previous.resets.expanded,
        disabled: previous.resetsDisabled,
      } : null, updateResetButton, 'button');
    }

    return function update(root, model, previous = null) {
      if (equal(model, previous)) return;
      if (previous === null) {
        root.innerHTML = '<p class="aam-status-note" data-bind="empty">Codex usage unavailable</p>';
      }
      const empty = root.querySelector('[data-bind="empty"]');
      empty.hidden = model.windows.length !== 0;
      updateList(root, model.windows, previous?.windows, updateQuota, 'div', empty);
    };
  };
})();
