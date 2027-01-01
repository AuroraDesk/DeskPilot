(() => {
  "use strict";
  const params = new URLSearchParams(location.search);
  if (params.get("palette") === "1" || params.get("mini") === "1" || params.get("downloadcheck") === "1") return;
  const T = window.__TAURI__;
  if (!T || !T.core) return;
  const invoke = (cmd, args) => T.core.invoke(cmd, args || {});
  // Строгий вызов: ошибки backend не проглатываются, а показываются пользователю.
  const invokeStrict = (cmd, args) => T.core.invoke(cmd, args || {});
  const q = (id) => document.getElementById(id);
  const esc = (s) => String(s == null ? "" : s)
    .replace(/&/g, "&amp;").replace(/</g, "&lt;").replace(/>/g, "&gt;")
    .replace(/"/g, "&quot;").replace(/'/g, "&#39;");
  const arr = (x) => Array.isArray(x) ? x : (x ? [x] : []);
  const bytes = (n) => {
    const b = Number(n) || 0;
    if (b < 1024) return b + " Б";
    if (b < 1024 * 1024) return (b / 1024).toFixed(1).replace(".0", "") + " КБ";
    if (b < 1024 * 1024 * 1024) return (b / (1024 * 1024)).toFixed(1).replace(".0", "") + " МБ";
    return (b / (1024 * 1024 * 1024)).toFixed(2) + " ГБ";
  };
  if (!q("view-optimization")) return;

  function status(msg) { const el = q("opt-status-chip"); if (el) el.textContent = msg; }
  function msg(id, text) { const el = q(id); if (el) el.textContent = text || ""; }

  // ---------- Автозагрузка ----------
  async function loadStartup() {
    const list = q("opt-startup-list");
    if (!list) return;
    list.innerHTML = '<li class="caption">Загружаю…</li>';
    try {
      const items = arr(await invoke("cmd_opt_startup_list"));
      if (!items.length) { list.innerHTML = '<li class="caption">Записи автозагрузки не найдены.</li>'; return; }
      list.innerHTML = "";
      items.forEach((it) => {
        const li = document.createElement("li");
        li.className = "opt-row";
        const main = document.createElement("div");
        main.className = "opt-row-main";
        main.innerHTML = "<b>" + esc(it.name) + "</b>" + (it.enabled ? "" : ' <span class="opt-sub">(отключено)</span>') +
          '<div class="opt-sub">' + esc(it.location) + " · " + esc(it.command) + "</div>";
        const actions = document.createElement("div");
        actions.className = "opt-actions";
        const b = document.createElement("button");
        b.className = "btn btn-mini";
        b.textContent = it.enabled ? "Отключить" : "Включить";
        if (it.enabled && !it.managed) b.title = "Для этой записи могут понадобиться права администратора";
        b.addEventListener("click", async () => {
          b.disabled = true;
          try {
            await invoke("cmd_opt_startup_set", { id: it.id, enabled: !it.enabled });
            await loadStartup();
          } catch (e) {
            status("Ошибка");
            window.alert(String(e));
            b.disabled = false;
          }
        });
        actions.appendChild(b);
        li.appendChild(main);
        li.appendChild(actions);
        list.appendChild(li);
      });
    } catch (e) {
      list.innerHTML = '<li class="error">' + esc(String(e)) + "</li>";
    }
  }
  if (q("opt-startup-refresh")) q("opt-startup-refresh").addEventListener("click", loadStartup);
  if (q("opt-startup-pick")) q("opt-startup-pick").addEventListener("click", async () => {
    try {
      const p = await invoke("cmd_opt_startup_pick");
      if (p && q("opt-startup-path")) q("opt-startup-path").value = p;
      msg("opt-startup-msg", "");
    } catch (e) {
      if (String(e) !== "Выбор отменён") msg("opt-startup-msg", String(e));
    }
  });
  if (q("opt-startup-add")) q("opt-startup-add").addEventListener("click", async () => {
    const input = q("opt-startup-path");
    const path = ((input && input.value) || "").trim();
    if (!path) {
      msg("opt-startup-msg", "Укажите путь к приложению или выберите файл кнопкой «Обзор…»");
      return;
    }
    const btn = q("opt-startup-add");
    btn.disabled = true;
    try {
      await invokeStrict("cmd_opt_startup_add", { path });
      msg("opt-startup-msg", "Приложение добавлено в автозагрузку.");
      if (input) input.value = "";
      status("Готово");
      await loadStartup();
    } catch (e) {
      msg("opt-startup-msg", "Не удалось добавить: " + String(e));
      status("Ошибка");
    } finally {
      btn.disabled = false;
    }
  });

  // ---------- Очистка ----------
  let cleanCats = [];
  async function scanCleanup(keepMsg) {
    const list = q("opt-clean-list");
    if (!list) return;
    list.innerHTML = '<li class="caption">Сканирую…</li>';
    if (!keepMsg) msg("opt-clean-msg", "");
    try {
      cleanCats = arr(await invoke("cmd_opt_cleanup_scan"));
      list.innerHTML = "";
      cleanCats.forEach((c, i) => {
        const li = document.createElement("li");
        li.className = "opt-row";
        li.innerHTML = '<label class="opt-check"><input type="checkbox" data-clean-idx="' + i + '" ' + (c.bytes > 0 ? "checked" : "") + ' /><span class="opt-row-main"><b>' +
          esc(c.name) + '</b><div class="opt-sub">' + bytes(c.bytes) + " · файлов: " + (c.files || 0) + "</div></span></label>";
        list.appendChild(li);
      });
      if (!cleanCats.length) list.innerHTML = '<li class="caption">Категории не найдены.</li>';
    } catch (e) {
      list.innerHTML = '<li class="error">' + esc(String(e)) + "</li>";
    }
  }
  if (q("opt-clean-scan")) q("opt-clean-scan").addEventListener("click", scanCleanup);
  if (q("opt-clean-apply")) q("opt-clean-apply").addEventListener("click", async () => {
    const ids = [];
    document.querySelectorAll("[data-clean-idx]").forEach((cb) => {
      if (cb.checked) {
        const c = cleanCats[Number(cb.dataset.cleanIdx)];
        if (c) ids.push(c.id);
      }
    });
    if (!ids.length) { msg("opt-clean-msg", "Выберите хотя бы одну категорию"); return; }
    if (!window.confirm("Очистить выбранные категории? Файлы, которые используются системой, будут пропущены.")) return;
    const btn = q("opt-clean-apply");
    btn.disabled = true;
    try {
      const res = await invokeStrict("cmd_opt_cleanup_apply", { categories: ids });
      await scanCleanup(true);
      const errs = arr(res && res.errors);
      msg("opt-clean-msg", "Удалено файлов: " + (res.removed || 0) + ", освобождено: " + bytes(res.freed_bytes || 0) + ", пропущено: " + (res.skipped || 0) +
        (errs.length ? " · ошибок: " + errs.length + " (" + errs[0] + ")" : ""));
    } catch (e) {
      msg("opt-clean-msg", "Ошибка очистки: " + String(e));
    } finally {
      btn.disabled = false;
    }
  });

  // ---------- Анализ диска ----------
  if (q("opt-disk-scan")) q("opt-disk-scan").addEventListener("click", async () => {
    const root = (q("opt-disk-root").value || "").trim();
    const box = q("opt-disk-result");
    box.innerHTML = '<p class="caption">Сканирую диск, это может занять до минуты…</p>';
    try {
      const r = await invoke("cmd_opt_disk_scan", { root: root || null });
      const folders = arr(r.top_folders).map((f) => '<div class="opt-row"><span>' + esc(f.name || "(корень)") + '</span><b>' + bytes(f.bytes) + "</b></div>").join("");
      const files = arr(r.largest_files).map((f) => '<div class="opt-row"><span class="opt-row-main">' + esc(f.path) + '</span><b>' + bytes(f.size) + "</b></div>").join("");
      box.innerHTML = '<p class="caption">Всего: <b>' + bytes(r.total_bytes) + "</b> · " + esc(r.root) + "</p>" +
        '<div class="opt-sub" style="margin-top:8px">Топ папок</div>' + (folders || '<div class="caption">Нет данных</div>') +
        '<div class="opt-sub" style="margin-top:8px">Самые большие файлы</div>' + (files || '<div class="caption">Нет данных</div>');
    } catch (e) {
      box.innerHTML = '<p class="error">' + esc(String(e)) + "</p>";
    }
  });

  // ---------- Дубликаты ----------
  if (q("opt-dup-pick")) q("opt-dup-pick").addEventListener("click", async () => {
    try {
      const dir = await invoke("cmd_safe_pick_folder");
      if (dir) q("opt-dup-root").value = dir;
    } catch (e) {
      if (String(e) !== "Выбор отменён") msg("opt-clean-msg", String(e));
    }
  });
  if (q("opt-dup-scan")) q("opt-dup-scan").addEventListener("click", async () => {
    const box = q("opt-dup-result");
    const root = (q("opt-dup-root").value || "").trim();
    const minKb = parseInt(q("opt-dup-min").value, 10) || 100;
    box.innerHTML = '<p class="caption">Ищу одинаковые файлы…</p>';
    try {
      const r = await invoke("cmd_opt_duplicates_scan", { root: root || null, minKb });
      const groups = arr(r.groups);
      if (!groups.length) { box.innerHTML = '<p class="caption">Дубликаты не найдены.</p>'; return; }
      box.innerHTML = '<p class="caption">Найдено групп: ' + groups.length + " · можно освободить до <b>" + bytes(r.total_wasted) + "</b></p>";
      groups.forEach((g) => {
        const div = document.createElement("div");
        div.className = "opt-row";
        div.style.flexDirection = "column";
        div.style.alignItems = "stretch";
        const head = document.createElement("div");
        head.className = "opt-row";
        head.innerHTML = '<span><b>' + bytes(g.size) + "</b> × " + g.files.length + '</span>';
        const btn = document.createElement("button");
        btn.className = "btn btn-mini";
        btn.textContent = "Удалить лишние в корзину";
        btn.addEventListener("click", async () => {
          if (!window.confirm("Переместить " + (g.files.length - 1) + " дубликат(ов) в корзину? Первый файл останется.")) return;
          try {
            const res = await invoke("cmd_opt_duplicates_delete", { paths: g.files.slice(1) });
            msg("opt-clean-msg", "Перемещено в корзину: " + (res.deleted || 0));
            await q("opt-dup-scan").click();
          } catch (e) { msg("opt-clean-msg", String(e)); }
        });
        head.appendChild(btn);
        div.appendChild(head);
        g.files.forEach((f) => {
          const row = document.createElement("div");
          row.className = "opt-sub";
          row.textContent = f;
          div.appendChild(row);
        });
        box.appendChild(div);
      });
    } catch (e) {
      box.innerHTML = '<p class="error">' + esc(String(e)) + "</p>";
    }
  });

  // ---------- Процессы ----------
  async function loadProcesses() {
    const box = q("opt-proc-result");
    if (!box) return;
    box.innerHTML = '<p class="caption">Загружаю…</p>';
    try {
      const list = arr(await invoke("cmd_opt_processes"));
      box.innerHTML = "";
      list.forEach((p) => {
        const row = document.createElement("div");
        row.className = "opt-row";
        const main = document.createElement("div");
        main.className = "opt-row-main";
        main.innerHTML = "<b>" + esc(p.ProcessName) + "</b> <span class=\"opt-sub\">PID " + esc(p.Id) + " · CPU " + esc(p.CpuSec) + " с · ОЗУ " + esc(p.WorkingSetMB) + " МБ</span>";
        const btn = document.createElement("button");
        btn.className = "btn btn-mini";
        btn.textContent = "Завершить";
        btn.addEventListener("click", async () => {
          if (!window.confirm("Завершить процесс " + p.ProcessName + " (PID " + p.Id + ")?")) return;
          btn.disabled = true;
          try {
            await invokeStrict("cmd_opt_process_kill", { pid: p.Id });
            await loadProcesses();
          } catch (e) {
            btn.disabled = false;
            window.alert("Не удалось завершить процесс: " + String(e));
          }
        });
        row.appendChild(main);
        row.appendChild(btn);
        box.appendChild(row);
      });
      if (!list.length) box.innerHTML = '<p class="caption">Процессы не найдены.</p>';
    } catch (e) { box.innerHTML = '<p class="error">' + esc(String(e)) + "</p>"; }
  }
  if (q("opt-proc-refresh")) q("opt-proc-refresh").addEventListener("click", loadProcesses);

  // ---------- Задачи и службы ----------
  if (q("opt-tasks-scan")) q("opt-tasks-scan").addEventListener("click", async () => {
    const box = q("opt-tasks-result");
    box.innerHTML = '<p class="caption">Загружаю…</p>';
    try {
      const r = await invoke("cmd_opt_autostart_analysis");
      const tasks = arr(r.tasks), services = arr(r.services);
      const taskHtml = tasks.map((t) => '<div class="opt-row"><span class="opt-row-main">' + esc(t.TaskName) + ' <span class="opt-sub">' + esc(t.TaskPath) + '</span></span><span class="opt-sub">' + esc(t.State) + "</span></div>").join("");
      const svcHtml = services.map((s) => '<div class="opt-row"><span class="opt-row-main">' + esc(s.DisplayName || s.Name) + '</span><span class="opt-sub">' + esc(s.State) + "</span></div>").join("");
      box.innerHTML = '<div class="opt-sub">Задачи планировщика (' + tasks.length + ")</div>" + (taskHtml || '<div class="caption">Нет сторонних задач</div>') +
        '<div class="opt-sub" style="margin-top:8px">Автоматические службы (' + services.length + ")</div>" + (svcHtml || '<div class="caption">Нет данных</div>');
    } catch (e) { box.innerHTML = '<p class="error">' + esc(String(e)) + "</p>"; }
  });

  // ---------- Здоровье диска ----------
  if (q("opt-health-scan")) q("opt-health-scan").addEventListener("click", async () => {
    const box = q("opt-health-result");
    box.innerHTML = '<p class="caption">Проверяю…</p>';
    try {
      const r = await invoke("cmd_opt_disk_health");
      const vols = arr(r.volumes).map((v) => '<div class="opt-row"><span>' + esc(v.Drive) + ": " + esc(v.Label || v.FS) + '</span><span class="opt-sub">' + esc(v.FreeGB) + " / " + esc(v.SizeGB) + " ГБ · " + esc(v.Health) + "</span></div>").join("");
      const disks = arr(r.disks).map((d) => '<div class="opt-row"><span>' + esc(d.Name) + '</span><span class="opt-sub">' + esc(d.Media) + " · " + esc(d.SizeGB) + " ГБ · " + esc(d.Health) + " · " + esc(d.Status) + "</span></div>").join("");
      const pf = arr(r.pagefile).map((p) => '<div class="opt-row"><span>' + esc(p.Name) + '</span><span class="opt-sub">выделено ' + esc(p.AllocatedMB) + " МБ · используется " + esc(p.CurrentMB) + " МБ</span></div>").join("");
      box.innerHTML = '<div class="opt-sub">Тома</div>' + (vols || '<div class="caption">Нет данных</div>') +
        '<div class="opt-sub" style="margin-top:8px">Диски</div>' + (disks || '<div class="caption">Нет данных</div>') +
        '<div class="opt-sub" style="margin-top:8px">Файл подкачки</div>' + (pf || '<div class="caption">Нет данных</div>') +
        '<div class="opt-sub" style="margin-top:8px">TRIM</div><pre class="opt-pre">' + esc(r.trim || "") + "</pre>";
    } catch (e) { box.innerHTML = '<p class="error">' + esc(String(e)) + "</p>"; }
  });

  // ---------- Время загрузки ----------
  if (q("opt-boot-scan")) q("opt-boot-scan").addEventListener("click", async () => {
    const box = q("opt-boot-result");
    box.innerHTML = '<p class="caption">Читаю журнал…</p>';
    try {
      const r = await invoke("cmd_opt_boot_report");
      const ev = arr(r.events).map((e) => '<div class="opt-row"><div class="opt-row-main">' + esc(e.Message) + '<div class="opt-sub">' + esc(e.Time) + "</div></div></div>").join("");
      box.innerHTML = '<p class="caption">Последняя загрузка: <b>' + esc(r.last_boot || "—") + "</b> · аптайм " + esc(r.uptime_minutes || 0) + " мин</p>" +
        (ev || '<p class="caption">Записей о медленной загрузке не найдено.</p>');
    } catch (e) { box.innerHTML = '<p class="error">' + esc(String(e)) + "</p>"; }
  });

  // ---------- Питание и эффекты ----------
  async function loadPower() {
    const box = q("opt-power-plans");
    if (!box) return;
    try {
      const info = await invoke("cmd_opt_power_info");
      box.innerHTML = "";
      arr(info.plans).forEach((p) => {
        const b = document.createElement("button");
        b.className = "btn btn-mini" + (p.Active ? " btn-primary" : "");
        b.textContent = p.Name;
        b.addEventListener("click", async () => {
          try { await invoke("cmd_opt_power_set", { guid: p.Guid }); msg("opt-power-msg", "Схема питания: " + p.Name); await loadPower(); }
          catch (e) { msg("opt-power-msg", String(e)); }
        });
        box.appendChild(b);
      });
      if (q("opt-anim-toggle")) q("opt-anim-toggle").checked = !!info.animations;
      if (q("opt-trans-toggle")) q("opt-trans-toggle").checked = !!info.transparency;
    } catch (e) { box.innerHTML = '<p class="error">' + esc(String(e)) + "</p>"; }
  }
  if (q("opt-effects-save")) q("opt-effects-save").addEventListener("click", async () => {
    try {
      await invoke("cmd_opt_visual_set", {
        animations: q("opt-anim-toggle").checked,
        transparency: q("opt-trans-toggle").checked,
      });
      msg("opt-power-msg", "Эффекты применены. Некоторые изменения Windows может применить после перезахода в систему.");
    } catch (e) { msg("opt-power-msg", String(e)); }
  });

  // ---------- Программы ----------
  async function loadPrograms() {
    const box = q("opt-programs-result");
    if (!box) return;
    box.innerHTML = '<p class="caption">Загружаю список программ…</p>';
    try {
      const list = arr(await invoke("cmd_opt_programs_list"));
      box.innerHTML = "";
      list.forEach((p) => {
        const row = document.createElement("div");
        row.className = "opt-row";
        const main = document.createElement("div");
        main.className = "opt-row-main";
        main.innerHTML = "<b>" + esc(p.DisplayName) + "</b> <span class=\"opt-sub\">" + esc(p.DisplayVersion || "") + (p.Publisher ? " · " + esc(p.Publisher) : "") + "</span>";
        const actions = document.createElement("div");
        actions.className = "opt-actions";
        const b = document.createElement("button");
        b.className = "btn btn-mini";
        b.textContent = "Удалить";
        b.disabled = !p.UninstallString;
        b.addEventListener("click", async () => {
          if (!window.confirm("Запустить штатное удаление «" + p.DisplayName + "»?")) return;
          b.disabled = true;
          try {
            await invokeStrict("cmd_opt_program_uninstall", { command: p.UninstallString });
            msg("opt-programs-msg", "Запущен деинсталлятор: " + p.DisplayName + ". Завершите удаление в открывшемся окне.");
          } catch (e) {
            msg("opt-programs-msg", "Ошибка удаления: " + String(e));
          } finally {
            b.disabled = false;
          }
        });
        const b2 = document.createElement("button");
        b2.className = "btn btn-mini";
        b2.textContent = "Остатки";
        b2.addEventListener("click", async () => {
          try {
            const r = await invoke("cmd_opt_program_leftovers", { name: p.DisplayName || "" });
            const paths = arr(r.paths);
            msg("opt-programs-msg", paths.length ? "Возможные остатки: " + paths.join("; ") : "Подходящих папок не найдено");
          } catch (e) { msg("opt-programs-msg", String(e)); }
        });
        actions.appendChild(b);
        actions.appendChild(b2);
        row.appendChild(main);
        row.appendChild(actions);
        box.appendChild(row);
      });
      if (!list.length) box.innerHTML = '<p class="caption">Программы не найдены.</p>';
    } catch (e) { box.innerHTML = '<p class="error">' + esc(String(e)) + "</p>"; }
  }
  if (q("opt-programs-refresh")) q("opt-programs-refresh").addEventListener("click", loadPrograms);

  // ---------- Плановое обслуживание ----------
  async function loadMaintenance() {
    try {
      const r = await invoke("cmd_opt_maintenance_info");
      if (q("opt-maint-enabled")) q("opt-maint-enabled").checked = !!r.enabled;
      if (q("opt-maint-days")) q("opt-maint-days").value = r.interval_days || 7;
      msg("opt-maint-msg", r.last_run ? "Последний запуск: " + new Date(r.last_run * 1000).toLocaleString("ru-RU") : "Обслуживание ещё не запускалось.");
    } catch (e) { msg("opt-maint-msg", String(e)); }
  }
  if (q("opt-maint-save")) q("opt-maint-save").addEventListener("click", async () => {
    try {
      const r = await invoke("cmd_opt_maintenance_set", {
        enabled: q("opt-maint-enabled").checked,
        days: parseInt(q("opt-maint-days").value, 10) || 7,
      });
      msg("opt-maint-msg", "Сохранено: " + (r.enabled ? "включено" : "выключено") + ", раз в " + r.interval_days + " дн.");
    } catch (e) { msg("opt-maint-msg", String(e)); }
  });
  if (q("opt-maint-run")) q("opt-maint-run").addEventListener("click", async () => {
    const btn = q("opt-maint-run");
    btn.disabled = true;
    msg("opt-maint-msg", "Выполняю безопасную очистку…");
    try {
      const r = await invoke("cmd_opt_maintenance_run");
      const res = r.result || {};
      msg("opt-maint-msg", "Готово: удалено " + (res.removed || 0) + " файлов, освобождено " + bytes(res.freed_bytes || 0));
    } catch (e) { msg("opt-maint-msg", String(e)); }
    finally { btn.disabled = false; }
  });

  // ---------- Профили оптимизации ----------
  async function loadProfiles() {
    try {
      const st = await invoke("cmd_opt_profile_status");
      const chip = q("opt-profile-chip");
      if (chip) chip.textContent = st.applied_label ? "Активен: " + st.applied_label : "Не выбран";
      const rb = q("opt-profile-rollback");
      if (rb) rb.disabled = !st.can_rollback;
      const cur = [];
      if (st.current_power_name) cur.push("схема питания «" + st.current_power_name + "»");
      cur.push("анимации " + (st.animations ? "вкл" : "выкл"));
      cur.push("прозрачность " + (st.transparency ? "вкл" : "выкл"));
      msg("opt-profile-msg", "Сейчас: " + cur.join(", ") + "." + (st.can_rollback ? " Есть сохранённое состояние для отката." : ""));
    } catch (e) { msg("opt-profile-msg", String(e)); }
  }
  const PROFILE_NAMES = { game: "Игровой", eco: "Энергосбережение", balanced: "Сбалансированный" };
  Object.keys(PROFILE_NAMES).forEach((id) => {
    const btn = q("opt-profile-" + id);
    if (!btn) return;
    btn.addEventListener("click", async () => {
      if (!window.confirm("Применить профиль «" + PROFILE_NAMES[id] + "»? Текущие схема питания и эффекты Windows будут сохранены для отката.")) return;
      btn.disabled = true;
      try {
        const st = await invokeStrict("cmd_opt_profile_apply", { profile: id });
        await loadPower();
        await loadProfiles();
        msg("opt-profile-msg", "Профиль «" + PROFILE_NAMES[id] + "» применён. Схема питания: «" + (st.current_power_name || "—") + "».");
      } catch (e) { msg("opt-profile-msg", "Ошибка: " + String(e)); }
      finally { btn.disabled = false; }
    });
  });
  if (q("opt-profile-rollback")) q("opt-profile-rollback").addEventListener("click", async () => {
    if (!window.confirm("Откатить изменения: вернуть схему питания и эффекты Windows, которые были до применения профиля?")) return;
    const btn = q("opt-profile-rollback");
    btn.disabled = true;
    try {
      const st = await invokeStrict("cmd_opt_profile_rollback");
      await loadPower();
      await loadProfiles();
      msg("opt-profile-msg", "Изменения откатаны: схема питания «" + (st.current_power_name || "—") + "».");
    } catch (e) { msg("opt-profile-msg", "Ошибка: " + String(e)); btn.disabled = false; }
  });

  // Первичная загрузка лёгких списков
  loadStartup();
  loadPower();
  loadMaintenance();
  loadProfiles();
})();
