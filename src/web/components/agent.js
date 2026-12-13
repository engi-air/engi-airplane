/* Detailed, on-demand tool journal. Ordinary session snapshots stay lightweight. */
(() => {
  "use strict";
  const views = window.EngiViews;
  const scrollFollowers = new WeakMap();
  const bytes = (count) => count < 1024 ? `${count} B` : count < 1024 * 1024 ? `${Math.ceil(count / 1024)} KB` : `${(count / 1024 / 1024).toFixed(1)} MB`;
  const duration = (milliseconds) => milliseconds < 1000 ? `${Math.round(milliseconds)} ms` : milliseconds < 60000 ? `${(milliseconds / 1000).toFixed(1)} s` : `${Math.floor(milliseconds / 60000)}m ${Math.floor(milliseconds / 1000) % 60}s`;
  function elapsedTime(item) {
    const elapsed = item.status === "running"
      ? Date.now() - Date.parse(item.startedAt)
      : item.durationMs ?? Date.parse(item.updatedAt) - Date.parse(item.startedAt);
    return Number.isFinite(elapsed) ? duration(Math.max(0, elapsed)) : "";
  }
  views.createAgentPanel = function createAgentPanel(environment) {
    const { updateList } = views.core;
    const sessions = new Map();
    const terminals = new Map();
    let root, model, state, timer, scrollTarget, disposed = false, generation = 0, loading = false;
    let ticker;
    const icon = environment.icon;
    function sessionState(id) {
      if (!sessions.has(id)) sessions.set(id, { items: new Map(), details: new Map(), open: new Map(), follow: true, scrollTop: 0, cursor: null, error: null, catchingUp: false });
      if (sessions.size > 8) {
        const oldest = [...sessions.keys()].find((key) => key !== id);
        sessions.delete(oldest);
      }
      return sessions.get(id);
    }
    function visible() {
      return !disposed && model?.active && model.working && !document.hidden && typeof environment.emit === "function" && (!environment.isAgentVisible || environment.isAgentVisible(model.session));
    }
    function panel() {
      return root?.querySelector(".engi-agent-panel");
    }
    function onScroll() {
      if (state && scrollTarget) {
        state.scrollTop = scrollTarget.scrollTop;
        state.follow = scrollTarget.scrollHeight - scrollTarget.clientHeight - scrollTarget.scrollTop < 80;
        const follower = scrollFollowers.get(scrollTarget);
        if (follower?.userScrolling && !follower.adjusting) {
          follower.follow = state.follow;
          if (state.follow) follower.userScrolling = false;
        }
      }
    }
    function onScrollIntent() {
      const follower = scrollFollowers.get(scrollTarget);
      if (follower) { follower.adjusting = false; follower.follow = false; follower.userScrolling = true; }
    }
    function following(scroller) {
      let follower = scrollFollowers.get(scroller);
      if (!follower) {
        follower = {follow:scroller.scrollHeight - scroller.clientHeight - scroller.scrollTop < 80, adjusting:false, userScrolling:false};
        scrollFollowers.set(scroller, follower);
      }
      return follower.follow;
    }
    function copy(text) {
      if (navigator.clipboard?.writeText) return navigator.clipboard.writeText(text).catch(() => {
      });
      const field = document.createElement("textarea");
      field.value = text;
      root.append(field);
      field.select();
      document.execCommand("copy");
      field.remove();
    }
    function stopTerminals() {
      for (const record of terminals.values()) {
        record.observer.disconnect();
        record.terminal.dispose();
      }
      terminals.clear();
    }
    function outputTerminal(host, text) {
      let record = terminals.get(host);
      if (!record) {
        const terminal = new window.Terminal({
          fontSize: 11,
          fontFamily: "ui-monospace, SFMono-Regular, Menlo, monospace",
          theme: { background: "#151419", foreground: "#e5e5e5", selectionBackground: "#8c7ac866" },
          disableStdin: true,
          cursorBlink: false,
          convertEol: true,
          scrollback: 5000,
          rows: 10,
          cols: 80
        });
        const fit = new window.FitAddon.FitAddon();
        terminal.loadAddon(fit);
        terminal.open(host);
        record = { terminal, fit, text: "", observer: null };
        record.observer = new ResizeObserver(() => {
          if (host.clientWidth > 20 && host.clientHeight > 20) fit.fit();
        });
        record.observer.observe(host);
        terminals.set(host, record);
      }
      if (record.text === text) return;
      const follows = record.terminal.buffer.active.viewportY >= record.terminal.buffer.active.baseY;
      const top = record.terminal.buffer.active.viewportY;
      if (!text.startsWith(record.text)) {
        record.terminal.reset();
        record.text = "";
      }
      const delta = text.slice(record.text.length);
      record.text = text;
      record.terminal.write(delta + "\x1B[?25l", () => {
        if (!follows) record.terminal.scrollToLine(top);
      });
    }
    let detailReaders = 0;
    const detailWaiters = [];
    async function acquireDetailReader() {
      if (detailReaders < 2) { detailReaders++; return; }
      await new Promise(resolve => detailWaiters.push(resolve));
    }
    function releaseDetailReader() {
      const next = detailWaiters.shift();
      if (next) next();
      else detailReaders--;
    }
    async function readDetail(item, section, more = false) {
      const owner = state, session = model.session, serial = generation;
      let detail = owner.details.get(item.id);
      if (!detail) {
        detail = {};
        owner.details.set(item.id, detail);
      }
      let part = detail[section];
      const epoch = item[section + "Epoch"] || 0;
      if (!part || part.epoch !== epoch) part = detail[section] = { text: "", next: 0, total: item[section + "Bytes"] || 0, epoch, checked: 0, loading: false, truncated: false };
      if (part.loading || !more && part.checked === item.revision) return;
      part.loading = true;
      await acquireDetailReader();
      try {
        if (serial !== generation || disposed || !visible()) return;
        const reply = await environment.emit({ type: "agent_activity_detail", session, item: item.id, section, offset: part.next });
        if (serial !== generation || owner !== state || disposed) return;
        if (reply.reset || reply.epoch !== part.epoch) {
          part.text = "";
          part.next = reply.offset;
          part.epoch = reply.epoch;
        }
        part.text += reply.text || "";
        // Bound browser-side live tails independently from the backend cache.
        if (part.text.length > 1024 * 1024) {
          part.text = part.text.slice(-1024 * 1024);
          if (/^[\uDC00-\uDFFF]/.test(part.text)) part.text = part.text.slice(1);
          part.clipped = true;
        }
        let cached = 0;
        for (const [id, sections] of [...owner.details].reverse()) {
          cached += Object.values(sections).reduce((sum, section) => sum + section.text.length, 0);
          if (cached > 4 * 1024 * 1024 && id !== item.id && !owner.open.get(id)) owner.details.delete(id);
        }
        part.next = reply.nextOffset;
        part.total = reply.total;
        part.truncated = reply.truncated;
        part.checked = item.revision;
        part.error = null;
      } catch (error) {
        if (owner === state) {
          part.error = error.message || String(error);
          part.checked = item.revision;
        }
      } finally {
        releaseDetailReader();
        part.loading = false;
        if (serial === generation && owner === state && visible()) render();
      }
    }
    function updateDetails(node, item) {
      const body = node.querySelector(".engi-agent-item-body");
      body.hidden = !node.open;
      if (!node.open) return;
      const saved = state.details.get(item.id) || {};
      const command = body.querySelector("[data-agent-command]");
      command.hidden = !item.command;
      if (item.command) command.querySelector("code").textContent = item.command;
      const cwd = body.querySelector("[data-agent-cwd]");
      cwd.textContent = item.cwd || "";
      cwd.hidden = !item.cwd;
      const files = body.querySelector("[data-agent-files]");
      files.replaceChildren(...(item.files || []).map((path) => {
        const button = document.createElement("button");
        button.type = "button";
        button.className = "engi-agent-file";
        button.textContent = path;
        button.title = "Open changes";
        button.addEventListener("click", () => environment.openAgentDiff?.(path));
        return button;
      }));
      const input = body.querySelector("[data-agent-input]");
      input.hidden = !item.inputBytes;
      if (!item.command && !input.dataset.initialized) {
        input.open = true;
        input.dataset.initialized = "true";
      }
      if (input.open && item.inputBytes) {
        const part = saved.input;
        input.querySelector("pre").textContent = part?.error || part?.text || "Loading input\u2026";
        const more = input.querySelector("[data-more]");
        more.hidden = !part || part.next >= part.total;
        more.disabled = Boolean(part?.loading);
        if (visible() && (!part || part.checked !== item.revision)) queueMicrotask(() => readDetail(item, "input"));
      }
      const output = body.querySelector("[data-agent-output]");
      output.hidden = !item.outputBytes;
      if (item.outputBytes) {
        const part = saved.output;
        const caption = output.querySelector("[data-output-caption]");
        caption.textContent = `Output \xB7 ${bytes(item.outputBytes)}`;
        const host = output.querySelector(".engi-agent-output");
        if (part?.text) outputTerminal(host, part.text);
        const note = output.querySelector("[data-output-note]");
        note.textContent = part?.error || (part?.truncated || part?.clipped ? "Showing the cached output tail." : "");
        note.hidden = !note.textContent;
        const more = output.querySelector("[data-more]");
        more.hidden = !part || part.next >= part.total;
        more.disabled = Boolean(part?.loading);
        if (visible() && (!part || part.checked !== item.revision)) queueMicrotask(() => readDetail(item, "output"));
      }
    }
    function updateItem(node, item, previous = null) {
      if (!previous) {
        node.className = "engi-agent-item";
        node.innerHTML = `<summary><span data-kind></span><span data-title></span><time></time></summary>
          <div class="engi-agent-item-body">
            <div data-agent-command><div class="engi-agent-section-heading"><span>Command</span><button type="button" class="engi-icon-button" data-copy-command title="Copy command" aria-label="Copy command">${icon("copy")}</button></div><pre><code></code></pre></div>
            <p data-agent-cwd></p><div data-agent-files></div>
            <details data-agent-input><summary>Arguments</summary><pre></pre><div class="engi-agent-section-actions"><button type="button" data-copy-input>Copy loaded input</button><button type="button" data-more>Load more input</button></div></details>
            <div data-agent-output><div class="engi-agent-section-heading"><span data-output-caption></span><button type="button" class="engi-icon-button" data-copy-output title="Copy loaded output" aria-label="Copy loaded output">${icon("copy")}</button></div><div class="engi-agent-output"></div><p data-output-note hidden></p><button type="button" data-more>Load more output</button></div>
          </div>`;
        node.addEventListener("toggle", (event) => {
          if (event.target !== node) return;
          const item2 = state?.items.get(node.dataset.item);
          if (!item2) return;
          if (node.open !== node._automaticOpen) state.open.set(item2.id, node.open);
          node._automaticOpen = null;
          updateDetails(node, item2);
        });
        node.querySelector("[data-agent-input]").addEventListener("toggle", () => {
          const item2 = state?.items.get(node.dataset.item);
          if (item2) updateDetails(node, item2);
        });
        const current = () => state?.items.get(node.dataset.item);
        node.querySelector("[data-copy-command]").addEventListener("click", () => copy(current()?.command || ""));
        node.querySelector("[data-copy-input]").addEventListener("click", () => copy(state.details.get(node.dataset.item)?.input?.text || ""));
        node.querySelector("[data-copy-output]").addEventListener("click", () => copy(state.details.get(node.dataset.item)?.output?.text || ""));
        node.querySelector("[data-agent-input] [data-more]").addEventListener("click", () => {
          const item2 = current();
          if (item2) readDetail(item2, "input", true);
        });
        node.querySelector("[data-agent-output] [data-more]").addEventListener("click", () => {
          const item2 = current();
          if (item2) readDetail(item2, "output", true);
        });
      }
      node.dataset.item = item.id;
      node.dataset.status = item.status;
      const kind = { commandExecution: "terminal", fileChange: "diff", webSearch: "search", contextCompaction: "settings", error: "circle-alert", approval: "circle-alert" }[item.kind] || "robot";
      node.querySelector("[data-kind]").innerHTML = icon(kind);
      node.querySelector("[data-title]").textContent = item.title || item.tool || item.kind;
      node.querySelector("[data-title]").title = item.command || item.title || "";
      node.querySelector("time").textContent = elapsedTime(item);
      node.querySelector("time").dateTime = item.startedAt;
      const open = state.open.has(item.id) ? state.open.get(item.id) : item.status === "running";
      if (node.open !== open) {
        node._automaticOpen = open;
        node.open = open;
      }
      updateDetails(node, item);
    }
    let previousItems = [];
    function render(followBeforeUpdate = null) {
      if (!root || !state || disposed) return;
      const scroller = scrollTarget || panel();
      const follow = followBeforeUpdate ?? following(scroller);
      const activeFollower = scrollFollowers.get(scroller);
      if (follow && activeFollower) activeFollower.adjusting = true;
      const items = (model.working ? [...state.items.values()] : [])
        .sort((a, b) => Date.parse(a.startedAt) - Date.parse(b.startedAt) || a.id.localeCompare(b.id));
      updateList(root.querySelector(".engi-agent-items"), items.map((item) => ({ ...item, _key: item.id })), previousItems, updateItem, "details");
      previousItems = items.map((item) => ({ ...item, _key: item.id }));
      const error = root.querySelector("[data-agent-error]");
      error.textContent = state.error || "";
      error.hidden = !state.error;
      const empty = root.querySelector("[data-agent-empty]");
      empty.hidden = items.length > 0 || Boolean(state.error);
      empty.textContent = model.working ? model.current || "Working…" : "Idle";
      for (const [host, record] of terminals) if (!host.isConnected || !host.closest(".engi-agent-item")?.open) {
        record.observer.disconnect();
        record.terminal.dispose();
        terminals.delete(host);
      }
      if (follow) {
        const owner = state;
        let follower = scrollFollowers.get(scroller);
        if (!follower) { follower = {follow:true, adjusting:false, userScrolling:false}; scrollFollowers.set(scroller, follower); }
        let finished = false;
        const scrollToLatest = () => {
          if (finished) return;
          finished = true;
          if (state === owner && !disposed && follower.follow) {
            follower.adjusting = true;
            scroller.scrollTop = scroller.scrollHeight;
            state.follow = true;
          }
          follower.adjusting = false;
        };
        requestAnimationFrame(scrollToLatest);
        setTimeout(scrollToLatest, 50);
      }
    }
    async function poll() {
      clearTimeout(timer);
      if (!visible() || loading) return;
      const serial = generation, owner = state, session = model.session;
      loading = true;
      let changed = false;
      let followBeforeUpdate = null;
      try {
        const reply = await environment.emit({ type: "agent_activity", session, cursor: owner.cursor });
        if (serial !== generation || owner !== state || disposed) return;
        const scroller = scrollTarget || panel();
        followBeforeUpdate = following(scroller);
        changed = Boolean(reply.reset || owner.cursor !== reply.cursor || owner.error);
        const follower = scrollFollowers.get(scroller);
        if (changed && followBeforeUpdate && follower) follower.adjusting = true;
        if (reply.reset) {
          owner.items.clear();
          owner.details.clear();
          previousItems = [];
          stopTerminals();
          root.querySelector(".engi-agent-items").replaceChildren();
        }
        const retained = new Set(reply.retained || []);
        for (const id of owner.items.keys()) if (!retained.has(id)) {
          owner.items.delete(id);
          owner.details.delete(id);
        }
        for (const item of reply.items || []) {
          if (item.status === "running") owner.items.set(item.id, item);
          else { owner.items.delete(item.id); owner.details.delete(item.id); }
        }
        owner.cursor = reply.cursor;
        owner.catchingUp = reply.catchingUp;
        owner.error = null;
      } catch (error) {
        if (serial === generation) {
          const message = error.message || String(error);
          changed = owner.error !== message;
          owner.error = message;
        }
      } finally {
        if (serial === generation) {
          loading = false;
          if (changed) render(followBeforeUpdate);
          if (visible()) timer = setTimeout(poll, owner.catchingUp ? 100 : 1000);
        }
      }
    }
    function visibility() {
      clearTimeout(timer);
      if (visible()) poll();
    }
    document.addEventListener("visibilitychange", visibility);
    function update(nextRoot, nextModel) {
      if (!root) {
        root = nextRoot;
        root.innerHTML = `<header class="engi-pull-request-panel-heading engi-agent-heading">
          <button type="button" class="engi-icon-button engi-pr-back" data-command="pr-back" title="Back to chat" aria-label="Back to chat">${icon("arrow-left")}</button></header>
          <section class="engi-agent-panel" aria-label="Agent activity"><p data-agent-error role="alert" hidden></p><p data-agent-empty></p><div class="engi-agent-items"></div></section>`;
        scrollTarget = root.closest('.engi-agent-group-list') || panel();
        scrollTarget.addEventListener('scroll', onScroll, {passive:true});
        scrollTarget.addEventListener('wheel', onScrollIntent, {passive:true});
        scrollTarget.addEventListener('touchstart', onScrollIntent, {passive:true});
        scrollTarget.addEventListener('pointerdown', onScrollIntent, {passive:true});
        ticker = setInterval(() => {
          if (!visible()) return;
          for (const node of root.querySelectorAll('.engi-agent-item[data-status="running"]')) {
            const item = state.items.get(node.dataset.item);
            if (item) node.querySelector("time").textContent = elapsedTime(item);
          }
        }, 1000);
      }
      const changed = model?.session !== nextModel.session;
      const activated = nextModel.active && nextModel.working && (!model?.active || !model?.working || changed);
      if (changed) {
        generation++;
        clearTimeout(timer);
        loading = false;
        stopTerminals();
        previousItems = [];
        root.querySelector(".engi-agent-items").replaceChildren();
      }
      model = nextModel;
      state = sessionState(model.session || "");
      render();
      if (changed && scrollTarget === panel()) scrollTarget.scrollTop = state.scrollTop;
      if (activated) poll();
      if (!model.active || !model.working) clearTimeout(timer);
    }
    update.resume = visibility;
    update.pause = () => clearTimeout(timer);
    update.dispose = () => {
      disposed = true;
      generation++;
      clearTimeout(timer);
      clearInterval(ticker);
      stopTerminals();
      scrollTarget?.removeEventListener('scroll', onScroll);
      scrollTarget?.removeEventListener('wheel', onScrollIntent);
      scrollTarget?.removeEventListener('touchstart', onScrollIntent);
      scrollTarget?.removeEventListener('pointerdown', onScrollIntent);
      document.removeEventListener("visibilitychange", visibility);
    };
    return update;
  };
})();
