(() => {
  'use strict';

  const {equal, updateList} = window.AAMViews.core;
  const labels = [
    ['waiting', 'waiting for you'],
    ['working', 'working'],
    ['finished', 'finished'],
  ];

  function items(counts) {
    return labels.filter(([state]) => counts[state] > 0).map(([state, label], index) => ({
      _key: state,
      text: `${index ? ' · ' : ''}${counts[state]} ${label}`,
    }));
  }

  function updateCount(root, model, previous = null) {
    if (previous === null) {
      root.className = 'aam-overview-count';
      root.dataset.state = model._key;
    }
    if (previous === null || model.text !== previous.text) root.textContent = model.text;
  }

  window.AAMViews.updateOverview = function update(root, model, previous = null) {
    if (root.children.length && equal(model, previous)) return;
    updateList(root, items(model), previous ? items(previous) : null, updateCount, 'span');
  };
})();
