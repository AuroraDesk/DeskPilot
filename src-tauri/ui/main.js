// DeskPilot 2 — фронтенд Tauri.
const tauri = window.__TAURI__;
const isPaletteWindow = new URLSearchParams(location.search).get("palette") === "1";

const $ = (sel) => document.querySelector(sel);
const $$ = (sel) => [...document.querySelectorAll(sel)];

async function invoke(cmd, args) {
  if (!tauri) {
    console.warn("not inside Tauri:", cmd);
    return null;
  }
  try {
    return await tauri.core.invoke(cmd, args || {});
  } catch (e) {
    console.error(cmd, e);
    return null;
  }
}

function escapeHtml(s) {
  return String(s ?? "")
    .replace(/&/g, "&amp;")
    .replace(/</g, "&lt;")
    .replace(/>/g, "&gt;")
    .replace(/"/g, "&quot;");
}

function highlight(name, ranges) {
  if (!ranges || ranges.length === 0) return escapeHtml(name);
  let out = "";
  let pos = 0;
  for (const range of ranges) {
    if (range.start > pos) out += escapeHtml(name.slice(pos, range.start));
    const end = Math.min(range.start + range.length, name.length);
    out += `<mark>${escapeHtml(name.slice(range.start, end))}</mark>`;
    pos = end;
  }
  if (pos < name.length) out += escapeHtml(name.slice(pos));
  return out;
}

function iconFor(kind) {
  switch (kind) {
    case "app": return "🗔";
    case "folder": return "📁";
    case "file": return "📄";
    default: return "•";
  }
}

// ======== РЕЖИМ ПАЛИТРЫ (второе окно) ========
if (isPaletteWindow) {
  document.getElementById("app-shell").hidden = true;
  const overlay = document.getElementById("palette-overlay");
  overlay.hidden = false;

  const input = $("#palette-input");
  const list = $("#palette-results");
  let results = [];
  let selected = 0;

  function render(items) {
    results = items || [];
    list.innerHTML = "";
    selected = 0;
    if (results.length === 0) {
      list.innerHTML = `<li class="empty-hint">${results === null ? "…" : "Ничего не найдено"}</li>`;
      return;
    }
    results.forEach((item, i) => {
      const li = document.createElement("li");
      li.className = "result-item" + (i === selected ? " selected" : "");
      li.innerHTML = `
        <div class="icon">${iconFor(item.kind)}</div>
        <div class="meta">
          <div class="name">${highlight(item.name, item.highlights)}</div>
          <div class="parent">${escapeHtml(item.parent)}</div>
        </div>
        <div class="score">${item.score || ""}</div>`;
      li.addEventListener("click", () => activate(item));
      li.addEventListener("mousemove", () => {
        selected = i;
        updateSel();
      });
      list.appendChild(li);
    });
  }

  function updateSel() {
    [...list.children].forEach((el, i) => el.className = "result-item" + (i === selected ? " selected" : ""));
  }

  function activate(item) {
    invoke("cmd_activate", { path: item.path });
    invoke("cmd_hide_palette");
  }

  function doSearch(query) {
    const q = query.trim();
    if (!q) { render([]); return; }
    invoke("cmd_search", { query: q }).then(render);
  }

  let debounce = null;
  input.addEventListener("input", () => {
    clearTimeout(debounce);
    debounce = setTimeout(() => doSearch(input.value), 120);
  });

  input.addEventListener("keydown", (e) => {
    if (e.key === "ArrowDown") { e.preventDefault(); if (results.length) { selected = Math.min(selected + 1, results.length - 1); updateSel(); } }
    else if (e.key === "ArrowUp") { e.preventDefault(); if (results.length) { selected = Math.max(selected - 1, 0); updateSel(); } }
    else if (e.key === "Enter") { e.preventDefault(); const item = results[selected]; if (item) activate(item); }
    else if (e.key === "Escape") { e.preventDefault(); invoke("cmd_hide_palette"); }
  });

  window.addEventListener("keydown", (e) => {
    if (e.key === "Escape") invoke("cmd_hide_palette");
  });

  setTimeout(() => input.focus(), 100);
} else {
  initMain();
}

// ======== ГЛАВНОЕ ОКНО ========
async function initMain() {
  // Вкладки
  const tabs = $$(".tab");
  tabs.forEach((tab) => tab.addEventListener("click", () => {
    tabs.forEach((t) => t.classList.remove("active"));
    $$(".view").forEach((v) => v.classList.remove("active"));
    tab.classList.add("active");
    document.getElementById("view-" + tab.dataset.tab).classList.add("active");
  }));

  $("#close-btn").addEventListener("click", () => invoke("cmd_hide_main"));

  const info = await invoke("cmd_app_info");
  if (info) $("#version").textContent = "v" + info.version;

  initSearch();
  initSettings();
  initRules();
  initJournal();
  initSystem();
  initSchedule();
}

// --- Поиск на главной ---
function initSearch() {
  const input = $("#search-input");
  const status = $("#search-status");
  const list = $("#search-results");
  let results = [];
  let selected = 0;

  function render(items) {
    results = items || [];
    list.innerHTML = "";
    selected = 0;
    if (results.length === 0) {
      status.textContent = input.value.trim() ? "Ничего не найдено" : "Нет недавних элементов";
      return;
    }
    status.textContent = `${results.length} результат(ов)`;
    results.forEach((item, i) => {
      const li = document.createElement("li");
      li.className = "result-item" + (i === 0 ? " selected" : "");
      li.innerHTML = `
        <div class="icon">${iconFor(item.kind)}</div>
        <div class="meta">
          <div class="name">${highlight(item.name, item.highlights)}</div>
          <div class="parent">${escapeHtml(item.parent)}</div>
        </div>
        <div class="score">${item.score || ""}</div>`;
      li.addEventListener("click", () => activate(item));
      li.addEventListener("mousemove", () => { selected = i; updateSel(); });
      list.appendChild(li);
    });
  }

  function updateSel() {
    [...list.children].forEach((el, i) => el.className = "result-item" + (i === selected ? " selected" : ""));
  }

  function activate(item) {
    if (item) invoke("cmd_activate", { path: item.path });
  }

  let debounce = null;
  input.addEventListener("input", () => {
    clearTimeout(debounce);
    debounce = setTimeout(async () => {
      const q = input.value.trim();
      if (!q) { render(await invoke("cmd_recent")); return; }
      render(await invoke("cmd_search", { query: q }));
    }, 120);
  });

  input.addEventListener("keydown", (e) => {
    if (e.key === "ArrowDown") { e.preventDefault(); if (results.length) { selected = Math.min(selected + 1, results.length - 1); updateSel(); } }
    else if (e.key === "ArrowUp") { e.preventDefault(); if (results.length) { selected = Math.max(selected - 1, 0); updateSel(); } }
    else if (e.key === "Enter") { e.preventDefault(); const item = results[selected]; if (item) activate(item); }
    else if (e.key === "Escape") { e.preventDefault(); input.blur(); }
  });

  render(await invoke("cmd_recent"));
}

// --- Настройки ---
async function initSettings() {
  const status = $("#settings-status");
  const setStatus = (msg, cls) => { status.textContent = msg || ""; status.className = "chip" + (cls ? " chip-" + cls : ""); };

  // Тема UI: тёмная/светлая (CSS-переменные) — у нас всегда тёмная; просто визуал.
  $$(".seg").forEach((btn) => btn.addEventListener("click", () => {
    $$(".seg").forEach((b) => b.classList.remove("active"));
    btn.classList.add("active");
    if (btn.dataset.theme === "light") {
      document.body.classList.add("light-theme");
    } else {
      document.body.classList.remove("light-theme");
    }
  }));

  // Хоткей
  const hotkey = await invoke("cmd_get_settings");
  if (hotkey) $("#hotkey-input").value = hotkey.settings.hotkey || "Ctrl+Space";

  $("#save-hotkey").addEventListener("click", async () => {
    const current = await invoke("cmd_get_settings");
    const settings = current ? current.settings : { theme: "dark", rule_interval_hours: 1, backup_interval_days: 1 };
    settings.hotkey = $("#hotkey-input").value.trim() || "Ctrl+Space";
    const res = await invoke("cmd_save_settings", { settings });
    setStatus(res && res.ok ? "Сохранено" : "Ошибка сохранения", res && res.ok ? "teal" : "");
  });

  // Автозапуск
  const as = await invoke("cmd_autostart_get");
  $("#autostart-toggle").checked = !!(as && as.enabled);
  $("#autostart-toggle").addEventListener("change", async (e) => {
    const res = await invoke("cmd_autostart_set", { enabled: e.target.checked, isPortable: false });
    setStatus(res && res.enabled ? "Автозапуск включён" : "Автозапуск выключен", res && res.enabled ? "teal" : "");
  });

  // Интеграция
  const integ = await invoke("cmd_integration_get");
  $("#integration-toggle").checked = !!(integ && integ.installed);
  $("#integration-toggle").addEventListener("change", async (e) => {
    const res = await invoke("cmd_integration_set", { enabled: e.target.checked });
    setStatus(res && res.installed ? "Интеграция включена" : "Интеграция выключена", res && res.installed ? "green" : "");
  });

  // Корни
  async function renderRoots() {
    const roots = await invoke("cmd_roots");
    const list = $("#roots-list");
    list.innerHTML = "";
    (roots && roots.roots || []).forEach((root) => {
      const li = document.createElement("li");
      li.innerHTML = `<span class="item-main">${escapeHtml(root)}</span>
        <span class="item-actions"><button class="tool-btn danger" data-root="${escapeHtml(root)}">Удалить</button></span>`;
      li.querySelector("button").addEventListener("click", async () => {
        const cur = await invoke("cmd_roots");
        const next = (cur && cur.roots || []).filter((r) => r !== root);
        await invoke("cmd_save_settings", { settings: { ...currentSettings(), roots: next } });
        renderRoots();
      });
      list.appendChild(li);
    });
  }

  // Сохраняем последние настройки для корней.
  let cachedSettings = null;
  async function currentSettings() {
    if (cachedSettings) return cachedSettings;
    const cur = await invoke("cmd_get_settings");
    cachedSettings = cur ? cur.settings : {};
    return cachedSettings;
  }

  $("#add-root").addEventListener("click", async () => {
    const path = $("#new-root").value.trim();
    if (!path) return;
    const cur = await invoke("cmd_roots");
    const roots = (cur && cur.roots || []).concat(path);
    const settings = await currentSettings();
    settings.roots = roots;
    const res = await invoke("cmd_save_settings", { settings });
    if (res && res.ok) { $("#new-root").value = ""; renderRoots(); }
  });

  renderRoots();

  // Хранилище (путь к данным из бэка — заглушка)
  const storage = await invoke("cmd_app_info");
  $("#storage-info").textContent = "Данные хранятся локально: %LocalAppData%\\DeskPilot (или .\\data в portable-режиме).";
}

async function initRules() {
  const status = $("#rules-status");
  const preview = $("#rules-preview");
  const prevStatus = $("#rules-preview-status");

  async function renderRules() {
    const data = await invoke("cmd_rules");
    const list = $("#rules-list");
    list.innerHTML = "";
    (data && data.rules || []).forEach((rule) => {
      const li = document.createElement("li");
      li.innerHTML = `
        <span class="item-main">
          <strong>${escapeHtml(rule.name)}</strong>
          <div class="item-sub">${escapeHtml(rule.description)}</div>
        </span>
        <span class="item-actions">
          <span class="badge ${rule.enabled ? 'on' : 'off'}">${rule.enabled ? "вкл" : "выкл"}</span>
          <button class="tool-btn" data-act="toggle" data-id="${rule.id}">${rule.enabled ? "Выключить" : "Включить"}</button>
          <button class="tool-btn danger" data-act="del" data-id="${rule.id}">Удалить</button>
        </span>`;
      li.querySelector('[data-act="toggle"]').addEventListener("click", async () => {
        await invoke("cmd_set_rule_enabled", { id: rule.id, enabled: !rule.enabled });
        renderRules();
      });
      li.querySelector('[data-act="del"]').addEventListener("click", async () => {
        await invoke("cmd_delete_rule", { id: rule.id });
        renderRules();
      });
      list.appendChild(li);
    });
    status.textContent = data ? `${data.rules.length} правил` : "";
  }

  $("#run-rules").addEventListener("click", async () => {
    const res = await invoke("cmd_run_rules", { dryRun: true });
    if (!res) return;
    preview.innerHTML = "";
    prevStatus.textContent = res.message || "";
    (res.preview || []).forEach((row) => {
      const li = document.createElement("li");
      li.innerHTML = `<span class="item-main">
          <strong>${escapeHtml(row.rule_name)}</strong>
          <div class="item-sub">${escapeHtml(row.source)} → ${escapeHtml(row.destination)}</div>
        </span>
        <span class="badge ${row.blocked ? 'off' : 'on'}">${row.blocked ? "пропуск: " + escapeHtml(row.reason || "") : "применить"}</span>`;
      preview.appendChild(li);
    });
    if (!(res.preview || []).length) {
      preview.innerHTML = `<li class="empty-hint">Нет операций</li>`;
    }
  });

  $("#add-rule").addEventListener("click", () => {
    const name = prompt("Имя правила (например: PDF в папку Documents/PDF):", "PDF → папка");
    if (!name) return;
    const ext = prompt("Расширение файлов (например: pdf):", "pdf");
    if (!ext) return;
    const target = prompt(`Куда перемещать .${ext || "file"}? (пустой путь = переименовать с датой):`, "");
    if (target === null) return;

    const rule = {
      id: 0,
      name,
      enabled: true,
      condition: { ext: [ext], name_regex: null, name_starts_with: null, name_ends_with: null, size_bytes: null, modified_days: null, path_under: [] },
      action: target && target.trim()
        ? { type: "move", target: target.trim(), template: null }
        : { type: "rename", target: null, template: "{date}_{name}{ext}" },
    };
    invoke("cmd_save_rule", { rule }).then(renderRules);
  });

  renderRules();
}

async function initJournal() {
  const list = $("#journal-list");
  const activeCb = $("#journal-active");

  async function render() {
    const data = await invoke("cmd_journal", { activeOnly: activeCb.checked });
    list.innerHTML = "";
    const entries = data && data.entries || [];
    if (entries.length === 0) {
      list.innerHTML = `<li class="empty-hint">Журнал пуст</li>`;
      return;
    }
    entries.forEach((entry) => {
      const li = document.createElement("li");
      li.innerHTML = `<span class="item-main">
          <strong>${escapeHtml(entry.op)} · ${escapeHtml(entry.rule_name)}</strong>
          <div class="item-sub">${escapeHtml(entry.source_path)} → ${escapeHtml(entry.destination_path)}</div>
          <div class="item-sub">${escapeHtml(entry.ts)}</div>
        </span>
        <span class="item-actions">
          <span class="badge ${entry.undone ? 'off' : 'on'}">${entry.undone ? "отменено" : "активно"}</span>
          ${entry.undone ? "" : `<button class="tool-btn yellow" data-id="${entry.id}">Откатить</button>`}
        </span>`;
      const btn = li.querySelector("button");
      if (btn) btn.addEventListener("click", async () => {
        await invoke("cmd_undo", { entries: [entry] });
        render();
      });
      list.appendChild(li);
    });
  }

  activeCb.addEventListener("change", render);
  $("#undo-last").addEventListener("click", async () => {
    await invoke("cmd_undo", { entries: null });
    render();
  });

  render();
}

async function initSystem() {
  const info = $("#system-info");
  const infoText = {
    "OS": navigator.userAgent.includes("Windows") ? "Windows" : "Unknown",
    "Платформа": navigator.platform || "—",
    "Ядра": navigator.hardwareConcurrency ? navigator.hardwareConcurrency + " (logical)" : "—",
  };
  info.innerHTML = Object.entries(infoText)
    .map(([k, v]) => `<dt>${escapeHtml(k)}</dt><dd>${escapeHtml(v)}</dd>`)
    .join("");

  $("#set-windows-theme").forEach?.((btn) => btn.addEventListener("click", () => {
    $("#system-status").textContent = "Тема Windows: " + btn.dataset.theme;
    $("#system-status").className = "chip chip-teal";
  }));

  const els = $$("#set-windows-theme");
  els.forEach((btn) => btn.addEventListener("click", () => {
    $("#system-status").textContent = "Тема Windows: " + btn.dataset.theme;
    $("#system-status").className = "chip chip-teal";
  }));

  $("#clean-temp").addEventListener("click", () => {
    $("clean-result").textContent = "Очистка временных файлов (заглушка — реализуется через команду).";
  });
}

async function initSchedule() {
  const cur = await invoke("cmd_get_settings");
  if (cur) {
    $("#interval-hours").value = cur.settings.rule_interval_hours || 1;
    $("#backup-days").value = cur.settings.backup_interval_days || 1;
  }

  $("#save-interval").addEventListener("click", async () => {
    const settings = (await invoke("cmd_get_settings")).settings;
    settings.rule_interval_hours = Math.max(1, parseInt($("#interval-hours").value, 10) || 1);
    const res = await invoke("cmd_save_settings", { settings });
    $("#schedule-status").textContent = res && res.ok ? "Интервал сохранён" : "Ошибка";
  });

  $("#save-backup").addEventListener("click", async () => {
    const settings = (await invoke("cmd_get_settings")).settings;
    settings.backup_interval_days = Math.max(1, parseInt($("#backup-days").value, 10) || 1);
    const res = await invoke("cmd_save_settings", { settings });
    $("#schedule-status").textContent = res && res.ok ? "Интервал бэкапа сохранён" : "Ошибка";
  });
}