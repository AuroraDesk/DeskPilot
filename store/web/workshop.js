(function () {
  "use strict";

  const $ = (sel, root) => (root || document).querySelector(sel);
  const $$ = (sel, root) => Array.from((root || document).querySelectorAll(sel));
  const esc = (value) =>
    String(value == null ? "" : value).replace(/[&<>"']/g, (ch) => ({
      "&": "&amp;", "<": "&lt;", ">": "&gt;", '"': "&quot;", "'": "&#39;",
    }[ch]));

  const KINDS = [
    { id: "wallpaper", label: "Обои WallScape", app: "wallscape" },
    { id: "theme", label: "Темы DeskPilot", app: "deskpilot" },
    { id: "macros", label: "Макросы DeskPilot", app: "deskpilot" },
  ];
  const KIND_LABEL = { wallpaper: "Обои", theme: "Тема", macros: "Макросы" };
  const STATUS_LABEL = { approved: "Опубликовано", pending: "На модерации", rejected: "Отклонено" };
  const STORAGE_CLIENT = "aurora_workshop_client";
  const STORAGE_UPLOADS = "aurora_workshop_uploads";

  function storageGet(key, fallback) {
    try {
      const raw = localStorage.getItem(key);
      return raw ? JSON.parse(raw) : fallback;
    } catch (_) {
      return fallback;
    }
  }
  function storageSet(key, value) {
    try { localStorage.setItem(key, JSON.stringify(value)); } catch (_) {}
  }
  function getClientId() {
    let id = "";
    try { id = localStorage.getItem(STORAGE_CLIENT) || ""; } catch (_) {}
    if (!id || id.length < 6) {
      id = (window.crypto && crypto.randomUUID)
        ? "c-" + crypto.randomUUID()
        : "c-" + Date.now().toString(36) + "-" + Math.random().toString(36).slice(2, 12);
      try { localStorage.setItem(STORAGE_CLIENT, id); } catch (_) {}
    }
    return id;
  }

  const state = {
    app: "",
    kind: "",
    q: "",
    sort: "new",
    limit: 12,
    offset: 0,
    total: 0,
    catalogTotal: null,
    items: [],
    loading: false,
    maxMb: 40,
    clientId: getClientId(),
    uploads: storageGet(STORAGE_UPLOADS, []),
    lastPublished: null,
    updating: null,
  };

  const els = {
    grid: $("#ws-grid"),
    error: $("#ws-error"),
    count: $("#ws-count-line"),
    more: $("#ws-more"),
    appTabs: $("#ws-app-tabs"),
    kindChips: $("#ws-kind-chips"),
    search: $("#ws-search"),
    sort: $("#ws-sort"),
    statTotal: $("#ws-stat-total"),
    maxMb: $("#ws-max-mb"),
    detailModal: $("#ws-detail-modal"),
    detailContent: $("#ws-detail-content"),
    detailClose: $("#ws-detail-close"),
    publishModal: $("#ws-publish-modal"),
    publishOpen: $("#ws-open-publish"),
    publishClose: $("#ws-publish-close"),
    publishCancel: $("#ws-pub-cancel"),
    publishForm: $("#ws-publish-form"),
    publishError: $("#ws-pub-error"),
    publishSubmit: $("#ws-pub-submit"),
    pubApp: $("#ws-pub-app"),
    pubKind: $("#ws-pub-kind"),
    pubTitle: $("#ws-pub-title"),
    pubAuthor: $("#ws-pub-author"),
    pubVersion: $("#ws-pub-version"),
    pubTags: $("#ws-pub-tags"),
    pubDescription: $("#ws-pub-description"),
    pubPackage: $("#ws-pub-package"),
    pubPackageHint: $("#ws-pub-package-hint"),
    pubCover: $("#ws-pub-cover"),
    pubLicense: $("#ws-pub-license"),
    pubSuccess: $("#ws-pub-success"),
    pubSuccessTitle: $("#ws-pub-success-title"),
    pubSuccessText: $("#ws-pub-success-text"),
    pubSuccessToken: $("#ws-pub-success-token"),
    pubCheck: $("#ws-pub-check"),
    pubAnother: $("#ws-pub-another"),
    pubDone: $("#ws-pub-done"),
    pubCheckResult: $("#ws-pub-check-result"),
    mySection: $("#ws-my"),
    myList: $("#ws-my-list"),
    statusForm: $("#ws-status-form"),
    statusId: $("#ws-status-id"),
    statusToken: $("#ws-status-token"),
    statusResult: $("#ws-status-result"),
    updateModal: $("#ws-update-modal"),
    updateClose: $("#ws-update-close"),
    updateForm: $("#ws-update-form"),
    updateTitle: $("#ws-upd-title"),
    updateVersion: $("#ws-upd-version"),
    updateDesc: $("#ws-upd-desc"),
    updatePackage: $("#ws-upd-package"),
    updateCover: $("#ws-upd-cover"),
    updateLicense: $("#ws-upd-license"),
    updateError: $("#ws-upd-error"),
    updateSubmit: $("#ws-upd-submit"),
    updateCancel: $("#ws-upd-cancel"),
  };

  async function api(url, options) {
    const resp = await fetch(url, options);
    let data = null;
    try { data = await resp.json(); } catch (_) {}
    if (!resp.ok) {
      const err = new Error((data && data.error) || ("Ошибка сервера (HTTP " + resp.status + ")"));
      err.status = resp.status;
      err.data = data;
      throw err;
    }
    return data || {};
  }

  function placeholderClass(item) {
    if (item.app === "wallscape") return "";
    return item.kind === "macros" ? "violet" : "blue";
  }
  function badgesHtml(item) {
    const appClass = item.app === "deskpilot" ? "blue" : "teal";
    return (
      '<div class="ws-cover-badges">' +
      '<span class="ws-badge ' + appClass + '">' + esc(item.app_label || item.app) + "</span>" +
      '<span class="ws-badge">' + esc(KIND_LABEL[item.kind] || item.kind_label || item.kind) + "</span>" +
      "</div>"
    );
  }
  function coverHtml(item) {
    const ph =
      '<div class="ws-cover-ph ' + placeholderClass(item) + '">' +
      "<span>" + esc(item.app_label || item.app) + "</span>" +
      "<b>" + esc(String(item.title || "").slice(0, 32)) + "</b>" +
      "</div>";
    const img = item.cover_url
      ? '<img src="' + esc(item.cover_url) + '" alt="' + esc(item.title) + '" loading="lazy" onerror="this.remove()">'
      : "";
    return ph + img;
  }
  function tagsHtml(item, max) {
    const tags = Array.isArray(item.tags) ? item.tags : [];
    if (!tags.length) return "";
    const shown = max ? tags.slice(0, max) : tags;
    return '<div class="ws-card-tags">' + shown.map((t) => '<span class="ws-tag">#' + esc(t) + "</span>").join("") + "</div>";
  }
  function formatSize(bytes) {
    const n = Number(bytes) || 0;
    if (n >= 1024 * 1024) return (n / (1024 * 1024)).toFixed(1).replace(".", ",") + " МБ";
    if (n >= 1024) return Math.round(n / 1024) + " КБ";
    return n + " Б";
  }
  function formatDate(ts) {
    if (!ts) return "";
    try { return new Date(ts * 1000).toLocaleDateString("ru-RU"); } catch (_) { return ""; }
  }

  function updateKindChips() {
    let kinds = KINDS;
    if (state.app) kinds = KINDS.filter((k) => k.app === state.app);
    if (state.kind && !kinds.some((k) => k.id === state.kind)) state.kind = "";
    const all = state.app === "wallscape" ? "Все обои" : state.app === "deskpilot" ? "Все для DeskPilot" : "Все типы";
    const buttons = ['<button class="ws-chip' + (state.kind === "" ? " active" : "") + '" type="button" data-kind="">' + all + "</button>"]
      .concat(kinds.map((k) =>
        '<button class="ws-chip' + (state.kind === k.id ? " active" : "") + '" type="button" data-kind="' + esc(k.id) + '">' + esc(k.label) + "</button>"
      ));
    els.kindChips.innerHTML = buttons.join("");
  }

  function renderGrid() {
    if (!state.items.length) {
      els.grid.innerHTML =
        '<div class="ws-empty">' +
        (state.app || state.kind || state.q
          ? "По вашему запросу пока ничего нет. Попробуйте изменить фильтры или поиск."
          : "В мастерской пока нет работ. Станьте первым автором — нажмите «Опубликовать работу».") +
        "</div>";
      els.more.hidden = true;
      return;
    }
    els.grid.innerHTML = state.items.map((item) => {
      const desc = item.description ? esc(item.description) : "Автор пока не добавил описание.";
      return (
        '<article class="ws-card" data-item-id="' + esc(item.id) + '">' +
        '<div class="ws-cover" data-open="' + esc(item.id) + '" role="button" tabindex="0" aria-label="Подробнее о ' + esc(item.title) + '">' +
        coverHtml(item) + badgesHtml(item) + "</div>" +
        '<div class="ws-card-body">' +
        '<h3 class="ws-card-title" data-open="' + esc(item.id) + '">' + esc(item.title) + "</h3>" +
        '<p class="ws-card-desc">' + desc + "</p>" +
        '<div class="ws-card-meta"><span>' + esc(item.author) + "</span>" +
        '<span class="ws-card-stats"><span title="Скачивания">↓ ' + esc(item.downloads) + '</span><span title="Лайки">♥ <span data-like-count="' + esc(item.id) + '">' + esc(item.likes) + "</span></span></span></div>" +
        tagsHtml(item, 3) +
        "</div>" +
        '<div class="ws-card-foot">' +
        '<button class="btn ghost mini" type="button" data-open="' + esc(item.id) + '">Подробнее</button>' +
        '<a class="btn primary mini" href="' + esc(item.download_url) + '" data-download="' + esc(item.id) + '">Скачать</a>' +
        "</div></article>"
      );
    }).join("");
    els.more.hidden = state.items.length >= state.total;
    els.more.textContent = "Показать ещё (" + Math.max(0, state.total - state.items.length) + ")";
  }

  async function load(reset) {
    if (state.loading) return;
    state.loading = true;
    els.error.hidden = true;
    if (reset) {
      state.offset = 0;
      state.items = [];
      els.grid.innerHTML = '<div class="ws-loading">Загружаем работы мастерской…</div>';
      els.more.hidden = true;
    }
    try {
      const params = new URLSearchParams({
        limit: String(state.limit),
        offset: String(reset ? 0 : state.offset),
        sort: state.sort,
        client_id: state.clientId,
      });
      if (state.app) params.set("app", state.app);
      if (state.kind) params.set("kind", state.kind);
      if (state.q.trim()) params.set("q", state.q.trim());
      const data = await api("/api/workshop/items?" + params.toString());
      const items = Array.isArray(data.items) ? data.items : [];
      state.total = Number(data.total) || 0;
      state.items = reset ? items : state.items.concat(items);
      state.offset = state.items.length;
      if (!state.app && !state.kind && !state.q.trim()) {
        state.catalogTotal = state.total;
        if (els.statTotal) els.statTotal.textContent = String(state.total);
      }
      renderGrid();
      els.count.textContent = state.total
        ? "Найдено работ: " + state.total + (state.items.length < state.total ? " · показано " + state.items.length : "")
        : "";
    } catch (err) {
      els.grid.innerHTML = '<div class="ws-empty">Не удалось загрузить мастерскую.</div>';
      els.error.textContent = err.message || "Ошибка загрузки";
      els.error.hidden = false;
    } finally {
      state.loading = false;
    }
  }

  function updateLikeUi(itemId, likes, liked) {
    $$('[data-like-count="' + itemId + '"]').forEach((el) => { el.textContent = String(likes); });
    $$('[data-like="' + itemId + '"]').forEach((el) => {
      el.classList.toggle("liked", !!liked);
      el.setAttribute("aria-pressed", liked ? "true" : "false");
      const countEl = el.querySelector("[data-like-button-count]");
      if (countEl) countEl.textContent = String(likes);
    });
    const item = state.items.find((i) => i.id === itemId);
    if (item) { item.likes = likes; item.liked = !!liked; }
    if (state.detailItem && state.detailItem.id === itemId) { state.detailItem.likes = likes; state.detailItem.liked = !!liked; }
  }

  async function toggleLike(itemId) {
    try {
      const data = await api("/api/workshop/items/" + encodeURIComponent(itemId) + "/like", {
        method: "POST",
        headers: { "Content-Type": "application/json" },
        body: JSON.stringify({ client_id: state.clientId }),
      });
      updateLikeUi(itemId, Number(data.likes) || 0, !!data.liked);
    } catch (err) {
      alert(err.message || "Не удалось поставить лайк");
    }
  }

  async function rateItem(itemId, rating) {
    try {
      const data = await api("/api/workshop/items/" + encodeURIComponent(itemId) + "/rating", {
        method: "POST",
        headers: { "Content-Type": "application/json" },
        body: JSON.stringify({ client_id: state.clientId, rating }),
      });
      const item = state.items.find((i) => i.id === itemId);
      if (item) {
        item.rating_avg = data.rating_avg;
        item.rating_count = data.rating_count;
        item.my_rating = data.my_rating;
      }
      if (state.detailItem && state.detailItem.id === itemId) {
        state.detailItem.rating_avg = data.rating_avg;
        state.detailItem.rating_count = data.rating_count;
        state.detailItem.my_rating = data.my_rating;
        renderDetail(state.detailItem);
      }
    } catch (err) {
      alert(err.message || "Не удалось сохранить оценку");
    }
  }

  async function reportItem(itemId, reason, details, resultEl) {
    if (resultEl) resultEl.textContent = "Отправляем…";
    try {
      const data = await api("/api/workshop/items/" + encodeURIComponent(itemId) + "/report", {
        method: "POST",
        headers: { "Content-Type": "application/json" },
        body: JSON.stringify({ client_id: state.clientId, reason, details }),
      });
      if (resultEl) resultEl.textContent = data.duplicate ? (data.message || "Жалоба уже отправлена") : "Жалоба отправлена модератору";
    } catch (err) {
      if (resultEl) resultEl.textContent = err.message || "Не удалось отправить жалобу";
    }
  }

  function renderDetail(item) {
    state.detailItem = item;
    const desc = item.description ? esc(item.description) : "Автор пока не добавил описание.";
    const ratingAvg = Number(item.rating_avg) || 0;
    const ratingCount = Number(item.rating_count) || 0;
    const myRating = Number(item.my_rating) || 0;
    const starButtons = [1, 2, 3, 4, 5].map((n) =>
      '<button type="button" class="ws-star' + (n <= myRating ? " active" : "") + '" data-rate="' + n + '" data-rate-item="' + esc(item.id) + '" title="Оценка ' + n + ' из 5" aria-label="Оценка ' + n + ' из 5">★</button>'
    ).join("");
    const ratingBlock =
      '<div class="ws-rating">' +
      '<b class="ws-rating-avg">★ ' + esc(ratingAvg ? ratingAvg.toFixed(1) : "—") + "</b>" +
      '<span class="ws-rating-count">' + esc(ratingCount) + " " + (ratingCount === 1 ? "оценка" : "оценок") + "</span>" +
      '<span class="ws-stars">' + starButtons + "</span>" +
      '<span class="ws-rating-hint">' + (myRating ? "Ваша оценка: " + myRating : "Оцените работу") + "</span>" +
      "</div>";
    const reportBlock =
      '<details class="ws-report">' +
      "<summary>Пожаловаться на работу</summary>" +
      '<div class="ws-report-body">' +
      '<select id="ws-report-reason" class="ws-select" aria-label="Причина жалобы">' +
      '<option value="spam">Спам или реклама</option>' +
      '<option value="malware">Вирусы или вредоносный код</option>' +
      '<option value="copyright">Нарушение авторских прав</option>' +
      '<option value="adult">Нежелательный контент</option>' +
      '<option value="other">Другое</option>' +
      "</select>" +
      '<textarea id="ws-report-details" class="ws-report-details" rows="2" maxlength="1000" placeholder="Подробности (необязательно)"></textarea>' +
      '<div class="ws-report-actions"><button type="button" class="btn ghost mini" data-report-submit="' + esc(item.id) + '">Отправить жалобу</button><span class="caption" data-report-result></span></div>' +
      "</div></details>";
    els.detailContent.innerHTML =
      '<div class="ws-detail">' +
      '<div>' +
      '<div class="ws-detail-cover">' + coverHtml(item) + "</div>" +
      '<div style="margin-top:12px">' + tagsHtml(item, 8) + "</div>" +
      "</div>" +
      '<div class="ws-detail-info">' +
      '<div style="position:static;display:flex;gap:6px;flex-wrap:wrap">' +
      '<span class="ws-badge teal" style="color:var(--accent);border-color:rgba(45,212,191,.4)">' + esc(item.app_label || item.app) + "</span>" +
      '<span class="ws-badge blue" style="color:var(--accent-2);border-color:rgba(56,189,248,.4)">' + esc(item.kind_label || KIND_LABEL[item.kind] || item.kind) + "</span>" +
      "</div>" +
      '<h2 id="ws-detail-title">' + esc(item.title) + "</h2>" +
      '<div class="ws-detail-meta"><span>Автор: <b>' + esc(item.author) + "</b></span><span>Версия " + esc(item.version || "1.0.0") + "</span>" +
      (item.published_at ? "<span>" + esc(formatDate(item.published_at)) + "</span>" : "") + "</div>" +
      ratingBlock +
      '<p class="ws-detail-desc">' + desc + "</p>" +
      '<div class="ws-detail-file">' + esc(item.package_name || "package") + " · " + esc(formatSize(item.package_size)) +
      (item.sha256 ? '<br>SHA-256: ' + esc(item.sha256) : "") + "</div>" +
      '<div class="ws-detail-actions">' +
      '<a class="btn primary" href="' + esc(item.download_url) + '" data-download="' + esc(item.id) + '">Скачать бесплатно · ↓ ' + esc(item.downloads) + "</a>" +
      '<button class="btn ghost ws-like-btn' + (item.liked ? " liked" : "") + '" type="button" data-like="' + esc(item.id) + '" aria-pressed="' + (item.liked ? "true" : "false") + '">♥ Нравится · <span data-like-button-count>' + esc(item.likes) + "</span></button>" +
      "</div>" +
      '<p class="caption">WallScape: откройте раздел «Мастерская» в приложении и нажмите «Установить» — обои появятся в библиотеке. DeskPilot: вкладка «Мастерская» → «Установить». Файл также можно скачать вручную.</p>' +
      reportBlock +
      "</div></div>";
  }

  async function openDetail(id) {
    els.detailModal.hidden = false;
    els.detailContent.className = "ws-loading";
    els.detailContent.textContent = "Загружаем…";
    try {
      const data = await api("/api/workshop/items/" + encodeURIComponent(id) + "?client_id=" + encodeURIComponent(state.clientId));
      if (!data.item) throw new Error("Работа не найдена");
      els.detailContent.className = "";
      renderDetail(data.item);
    } catch (err) {
      els.detailContent.className = "";
      els.detailContent.innerHTML = '<p class="error">' + esc(err.message || "Не удалось открыть работу") + "</p>";
    }
  }
  function closeDetail() { els.detailModal.hidden = true; state.detailItem = null; }

  // ---------------------------------------------------------------- публикация
  function updatePublishKindOptions() {
    const app = els.pubApp.value;
    if (app === "wallscape") {
      els.pubKind.innerHTML = '<option value="wallpaper">Живые обои (.wsw / JSON)</option>';
      els.pubPackage.accept = ".wsw,.json,application/json";
      els.pubPackageHint.textContent = "Файл .wsw из студии WallScape или JSON формата wallscape.wallpaper/1 либо wallscape.web/1.";
    } else {
      els.pubKind.innerHTML = '<option value="theme">Тема оформления (.json)</option><option value="macros">Набор макросов (.json)</option>';
      els.pubPackage.accept = ".json,application/json";
      els.pubPackageHint.textContent = "JSON-пакет формата deskpilot.package/1 с объектом theme или массивом macros.";
    }
  }
  function openPublish() {
    els.publishForm.reset();
    els.pubVersion.value = "1.0.0";
    els.pubApp.value = "wallscape";
    updatePublishKindOptions();
    els.publishError.hidden = true;
    els.publishForm.hidden = false;
    els.pubSuccess.hidden = true;
    els.publishSubmit.disabled = false;
    els.publishModal.hidden = false;
    setTimeout(() => { try { els.pubTitle.focus(); } catch (_) {} }, 30);
  }
  function closePublish() { els.publishModal.hidden = true; }

  function readFileAsDataURL(file) {
    return new Promise((resolve, reject) => {
      const reader = new FileReader();
      reader.onload = () => resolve(String(reader.result || ""));
      reader.onerror = () => reject(new Error("Не удалось прочитать файл " + file.name));
      reader.readAsDataURL(file);
    });
  }

  async function submitPublish(event) {
    event.preventDefault();
    els.publishError.hidden = true;
    const app = els.pubApp.value;
    const kind = els.pubKind.value;
    const title = els.pubTitle.value.trim();
    const author = els.pubAuthor.value.trim();
    const description = els.pubDescription.value.trim();
    const version = els.pubVersion.value.trim() || "1.0.0";
    const tags = els.pubTags.value.split(",").map((s) => s.trim()).filter(Boolean);
    const pkgFile = els.pubPackage.files && els.pubPackage.files[0];
    const coverFile = els.pubCover.files && els.pubCover.files[0];
    const fail = (msg) => { els.publishError.textContent = msg; els.publishError.hidden = false; };

    if (title.length < 3) return fail("Укажите название работы (не короче 3 символов).");
    if (author.length < 2) return fail("Укажите имя автора.");
    if (!pkgFile) return fail("Прикрепите файл работы.");
    if (!els.pubLicense.checked) return fail("Подтвердите авторство и согласие с правилами мастерской.");
    const lower = pkgFile.name.toLowerCase();
    const allowedExt = app === "wallscape" ? /\.(wsw|json)$/ : /\.json$/;
    if (!allowedExt.test(lower)) return fail(app === "wallscape" ? "Для WallScape нужен файл .wsw или .json." : "Для DeskPilot нужен файл .json.");
    if (pkgFile.size > state.maxMb * 1024 * 1024) return fail("Файл работы больше " + state.maxMb + " МБ.");
    if (coverFile && coverFile.size > 2 * 1024 * 1024) return fail("Обложка больше 2 МБ.");

    els.publishSubmit.disabled = true;
    els.publishSubmit.textContent = "Отправляем…";
    try {
      const packageData = await readFileAsDataURL(pkgFile);
      const coverData = coverFile ? await readFileAsDataURL(coverFile) : "";
      const payload = {
        app, kind, title, author, description, version, tags,
        license_accepted: true,
        package_name: pkgFile.name,
        package_base64: packageData,
        cover_base64: coverData,
      };
      const data = await api("/api/workshop/publish", {
        method: "POST",
        headers: { "Content-Type": "application/json" },
        body: JSON.stringify(payload),
      });
      state.lastPublished = { id: data.id, token: data.manage_token, title, app, at: Date.now() };
      state.uploads = state.uploads.filter((u) => u && u.id !== data.id);
      state.uploads.unshift(state.lastPublished);
      storageSet(STORAGE_UPLOADS, state.uploads.slice(0, 30));
      renderMyUploads();
      els.pubSuccessTitle.textContent = data.status === "approved" ? "Работа опубликована" : "Заявка отправлена на модерацию";
      els.pubSuccessText.textContent = data.status === "approved"
        ? "Работа уже доступна в каталоге и в приложениях."
        : "После проверки модератором работа появится в каталоге. Сохраните номер и токен — они пригодятся для проверки статуса.";
      els.pubSuccessToken.textContent = "Номер: " + data.id + "\nТокен: " + data.manage_token;
      els.pubCheckResult.textContent = "";
      els.publishForm.hidden = true;
      els.pubSuccess.hidden = false;
      await load(true);
    } catch (err) {
      fail(err.message || "Не удалось отправить публикацию");
    } finally {
      els.publishSubmit.disabled = false;
      els.pubSubmitLabelReset();
    }
  }
  function pubSubmitLabelReset() { els.publishSubmit.textContent = "Отправить на публикацию"; }

  function statusText(item, errText) {
    if (errText) return errText;
    if (!item) return "";
    const label = STATUS_LABEL[item.status] || item.status;
    if (item.status === "rejected" && item.moderation_note) return "Статус: " + label + ". Причина: " + item.moderation_note;
    return "Статус: " + label;
  }

  async function checkPublishStatus() {
    const last = state.lastPublished;
    if (!last) return;
    els.pubCheckResult.textContent = "Проверяем…";
    try {
      const data = await api("/api/workshop/items/" + encodeURIComponent(last.id) + "/status", {
        method: "POST",
        headers: { "Content-Type": "application/json" },
        body: JSON.stringify({ manage_token: last.token }),
      });
      els.pubCheckResult.textContent = statusText(data.item);
      if (data.item && data.item.status === "approved") await load(true);
    } catch (err) {
      els.pubCheckResult.textContent = err.message || "Не удалось проверить статус";
    }
  }

  function openUpdateModal(id) {
    const up = state.uploads.find((u) => u && u.id === id);
    if (!up) return;
    state.updating = { id: up.id, token: up.token, app: up.app, title: up.title || up.id };
    els.updateTitle.value = up.title || "";
    els.updateVersion.value = "1.1.0";
    els.updateDesc.value = "";
    els.updatePackage.value = "";
    els.updateCover.value = "";
    els.updateLicense.checked = false;
    els.updatePackage.accept = up.app === "wallscape" ? ".wsw,.json,application/json" : ".json,application/json";
    els.updateError.hidden = true;
    els.updateModal.hidden = false;
  }

  function closeUpdateModal() {
    els.updateModal.hidden = true;
    state.updating = null;
    if (els.updateError) els.updateError.hidden = true;
  }

  async function submitUpdate(event) {
    event.preventDefault();
    if (!state.updating) return;
    const fail = (msg) => { els.updateError.textContent = msg; els.updateError.hidden = false; };
    els.updateError.hidden = true;
    const title = els.updateTitle.value.trim();
    const version = els.updateVersion.value.trim();
    if (title.length < 3) return fail("Укажите название работы (не короче 3 символов).");
    if (!version) return fail("Укажите версию.");
    if (!els.updateLicense.checked) return fail("Подтвердите авторство и согласие с правилами.");
    const pkgFile = els.updatePackage.files && els.updatePackage.files[0];
    const coverFile = els.updateCover.files && els.updateCover.files[0];
    if (pkgFile && pkgFile.size > state.maxMb * 1024 * 1024) return fail("Файл работы больше " + state.maxMb + " МБ.");
    if (coverFile && coverFile.size > 2 * 1024 * 1024) return fail("Обложка больше 2 МБ.");
    els.updateSubmit.disabled = true;
    els.updateSubmit.textContent = "Отправляем…";
    try {
      const payload = {
        manage_token: state.updating.token,
        title,
        description: els.updateDesc.value.trim(),
        version,
        license_accepted: true,
      };
      if (pkgFile) {
        payload.package_name = pkgFile.name;
        payload.package_base64 = await readFileAsDataURL(pkgFile);
      }
      if (coverFile) payload.cover_base64 = await readFileAsDataURL(coverFile);
      const id = state.updating.id;
      const app = state.updating.app;
      const token = state.updating.token;
      const data = await api("/api/workshop/items/" + encodeURIComponent(id) + "/update", {
        method: "POST",
        headers: { "Content-Type": "application/json" },
        body: JSON.stringify(payload),
      });
      closeUpdateModal();
      state.uploads = state.uploads.map((u) => (u && u.id === id ? Object.assign({}, u, { title, token, app, at: Date.now() }) : u));
      storageSet(STORAGE_UPLOADS, state.uploads);
      renderMyUploads();
      await load(true);
      alert(data.status === "approved" ? "Работа обновлена и опубликована." : "Обновление отправлено на модерацию.");
    } catch (err) {
      fail(err.message || "Не удалось обновить публикацию");
    } finally {
      els.updateSubmit.disabled = false;
      els.updateSubmit.textContent = "Отправить обновление";
    }
  }

  async function deleteMyUpload(id) {
    const up = state.uploads.find((u) => u && u.id === id);
    if (!up) return;
    if (!confirm('Удалить публикацию "' + (up.title || id) + '" из каталога? Это действие нельзя отменить.')) return;
    try {
      await api("/api/workshop/items/" + encodeURIComponent(id) + "/delete", {
        method: "POST",
        headers: { "Content-Type": "application/json" },
        body: JSON.stringify({ manage_token: up.token }),
      });
      state.uploads = state.uploads.filter((u) => !u || u.id !== id);
      storageSet(STORAGE_UPLOADS, state.uploads);
      renderMyUploads();
      await load(true);
      alert("Публикация удалена из каталога.");
    } catch (err) {
      alert(err.message || "Не удалось удалить публикацию");
    }
  }

  function renderMyUploads() {
    if (!Array.isArray(state.uploads)) state.uploads = [];
    els.mySection.hidden = state.uploads.length === 0;
    if (!state.uploads.length) { els.myList.innerHTML = ""; return; }
    els.myList.innerHTML = state.uploads.map((up) => {
      const appLabel = up.app === "deskpilot" ? "DeskPilot" : "WallScape";
      return (
        '<div class="ws-my-row" data-upload-id="' + esc(up.id) + '">' +
        '<div><b>' + esc(up.title || up.id) + '</b><div class="ws-my-meta">' + esc(appLabel) + " · " + esc(up.id) + "</div></div>" +
        '<div class="ws-my-actions"><span class="ws-status-pill" data-my-status>не проверялось</span>' +
        '<button class="btn ghost mini" type="button" data-my-check="' + esc(up.id) + '">Проверить статус</button>' +
        '<button class="btn ghost mini" type="button" data-my-update="' + esc(up.id) + '">Обновить</button>' +
        '<button class="btn ghost mini" type="button" data-my-delete="' + esc(up.id) + '">Удалить</button>' +
        '<button class="btn ghost mini" type="button" data-my-remove="' + esc(up.id) + '">Убрать из списка</button></div></div>'
      );
    }).join("");
  }

  async function checkMyUpload(id) {
    const up = state.uploads.find((u) => u && u.id === id);
    if (!up) return;
    const row = els.myList.querySelector('[data-upload-id="' + id.replace(/"/g, '\\"') + '"]');
    const pill = row ? row.querySelector("[data-my-status]") : null;
    if (pill) pill.textContent = "проверяем…";
    try {
      const data = await api("/api/workshop/items/" + encodeURIComponent(id) + "/status", {
        method: "POST",
        headers: { "Content-Type": "application/json" },
        body: JSON.stringify({ manage_token: up.token }),
      });
      const item = data.item || {};
      if (pill) {
        pill.textContent = STATUS_LABEL[item.status] || item.status || "—";
        pill.className = "ws-status-pill " + (item.status || "");
        if (item.status === "rejected" && item.moderation_note) pill.title = item.moderation_note;
      }
      if (item.status === "approved") await load(true);
    } catch (err) {
      if (pill) pill.textContent = "ошибка";
      alert(err.message || "Не удалось проверить статус");
    }
  }

  async function submitStatusForm(event) {
    event.preventDefault();
    const id = els.statusId.value.trim();
    const token = els.statusToken.value.trim();
    if (!id || !token) {
      els.statusResult.textContent = "Укажите номер публикации и токен управления.";
      return;
    }
    els.statusResult.textContent = "Проверяем…";
    try {
      const data = await api("/api/workshop/items/" + encodeURIComponent(id) + "/status", {
        method: "POST",
        headers: { "Content-Type": "application/json" },
        body: JSON.stringify({ manage_token: token }),
      });
      els.statusResult.textContent = statusText(data.item);
      if (data.item && data.item.status === "approved") await load(true);
    } catch (err) {
      els.statusResult.textContent = err.message || "Не удалось проверить статус";
    }
  }

  // ---------------------------------------------------------------- события
  function bindEvents() {
    els.appTabs.addEventListener("click", (e) => {
      const btn = e.target.closest(".ws-tab");
      if (!btn) return;
      const app = btn.dataset.app || "";
      if (app === state.app) return;
      state.app = app;
      state.kind = "";
      $$(".ws-tab", els.appTabs).forEach((b) => b.classList.toggle("active", b === btn));
      updateKindChips();
      load(true);
    });
    els.kindChips.addEventListener("click", (e) => {
      const btn = e.target.closest(".ws-chip");
      if (!btn) return;
      state.kind = btn.dataset.kind || "";
      updateKindChips();
      load(true);
    });
    let searchTimer = 0;
    els.search.addEventListener("input", () => {
      clearTimeout(searchTimer);
      searchTimer = setTimeout(() => {
        const next = els.search.value.trim();
        if (next === state.q) return;
        state.q = next;
        load(true);
      }, 280);
    });
    els.sort.addEventListener("change", () => { state.sort = els.sort.value || "new"; load(true); });
    els.more.addEventListener("click", () => load(false));

    els.grid.addEventListener("click", (e) => {
      const open = e.target.closest("[data-open]");
      if (open) {
        e.preventDefault();
        openDetail(open.dataset.open);
        return;
      }
      const download = e.target.closest("[data-download]");
      if (download) {
        const item = state.items.find((i) => i.id === download.dataset.download);
        if (item) item.downloads = (Number(item.downloads) || 0) + 1;
      }
    });
    els.grid.addEventListener("keydown", (e) => {
      if (e.key !== "Enter" && e.key !== " ") return;
      const open = e.target.closest("[data-open]");
      if (open) { e.preventDefault(); openDetail(open.dataset.open); }
    });

    els.detailClose.addEventListener("click", closeDetail);
    els.detailModal.addEventListener("click", (e) => {
      if (e.target === els.detailModal) return closeDetail();
      const rate = e.target.closest("[data-rate]");
      if (rate) { rateItem(rate.dataset.rateItem, Number(rate.dataset.rate)); return; }
      const report = e.target.closest("[data-report-submit]");
      if (report) {
        const box = report.closest(".ws-report-body");
        const reasonEl = box ? box.querySelector("#ws-report-reason") : null;
        const detailsEl = box ? box.querySelector("#ws-report-details") : null;
        const resultEl = box ? box.querySelector("[data-report-result]") : null;
        reportItem(report.dataset.reportSubmit, reasonEl ? reasonEl.value : "other", detailsEl ? detailsEl.value : "", resultEl);
        return;
      }
      const like = e.target.closest("[data-like]");
      if (like) toggleLike(like.dataset.like);
    });
    els.publishOpen.addEventListener("click", openPublish);
    els.publishClose.addEventListener("click", closePublish);
    els.publishCancel.addEventListener("click", closePublish);
    els.publishModal.addEventListener("click", (e) => { if (e.target === els.publishModal) closePublish(); });
    if (els.updateModal) {
      els.updateClose.addEventListener("click", closeUpdateModal);
      els.updateCancel.addEventListener("click", closeUpdateModal);
      els.updateForm.addEventListener("submit", submitUpdate);
      els.updateModal.addEventListener("click", (e) => { if (e.target === els.updateModal) closeUpdateModal(); });
    }
    els.pubApp.addEventListener("change", updatePublishKindOptions);
    els.pubKind.addEventListener("change", () => {
      if (els.pubApp.value === "deskpilot") {
        els.pubPackageHint.textContent = els.pubKind.value === "macros"
          ? "JSON-пакет набора макросов формата deskpilot.package/1 (kind: macros, массив macros)."
          : "JSON-пакет темы формата deskpilot.package/1 (kind: theme, объект theme).";
      }
    });
    els.publishForm.addEventListener("submit", submitPublish);
    els.pubCheck.addEventListener("click", checkPublishStatus);
    els.pubAnother.addEventListener("click", () => {
      els.publishForm.reset();
      els.pubVersion.value = "1.0.0";
      els.pubApp.value = "wallscape";
      updatePublishKindOptions();
      els.publishError.hidden = true;
      els.pubSuccess.hidden = true;
      els.publishForm.hidden = false;
      pubSubmitLabelReset();
      setTimeout(() => { try { els.pubTitle.focus(); } catch (_) {} }, 30);
    });
    els.pubDone.addEventListener("click", closePublish);

    els.myList.addEventListener("click", (e) => {
      const check = e.target.closest("[data-my-check]");
      if (check) { checkMyUpload(check.dataset.myCheck); return; }
      const update = e.target.closest("[data-my-update]");
      if (update) { openUpdateModal(update.dataset.myUpdate); return; }
      const del = e.target.closest("[data-my-delete]");
      if (del) { deleteMyUpload(del.dataset.myDelete); return; }
      const remove = e.target.closest("[data-my-remove]");
      if (remove) {
        state.uploads = state.uploads.filter((u) => u && u.id !== remove.dataset.myRemove);
        storageSet(STORAGE_UPLOADS, state.uploads);
        renderMyUploads();
      }
    });
    els.statusForm.addEventListener("submit", submitStatusForm);

    document.addEventListener("keydown", (e) => {
      if (e.key !== "Escape") return;
      if (!els.detailModal.hidden) closeDetail();
      if (!els.publishModal.hidden) closePublish();
      if (els.updateModal && !els.updateModal.hidden) closeUpdateModal();
    });
  }

  async function init() {
    bindEvents();
    updateKindChips();
    renderMyUploads();
    try {
      const info = await api("/api/site-info");
      if (info && Number(info.workshop_max_mb) > 0) {
        state.maxMb = Number(info.workshop_max_mb);
        if (els.maxMb) els.maxMb.textContent = String(state.maxMb);
      }
    } catch (_) {}
    await load(true);
  }

  if (document.readyState === "loading") document.addEventListener("DOMContentLoaded", init);
  else init();
})();
