(() => {
  'use strict';

  const {equal, updateList} = window.EngiViews.core;
  const labels = [
    ['waiting', 'waiting for you'],
    ['working', 'working'],
  ];

  function items(counts, compact) {
    return labels.filter(([state]) => counts[state] > 0).map(([state, label], index) => ({
      _key: state,
      text: compact ? (state !== 'working' && counts[state] > 99 ? '99+' : String(counts[state])) : `${index ? ' · ' : ''}${counts[state]} ${label}`,
      label: `${counts[state]} ${label}`,
    }));
  }

  function updateCount(root, model, previous = null) {
    if (previous === null) {
      root.className = 'engi-overview-count';
      root.dataset.state = model._key;
    }
    if (previous === null || model.text !== previous.text) root.textContent = model.text;
    root.title = model.label;
    root.setAttribute('aria-label', model.label);
  }

  window.EngiViews.updateOverview = function update(root, model, previous = null) {
    if (root.children.length && equal(model, previous)) return;
    const compact = root.classList.contains('engi-overview');
    updateList(root, items(model, compact), previous ? items(previous, compact) : null, updateCount, 'span');
  };

  window.EngiViews.createHeaderMetrics = function createHeaderMetrics(environment) {
    const updateUsage = window.EngiViews.createUsage(environment);
    return function update(root, model, previous = null) {
      if (equal(model, previous)) return;
      if (previous === null) {
        root.className = 'engi-header-metrics';
        root.setAttribute('aria-label', 'Session counts and usage');
        root.innerHTML = '<span class="engi-overview" data-metric-counts></span><div class="engi-usage-windows"></div>';
      }
      window.EngiViews.updateOverview(root.querySelector('[data-metric-counts]'), model.counts, previous?.counts);
      updateUsage(root.querySelector('.engi-usage-windows'), model.usage, previous?.usage);
    };
  };
})();
