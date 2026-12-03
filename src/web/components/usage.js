(() => {
  'use strict';

  window.EngiViews.createUsage = function createUsage({quotaStyle}) {
    const {equal, updateList, updatePart} = window.EngiViews.core;

    function updateReset(root, model, previous = null) {
      if (previous === null) {
        root.className = 'engi-reset-row';
        root.innerHTML = '<span data-bind="title"></span><span class="engi-reset-expiry"></span>';
      }
      if (previous === null || model.title !== previous.title) {
        root.querySelector('[data-bind="title"]').textContent = model.title;
      }
      if (previous === null || model.expiration !== previous.expiration) {
        root.querySelector('.engi-reset-expiry').textContent = model.expiration;
      }
    }

    function updateLoading(root, model, previous = null) {
      if (previous !== null) return;
      root.className = 'engi-resets-loading';
      root.setAttribute('role', 'status');
      root.innerHTML = `
        <span class="engi-resets-spinner" aria-hidden="true"></span>
        <span>Loading usage limit resets…</span>
      `;
    }

    function updateResetPanel(root, model, previous = null) {
      if (equal(model, previous)) return;
      if (previous === null) {
        root.className = 'engi-reset-list';
        root.setAttribute('aria-label', 'Usage limit resets');
        root.innerHTML = `
          <h3><span class="engi-reset-heading">Usage limit resets <span class="engi-reset-count"></span></span><span>Expires</span></h3>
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
      const count = root.querySelector('.engi-reset-count');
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
        root.className = 'engi-usage-trigger';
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
        root.className = 'engi-usage-slot';
        root.innerHTML = `
          <span class="engi-usage-measure" aria-hidden="true"></span>
          <div class="engi-usage">
            <template data-slot="resets"></template>
            <div class="engi-usage-main">
              <span class="engi-usage-name"></span>
              <div class="engi-usage-track" role="progressbar" aria-valuemin="0" aria-valuemax="100"><span></span></div>
              <span class="engi-usage-percent"></span>
            </div>
            <span class="engi-usage-date"></span>
            <template data-slot="reset-button"></template>
          </div>
        `;
      }
      const quota = root.querySelector('.engi-usage');
      quota.classList.toggle('is-showing-resets', model.resets?.expanded === true);
      if (previous === null || model.label !== previous.label || model.remaining !== previous.remaining || model.reset !== previous.reset) {
        quota.setAttribute('role', 'group');
        quota.setAttribute('aria-label', `Codex ${model.label}: ${model.remaining === null ? 'unavailable' : `${model.remaining}% remaining`}${model.reset ? `, ${model.reset}` : ''}`);
      }
      if (previous === null || model.label !== previous.label) {
        quota.querySelector('.engi-usage-name').textContent = `Codex ${model.label}`;
        quota.querySelector('.engi-usage-track').setAttribute('aria-label', `${model.label} remaining`);
      }
      if (previous === null || model.remaining !== previous.remaining) {
        quota.style.cssText = quotaStyle(model.remaining);
        const track = quota.querySelector('.engi-usage-track');
        if (model.remaining === null) track.removeAttribute('aria-valuenow');
        else track.setAttribute('aria-valuenow', String(model.remaining));
        track.firstElementChild.style.width = `${Math.max(0, Math.min(100, model.remaining || 0))}%`;
        const percent = model.remaining === null ? '—' : `${model.remaining}%`;
        quota.querySelector('.engi-usage-percent').textContent = percent;
        const measure = root.querySelector('.engi-usage-measure');
        measure.textContent = percent;
        measure.style.fontWeight = quota.style.getPropertyValue('--engi-quota-text-weight');
      }
      if (previous === null || model.reset !== previous.reset) {
        quota.querySelector('.engi-usage-date').textContent = model.reset;
      }
      quota.classList.toggle('engi-usage-resets', model.resets !== null);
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
        root.innerHTML = '<p class="engi-status-note" data-bind="empty">Codex usage unavailable</p>';
      }
      const empty = root.querySelector('[data-bind="empty"]');
      empty.hidden = model.windows.length !== 0;
      updateList(root, model.windows, previous?.windows, updateQuota, 'div', empty);
    };
  };
})();
