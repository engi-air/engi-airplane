/* Plain launch form state, argv construction and its component renderer. */
(() => {
  'use strict';
  const views = window.EngiViews;
  function splitArguments(text) {
    const result = [];
    let value = '', quote = null, escaped = false, started = false;
    for (const character of text) {
      if (escaped) { value += character; escaped = false; started = true; }
      else if (character === '\\' && quote !== "'") { escaped = true; started = true; }
      else if (quote) { if (character === quote) quote = null; else value += character; }
      else if (character === "'" || character === '"') { quote = character; started = true; }
      else if (/\s/.test(character)) { if (started) result.push(value); value = ''; started = false; }
      else { value += character; started = true; }
    }
    if (escaped || quote) throw Error('Finish the quoted argument.');
    if (started) result.push(value);
    return result;
  }
  views.scriptLaunchModel = function scriptLaunchModel(script, state = {}) {
    const schema = script.launch || {options: [], commands: []};
    const commands = (schema.commands || []).map(command => ({...command, id: command.path.join(' ')}));
    const command = commands.find(command => command.id === state.command)?.path || [];
    const isVisible = option => (option.command || []).every((name, index) => command[index] === name);
    const options = (schema.options || []).filter(isVisible).map(option => ({...option,
      enabled: option.required || Boolean(state.enabled?.[option.id]),
      value: state.values?.[option.id] ?? option.defaultValue ?? (option.negativeFlag ? 'true' : ''),
    }));
    let argv = [], error = '';
    try {
      if (schema.commandRequired && !command.length) throw Error('Choose a command.');
      const commandFirst = script.kind === 'shell';
      if (commandFirst) argv.push(...command);
      for (let depth = 0; depth <= command.length; depth++) {
        if (depth && !commandFirst) argv.push(command[depth - 1]);
        for (const option of options.filter(option => (option.command || []).length === depth && option.enabled)) {
          const flag = option.flags.find(flag => flag.startsWith('--')) || option.flags[0];
          if (option.negativeFlag) { argv.push(option.value === 'false' ? option.negativeFlag : flag); continue; }
          if (!option.takesValue) { if (flag) argv.push(flag); continue; }
          const values = option.maxValues === 1 ? option.value === '' ? [] : [option.value] : splitArguments(option.value);
          if (values.length < option.minValues || (option.maxValues != null && values.length > option.maxValues)) {
            throw Error(`Enter ${option.minValues > 1 ? option.minValues + ' values' : 'a value'} for ${option.name}.`);
          }
          if (option.choices?.length && values.some(value => !option.choices.includes(value))) throw Error(`Choose a valid value for ${option.name}.`);
          if (option.valueType === 'int' && values.some(value => !/^[+-]?\d+$/.test(value))) throw Error(`Enter an integer for ${option.name}.`);
          if (option.valueType === 'float' && values.some(value => !Number.isFinite(Number(value)))) throw Error(`Enter a number for ${option.name}.`);
          if (option.repeat && flag) for (const value of values) argv.push(flag, value);
          else { if (flag) argv.push(flag); argv.push(...values); }
        }
      }
      for (const group of schema.requiredGroups || []) {
        if (isVisible(group) && !options.some(option => option.exclusive === group.id && option.enabled)) throw Error('Choose one of the mutually exclusive options.');
      }
      argv.push(...splitArguments(state.extra || ''));
      if (argv.length > 128 || argv.join('').length > 32768) throw Error('Too many arguments.');
    } catch (failure) { error = failure.message; }
    const quote = value => /^[\w./:@=+-]+$/.test(value) ? value : "'" + value.replaceAll("'", "'\\''") + "'";
    return {options, commands, command: state.command || '', extra: state.extra || '', argv, error,
      preview: ['./scripts/' + script.path, ...argv].map(quote).join(' ')};
  };
  views.createScriptOptions = function createScriptOptions(environment) {
    const {equal, updateList} = views.core;
    function updateOption(root, model, previous = null) {
      if (equal(model, previous)) return;
      if (previous === null) {
        root.className = 'engi-script-option';
        root.innerHTML = '<label><input type="checkbox" data-enabled><span data-name></span></label>' +
          '<div data-value-slot></div><small data-help></small>';
        root.querySelector('[data-enabled]').addEventListener('change', event => environment.edit(root.closest('[data-script-path]').dataset.scriptPath,
          {option: root.dataset.option, enabled: event.target.checked}));
      }
      root.dataset.option = model.id;
      const checkbox = root.querySelector('[data-enabled]');
      checkbox.checked = model.enabled; checkbox.disabled = model.required;
      root.querySelector('[data-name]').textContent = (model.flags.join(', ') || model.name) + (model.required ? ' *' : '');
      const hasValue = model.takesValue || model.negativeFlag;
      const slot = root.querySelector('[data-value-slot]');
      slot.hidden = !hasValue;
      if (hasValue) {
        const choices = model.negativeFlag ? ['true', 'false'] : model.maxValues === 1 ? model.choices || [] : [];
        const previousChoices = previous?.negativeFlag ? ['true', 'false'] : previous?.maxValues === 1 ? previous.choices || [] : [];
        const tag = choices.length ? 'SELECT' : 'INPUT';
        let field = slot.firstElementChild;
        if (!field || field.tagName !== tag || !equal(choices, previousChoices) || Boolean(model.negativeFlag) !== Boolean(previous?.negativeFlag)) {
          field = document.createElement(tag.toLowerCase());
          if (choices.length) {
            const empty = document.createElement('option');empty.value = '';empty.textContent = 'Choose a value';field.append(empty);
            for (const value of choices) { const choice = document.createElement('option');choice.value = value;choice.textContent = value;field.append(choice); }
          } else {
            field.type = model.maxValues === 1 && (model.valueType === 'int' || model.valueType === 'float') ? 'number' : 'text';
            if (field.type === 'number') field.step = model.valueType === 'int' ? '1' : 'any';
            field.placeholder = model.maxValues !== 1 ? 'Space-separated values' : model.name;
          }
          field.setAttribute('aria-label', model.name);
          field.addEventListener(tag === 'SELECT' ? 'change' : 'input', event => environment.edit(root.closest('[data-script-path]').dataset.scriptPath,
            {option: root.dataset.option, value: event.target.value}));
          slot.replaceChildren(field);
        }
        field.disabled = !model.enabled;
        if (field.value !== model.value) field.value = model.value;
      }
      const help = root.querySelector('[data-help]');
      help.textContent = [model.help, model.defaultValue != null ? `Default: ${model.defaultValue}` : ''].filter(Boolean).join(' · ');
      help.hidden = !help.textContent;
    }
    return function update(root, model, previous = null) {
      if (equal(model, previous)) return;
      if (previous === null) {
        root.className = 'engi-script-options';
        root.innerHTML = '<label class="engi-script-command">Command<select data-command-choice aria-label="Script command"></select></label>' +
          '<div data-option-list></div><label>Extra arguments<input data-extra aria-label="Extra arguments" placeholder="Optional arguments"></label>' +
          '<pre data-preview></pre><p data-error role="status"></p>';
        root.addEventListener('submit', event => {event.preventDefault();environment.confirm(root.closest('[data-script-path]').dataset.scriptPath);});
        root.addEventListener('keydown', event => {
          event.stopPropagation();
          if (event.key === 'Enter' && !event.isComposing && event.target.tagName === 'INPUT') {
            event.preventDefault();
            environment.confirm(root.closest('[data-script-path]').dataset.scriptPath);
          }
        });
        root.querySelector('[data-command-choice]').addEventListener('change', event => environment.edit(root.closest('[data-script-path]').dataset.scriptPath, {command:event.target.value}));
        root.querySelector('[data-extra]').addEventListener('input', event => environment.edit(root.closest('[data-script-path]').dataset.scriptPath, {extra:event.target.value}));
      }
      root.querySelector('.engi-script-command').hidden = !model.commands.length;
      const command = root.querySelector('[data-command-choice]');
      if (!equal(model.commands, previous?.commands)) {
        command.replaceChildren();
        for (const item of [{id:'',help:'Choose a command'},...model.commands]) {
          const option=document.createElement('option');option.value=item.id;option.textContent=item.id ? item.id+(item.help?' — '+item.help:'') : item.help;command.append(option);
        }
      }
      command.value = model.command;
      updateList(root.querySelector('[data-option-list]'), model.options.map(option => ({...option,_key:option.id})),
        previous?.options.map(option => ({...option,_key:option.id})), updateOption, 'div');
      const extra = root.querySelector('[data-extra]');if(extra.value!==model.extra)extra.value=model.extra;
      root.querySelector('[data-preview]').textContent = model.preview;
      root.querySelector('[data-error]').textContent = model.error;
      root.querySelector('[data-error]').hidden = !model.error;
    };
  };
})();
