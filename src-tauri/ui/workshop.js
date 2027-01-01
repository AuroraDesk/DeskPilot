(function () {
  "use strict";

  function invoke(cmd, args) {
    const T = window.__TAURI__;
    if (T && T.core && T.core.invoke) return T.core.invoke(cmd, args || {});
    if (window.__TAURI_INTERNALS__ && window.__TAURI_INTERNALS__.invoke) return window.__TAURI_INTERNALS__.invoke(cmd, args || {});
    return Promise.reject(new Error("Tauri API недоступен"));
  }
  const $ = (sel) => document.querySelector(sel);
  const esc = (value) => String(value == null ? "" : value).replace(/[&<>"']/g, (ch) => ({
    "&": "&amp;", "<": "&lt;", ">": "&gt;", '"': "&quot;", "'": "&#39;",
  }[ch]));
  function errMsg(error) {
    if (!error) return "неизвестная ошибка";
    if (typeof error === "string") return error;
    return error.message || String(error);
  }
  function utf8ToBase64(text) {
    const bytes = new TextEncoder().encode(String(text));
    let bin = "";
    const chunk = 0x8000;
    for (let i = 0; i < bytes.length; i += chunk) {
      bin += String.fromCharCode.apply(null, bytes.subarray(i, i + chunk));
    }
    return btoa(bin);
  }

  const THEME_KEYS = [
    "theme", "accent", "accent_color", "accent_color2", "text_color", "bg_color", "bg_color2",
    "bg_gradient", "bg_angle", "glow_color", "glow_strength", "cursor", "cursor_color", "cursor_size",
    "density", "panel_opacity", "panel_position", "auto_theme", "auto_theme_day", "auto_theme_night",
    "animations", "backdrop", "zoom", "use_windows_accent", "search_autohide",
  ];
  const KIND_LABEL = { theme: "Тема", macros: "Макросы", wallpaper: "Обои" };
  const CAT_LABEL = { other: "Другое", work: "Работа", study: "Учёба", games: "Игры", creative: "Творчество", utilities: "Утилиты" };

  const state = { loaded: false, loading: false, pending: false, items: [], q: "", sort: "new", kind: "" };
  const els = {
    status: $("#ws-status"),
    search: $("#ws-search"),
    kind: $("#ws-kind"),
    sort: $("#ws-sort"),
    refresh: $("#ws-refresh"),
    openSite: $("#ws-open-site"),
    url: $("#ws-url"),
    urlSave: $("#ws-url-save"),
    list: $("#ws-list"),
    empty: $("#ws-empty"),
    pubKind: $("#ws-pub-kind"),
    pubChip: $("#ws-pub-chip"),
    pubHint: $("#ws-pub-hint"),
    pubTitle: $("#ws-pub-title"),
    pubAuthor: $("#ws-pub-author"),
    pubTags: $("#ws-pub-tags"),
    pubCategory: $("#ws-pub-category"),
    pubDesc: $("#ws-pub-desc"),
    pubLicense: $("#ws-pub-license"),
    pubLicenseLabel: $("#ws-pub-license-label"),
    pubSubmit: $("#ws-pub-submit"),
    pubStatus: $("#ws-pub-status"),
  };
  let searchTimer = 0;

  function publishKind() {
    return (els.pubKind && els.pubKind.value) || "theme";
  }

  function updatePublishKindUi() {
    const kind = publishKind();
    const isMacros = kind === "macros";
    if (els.pubChip) els.pubChip.textContent = isMacros ? "Макросы" : "Тема";
    if (els.pubSubmit) els.pubSubmit.textContent = isMacros ? "Опубликовать набор макросов" : "Опубликовать тему";
    if (els.pubHint) {
      els.pubHint.textContent = isMacros
        ? "Все сохранённые макросы DeskPilot будут упакованы в JSON-пакет deskpilot.package/1 (kind: macros) и отправлены на модерацию в Мастерскую."
        : "Текущая тема оформления DeskPilot (тёмная/светлая, акценты, цвета фона, свечение, плотность) будет упакована в JSON-пакет deskpilot.package/1 и отправлена на модерацию в Мастерскую.";
    }
    if (els.pubTitle) els.pubTitle.placeholder = isMacros ? "Название набора макросов" : "Название темы";
    if (els.pubDesc) els.pubDesc.placeholder = isMacros ? "Что делают макросы и как их использовать" : "Описание темы";
    if (els.pubLicenseLabel) {
      els.pubLicenseLabel.textContent = isMacros
        ? "Подтверждаю, что это мои макросы (или у меня есть право их публиковать), и согласен с правилами мастерской."
        : "Подтверждаю, что это моя тема (или у меня есть право её публиковать), и согласен с правилами мастерской.";
    }
  }

  function setStatus(text) {
    if (els.status) els.status.textContent = text || "";
  }

  function render() {
    if (!els.list) return;
    const items = state.items || [];
    els.empty.hidden = items.length > 0;
    if (!items.length) {
      els.list.innerHTML = "";
      els.empty.textContent = state.loading ? "Загружаем работы мастерской…" : (state.error ? state.error : "Работ пока нет или ничего не найдено.");
      return;
    }
    els.list.innerHTML = items.map((item) => {
      const kind = KIND_LABEL[item.kind] || item.kind_label || item.kind || "";
      const desc = item.description ? esc(String(item.description).slice(0, 300)) : "Без описания";
      const catRaw = item.category ? String(item.category) : "";
      const cat = catRaw ? `<span class="ws-tag">${esc(CAT_LABEL[catRaw] || catRaw)}</span>` : "";
      const tags = cat + (Array.isArray(item.tags) ? item.tags : []).slice(0, 4).map((t) => `<span class="ws-tag">#${esc(t)}</span>`).join("");
      const ratingAvg = Number(item.rating_avg) || 0;
      const ratingCount = Number(item.rating_count) || 0;
      const ratingText = ratingCount ? `${ratingAvg.toFixed(1)} (${ratingCount})` : "—";
      return `<article class="ws-card" data-id="${esc(item.id)}">
        <div class="ws-cover"><div class="ws-cover-text"><span>${esc(item.app_label || "DeskPilot")}</span><b>${esc(String(item.title || "").slice(0, 26))}</b></div><span class="ws-kind">${esc(kind)}</span></div>
        <div class="ws-card-body">
          <h3 class="ws-card-title">${esc(item.title || "")}</h3>
          <div class="ws-meta"><span>${esc(item.author || "")}</span><span title="Рейтинг">★ ${esc(ratingText)} · ↓ ${esc(item.downloads || 0)} · ♥ ${esc(item.likes || 0)}</span></div>
          <p class="ws-desc">${desc}</p>
          ${tags ? `<div class="ws-tags">${tags}</div>` : ""}
          <div class="row ws-card-actions">
            <button type="button" class="btn btn-primary btn-mini" data-ws-install="${esc(item.id)}">Установить</button>
            <button type="button" class="btn btn-mini${item.liked ? " ws-liked" : ""}" data-ws-like="${esc(item.id)}">♥ ${esc(item.likes || 0)}</button>
          </div>
        </div>
      </article>`;
    }).join("");
  }

  async function load() {
    if (state.loading) { state.pending = true; return; }
    state.loading = true;
    state.error = "";
    setStatus("Загружаем мастерскую…");
    render();
    try {
      const res = await invoke("cmd_workshop_list", {
        app: "deskpilot",
        kind: state.kind || null,
        sort: state.sort,
        q: state.q || null,
        limit: 30,
        offset: 0,
      });
      state.items = res && Array.isArray(res.items) ? res.items : [];
      state.loaded = true;
      setStatus(state.items.length ? "Найдено работ: " + (Number(res.total) || state.items.length) : "Работ пока нет");
    } catch (error) {
      state.error = "Не удалось загрузить мастерскую: " + errMsg(error);
      state.items = [];
      state.loaded = true;
      setStatus("Ошибка загрузки");
    } finally {
      state.loading = false;
      render();
      if (state.pending) { state.pending = false; state.loaded = false; load(); }
    }
  }

  function ensureLoaded() {
    if (!state.loaded && !state.loading) load();
    else render();
  }

  async function install(id, btn) {
    if (!id) return;
    if (btn) { btn.disabled = true; btn.textContent = "Устанавливаем…"; }
    setStatus("Скачиваем пакет…");
    try {
      const res = await invoke("cmd_workshop_download", { id });
      const pkg = (res && res.package) || {};
      if (pkg.kind === "theme") {
        const cur = await invoke("cmd_get_settings");
        const settings = Object.assign({}, (cur && cur.settings) || window.__settings || {});
        const theme = pkg.theme || {};
        for (const key of THEME_KEYS) {
          if (theme[key] !== undefined) settings[key] = theme[key];
        }
        const saved = await invoke("cmd_save_settings", { settings });
        if (!saved || !saved.ok) throw new Error((saved && saved.error) || "не удалось сохранить настройки");
        window.__settings = settings;
        setStatus("Тема установлена. Применяем оформление…");
        setTimeout(() => location.reload(), 650);
      } else if (pkg.kind === "macros") {
        const list = Array.isArray(pkg.macros) ? pkg.macros : [];
        if (!list.length) throw new Error("в пакете нет макросов");
        await invoke("cmd_macro_import_json", { json: JSON.stringify(list) });
        setStatus("Установлено макросов: " + list.length + ". Обновляем библиотеку…");
        setTimeout(() => location.reload(), 650);
      } else {
        throw new Error("неизвестный тип пакета");
      }
    } catch (error) {
      setStatus("Ошибка установки: " + errMsg(error));
      if (btn) { btn.disabled = false; btn.textContent = "Установить"; }
    }
  }

  async function like(id) {
    try {
      const res = await invoke("cmd_workshop_like", { id });
      const item = (state.items || []).find((i) => i.id === id);
      if (item && res) {
        item.likes = Number(res.likes) || 0;
        item.liked = !!res.liked;
      }
      render();
    } catch (error) {
      setStatus("Ошибка лайка: " + errMsg(error));
    }
  }

  async function buildMacroPackage() {
    const list = await invoke("cmd_macro_list");
    const macros = Array.isArray(list) ? list : [];
    if (!macros.length) throw new Error("В библиотеке нет сохранённых макросов для публикации.");
    const out = [];
    for (const summary of macros.slice(0, 100)) {
      const json = await invoke("cmd_macro_export_json", { id: summary.id });
      if (typeof json !== "string") continue;
      const obj = JSON.parse(json);
      if (obj && Array.isArray(obj.events)) out.push(obj);
    }
    if (!out.length) throw new Error("Не удалось подготовить макросы к публикации.");
    return out;
  }

  async function publishWork() {
    const kind = publishKind();
    const isMacros = kind === "macros";
    const title = els.pubTitle ? els.pubTitle.value.trim() : "";
    const author = els.pubAuthor ? els.pubAuthor.value.trim() : "";
    const desc = els.pubDesc ? els.pubDesc.value.trim() : "";
    const tags = els.pubTags ? els.pubTags.value.split(",").map((x) => x.trim()).filter(Boolean) : [];
    const fail = (msg) => { if (els.pubStatus) els.pubStatus.textContent = msg; };
    if (title.length < 3) return fail(isMacros ? "Укажите название набора макросов (не короче 3 символов)." : "Укажите название темы (не короче 3 символов).");
    if (author.length < 2) return fail("Укажите автора.");
    if (!els.pubLicense || !els.pubLicense.checked) return fail("Подтвердите авторство и согласие с правилами.");
    if (els.pubSubmit) els.pubSubmit.disabled = true;
    fail("Отправляем…");
    try {
      let pkg;
      if (isMacros) {
        const macros = await buildMacroPackage();
        pkg = { format: "deskpilot.package/1", kind: "macros", name: title, version: "1.0.0", macros };
      } else {
        const cur = await invoke("cmd_get_settings");
        const settings = (cur && cur.settings) || window.__settings || {};
        const theme = {};
        for (const key of THEME_KEYS) {
          if (settings[key] !== undefined) theme[key] = settings[key];
        }
        pkg = { format: "deskpilot.package/1", kind: "theme", name: title, version: "1.0.0", theme };
      }
      const raw = JSON.stringify(pkg);
      if (isMacros && raw.length > 2 * 1024 * 1024) throw new Error("Набор макросов больше 2 МБ");
      const b64 = utf8ToBase64(raw);
      const safe = title.toLowerCase().replace(/[^a-z0-9а-яё_-]+/gi, "-").replace(/^-+|-+$/g, "").slice(0, 50)
        || (isMacros ? "deskpilot-macros" : "deskpilot-theme");
      const res = await invoke("cmd_workshop_publish", {
        payload: {
          app: "deskpilot", kind, title, description: desc, author, version: "1.0.0", tags,
          category: els.pubCategory ? (els.pubCategory.value || "other") : "other",
          license_accepted: true, package_name: safe + ".json", package_base64: b64,
        },
      });
      if (res && res.id) {
        const published = res.status === "approved"
          ? (isMacros ? "Набор макросов опубликован" : "Тема опубликована")
          : "Отправлено на модерацию";
        fail(published + ". Номер: " + res.id);
        state.loaded = false;
        load();
      } else {
        fail("Не удалось получить номер публикации.");
      }
    } catch (error) {
      fail("Ошибка публикации: " + errMsg(error));
    } finally {
      if (els.pubSubmit) els.pubSubmit.disabled = false;
    }
  }

  async function init() {
    if (!els.list) return;
    invoke("cmd_workshop_get_url").then((url) => { if (els.url && url) els.url.value = url; }).catch(() => {});
    const tab = document.querySelector('.nav-item[data-tab="workshop"]');
    if (tab) tab.addEventListener("click", ensureLoaded);
    if (document.getElementById("view-workshop") && document.getElementById("view-workshop").classList.contains("active")) ensureLoaded();
    if (els.refresh) els.refresh.addEventListener("click", () => { state.loaded = false; load(); });
    if (els.kind) els.kind.addEventListener("change", () => { state.kind = els.kind.value || ""; state.loaded = false; load(); });
    if (els.sort) els.sort.addEventListener("change", () => { state.sort = els.sort.value || "new"; state.loaded = false; load(); });
    if (els.search) els.search.addEventListener("input", () => {
      clearTimeout(searchTimer);
      searchTimer = setTimeout(() => {
        const q = els.search.value.trim();
        if (q === state.q) return;
        state.q = q;
        state.loaded = false;
        load();
      }, 320);
    });
    if (els.urlSave) els.urlSave.addEventListener("click", async () => {
      try {
        const clean = await invoke("cmd_workshop_set_url", { url: els.url ? els.url.value.trim() : "" });
        if (els.url) els.url.value = clean;
        state.loaded = false;
        state.items = [];
        load();
      } catch (error) {
        setStatus(errMsg(error));
      }
    });
    if (els.openSite) els.openSite.addEventListener("click", async () => {
      try {
        const url = await invoke("cmd_workshop_site_url");
        setStatus(url);
        const T = window.__TAURI__;
        if (T && T.opener && T.opener.openUrl) T.opener.openUrl(url);
        else if (T && T.core && T.core.invoke) invoke("plugin:opener|open_url", { url });
        else window.open(url, "_blank");
      } catch (error) {
        setStatus("Не удалось открыть сайт: " + errMsg(error));
      }
    });
    if (els.list) els.list.addEventListener("click", (event) => {
      const installBtn = event.target.closest("[data-ws-install]");
      if (installBtn) { install(installBtn.dataset.wsInstall, installBtn); return; }
      const likeBtn = event.target.closest("[data-ws-like]");
      if (likeBtn) like(likeBtn.dataset.wsLike);
    });
    if (els.pubKind) els.pubKind.addEventListener("change", updatePublishKindUi);
    updatePublishKindUi();
    if (els.pubSubmit) els.pubSubmit.addEventListener("click", publishWork);
  }

  if (document.readyState === "loading") document.addEventListener("DOMContentLoaded", init);
  else init();
})();
