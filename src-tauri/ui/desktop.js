// DeskPilot — рабочий стол в стиле iTop Easy Desktop: боксы, иконки, виджеты, страницы.
(() => {
  "use strict";
  const T = window.__TAURI__;
  const invoke = (cmd, args) => T.core.invoke(cmd, args || {});
  const $ = (s) => document.querySelector(s);
  const esc = (s) => String(s == null ? "" : s).replace(/[&<>"']/g, (c) => ({ "&": "&amp;", "<": "&lt;", ">": "&gt;", '"': "&quot;", "'": "&#39;" }[c]));
  const errText = (e) => (typeof e === "string" ? e : (e && e.message) || String(e));

  const ICON_PLACEHOLDER = { dir: "📁", app: "🚀", image: "🖼", doc: "📄", file: "📄", portal: "📂" };
  const SORT_OPTS = [["name", "По имени"], ["size", "По размеру"], ["date", "По дате"], ["usage", "По частоте"]];
  const WIDGET_NAMES = { clock: "Часы", calendar: "Календарь", notes: "Заметки", weather: "Погода", pomodoro: "Pomodoro", quick: "Быстрые инструменты", system: "Система", net: "Сеть", messages: "Сообщения", player: "Плеер" };
  const WIDGET_SIZES = { clock: [230, 140], calendar: [300, 310], notes: [300, 260], weather: [320, 380], pomodoro: [250, 230], quick: [290, 240], system: [320, 150], net: [300, 160], messages: [420, 210], player: [380, 240] };
  // Пресеты цветов (акцент-тинт) для боксов и виджетов + цвета акцентов DeskPilot.
  const COLOR_PRESETS = [
    ["night", "Ночь", "#1e293b"],
    ["teal", "Бирюза", "#0f766e"],
    ["indigo", "Индиго", "#4338ca"],
    ["violet", "Фиалка", "#6d28d9"],
    ["ocean", "Океан", "#0e7490"],
    ["forest", "Лес", "#166534"],
    ["sunset", "Закат", "#c2410c"],
    ["rose", "Роза", "#be185d"],
    ["graphite", "Графит", "#475569"],
  ];
  const DP_ACCENT_HEX = { teal: "#2dd4bf", blue: "#60a5fa", violet: "#a78bfa", green: "#4ade80", amber: "#fbbf24", rose: "#fb7185" };

  let doc = null;
  let meta = { is_pro: false, max_boxes: 3 };
  const unlocked = new Set();
  const expandedPortals = new Set();
  const calView = {};
  let hiddenAll = false;
  let modalBoxId = null;
  let modalWidgetId = null;
  let toastTimer = null;
  let notesSaveTimer = null;
  let pollTimer = null;
  let pollBusy = false;
  let feedSig = "";
  let volTimer = null;
  let lastMedia = { found: false, playing: false, pos: 0, dur: 0, at: 0, title: "", artist: "", reported: -1, reportedAt: 0, app_id: "", volume: null, volDragging: false };

  // Кастомизация рабочего стола (из настроек основного окна): панель, боксы, виджеты.
  let deskCfg = { barPos: "bottom", barCollapse: false, barOpacity: 94, barScale: 100, boxesHover: false, widgetsOpacity: 100, widgetsHover: false };
  const boxHover = new Set();
  const widgetHover = new Set();

  // Настоящие иконки Windows (команда cmd_desk_icons возвращает PNG data URL).
  const iconCache = new Map();
  const iconAsked = new Set();
  const iconPending = new Set();
  let iconTimer = null;

  // Окно рабочего стола лежит под остальными окнами, поэтому на время ввода
  // текста, открытого диалога и перетаскивания его временно поднимаем наверх.
  let inputFocused = false;
  let modalHolds = 0;
  let dragHolds = 0;
  let deskRaised = false;
  let pendingRender = false;
  let modalOpen = false;

  function applyDeskFocus() {
    const want = inputFocused || modalHolds > 0 || dragHolds > 0;
    if (want === deskRaised) return;
    deskRaised = want;
    invoke("cmd_desk_focus", { active: want }).catch(() => {});
  }

  function iconUrl(path) {
    return iconCache.get(String(path || "").toLowerCase()) || "";
  }

  function iconContent(path, kind) {
    const url = iconUrl(path);
    if (url) return '<img class="desk-ico" src="' + url + '" alt="" draggable="false" />';
    return '<span class="desk-ico-ph" data-icon-path="' + esc(path) + '">' + (ICON_PLACEHOLDER[kind] || "📄") + "</span>";
  }

  function applyIcons() {
    document.querySelectorAll(".desk-ico-ph[data-icon-path]").forEach((el) => {
      const url = iconUrl(el.dataset.iconPath);
      if (!url) return;
      const img = document.createElement("img");
      img.className = "desk-ico";
      img.src = url;
      img.alt = "";
      img.draggable = false;
      el.replaceWith(img);
    });
  }

  function requestIcons(paths) {
    let added = false;
    (paths || []).forEach((raw) => {
      const s = String(raw || "").trim();
      if (!s) return;
      const k = s.toLowerCase();
      if (iconCache.has(k) || iconAsked.has(k)) return;
      iconAsked.add(k);
      iconPending.add(s);
      added = true;
    });
    if (!added) return;
    clearTimeout(iconTimer);
    iconTimer = setTimeout(flushIcons, 40);
  }

  async function flushIcons() {
    if (!iconPending.size) return;
    const batch = Array.from(iconPending).slice(0, 300);
    batch.forEach((p) => iconPending.delete(p));
    try {
      const map = await invoke("cmd_desk_icons", { paths: batch });
      const got = map && typeof map === "object" ? map : {};
      batch.forEach((p) => {
        const k = p.toLowerCase();
        const url = got[p] || "";
        iconCache.set(k, url);
        if (!url) iconAsked.delete(k); // неудачу не кэшируем навсегда
      });
      applyIcons();
    } catch (_) {
      batch.forEach((p) => iconAsked.delete(p.toLowerCase()));
    }
    if (iconPending.size) iconTimer = setTimeout(flushIcons, 40);
  }

  function visibleItemPaths() {
    const paths = [];
    doc.items.forEach((it) => {
      if (it.portal || !it.path) return;
      if (!it.box_id) { paths.push(it.path); return; }
      const bx = doc.boxes.find((b) => b.id === it.box_id);
      if (!bx || !bx.private || unlocked.has(bx.id)) paths.push(it.path);
    });
    return paths;
  }

  function widgetOpacity(w) {
    // Прозрачность можно сделать вплоть до 1% (почти полностью прозрачный виджет).
    const own = (typeof w.opacity === "number" && isFinite(w.opacity)) ? Math.max(0.01, Math.min(1, w.opacity)) : 0.92;
    const k = Math.max(0.01, Math.min(1, (deskCfg.widgetsOpacity || 100) / 100));
    return Math.max(0.01, Math.min(1, own * k));
  }

  // ---- Кастомизация рабочего стола: панель, боксы, виджеты ----
  function clampInt(v, min, max, def) {
    const n = parseInt(v, 10);
    return isFinite(n) ? Math.max(min, Math.min(max, n)) : def;
  }

  function normalizeDeskCfg(s) {
    s = s || {};
    return {
      barPos: ["bottom", "top", "left", "right"].indexOf(s.desk_bar_position) >= 0 ? s.desk_bar_position : "bottom",
      barCollapse: !!s.desk_bar_collapse,
      barOpacity: clampInt(s.desk_bar_opacity, 35, 100, 94),
      barScale: clampInt(s.desk_bar_scale, 80, 130, 100),
      boxesHover: !!s.desk_boxes_hover_collapse,
      widgetsOpacity: clampInt(s.desk_widgets_opacity, 1, 100, 100),
      widgetsHover: !!s.desk_widgets_hover_collapse,
    };
  }

  function applyDeskSettings(s) {
    if (!s) return;
    deskCfg = normalizeDeskCfg(s);
    const b = document.body;
    b.dataset.barPos = deskCfg.barPos;
    b.classList.toggle("bar-collapse", deskCfg.barCollapse);
    b.style.setProperty("--dp-bar-opacity", String(deskCfg.barOpacity / 100));
    b.style.setProperty("--dp-bar-scale", String(deskCfg.barScale / 100));
    const bar = $("#desk-bar");
    if (bar && !deskCfg.barCollapse) bar.classList.remove("bar-open");
    if (doc) render(); else syncBarOpenState();
  }

  async function loadDeskSettings() {
    try {
      const r = await invoke("cmd_get_settings");
      applyDeskSettings(r && r.settings);
    } catch (_) {}
  }

  const FONTS = [["system", "Системный"], ["segoe", "Segoe UI"], ["georgia", "Georgia"], ["consolas", "Consolas"]];

  function sortLabel(v) {
    const hit = SORT_OPTS.find(([val]) => val === (v || "name"));
    return hit ? hit[1] : SORT_OPTS[0][1];
  }
  function fontLabel(v) {
    const hit = FONTS.find(([val]) => val === (v || "system"));
    return hit ? hit[1] : FONTS[0][1];
  }

  // ---- Выпадающие списки рабочего стола ----
  // Системный <select> в окне WebView2 обрезается краем окна/бокса и перекрывает
  // соседние элементы, поэтому списки рисуются в body (position: fixed) и
  // позиционируются с замером реального размера и ограничением по краям окна.
  let ddOpenBtn = null;

  function ddHtml(kind, value, label, extra) {
    return '<div class="desk-dd"><button type="button" class="desk-dd-btn" data-dd-toggle="' + esc(kind) + '" data-dd-value="' + esc(value) + '"' + (extra || "") + ' aria-haspopup="listbox" aria-expanded="false">' +
      '<span class="desk-dd-label">' + esc(label) + '</span><span class="desk-dd-arrow">▾</span></button></div>';
  }

  function ddOptionsFor(btn) {
    const kind = btn.dataset.ddToggle;
    if (kind === "sort") return SORT_OPTS.slice();
    if (kind === "font") return FONTS.slice();
    if (kind === "autocollapse") return [["", "Как в общих настройках"], ["1", "Включено"], ["0", "Отключено"]];
    if (kind === "merge") {
      const boxId = btn.dataset.ddBox || "";
      const cur = doc.boxes.find((x) => x.id === boxId);
      const page = cur ? cur.page : activePage();
      return doc.boxes.filter((o) => o.id !== boxId && o.page === page && !o.private).map((o) => [o.id, o.name]);
    }
    return [];
  }

  function ensureDdMenu() {
    let m = $("#desk-dd-menu");
    if (!m) {
      m = document.createElement("div");
      m.id = "desk-dd-menu";
      m.className = "desk-dd-menu";
      m.hidden = true;
      document.body.appendChild(m);
    }
    return m;
  }

  function closeDeskDropdown() {
    const m = $("#desk-dd-menu");
    if (m) m.hidden = true;
    if (ddOpenBtn) {
      ddOpenBtn.classList.remove("open");
      ddOpenBtn.setAttribute("aria-expanded", "false");
      ddOpenBtn = null;
    }
    setTimeout(() => { if (doc) syncHoverCollapse(); }, 0);
  }

  // Ставит всплывающий элемент рядом с якорем так, чтобы он целиком помещался в окне.
  function positionFloating(el, anchorRect, opts) {
    opts = opts || {};
    const vw = window.innerWidth, vh = window.innerHeight;
    const gap = opts.gap == null ? 6 : opts.gap;
    const margin = opts.margin == null ? 8 : opts.margin;
    const minH = opts.minH || 80;
    const maxW = Math.max(120, vw - margin * 2);
    let w = el.offsetWidth;
    if (opts.matchWidth) w = Math.max(w, anchorRect.width);
    w = Math.min(Math.max(w, 120), maxW);
    el.style.width = Math.round(w) + "px";
    el.style.maxHeight = "none";
    const natural = el.scrollHeight + 2; // + рамка 1px сверху и снизу (border-box)
    const spaceBelow = Math.max(0, vh - anchorRect.bottom - gap - margin);
    const spaceAbove = Math.max(0, anchorRect.top - gap - margin);
    let above = opts.preferAbove != null ? opts.preferAbove : (spaceAbove >= spaceBelow);
    if (above && spaceAbove < Math.min(natural, minH) && spaceBelow > spaceAbove) above = false;
    if (!above && spaceBelow < Math.min(natural, minH) && spaceAbove > spaceBelow) above = true;
    const space = above ? spaceAbove : spaceBelow;
    const maxH = Math.max(40, Math.min(natural, Math.max(40, Math.min(space, vh - margin * 2))));
    el.style.maxHeight = Math.round(maxH) + "px";
    const h = Math.min(natural, maxH);
    const left = Math.max(margin, Math.min(vw - w - margin, anchorRect.left));
    let top = above ? (anchorRect.top - gap - h) : (anchorRect.bottom + gap);
    top = Math.max(margin, Math.min(vh - h - margin, top));
    el.style.left = Math.round(left) + "px";
    el.style.top = Math.round(top) + "px";
    return { width: w, height: h, above: above };
  }

  function openDeskDropdown(btn) {
    const menu = ensureDdMenu();
    if (ddOpenBtn === btn && !menu.hidden) { closeDeskDropdown(); return; }
    closeDeskDropdown();
    const options = ddOptionsFor(btn);
    if (!options.length) return;
    const cur = btn.dataset.ddValue || options[0][0];
    menu.innerHTML = options.map(([v, label]) =>
      '<button type="button" class="desk-dd-opt' + (v === cur ? " active" : "") + '" data-dd-opt="' + esc(v) + '" role="option" aria-selected="' + (v === cur ? "true" : "false") + '">' + esc(label) + "</button>"
    ).join("");
    menu.style.left = "0px";
    menu.style.top = "0px";
    menu.hidden = false;
    btn.classList.add("open");
    btn.setAttribute("aria-expanded", "true");
    ddOpenBtn = btn;
    positionFloating(menu, btn.getBoundingClientRect(), { gap: 4, margin: 8, matchWidth: true, minH: 96 });
    const act = menu.querySelector(".desk-dd-opt.active");
    if (act && act.scrollIntoView) act.scrollIntoView({ block: "nearest" });
  }

  async function pickDeskDropdown(optEl) {
    const btn = ddOpenBtn;
    if (!btn || !optEl) return;
    const v = optEl.dataset.ddOpt || "";
    const kind = btn.dataset.ddToggle;
    const inModal = !!btn.closest("#desk-modal");
    btn.dataset.ddValue = v;
    const lbl = btn.querySelector(".desk-dd-label");
    if (lbl) lbl.textContent = optEl.textContent || "";
    closeDeskDropdown();
    if (kind === "sort" && !inModal && btn.dataset.ddBox) {
      const b = doc.boxes.find((x) => x.id === btn.dataset.ddBox);
      if (b) { b.sort = v || "name"; await saveAndRender(); }
    }
  }

  function kindFromExt(ext) {
    const rules = (doc && doc.rules) || {};
    const e = String(ext || "").toLowerCase();
    if ((rules.apps || []).includes(e)) return "app";
    if ((rules.images || []).includes(e)) return "image";
    return "doc";
  }

  function toast(text) {
    const el = $("#desk-toast");
    if (!el) return;
    el.textContent = text;
    el.hidden = false;
    clearTimeout(toastTimer);
    toastTimer = setTimeout(() => { el.hidden = true; }, 3200);
  }

  // ---- Состояние ----
  function applyState(st) {
    if (!st || !st.doc) return;
    doc = st.doc;
    meta.is_pro = !!st.is_pro;
    meta.max_boxes = st.max_boxes || 3;
    if (!doc.rules) doc.rules = { docs: [], images: [], apps: [] };
    if (!Array.isArray(doc.pages) || !doc.pages.length) doc.pages = [{ id: "p1", name: "Страница 1" }];
    if (!doc.active_page) doc.active_page = doc.pages[0].id;
    normalizeTabsDoc();
    render();
  }

  async function loadState() {
    try {
      const st = await invoke("cmd_desk_state");
      applyState(st);
    } catch (e) {
      toast("Не удалось загрузить рабочий стол: " + errText(e));
    }
  }

  async function saveQuiet() {
    try {
      const st = await invoke("cmd_desk_save", { doc });
      if (st && st.doc) {
        doc = st.doc;
        meta.is_pro = !!st.is_pro;
        meta.max_boxes = st.max_boxes || meta.max_boxes;
      }
      return true;
    } catch (e) {
      toast("Ошибка сохранения: " + errText(e));
      return false;
    }
  }

  async function saveAndRender() {
    const ok = await saveQuiet();
    if (ok) render();
  }

  // ---- Временный фокус окна для диалогов ввода ----
  async function withFocus(fn) {
    modalHolds += 1;
    deskRaised = true;
    try { await invoke("cmd_desk_focus", { active: true }); } catch (_) {}
    try { return await fn(); } finally {
      modalHolds = Math.max(0, modalHolds - 1);
      applyDeskFocus();
    }
  }
  // Собственные диалоги вместо window.prompt/confirm/alert: системные окна WebView2
  // показывают заголовок «Сообщение с tauri.localhost:», а наши — нет.
  let dlgOpen = false;
  function openDeskDialog(opts) {
    return new Promise((resolve) => {
      const dlg = $("#desk-dlg");
      const titleEl = $("#desk-dlg-title"), textEl = $("#desk-dlg-text"), inp = $("#desk-dlg-input");
      const okBtn = $("#desk-dlg-ok"), cancelBtn = $("#desk-dlg-cancel");
      if (!dlg || !titleEl || !textEl || !inp || !okBtn || !cancelBtn) {
        if (opts.input) resolve(window.prompt(opts.text, opts.def == null ? "" : String(opts.def)));
        else if (opts.cancel) resolve(window.confirm(opts.text));
        else { window.alert(opts.text); resolve(undefined); }
        return;
      }
      titleEl.textContent = opts.title || "DeskPilot";
      textEl.textContent = opts.text || "";
      textEl.hidden = !opts.text;
      okBtn.textContent = opts.okText || "ОК";
      cancelBtn.textContent = opts.cancelText || "Отмена";
      cancelBtn.hidden = !opts.cancel;
      inp.hidden = !opts.input;
      inp.value = opts.def == null ? "" : String(opts.def);
      dlg.hidden = false;
      if (!dlgOpen) { dlgOpen = true; modalHolds += 1; }
      applyDeskFocus();
      let finished = false;
      const cleanup = () => {
        okBtn.removeEventListener("click", onOk);
        cancelBtn.removeEventListener("click", onCancel);
        dlg.removeEventListener("mousedown", onBg);
        document.removeEventListener("keydown", onKey, true);
      };
      const finish = (val) => {
        if (finished) return;
        finished = true;
        cleanup();
        dlg.hidden = true;
        if (dlgOpen) { dlgOpen = false; modalHolds = Math.max(0, modalHolds - 1); }
        applyDeskFocus();
        resolve(val);
      };
      const onOk = (ev) => {
        if (ev) { ev.preventDefault(); ev.stopPropagation(); }
        finish(opts.input ? inp.value : (opts.cancel ? true : undefined));
      };
      const onCancel = (ev) => {
        if (ev) { ev.preventDefault(); ev.stopPropagation(); }
        finish(opts.input ? null : (opts.cancel ? false : undefined));
      };
      const onBg = (ev) => { if (ev.target === dlg) onCancel(); };
      const onKey = (ev) => {
        if (ev.key === "Enter") onOk(ev);
        else if (ev.key === "Escape") onCancel(ev);
      };
      okBtn.addEventListener("click", onOk);
      cancelBtn.addEventListener("click", onCancel);
      dlg.addEventListener("mousedown", onBg);
      document.addEventListener("keydown", onKey, true);
      setTimeout(() => {
        if (opts.input) { try { inp.focus(); inp.select(); } catch (_) {} }
        else { try { okBtn.focus(); } catch (_) {} }
      }, 30);
    });
  }
  const ask = (text, def) => openDeskDialog({ title: "DeskPilot", text, input: true, def, cancel: true });
  const askConfirm = (text) => openDeskDialog({ title: "Подтверждение", text, cancel: true, okText: "Да" });
  const askAlert = (text) => openDeskDialog({ title: "DeskPilot", text, cancel: false });

  function activePage() { return doc.active_page || (doc.pages[0] && doc.pages[0].id) || ""; }

  // ---- Панель страниц и действий ----
  function renderBar() {
    const bar = $("#desk-bar");
    if (!bar) return;
    const cur = activePage();
    const tabs = doc.pages.map((p) => {
      const act = p.id === cur;
      return '<div class="desk-page-tab' + (act ? " active" : "") + '" data-page="' + esc(p.id) + '" title="Страница рабочего стола">' +
        '<span class="desk-page-name">' + esc(p.name) + "</span>" +
        (act ? '<button class="desk-page-btn" data-page-ren="' + esc(p.id) + '" title="Переименовать страницу" type="button">✎</button>' +
               '<button class="desk-page-btn" data-page-del="' + esc(p.id) + '" title="Удалить страницу" type="button">✕</button>' : "") +
        "</div>";
    }).join("");
    bar.innerHTML =
      '<div class="desk-pages">' + tabs +
        '<button class="desk-bar-btn" id="desk-page-add" type="button" title="Добавить страницу">＋ страница</button>' +
      "</div>" +
      '<div class="desk-actions">' +
        '<button class="desk-bar-btn" id="desk-box-add" type="button" title="Создать бокс">＋ Бокс</button>' +
        '<button class="desk-bar-btn" id="desk-auto-sort" type="button" title="Разложить иконки по группам">Сортировать</button>' +
        '<button class="desk-bar-btn" id="desk-optimize" type="button" title="Автораскладка и цвета боксов и виджетов">Оптимизировать</button>' +
        '<button class="desk-bar-btn" id="desk-widget-add" type="button" title="Добавить виджет">＋ Виджет</button>' +
        '<button class="desk-bar-btn" id="desk-rescan" type="button" title="Обновить иконки рабочего стола">⟳</button>' +
      "</div>";
    bindBar();
  }

  function bindBar() {
    const bar = $("#desk-bar");
    if (!bar) return;
    bindBarHover();
    syncBarOpenState();
    bar.querySelectorAll(".desk-page-tab").forEach((tab) => {
      tab.addEventListener("click", async (e) => {
        const id = tab.dataset.page;
        if (e.target.closest("[data-page-ren]")) {
          const p = doc.pages.find((x) => x.id === id);
          if (!p) return;
          const name = await ask("Название страницы:", p.name);
          if (name === null) return;
          p.name = String(name).trim().slice(0, 40) || p.name;
          await saveAndRender();
          return;
        }
        if (e.target.closest("[data-page-del]")) {
          e.stopPropagation();
          if (doc.pages.length <= 1) { toast("Нельзя удалить единственную страницу"); return; }
          const p = doc.pages.find((x) => x.id === id);
          if (!p) return;
          if (!(await askConfirm("Удалить страницу «" + p.name + "»? Боксы и виджеты этой страницы будут удалены, иконки останутся на рабочем столе."))) return;
          doc.pages = doc.pages.filter((x) => x.id !== id);
          const removedBoxes = new Set(doc.boxes.filter((b) => b.page === id).map((b) => b.id));
          doc.boxes = doc.boxes.filter((b) => b.page !== id);
          doc.widgets = doc.widgets.filter((w) => w.page !== id);
          doc.items.forEach((it) => { if (removedBoxes.has(it.box_id)) it.box_id = ""; });
          if (doc.active_page === id) doc.active_page = doc.pages[0].id;
          await saveAndRender();
          return;
        }
        if (id && id !== doc.active_page) {
          doc.active_page = id;
          await saveQuiet();
          render();
        }
      });
    });
    const addPage = $("#desk-page-add");
    if (addPage) addPage.addEventListener("click", async () => {
      if (doc.pages.length >= 10) { toast("Максимум 10 страниц"); return; }
      const def = "Страница " + (doc.pages.length + 1);
      const name = await ask("Название новой страницы:", def);
      if (name === null) return;
      const np = { id: "p" + Date.now(), name: String(name).trim().slice(0, 40) || def };
      doc.pages.push(np);
      doc.active_page = np.id;
      await saveAndRender();
    });
    const addBox = $("#desk-box-add");
    if (addBox) addBox.addEventListener("click", async () => {
      if (!meta.is_pro && doc.boxes.length >= meta.max_boxes) {
        toast("Бесплатная версия: не более " + meta.max_boxes + " боксов. Оформите Pro в «Настройки → Лицензия».");
        return;
      }
      const n = doc.boxes.length + 1;
      const spot = freeBoxSpot(320, 300);
      doc.boxes.push({
        id: "b" + Date.now(), page: activePage(), name: "Бокс " + n,
        x: spot.x, y: spot.y, w: 320, h: 300,
        collapsed: false, opacity: 0.88, color: "#1e293b", font: "system", font_size: 13, private: false, sort: "name",
        tabs: [{ id: "t_main", name: "Основное" }], active_tab: "t_main",
      });
      await saveAndRender();
    });
    const autoSort = $("#desk-auto-sort");
    if (autoSort) autoSort.addEventListener("click", async () => {
      try {
        const st = await invoke("cmd_desk_auto_sort");
        applyState(st);
        toast("Иконки разложены по группам");
      } catch (e) { toast(errText(e)); }
    });
    const optimizeBtn = $("#desk-optimize");
    if (optimizeBtn) optimizeBtn.addEventListener("click", openOptimizeModal);
    const addWidget = $("#desk-widget-add");
    if (addWidget) addWidget.addEventListener("click", (e) => { e.stopPropagation(); toggleWidgetMenu(addWidget); });
    const rescan = $("#desk-rescan");
    if (rescan) rescan.addEventListener("click", async () => {
      try {
        const st = await invoke("cmd_desk_scan");
        applyState(st);
        toast("Иконки рабочего стола синхронизированы");
      } catch (e) { toast(errText(e)); }
    });
  }

  // ---- Свободные иконки (не в боксах) ----
  function renderFree() {
    const freeEl = $("#desk-free");
    if (!freeEl) return;
    const items = doc.items.filter((i) => !i.box_id && !i.portal && !i.missing);
    if (!items.length) { freeEl.innerHTML = ""; return; }
    freeEl.innerHTML = items.map((it) =>
      '<div class="desk-icon" data-id="' + esc(it.id) + '" title="' + esc(it.name) + '">' +
        '<div class="desk-icon-img">' + iconContent(it.path, it.kind) + "</div>" +
        '<div class="desk-icon-name">' + esc(it.name) + "</div>" +
      "</div>"
    ).join("");
    requestIcons(items.map((i) => i.path));
    freeEl.querySelectorAll(".desk-icon").forEach((el) => {
      const it = doc.items.find((i) => i.id === el.dataset.id);
      if (!it) return;
      el.addEventListener("click", () => openItem(it));
    });
  }

  async function openItem(it) {
    if (it.missing) { toast("Файл не найден: " + it.path); return; }
    try { await invoke("cmd_desk_touch", { path: it.path }); } catch (_) {}
    it.usage = (it.usage || 0) + 1;
    it.last_used = Math.floor(Date.now() / 1000);
    try { await invoke("cmd_activate", { path: it.path }); }
    catch (e) { toast("Не удалось открыть: " + errText(e)); }
  }

  // ---- Боксы ----
  // ---- Вкладки, стыковка и объединение боксов ----
  function tabId() { return "t" + Date.now().toString(36) + Math.random().toString(36).slice(2, 6); }

  function ensureBoxTabs(box) {
    if (!box) return box;
    if (!Array.isArray(box.tabs)) box.tabs = [];
    box.tabs = box.tabs.filter((t) => t && typeof t === "object");
    box.tabs.forEach((t, i) => {
      if (!t.id) t.id = i === 0 ? "t_main" : tabId();
      t.id = String(t.id).slice(0, 60);
      t.name = String(t.name || ("Вкладка " + (i + 1))).trim().slice(0, 40) || ("Вкладка " + (i + 1));
    });
    if (!box.tabs.length) box.tabs.push({ id: "t_main", name: "Основное" });
    const ids = new Set();
    box.tabs.forEach((t) => { while (ids.has(t.id)) t.id = tabId(); ids.add(t.id); });
    if (!box.active_tab || !box.tabs.some((t) => t.id === box.active_tab)) box.active_tab = box.tabs[0].id;
    return box;
  }

  function normalizeTabsDoc() {
    (doc.boxes || []).forEach((b) => ensureBoxTabs(b));
    (doc.items || []).forEach((it) => {
      if (!it.box_id) { it.tab = ""; return; }
      const b = doc.boxes.find((x) => x.id === it.box_id);
      if (!b) return;
      if (!it.tab || !b.tabs.some((t) => t.id === it.tab)) it.tab = b.tabs[0].id;
    });
  }

  function sortedItems(box) {
    ensureBoxTabs(box);
    const first = box.tabs[0] ? box.tabs[0].id : "";
    const active = box.active_tab || first;
    const list = doc.items.filter((i) => i.box_id === box.id && (i.tab || first) === active);
    const mode = box.sort || "name";
    const byName = (a, b) => String(a.name || "").toLowerCase().localeCompare(String(b.name || "").toLowerCase(), "ru");
    const cmp = {
      name: byName,
      size: (a, b) => (Number(b.size) || 0) - (Number(a.size) || 0) || byName(a, b),
      date: (a, b) => (Number(b.mtime) || 0) - (Number(a.mtime) || 0) || byName(a, b),
      usage: (a, b) => (Number(b.usage) || 0) - (Number(a.usage) || 0) || byName(a, b),
    }[mode] || byName;
    return list.slice().sort((a, b) => (Number(b.portal) - Number(a.portal)) || cmp(a, b));
  }

  // ---- Геометрия: стыковка боксов без наложений ----
  const BOX_HEAD_H = 34;
  const SNAP_DIST = 12;

  // Автосворачивание: у бокса/виджета можно переопределить (true/false), иначе — общая настройка.
  function boxHoverEnabled(b) {
    return (b && typeof b.auto_collapse === "boolean") ? b.auto_collapse : !!deskCfg.boxesHover;
  }
  function widgetHoverEnabled(w) {
    return (w && typeof w.auto_collapse === "boolean") ? w.auto_collapse : !!deskCfg.widgetsHover;
  }
  function isBoxCollapsed(b) {
    return !!b.collapsed || (boxHoverEnabled(b) && !boxHover.has(b.id));
  }
  function isWidgetCollapsed(w) {
    return widgetHoverEnabled(w) && !widgetHover.has(w.id);
  }
  // Меняет класс свёрнутости бокса и синхронно обновляет стрелку на кнопке сворачивания.
  function applyBoxCollapsedVisual(el, collapsed) {
    if (!el) return;
    el.classList.toggle("collapsed", !!collapsed);
    const btn = el.querySelector("[data-box-collapse]");
    if (btn) btn.textContent = collapsed ? "▸" : "▾";
  }
  // Во время перетаскивания, открытого модального окна/списка не сворачиваем элементы под курсором.
  function hoverInteractionHold() {
    return dragHolds > 0 || modalOpen || dlgOpen || !!ddOpenBtn;
  }

  function boxHeight(b) { return isBoxCollapsed(b) ? BOX_HEAD_H : (Number(b.h) || 300); }

  // Синхронизирует состояние «свёрнут по наведению» с реальным положением курсора
  // (после перерисовки, перетаскивания или закрытия меню/модального окна).
  function syncHoverCollapse() {
    if (!doc) return;
    document.querySelectorAll(".desk-box").forEach((el) => {
      const b = doc.boxes.find((x) => x.id === el.dataset.box);
      if (!b || !boxHoverEnabled(b)) return;
      if (el.matches(":hover")) boxHover.add(b.id); else boxHover.delete(b.id);
      applyBoxCollapsedVisual(el, isBoxCollapsed(b));
    });
    document.querySelectorAll(".desk-widget").forEach((el) => {
      const w = doc.widgets.find((x) => x.id === el.dataset.widget);
      if (!w || !widgetHoverEnabled(w)) return;
      if (el.matches(":hover")) widgetHover.add(w.id); else widgetHover.delete(w.id);
      el.classList.toggle("collapsed", isWidgetCollapsed(w));
    });
    syncBarOpenState();
  }

  function barMenuOpen() {
    const menu = $("#desk-widget-menu");
    if (menu && !menu.hidden) return true;
    if (ddOpenBtn) return true;
    if (modalOpen || dlgOpen) return true;
    return false;
  }

  function syncBarOpenState() {
    const bar = $("#desk-bar");
    if (!bar) return;
    if (!deskCfg.barCollapse) { bar.classList.remove("bar-open"); return; }
    const keep = bar.matches(":hover") || bar.contains(document.activeElement) || barMenuOpen();
    bar.classList.toggle("bar-open", keep);
  }

  function bindBarHover() {
    const bar = $("#desk-bar");
    if (!bar || bar.dataset.hoverBound) return;
    bar.dataset.hoverBound = "1";
    bar.addEventListener("mouseenter", () => { if (deskCfg.barCollapse) bar.classList.add("bar-open"); });
    bar.addEventListener("mouseleave", () => { setTimeout(syncBarOpenState, 60); });
    bar.addEventListener("focusin", () => { if (deskCfg.barCollapse) bar.classList.add("bar-open"); });
    bar.addEventListener("focusout", () => { setTimeout(syncBarOpenState, 80); });
    bar.addEventListener("click", (e) => { if (deskCfg.barCollapse && e.target === bar) bar.classList.add("bar-open"); });
  }

  function otherBoxRects(boxId) {
    const cur = activePage();
    return doc.boxes.filter((o) => o.id !== boxId && o.page === cur)
      .map((o) => ({ x: o.x, y: o.y, w: o.w, h: boxHeight(o) }));
  }

  function resolveBoxPos(boxId, nx, ny) {
    const cb = doc.boxes.find((x) => x.id === boxId);
    if (!cb) return { x: nx, y: ny };
    const w = cb.w, h = boxHeight(cb);
    const maxX = Math.max(-20, window.innerWidth - 80);
    const maxY = Math.max(0, window.innerHeight - 40);
    nx = Math.max(-20, Math.min(maxX, nx));
    ny = Math.max(0, Math.min(maxY, ny));
    const others = otherBoxRects(boxId);
    // Магнит: границы бокса стыкуются с границами других боксов и экрана.
    let bestX = null, bestXd = SNAP_DIST + 1;
    let bestY = null, bestYd = SNAP_DIST + 1;
    const triX = (v) => (v >= -20 && v <= maxX ? v : null);
    const triY = (v) => (v >= 0 && v <= maxY ? v : null);
    const tryX = (v) => { if (v == null) return; const d = Math.abs(v - nx); if (d <= SNAP_DIST && d < bestXd) { bestXd = d; bestX = v; } };
    const tryY = (v) => { if (v == null) return; const d = Math.abs(v - ny); if (d <= SNAP_DIST && d < bestYd) { bestYd = d; bestY = v; } };
    tryX(0); tryX(maxX);
    tryY(0); tryY(maxY);
    others.forEach((o) => {
      tryX(triX(o.x)); tryX(triX(o.x + o.w)); tryX(triX(o.x - w)); tryX(triX(o.x + o.w - w));
      tryY(triY(o.y)); tryY(triY(o.y + o.h)); tryY(triY(o.y - h)); tryY(triY(o.y + o.h - h));
    });
    if (bestX != null) nx = bestX;
    if (bestY != null) ny = bestY;
    // Не даём заезжать друг в друга: выталкиваем по оси наименьшего пересечения.
    for (let pass = 0; pass < 8; pass++) {
      let hit = null;
      for (const o of others) {
        if (nx < o.x + o.w && nx + w > o.x && ny < o.y + o.h && ny + h > o.y) { hit = o; break; }
      }
      if (!hit) break;
      const cands = [
        { x: hit.x - w, y: ny, d: Math.abs(nx - (hit.x - w)) },
        { x: hit.x + hit.w, y: ny, d: Math.abs(nx - (hit.x + hit.w)) },
        { x: nx, y: hit.y - h, d: Math.abs(ny - (hit.y - h)) },
        { x: nx, y: hit.y + hit.h, d: Math.abs(ny - (hit.y + hit.h)) },
      ];
      cands.sort((a, b) => a.d - b.d);
      nx = cands[0].x; ny = cands[0].y;
    }
    nx = Math.max(-20, Math.min(maxX, nx));
    ny = Math.max(0, Math.min(maxY, ny));
    return { x: Math.round(nx), y: Math.round(ny) };
  }

  function clampBoxSize(boxId, nw, nh) {
    const cb = doc.boxes.find((x) => x.id === boxId);
    if (!cb) return { w: Math.round(nw), h: Math.round(nh) };
    const others = otherBoxRects(boxId);
    let w = nw, h = nh;
    for (const o of others) {
      if (o.x + o.w <= cb.x || o.x >= cb.x + w) continue;
      if (cb.y < o.y + o.h && cb.y + h > o.y && o.x >= cb.x + 120) w = Math.min(w, o.x - cb.x - 1);
    }
    for (const o of others) {
      if (o.y + o.h <= cb.y || o.y >= cb.y + h) continue;
      if (cb.x < o.x + o.w && cb.x + w > o.x && o.y >= cb.y + 60) h = Math.min(h, o.y - cb.y - 1);
    }
    return { w: Math.max(200, Math.round(w)), h: Math.max(120, Math.round(h)) };
  }

  function freeBoxSpot(w, h) {
    const others = doc.boxes.filter((o) => o.page === activePage())
      .map((o) => ({ x: o.x, y: o.y, w: o.w, h: boxHoverEnabled(o) ? (Number(o.h) || 300) : boxHeight(o) }));
    for (let gy = 40; gy < Math.max(120, window.innerHeight - 120); gy += 40) {
      for (let gx = 24; gx < Math.max(140, window.innerWidth - w); gx += 40) {
        const clash = others.some((o) => gx < o.x + o.w && gx + w > o.x && gy < o.y + o.h && gy + h > o.y);
        if (!clash) return { x: gx, y: gy };
      }
    }
    return { x: 40, y: 60 };
  }

  function syncModalTabNames(boxId) {
    const b = doc.boxes.find((x) => x.id === boxId);
    if (!b) return;
    document.querySelectorAll("#dm-tabs-list [data-dm-tab-id]").forEach((inp) => {
      const t = b.tabs.find((x) => x.id === inp.dataset.dmTabId);
      if (t) { const v = String(inp.value || "").trim().slice(0, 40); if (v) t.name = v; }
    });
  }

  async function mergeBoxesInto(aId, bId) {
    const a = doc.boxes.find((x) => x.id === aId);
    const b = doc.boxes.find((x) => x.id === bId);
    if (!a || !b || a.id === b.id) return;
    ensureBoxTabs(a); ensureBoxTabs(b);
    const names = new Set();
    if (a.tabs.length === 1) a.tabs[0].name = String(a.name || a.tabs[0].name).trim().slice(0, 40) || a.tabs[0].name;
    a.tabs.forEach((t) => names.add(t.name.toLowerCase()));
    const map = {};
    b.tabs.forEach((t) => {
      const base = (b.tabs.length === 1 ? (b.name || t.name) : t.name).trim().slice(0, 40) || ("Вкладка " + (a.tabs.length + 1));
      let name = base, k = 2;
      while (names.has(name.toLowerCase())) { name = (base + " " + k).slice(0, 40); k++; }
      names.add(name.toLowerCase());
      const nt = { id: tabId(), name };
      map[t.id] = nt.id;
      a.tabs.push(nt);
    });
    doc.items.forEach((it) => {
      if (it.box_id === b.id) { it.box_id = a.id; it.tab = map[it.tab] || a.tabs[0].id; }
    });
    doc.boxes = doc.boxes.filter((x) => x.id !== b.id);
    unlocked.delete(b.id);
    if (modalOpen) await closeModal();
    await saveAndRender();
    toast("Боксы объединены · вкладок: " + a.tabs.length);
  }

  function itemRowHtml(it) {
    if (it.portal) {
      const open = expandedPortals.has(it.id);
      return '<div class="desk-item desk-portal" data-id="' + esc(it.id) + '">' +
        '<div class="desk-item-row">' +
          '<button class="desk-box-ico" data-portal-toggle="' + esc(it.id) + '" title="Показать содержимое" type="button">' + (open ? "▾" : "▸") + "</button>" +
          '<span class="desk-item-ico">' + iconContent(it.path, "portal") + "</span>" +
          '<span class="desk-item-name" data-portal-dir="' + esc(it.id) + '" title="' + esc(it.path) + '">' + esc(it.name) + "</span>" +
          '<button class="desk-box-ico danger" data-item-remove="' + esc(it.id) + '" title="Убрать портал из бокса" type="button">✕</button>' +
        "</div>" +
        '<div class="desk-portal-body" data-portal-body="' + esc(it.id) + '"' + (open ? "" : " hidden") + "></div>" +
      "</div>";
    }
    return '<div class="desk-item" data-id="' + esc(it.id) + '">' +
      '<span class="desk-item-ico">' + iconContent(it.path, it.kind) + "</span>" +
      '<span class="desk-item-name' + (it.missing ? " missing" : "") + '" data-open="' + esc(it.id) + '" title="' + esc(it.path) + '">' + esc(it.name) + "</span>" +
      (it.missing ? "" : '<button class="desk-box-ico danger" data-item-delete="' + esc(it.id) + '" title="Удалить файл с рабочего стола (в корзину)" type="button">🗑</button>') +
      '<button class="desk-box-ico danger" data-item-remove="' + esc(it.id) + '" title="Убрать из бокса (вернуть на рабочий стол)" type="button">✕</button>' +
    "</div>";
  }

  function renderBoxes() {
    const wrap = $("#desk-boxes");
    if (!wrap) return;
    const cur = activePage();
    const boxes = doc.boxes.filter((b) => b.page === cur);
    wrap.innerHTML = boxes.map((b) => {
      ensureBoxTabs(b);
      const locked = b.private && !unlocked.has(b.id);
      const opacity = Math.round((b.opacity == null ? 0.88 : b.opacity) * 100);
      const fontCss = { system: 'system-ui, "Segoe UI", sans-serif', segoe: '"Segoe UI", sans-serif', georgia: "Georgia, serif", consolas: "Consolas, monospace" }[b.font] || "system-ui, sans-serif";
      const tint = hexToRgba(b.color || "#1e293b", 0.22);
      const cd = isBoxCollapsed(b);
      const style = "left:" + b.x + "px;top:" + b.y + "px;width:" + b.w + "px;height:" + b.h + "px;" +
        "background:linear-gradient(180deg, " + tint + ", rgba(10, 15, 32, 0) 150px), rgba(10, 15, 32, 0.94);opacity:" + (opacity / 100) +
        ";font-family:" + fontCss + ";font-size:" + (b.font_size || 13) + "px;";
      let body = "";
      if (locked) {
        body = '<div class="desk-box-locked">🔒<div>Бокс защищён паролем</div>' +
          '<button class="desk-box-btn desk-box-unlock" data-box-unlock="' + esc(b.id) + '" type="button">Открыть</button>' +
          '<button class="desk-box-link" data-box-recover="' + esc(b.id) + '" type="button">Забыли пароль?</button></div>';
      } else {
        const items = sortedItems(b);
        body = '<div class="desk-box-body" data-box-body="' + esc(b.id) + '">' +
          (items.length ? items.map(itemRowHtml).join("") : '<div class="desk-box-empty">Перетащите сюда иконки или добавьте портал папки</div>') +
          "</div>" +
          '<div class="desk-box-foot">' +
            '<button class="desk-box-btn" data-box-addfile="' + esc(b.id) + '" type="button" title="Добавить файл с диска">＋ Файл</button>' +
            '<button class="desk-box-btn" data-box-addportal="' + esc(b.id) + '" type="button" title="Преобразовать папку в портал">＋ Портал</button>' +
            '<div class="desk-box-sort">Сорт. ' + ddHtml("sort", b.sort || "name", sortLabel(b.sort), ' data-dd-box="' + esc(b.id) + '"') + "</div>" +
          "</div>";
      }
      const tabsHtml = (!locked && b.tabs.length > 1) ? '<div class="desk-box-tabs">' +
        b.tabs.map((t) => '<button class="desk-tab' + (t.id === b.active_tab ? " active" : "") + '" data-box-tab="' + esc(t.id) + '" data-box-tab-of="' + esc(b.id) + '" title="Вкладка (двойной клик — переименовать)" type="button">' + esc(t.name) + "</button>").join("") +
        '<button class="desk-tab desk-tab-add" data-box-tab-add="' + esc(b.id) + '" title="Новая вкладка" type="button">＋</button></div>' : "";
      return '<div class="desk-box' + (cd ? " collapsed" : "") + (b.private ? " private" : "") + (locked ? " locked" : "") + '" data-box="' + esc(b.id) + '" style="' + style + '">' +
        '<div class="desk-box-head" data-box-drag="' + esc(b.id) + '">' +
          '<button class="desk-box-ico" data-box-collapse="' + esc(b.id) + '" title="Свернуть/развернуть" type="button">' + (cd ? "▸" : "▾") + "</button>" +
          '<span class="desk-box-name" data-box-rename="' + esc(b.id) + '" title="Двойной клик — переименовать">' + esc(b.name) + "</span>" +
          '<button class="desk-box-ico" data-box-settings="' + esc(b.id) + '" title="Настройки бокса" type="button">⚙</button>' +
          '<button class="desk-box-ico danger" data-box-del="' + esc(b.id) + '" title="Удалить бокс" type="button">✕</button>' +
        "</div>" + tabsHtml + body +
        '<div class="desk-box-resize" data-box-resize="' + esc(b.id) + '"></div>' +
      "</div>";
    }).join("");
    // Восстановить раскрытые порталы
    expandedPortals.forEach((id) => { const it = doc.items.find((i) => i.id === id); if (it && it.portal) loadPortal(it); });
    requestIcons(visibleItemPaths());
    // Перетаскивание и изменение размера боксов
    wrap.querySelectorAll(".desk-box").forEach((el) => {
      const id = el.dataset.box;
      const b = doc.boxes.find((x) => x.id === id);
      if (!b) return;
      const head = el.querySelector("[data-box-drag]");
      // Важно: после каждого сохранения saveQuiet заменяет doc ответом сервера,
      // поэтому объект бокса ищем в актуальном doc по id, а не держим ссылку.
      const curBox = () => doc.boxes.find((x) => x.id === id) || b;
      if (head) makeDraggable(head, (dx, dy) => {
        const cb = curBox();
        const p = resolveBoxPos(id, cb.x + dx, cb.y + dy);
        el.style.left = p.x + "px";
        el.style.top = p.y + "px";
      }, async (dx, dy) => {
        const cb = curBox();
        const p = resolveBoxPos(id, cb.x + dx, cb.y + dy);
        cb.x = p.x;
        cb.y = p.y;
        await saveQuiet();
      });
      const rh = el.querySelector("[data-box-resize]");
      if (rh) makeResizable(el, rh, 200, 2000, 120, 2000, async (nw, nh) => {
        const cb = curBox();
        const lim = clampBoxSize(id, nw, nh);
        cb.w = lim.w;
        cb.h = lim.h;
        await saveQuiet();
      }, (nw, nh) => clampBoxSize(id, nw, nh));
      // Автосворачивание: без курсора бокс показывает только заголовок, при наведении раскрывается.
      if (boxHoverEnabled(b)) {
        if (el.matches(":hover")) boxHover.add(id); else boxHover.delete(id);
        applyBoxCollapsedVisual(el, isBoxCollapsed(curBox()));
        el.addEventListener("mouseenter", () => {
          boxHover.add(id);
          applyBoxCollapsedVisual(el, isBoxCollapsed(curBox()));
        });
        el.addEventListener("mouseleave", () => {
          if (hoverInteractionHold() || el.contains(document.activeElement)) return;
          boxHover.delete(id);
          applyBoxCollapsedVisual(el, isBoxCollapsed(curBox()));
        });
      }
    });
  }

  function hexToRgba(hex, alpha) {
    const m = /^#?([0-9a-f]{6})$/i.exec(String(hex || "").trim());
    if (!m) return "rgba(30, 41, 59, " + alpha + ")";
    const n = parseInt(m[1], 16);
    return "rgba(" + ((n >> 16) & 255) + ", " + ((n >> 8) & 255) + ", " + (n & 255) + ", " + alpha + ")";
  }

  // ---- Оптимизация рабочего стола: автораскладка, автоцвет, пресеты ----
  function hex6(v) {
    const s = String(v || "").trim().toLowerCase();
    return /^#[0-9a-f]{6}$/.test(s) ? s : "";
  }

  function presetSwatchesHtml(targetSel) {
    return '<div class="dm-presets">' + COLOR_PRESETS.map(([, name, hex]) =>
      '<button class="dm-preset" type="button" data-dm-swatch="' + hex + '" data-dm-swatch-target="' + esc(targetSel) + '" title="' + esc(name) + '">' +
        '<span class="dm-preset-dot" style="background:' + hex + '"></span><span>' + esc(name) + "</span></button>"
    ).join("") + "</div>";
  }

  // Расширенная палитра (10×4) для боксов и виджетов — не только 9 готовых пресетов.
  const COLOR_PALETTE = [
    "#0f172a", "#1e293b", "#334155", "#475569", "#64748b", "#94a3b8", "#cbd5e1", "#f1f5f9", "#ffffff", "#0b1020",
    "#0f766e", "#14b8a6", "#2dd4bf", "#5eead4", "#0e7490", "#06b6d4", "#0891b2", "#22d3ee", "#67e8f9", "#a5f3fc",
    "#1e3a8a", "#1d4ed8", "#3b82f6", "#60a5fa", "#4338ca", "#6366f1", "#818cf8", "#a78bfa", "#6d28d9", "#8b5cf6",
    "#4c1d95", "#7c3aed", "#be185d", "#db2777", "#ec4899", "#f472b6", "#9f1239", "#dc2626", "#ef4444", "#f87171",
    "#7c2d12", "#c2410c", "#ea580c", "#f97316", "#fb923c", "#b45309", "#d97706", "#f59e0b", "#fbbf24", "#fde047",
    "#14532d", "#166534", "#16a34a", "#22c55e", "#4ade80", "#86efac", "#065f46", "#10b981", "#34d399", "#6ee7b7",
  ];

  function paletteHtml(targetSel) {
    return '<div class="dm-palette" role="group" aria-label="Палитра цветов">' + COLOR_PALETTE.map((hex) =>
      '<button class="dm-pal-dot" type="button" style="background:' + hex + '" data-dm-swatch="' + hex + '" data-dm-swatch-target="' + esc(targetSel) + '" title="' + hex + '" aria-label="Цвет ' + hex + '"></button>'
    ).join("") + "</div>";
  }

  function hintHtml(tip) {
    return '<span class="hint-q" data-tip="' + esc(tip) + '">?</span>';
  }

  function setOptStatus(text) {
    const el = $("#dm-opt-status");
    if (el) el.textContent = text;
  }

  // Автораскладка: полки слева направо без перекрытий; порядок — сверху вниз, затем слева направо.
  function layoutDeskCurrentPage() {
    const cur = activePage();
    const pad = 16, gap = 12;
    const maxW = Math.max(320, window.innerWidth - pad * 2);
    const entries = [];
    doc.boxes.filter((b) => b.page === cur).slice().sort((a, b) => (a.y - b.y) || (a.x - b.x))
      .forEach((b) => entries.push({ ref: b, w: Math.max(180, Number(b.w) || 320), h: boxHoverEnabled(b) ? Math.max(120, Number(b.h) || 300) : boxHeight(b) }));
    doc.widgets.filter((w) => w.page === cur).slice().sort((a, b) => (a.y - b.y) || (a.x - b.x))
      .forEach((w) => entries.push({ ref: w, w: Math.max(180, Number(w.w) || 260), h: Math.max(100, Number(w.h) || 200) }));
    let x = pad, y = pad, rowH = 0;
    for (const e of entries) {
      const w = Math.min(e.w, maxW);
      if (x > pad && x + w > pad + maxW) { x = pad; y += rowH + gap; rowH = 0; }
      e.ref.x = Math.round(x);
      e.ref.y = Math.round(y);
      x += w + gap;
      rowH = Math.max(rowH, e.h);
    }
    return entries.length;
  }

  async function optimizeDeskLayout() {
    const n = layoutDeskCurrentPage();
    if (!n) { setOptStatus("На этой странице пока нет боксов и виджетов — добавьте их и повторите."); return; }
    await saveQuiet();
    render();
    setOptStatus("Разложено без наложений: " + n + " объектов.");
    toast("Раскладка обновлена");
  }

  // Единый цвет акцента для всех боксов и виджетов текущей страницы.
  async function applyDeskTint(hex, label) {
    const color = hex6(hex);
    if (!color) return;
    const cur = activePage();
    doc.boxes.forEach((b) => { if (b.page === cur) b.color = color; });
    doc.widgets.forEach((w) => { if (w.page === cur) w.color = color; });
    await saveQuiet();
    render();
    setOptStatus("Цвет применён: " + (label || color) + " (" + color + ").");
    toast("Цвета обновлены: " + (label || color));
  }

  async function tintFromTheme() {
    try {
      const r = await invoke("cmd_get_settings");
      const s = (r && r.settings) || {};
      const color = hex6(s.accent_color) || DP_ACCENT_HEX[s.accent] || "#2dd4bf";
      await applyDeskTint(color, "тема DeskPilot");
    } catch (e) {
      setOptStatus("Не удалось прочитать тему DeskPilot: " + errText(e));
    }
  }

  async function tintFromWallpaper() {
    try {
      const hex = await invoke("cmd_desk_wallpaper_color");
      if (!hex6(hex)) { setOptStatus("Не удалось определить цвет обоев Windows."); return; }
      await applyDeskTint(hex, "обои Windows");
    } catch (e) {
      setOptStatus("Не удалось определить цвет обоев: " + errText(e));
    }
  }

  function openOptimizeModal() {
    const modal = $("#desk-modal");
    if (!modal) return;
    modalBoxId = null;
    modalWidgetId = null;
    closeDeskDropdown();
    const title = $("#desk-modal-title");
    if (title) title.textContent = "Оптимизация рабочего стола";
    const body = $("#desk-modal-body");
    if (!body) return;
    const presets = COLOR_PRESETS.map(([, name, hex]) =>
      '<button class="dm-preset" type="button" data-dm-tint="' + hex + '" data-dm-tint-name="' + esc(name) + '" title="' + esc(name) + '">' +
        '<span class="dm-preset-dot" style="background:' + hex + '"></span><span>' + esc(name) + "</span></button>"
    ).join("");
    const palette = COLOR_PALETTE.map((hex) =>
      '<button class="dm-pal-dot" type="button" style="background:' + hex + '" data-dm-tint="' + hex + '" data-dm-tint-name="' + hex + '" title="' + hex + '" aria-label="Цвет ' + hex + '"></button>'
    ).join("");
    body.innerHTML =
      '<div class="dm-row"><label>Раскладка</label>' +
        '<button class="btn btn-primary" id="dm-opt-layout" type="button">Разложить без наложений</button>' +
        '<div class="dm-note">Боксы и виджеты текущей страницы выстраиваются ровными рядами слева направо, без перекрытий.</div>' +
      "</div>" +
      '<div class="dm-row"><label>Цвета боксов и виджетов — текущая страница ' + hintHtml("Нажмите цвет из палитры или пресет — он применится ко всем боксам и виджетам текущей страницы.") + '</label>' +
        '<div class="dm-presets">' + presets + "</div>" +
        '<div class="dm-note">Палитра — 60 оттенков:</div>' +
        '<div class="dm-palette">' + palette + "</div>" +
        '<div class="dm-opt-btns">' +
          '<button class="dm-opt-btn" id="dm-opt-theme" type="button">По теме DeskPilot</button>' +
          '<button class="dm-opt-btn" id="dm-opt-wall" type="button">По обоям Windows</button>' +
        "</div>" +
        '<div class="dm-note" id="dm-opt-status"></div>' +
      "</div>" +
      '<div class="dm-actions"><button class="btn btn-primary" id="dm-opt-close" type="button">Готово</button></div>';
    modal.hidden = false;
    if (!modalOpen) { modalOpen = true; modalHolds += 1; }
    applyDeskFocus();
    const lay = $("#dm-opt-layout");
    if (lay) lay.addEventListener("click", optimizeDeskLayout);
    const th = $("#dm-opt-theme");
    if (th) th.addEventListener("click", tintFromTheme);
    const wl = $("#dm-opt-wall");
    if (wl) wl.addEventListener("click", tintFromWallpaper);
    const cl = $("#dm-opt-close");
    if (cl) cl.addEventListener("click", closeModal);
    body.querySelectorAll("[data-dm-tint]").forEach((btn) => btn.addEventListener("click", () => {
      applyDeskTint(btn.dataset.dmTint, btn.dataset.dmTintName || "");
    }));
  }

  function endDragHold() {
    dragHolds = Math.max(0, dragHolds - 1);
    applyDeskFocus();
    if (dragHolds === 0 && pendingRender) {
      pendingRender = false;
      render();
    }
    if (dragHolds === 0) setTimeout(syncHoverCollapse, 0);
  }

  function makeDraggable(handle, onMove, onEnd) {
    handle.addEventListener("mousedown", (e) => {
      if (e.button !== 0) return;
      if (e.target.closest("button, input, select, textarea, a")) return;
      e.preventDefault();
      const sx = e.clientX, sy = e.clientY;
      let ldx = 0, ldy = 0, moved = false;
      dragHolds += 1;
      applyDeskFocus();
      handle.classList.add("dragging");
      const onMoveEv = (ev) => {
        moved = true;
        ldx = ev.clientX - sx;
        ldy = ev.clientY - sy;
        onMove(ldx, ldy);
      };
      const finish = (ev) => {
        window.removeEventListener("mousemove", onMoveEv);
        window.removeEventListener("mouseup", finish);
        window.removeEventListener("blur", finish);
        handle.classList.remove("dragging");
        if (moved) {
          const hasPos = ev && typeof ev.clientX === "number";
          onEnd(hasPos ? ev.clientX - sx : ldx, hasPos ? ev.clientY - sy : ldy);
        }
        endDragHold();
      };
      window.addEventListener("mousemove", onMoveEv);
      window.addEventListener("mouseup", finish);
      window.addEventListener("blur", finish);
    });
  }

  function makeResizable(el, handle, minW, maxW, minH, maxH, onEnd, clampFn) {
    handle.addEventListener("mousedown", (e) => {
      if (e.button !== 0) return;
      e.preventDefault();
      e.stopPropagation();
      const rect = el.getBoundingClientRect();
      const sx = e.clientX, sy = e.clientY;
      const w0 = parseFloat(el.style.width) || rect.width;
      const h0 = parseFloat(el.style.height) || rect.height;
      let nw = w0, nh = h0, moved = false;
      dragHolds += 1;
      applyDeskFocus();
      handle.classList.add("dragging");
      const onMove = (ev) => {
        moved = true;
        nw = Math.max(minW, Math.min(maxW, w0 + ev.clientX - sx));
        nh = Math.max(minH, Math.min(maxH, h0 + ev.clientY - sy));
        if (clampFn) { const lim = clampFn(nw, nh); nw = lim.w; nh = lim.h; }
        el.style.width = Math.round(nw) + "px";
        el.style.height = Math.round(nh) + "px";
      };
      const finish = () => {
        window.removeEventListener("mousemove", onMove);
        window.removeEventListener("mouseup", finish);
        window.removeEventListener("blur", finish);
        handle.classList.remove("dragging");
        if (moved) onEnd(Math.round(nw), Math.round(nh));
        endDragHold();
      };
      window.addEventListener("mousemove", onMove);
      window.addEventListener("mouseup", finish);
      window.addEventListener("blur", finish);
    });
  }

  // ---- Порталы папок ----
  async function loadPortal(it) {
    const body = document.querySelector('[data-portal-body="' + it.id + '"]');
    if (!body || body.hidden) return;
    body.innerHTML = '<div class="desk-portal-empty">Загрузка…</div>';
    try {
      const entries = await invoke("cmd_desk_portal_list", { path: it.path });
      const list = Array.isArray(entries) ? entries : [];
      const tools = '<div class="desk-portal-tools"><button class="desk-box-btn" data-portal-refresh="' + esc(it.id) + '" type="button">⟳ Обновить</button><span class="desk-portal-empty">' + list.length + " элем.</span></div>";
      if (!list.length) {
        body.innerHTML = tools + '<div class="desk-portal-empty">Папка пуста</div>';
        return;
      }
      requestIcons(list.map((p) => p.path));
      body.innerHTML = tools + list.map((p) => {
        return '<div class="desk-portal-entry" data-path="' + esc(p.path) + '" data-portal-of="' + esc(it.id) + '">' +
          '<span class="desk-item-ico">' + iconContent(p.path, p.is_dir ? "dir" : kindFromExt(p.ext)) + "</span>" +
          '<span class="desk-item-name" data-pact="open" title="' + esc(p.name) + '">' + esc(p.name) + "</span>" +
          '<button class="desk-box-ico" data-pact="rename" title="Переименовать" type="button">✎</button>' +
          '<button class="desk-box-ico danger" data-pact="delete" title="Удалить в исходной папке" type="button">🗑</button>' +
        "</div>";
      }).join("");
    } catch (e) {
      body.innerHTML = '<div class="desk-portal-empty">Не удалось прочитать папку: ' + esc(errText(e)) + "</div>";
    }
  }

  // ---- События боксов ----
  function bindBoxesEvents() {
    const wrap = $("#desk-boxes");
    if (!wrap) return;
    wrap.addEventListener("click", async (e) => {
      const t = e.target;
      const tabBtn = t.closest("[data-box-tab]");
      if (tabBtn) {
        e.stopPropagation();
        const tb = doc.boxes.find((x) => x.id === tabBtn.dataset.boxTabOf);
        if (tb && tb.tabs && tb.tabs.some((x) => x.id === tabBtn.dataset.boxTab)) {
          tb.active_tab = tabBtn.dataset.boxTab;
          await saveQuiet();
          renderBoxes();
        }
        return;
      }
      const tabAdd = t.closest("[data-box-tab-add]");
      if (tabAdd) {
        e.stopPropagation();
        const tb = doc.boxes.find((x) => x.id === tabAdd.dataset.boxTabAdd);
        if (tb) {
          ensureBoxTabs(tb);
          if (tb.tabs.length >= 12) { toast("Не более 12 вкладок в боксе"); return; }
          tb.tabs.push({ id: tabId(), name: "Вкладка " + (tb.tabs.length + 1) });
          tb.active_tab = tb.tabs[tb.tabs.length - 1].id;
          await saveAndRender();
        }
        return;
      }
      const pact = t.closest("[data-pact]");
      if (pact) {
        e.stopPropagation();
        const entry = pact.closest(".desk-portal-entry");
        if (!entry) return;
        const path = entry.dataset.path;
        const it = doc.items.find((i) => i.id === entry.dataset.portalOf);
        const act = pact.dataset.pact;
        const oldName = ((entry.querySelector(".desk-item-name") || {}).textContent || "").trim();
        if (act === "open") {
          try { await invoke("cmd_activate", { path }); } catch (err) { toast(errText(err)); }
        } else if (act === "rename") {
          const nn = await ask("Новое имя для «" + oldName + "»:", oldName);
          if (nn === null) return;
          try { await invoke("cmd_desk_fs_rename", { path, newName: String(nn).trim() }); if (it) await loadPortal(it); }
          catch (err) { toast(errText(err)); }
        } else if (act === "delete") {
          if (!(await askConfirm("Удалить «" + oldName + "» из исходной папки? Файл или папка будет перемещён в корзину."))) return;
          try { await invoke("cmd_desk_fs_delete", { path }); if (it) await loadPortal(it); }
          catch (err) { toast(errText(err)); }
        }
        return;
      }
      const pToggle = t.closest("[data-portal-toggle]");
      if (pToggle) {
        const id = pToggle.dataset.portalToggle;
        const it = doc.items.find((i) => i.id === id);
        if (!it) return;
        const body = wrap.querySelector('[data-portal-body="' + id + '"]');
        if (expandedPortals.has(id)) {
          expandedPortals.delete(id);
          pToggle.textContent = "▸";
          if (body) body.hidden = true;
        } else {
          expandedPortals.add(id);
          pToggle.textContent = "▾";
          if (body) { body.hidden = false; loadPortal(it); }
        }
        return;
      }
      const pRefresh = t.closest("[data-portal-refresh]");
      if (pRefresh) { const it = doc.items.find((i) => i.id === pRefresh.dataset.portalRefresh); if (it) loadPortal(it); return; }
      const pDir = t.closest("[data-portal-dir]");
      if (pDir) {
        const it = doc.items.find((i) => i.id === pDir.dataset.portalDir);
        if (it) { try { await invoke("cmd_activate", { path: it.path }); } catch (err) { toast(errText(err)); } }
        return;
      }
      const openEl = t.closest("[data-open]");
      if (openEl) { const it = doc.items.find((i) => i.id === openEl.dataset.open); if (it) openItem(it); return; }

      const collapse = t.closest("[data-box-collapse]");
      if (collapse) {
        const b = doc.boxes.find((x) => x.id === collapse.dataset.boxCollapse);
        if (b) { b.collapsed = !b.collapsed; await saveAndRender(); }
        return;
      }
      const gear = t.closest("[data-box-settings]");
      if (gear) { openBoxSettings(gear.dataset.boxSettings); return; }
      const del = t.closest("[data-box-del]");
      if (del) {
        const b = doc.boxes.find((x) => x.id === del.dataset.boxDel);
        if (!b) return;
        if (!(await askConfirm("Удалить бокс «" + b.name + "»? Иконки останутся на рабочем столе, порталы будут убраны."))) return;
        doc.boxes = doc.boxes.filter((x) => x.id !== b.id);
        doc.items = doc.items.filter((it) => !(it.box_id === b.id && it.portal));
        doc.items.forEach((it) => { if (it.box_id === b.id) it.box_id = ""; });
        unlocked.delete(b.id);
        await saveAndRender();
        return;
      }
      const unlock = t.closest("[data-box-unlock]");
      if (unlock) {
        const boxId = unlock.dataset.boxUnlock;
        const pw = await ask("Пароль бокса:", "");
        if (pw === null) return;
        try {
          const ok = await invoke("cmd_desk_private_unlock", { boxId, password: String(pw) });
          if (ok) { unlocked.add(boxId); render(); toast("Бокс открыт"); } else toast("Неверный пароль");
        } catch (err) { toast(errText(err)); }
        return;
      }
      const rec = t.closest("[data-box-recover]");
      if (rec) {
        const boxId = rec.dataset.boxRecover;
        const code = await ask("Код восстановления (DP-XXXX-XXXX-XXXX-XXXX):", "");
        if (code === null) return;
        const np = await ask("Новый пароль (не короче 4 символов):", "");
        if (np === null) return;
        try {
          const ok = await invoke("cmd_desk_private_recover", { boxId, code: String(code).trim(), newPassword: String(np) });
          toast(ok ? "Пароль изменён — откройте бокс новым паролем" : "Код восстановления не подошёл");
        } catch (err) { toast(errText(err)); }
        return;
      }
      const delItem = t.closest("[data-item-delete]");
      if (delItem) {
        const it = doc.items.find((i) => i.id === delItem.dataset.itemDelete);
        if (!it || it.portal) return;
        if (!(await askConfirm("Удалить «" + it.name + "» с рабочего стола? Файл или папка будет перемещён в корзину."))) return;
        try {
          await invoke("cmd_desk_fs_delete", { path: it.path });
          expandedPortals.delete(it.id);
          const st = await invoke("cmd_desk_state");
          if (st) applyState(st); else await loadState();
          toast("Удалено в корзину: " + it.name);
        } catch (err) { toast(errText(err)); }
        return;
      }
      const addFile = t.closest("[data-box-addfile]");
      if (addFile) {
        try { const st = await invoke("cmd_desk_add_file", { boxId: addFile.dataset.boxAddfile }); if (st) applyState(st); }
        catch (err) { const m = errText(err); if (m.indexOf("отмен") < 0) toast(m); }
        return;
      }
      const addPortal = t.closest("[data-box-addportal]");
      if (addPortal) {
        const boxId = addPortal.dataset.boxAddportal;
        try {
          let path = await ask("Путь к папке для портала (можно вставить путь; пусто — выбрать в диалоге):", "");
          if (path === null) return;
          path = String(path).trim().replace(/^"|"$/g, "");
          if (!path) path = await invoke("cmd_safe_pick_folder");
          const st = await invoke("cmd_desk_portal_add", { boxId, path });
          if (st) { applyState(st); toast("Папка добавлена как портал"); }
        } catch (err) { const m = errText(err); if (m.indexOf("отмен") < 0) toast(m); }
        return;
      }
      const rm = t.closest("[data-item-remove]");
      if (rm) {
        const it = doc.items.find((i) => i.id === rm.dataset.itemRemove);
        if (!it) return;
        if (it.portal) {
          if (!(await askConfirm("Убрать портал «" + it.name + "» из бокса? Сама папка не удаляется."))) return;
          doc.items = doc.items.filter((i) => i.id !== it.id);
          expandedPortals.delete(it.id);
        } else {
          it.box_id = "";
        }
        await saveAndRender();
        return;
      }
    });
    wrap.addEventListener("dblclick", async (e) => {
      const tabEl = e.target.closest("[data-box-tab]");
      if (tabEl) {
        const tb = doc.boxes.find((x) => x.id === tabEl.dataset.boxTabOf);
        const tt = tb && tb.tabs && tb.tabs.find((x) => x.id === tabEl.dataset.boxTab);
        if (!tt) return;
        const name = await ask("Название вкладки:", tt.name);
        if (name === null) return;
        tt.name = String(name).trim().slice(0, 40) || tt.name;
        await saveAndRender();
        return;
      }
      const rn = e.target.closest("[data-box-rename]");
      if (!rn) return;
      const b = doc.boxes.find((x) => x.id === rn.dataset.boxRename);
      if (!b) return;
      const name = await ask("Название бокса:", b.name);
      if (name === null) return;
      b.name = String(name).trim().slice(0, 60) || b.name;
      await saveAndRender();
    });
  }

  // ---- Перетаскивание элементов между боксами и на свободный стол ----
  // В окне Tauri/WebView2 системный HTML5 drag-and-drop перехватывается окном,
  // поэтому перетаскивание сделано мышью (mousedown/mousemove/mouseup), как у боксов.
  let itemDragBlockUntil = 0;

  function dropTargetAt(x, y) {
    const el = document.elementFromPoint(x, y);
    if (!el) return null;
    if (el.closest("#desk-modal, .desk-dlg, #desk-widget-menu, .desk-toast")) return null;
    const boxEl = el.closest(".desk-box");
    if (boxEl) {
      const box = doc.boxes.find((b) => b.id === boxEl.dataset.box);
      if (!box) return null;
      if (boxEl.classList.contains("locked")) return { locked: true, boxEl, box };
      const tabEl = el.closest("[data-box-tab]");
      let tab = "";
      if (tabEl && tabEl.dataset.boxTabOf === box.id) {
        ensureBoxTabs(box);
        if (box.tabs.some((t) => t.id === tabEl.dataset.boxTab)) tab = tabEl.dataset.boxTab;
      }
      return { boxEl, box, tab };
    }
    if (el.closest("#desk-bar, #desk-widgets, .desk-widget")) return null;
    if (el.closest("#desk-surface, #desk-free") || el === document.body || el === document.documentElement) return { free: true };
    return null;
  }

  function bindItemDragHandlers() {
    const THRESH = 6;
    let cur = null;

    const clearHighlight = () => {
      document.querySelectorAll(".desk-box.drop-target").forEach((x) => x.classList.remove("drop-target"));
      document.querySelectorAll(".desk-tab.drop-tab").forEach((x) => x.classList.remove("drop-tab"));
    };

    const finish = async (ev, cancelled) => {
      const s = cur;
      if (!s) return;
      cur = null;
      window.removeEventListener("mousemove", s.onMove, true);
      window.removeEventListener("mouseup", s.onUp, true);
      window.removeEventListener("blur", s.onBlur);
      window.removeEventListener("keydown", s.onKey, true);
      if (!s.active) return;
      if (s.ghost && s.ghost.parentNode) s.ghost.parentNode.removeChild(s.ghost);
      document.body.classList.remove("item-dragging");
      if (s.srcEl) s.srcEl.classList.remove("item-drag-src");
      clearHighlight();
      itemDragBlockUntil = Date.now() + 300;
      setTimeout(() => { if (itemDragBlockUntil) itemDragBlockUntil = 0; }, 450);
      endDragHold();
      if (cancelled || !ev) return;
      const tg = s.lastTarget;
      if (!tg) return;
      const it = doc.items.find((i) => i.id === s.id);
      if (!it) return;
      if (tg.locked) { toast("Сначала откройте приватный бокс паролем"); return; }
      try {
        if (tg.free) {
          if (!it.box_id) return;
          if (it.portal) { toast("Папка-портал может находиться только в боксе"); return; }
          it.box_id = "";
          it.tab = "";
          await saveAndRender();
          toast("Возвращено на рабочий стол");
          return;
        }
        const curBox = doc.boxes.find((x) => x.id === tg.box.id);
        if (!curBox) return;
        ensureBoxTabs(curBox);
        const toTab = (tg.tab && curBox.tabs.some((t) => t.id === tg.tab)) ? tg.tab : curBox.active_tab;
        const fromBoxId = it.box_id || "";
        const samePlace = fromBoxId === curBox.id && (it.tab || curBox.tabs[0].id) === toTab && curBox.active_tab === toTab;
        if (samePlace) return;
        it.box_id = curBox.id;
        it.tab = toTab;
        curBox.active_tab = toTab;
        const tabName = ((curBox.tabs.find((t) => t.id === toTab) || {}).name) || "";
        const destBoxId = curBox.id;
        await saveAndRender();
        if (fromBoxId !== destBoxId) toast("Перенесено в «" + curBox.name + "»" + (curBox.tabs.length > 1 && tabName ? " → " + tabName : ""));
      } catch (e) { toast(errText(e)); }
    };

    document.addEventListener("mousedown", (e) => {
      if (e.button !== 0 || cur || !doc) return;
      const t = e.target;
      if (!t || !t.closest) return;
      if (t.closest("button, input, select, textarea, a, .desk-box-resize, .desk-portal-body, .desk-portal-entry, [data-pact]")) return;
      const srcEl = t.closest("#desk-boxes .desk-item") || t.closest("#desk-free .desk-icon");
      if (!srcEl) return;
      const id = srcEl.dataset.id;
      if (!id || !doc.items.some((i) => i.id === id)) return;
      e.preventDefault();
      const s = { id, srcEl, active: false, sx: e.clientX, sy: e.clientY, lastTarget: null, ghost: null };
      s.onMove = (ev) => {
        if (cur !== s) return;
        const dx = ev.clientX - s.sx, dy = ev.clientY - s.sy;
        if (!s.active) {
          if (Math.sqrt(dx * dx + dy * dy) < THRESH) return;
          s.active = true;
          dragHolds += 1;
          applyDeskFocus();
          document.body.classList.add("item-dragging");
          srcEl.classList.add("item-drag-src");
          const it = doc.items.find((i) => i.id === id);
          const ico = srcEl.querySelector(".desk-item-ico, .desk-icon-img");
          const g = document.createElement("div");
          g.className = "desk-drag-ghost";
          g.innerHTML = '<span class="desk-drag-ico">' + (ico ? ico.innerHTML : "") + '</span><span class="desk-drag-name">' + esc(it ? it.name : "") + "</span>";
          document.body.appendChild(g);
          s.ghost = g;
        }
        if (s.ghost) {
          s.ghost.style.left = (ev.clientX + 14) + "px";
          s.ghost.style.top = (ev.clientY + 10) + "px";
        }
        s.lastTarget = dropTargetAt(ev.clientX, ev.clientY);
        clearHighlight();
        if (s.lastTarget && s.lastTarget.boxEl) {
          s.lastTarget.boxEl.classList.add("drop-target");
          if (s.lastTarget.tab) {
            const tabSel = String(s.lastTarget.tab).replace(/["\\]/g, "\\$&");
            const tabEl = s.lastTarget.boxEl.querySelector('[data-box-tab="' + tabSel + '"]');
            if (tabEl) tabEl.classList.add("drop-tab");
          }
        }
        ev.preventDefault();
      };
      s.onUp = (ev) => { finish(ev, false); };
      s.onBlur = () => { finish(null, true); };
      s.onKey = (ev) => { if (ev.key === "Escape") { ev.preventDefault(); finish(null, true); } };
      cur = s;
      window.addEventListener("mousemove", s.onMove, true);
      window.addEventListener("mouseup", s.onUp, true);
      window.addEventListener("blur", s.onBlur);
      window.addEventListener("keydown", s.onKey, true);
    }, true);

    // Клик, случившийся сразу после перетаскивания, не должен открывать элемент.
    document.addEventListener("click", (e) => {
      if (Date.now() < itemDragBlockUntil) {
        itemDragBlockUntil = 0;
        e.stopPropagation();
        e.preventDefault();
      }
    }, true);
  }

  // ---- Настройки бокса (модальное окно) ----
  function openBoxSettings(boxId) {
    const b = doc.boxes.find((x) => x.id === boxId);
    if (!b) return;
    modalBoxId = boxId;
    const modal = $("#desk-modal");
    $("#desk-modal-title").textContent = "Настройки бокса: " + b.name;
    closeDeskDropdown();
    const body = $("#desk-modal-body");
    body.innerHTML =
      '<div class="dm-row"><label>Название</label><input id="dm-name" class="dm-input" maxlength="60" value="' + esc(b.name) + '" /></div>' +
      '<div class="dm-cols">' +
        '<div class="dm-row"><label>Ширина, px</label><input id="dm-w" class="dm-input" type="number" min="200" max="2000" value="' + (b.w || 320) + '" /></div>' +
        '<div class="dm-row"><label>Высота, px</label><input id="dm-h" class="dm-input" type="number" min="120" max="2000" value="' + (b.h || 300) + '" /></div>' +
      "</div>" +
      '<div class="dm-row"><label>Прозрачность: <span id="dm-op-val">' + Math.round((b.opacity == null ? 0.88 : b.opacity) * 100) + '%</span> ' + hintHtml("1% — почти полностью прозрачный бокс, 100% — непрозрачный.") + '</label>' +
        '<input id="dm-opacity" type="range" min="1" max="100" value="' + Math.round((b.opacity == null ? 0.88 : b.opacity) * 100) + '" /></div>' +
      '<div class="dm-row"><label>Сворачивание без наведения ' + hintHtml("Включено — бокс сворачивается до заголовка и раскрывается при наведении; «Как в общих настройках» — по переключателю в разделе «Рабочий стол».") + '</label>' +
        ddHtml("autocollapse", b.auto_collapse === true ? "1" : b.auto_collapse === false ? "0" : "", b.auto_collapse === true ? "Включено" : b.auto_collapse === false ? "Отключено" : "Как в общих настройках", ' data-dd-modal="1"') +
        '<div class="dm-note">Индивидуально для этого бокса; общий переключатель — в разделе «Рабочий стол → Кастомизация».</div></div>' +
      '<div class="dm-row"><label>Цвет акцента ' + hintHtml("Палитра из 60 цветов, готовые пресеты и свой цвет в системной палитре.") + '</label><input id="dm-color" type="color" value="' + esc(b.color || "#1e293b") + '" />' +
        presetSwatchesHtml("#dm-color") + paletteHtml("#dm-color") + "</div>" +
      '<div class="dm-row"><label>Шрифт</label>' + ddHtml("font", b.font || "system", fontLabel(b.font), ' data-dd-modal="1"') + "</div>" +
      '<div class="dm-row"><label>Размер шрифта, px</label><input id="dm-fsize" class="dm-input" type="number" min="10" max="28" value="' + (b.font_size || 13) + '" /></div>' +
      '<div class="dm-row"><label>Сортировка</label>' + ddHtml("sort", b.sort || "name", sortLabel(b.sort), ' data-dd-modal="1"') + "</div>" +
      '<div class="dm-row"><label>Вкладки бокса</label>' +
        '<div class="dm-tabs-list" id="dm-tabs-list">' + ensureBoxTabs(b).tabs.map((t) =>
          '<div class="dm-tab-row"><input class="dm-input" data-dm-tab-id="' + esc(t.id) + '" maxlength="40" value="' + esc(t.name) + '" />' +
          (b.tabs.length > 1 ? '<button class="btn btn-mini" data-dm-tab-del="' + esc(t.id) + '" type="button" title="Удалить вкладку">✕</button>' : "") +
          "</div>").join("") + "</div>" +
        '<button class="btn btn-mini" id="dm-tab-add" type="button">＋ Добавить вкладку</button>' +
        '<div class="dm-note">При двух и более вкладках они показываются под заголовком бокса; файлы и порталы остаются в своей вкладке.</div></div>' +
      (function () {
        const others = doc.boxes.filter((o) => o.id !== b.id && o.page === b.page && !o.private);
        if (!others.length || (b.private && !unlocked.has(b.id))) return "";
        return '<div class="dm-row"><label>Объединить с боксом</label>' +
          '<div class="dm-inline">' + ddHtml("merge", others[0].id, others[0].name, ' data-dd-box="' + esc(b.id) + '" data-dd-modal="1"') +
          '<button class="btn btn-mini" id="dm-merge-btn" type="button">Объединить</button></div>' +
          '<div class="dm-note">Выбранный бокс станет вкладкой этого бокса, а его файлы переедут сюда.</div></div>';
      })() +
      '<div class="dm-row dm-private">' + (b.private
        ? '<div class="dm-note">🔒 Бокс защищён паролем — содержимое скрыто до его ввода.</div><button class="btn btn-mini" id="dm-pw-remove" type="button">Снять пароль</button>'
        : '<label>Пароль приватного бокса</label><div class="dm-inline"><input id="dm-pw" class="dm-input" type="password" placeholder="от 4 символов" /><button class="btn btn-mini" id="dm-pw-set" type="button">Установить пароль</button></div>' +
          '<div class="dm-note">Пароль хранится только в виде Argon2id-хэша. Будет выдан код восстановления — сохраните его.</div>') +
      "</div>" +
      '<div class="dm-actions"><button class="btn btn-primary" id="dm-save" type="button">Готово</button></div>';
    modal.hidden = false;
    if (!modalOpen) { modalOpen = true; modalHolds += 1; }
    applyDeskFocus();
    const opEl = $("#dm-opacity");
    if (opEl) opEl.addEventListener("input", () => { const v = $("#dm-op-val"); if (v) v.textContent = opEl.value + "%"; });
    const saveBtn = $("#dm-save");
    if (saveBtn) saveBtn.addEventListener("click", saveBoxModal);
    const pwSet = $("#dm-pw-set");
    if (pwSet) pwSet.addEventListener("click", async () => {
      const pw = ($("#dm-pw") || {}).value || "";
      if (pw.length < 4) { toast("Пароль должен быть не короче 4 символов"); return; }
      try {
        const res = await invoke("cmd_desk_private_set", { boxId, password: pw });
        if (res && res.state) applyState(res.state);
        const code = res && res.recovery_code ? res.recovery_code : "—";
        await askAlert("Пароль установлен.\nКод восстановления: " + code + "\n\nСохраните код в надёжном месте — без него восстановить доступ нельзя.");
        openBoxSettings(boxId);
      } catch (e) { toast(errText(e)); }
    });
    const pwRemove = $("#dm-pw-remove");
    if (pwRemove) pwRemove.addEventListener("click", async () => {
      const ok = await askConfirm("Снять пароль с бокса «" + b.name + "»?");
      if (!ok) return;
      try {
        const res = await invoke("cmd_desk_private_set", { boxId, password: null });
        unlocked.delete(boxId);
        if (res && res.state) applyState(res.state);
        openBoxSettings(boxId);
      } catch (e) { toast(errText(e)); }
    });
    const tabAddBtn = $("#dm-tab-add");
    if (tabAddBtn) tabAddBtn.addEventListener("click", async () => {
      const bb = doc.boxes.find((x) => x.id === boxId);
      if (!bb) return;
      syncModalTabNames(boxId);
      ensureBoxTabs(bb);
      if (bb.tabs.length >= 12) { toast("Не более 12 вкладок в боксе"); return; }
      bb.tabs.push({ id: tabId(), name: "Вкладка " + (bb.tabs.length + 1) });
      await saveQuiet();
      openBoxSettings(boxId);
    });
    const tabList = $("#dm-tabs-list");
    if (tabList) tabList.addEventListener("click", async (e) => {
      const del = e.target.closest("[data-dm-tab-del]");
      if (!del) return;
      const bb = doc.boxes.find((x) => x.id === boxId);
      if (!bb || bb.tabs.length <= 1) return;
      syncModalTabNames(boxId);
      const delId = del.dataset.dmTabDel;
      const fallback = bb.tabs.find((t) => t.id !== delId).id;
      bb.tabs = bb.tabs.filter((t) => t.id !== delId);
      doc.items.forEach((it) => { if (it.box_id === bb.id && it.tab === delId) it.tab = fallback; });
      if (bb.active_tab === delId) bb.active_tab = fallback;
      await saveQuiet();
      openBoxSettings(boxId);
    });
    const mergeBtn = $("#dm-merge-btn");
    if (mergeBtn) mergeBtn.addEventListener("click", async () => {
      const sel = $("#desk-modal-body [data-dd-toggle='merge']");
      const otherId = sel && sel.dataset.ddValue;
      if (!otherId) return;
      closeDeskDropdown();
      syncModalTabNames(boxId);
      await mergeBoxesInto(boxId, otherId);
    });
  }

  async function saveBoxModal() {
    const b = doc.boxes.find((x) => x.id === modalBoxId);
    if (b) {
      syncModalTabNames(modalBoxId);
      b.name = String(($("#dm-name") || {}).value || "").trim().slice(0, 60) || b.name;
      b.w = Math.max(200, Math.min(2000, parseInt(($("#dm-w") || {}).value, 10) || b.w || 320));
      b.h = Math.max(120, Math.min(2000, parseInt(($("#dm-h") || {}).value, 10) || b.h || 300));
      b.opacity = Math.max(0.01, Math.min(1, (parseInt(($("#dm-opacity") || {}).value, 10) || 88) / 100));
      b.color = ($("#dm-color") || {}).value || b.color;
      const fontBtn = $("#desk-modal-body [data-dd-toggle='font']");
      const sortBtn = $("#desk-modal-body [data-dd-toggle='sort']");
      b.font = (fontBtn && fontBtn.dataset.ddValue) || "system";
      b.font_size = Math.max(10, Math.min(28, parseInt(($("#dm-fsize") || {}).value, 10) || 13));
      b.sort = (sortBtn && sortBtn.dataset.ddValue) || "name";
      const acBtn = $("#desk-modal-body [data-dd-toggle='autocollapse']");
      const acVal = acBtn ? (acBtn.dataset.ddValue || "") : "";
      b.auto_collapse = acVal === "1" ? true : acVal === "0" ? false : null;
    }
    await closeModal();
    await saveAndRender();
  }

  // ---- Настройки виджета (модальное окно) ----
  function openWidgetSettings(widgetId) {
    const w = doc.widgets.find((x) => x.id === widgetId);
    if (!w) return;
    modalWidgetId = widgetId;
    const op = Math.round(widgetOpacity(w) * 100);
    const modal = $("#desk-modal");
    $("#desk-modal-title").textContent = "Настройки виджета: " + (WIDGET_NAMES[w.kind] || w.kind);
    $("#desk-modal-body").innerHTML =
      '<div class="dm-cols">' +
        '<div class="dm-row"><label>Ширина, px</label><input id="dm-w-w" class="dm-input" type="number" min="180" max="900" value="' + (w.w || 260) + '" /></div>' +
        '<div class="dm-row"><label>Высота, px</label><input id="dm-w-h" class="dm-input" type="number" min="100" max="800" value="' + (w.h || 200) + '" /></div>' +
      "</div>" +
      '<div class="dm-row"><label>Прозрачность: <span id="dm-op-val">' + op + '%</span> ' + hintHtml("1% — почти полностью прозрачный виджет, 100% — непрозрачный. Общая прозрачность — в разделе «Рабочий стол».") + '</label>' +
        '<input id="dm-opacity" type="range" min="1" max="100" value="' + op + '" /></div>' +
      '<div class="dm-row"><label>Цвет акцента ' + hintHtml("Палитра из 60 цветов, готовые пресеты и свой цвет в системной палитре.") + '</label><input id="dm-w-color" type="color" value="' + (hex6(w.color) || "#1e293b") + '" />' +
        presetSwatchesHtml("#dm-w-color") + paletteHtml("#dm-w-color") + "</div>" +
      '<div class="dm-row"><label>Сворачивание без наведения ' + hintHtml("Включено — виджет сворачивается до заголовка и раскрывается при наведении; «Как в общих настройках» — по переключателю в разделе «Рабочий стол».") + '</label>' +
        ddHtml("autocollapse", w.auto_collapse === true ? "1" : w.auto_collapse === false ? "0" : "", w.auto_collapse === true ? "Включено" : w.auto_collapse === false ? "Отключено" : "Как в общих настройках", ' data-dd-modal="1"') +
        '<div class="dm-note">Индивидуально для этого виджета; общий переключатель — в разделе «Рабочий стол → Кастомизация».</div></div>' +
      '<div class="dm-note">Размер также меняется уголком в правом нижнем углу виджета, положение — перетаскиванием за заголовок.</div>' +
      '<div class="dm-actions"><button class="btn btn-mini" id="dm-w-remove" type="button">Убрать виджет</button>' +
        '<button class="btn btn-primary" id="dm-save" type="button">Готово</button></div>';
    modal.hidden = false;
    if (!modalOpen) { modalOpen = true; modalHolds += 1; }
    applyDeskFocus();
    const opEl = $("#dm-opacity");
    if (opEl) opEl.addEventListener("input", () => { const v = $("#dm-op-val"); if (v) v.textContent = opEl.value + "%"; });
    const saveBtn = $("#dm-save");
    if (saveBtn) saveBtn.addEventListener("click", saveWidgetModal);
    const rm = $("#dm-w-remove");
    if (rm) rm.addEventListener("click", async () => {
      const target = doc.widgets.find((x) => x.id === modalWidgetId);
      if (!target) return;
      // Сначала скрываем окно настроек, чтобы диалог подтверждения не открывался под ним.
      const keepId = target.id;
      await closeModal();
      if (!(await askConfirm("Убрать виджет «" + (WIDGET_NAMES[target.kind] || target.kind) + "» с рабочего стола?"))) return;
      doc.widgets = doc.widgets.filter((x) => x.id !== keepId);
      await saveAndRender();
    });
  }

  async function saveWidgetModal() {
    const w = doc.widgets.find((x) => x.id === modalWidgetId);
    if (w) {
      w.w = Math.max(180, Math.min(900, parseInt(($("#dm-w-w") || {}).value, 10) || w.w || 260));
      w.h = Math.max(100, Math.min(800, parseInt(($("#dm-w-h") || {}).value, 10) || w.h || 200));
      w.opacity = Math.max(0.01, Math.min(1, (parseInt(($("#dm-opacity") || {}).value, 10) || 92) / 100));
      const wc = hex6(($("#dm-w-color") || {}).value);
      if (wc) w.color = wc;
      const acBtn = $("#desk-modal-body [data-dd-toggle='autocollapse']");
      const acVal = acBtn ? (acBtn.dataset.ddValue || "") : "";
      w.auto_collapse = acVal === "1" ? true : acVal === "0" ? false : null;
    }
    await closeModal();
    await saveAndRender();
  }

  async function closeModal() {
    const modal = $("#desk-modal");
    if (modal) modal.hidden = true;
    modalBoxId = null;
    modalWidgetId = null;
    if (modalOpen) { modalOpen = false; modalHolds = Math.max(0, modalHolds - 1); }
    applyDeskFocus();
    render();
  }

  // ---- Виджеты ----
  function calHtml(w) {
    const now = new Date();
    const view = calView[w.id] || (calView[w.id] = { y: now.getFullYear(), m: now.getMonth() });
    const first = new Date(view.y, view.m, 1);
    const daysInMonth = new Date(view.y, view.m + 1, 0).getDate();
    const startDay = (first.getDay() + 6) % 7;
    const monthNames = ["Январь", "Февраль", "Март", "Апрель", "Май", "Июнь", "Июль", "Август", "Сентябрь", "Октябрь", "Ноябрь", "Декабрь"];
    let html = '<div class="cal-bar"><button class="desk-box-ico" data-cal-prev="' + esc(w.id) + '" type="button">‹</button><b>' +
      monthNames[view.m] + " " + view.y + '</b><button class="desk-box-ico" data-cal-next="' + esc(w.id) + '" type="button">›</button></div><div class="cal-grid">';
    ["Пн", "Вт", "Ср", "Чт", "Пт", "Сб", "Вс"].forEach((d) => { html += '<div class="cal-dow">' + d + "</div>"; });
    for (let i = 0; i < startDay; i++) html += '<div class="cal-day muted"></div>';
    for (let d = 1; d <= daysInMonth; d++) {
      const isToday = view.y === now.getFullYear() && view.m === now.getMonth() && d === now.getDate();
      html += '<div class="cal-day' + (isToday ? " today" : "") + '">' + d + "</div>";
    }
    return html + "</div>";
  }

  function pomoMins(data) {
    return { work: Math.max(1, Math.min(180, parseInt(data.work, 10) || 25)), brk: Math.max(1, Math.min(60, parseInt(data.brk, 10) || 5)) };
  }
  function pomoRemaining(data) {
    if (data.endsAt) return Math.max(0, Math.ceil((Number(data.endsAt) - Date.now()) / 1000));
    return Math.max(0, parseInt(data.remaining, 10) || 0);
  }
  function fmtMMSS(sec) {
    const m = Math.floor(sec / 60), s = sec % 60;
    return String(m).padStart(2, "0") + ":" + String(s).padStart(2, "0");
  }
  function pomoHtml(w) {
    const d = w.data || {};
    const mode = d.mode === "break" ? "break" : "work";
    const mins = pomoMins(d);
    return '<div class="w-pomo-mode">' +
      '<button class="w-btn' + (mode === "work" ? " active" : "") + '" data-pomo-mode="work" data-id="' + esc(w.id) + '" type="button">Работа</button>' +
      '<button class="w-btn' + (mode === "break" ? " active" : "") + '" data-pomo-mode="break" data-id="' + esc(w.id) + '" type="button">Перерыв</button></div>' +
      '<div class="w-pomo-time" data-pomo-time="' + esc(w.id) + '">' + fmtMMSS(pomoRemaining(d)) + "</div>" +
      '<div class="w-pomo-btns">' +
        '<button class="w-btn primary" data-pomo-action="start" data-id="' + esc(w.id) + '" type="button">▶ Старт</button>' +
        '<button class="w-btn" data-pomo-action="pause" data-id="' + esc(w.id) + '" type="button">⏸ Пауза</button>' +
        '<button class="w-btn" data-pomo-action="reset" data-id="' + esc(w.id) + '" type="button">↺ Сброс</button>' +
      "</div>" +
      '<div class="w-pomo-opts">Работа <input class="w-input w-num" type="number" min="1" max="180" value="' + mins.work + '" data-pomo-work="' + esc(w.id) + '" /> мин · Перерыв <input class="w-input w-num" type="number" min="1" max="60" value="' + mins.brk + '" data-pomo-brk="' + esc(w.id) + '" /> мин</div>';
  }

  function weatherHtml(w) {
    const d = w.data || {};
    const city = d.city || "Москва";
    if (d.weather && d.weather.ts) {
      const ww = d.weather;
      const hoursHtml = (ww.hours || []).length
        ? '<div class="w-hours">' + ww.hours.map((h) =>
            '<div class="w-hour"><div class="w-hour-t">' + esc(h.t) + '</div><div class="w-hour-temp">' + esc(String(h.temp)) + "°</div>" +
            '<div class="w-hour-pop">' + (h.pop ? esc(String(h.pop)) + "%" : "") + "</div></div>"
          ).join("") + "</div>"
        : "";
      const daysHtml = (ww.days || []).length
        ? '<div class="w-days">' + ww.days.map((dd) =>
            '<div class="w-day"><span class="w-day-n">' + esc(dd.label) + '</span><span class="w-day-d">' + esc(dd.desc || "") + '</span><span class="w-day-r">' + esc(String(dd.min)) + "…" + esc(String(dd.max)) + "°</span></div>"
          ).join("") + "</div>"
        : "";
      const sunHtml = (ww.sunrise && ww.sunset)
        ? '<div class="w-weather-sub">восход ' + esc(String(ww.sunrise).slice(11, 16)) + " · закат " + esc(String(ww.sunset).slice(11, 16)) + (ww.dayLen ? " · день " + esc(ww.dayLen) : "") + "</div>"
        : "";
      return '<div class="w-weather">' +
        '<div class="w-weather-top"><span class="w-weather-place">' + esc(ww.place || city) + '</span>' +
          '<button class="desk-box-ico w-refresh" data-weather-refresh="' + esc(w.id) + '" title="Обновить погоду" type="button">⟳</button></div>' +
        '<div class="w-weather-temp">' + esc(String(ww.temp)) + "°</div>" +
        '<div class="w-weather-desc">' + esc(ww.desc || "") + "</div>" +
        '<div class="w-weather-sub">' + (ww.feels != null ? "ощущается " + esc(String(ww.feels)) + "° · " : "") +
          "ветер " + esc(String(ww.wind)) + " м/с" + (ww.humidity != null ? " · влажность " + esc(String(ww.humidity)) + "%" : "") + "</div>" +
        sunHtml + hoursHtml + daysHtml + "</div>";
    }
    return '<div class="w-weather">' +
      '<div class="w-weather-row"><input class="w-input" data-weather-city="' + esc(w.id) + '" value="' + esc(city) + '" placeholder="Город" />' +
      '<button class="w-btn primary" data-weather-go="' + esc(w.id) + '" type="button">Погода</button></div>' +
      '<div class="w-weather-sub">Укажите город и нажмите «Погода» (нужен интернет)</div></div>';
  }

  function quickHtml(w) {
    return '<div class="w-quick">' +
      '<div class="w-quick-title">Скриншоты</div>' +
      '<div class="w-quick-row">' +
        '<button class="w-btn" data-shot="full" data-id="' + esc(w.id) + '" type="button">Весь экран</button>' +
        '<button class="w-btn" data-shot="window" data-id="' + esc(w.id) + '" type="button">Активное окно</button>' +
      "</div>" +
      '<div class="w-quick-row">' +
        '<button class="w-btn" data-shot="region" data-id="' + esc(w.id) + '" type="button">Область</button>' +
        '<button class="w-btn" data-shot="scroll" data-id="' + esc(w.id) + '" type="button">Скролл-снимок</button>' +
      "</div>" +
      '<div class="w-quick-title">Инструменты</div>' +
      '<div class="w-quick-row">' +
        '<button class="w-btn" data-quick="lock" type="button">🔒 Блокировка</button>' +
        '<button class="w-btn" data-quick="clip" type="button">📋 Буфер</button>' +
        '<button class="w-btn" data-quick="temp" type="button">🧹 TEMP</button>' +
      "</div>" +
      '<div class="w-quick-status" data-quick-status="' + esc(w.id) + '"></div>' +
    "</div>";
  }

  // ---- Новые виджеты: Система, Сеть, Сообщения, Плеер ----
  function sysHtml(w) {
    return '<div class="w-stat">' +
      '<div class="w-stat-head"><span>Загрузка</span><button class="desk-box-ico w-refresh" data-w-refresh="1" title="Обновить" type="button">⟳</button></div>' +
      '<div class="w-meter"><span class="w-meter-name">ЦП</span><div class="w-meter-bar"><i data-sys-cpu-bar></i></div><b data-sys-cpu>—</b></div>' +
      '<div class="w-meter"><span class="w-meter-name">ОЗУ</span><div class="w-meter-bar"><i data-sys-ram-bar></i></div><b data-sys-ram>—</b></div>' +
      "</div>";
  }

  function netHtml(w) {
    return '<div class="w-stat">' +
      '<div class="w-stat-head"><span class="w-stat-sub" data-net-iface>…</span><button class="desk-box-ico w-refresh" data-w-refresh="1" title="Обновить" type="button">⟳</button></div>' +
      '<div class="w-kv"><span>Приём</span><b data-net-rx>—</b></div>' +
      '<div class="w-kv"><span>Отдача</span><b data-net-tx>—</b></div>' +
      '<div class="w-kv"><span>Пинг</span><b data-net-ping>—</b></div>' +
      "</div>";
  }

  function msgHtml(w) {
    return '<div class="w-msgs">' +
      '<div class="w-msgs-head"><span class="w-msgs-status"><i class="w-dot"></i>на связи</span>' +
        '<button class="desk-box-ico w-refresh" data-w-refresh="1" title="Обновить" type="button">⟳</button></div>' +
      '<div class="w-msgs-list" data-msg-list><div class="w-empty">Загрузка…</div></div>' +
      "</div>";
  }

  function playerHtml(w) {
    return '<div class="w-player">' +
      '<div class="w-player-main">' +
        '<div class="w-player-art" data-pl-art>♪</div>' +
        '<div class="w-player-info">' +
          '<div class="w-player-state" data-pl-state>● НЕТ ТРЕКА</div>' +
          '<div class="w-player-title" data-pl-title>Ничего не играет</div>' +
          '<div class="w-player-artist" data-pl-artist></div>' +
          '<div class="w-player-progress"><span data-pl-pos>0:00</span>' +
            '<div class="w-player-track"><i data-pl-bar></i></div><span data-pl-dur>0:00</span></div>' +
        "</div>" +
      "</div>" +
      '<div class="w-player-controls">' +
        '<button class="w-pbtn" data-media-action="prev" title="Предыдущий трек" type="button">⏮</button>' +
        '<button class="w-pbtn primary" data-media-action="toggle" data-pl-toggle title="Играть / пауза" type="button">▶</button>' +
        '<button class="w-pbtn" data-media-action="next" title="Следующий трек" type="button">⏭</button>' +
      "</div>" +
      '<div class="w-player-vol"><span class="w-vol-ico">🔊</span>' +
        '<input type="range" min="0" max="100" step="1" value="100" data-media-vol />' +
        '<span class="w-vol-val" data-pl-vol>—</span></div>' +
      "</div>";
  }

  function fmtTime(sec) {
    const s = Math.max(0, Math.floor(Number(sec) || 0));
    const h = Math.floor(s / 3600), m = Math.floor((s % 3600) / 60), r = s % 60;
    return (h > 0 ? h + ":" + String(m).padStart(2, "0") : String(m)) + ":" + String(r).padStart(2, "0");
  }

  function fmtRate(bps) {
    const v = Number(bps) || 0;
    if (v >= 1024 * 1024) return (v / 1024 / 1024).toFixed(1) + " МБ/с";
    if (v >= 1024) return Math.round(v / 1024) + " КБ/с";
    return Math.round(v) + " Б/с";
  }

  function widgetHtml(w) {
    const d = w.data || {};
    const wc = hex6(w.color);
    const tint = wc ? hexToRgba(wc, 0.22) : "";
    const cd = isWidgetCollapsed(w);
    const style = "left:" + w.x + "px;top:" + w.y + "px;width:" + w.w + "px;height:" + w.h + "px;opacity:" + widgetOpacity(w) + ";" +
      (tint ? "background:linear-gradient(180deg, " + tint + ", rgba(10, 15, 32, 0) 150px), rgba(10, 15, 32, 0.94);" : "");
    let body = "";
    if (w.kind === "clock") body = '<div class="w-clock-time" data-clock="' + esc(w.id) + '">--:--</div><div class="w-clock-date"><i class="w-clock-dot"></i><span data-clock-date></span></div>';
    else if (w.kind === "calendar") body = calHtml(w);
    else if (w.kind === "notes") body = '<textarea class="w-notes" data-notes="' + esc(w.id) + '" placeholder="Заметки…">' + esc(d.text || "") + "</textarea>";
    else if (w.kind === "weather") body = weatherHtml(w);
    else if (w.kind === "pomodoro") body = pomoHtml(w);
    else if (w.kind === "quick") body = quickHtml(w);
    else if (w.kind === "system") body = sysHtml(w);
    else if (w.kind === "net") body = netHtml(w);
    else if (w.kind === "messages") body = msgHtml(w);
    else if (w.kind === "player") body = playerHtml(w);
    return '<div class="desk-widget' + (cd ? " collapsed" : "") + '" data-widget="' + esc(w.id) + '" style="' + style + '">' +
      '<div class="desk-w-head" data-w-drag="' + esc(w.id) + '"><span class="desk-w-title">' + esc(WIDGET_NAMES[w.kind] || "Виджет") + "</span>" +
        '<button class="desk-box-ico" data-w-settings="' + esc(w.id) + '" title="Настройки виджета" type="button">⚙</button>' +
        '<button class="desk-box-ico danger" data-w-remove="' + esc(w.id) + '" title="Убрать виджет" type="button">✕</button></div>' +
      '<div class="desk-w-body">' + body + "</div>" +
      '<div class="desk-w-resize" data-w-resize="' + esc(w.id) + '"></div>' +
    "</div>";
  }

  function renderWidgets() {
    const wrap = $("#desk-widgets");
    if (!wrap) return;
    const cur = activePage();
    const ws = doc.widgets.filter((w) => w.page === cur);
    wrap.innerHTML = ws.map(widgetHtml).join("");
    wrap.querySelectorAll(".desk-widget").forEach((el) => {
      const id = el.dataset.widget;
      const w = doc.widgets.find((x) => x.id === id);
      if (!w) return;
      const head = el.querySelector("[data-w-drag]");
      const curWidget = () => doc.widgets.find((x) => x.id === id) || w;
      if (head) makeDraggable(head, (dx, dy) => {
        const cw = curWidget();
        el.style.left = Math.max(-20, Math.min(window.innerWidth - 80, cw.x + dx)) + "px";
        el.style.top = Math.max(0, Math.min(window.innerHeight - 40, cw.y + dy)) + "px";
      }, async (dx, dy) => {
        const cw = curWidget();
        cw.x = Math.max(-20, Math.min(window.innerWidth - 80, cw.x + dx));
        cw.y = Math.max(0, Math.min(window.innerHeight - 40, cw.y + dy));
        await saveQuiet();
      });
      const rh = el.querySelector("[data-w-resize]");
      if (rh) makeResizable(el, rh, 180, 900, 100, 800, async (nw, nh) => {
        const cw = curWidget();
        cw.w = nw;
        cw.h = nh;
        await saveQuiet();
      });
      // Автосворачивание виджетов: без курсора виден только заголовок, при наведении раскрывается.
      if (widgetHoverEnabled(w)) {
        if (el.matches(":hover")) widgetHover.add(id); else widgetHover.delete(id);
        el.classList.toggle("collapsed", isWidgetCollapsed(curWidget()));
        el.addEventListener("mouseenter", () => {
          widgetHover.add(id);
          el.classList.toggle("collapsed", isWidgetCollapsed(curWidget()));
        });
        el.addEventListener("mouseleave", () => {
          if (hoverInteractionHold() || el.contains(document.activeElement)) return;
          widgetHover.delete(id);
          el.classList.toggle("collapsed", isWidgetCollapsed(curWidget()));
        });
      }
    });
    tick();
    schedulePoll();
  }

  // ---- Опрос системных виджетов: Система, Сеть, Сообщения, Плеер ----
  function activeKinds() {
    const cur = activePage();
    const set = new Set();
    (doc && doc.widgets ? doc.widgets : []).forEach((w) => { if (w.page === cur) set.add(w.kind); });
    return set;
  }

  function schedulePoll(delay) {
    clearTimeout(pollTimer);
    pollTimer = setTimeout(() => { pollWidgets(); }, delay == null ? 60 : delay);
  }

  async function pollWidgets() {
    if (!doc || pollBusy || document.hidden) return;
    const kinds = activeKinds();
    if (!kinds.has("system") && !kinds.has("net") && !kinds.has("messages") && !kinds.has("player")) return;
    pollBusy = true;
    try {
      if (kinds.has("system")) {
        try { applySystem(await invoke("cmd_widget_system")); } catch (_) {}
      }
      if (kinds.has("net")) {
        try { applyNet(await invoke("cmd_widget_net")); } catch (_) {}
      }
      if (kinds.has("messages")) {
        try { applyFeed(await invoke("cmd_desk_feed")); } catch (_) {}
      }
      if (kinds.has("player")) {
        await refreshMedia();
      }
    } finally {
      pollBusy = false;
    }
  }

  function applySystem(s) {
    if (!s) return;
    const cpu = Math.max(0, Math.min(100, Number(s.cpu) || 0));
    const ram = Math.max(0, Math.min(100, Number(s.ram_pct) || 0));
    document.querySelectorAll("[data-sys-cpu]").forEach((el) => { el.textContent = Math.round(cpu) + "%"; });
    document.querySelectorAll("[data-sys-cpu-bar]").forEach((el) => { el.style.width = cpu + "%"; });
    document.querySelectorAll("[data-sys-ram]").forEach((el) => {
      el.textContent = Math.round(ram) + "%";
      if (s.ram_total_gb) el.title = (s.ram_used_gb || 0) + " / " + s.ram_total_gb + " ГБ";
    });
    document.querySelectorAll("[data-sys-ram-bar]").forEach((el) => { el.style.width = ram + "%"; });
  }

  function applyNet(n) {
    if (!n) return;
    const online = !!n.online;
    document.querySelectorAll("[data-net-rx]").forEach((el) => { el.textContent = online ? fmtRate(n.rx_bps) : "—"; });
    document.querySelectorAll("[data-net-tx]").forEach((el) => { el.textContent = online ? fmtRate(n.tx_bps) : "—"; });
    document.querySelectorAll("[data-net-ping]").forEach((el) => {
      el.textContent = n.ping_ms != null ? n.ping_ms + " мс" : (online ? "—" : "нет сети");
    });
    document.querySelectorAll("[data-net-iface]").forEach((el) => {
      el.textContent = online ? (n.iface || "сеть") : "нет сети";
    });
  }

  function applyFeed(list) {
    const items = Array.isArray(list) ? list : [];
    const sig = items.length + "|" + (items[0] ? items[0].ts + "|" + items[0].text : "");
    if (sig === feedSig) return;
    feedSig = sig;
    document.querySelectorAll("[data-msg-list]").forEach((box) => {
      if (!items.length) {
        box.innerHTML = '<div class="w-empty">Пока нет сообщений</div>';
        return;
      }
      box.innerHTML = items.slice(0, 8).map((m) => {
        const d = new Date(Number(m.ts) || Date.now());
        const hh = String(d.getHours()).padStart(2, "0") + ":" + String(d.getMinutes()).padStart(2, "0");
        return '<div class="w-msg">' +
          '<div class="w-msg-top"><span class="w-msg-src">' + esc(String(m.source || "DeskPilot").toUpperCase()) +
          '</span><span class="w-msg-time">' + hh + "</span></div>" +
          '<div class="w-msg-text">' + esc(m.text || "") + "</div></div>";
      }).join("");
    });
  }

  async function refreshMedia() {
    try { applyMedia(await invoke("cmd_widget_media")); } catch (_) {}
  }

  function applyMedia(m) {
    if (!m) return;
    const now = Date.now();
    if (m.found) {
      const title = m.title || "";
      const artist = m.artist || "";
      const reported = Math.max(0, Number(m.position_ms) || 0);
      const dur = Math.max(0, Number(m.duration_ms) || 0);
      const sameTrack = lastMedia.found && lastMedia.title === title && lastMedia.artist === artist;
      const continuous = sameTrack && lastMedia.playing && !!m.playing;
      const reportedChanged = !continuous || reported !== lastMedia.reported;
      let pos = reported;
      if (continuous) {
        // SMTC некоторых плееров (например, Яндекс Музыка) отдаёт позицию 0 или «застывшую» —
        // тогда прогресс каждые 2 секунды откатывался бы на начало («трек играет 2 с и по новой»).
        // В таком случае экстраполируем позицию от предыдущего замера.
        const extrapolated = lastMedia.pos + Math.max(0, now - lastMedia.at);
        const stale = reported <= 0 && extrapolated > 800;
        // reportedAt — момент, когда сообщённая позиция последний раз МЕНЯЛАСЬ,
        // а не момент последнего опроса (иначе «застывшую» позицию не отличить от живой).
        const frozen = !reportedChanged && reported > 0 && now - (lastMedia.reportedAt || 0) > 2500;
        if (stale || frozen) pos = extrapolated;
      }
      if (dur > 0) pos = Math.min(pos, dur);
      lastMedia.found = true;
      lastMedia.playing = !!m.playing;
      lastMedia.title = title;
      lastMedia.artist = artist;
      lastMedia.pos = pos;
      lastMedia.dur = dur;
      lastMedia.at = now;
      lastMedia.reported = reported;
      if (reportedChanged) lastMedia.reportedAt = now;
      lastMedia.app_id = m.app_id || "";
      if (m.volume != null) lastMedia.volume = Number(m.volume);
    } else {
      lastMedia.found = false;
      lastMedia.playing = false;
      lastMedia.title = "";
      lastMedia.artist = "";
      lastMedia.pos = 0;
      lastMedia.dur = 0;
      lastMedia.at = now;
      lastMedia.reported = -1;
      lastMedia.reportedAt = now;
    }
    document.querySelectorAll("[data-pl-state]").forEach((el) => {
      el.textContent = m.found ? (m.playing ? "● ИГРАЕТ" : "● ПАУЗА") : "● НЕТ ТРЕКА";
      el.classList.toggle("playing", !!m.playing);
    });
    document.querySelectorAll("[data-pl-title]").forEach((el) => { el.textContent = m.found ? (m.title || "Без названия") : "Ничего не играет"; });
    document.querySelectorAll("[data-pl-artist]").forEach((el) => { el.textContent = m.found ? (m.artist || m.album || m.app || "") : ""; });
    document.querySelectorAll("[data-pl-art]").forEach((el) => {
      if (m.art) {
        el.style.backgroundImage = 'url("' + m.art + '")';
        el.classList.add("has-art");
        el.textContent = "";
      } else {
        el.style.backgroundImage = "";
        el.classList.remove("has-art");
        el.textContent = "♪";
      }
    });
    document.querySelectorAll("[data-pl-toggle]").forEach((el) => { el.textContent = m.playing ? "⏸" : "▶"; });
    document.querySelectorAll("[data-pl-vol]").forEach((el) => { el.textContent = m.volume != null ? Math.round(Number(m.volume) * 100) + "%" : "—"; });
    document.querySelectorAll("[data-media-vol]").forEach((el) => {
      if (m.volume != null && document.activeElement !== el && !lastMedia.volDragging) el.value = String(Math.round(Number(m.volume) * 100));
    });
    updateMediaProgress();
  }

  function updateMediaProgress() {
    let pos = lastMedia.pos;
    if (lastMedia.playing) pos += Math.max(0, Date.now() - lastMedia.at);
    if (lastMedia.dur > 0) pos = Math.min(pos, lastMedia.dur);
    const pct = lastMedia.dur > 0 ? Math.min(100, (pos / lastMedia.dur) * 100) : 0;
    document.querySelectorAll("[data-pl-bar]").forEach((el) => { el.style.width = pct + "%"; });
    document.querySelectorAll("[data-pl-pos]").forEach((el) => { el.textContent = fmtTime(pos / 1000); });
    document.querySelectorAll("[data-pl-dur]").forEach((el) => { el.textContent = fmtTime(lastMedia.dur / 1000); });
  }

  function shiftMonth(id, delta) {
    const now = new Date();
    const v = calView[id] || (calView[id] = { y: now.getFullYear(), m: now.getMonth() });
    v.m += delta;
    if (v.m < 0) { v.m = 11; v.y -= 1; }
    if (v.m > 11) { v.m = 0; v.y += 1; }
    renderWidgets();
  }

  async function setPomoMode(id, mode) {
    const w = doc.widgets.find((x) => x.id === id);
    if (!w || !w.data) return;
    w.data.mode = mode === "break" ? "break" : "work";
    const mins = pomoMins(w.data);
    w.data.endsAt = null;
    w.data.remaining = (w.data.mode === "break" ? mins.brk : mins.work) * 60;
    await saveQuiet();
    renderWidgets();
  }

  async function pomoAction(id, action) {
    const w = doc.widgets.find((x) => x.id === id);
    if (!w || !w.data) return;
    const d = w.data;
    const mins = pomoMins(d);
    if (action === "start") {
      if (d.endsAt) return;
      if (!d.remaining || d.remaining <= 0) d.remaining = (d.mode === "break" ? mins.brk : mins.work) * 60;
      d.endsAt = Date.now() + Number(d.remaining) * 1000;
    } else if (action === "pause") {
      if (d.endsAt) {
        d.remaining = Math.max(0, Math.ceil((Number(d.endsAt) - Date.now()) / 1000));
        d.endsAt = null;
      }
    } else if (action === "reset") {
      d.endsAt = null;
      d.remaining = (d.mode === "break" ? mins.brk : mins.work) * 60;
    }
    await saveQuiet();
    renderWidgets();
  }

  function weatherText(code) {
    const c = Number(code);
    if (c === 0) return "Ясно";
    if (c >= 1 && c <= 3) return "Переменная облачность";
    if (c === 45 || c === 48) return "Туман";
    if (c >= 51 && c <= 57) return "Морось";
    if (c >= 61 && c <= 67) return "Дождь";
    if (c >= 71 && c <= 77) return "Снег";
    if (c >= 80 && c <= 82) return "Ливни";
    if (c >= 85 && c <= 86) return "Снегопад";
    if (c >= 95) return "Гроза";
    return "Облачно";
  }

  async function fetchWeather(w) {
    const inp = document.querySelector('[data-weather-city="' + w.id + '"]');
    const city = String((inp && inp.value) || (w.data && w.data.city) || "Москва").trim() || "Москва";
    if (!w.data) w.data = {};
    w.data.city = city;
    try {
      const g = await fetch("https://geocoding-api.open-meteo.com/v1/search?count=1&language=ru&format=json&name=" + encodeURIComponent(city)).then((r) => r.json());
      const place = g && g.results && g.results[0];
      if (!place) { toast("Город не найден: " + city); return; }
      const url = "https://api.open-meteo.com/v1/forecast?latitude=" + place.latitude + "&longitude=" + place.longitude +
        "&current=temperature_2m,apparent_temperature,relative_humidity_2m,weather_code,wind_speed_10m" +
        "&hourly=temperature_2m,precipitation_probability,weather_code" +
        "&daily=weather_code,temperature_2m_max,temperature_2m_min,sunrise,sunset&timezone=auto&forecast_days=3";
      const f = await fetch(url).then((r) => r.json());
      const cur = (f && f.current) || {};
      const hourly = (f && f.hourly) || {};
      const daily = (f && f.daily) || {};
      const curHour = String(cur.time || "").slice(0, 13);
      let startIdx = (hourly.time || []).findIndex((t) => String(t).slice(0, 13) === curHour);
      if (startIdx < 0) startIdx = 0;
      const hours = [];
      for (let i = startIdx; i < Math.min((hourly.time || []).length, startIdx + 6); i++) {
        const pop = hourly.precipitation_probability ? hourly.precipitation_probability[i] : null;
        hours.push({
          t: String(hourly.time[i]).slice(11, 16),
          temp: Math.round(Number(hourly.temperature_2m[i])),
          pop: pop != null ? Math.round(Number(pop)) : null,
        });
      }
      const days = [];
      const labels = ["Сегодня", "Завтра", ""];
      for (let i = 0; i < Math.min(3, (daily.time || []).length); i++) {
        let label = labels[i];
        if (!label) {
          const dt = new Date(String(daily.time[i]) + "T12:00:00");
          label = dt.toLocaleDateString("ru-RU", { weekday: "short" });
        }
        days.push({
          label,
          desc: weatherText(daily.weather_code ? daily.weather_code[i] : null),
          min: Math.round(Number(daily.temperature_2m_min[i])),
          max: Math.round(Number(daily.temperature_2m_max[i])),
        });
      }
      const sr = daily.sunrise && daily.sunrise[0] ? String(daily.sunrise[0]) : "";
      const ss = daily.sunset && daily.sunset[0] ? String(daily.sunset[0]) : "";
      let dayLen = "";
      if (sr && ss) {
        const d1 = new Date(sr), d2 = new Date(ss);
        const mins = Math.max(0, Math.round((d2.getTime() - d1.getTime()) / 60000));
        dayLen = Math.floor(mins / 60) + " ч " + String(mins % 60).padStart(2, "0") + " мин";
      }
      w.data.weather = {
        temp: Math.round(Number(cur.temperature_2m)),
        feels: cur.apparent_temperature != null ? Math.round(Number(cur.apparent_temperature)) : null,
        humidity: cur.relative_humidity_2m != null ? Math.round(Number(cur.relative_humidity_2m)) : null,
        wind: Math.round(Number(cur.wind_speed_10m)),
        desc: weatherText(cur.weather_code),
        place: place.name || city,
        sunrise: sr,
        sunset: ss,
        dayLen: dayLen,
        hours: hours,
        days: days,
        ts: Date.now(),
      };
      await saveQuiet();
      renderWidgets();
    } catch (e) {
      toast("Не удалось получить погоду (нет связи с сервером)");
    }
  }

  function beep() {
    try {
      const AC = window.AudioContext || window.webkitAudioContext;
      if (!AC) return;
      const ctx = new AC();
      const o = ctx.createOscillator();
      const g = ctx.createGain();
      o.frequency.value = 880;
      g.gain.value = 0.07;
      o.connect(g).connect(ctx.destination);
      o.start();
      o.stop(ctx.currentTime + 0.25);
    } catch (_) {}
  }

  function tick() {
    const now = new Date();
    const time = now.toLocaleTimeString("ru-RU", { hour: "2-digit", minute: "2-digit" });
    const date = now.toLocaleDateString("ru-RU", { weekday: "long", day: "numeric", month: "long" });
    document.querySelectorAll("[data-clock]").forEach((el) => {
      el.textContent = time;
      const parent = el.parentElement;
      const dEl = parent ? parent.querySelector("[data-clock-date]") : null;
      if (dEl) dEl.textContent = date;
    });
    updateMediaProgress();
    if (!doc) return;
    document.querySelectorAll("[data-pomo-time]").forEach((el) => {
      const id = el.dataset.pomoTime;
      const w = doc.widgets.find((x) => x.id === id);
      if (!w || !w.data) return;
      const rem = pomoRemaining(w.data);
      el.textContent = fmtMMSS(rem);
      if (w.data.endsAt && rem <= 0) {
        const finished = w.data.mode === "break" ? "work" : "break";
        const mins = pomoMins(w.data);
        w.data.mode = finished;
        w.data.remaining = (finished === "work" ? mins.work : mins.brk) * 60;
        w.data.endsAt = null;
        saveQuiet();
        renderWidgets();
        toast(finished === "work" ? "Pomodoro: перерыв закончен — пора работать" : "Pomodoro: время вышло — сделайте перерыв");
        beep();
      }
    });
  }

  async function runShot(kind, widgetId) {
    const statusEl = document.querySelector('[data-quick-status="' + widgetId + '"]');
    const setSt = (t) => { if (statusEl) statusEl.textContent = t; };
    try {
      if (kind === "full") { setSt("Снимаю экран…"); await invoke("cmd_shot_full", { copy: true }); }
      else if (kind === "window") { setSt("Снимаю активное окно…"); await invoke("cmd_shot_window", { copy: true }); }
      else if (kind === "region") { setSt("Выберите область на экране…"); await invoke("cmd_shot_region_start"); }
      else if (kind === "scroll") { setSt("Прокручиваю окно и склеиваю кадры…"); await invoke("cmd_shot_scroll", { copy: true }); }
    } catch (e) {
      setSt("Ошибка: " + errText(e));
      toast(errText(e));
    }
  }

  async function quickAction(action) {
    try {
      if (action === "lock") await invoke("cmd_power_now", { action: "lock" });
      else if (action === "clip") await invoke("mini_open_tab", { tab: "clipboard" });
      else if (action === "temp") {
        const r = await invoke("cmd_clean_temp");
        toast((r && r.message) || "Очистка выполнена");
      }
    } catch (e) { toast(errText(e)); }
  }

  async function addWidget(kind) {
    const size = WIDGET_SIZES[kind] || [260, 200];
    const n = doc.widgets.length;
    const widget = {
      id: "w" + Date.now(), kind, page: activePage(),
      x: 80 + (n % 6) * 28, y: 80 + (n % 6) * 24, w: size[0], h: size[1], opacity: 0.92, color: "", data: {},
    };
    if (kind === "pomodoro") widget.data = { mode: "work", remaining: 25 * 60, endsAt: null, work: 25, brk: 5 };
    if (kind === "notes") widget.data = { text: "" };
    if (kind === "weather") widget.data = { city: "Москва" };
    doc.widgets.push(widget);
    await saveAndRender();
  }

  function toggleWidgetMenu(anchor) {
    const menu = $("#desk-widget-menu");
    if (!menu) return;
    if (!menu.hidden) { menu.hidden = true; setTimeout(syncBarOpenState, 0); return; }
    closeDeskDropdown();
    const kinds = Object.keys(WIDGET_NAMES);
    menu.innerHTML = kinds.map((k) => '<button type="button" data-w-add="' + k + '">' + WIDGET_NAMES[k] + "</button>").join("");
    menu.style.left = "0px";
    menu.style.top = "0px";
    menu.style.maxHeight = "none";
    menu.hidden = false;
    positionFloating(menu, anchor.getBoundingClientRect(), { gap: 6, margin: 8, preferAbove: true, minH: 140 });
    menu.querySelectorAll("[data-w-add]").forEach((btn) => btn.addEventListener("click", async (e) => {
      e.stopPropagation();
      menu.hidden = true;
      setTimeout(syncBarOpenState, 0);
      await addWidget(btn.dataset.wAdd);
    }));
  }

  function bindWidgetsEvents() {
    const wrap = $("#desk-widgets");
    if (!wrap) return;
    wrap.addEventListener("click", async (e) => {
      const t = e.target;
      const calPrev = t.closest("[data-cal-prev]");
      if (calPrev) { shiftMonth(calPrev.dataset.calPrev, -1); return; }
      const calNext = t.closest("[data-cal-next]");
      if (calNext) { shiftMonth(calNext.dataset.calNext, 1); return; }
      const pm = t.closest("[data-pomo-mode]");
      if (pm) { await setPomoMode(pm.dataset.id, pm.dataset.pomoMode); return; }
      const pa = t.closest("[data-pomo-action]");
      if (pa) { await pomoAction(pa.dataset.id, pa.dataset.pomoAction); return; }
      const shot = t.closest("[data-shot]");
      if (shot) { await runShot(shot.dataset.shot, shot.dataset.id); return; }
      const qk = t.closest("[data-quick]");
      if (qk) { await quickAction(qk.dataset.quick); return; }
      const wg = t.closest("[data-weather-go]");
      if (wg) { const w = doc.widgets.find((x) => x.id === wg.dataset.weatherGo); if (w) fetchWeather(w); return; }
      const wr = t.closest("[data-weather-refresh]");
      if (wr) { const w = doc.widgets.find((x) => x.id === wr.dataset.weatherRefresh); if (w) fetchWeather(w); return; }
      const rem = t.closest("[data-w-remove]");
      if (rem) {
        const w = doc.widgets.find((x) => x.id === rem.dataset.wRemove);
        if (!w) return;
        if (!(await askConfirm("Убрать виджет «" + (WIDGET_NAMES[w.kind] || w.kind) + "» с рабочего стола?"))) return;
        doc.widgets = doc.widgets.filter((x) => x.id !== w.id);
        await saveAndRender();
        return;
      }
      const wset = t.closest("[data-w-settings]");
      if (wset) { openWidgetSettings(wset.dataset.wSettings); return; }
      const wrf = t.closest("[data-w-refresh]");
      if (wrf) { e.stopPropagation(); pollWidgets(); return; }
      const ma = t.closest("[data-media-action]");
      if (ma) {
        e.stopPropagation();
        try { await invoke("cmd_widget_media_action", { action: ma.dataset.mediaAction }); } catch (_) {}
        setTimeout(() => { refreshMedia(); }, 300);
        return;
      }
    });
    wrap.addEventListener("change", async (e) => {
      const tw = e.target.closest("[data-pomo-work]");
      if (tw) {
        const w = doc.widgets.find((x) => x.id === tw.dataset.pomoWork);
        if (w) {
          w.data.work = Math.max(1, Math.min(180, parseInt(tw.value, 10) || 25));
          if (!w.data.endsAt && w.data.mode !== "break") w.data.remaining = w.data.work * 60;
          await saveQuiet();
          renderWidgets();
        }
        return;
      }
      const tb = e.target.closest("[data-pomo-brk]");
      if (tb) {
        const w = doc.widgets.find((x) => x.id === tb.dataset.pomoBrk);
        if (w) {
          w.data.brk = Math.max(1, Math.min(60, parseInt(tb.value, 10) || 5));
          if (!w.data.endsAt && w.data.mode === "break") w.data.remaining = w.data.brk * 60;
          await saveQuiet();
          renderWidgets();
        }
      }
    });
    wrap.addEventListener("input", (e) => {
      const volEl = e.target.closest("[data-media-vol]");
      if (volEl) {
        const v = Math.max(0, Math.min(100, parseInt(volEl.value, 10) || 0));
        lastMedia.volDragging = true;
        const wrapEl = volEl.closest(".w-player-vol");
        const lbl = wrapEl ? wrapEl.querySelector("[data-pl-vol]") : null;
        if (lbl) lbl.textContent = v + "%";
        clearTimeout(volTimer);
        volTimer = setTimeout(async () => {
          try {
            const r = await invoke("cmd_widget_media_volume", { appId: lastMedia.app_id || null, volume: v / 100, delta: null });
            if (r && r.volume != null) {
              lastMedia.volume = Number(r.volume);
              document.querySelectorAll("[data-pl-vol]").forEach((el) => { el.textContent = Math.round(lastMedia.volume * 100) + "%"; });
            }
          } catch (_) {}
          lastMedia.volDragging = false;
        }, 140);
        return;
      }
      const nt = e.target.closest("[data-notes]");
      if (!nt) return;
      const w = doc.widgets.find((x) => x.id === nt.dataset.notes);
      if (!w) return;
      if (!w.data) w.data = {};
      w.data.text = nt.value;
      clearTimeout(notesSaveTimer);
      notesSaveTimer = setTimeout(() => { saveQuiet(); }, 600);
    });
  }

  function render() {
    if (!doc) return;
    if (dragHolds > 0) { pendingRender = true; return; }
    closeDeskDropdown();
    document.body.classList.toggle("desk-hidden-mode", hiddenAll);
    renderBar();
    renderFree();
    renderBoxes();
    renderWidgets();
  }

  function initEvents() {
    bindBoxesEvents();
    bindItemDragHandlers();
    bindWidgetsEvents();
    const surface = $("#desk-surface");
    if (surface) {
      surface.addEventListener("dblclick", () => { hiddenAll = !hiddenAll; render(); });
    }
    const closeBtn = $("#desk-modal-close");
    if (closeBtn) closeBtn.addEventListener("click", closeModal);
    const modal = $("#desk-modal");
    if (modal) modal.addEventListener("mousedown", (e) => { if (e.target === modal) closeModal(); });
    document.addEventListener("keydown", async (e) => {
      if (e.key === "Escape") {
        if (ddOpenBtn) { closeDeskDropdown(); return; }
        const menu = $("#desk-widget-menu");
        if (menu && !menu.hidden) { menu.hidden = true; return; }
        if (modal && !modal.hidden) { closeModal(); return; }
      }
    });
    document.addEventListener("mousedown", (e) => {
      const menu = $("#desk-widget-menu");
      if (menu && !menu.hidden && !e.target.closest("#desk-widget-menu") && !e.target.closest("#desk-widget-add")) {
        menu.hidden = true;
        setTimeout(syncBarOpenState, 0);
      }
    });
    // Выпадающие списки: открытие по клику на кнопку, выбор пункта, закрытие по клику вне меню.
    document.addEventListener("click", (e) => {
      const t = e.target;
      if (!t || !t.closest) return;
      if (t.closest("#desk-dd-menu")) {
        const opt = t.closest("[data-dd-opt]");
        if (opt) { e.preventDefault(); pickDeskDropdown(opt); }
        return;
      }
      const toggle = t.closest("[data-dd-toggle]");
      if (toggle) { e.preventDefault(); openDeskDropdown(toggle); return; }
      if (ddOpenBtn) closeDeskDropdown();
    });
    // Пресеты в настройках бокса/виджета подставляют цвет в нужный color-input.
    document.addEventListener("click", (e) => {
      const t = e.target;
      const sw = t && t.closest ? t.closest("[data-dm-swatch]") : null;
      if (!sw) return;
      const sel = sw.dataset.dmSwatchTarget || "";
      const target = sel ? document.querySelector(sel) : null;
      const color = hex6(sw.dataset.dmSwatch);
      if (target && color) target.value = color;
    });
    window.addEventListener("resize", () => {
      closeDeskDropdown();
      const wm = $("#desk-widget-menu");
      if (wm) wm.hidden = true;
    });
    document.addEventListener("scroll", (e) => {
      if (e.target && e.target.id === "desk-dd-menu") return;
      if (ddOpenBtn) closeDeskDropdown();
    }, true);
    // Окно рабочего стола неактивно (лежит под окнами), поэтому при фокусе в поле ввода
    // временно активируем его, а после выхода из поля возвращаем вниз. Счётчик удержаний
    // не даёт фокусу поля «уронить» окно посреди перетаскивания.
    document.addEventListener("focusin", (e) => {
      const t = e.target;
      if (t && t.closest && t.closest("input, textarea, select")) {
        inputFocused = true;
        applyDeskFocus();
      }
    });
    document.addEventListener("focusout", () => {
      setTimeout(() => {
        const a = document.activeElement;
        if (!a || !a.closest || !a.closest("input, textarea, select")) {
          inputFocused = false;
          applyDeskFocus();
        }
      }, 60);
    });
    if (T.event && T.event.listen) {
      T.event.listen("shot-result", (ev) => {
        const p = ev && ev.payload ? ev.payload : {};
        const text = (p.message || "") + (p.path ? " — " + p.path : "");
        if (text) document.querySelectorAll("[data-quick-status]").forEach((el) => { el.textContent = text; });
        if (text) toast(text);
      });
      T.event.listen("desk-refresh", () => { loadState(); });
      // Настройки кастомизации сохранили в основном окне — применяем сразу на рабочем столе.
      T.event.listen("settings-updated", (ev) => { applyDeskSettings(ev && ev.payload); });
    }
    setInterval(() => { if (!document.hidden) tick(); }, 500);
    setInterval(() => { pollWidgets(); }, 2000);
    document.addEventListener("visibilitychange", () => {
      if (!document.hidden) { tick(); if (doc && doc.widgets && doc.widgets.length) pollWidgets(); }
    });
  }

  initEvents();
  (async () => {
    await loadDeskSettings();
    await loadState();
  })();
})();
