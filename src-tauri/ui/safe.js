(() => {
  "use strict";
  const params = new URLSearchParams(location.search);
  if (params.get("palette") === "1" || params.get("mini") === "1" || params.get("downloadcheck") === "1") return;
  const T = window.__TAURI__;
  if (!T || !T.core) return;
  const invoke = (cmd, args) => T.core.invoke(cmd, args || {});

  const q = (id) => document.getElementById(id);
  const esc = (s) => String(s == null ? "" : s)
    .replace(/&/g, "&amp;").replace(/</g, "&lt;").replace(/>/g, "&gt;")
    .replace(/"/g, "&quot;").replace(/'/g, "&#39;");

  const view = q("view-safe");
  if (!view) return;

  const el = {
    navSafe: q("nav-safe") || document.querySelector('.nav-item[data-tab="safe"]'),
    pinTrigger: q("safe-pin-trigger"),
    setup: q("safe-setup"),
    recovery: q("safe-recovery"),
    locked: q("safe-locked"),
    open: q("safe-open"),
    chip: q("safe-status-chip"),
    createPassword: q("safe-create-password"),
    createPassword2: q("safe-create-password2"),
    createBtn: q("safe-create-btn"),
    createMsg: q("safe-create-msg"),
    recoveryCode: q("safe-recovery-code"),
    recoveryCopy: q("safe-recovery-copy"),
    recoveryDownload: q("safe-recovery-download"),
    recoveryAck: q("safe-recovery-ack"),
    recoveryContinue: q("safe-recovery-continue"),
    recoveryMsg: q("safe-recovery-msg"),
    unlockPassword: q("safe-unlock-password"),
    unlockBtn: q("safe-unlock-btn"),
    unlockMsg: q("safe-unlock-msg"),
    recoverToggle: q("safe-recover-toggle"),
    recoverFields: q("safe-recover-fields"),
    recoverCode: q("safe-recover-code"),
    recoverPassword: q("safe-recover-password"),
    recoverBtn: q("safe-recover-btn"),
    recoverMsg: q("safe-recover-msg"),
    addPath: q("safe-add-path"),
    pickFile: q("safe-pick-file"),
    addFolder: q("safe-add-folder"),
    addBtn: q("safe-add-btn"),
    lockBtn: q("safe-lock-btn"),
    addMsg: q("safe-add-msg"),
    list: q("safe-list"),
    autoMinutes: q("safe-auto-minutes"),
    autoSave: q("safe-auto-save"),
    pinCurrentWrap: q("safe-pin-current-wrap"),
    pinCurrent: q("safe-pin-current"),
    pinNew: q("safe-pin-new"),
    pinSetBtn: q("safe-pin-set-btn"),
    hideToggle: q("safe-hide-toggle"),
    settingsMsg: q("safe-settings-msg"),
    pinModal: q("safe-pin-modal"),
    pinTitle: q("safe-pin-title"),
    pinInput: q("safe-pin-input"),
    pinMsg: q("safe-pin-msg"),
    pinOk: q("safe-pin-ok"),
    pinCancel: q("safe-pin-cancel"),
  };

  let status = null;
  let safeRevealed = false;
  let pendingRecovery = "";
  let pinResolver = null;

  function setMsg(node, text) {
    if (node) node.textContent = text || "";
  }

  function applyVisibility() {
    const hidden = !!(status && status.hidden) || !!(window.__settings && window.__settings.safe_hidden);
    const showNav = !hidden || safeRevealed;
    if (el.navSafe) el.navSafe.hidden = !showNav;
    if (el.pinTrigger) el.pinTrigger.hidden = !hidden || safeRevealed;
    if (!showNav && view.classList.contains("active")) {
      const fallback = document.querySelector('.nav-item[data-tab="rules"]');
      if (fallback) fallback.click();
    }
  }

  function formatSize(n) {
    const b = Number(n) || 0;
    if (b < 1024) return b + " Б";
    if (b < 1024 * 1024) return (b / 1024).toFixed(1).replace(".0", "") + " КБ";
    if (b < 1024 * 1024 * 1024) return (b / (1024 * 1024)).toFixed(1).replace(".0", "") + " МБ";
    return (b / (1024 * 1024 * 1024)).toFixed(2) + " ГБ";
  }
  function formatDate(ts) {
    try { return new Date((Number(ts) || 0) * 1000).toLocaleDateString("ru-RU"); } catch (_) { return ""; }
  }

  function renderList(items) {
    if (!el.list) return;
    el.list.innerHTML = "";
    if (!items || !items.length) {
      el.list.innerHTML = '<li class="caption">Сейф пуст — добавьте первый файл.</li>';
      return;
    }
    items.forEach((it) => {
      const li = document.createElement("li");
      li.className = "safe-item";
      const info = document.createElement("div");
      info.className = "safe-item-info";
      const title = document.createElement("div");
      if (it.folder) {
        const f = document.createElement("span");
        f.className = "safe-folder";
        f.textContent = "📁 " + it.folder + " /";
        title.appendChild(f);
      }
      const nm = document.createElement("b");
      nm.textContent = it.name;
      title.appendChild(nm);
      info.appendChild(title);
      const meta = document.createElement("span");
      meta.className = "caption";
      meta.textContent = formatSize(it.size) + " · добавлен " + formatDate(it.added_at);
      info.appendChild(meta);
      li.appendChild(info);

      const actions = document.createElement("div");
      actions.className = "safe-actions";
      const mk = (label, cls, fn) => {
        const b = document.createElement("button");
        b.className = "btn btn-mini " + (cls || "");
        b.textContent = label;
        b.addEventListener("click", fn);
        actions.appendChild(b);
        return b;
      };
      mk("Извлечь", "btn-primary", async () => {
        let dest;
        try {
          dest = await invoke("cmd_safe_pick_folder");
        } catch (e) {
          if (String(e) !== "Выбор отменён") setMsg(el.addMsg, String(e));
          return;
        }
        if (!dest) return;
        setMsg(el.addMsg, "Извлекаю файл…");
        try {
          const out = await invoke("cmd_safe_extract", { id: it.id, dest });
          setMsg(el.addMsg, "Извлечено: " + out);
        } catch (e) {
          setMsg(el.addMsg, "Ошибка извлечения: " + String(e));
        }
      });
      mk("Удалить", "", async () => {
        if (!window.confirm("Удалить «" + it.name + "» из сейфа без возможности восстановления?")) return;
        try {
          const items2 = await invoke("cmd_safe_delete", { id: it.id });
          renderList(items2 || []);
          setMsg(el.addMsg, "Файл удалён из сейфа");
        } catch (e) {
          setMsg(el.addMsg, "Ошибка удаления: " + String(e));
        }
      });
      li.appendChild(actions);
      el.list.appendChild(li);
    });
  }

  async function loadList() {
    try {
      const items = await invoke("cmd_safe_list");
      renderList(items || []);
    } catch (e) {
      const s = String(e);
      if (s.includes("заблокирован")) {
        await loadStatus();
      } else {
        setMsg(el.addMsg, s);
      }
    }
  }

  async function loadStatus() {
    let st;
    try {
      st = await invoke("cmd_safe_status");
    } catch (e) {
      return;
    }
    status = st;
    if (window.__settings) window.__settings.safe_hidden = !!st.hidden;
    applyVisibility();

    const showRecovery = !!pendingRecovery;
    const showSetup = !st.initialized;
    const showLocked = st.initialized && !st.unlocked;
    const showOpen = st.unlocked && !showRecovery;
    if (el.setup) el.setup.hidden = !(showSetup && !showRecovery);
    if (el.recovery) el.recovery.hidden = !showRecovery;
    if (el.locked) el.locked.hidden = !showLocked;
    if (el.open) el.open.hidden = !showOpen;
    if (el.chip) {
      el.chip.textContent = st.unlocked ? "Открыт" : st.initialized ? "Заблокирован" : "Не создан";
      el.chip.className = "chip" + (st.unlocked ? " chip-teal" : "");
    }
    if (el.autoMinutes && document.activeElement !== el.autoMinutes) el.autoMinutes.value = st.auto_lock_minutes;
    if (el.hideToggle) el.hideToggle.checked = !!st.hidden;
    if (el.pinCurrentWrap) el.pinCurrentWrap.hidden = !st.has_pin;
    if (showOpen) await loadList();
    if (showLocked && el.unlockPassword) setTimeout(() => el.unlockPassword.focus(), 40);
  }

  function closePin(value) {
    if (el.pinModal) el.pinModal.hidden = true;
    const r = pinResolver;
    pinResolver = null;
    if (r) r(value);
  }
  function askPin(title) {
    return new Promise((resolve) => {
      pinResolver = resolve;
      if (el.pinTitle) el.pinTitle.textContent = title || "Введите PIN";
      if (el.pinInput) el.pinInput.value = "";
      if (el.pinMsg) el.pinMsg.textContent = "";
      if (el.pinModal) el.pinModal.hidden = false;
      if (el.pinInput) setTimeout(() => el.pinInput.focus(), 40);
    });
  }

  if (el.pinOk) el.pinOk.addEventListener("click", async () => {
    const pin = (el.pinInput ? el.pinInput.value : "").trim();
    if (!pin) { setMsg(el.pinMsg, "Введите PIN"); return; }
    el.pinOk.disabled = true;
    try {
      const ok = await invoke("cmd_safe_verify_pin", { pin });
      if (ok) closePin(pin);
      else setMsg(el.pinMsg, "Неверный PIN");
    } catch (e) {
      setMsg(el.pinMsg, "Ошибка проверки PIN");
    } finally {
      el.pinOk.disabled = false;
    }
  });
  if (el.pinCancel) el.pinCancel.addEventListener("click", () => closePin(null));
  if (el.pinInput) el.pinInput.addEventListener("keydown", (e) => {
    if (e.key === "Enter") { e.preventDefault(); if (el.pinOk) el.pinOk.click(); }
    if (e.key === "Escape") { e.preventDefault(); closePin(null); }
  });
  if (el.pinModal) el.pinModal.addEventListener("click", (e) => {
    if (e.target === el.pinModal) closePin(null);
  });

  if (el.pinTrigger) el.pinTrigger.addEventListener("click", async () => {
    const pin = await askPin("Введите PIN для открытия раздела «Сейф»");
    if (!pin) return;
    safeRevealed = true;
    if (el.navSafe) el.navSafe.hidden = false;
    applyVisibility();
    await loadStatus();
    if (el.navSafe) el.navSafe.click();
  });

  if (el.createBtn) el.createBtn.addEventListener("click", async () => {
    const p1 = el.createPassword ? el.createPassword.value : "";
    const p2 = el.createPassword2 ? el.createPassword2.value : "";
    setMsg(el.createMsg, "");
    if (p1.length < 8) { setMsg(el.createMsg, "Пароль сейфа должен быть не короче 8 символов"); return; }
    if (p1 !== p2) { setMsg(el.createMsg, "Пароли не совпадают"); return; }
    el.createBtn.disabled = true;
    try {
      const res = await invoke("cmd_safe_create", { password: p1 });
      pendingRecovery = res.recovery_code || "";
      if (el.createPassword) el.createPassword.value = "";
      if (el.createPassword2) el.createPassword2.value = "";
      if (el.recoveryCode) el.recoveryCode.textContent = pendingRecovery;
      if (el.recoveryAck) el.recoveryAck.checked = false;
      if (el.recoveryContinue) el.recoveryContinue.disabled = true;
      setMsg(el.recoveryMsg, "");
      await loadStatus();
    } catch (e) {
      setMsg(el.createMsg, String(e));
    } finally {
      el.createBtn.disabled = false;
    }
  });

  if (el.recoveryCopy) el.recoveryCopy.addEventListener("click", async () => {
    try {
      await navigator.clipboard.writeText(pendingRecovery);
      setMsg(el.recoveryMsg, "Код восстановления скопирован в буфер");
    } catch (_) {
      setMsg(el.recoveryMsg, "Не удалось скопировать — выделите код вручную");
    }
  });
  if (el.recoveryDownload) el.recoveryDownload.addEventListener("click", () => {
    const text = "DeskPilot Safe — код восстановления\n\n" + pendingRecovery +
      "\n\nХраните этот код отдельно от пароля. Без него при забытом пароле данные будут потеряны.\n";
    const blob = new Blob([text], { type: "text/plain;charset=utf-8" });
    const a = document.createElement("a");
    a.href = URL.createObjectURL(blob);
    a.download = "deskpilot-safe-recovery.txt";
    document.body.appendChild(a);
    a.click();
    a.remove();
    setTimeout(() => URL.revokeObjectURL(a.href), 1000);
    setMsg(el.recoveryMsg, "Файл с кодом восстановления сохранён");
  });
  if (el.recoveryAck) el.recoveryAck.addEventListener("change", () => {
    if (el.recoveryContinue) el.recoveryContinue.disabled = !el.recoveryAck.checked;
  });
  if (el.recoveryContinue) el.recoveryContinue.addEventListener("click", async () => {
    if (!el.recoveryAck || !el.recoveryAck.checked) return;
    pendingRecovery = "";
    await loadStatus();
  });

  async function doUnlock() {
    const p = el.unlockPassword ? el.unlockPassword.value : "";
    if (!p) { setMsg(el.unlockMsg, "Введите пароль сейфа"); return; }
    setMsg(el.unlockMsg, "");
    el.unlockBtn.disabled = true;
    try {
      await invoke("cmd_safe_unlock", { password: p });
      if (el.unlockPassword) el.unlockPassword.value = "";
      await loadStatus();
    } catch (e) {
      setMsg(el.unlockMsg, String(e));
    } finally {
      if (el.unlockBtn) el.unlockBtn.disabled = false;
    }
  }
  if (el.unlockBtn) el.unlockBtn.addEventListener("click", doUnlock);
  if (el.unlockPassword) el.unlockPassword.addEventListener("keydown", (e) => {
    if (e.key === "Enter") { e.preventDefault(); doUnlock(); }
  });

  if (el.recoverToggle) el.recoverToggle.addEventListener("click", () => {
    if (el.recoverFields) el.recoverFields.hidden = !el.recoverFields.hidden;
  });
  if (el.recoverBtn) el.recoverBtn.addEventListener("click", async () => {
    const code = el.recoverCode ? el.recoverCode.value.trim() : "";
    const p = el.recoverPassword ? el.recoverPassword.value : "";
    setMsg(el.recoverMsg, "");
    if (!code) { setMsg(el.recoverMsg, "Введите код восстановления"); return; }
    if (p.length < 8) { setMsg(el.recoverMsg, "Новый пароль должен быть не короче 8 символов"); return; }
    el.recoverBtn.disabled = true;
    try {
      await invoke("cmd_safe_recover", { code, password: p });
      if (el.recoverCode) el.recoverCode.value = "";
      if (el.recoverPassword) el.recoverPassword.value = "";
      if (el.recoverFields) el.recoverFields.hidden = true;
      await loadStatus();
    } catch (e) {
      setMsg(el.recoverMsg, String(e));
    } finally {
      el.recoverBtn.disabled = false;
    }
  });

  if (el.pickFile) el.pickFile.addEventListener("click", async () => {
    try {
      const p = await invoke("cmd_safe_pick_file");
      if (el.addPath && p) el.addPath.value = p;
    } catch (e) {
      if (String(e) !== "Выбор отменён") setMsg(el.addMsg, String(e));
    }
  });
  if (el.addBtn) el.addBtn.addEventListener("click", async () => {
    const path = el.addPath ? el.addPath.value.trim() : "";
    if (!path) { setMsg(el.addMsg, "Укажите путь к файлу"); return; }
    const folder = el.addFolder ? el.addFolder.value.trim() : "";
    setMsg(el.addMsg, "Шифрую и переношу файл в сейф…");
    el.addBtn.disabled = true;
    try {
      const items = await invoke("cmd_safe_add", { path, folder: folder || null });
      if (el.addPath) el.addPath.value = "";
      renderList(items || []);
      setMsg(el.addMsg, "Файл зашифрован и перенесён в сейф, оригинал удалён");
    } catch (e) {
      setMsg(el.addMsg, String(e));
    } finally {
      el.addBtn.disabled = false;
    }
  });
  if (el.lockBtn) el.lockBtn.addEventListener("click", async () => {
    try { await invoke("cmd_safe_lock"); } catch (_) {}
    pendingRecovery = "";
    await loadStatus();
  });

  if (el.autoSave) el.autoSave.addEventListener("click", async () => {
    const m = parseInt(el.autoMinutes ? el.autoMinutes.value : "5", 10) || 5;
    try {
      status = await invoke("cmd_safe_set_auto_lock", { minutes: m });
      if (el.autoMinutes) el.autoMinutes.value = status.auto_lock_minutes;
      setMsg(el.settingsMsg, "Автоблокировка: " + status.auto_lock_minutes + " мин");
    } catch (e) {
      setMsg(el.settingsMsg, String(e));
    }
  });
  if (el.pinSetBtn) el.pinSetBtn.addEventListener("click", async () => {
    const cur = el.pinCurrent ? el.pinCurrent.value : "";
    const next = el.pinNew ? el.pinNew.value.trim() : "";
    try {
      status = await invoke("cmd_safe_pin_set", { current: cur || null, next });
      if (el.pinCurrent) el.pinCurrent.value = "";
      if (el.pinNew) el.pinNew.value = "";
      if (el.pinCurrentWrap) el.pinCurrentWrap.hidden = !status.has_pin;
      setMsg(el.settingsMsg, status.has_pin ? "PIN установлен" : "PIN удалён");
    } catch (e) {
      setMsg(el.settingsMsg, String(e));
    }
  });
  if (el.hideToggle) el.hideToggle.addEventListener("change", async () => {
    setMsg(el.settingsMsg, "");
    if (el.hideToggle.checked) {
      try {
        status = await invoke("cmd_safe_set_hidden", { hidden: true });
        if (window.__settings) window.__settings.safe_hidden = true;
        safeRevealed = false;
        applyVisibility();
        setMsg(el.settingsMsg, "Раздел «Сейф» скрыт. Открывается по PIN.");
      } catch (e) {
        el.hideToggle.checked = false;
        setMsg(el.settingsMsg, String(e));
      }
    } else {
      const pin = await askPin("Введите PIN, чтобы показать раздел «Сейф»");
      if (!pin) { el.hideToggle.checked = true; return; }
      try {
        status = await invoke("cmd_safe_set_hidden", { hidden: false, pin });
        safeRevealed = true;
        if (window.__settings) window.__settings.safe_hidden = false;
        applyVisibility();
        setMsg(el.settingsMsg, "Раздел «Сейф» снова показан.");
      } catch (e) {
        el.hideToggle.checked = true;
        setMsg(el.settingsMsg, String(e));
      }
    }
  });

  const ev = T.event;
  if (ev && ev.listen) {
    ev.listen("safe-locked", async () => {
      pendingRecovery = "";
      if (status && status.hidden) safeRevealed = false;
      await loadStatus();
    });
  }

  // При старте учитываем сохранённую настройку скрытия до ответа backend.
  if (window.__settings && window.__settings.safe_hidden) {
    if (el.navSafe) el.navSafe.hidden = true;
    if (el.pinTrigger) el.pinTrigger.hidden = false;
  }
  loadStatus();
})();
