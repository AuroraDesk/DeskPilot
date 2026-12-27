(function () {
  "use strict";

  const $ = (sel) => document.querySelector(sel);
  const $$ = (sel) => Array.from(document.querySelectorAll(sel));
  const esc = (value) =>
    String(value == null ? "" : value).replace(/[&<>"']/g, (ch) => ({
      "&": "&amp;", "<": "&lt;", ">": "&gt;", '"': "&quot;", "'": "&#39;",
    }[ch]));
  const STATUS_LABEL = { approved: "Опубликовано", pending: "На модерации", rejected: "Отклонено" };
  const STORAGE_KEY = "aurora_admin_token";

  const state = { token: "", status: "pending", loading: false };

  const els = {
    authForm: $("#admin-auth-form"),
    token: $("#admin-token"),
    logout: $("#admin-logout"),
    error: $("#admin-error"),
    panel: $("#admin-panel"),
    tabs: $("#admin-tabs"),
    list: $("#admin-list"),
  };

  function getToken() {
    try { return sessionStorage.getItem(STORAGE_KEY) || ""; } catch (_) { return state.token || ""; }
  }
  function setToken(token) {
    state.token = token;
    try { if (token) sessionStorage.setItem(STORAGE_KEY, token); else sessionStorage.removeItem(STORAGE_KEY); } catch (_) {}
  }
  function showError(msg) {
    els.error.textContent = msg || "";
    els.error.hidden = !msg;
  }
  function formatSize(bytes) {
    const n = Number(bytes) || 0;
    if (n >= 1024 * 1024) return (n / (1024 * 1024)).toFixed(1).replace(".", ",") + " МБ";
    if (n >= 1024) return Math.round(n / 1024) + " КБ";
    return n + " Б";
  }

  async function api(url, options) {
    const opts = Object.assign({}, options || {});
    opts.headers = Object.assign({}, opts.headers || {}, { "X-Admin-Token": state.token });
    const resp = await fetch(url, opts);
    let data = null;
    try { data = await resp.json(); } catch (_) {}
    if (!resp.ok) throw new Error((data && data.error) || ("HTTP " + resp.status));
    return data || {};
  }

  function renderItems(items) {
    if (!items.length) {
      els.list.innerHTML = '<div class="admin-empty">В этом разделе пока нет публикаций.</div>';
      return;
    }
    els.list.innerHTML = items.map((item) => {
      const cover = item.cover_url
        ? '<div class="admin-item-cover"><img src="' + esc(item.cover_url) + '" alt="Обложка" onerror="this.remove()"></div>'
        : "";
      const tags = (Array.isArray(item.tags) ? item.tags : []).map((t) => '<span class="ws-tag">#' + esc(t) + "</span>").join(" ");
      const downloadUrl = "/api/workshop/admin/items/" + encodeURIComponent(item.id) + "/download?token=" + encodeURIComponent(state.token);
      const approveBtn = item.status === "pending"
        ? '<button class="btn primary mini" type="button" data-approve="' + esc(item.id) + '">Одобрить</button>'
        : "";
      const rejectRow = item.status !== "rejected"
        ? '<input class="admin-reject-input" type="text" data-reason="' + esc(item.id) + '" placeholder="Причина отклонения (необязательно)" maxlength="500" />' +
          '<button class="btn ghost mini" type="button" data-reject="' + esc(item.id) + '">Отклонить</button>'
        : "";
      const note = item.moderation_note
        ? '<p class="caption" style="color:var(--red)">Причина отклонения: ' + esc(item.moderation_note) + "</p>"
        : "";
      return (
        '<article class="admin-item">' +
        '<div class="admin-item-head"><div>' +
        '<h3 class="admin-item-title">' + esc(item.title) + "</h3>" +
        '<div class="admin-item-meta">' + esc(item.app_label || item.app) + " · " + esc(item.kind_label || item.kind) + " · автор: " + esc(item.author) + " · v" + esc(item.version || "1.0.0") + " · ID: " + esc(item.id) + "</div>" +
        '<div class="admin-item-meta">Файл: ' + esc(item.package_name) + " · " + esc(formatSize(item.package_size)) + " · SHA-256: " + esc(item.sha256) + "</div>" +
        "</div>" +
        '<div style="display:flex;align-items:center;gap:8px;flex-wrap:wrap">' +
        '<span class="ws-status-pill ' + esc(item.status) + '">' + esc(STATUS_LABEL[item.status] || item.status) + "</span>" +
        '<a class="btn ghost mini" href="' + esc(downloadUrl) + '">Скачать пакет</a>' +
        "</div></div>" +
        '<p class="admin-item-desc">' + (item.description ? esc(item.description) : "Без описания") + "</p>" +
        (tags ? '<div class="ws-card-tags" style="margin-top:10px">' + tags + "</div>" : "") +
        cover + note +
        '<div class="admin-item-actions">' + approveBtn + rejectRow + "</div>" +
        "</article>"
      );
    }).join("");
  }

  async function load() {
    if (!state.token) return;
    if (state.loading) return;
    state.loading = true;
    showError("");
    els.list.innerHTML = '<div class="admin-empty">Загружаем публикации…</div>';
    try {
      const data = await api("/api/workshop/admin/items?status=" + encodeURIComponent(state.status));
      renderItems(Array.isArray(data.items) ? data.items : []);
    } catch (err) {
      if (err.message === "unauthorized") {
        showError("Неверный токен администратора.");
        setToken("");
        showAuth(false);
      } else {
        showError(err.message || "Не удалось загрузить публикации");
        els.list.innerHTML = '<div class="admin-empty">Ошибка загрузки.</div>';
      }
    } finally {
      state.loading = false;
    }
  }

  function showAuth(authenticated) {
    els.panel.hidden = !authenticated;
    els.logout.hidden = !authenticated;
    if (!authenticated) {
      els.token.value = "";
      els.token.focus();
    }
  }

  function setActiveTab(status) {
    state.status = status;
    $$(".ws-tab", els.tabs).forEach((b) => b.classList.toggle("active", b.dataset.status === status));
  }

  async function moderate(id, action, reason) {
    try {
      await api("/api/workshop/admin/items/" + encodeURIComponent(id) + "/" + action, {
        method: "POST",
        headers: { "Content-Type": "application/json" },
        body: JSON.stringify(action === "reject" ? { reason: reason || "" } : {}),
      });
      await load();
    } catch (err) {
      showError(err.message || "Не удалось выполнить действие");
    }
  }

  els.authForm.addEventListener("submit", async (e) => {
    e.preventDefault();
    const token = els.token.value.trim();
    if (!token) { showError("Введите токен администратора."); return; }
    setToken(token);
    showError("");
    try {
      const data = await api("/api/workshop/admin/items?status=" + encodeURIComponent(state.status));
      showAuth(true);
      renderItems(Array.isArray(data.items) ? data.items : []);
    } catch (err) {
      if (err.message === "unauthorized") {
        showError("Неверный токен администратора.");
        setToken("");
      } else {
        showError(err.message || "Не удалось войти");
      }
    }
  });

  els.logout.addEventListener("click", () => {
    setToken("");
    showAuth(false);
    showError("");
  });

  els.tabs.addEventListener("click", (e) => {
    const btn = e.target.closest(".ws-tab");
    if (!btn) return;
    setActiveTab(btn.dataset.status || "pending");
    load();
  });

  els.list.addEventListener("click", (e) => {
    const approve = e.target.closest("[data-approve]");
    if (approve) { moderate(approve.dataset.approve, "approve"); return; }
    const reject = e.target.closest("[data-reject]");
    if (reject) {
      const input = els.list.querySelector('[data-reason="' + reject.dataset.reject + '"]');
      moderate(reject.dataset.reject, "reject", input ? input.value.trim() : "");
    }
  });

  (async function init() {
    const token = getToken();
    if (token) {
      state.token = token;
      try {
        const data = await api("/api/workshop/admin/items?status=" + encodeURIComponent(state.status));
        showAuth(true);
        renderItems(Array.isArray(data.items) ? data.items : []);
      } catch (err) {
        setToken("");
        showAuth(false);
        if (err.message !== "unauthorized") showError(err.message || "Не удалось загрузить публикации");
      }
    } else {
      showAuth(false);
    }
  })();
})();
