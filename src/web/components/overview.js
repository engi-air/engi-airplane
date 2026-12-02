(() => {
  'use strict';

  const {equal, updateList} = window.AAMViews.core;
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
      root.className = 'aam-overview-count';
      root.dataset.state = model._key;
    }
    if (previous === null || model.text !== previous.text) root.textContent = model.text;
    root.title = model.label;
    root.setAttribute('aria-label', model.label);
  }

  window.AAMViews.updateOverview = function update(root, model, previous = null) {
    if (root.children.length && equal(model, previous)) return;
    const compact = root.classList.contains('aam-overview');
    updateList(root, items(model, compact), previous ? items(previous, compact) : null, updateCount, 'span');
  };
})();
