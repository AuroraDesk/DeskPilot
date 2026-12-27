// DeskPilot 2 — фронтенд Tauri.
const tauri = window.__TAURI__;
const qs = new URLSearchParams(location.search);
const isPaletteWindow = qs.get("palette") === "1";
const isMiniWindow = qs.get("mini") === "1";
const isDownloadCheckWindow = qs.get("downloadcheck") === "1";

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
    const msg = cmd + ": " + (e && e.message ? e.message : String(e));
    window.__lastError = msg;
    try { if (tauri && tauri.core) tauri.core.invoke("cmd_client_log", { message: msg }).catch(() => {}); } catch (_) {}
    return null;
  }
}

// ======== Подсказки «?» возле функций ========
// Текст подсказки: id элемента → простое объяснение, что делает функция.
const DP_TIPS = {
  "search-input": "Быстрый поиск по файлам, программам, истории буфера и командам. Enter — открыть выбранное, стрелки — выбрать.",
  "add-rule": "Создать правило: какие файлы отбирать (например, .pdf) и что с ними делать — переместить в папку или переименовать с датой.",
  "run-rules": "Предпросмотр: показывает, какие файлы подойдут под правила, но ничего не перемещает.",
  "undo-last": "Отменить последнее действие из журнала: файл вернётся на прежнее место с прежним именем.",
  "undo-selected": "Отменить действия, отмеченные галочками в списке (сначала отменяется последнее).",
  "journal-active": "Показывать только те действия, которые ещё можно отменить.",
  "clip-clear": "Удалить всю историю буфера обмена, кроме закреплённых записей.",
  "clip-search": "Искать по истории буфера: по тексту, ссылке или имени файла.",
  "clip-add-snippet": "Добавить свой текст в историю и сразу закрепить его — удобно для часто вставляемых фраз.",
  "clean-temp": "Удалить временные файлы текущего пользователя (%TEMP%). Занятые программами файлы пропускаются.",
  "interval-hours": "Как часто автоматически запускать правила, в часах.",
  "save-interval": "Сохранить, как часто запускать правила.",
  "backup-days": "Как часто сохранять резервную копию базы данных, в днях.",
  "save-backup": "Сохранить, как часто делать резервную копию.",
  "profile-seg": "Готовые наборы оформления: нажмите — тема и цвета применятся сразу.",
  "hotkey-input": "Сочетание клавиш для вызова окна поиска из любой программы. Пример: Ctrl+Space.",
  "save-hotkey": "Запомнить новую горячую клавишу.",
  "theme-seg": "Тема приложения: тёмная, светлая или как в Windows.",
  "zoom-seg": "Размер интерфейса: чем больше процент, тем крупнее текст и кнопки.",
  "accent-seg": "Основной цвет кнопок, переключателей и выделений.",
  "reset-accent": "Вернуть цвет акцента из пресета. Свой цвет можно выбрать квадратиком слева или вписать код вида #2dd4bf в поле.",
  "reset-accent2": "Вернуть второй акцентный цвет (для градиента). Выберите квадратиком слева или впишите код #RRGGBB.",
  "reset-text": "Вернуть цвет текста по умолчанию. Выберите квадратиком слева или впишите код #RRGGBB.",
  "reset-bg": "Вернуть основной цвет фона окна. Выберите квадратиком слева или впишите код #RRGGBB.",
  "reset-bg2": "Вернуть второй цвет фона (низ градиента). Выберите квадратиком слева или впишите код #RRGGBB.",
  "bg-gradient-toggle": "Плавно переливать фон между двумя цветами. Выключите — фон станет однотонным.",
  "bg-angle": "Направление градиента фона: двигайте ползунок, чтобы повернуть переход цветов.",
  "reset-glow": "Вернуть цвет свечения из темы. Выберите квадратиком слева или впишите код #RRGGBB.",
  "glow-strength": "Яркость пятна света, которое следует за курсором. 0 — свечение выключено.",
  "cursor-seg": "Форма курсора внутри приложения: системная или своя — точка, кольцо, стрелка.",
  "reset-cursor": "Вернуть цвет курсора из темы. Выберите квадратиком слева или впишите код #RRGGBB.",
  "cursor-size": "Размер своего курсора в пикселях.",
  "backdrop-seg": "Фон окна Windows 11: Mica — лёгкая подложка, Acrylic — полупрозрачное размытие. На Windows 10 останется обычный фон.",
  "animations-toggle": "Плавные анимации, свечение за курсором и размытие. Выключите, если интерфейс тормозит.",
  "panel-size-seg": "Размер мини-панели, которая открывается по клику на значок в трее.",
  "density-seg": "Обычная или компактная плотность: в компактной на экране помещается больше.",
  "panel-opacity": "Насколько непрозрачна мини-панель. Меньше 100% — сквозь панель виден рабочий стол.",
  "panel-pos-seg": "Где открывается мини-панель относительно значка в трее: автоматически, над или под ним.",
  "auto-theme-toggle": "Автоматически менять тему: днём светлая, ночью тёмная.",
  "auto-theme-day": "Час, с которого начинается «день» (светлая тема).",
  "auto-theme-night": "Час, с которого начинается «ночь» (тёмная тема).",
  "save-auto-theme": "Сохранить расписание авто-темы.",
  "win-accent-toggle": "Использовать в качестве акцента цвет оформления Windows.",
  "clip-limit": "Сколько записей хранить в истории буфера (от 50 до 2000). Старые записи удаляются автоматически.",
  "save-clip-limit": "Сохранить лимит истории буфера.",
  "export-settings": "Сохранить все настройки в JSON-файл в папке «Документы».",
  "import-settings": "Применить настройки из ранее сохранённого JSON-файла.",
  "search-limit": "Сколько результатов показывать в поиске (от 5 до 50).",
  "save-search-limit": "Сохранить лимит результатов поиска.",
  "autostart-toggle": "Запускать DeskPilot автоматически при входе в Windows.",
  "integration-toggle": "Добавить пункт «Скопировать путь с DeskPilot» в меню файлов и папок, ссылки deskpilot:// и ярлык «Отправить».",
  "new-root": "Путь к папке, которую нужно добавить в поиск, например D:\\Games.",
  "add-root": "Добавить указанную папку в индексацию поиска.",
  "reindex": "Заново просканировать все индексируемые папки и обновить поиск.",
  "mini-back": "Вернуться к поиску в мини-панели.",
  "mini-open-full": "Открыть этот раздел в большом окне.",
  "mini-input": "Поиск файлов и программ прямо из мини-панели.",
  "search-kbd": "Нажмите это сочетание клавиш в любой программе, чтобы открыть окно быстрого поиска.",
};

// Значки «?» не показываем на простых словах и базовых вещах (вкладки, поиск, тема/масштаб/акцент).
const DP_SIMPLE_TIPS = new Set([
  "search-input", "mini-input", "mini-back", "mini-open-full",
  "theme-seg", "zoom-seg", "accent-seg", "profile-seg",
]);

function makeHelpBadge(text) {
  const b = document.createElement("span");
  b.className = "dp-help";
  b.textContent = "?";
  b.dataset.tip = text;
  b.tabIndex = 0;
  b.setAttribute("role", "img");
  b.setAttribute("aria-label", text);
  return b;
}

let dpTipEl = null;
function dpTipEnsure() {
  if (!dpTipEl) {
    dpTipEl = document.createElement("div");
    dpTipEl.id = "dp-tip";
    dpTipEl.setAttribute("role", "tooltip");
    document.body.appendChild(dpTipEl);
  }
  return dpTipEl;
}

function dpTipShow(target) {
  const text = target && target.getAttribute && target.getAttribute("data-tip");
  if (!text) return;
  const tip = dpTipEnsure();
  tip.textContent = text;
  tip.style.left = "0px";
  tip.style.top = "0px";
  tip.classList.add("show");
  const r = target.getBoundingClientRect();
  const vw = window.innerWidth;
  const vh = window.innerHeight;
  const tw = tip.offsetWidth;
  const th = tip.offsetHeight;
  let x = r.left + r.width / 2 - tw / 2;
  x = Math.max(8, Math.min(vw - tw - 8, x));
  let y = r.bottom + 8;
  if (y + th > vh - 8) y = Math.max(8, r.top - th - 8);
  tip.style.left = Math.round(x) + "px";
  tip.style.top = Math.round(y) + "px";
}

function dpTipHide() {
  if (dpTipEl) dpTipEl.classList.remove("show");
}

document.addEventListener("mouseover", (e) => {
  const t = e.target && e.target.closest ? e.target.closest("[data-tip]") : null;
  if (t) dpTipShow(t);
});
document.addEventListener("mouseout", (e) => {
  const t = e.target && e.target.closest ? e.target.closest("[data-tip]") : null;
  if (t && !(e.relatedTarget && t.contains(e.relatedTarget))) dpTipHide();
});
document.addEventListener("focusin", (e) => {
  const t = e.target && e.target.closest ? e.target.closest("[data-tip]") : null;
  if (t) dpTipShow(t);
});
document.addEventListener("focusout", () => dpTipHide());
window.addEventListener("resize", dpTipHide);
window.addEventListener("blur", dpTipHide);
document.addEventListener("scroll", dpTipHide, true);
document.addEventListener("pointerdown", dpTipHide, true);
// Клик по значку «?» внутри подписи-переключателя не должен переключать сам переключатель.
document.addEventListener("click", (e) => {
  const h = e.target && e.target.closest ? e.target.closest(".dp-help") : null;
  if (h) { e.preventDefault(); e.stopPropagation(); }
}, true);

// Расставляет значки «?» рядом со всеми функциями, для которых есть текст.
function installHelp() {
  Object.keys(DP_TIPS).forEach((id) => {
    if (DP_SIMPLE_TIPS.has(id)) return;
    document.querySelectorAll("#" + id).forEach((el) => {
      if (el.dataset.dpHelp) return;
      el.dataset.dpHelp = "1";
      const b = makeHelpBadge(DP_TIPS[id]);
      if (el.classList.contains("switch-row")) {
        const lbl = el.querySelector("span");
        (lbl || el).appendChild(b);
        return;
      }
      if (el.classList.contains("segmented") || el.classList.contains("swatches")) {
        const prev = el.previousElementSibling;
        if (prev && prev.classList.contains("opt-label")) { prev.appendChild(b); return; }
        if (el.classList.contains("swatches")) { b.style.marginLeft = "-2px"; el.appendChild(b); return; }
      }
      el.insertAdjacentElement("afterend", b);
    });
  });
}

// ======== Кастомизация интерфейса ========
let currentThemeMode = "dark";

function systemPrefersLight() {
  return !!(window.matchMedia && window.matchMedia("(prefers-color-scheme: light)").matches);
}

function applyTheme(mode) {
  currentThemeMode = String(mode || "dark").toLowerCase();
  const light = currentThemeMode === "light" || (currentThemeMode === "system" && systemPrefersLight());
  document.body.classList.toggle("light-theme", light);
}

function applyAccent(accent) {
  document.body.dataset.accent = accent || "teal";
}

function applyZoom(zoom) {
  const z = Math.min(135, Math.max(85, parseInt(zoom, 10) || 100));
  // Масштаб применяется встроенным масштабом WebView, а не CSS zoom:
  // CSS zoom уменьшал 100vh и оставлял прозрачную полосу внизу окна.
  if (tauri && tauri.core) invoke("cmd_apply_zoom", { zoom: z });
}

// Нормализует HEX-цвет к виду "#rrggbb"; пустая строка — «авто»; null — ошибка.
function normalizeHex(v) {
  const t = String(v ?? "").trim().toLowerCase();
  if (t === "") return "";
  const h = t.replace(/^#/, "");
  if (/^[0-9a-f]{6}$/.test(h)) return "#" + h;
  if (/^[0-9a-f]{3}$/.test(h)) return "#" + h.split("").map((c) => c + c).join("");
  return null;
}

function hexToRgb(hex) {
  const n = normalizeHex(hex);
  if (!n) return null;
  return {
    r: parseInt(n.slice(1, 3), 16),
    g: parseInt(n.slice(3, 5), 16),
    b: parseInt(n.slice(5, 7), 16),
  };
}

function rgba(hex, alpha) {
  const c = hexToRgb(hex);
  if (!c) return null;
  return "rgba(" + c.r + "," + c.g + "," + c.b + "," + alpha.toFixed(3) + ")";
}

// Относительная яркость цвета (0 — чёрный, 1 — белый).
function colorLuminance(hex) {
  const c = hexToRgb(hex);
  if (!c) return null;
  const lin = (v) => {
    const x = v / 255;
    return x <= 0.03928 ? x / 12.92 : Math.pow((x + 0.055) / 1.055, 2.4);
  };
  return 0.2126 * lin(c.r) + 0.7152 * lin(c.g) + 0.0722 * lin(c.b);
}

// SVG-курсор: возвращает CSS-значение для cursor (url(...) x y) или null для системного.
function cursorCss(kind, color, size) {
  if (!kind || kind === "system") return null;
  const col = /^#[0-9a-f]{6}$/i.test(String(color || "")) ? color : "#2dd4bf";
  const s = Math.max(8, Math.min(40, parseInt(size, 10) || 18));
  let svg, hx, hy;
  if (kind === "dot") {
    const pad = 4, d = s + pad * 2, c = d / 2;
    svg = "<svg xmlns='http://www.w3.org/2000/svg' width='" + d + "' height='" + d + "' viewBox='0 0 " + d + " " + d + "'>" +
      "<circle cx='" + c + "' cy='" + c + "' r='" + (s / 2 - 1) + "' fill='" + col + "' stroke='rgba(255,255,255,0.9)' stroke-width='1.6'/></svg>";
    hx = c; hy = c;
  } else if (kind === "ring") {
    const pad = 4, d = s + pad * 2, c = d / 2;
    const sw = Math.max(2, Math.round(s / 6));
    svg = "<svg xmlns='http://www.w3.org/2000/svg' width='" + d + "' height='" + d + "' viewBox='0 0 " + d + " " + d + "'>" +
      "<circle cx='" + c + "' cy='" + c + "' r='" + (s / 2 - sw / 2 - 1) + "' fill='none' stroke='" + col + "' stroke-width='" + sw + "'/>" +
      "<circle cx='" + c + "' cy='" + c + "' r='" + Math.max(1.5, sw / 2) + "' fill='" + col + "'/></svg>";
    hx = c; hy = c;
  } else {
    svg = "<svg xmlns='http://www.w3.org/2000/svg' width='22' height='24' viewBox='0 0 22 24'>" +
      "<path d='M3 2 L3 19 L7.6 14.8 L10.6 21.6 L13.6 20.3 L10.6 13.6 L17 13.6 Z' fill='" + col + "' stroke='rgba(0,0,0,0.75)' stroke-width='1.4' stroke-linejoin='round'/></svg>";
    hx = 3; hy = 2;
  }
  return 'url("data:image/svg+xml,' + encodeURIComponent(svg) + '") ' + hx + " " + hy;
}

function applyCursor(kind, color, size) {
  const css = cursorCss(kind, color, size);
  if (!css) {
    document.body.classList.remove("custom-cursor");
    document.body.style.removeProperty("--cursor-url");
  } else {
    document.body.classList.add("custom-cursor");
    document.body.style.setProperty("--cursor-url", css);
  }
}

// Тема с учётом авто-режима по времени суток.
function computeTheme(s) {
  if (s && s.auto_theme) {
    const h = new Date().getHours();
    const day = parseInt(s.auto_theme_day, 10) || 8;
    const night = parseInt(s.auto_theme_night, 10) || 20;
    const isDay = day <= night ? (h >= day && h < night) : (h >= day || h < night);
    return isDay ? "light" : "dark";
  }
  return s ? s.theme : "dark";
}

function applyCustomization(s) {
  if (!s) return;
  applyTheme(computeTheme(s));
  applyZoom(s.zoom);
  document.body.classList.toggle("no-fx", s.animations === false);
  document.body.classList.toggle("compact", s.density === "compact");
  document.body.classList.toggle("search-autohide", s.search_autohide !== false);

  const b = document.body.style;
  const winAccent = (s.use_windows_accent && window.__winAccent) ? normalizeHex(window.__winAccent) : "";
  const accentColor = normalizeHex(s.accent_color) || winAccent || "";
  const accent2 = normalizeHex(s.accent_color2) || "";
  const textColor = normalizeHex(s.text_color) || "";
  const bg1 = normalizeHex(s.bg_color) || "";
  const bg2 = normalizeHex(s.bg_color2) || "";
  const glow = normalizeHex(s.glow_color) || "";
  const curColor = normalizeHex(s.cursor_color) || "";

  // Тёмный пользовательский профиль (например, «Неон» или «Лес»): светлая
  // тема не должна подменять его поверхности белыми, иначе светлый текст
  // становится нечитаемым на белом фоне.
  const bgLum1 = bg1 ? colorLuminance(bg1) : null;
  const bgLum2 = bg2 ? colorLuminance(bg2) : null;
  const textLum = textColor ? colorLuminance(textColor) : null;
  const customDark = (bgLum1 !== null && bgLum1 < 0.35)
    || (bgLum2 !== null && bgLum2 < 0.35)
    || (textLum !== null && textLum > 0.65);
  document.body.classList.toggle("custom-dark", customDark);

  // Акцент: свой цвет важнее пресета.
  b.removeProperty("--accent");
  b.removeProperty("--accent-2");
  b.removeProperty("--teal");
  applyAccent(s.accent);
  if (accentColor) {
    b.setProperty("--accent", accentColor);
    b.setProperty("--teal", accentColor);
    b.setProperty("--accent-2", accent2 || accentColor);
  } else if (accent2) {
    b.setProperty("--accent-2", accent2);
  }

  // Текст.
  if (textColor) b.setProperty("--text", textColor);
  else b.removeProperty("--text");

  // Фон окна и градиент.
  document.body.classList.toggle("custom-bg", !!(bg1 || bg2));
  if (bg1 || bg2) {
    const from = bg1 || bg2;
    const to = (s.bg_gradient === false) ? from : (bg2 || bg1);
    b.setProperty("--bg-1", from);
    b.setProperty("--bg-0", to);
  } else {
    b.removeProperty("--bg-0");
    b.removeProperty("--bg-1");
  }
  const angle = ((parseInt(s.bg_angle, 10) || 180) % 360 + 360) % 360;
  b.setProperty("--bg-angle", angle + "deg");

  // Свечение за курсором.
  const strengthRaw = parseInt(s.glow_strength, 10);
  const strength = Number.isNaN(strengthRaw) ? 45 : Math.max(0, Math.min(100, strengthRaw));
  const glowHex = glow || accentColor || null;
  if (glowHex && strength > 0) {
    const a = (strength / 100) * 0.28;
    const g1 = rgba(glowHex, a);
    const g2 = rgba(glowHex, a * 0.55);
    if (g1) b.setProperty("--glow-1", g1);
    if (g2) b.setProperty("--glow-2", g2);
  } else if (strength === 0 || (glow && !glowHex)) {
    b.setProperty("--glow-1", "transparent");
    b.setProperty("--glow-2", "transparent");
  } else {
    b.removeProperty("--glow-1");
    b.removeProperty("--glow-2");
  }

  // Прозрачность мини-панели.
  const panelEl = document.getElementById("mini-panel");
  if (panelEl) {
    const op = Math.max(0.6, Math.min(1, (parseInt(s.panel_opacity, 10) || 94) / 100));
    const light = document.body.classList.contains("light-theme") && !customDark;
    const rgb = light ? "246, 249, 253" : "10, 15, 32";
    panelEl.style.setProperty("--bg-panel", "rgba(" + rgb + ", " + op + ")");
  }
}

// Раз в минуту перепроверяем авто-тему по времени.
setInterval(() => {
  const s = window.__settings;
  if (s && s.auto_theme) applyTheme(computeTheme(s));
}, 60000);

if (window.matchMedia) {
  try {
    window.matchMedia("(prefers-color-scheme: light)").addEventListener("change", () => {
      if (currentThemeMode === "system") applyTheme("system");
    });
  } catch (e) { /* старый WebView */ }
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
    out += "<mark>" + escapeHtml(name.slice(range.start, end)) + "</mark>";
    pos = end;
  }
  if (pos < name.length) out += escapeHtml(name.slice(pos));
  return out;
}

function iconFor(kind) {
  switch (kind) {
    case "app": return "\uD83D\uDDD4"; // 🗔
    case "folder": return "\uD83D\uDCC1"; // 📁
    case "file": return "\uD83D\uDCC4"; // 📄
    case "command": return "\u26A1"; // ⚡
    case "action": return "\uD83C\uDF10"; // 🌐
    case "calc": return "\uD83E\uDDEE"; // 🧮
    case "emoji": return "\uD83D\uDE0A"; // 😊
    case "clip-text": return "\uD83D\uDCC4";
    case "clip-link": return "\uD83D\uDD17";
    case "clip-files": return "\uD83D\uDCC1";
    case "clip-image": return "\uD83D\uDDBC"; // 🖼
    default: return "\u2022";
  }
}

// Подтверждение опасных команд палитры (перезагрузка/выключение).
function confirmDangerous(path) {
  if (path === "cmd:reboot") return window.confirm("Перезагрузить компьютер?");
  if (path === "cmd:shutdown") return window.confirm("Выключить компьютер?");
  return true;
}

// Одинаковый рендер результата для палитры и нижней поисковой строки.
function resultItemHTML(item, withScore) {
  let scorePart = "";
  if (withScore && item.score) scorePart = '<div class="score">' + escapeHtml(String(item.score)) + "</div>";
  return (
    '<div class="icon">' + iconFor(item.kind) + "</div>" +
    '<div class="meta">' +
      '<div class="name">' + highlight(item.name, item.highlights) + "</div>" +
      '<div class="parent">' + escapeHtml(item.parent) + "</div>" +
    "</div>" +
    scorePart
  );
}

// ======== РЕЖИМ МИНИ-ПАНЕЛИ (клик по трею) ========
if (isMiniWindow) {
  document.body.classList.add("mini-window");
  const appShell = document.getElementById("app-shell");
  document.getElementById("ambient-glow").hidden = true;

  const panel = document.getElementById("mini-panel");
  const searchBox = document.getElementById("mini-search");
  const input = $("#mini-input");
  const list = $("#mini-results");
  const backBtn = $("#mini-back");
  const quickBar = document.getElementById("mini-quick");
  const miniQ = $$(".mini-q");
  panel.hidden = false;

  // Полный функционал приложения доступен прямо в панели: разделы
  // показываются внутри окна панели (переносим оболочку приложения).
  appShell.hidden = true;
  panel.insertBefore(appShell, quickBar);

  let sectionOpen = false;
  let activeSection = null;

  function openSection(tab) {
    sectionOpen = true;
    activeSection = tab;
    searchBox.hidden = true;
    list.hidden = true;
    appShell.hidden = false;
    backBtn.hidden = false;
    panel.classList.add("section-open");
    miniQ.forEach((b) => b.classList.toggle("active", b.dataset.tab === tab));
    const navBtn = document.querySelector('.nav-item[data-tab="' + tab + '"]');
    if (navBtn) navBtn.click();
  }

  function closeSection() {
    sectionOpen = false;
    activeSection = null;
    appShell.hidden = true;
    searchBox.hidden = false;
    list.hidden = false;
    backBtn.hidden = true;
    panel.classList.remove("section-open");
    miniQ.forEach((b) => b.classList.remove("active"));
    input.focus();
  }

  miniQ.forEach((btn) => btn.addEventListener("click", () => {
    const tab = btn.dataset.tab;
    if (sectionOpen && activeSection === tab) closeSection();
    else openSection(tab);
  }));
  backBtn.addEventListener("click", closeSection);

  // --- Поиск в панели ---
  let results = [];
  let selected = 0;

  function render(items) {
    results = items || [];
    list.innerHTML = "";
    selected = 0;
    if (results.length === 0) {
      list.innerHTML = '<li class="empty-hint">' + (input.value.trim() ? "Ничего не найдено" : "Нет недавних элементов") + "</li>";
      return;
    }
    results.slice(0, 7).forEach((item, i) => {
      const li = document.createElement("li");
      li.className = "result-item" + (i === selected ? " selected" : "");
      li.innerHTML = resultItemHTML(item, false);
      li.addEventListener("click", () => activate(item));
      li.addEventListener("mousemove", () => { selected = i; updateSel(); });
      list.appendChild(li);
    });
  }

  function updateSel() {
    [...list.children].forEach((el, i) => el.className = "result-item" + (i === selected ? " selected" : ""));
  }

  function activate(item) {
    if (!item || !confirmDangerous(item.path)) return;
    invoke("cmd_activate", { path: item.path });
  }

  let debounce = null;
  let searchSeq = 0;
  input.addEventListener("input", () => {
    clearTimeout(debounce);
    debounce = setTimeout(async () => {
      const my = ++searchSeq;
      const q = input.value.trim();
      const items = q ? await invoke("cmd_search", { query: q }) : await invoke("cmd_recent");
      if (my !== searchSeq) return; // устаревший ответ — игнорируем
      render(items);
    }, 120);
  });

  input.addEventListener("keydown", (e) => {
    if (e.key === "ArrowDown") { e.preventDefault(); if (results.length) { selected = Math.min(selected + 1, results.length - 1); updateSel(); } }
    else if (e.key === "ArrowUp") { e.preventDefault(); if (results.length) { selected = Math.max(selected - 1, 0); updateSel(); } }
    else if (e.key === "Enter") { e.preventDefault(); const item = results[selected]; if (item) activate(item); }
    else if (e.key === "Escape") { e.preventDefault(); invoke("cmd_hide_mini"); }
  });

  // Esc в любом месте панели (когда фокус не в поле ввода) — скрыть.
  window.addEventListener("keydown", (e) => {
    if (e.key === "Escape" && !sectionOpen) invoke("cmd_hide_mini");
  });
  // Кнопка «назад» в разделе — вернуться к поиску (Esc в разделе тоже).
  window.addEventListener("keydown", (e) => {
    if (e.key === "Escape" && sectionOpen) closeSection();
  });

  // При каждом показе панели — фокус на поиск (если открыт раздел — оставляем).
  window.addEventListener("panel-shown", () => {
    if (!sectionOpen) { input.focus(); input.select(); }
  });

  $("#mini-open-full").addEventListener("click", () => {
    invoke("mini_open_full");
  });

  // Инициализируем все разделы приложения: правила, журнал, расписание,
  // система, настройки — они работают прямо внутри панели.
  initMain();
  invoke("cmd_recent").then(render);
  setTimeout(() => input.focus(), 80);
} else

// ======== РЕЖИМ ПАЛИТРЫ (второе окно) ========
if (isPaletteWindow) {
  document.body.classList.add("palette-window");
  document.getElementById("app-shell").hidden = true;
  document.getElementById("ambient-glow").hidden = true;
  const overlay = document.getElementById("palette-overlay");
  overlay.hidden = false;
  syncCursorPackTheme();
  invoke("cmd_get_settings").then(async (r) => {
    if (!r || !r.settings) return;
    window.__settings = r.settings;
    if (r.settings.use_windows_accent) {
      window.__winAccent = (await invoke("cmd_windows_accent")) || "";
    }
    applyCustomization(r.settings);
  });

  const input = $("#palette-input");
  const list = $("#palette-results");
  let searchSeq = 0;
  let results = [];
  let selected = 0;
  let paletteMode = "search";

  function clipPreview(c) {
    const t = String(c.text || "").replace(/\s+/g, " ").trim();
    return t.length > 110 ? t.slice(0, 110) + "…" : t || "(пусто)";
  }

  function clipKindLabel(kind) {
    switch (kind) {
      case "link": return "Ссылка";
      case "files": return "Файлы";
      case "image": return "Изображение";
      default: return "Текст";
    }
  }

  window.dpPaletteMode = function (mode) {
    paletteMode = (mode === "clip" || mode === "passwords") ? mode : "search";
    input.value = "";
    input.placeholder = paletteMode === "clip"
      ? "Буфер обмена: поиск по истории… (Alt+Enter — вставить)"
      : paletteMode === "passwords"
        ? "Пароли: поиск по сервису или логину… (Enter — вставить, Alt+Enter — скопировать)"
        : "Что ищем?";
    searchSeq++;
    results = [];
    list.innerHTML = "";
    if (paletteMode === "clip") doClip("");
    else if (paletteMode === "passwords") doPasswords("");
    else render([]);
    try { input.focus(); } catch (e) {}
  };

  function render(items) {
    results = items || [];
    list.innerHTML = "";
    selected = 0;
    if (results.length === 0) {
      list.innerHTML = '<li class="empty-hint">Ничего не найдено</li>';
      return;
    }
    results.forEach((item, i) => {
      const li = document.createElement("li");
      li.className = "result-item" + (i === selected ? " selected" : "");
      li.innerHTML = resultItemHTML(item, true);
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

  function activate(item, paste) {
    if (item.path && item.path.indexOf("clipact:") === 0) {
      const id = parseInt(item.path.slice(8), 10);
      invoke("cmd_clip_copy", { id, paste: !!paste });
      invoke("cmd_hide_palette");
      return;
    }
    if (item.path && item.path.indexOf("pmuse:") === 0) {
      const id = parseInt(item.path.slice(6), 10);
      invoke("cmd_pm_use", { id, paste: !paste });
      invoke("cmd_hide_palette");
      return;
    }
    if (!confirmDangerous(item.path)) return;
    invoke("cmd_activate", { path: item.path });
    invoke("cmd_hide_palette");
  }

  async function doSearch(query) {
    const my = ++searchSeq;
    const q = query.trim();
    if (!q) { render([]); return; }
    const items = await invoke("cmd_search", { query: q });
    if (my !== searchSeq) return; // устаревший ответ — игнорируем
    render(items);
  }

  async function doClip(query) {
    const my = ++searchSeq;
    const q = (query || "").trim();
    const items = await invoke("cmd_clip_list", { query: q || null });
    if (my !== searchSeq) return;
    const mapped = (items || []).map((c) => ({
      name: clipPreview(c),
      parent: clipKindLabel(c.kind) + " · " + c.sub + (c.pinned ? " · закреплено" : ""),
      kind: "clip-" + c.kind,
      path: "clipact:" + c.id,
      highlights: [],
      score: 0,
    }));
    render(mapped);
    if (mapped.length === 0) {
      list.innerHTML = '<li class="empty-hint">' + (q ? "В буфере ничего не найдено" : "История буфера пуста") + "</li>";
    }
  }

  async function doPasswords(query) {
    const my = ++searchSeq;
    const q = (query || "").trim().toLowerCase();
    const items = await invoke("cmd_pm_list");
    if (my !== searchSeq) return;
    if (!items) {
      results = [];
      list.innerHTML = '<li class="empty-hint">Сейф паролей заблокирован — разблокируйте его в «Настройки → Пароли»</li>';
      return;
    }
    const mapped = items
      .filter((e) => !q || (e.service || "").toLowerCase().includes(q) || (e.login || "").toLowerCase().includes(q))
      .map((e) => ({
        name: e.service || "(без названия)",
        parent: e.login || "без логина",
        kind: "pm",
        path: "pmuse:" + e.id,
        highlights: [],
        score: 0,
      }));
    render(mapped);
    if (mapped.length === 0) {
      list.innerHTML = '<li class="empty-hint">' + (items.length ? "Пароль не найден" : "Сейф пуст — добавьте запись в «Настройки → Пароли»") + "</li>";
    }
  }

  let debounce = null;
  input.addEventListener("input", () => {
    clearTimeout(debounce);
    debounce = setTimeout(() => {
      if (paletteMode === "clip") doClip(input.value);
      else if (paletteMode === "passwords") doPasswords(input.value);
      else doSearch(input.value);
    }, 120);
  });

  input.addEventListener("keydown", (e) => {
    if (e.key === "ArrowDown") { e.preventDefault(); if (results.length) { selected = Math.min(selected + 1, results.length - 1); updateSel(); } }
    else if (e.key === "ArrowUp") { e.preventDefault(); if (results.length) { selected = Math.max(selected - 1, 0); updateSel(); } }
    else if (e.key === "Enter") { e.preventDefault(); const item = results[selected]; if (item) activate(item, e.altKey); }
    else if (e.key === "Escape") { e.preventDefault(); invoke("cmd_hide_palette"); }
  });

  window.addEventListener("keydown", (e) => {
    if (e.key === "Escape") invoke("cmd_hide_palette");
  });

  // Живое обновление истории буфера в палитре (режим «clip»).
  const palEv = window.__TAURI__ && window.__TAURI__.event;
  if (palEv && palEv.listen) {
    palEv.listen("clip-updated", () => { if (paletteMode === "clip") doClip(input.value); });
  }
  setTimeout(() => input.focus(), 100);
} else if (isDownloadCheckWindow) {
  initDownloadCheck();
  syncCursorPackTheme();
} else {
  initMain();
}

// Доступные имена для всех полей и кнопок без явной подписи (важно для скринридеров и проверок доступности).
function ensureAccessibleControls() {
  document.querySelectorAll("input, textarea, select").forEach((el, i) => {
    if (el.hasAttribute("aria-label") || el.hasAttribute("aria-labelledby")) return;
    if (el.id && document.querySelector('label[for="' + CSS.escape(el.id) + '"]')) return;
    if (el.closest("label")) return;
    let name = (el.getAttribute("placeholder") || el.getAttribute("title") || "").trim();
    if (!name && el.id) name = el.id.replace(/[-_]+/g, " ").trim();
    if (!name) {
      const card = el.closest(".card, .settings-page, .view, .row, section");
      const heading = card ? card.querySelector("h1, h2, h3, h4") : null;
      if (heading) name = heading.textContent.trim();
    }
    el.setAttribute("aria-label", name || ("Поле ввода " + (i + 1)));
  });
  document.querySelectorAll("button").forEach((btn) => {
    if (btn.hasAttribute("aria-label") || btn.getAttribute("title")) return;
    const text = (btn.textContent || "").replace(/\s+/g, " ").trim();
    if (!text) btn.setAttribute("aria-label", btn.id ? btn.id.replace(/[-_]+/g, " ") : "Кнопка");
  });
}

// ======== ГЛАВНОЕ ОКНО ========
async function initMain() {
  ensureAccessibleControls();
  // Вкладки (навигация слева)
  const navItems = $$(".nav-item[data-tab]");
  navItems.forEach((item) => item.addEventListener("click", () => {
    navItems.forEach((n) => n.classList.remove("active"));
    $$(".view").forEach((v) => v.classList.remove("active"));
    item.classList.add("active");
    const view = document.getElementById("view-" + item.dataset.tab);
    if (view) view.classList.add("active");
  }));

  initWindowChrome();
  const platform = await invoke("cmd_platform_info");
  document.body.classList.toggle("win11", !!(platform && platform.windows11));

  // Пользовательская кастомизация: применяется сразу при загрузке окна.
  const sres = await invoke("cmd_get_settings");
  window.__settings = (sres && sres.settings) || null;
  if (window.__settings && window.__settings.use_windows_accent) {
    window.__winAccent = (await invoke("cmd_windows_accent")) || "";
  }
  applyCustomization(window.__settings);
  if (window.__settings && window.__settings.backdrop && window.__settings.backdrop !== "off") {
    const mode = window.__settings.backdrop;
    if (!isMiniWindow) document.body.classList.toggle("backdrop-transparent", true);
    invoke("cmd_set_backdrop", { mode, target: isMiniWindow ? "main" : null }).then((ok) => {
      if (ok === false && !isMiniWindow) document.body.classList.remove("backdrop-transparent");
    });
  }

  const info = await invoke("cmd_app_info");
  if (info) {
    $("#version").textContent = "v" + info.version;
    const aboutVersion = $("#about-version");
    if (aboutVersion) aboutVersion.textContent = info.version;
  }

  initAmbientGlow();
  installHelp();
  initSearch();
  initSettings();
  initRules();
  initJournal();
  initClipboard();
  initMacros();
  initSystem();
  initCursorPacks();
  initSchedule();
  initLicense();
  initOnboarding();
  initHotkeys();
  initPasswords();
  initDesktopSort();
  initSecurity();
  initUpdater();
}

// ======== Лицензия: статус, активация ключа ========
async function initLicense() {
  const stateEl = $("#license-state");
  if (!stateEl) return;
  const msgEl = $("#license-message");
  const machineEl = $("#license-machine");
  const keyInput = $("#license-key");
  const statusEl = $("#license-activate-status");
  const labels = {
    trial: "Пробный период",
    licensed: "Лицензия активна",
    trial_expired: "Пробный период истёк",
    invalid: "Ключ недействителен",
  };
  function renderLicense(st) {
    if (!st) return;
    stateEl.textContent = labels[st.state] || st.state;
    stateEl.className = st.pro ? "ok" : "warn";
    let msg = st.message || "";
    if (st.state === "licensed") {
      const parts = [];
      if (st.licensee) parts.push("Владелец: " + st.licensee);
      if (st.plan) parts.push("Тариф: " + st.plan);
      if (st.expires_at) parts.push("до " + new Date(st.expires_at * 1000).toLocaleDateString("ru-RU"));
      if (parts.length) msg = parts.join(" · ");
    }
    msgEl.textContent = msg;
    if (machineEl) machineEl.textContent = st.machine_id || "—";
  }
  renderLicense(await invoke("cmd_license_status"));
  const actBtn = $("#license-activate");
  if (actBtn) actBtn.addEventListener("click", async () => {
    const key = (keyInput && keyInput.value || "").trim();
    if (!key) { statusEl.textContent = "Вставьте лицензионный ключ."; return; }
    const st = await invoke("cmd_license_activate", { key });
    renderLicense(st);
    statusEl.textContent = st && st.state === "licensed"
      ? "Ключ принят — спасибо за покупку!"
      : ((st && st.message) || "Ключ не принят");
    if (st && st.state === "licensed" && keyInput) keyInput.value = "";
  });
  const deactBtn = $("#license-deactivate");
  if (deactBtn) deactBtn.addEventListener("click", async () => {
    const st = await invoke("cmd_license_deactivate");
    renderLicense(st);
    statusEl.textContent = "Ключ убран с этого компьютера.";
  });
}

// ======== Онбординг при первом запуске ========
async function initOnboarding() {
  const box = $("#onboarding");
  if (!box) return;
  const s = window.__settings || {};
  if (s.onboarding_done) return;
  box.hidden = false;
  const st = await invoke("cmd_license_status");
  const note = $("#onboarding-trial");
  if (note && st && st.state === "trial") {
    note.textContent = "Пробный период: " + st.trial_days_left + " из " + st.trial_total_days + " дн. — доступны все Pro-функции.";
  }
  const btn = $("#onboarding-start");
  if (btn) btn.addEventListener("click", async () => {
    box.hidden = true;
    const settings = Object.assign({}, window.__settings || s, { onboarding_done: true });
    const res = await invoke("cmd_save_settings", { settings });
    if (res && res.ok) window.__settings = settings;
  });
}

// --- Собственная шапка окна (окно без стандартной рамки) ---
function initWindowChrome() {
  const drag = $("#titlebar-drag");
  const minBtn = $("#win-min");
  const maxBtn = $("#win-max");
  const closeBtn = $("#win-close");

  async function syncMaximized() {
    const m = await invoke("cmd_window_is_maximized");
    document.body.classList.toggle("maximized", !!m);
    if (maxBtn) maxBtn.title = m ? "Восстановить" : "Развернуть";
  }

  if (drag) {
    drag.addEventListener("mousedown", (e) => { if (e.button === 0) invoke("cmd_window_start_drag"); });
    drag.addEventListener("dblclick", () => { invoke("cmd_window_toggle_maximize").then(syncMaximized); });
  }
  if (minBtn) minBtn.addEventListener("click", () => invoke("cmd_window_minimize"));
  if (maxBtn) maxBtn.addEventListener("click", () => { invoke("cmd_window_toggle_maximize").then(syncMaximized); });
  if (closeBtn) closeBtn.addEventListener("click", () => invoke("cmd_window_close"));

  window.addEventListener("resize", syncMaximized);
  syncMaximized();
}

// --- Свет за курсором (рассеянный, неяркий) ---
function initAmbientGlow() {
  const glow = $("#ambient-glow");
  let raf = null;
  const target = { x: 0, y: 0 };
  const cur = { x: 0, y: 0 };

  function frame() {
    cur.x += (target.x - cur.x) * 0.1;
    cur.y += (target.y - cur.y) * 0.1;
    glow.style.transform = "translate(" + (cur.x - 260) + "px, " + (cur.y - 260) + "px)";
    if (Math.abs(cur.x - target.x) > 0.5 || Math.abs(cur.y - target.y) > 0.5) {
      raf = requestAnimationFrame(frame);
    } else {
      raf = null;
    }
  }

  window.addEventListener("mousemove", (e) => {
    if (document.body.classList.contains("no-fx")) return;
    target.x = e.clientX;
    target.y = e.clientY;
    if (!raf) raf = requestAnimationFrame(frame);
  });
}

// --- Поиск на главной (нижняя строка, всегда видна) ---
async function initSearch() {
  const input = $("#search-input");
  const box = $("#searchbar-results");
  // Строка поиска скрывается вниз и всплывает при наведении на нижний край окна.
  const searchbar = $("#searchbar");
  const reveal = $("#search-reveal");
  let hideTimer = null;
  const openSearch = () => { document.body.classList.add("search-open"); clearTimeout(hideTimer); };
  const closeSearchSoon = (delay) => {
    clearTimeout(hideTimer);
    hideTimer = setTimeout(() => {
      if (document.activeElement === input) return;
      if (input.value.trim()) return;
      if (searchbar && searchbar.matches(":hover")) return;
      document.body.classList.remove("search-open");
    }, delay || 350);
  };
  if (reveal) {
    reveal.addEventListener("mouseenter", openSearch);
    reveal.addEventListener("click", () => { openSearch(); input.focus(); });
  }
  if (searchbar) {
    searchbar.addEventListener("mouseenter", openSearch);
    searchbar.addEventListener("mouseleave", () => closeSearchSoon(400));
  }
  input.addEventListener("focus", openSearch);
  input.addEventListener("blur", () => closeSearchSoon(250));
  let results = [];
  let selected = 0;

  function render(items) {
    results = items || [];
    box.innerHTML = "";
    selected = 0;
    if (results.length === 0) {
      box.innerHTML = '<li class="empty-hint">' + (input.value.trim() ? "Ничего не найдено" : "Нет недавних элементов") + "</li>";
      return;
    }
    results.slice(0, 8).forEach((item, i) => {
      const li = document.createElement("li");
      li.className = "result-item" + (i === 0 ? " selected" : "");
      li.innerHTML = resultItemHTML(item, true);
      li.addEventListener("click", () => activate(item));
      li.addEventListener("mousemove", () => { selected = i; updateSel(); });
      box.appendChild(li);
    });
  }

  function updateSel() {
    [...box.children].forEach((el, i) => el.className = "result-item" + (i === selected ? " selected" : ""));
  }

  function activate(item) {
    if (!item || !confirmDangerous(item.path)) return;
    invoke("cmd_activate", { path: item.path });
  }

  let debounce = null;
  let searchSeq = 0;
  input.addEventListener("input", () => {
    clearTimeout(debounce);
    debounce = setTimeout(async () => {
      const my = ++searchSeq;
      const q = input.value.trim();
      const items = q ? await invoke("cmd_search", { query: q }) : await invoke("cmd_recent");
      if (my !== searchSeq) return; // устаревший ответ — игнорируем
      render(items);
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

  // --- Кастомизация интерфейса ---
  const current = () => Object.assign({}, window.__settings || {});

  async function savePatch(patch, okMsg) {
    const settings = Object.assign(current(), patch);
    const res = await invoke("cmd_save_settings", { settings });
    if (res && res.ok) {
      window.__settings = settings;
      applyCustomization(settings);
      setStatus(okMsg || "Сохранено", "teal");
      return true;
    }
    setStatus("Ошибка сохранения", "");
    return false;
  }

  const s0 = current();

  // Вкладки-страницы настроек: у каждого раздела своя страница.
  const stTabs = $$(".settings-tab");
  const stPages = $$(".settings-page");
  stTabs.forEach((t) => t.addEventListener("click", () => {
    stTabs.forEach((x) => x.classList.toggle("active", x === t));
    stPages.forEach((p) => p.classList.toggle("active", p.dataset.page === t.dataset.page));
  }));

  // Тема: тёмная / светлая / системная
  const themeSeg = $$("#theme-seg .seg");
  const setThemeActive = (mode) => themeSeg.forEach((b) => b.classList.toggle("active", b.dataset.theme === mode));
  themeSeg.forEach((btn) => btn.addEventListener("click", async () => {
    const mode = btn.dataset.theme || "dark";
    setThemeActive(mode);
    applyTheme(mode);
    const autoCb = $("#auto-theme-toggle");
    if (autoCb) autoCb.checked = false;
    // Ручной выбор темы имеет приоритет над авто-темой по времени.
    await savePatch({ theme: mode === "light" ? "Light" : mode === "system" ? "System" : "Dark", auto_theme: false }, "Тема сохранена");
    syncControls();
  }));

  // Масштаб интерфейса
  const zoomSeg = $$("#zoom-seg .seg2");
  const setZoomActive = (z) => zoomSeg.forEach((b) => b.classList.toggle("active", parseInt(b.dataset.zoom, 10) === z));
  zoomSeg.forEach((btn) => btn.addEventListener("click", async () => {
    const z = parseInt(btn.dataset.zoom, 10) || 100;
    setZoomActive(z);
    applyZoom(z);
    await savePatch({ zoom: z }, "Масштаб сохранён");
  }));

  // Акцентный цвет (пресеты). Свой цвет акцента при этом сбрасывается.
  const swatches = $$("#accent-seg .swatch");
  const setAccentActive = (a) => swatches.forEach((b) => b.classList.toggle("active", b.dataset.accent === a));
  swatches.forEach((btn) => btn.addEventListener("click", async () => {
    const a = btn.dataset.accent || "teal";
    setAccentActive(a);
    await savePatch({ accent: a, accent_color: "", accent_color2: "" }, "Цвет сохранён");
    const ha = $("#hex-accent"), ha2 = $("#hex-accent2");
    if (ha) ha.value = "";
    if (ha2) ha2.value = "";
  }));

  // --- Свои цвета (палитра + HEX) ---
  const colorRows = [
    { key: "accent_color", pick: "pick-accent", hex: "hex-accent", reset: "reset-accent" },
    { key: "accent_color2", pick: "pick-accent2", hex: "hex-accent2", reset: "reset-accent2" },
    { key: "text_color", pick: "pick-text", hex: "hex-text", reset: "reset-text" },
    { key: "bg_color", pick: "pick-bg", hex: "hex-bg", reset: "reset-bg" },
    { key: "bg_color2", pick: "pick-bg2", hex: "hex-bg2", reset: "reset-bg2" },
    { key: "glow_color", pick: "pick-glow", hex: "hex-glow", reset: "reset-glow" },
    { key: "cursor_color", pick: "pick-cursor", hex: "hex-cursor", reset: "reset-cursor" },
  ];
  colorRows.forEach((row) => {
    const pick = $("#" + row.pick), hex = $("#" + row.hex), rst = $("#" + row.reset);
    if (!pick || !hex) return;
    const saved = normalizeHex(s0[row.key]) || "";
    hex.value = saved;
    if (saved) pick.value = saved;
    const commit = async (val, msg) => {
      await savePatch({ [row.key]: val }, msg || "Цвет сохранён");
      const cur = current()[row.key] || "";
      hex.value = cur;
      if (cur) pick.value = cur;
    };
    // Живой предпросмотр при перетаскивании в системной палитре.
    pick.addEventListener("input", () => {
      hex.value = pick.value;
      applyCustomization(Object.assign({}, current(), { [row.key]: pick.value }));
    });
    pick.addEventListener("change", () => commit(pick.value));
    hex.addEventListener("change", () => {
      const raw = hex.value.trim();
      if (raw === "") { hex.value = ""; commit("", "Цвет сброшен"); return; }
      const n = normalizeHex(raw);
      if (n === null) {
        setStatus("Неверный цвет, нужен формат #RRGGBB", "");
        hex.value = current()[row.key] || "";
        return;
      }
      hex.value = n;
      pick.value = n;
      commit(n);
    });
    if (rst) rst.addEventListener("click", () => commit("", "Цвет сброшен"));
  });

  // --- Градиент фона ---
  const gradToggle = $("#bg-gradient-toggle");
  if (gradToggle) {
    gradToggle.checked = s0.bg_gradient !== false;
    gradToggle.addEventListener("change", () => savePatch({ bg_gradient: gradToggle.checked }, "Градиент сохранён"));
  }
  const angleInput = $("#bg-angle");
  const angleLabel = $("#bg-angle-val");
  if (angleInput) {
    const a0 = ((parseInt(s0.bg_angle, 10) || 180) % 360 + 360) % 360;
    angleInput.value = a0;
    if (angleLabel) angleLabel.textContent = a0 + "°";
    angleInput.addEventListener("input", () => {
      const v = parseInt(angleInput.value, 10) || 0;
      if (angleLabel) angleLabel.textContent = v + "°";
      applyCustomization(Object.assign({}, current(), { bg_angle: v }));
    });
    angleInput.addEventListener("change", () => savePatch({ bg_angle: parseInt(angleInput.value, 10) || 0 }, "Угол градиента сохранён"));
  }

  // --- Яркость свечения за курсором ---
  const glowInput = $("#glow-strength");
  const glowLabel = $("#glow-strength-val");
  if (glowInput) {
    const g0 = (s0.glow_strength === undefined || s0.glow_strength === null) ? 45 : s0.glow_strength;
    glowInput.value = g0;
    if (glowLabel) glowLabel.textContent = g0 + "%";
    glowInput.addEventListener("input", () => {
      const v = parseInt(glowInput.value, 10) || 0;
      if (glowLabel) glowLabel.textContent = v + "%";
      applyCustomization(Object.assign({}, current(), { glow_strength: v }));
    });
    glowInput.addEventListener("change", () => savePatch({ glow_strength: parseInt(glowInput.value, 10) || 0 }, "Яркость свечения сохранена"));
  }

  // --- Курсор ---
  const cursorSeg = $$("#cursor-seg .seg2");
  const setCursorActive = (k) => cursorSeg.forEach((b) => b.classList.toggle("active", b.dataset.cursor === k));
  cursorSeg.forEach((btn) => btn.addEventListener("click", () => {
    const kind = btn.dataset.cursor || "system";
    setCursorActive(kind);
    savePatch({ cursor: kind }, "Курсор сохранён");
  }));
  const sizeInput = $("#cursor-size");
  const sizeLabel = $("#cursor-size-val");
  if (sizeInput) {
    const c0 = parseInt(s0.cursor_size, 10) || 18;
    sizeInput.value = c0;
    if (sizeLabel) sizeLabel.textContent = c0 + "px";
    sizeInput.addEventListener("input", () => {
      const v = parseInt(sizeInput.value, 10) || 18;
      if (sizeLabel) sizeLabel.textContent = v + "px";
      applyCustomization(Object.assign({}, current(), { cursor_size: v }));
    });
    sizeInput.addEventListener("change", () => savePatch({ cursor_size: parseInt(sizeInput.value, 10) || 18 }, "Размер курсора сохранён"));
  }

  // Фон окна: обычный / Mica / Acrylic (DWM только на Windows 11).
  const backdropSeg = $$("#backdrop-seg .seg2");
  const backdropHint = $("#backdrop-hint");
  let currentBackdrop = s0.backdrop || "off";
  const setBackdropActive = (mode) => backdropSeg.forEach((b) => b.classList.toggle("active", b.dataset.backdrop === (mode || "off")));
  const win11 = document.body.classList.contains("win11");
  if (!win11) {
    backdropSeg.forEach((b) => {
      const m = b.dataset.backdrop;
      b.disabled = m !== "off";
      if (m !== "off") b.title = "Доступно только в Windows 11";
    });
    if (backdropHint) backdropHint.textContent = "Mica и Acrylic доступны только в Windows 11. В Windows 10 всегда используется обычный фон (так быстрее).";
    if (currentBackdrop !== "off") currentBackdrop = "off";
  }
  setBackdropActive(currentBackdrop);
  let backdropBusy = false;
  backdropSeg.forEach((btn) => btn.addEventListener("click", async () => {
    if (backdropBusy || btn.disabled) return;
    const mode = btn.dataset.backdrop || "off";
    if (mode === currentBackdrop) return;
    const prev = currentBackdrop;
    backdropBusy = true;
    currentBackdrop = mode;
    setBackdropActive(mode);
    try {
      const ok = await invoke("cmd_set_backdrop", { mode, target: isMiniWindow ? "main" : null });
      if (mode !== "off" && ok === false) {
        currentBackdrop = prev;
        setBackdropActive(prev);
        setStatus("Mica/Acrylic недоступны в этой версии Windows", "");
        return;
      }
      if (!isMiniWindow) document.body.classList.toggle("backdrop-transparent", mode !== "off");
      await savePatch({ backdrop: mode }, "Фон сохранён");
    } finally {
      backdropBusy = false;
    }
  }));

  // Эффекты и анимации
  const animToggle = $("#animations-toggle");
  if (animToggle) {
    animToggle.checked = s0.animations !== false;
    document.body.classList.toggle("no-fx", animToggle.checked === false);
    animToggle.addEventListener("change", async () => {
      document.body.classList.toggle("no-fx", !animToggle.checked);
      await savePatch({ animations: animToggle.checked }, animToggle.checked ? "Эффекты включены" : "Эффекты выключены");
    });
  }

  // Размер мини-панели
  const panelSeg = $$("#panel-size-seg .seg2");
  const setPanelActive = (w, h) => panelSeg.forEach((b) => {
    const p = (b.dataset.panel || "").split("x").map((x) => parseInt(x, 10));
    b.classList.toggle("active", p[0] === w && p[1] === h);
  });
  panelSeg.forEach((btn) => btn.addEventListener("click", async () => {
    const p = (btn.dataset.panel || "400x600").split("x").map((x) => parseInt(x, 10));
    const w = p[0] || 400, h = p[1] || 600;
    setPanelActive(w, h);
    await savePatch({ panel_width: w, panel_height: h }, "Размер панели сохранён");
  }));

  // Максимум результатов поиска
  const limitInput = $("#search-limit");
  if (limitInput) {
    limitInput.value = s0.search_limit || 30;
    const saveLimit = async () => {
      const v = Math.max(5, Math.min(50, parseInt(limitInput.value, 10) || 30));
      limitInput.value = v;
      await savePatch({ search_limit: v }, "Лимит поиска сохранён");
    };
    const limitBtn = $("#save-search-limit");
    if (limitBtn) limitBtn.addEventListener("click", saveLimit);
    limitInput.addEventListener("change", saveLimit);
  }

  // --- Профили оформления ---
  const PROFILES = {
    dark: { theme: "Dark", accent: "teal", accent_color: "", accent_color2: "", text_color: "", bg_color: "", bg_color2: "", bg_gradient: true, bg_angle: 180, glow_color: "", glow_strength: 45, cursor: "system", cursor_color: "", animations: true },
    light: { theme: "Light", accent: "blue", accent_color: "", accent_color2: "", text_color: "", bg_color: "", bg_color2: "", bg_gradient: true, bg_angle: 180, glow_color: "", glow_strength: 45, cursor: "system", cursor_color: "", animations: true },
    neon: { theme: "Dark", accent: "violet", accent_color: "#a855f7", accent_color2: "#22d3ee", text_color: "#f5f3ff", bg_color: "#140a2e", bg_color2: "#03040f", bg_gradient: true, bg_angle: 135, glow_color: "#a855f7", glow_strength: 70, cursor: "dot", cursor_color: "#22d3ee", cursor_size: 18, animations: true },
    forest: { theme: "Dark", accent: "green", accent_color: "#34d399", accent_color2: "#a3e635", text_color: "#ecfdf5", bg_color: "#06231a", bg_color2: "#02100b", bg_gradient: true, bg_angle: 160, glow_color: "#34d399", glow_strength: 55, cursor: "ring", cursor_color: "#a3e635", cursor_size: 20, animations: true },
  };
  $$("#profile-seg .seg2").forEach((btn) => btn.addEventListener("click", async () => {
    const p = PROFILES[btn.dataset.profile || "dark"];
    if (!p) return;
    // Применение готового профиля — ручной выбор: авто-тема отключается.
    await savePatch(Object.assign({}, p, { auto_theme: false }), "Профиль применён");
    syncControls();
  }));

  // --- Плотность интерфейса ---
  const densitySeg = $$("#density-seg .seg2");
  const setDensityActive = (d) => densitySeg.forEach((b) => b.classList.toggle("active", b.dataset.density === d));
  densitySeg.forEach((btn) => btn.addEventListener("click", () => {
    const d = btn.dataset.density || "normal";
    setDensityActive(d);
    savePatch({ density: d }, "Плотность сохранена");
  }));

  // --- Прозрачность мини-панели ---
  const opInput = $("#panel-opacity");
  const opLabel = $("#panel-opacity-val");
  if (opInput) {
    const o0 = parseInt(s0.panel_opacity, 10) || 94;
    opInput.value = o0;
    if (opLabel) opLabel.textContent = o0 + "%";
    opInput.addEventListener("input", () => {
      const v = parseInt(opInput.value, 10) || 94;
      if (opLabel) opLabel.textContent = v + "%";
      applyCustomization(Object.assign({}, current(), { panel_opacity: v }));
    });
    opInput.addEventListener("change", () => savePatch({ panel_opacity: parseInt(opInput.value, 10) || 94 }, "Прозрачность панели сохранена"));
  }

  // --- Позиция мини-панели ---
  const posSeg = $$("#panel-pos-seg .seg2");
  const setPosActive = (p) => posSeg.forEach((b) => b.classList.toggle("active", b.dataset.pos === p));
  posSeg.forEach((btn) => btn.addEventListener("click", () => {
    const p = btn.dataset.pos || "auto";
    setPosActive(p);
    savePatch({ panel_position: p }, "Позиция панели сохранена");
  }));

  // --- Авто-тема по времени ---
  const autoToggle = $("#auto-theme-toggle");
  if (autoToggle) {
    autoToggle.checked = !!s0.auto_theme;
    autoToggle.addEventListener("change", () => savePatch({ auto_theme: autoToggle.checked }, autoToggle.checked ? "Авто-тема включена" : "Авто-тема выключена"));
  }
  const autoDay = $("#auto-theme-day"), autoNight = $("#auto-theme-night");
  if (autoDay) autoDay.value = s0.auto_theme_day ?? 8;
  if (autoNight) autoNight.value = s0.auto_theme_night ?? 20;
  const saveAutoBtn = $("#save-auto-theme");
  if (saveAutoBtn) saveAutoBtn.addEventListener("click", () => {
    const d = Math.max(0, Math.min(23, parseInt(autoDay && autoDay.value, 10) || 8));
    const n = Math.max(0, Math.min(23, parseInt(autoNight && autoNight.value, 10) || 20));
    savePatch({ auto_theme_day: d, auto_theme_night: n }, "Авто-тема сохранена");
  });

  // --- Акцент Windows ---
  const winAccToggle = $("#win-accent-toggle");
  if (winAccToggle) {
    winAccToggle.checked = !!s0.use_windows_accent;
    winAccToggle.addEventListener("change", async () => {
      if (winAccToggle.checked) {
        window.__winAccent = (await invoke("cmd_windows_accent")) || "";
      }
      await savePatch({ use_windows_accent: winAccToggle.checked }, winAccToggle.checked ? "Акцент Windows включён" : "Акцент Windows выключен");
    });
  }

  // --- Лимит истории буфера ---
  const clipLimitInput = $("#clip-limit");
  if (clipLimitInput) {
    clipLimitInput.value = s0.clip_limit || 500;
    const saveClipLimit = async () => {
      const v = Math.max(50, Math.min(2000, parseInt(clipLimitInput.value, 10) || 500));
      clipLimitInput.value = v;
      await savePatch({ clip_limit: v }, "Лимит буфера сохранён");
    };
    const b = $("#save-clip-limit");
    if (b) b.addEventListener("click", saveClipLimit);
    clipLimitInput.addEventListener("change", saveClipLimit);
  }

  // --- Win+V ---
  const winVToggle = $("#win-v-toggle");
  if (winVToggle) {
    winVToggle.checked = s0.win_v_clipboard !== false;
    winVToggle.addEventListener("change", async () => {
      const ok = await invoke("cmd_set_win_v", { enabled: winVToggle.checked });
      if (winVToggle.checked && ok === false) {
        setStatus("Win+V занят системой — используйте Ctrl+Shift+V", "");
      }
      await savePatch({ win_v_clipboard: winVToggle.checked }, winVToggle.checked ? "Win+V включён" : "Win+V отключён");
    });
  }

  // --- Скрытие строки поиска ---
  const autoHideToggle = $("#search-autohide-toggle");
  if (autoHideToggle) {
    autoHideToggle.checked = s0.search_autohide !== false;
    autoHideToggle.addEventListener("change", async () => {
      if (!autoHideToggle.checked) document.body.classList.remove("search-open");
      await savePatch({ search_autohide: autoHideToggle.checked }, autoHideToggle.checked ? "Строка поиска скрывается вниз" : "Строка поиска всегда видна");
    });
  }
  // --- Экспорт / импорт настроек ---
  const exportStatus = $("#export-status");
  const exportBtn = $("#export-settings");
  if (exportBtn) exportBtn.addEventListener("click", async () => {
    const p = await invoke("cmd_export_settings");
    if (exportStatus) exportStatus.textContent = p ? "Сохранено: " + p : "Ошибка экспорта";
  });
  const importBtn = $("#import-settings");
  const importFile = $("#import-settings-file");
  if (importBtn && importFile) {
    importBtn.addEventListener("click", () => importFile.click());
    importFile.addEventListener("change", () => {
      const file = importFile.files && importFile.files[0];
      if (!file) return;
      const reader = new FileReader();
      reader.onload = async () => {
        const res = await invoke("cmd_import_settings", { json: String(reader.result || "") });
        if (res && res.ok) {
          const cur = await invoke("cmd_get_settings");
          if (cur && cur.settings) {
            window.__settings = cur.settings;
            if (cur.settings.use_windows_accent) window.__winAccent = (await invoke("cmd_windows_accent")) || "";
            applyCustomization(cur.settings);
            syncControls();
          }
          if (exportStatus) exportStatus.textContent = "Настройки импортированы";
          setStatus("Импортировано", "teal");
        } else {
          if (exportStatus) exportStatus.textContent = "Ошибка импорта: " + ((res && res.error) || "неверный файл");
        }
        importFile.value = "";
      };
      reader.readAsText(file);
    });
  }

  const resetAllBtn = $("#reset-all-settings");
  if (resetAllBtn) resetAllBtn.addEventListener("click", async () => {
    if (!window.confirm("Сбросить все настройки к базовым? Файлы, сейф и лицензия не будут удалены.")) return;
    resetAllBtn.disabled = true;
    try {
      const res = await invoke("cmd_reset_settings");
      if (res && res.ok) {
        window.location.reload();
      } else {
        setStatus("Не удалось сбросить настройки", "");
      }
    } finally {
      resetAllBtn.disabled = false;
    }
  });

  // Синхронизация элементов управления с текущими настройками.
  function syncControls() {
    const c = current();
    setThemeActive(String(c.theme || "dark").toLowerCase());
    setZoomActive(parseInt(c.zoom, 10) || 100);
    setAccentActive(c.accent || "teal");
    setBackdropActive(c.backdrop || "off");
    setPanelActive(c.panel_width || 400, c.panel_height || 600);
    setCursorActive(c.cursor || "system");
    colorRows.forEach((row) => {
      const hex = $("#" + row.hex), pick = $("#" + row.pick);
      if (!hex) return;
      const v = normalizeHex(c[row.key]) || "";
      hex.value = v;
      if (v && pick) pick.value = v;
    });
    if (gradToggle) gradToggle.checked = c.bg_gradient !== false;
    if (angleInput) {
      const a = ((parseInt(c.bg_angle, 10) || 180) % 360 + 360) % 360;
      angleInput.value = a;
      if (angleLabel) angleLabel.textContent = a + "°";
    }
    if (glowInput) {
      const g = (c.glow_strength === undefined || c.glow_strength === null) ? 45 : c.glow_strength;
      glowInput.value = g;
      if (glowLabel) glowLabel.textContent = g + "%";
    }
    if (sizeInput) {
      const sz = parseInt(c.cursor_size, 10) || 18;
      sizeInput.value = sz;
      if (sizeLabel) sizeLabel.textContent = sz + "px";
    }
    if (densitySeg.length) setDensityActive(c.density || "normal");
    if (opInput) {
      const o = parseInt(c.panel_opacity, 10) || 94;
      opInput.value = o;
      if (opLabel) opLabel.textContent = o + "%";
    }
    if (posSeg.length) setPosActive(c.panel_position || "auto");
    if (autoToggle) autoToggle.checked = !!c.auto_theme;
    if (autoDay) autoDay.value = c.auto_theme_day ?? 8;
    if (autoNight) autoNight.value = c.auto_theme_night ?? 20;
    if (winAccToggle) winAccToggle.checked = !!c.use_windows_accent;
    if (clipLimitInput) clipLimitInput.value = c.clip_limit || 500;
    if (winVToggle) winVToggle.checked = c.win_v_clipboard !== false;
    if (autoHideToggle) autoHideToggle.checked = c.search_autohide !== false;
  }
  syncControls();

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
  let cachedSettings = null;
  async function currentSettings() {
    if (cachedSettings) return cachedSettings;
    const cur = await invoke("cmd_get_settings");
    cachedSettings = cur ? cur.settings : {};
    return cachedSettings;
  }

  async function renderRoots() {
    const roots = await invoke("cmd_roots");
    const list = $("#roots-list");
    list.innerHTML = "";
    (roots && roots.roots || []).forEach((root) => {
      const li = document.createElement("li");
      li.innerHTML =
        '<span class="item-main">' + escapeHtml(root) + "</span>" +
        '<span class="item-actions"><button class="tool-btn danger" data-root="' + escapeHtml(root) + '">Удалить</button></span>';
      li.querySelector("button").addEventListener("click", async () => {
        const cur = await invoke("cmd_roots");
        const next = (cur && cur.roots || []).filter((r) => r !== root);
        const settings = await currentSettings();
        settings.roots = next;
        await invoke("cmd_save_settings", { settings });
        renderRoots();
      });
      list.appendChild(li);
    });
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

  $("#reindex").addEventListener("click", async () => {
    const st = $("#reindex-status");
    st.textContent = "Индексация запущена, может занять время…";
    await invoke("cmd_reindex");
    setTimeout(() => { st.textContent = "Индекс перестраивается в фоне."; }, 300);
  });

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
      li.innerHTML =
        '<span class="item-main">' +
          "<strong>" + escapeHtml(rule.name) + "</strong>" +
          '<div class="item-sub">' + escapeHtml(rule.description) + "</div>" +
        "</span>" +
        '<span class="item-actions">' +
          '<span class="badge ' + (rule.enabled ? "on" : "off") + '">' + (rule.enabled ? "вкл" : "выкл") + "</span>" +
          '<button class="tool-btn" data-act="toggle" data-id="' + rule.id + '">' + (rule.enabled ? "Выключить" : "Включить") + "</button>" +
          '<button class="tool-btn danger" data-act="del" data-id="' + rule.id + '">Удалить</button>' +
        "</span>";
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
    status.textContent = data ? data.rules.length + " правил" : "";
  }

  $("#run-rules").addEventListener("click", async () => {
    const res = await invoke("cmd_run_rules", { dryRun: true });
    if (!res) return;
    preview.innerHTML = "";
    prevStatus.textContent = res.message || "";
    (res.preview || []).forEach((row) => {
      const li = document.createElement("li");
      li.innerHTML =
        '<span class="item-main">' +
          "<strong>" + escapeHtml(row.rule_name) + "</strong>" +
          '<div class="item-sub">' + escapeHtml(row.source) + " → " + escapeHtml(row.destination) + "</div>" +
        "</span>" +
        '<span class="badge ' + (row.blocked ? "off" : "on") + '">' +
          (row.blocked ? "пропуск: " + escapeHtml(row.reason || "") : "применить") +
        "</span>";
      preview.appendChild(li);
    });
    if (!(res.preview || []).length) {
      preview.innerHTML = '<li class="empty-hint">Нет операций</li>';
    }
  });

  $("#add-rule").addEventListener("click", () => {
    const name = prompt("Имя правила (например: PDF в папку Documents/PDF):", "PDF → папка");
    if (!name) return;
    const ext = prompt("Расширение файлов (например: pdf):", "pdf");
    if (!ext) return;
    const target = prompt("Куда перемещать ." + (ext || "file") + "? (пустой путь = переименовать с датой):", "");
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
  const byId = new Map();

  async function render() {
    const data = await invoke("cmd_journal", { activeOnly: activeCb.checked });
    list.innerHTML = "";
    byId.clear();
    const entries = data && data.entries || [];
    if (entries.length === 0) {
      list.innerHTML = '<li class="empty-hint">Журнал пуст</li>';
      return;
    }
    entries.forEach((entry) => {
      byId.set(entry.id, entry);
      const li = document.createElement("li");
      li.innerHTML =
        '<span class="item-main">' +
          "<strong>" + escapeHtml(entry.op) + " · " + escapeHtml(entry.rule_name) + "</strong>" +
          '<div class="item-sub">' + escapeHtml(entry.source_path) + " → " + escapeHtml(entry.destination_path) + "</div>" +
          '<div class="item-sub">' + escapeHtml(entry.ts) + (entry.message ? " · " + escapeHtml(entry.message) : "") + "</div>" +
        "</span>" +
        '<span class="item-actions">' +
          (entry.undone ? "" : '<input type="checkbox" class="j-sel" data-id="' + entry.id + '" title="Выбрать для отката" />') +
          '<span class="badge ' + (entry.undone ? "off" : "on") + '">' + (entry.undone ? "отменено" : "активно") + "</span>" +
          (entry.undone ? "" : '<button class="tool-btn yellow" data-id="' + entry.id + '">Откатить</button>') +
        "</span>";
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
  const undoSelected = $("#undo-selected");
  if (undoSelected) undoSelected.addEventListener("click", async () => {
    const ids = $$("#journal-list .j-sel:checked").map((el) => parseInt(el.dataset.id, 10));
    const selected = ids.map((id) => byId.get(id)).filter(Boolean);
    if (selected.length === 0) return;
    // Откатываем в обратном порядке (сначала последние операции).
    selected.sort((a, b) => b.id - a.id);
    await invoke("cmd_undo", { entries: selected });
    render();
  });

  render();
}

// ======== БУФЕР ОБМЕНА (вкладка главного окна) ========
async function initClipboard() {
  const list = $("#clip-list");
  const search = $("#clip-search");
  if (!list) return;
  let seq = 0;
  let timer = null;
  // Мгновенное обновление списка при новых копиях (событие из Rust-слушателя буфера).
  const clipEv = window.__TAURI__ && window.__TAURI__.event;
  if (clipEv && clipEv.listen) {
    clipEv.listen("clip-updated", () => { clearTimeout(timer); timer = setTimeout(render, 100); });
  }

  function previewText(c) {
    const t = String(c.text || "").replace(/\s+/g, " ").trim();
    return t.length > 160 ? t.slice(0, 160) + "…" : t;
  }
  function kindLabel(kind) {
    return kind === "link" ? "Ссылка" : kind === "files" ? "Файлы" : kind === "image" ? "Изображение" : "Текст";
  }
  function iconForClip(kind) {
    return kind === "link" ? "🔗" : kind === "files" ? "📁" : kind === "image" ? "🖼" : "📄";
  }

  async function render() {
    const my = ++seq;
    const q = search ? search.value.trim() : "";
    const items = await invoke("cmd_clip_list", { query: q || null });
    if (my !== seq) return;
    list.innerHTML = "";
    const arr = items || [];
    if (arr.length === 0) {
      list.innerHTML = '<li class="empty-hint">' + (q ? "Ничего не найдено" : "История буфера пуста — скопируйте что-нибудь") + "</li>";
      return;
    }
    let thumbSlots = 24;
    arr.forEach((c) => {
      const li = document.createElement("li");
      const autoThumb = c.kind === "image" && c.has_image && thumbSlots > 0;
      if (autoThumb) thumbSlots--;
      const metaKind = c.kind === "image" && String(c.text || "").startsWith("Скриншот")
        ? "Скриншот"
        : kindLabel(c.kind);
      li.innerHTML =
        '<span class="item-main">' +
          "<strong>" + iconForClip(c.kind) + " " + escapeHtml(previewText(c)) + "</strong>" +
          '<div class="item-sub">' + escapeHtml(metaKind) + " · " + escapeHtml(c.sub) + " · " + escapeHtml(c.ts) + (c.pinned ? " · 📌 закреплено" : "") + "</div>" +
        "</span>" +
        '<span class="item-actions">' +
          '<button class="tool-btn" data-act="copy">Копировать</button>' +
          '<button class="tool-btn" data-act="paste">Вставить</button>' +
          (c.has_image && !autoThumb ? '<button class="tool-btn" data-act="preview">Показать</button>' : "") +
          (c.kind === "image" ? '<button class="tool-btn" data-act="ocr">Текст (OCR)</button>' : "") +
          '<button class="tool-btn" data-act="pin">' + (c.pinned ? "Открепить" : "Закрепить") + "</button>" +
          '<button class="tool-btn danger" data-act="del">Удалить</button>' +
        "</span>";
      li.querySelectorAll("button").forEach((btn) => btn.addEventListener("click", async (e) => {
        e.stopPropagation();
        const act = btn.dataset.act;
        if (act === "copy") { await invoke("cmd_clip_copy", { id: c.id, paste: false }); }
        else if (act === "paste") { await invoke("cmd_clip_copy", { id: c.id, paste: true }); }
        else if (act === "pin") { await invoke("cmd_clip_pin", { id: c.id, pinned: !c.pinned }); render(); }
        else if (act === "del") { await invoke("cmd_clip_delete", { id: c.id }); render(); }
        else if (act === "ocr") {
          const text = await invoke("cmd_clip_ocr", { id: c.id });
          if (typeof text === "string" && text.trim()) {
            window.alert("Распознанный текст:\n\n" + text);
          } else {
            window.alert("Текст на изображении не распознан.");
          }
        }
        else if (act === "preview") {
          const existing = li.querySelector("img.clip-thumb");
          if (existing) { existing.remove(); btn.textContent = "Показать"; return; }
          const data = await invoke("cmd_clip_image_data", { id: c.id });
          if (data) {
            const img = document.createElement("img");
            img.className = "clip-thumb";
            img.src = data;
            li.querySelector(".item-main").appendChild(img);
            btn.textContent = "Скрыть";
          }
        }
      }));
      list.appendChild(li);
      if (autoThumb) {
        invoke("cmd_clip_thumb_data", { id: c.id, maxSide: 520 }).then((data) => {
          if (!data || !li.isConnected) return;
          const main = li.querySelector(".item-main");
          if (!main || main.querySelector("img.clip-thumb")) return;
          const img = document.createElement("img");
          img.className = "clip-thumb";
          img.alt = "Скриншот из буфера обмена";
          img.title = "Скриншот сохранён в буфере обмена";
          img.src = data;
          main.appendChild(img);
        });
      }
    });
  }

  if (search) search.addEventListener("input", () => { clearTimeout(timer); timer = setTimeout(render, 150); });
  const cleanupMsg = (text) => {
    const el = $("#clip-cleanup-msg");
    if (el) el.textContent = text || "";
  };
  const clearBtn = $("#clip-clear");
  if (clearBtn) clearBtn.addEventListener("click", async () => {
    if (!window.confirm("Очистить историю буфера? Закреплённые записи останутся.")) return;
    await invoke("cmd_clip_clear", { keepPinned: true });
    cleanupMsg("");
    render();
  });
  const dedupBtn = $("#clip-dedup");
  if (dedupBtn) dedupBtn.addEventListener("click", async () => {
    if (!window.confirm("Удалить повторяющиеся записи из истории буфера? Закреплённые записи останутся.")) return;
    dedupBtn.disabled = true;
    try {
      const res = await invoke("cmd_clip_dedup");
      const n = res && typeof res.removed === "number" ? res.removed : 0;
      cleanupMsg(n ? "Удалено копий: " + n : "Копий в истории не найдено.");
      render();
    } finally {
      dedupBtn.disabled = false;
    }
  });
  const cleanImagesBtn = $("#clip-clean-images");
  if (cleanImagesBtn) cleanImagesBtn.addEventListener("click", async () => {
    const sel = $("#clip-old-age");
    const days = parseInt(sel ? sel.value : "30", 10) || 0;
    const ageText = days <= 0 ? "все скриншоты" : "скриншоты старше " + days + (days === 1 ? " дня" : " дней");
    if (!window.confirm("Удалить " + ageText + " из истории буфера? Закреплённые записи останутся.")) return;
    cleanImagesBtn.disabled = true;
    try {
      const res = await invoke("cmd_clip_delete_old_images", { olderThanDays: days });
      const n = res && typeof res.removed === "number" ? res.removed : 0;
      const files = res && typeof res.files_removed === "number" ? res.files_removed : 0;
      const kb = res && res.bytes_freed ? Math.round(res.bytes_freed / 1024) : 0;
      cleanupMsg(n ? "Удалено скриншотов: " + n + (files ? ", файлов: " + files : "") + (kb ? ", освобождено: " + kb + " КБ" : "") : "Подходящих старых скриншотов не найдено.");
      render();
    } finally {
      cleanImagesBtn.disabled = false;
    }
  });
  const addBtn = $("#clip-add-snippet");
  if (addBtn) addBtn.addEventListener("click", async () => {
    const text = window.prompt("Текст сниппета (будет закреплён):");
    if (text && text.trim()) { await invoke("cmd_clip_add_snippet", { text }); render(); }
  });

  render();
}

// ======== МАКРОСЫ (запись и воспроизведение действий) ========
async function initMacrosLegacy() {
  const list = $("#macro-list");
  if (!list) return;
  const msgEl = $("#macro-msg");
  const infoEl = $("#macro-record-info");
  const chipEl = $("#macro-status-chip");
  const startBtn = $("#macro-record-start");
  const stopBtn = $("#macro-record-stop");
  const cancelBtn = $("#macro-record-cancel");
  const playStopBtn = $("#macro-play-stop");
  const repeatEl = $("#macro-repeat");
  const speedEl = $("#macro-speed");
  const setMsg = (t) => { if (msgEl) msgEl.textContent = t || ""; };
  const fmtDur = (ms) => {
    const s = Math.max(0, Number(ms) || 0) / 1000;
    if (s < 60) return s.toFixed(1).replace(".0", "") + " с";
    return Math.floor(s / 60) + " мин " + Math.round(s % 60) + " с";
  };
  function renderList(items) {
    list.innerHTML = "";
    if (!items.length) {
      list.innerHTML = '<li class="empty-hint">Макросов пока нет — нажмите «Начать запись», выполните действия и остановите запись.</li>';
      return;
    }
    items.forEach((m) => {
      const li = document.createElement("li");
      const count = Number(m.event_count) || 0;
      const dur = Number(m.duration_ms) || 0;
      const when = m.updated_at ? new Date(m.updated_at * 1000).toLocaleString("ru-RU") : "";
      li.innerHTML =
        '<span class="item-main"><strong>' + escapeHtml(m.name || "Макрос") + '</strong>' +
        '<div class="item-sub">Событий: ' + count + ' · Длительность: ' + fmtDur(dur) + (when ? ' · ' + escapeHtml(when) : '') + '</div></span>' +
        '<span class="item-actions">' +
          '<button class="tool-btn" data-act="play">▶ Воспроизвести</button>' +
          '<button class="tool-btn" data-act="rename">Переименовать</button>' +
          '<button class="tool-btn danger" data-act="del">Удалить</button>' +
        '</span>';
      li.querySelectorAll("button").forEach((btn) => btn.addEventListener("click", async () => {
        const act = btn.dataset.act;
        if (act === "play") {
          const rep = Math.max(0, Math.min(9999, parseInt(repeatEl ? repeatEl.value : "1", 10) || 0));
          const spd = Math.min(4, Math.max(0.25, parseFloat(speedEl ? speedEl.value : "1") || 1));
          if (repeatEl) repeatEl.value = rep;
          const res = await invoke("cmd_macro_play", { id: m.id, repeat: rep, speed: spd });
          if (res) setMsg("Воспроизведение: " + (m.name || "макрос") + (rep === 0 ? " (бесконечно)" : " ×" + rep) + " · " + spd + "×");
          else setMsg("Не удалось запустить макрос — возможно, идёт запись или другой макрос ещё воспроизводится.");
        } else if (act === "rename") {
          const nn = window.prompt("Новое название макроса:", m.name || "");
          if (nn && nn.trim()) {
            const itemsNext = await invoke("cmd_macro_rename", { id: m.id, name: nn.trim() });
            if (Array.isArray(itemsNext)) renderList(itemsNext);
          }
        } else if (act === "del") {
          if (!window.confirm("Удалить макрос «" + (m.name || "Макрос") + "»?")) return;
          const itemsNext = await invoke("cmd_macro_delete", { id: m.id });
          if (Array.isArray(itemsNext)) renderList(itemsNext);
        }
      }));
      list.appendChild(li);
    });
  }
  async function refresh() {
    const items = await invoke("cmd_macro_list");
    renderList(Array.isArray(items) ? items : []);
  }
  function applyStatus(st) {
    const rec = !!(st && st.recording);
    const play = !!(st && st.playing);
    if (chipEl) {
      chipEl.textContent = rec ? "Запись…" : play ? "Воспроизведение…" : "Готово";
      chipEl.className = "chip" + (rec || play ? " chip-teal" : "");
    }
    if (infoEl) {
      if (rec) infoEl.textContent = "Записано событий: " + (st.recorded_events || 0);
      else if (play) infoEl.textContent = "Повтор " + ((st.done_loops || 0) + 1) + (st.repeat === 0 ? " (бесконечно)" : " из " + st.repeat);
      else infoEl.textContent = "";
    }
    if (startBtn) startBtn.hidden = rec || play;
    if (stopBtn) stopBtn.hidden = !rec;
    if (cancelBtn) cancelBtn.hidden = !rec;
    if (playStopBtn) playStopBtn.hidden = !play;
  }
  if (startBtn) startBtn.addEventListener("click", async () => {
    const st = await invoke("cmd_macro_record_start");
    if (st) { setMsg("Идёт запись — выполняйте действия в нужных окнах."); applyStatus(st); }
    else setMsg("Не удалось начать запись: проверьте, не идёт ли уже воспроизведение.");
  });
  if (stopBtn) stopBtn.addEventListener("click", async () => {
    stopBtn.disabled = true;
    try {
      const res = await invoke("cmd_macro_record_stop");
      if (res && res.id) { setMsg("Макрос сохранён: " + res.name); await refresh(); }
      else setMsg("Не удалось сохранить макрос — возможно, он пуст или перехват ещё не запустился.");
      const st = await invoke("cmd_macro_status");
      if (st) applyStatus(st);
    } finally { stopBtn.disabled = false; }
  });
  if (cancelBtn) cancelBtn.addEventListener("click", async () => {
    const st = await invoke("cmd_macro_record_cancel");
    setMsg("Запись отменена.");
    if (st) applyStatus(st);
  });
  if (playStopBtn) playStopBtn.addEventListener("click", async () => {
    const st = await invoke("cmd_macro_stop");
    setMsg("Останавливаю воспроизведение…");
    if (st) applyStatus(st);
  });
  let prev = { recording: false, playing: false };
  async function poll() {
    const st = await invoke("cmd_macro_status");
    if (st) {
      const was = prev;
      prev = { recording: !!st.recording, playing: !!st.playing };
      applyStatus(st);
      if ((was.recording && !st.recording) || (was.playing && !st.playing)) await refresh();
    }
    setTimeout(poll, 350);
  }
  await refresh();
  poll();
}

// ======== МАКРОСЫ v2: шаги, редактор, папки/теги/избранное, импорт/экспорт ========
async function initMacros() {
  const list = $("#macro-list");
  if (!list) return;
  const msg = (t) => { const el = $("#macro-msg"); if (el) el.textContent = t || ""; };
  const fmtDur = (ms) => {
    const s = Math.max(0, Number(ms) || 0) / 1000;
    if (s < 60) return s.toFixed(1).replace(".0", "") + " с";
    return Math.floor(s / 60) + " мин " + Math.round(s % 60) + " с";
  };
  let all = [];
  let detail = null;
  let checked = new Set();
  let lastShotPath = "";
  let status = { recording: false, playing: false, paused: false };

  const label = (ev) => {
    switch (ev.type) {
      case "move": return "Курсор → (" + ev.x + ", " + ev.y + ")";
      case "button_down": return "Нажать " + ev.button + " (" + ev.x + ", " + ev.y + ")";
      case "button_up": return "Отпустить " + ev.button + " (" + ev.x + ", " + ev.y + ")";
      case "wheel": return "Прокрутка " + ev.delta + " в (" + ev.x + ", " + ev.y + ")";
      case "key_down": return "Клавиша вниз (VK " + ev.vk + ")";
      case "key_up": return "Клавиша вверх (VK " + ev.vk + ")";
      case "wait": return "Пауза " + (ev.ms || 0) + " мс";
      case "text": return "Ввести текст: " + ev.text;
      case "type_secret": return "Ввести пароль из сейфа (ID " + ev.secret_id + ") — значение не хранится в макросе";
      case "open_url": return "Открыть сайт: " + ev.url;
      case "launch": return "Запустить: " + ev.path;
      case "focus_window": return "Активировать окно: " + ev.title;
      case "set_var": return "Переменная " + ev.name + " = " + ev.value;
      case "calc_var": return "Вычислить " + ev.name + " = " + ev.expr;
      case "repeat_start": return "Повтор блока ×" + ev.count;
      case "repeat_end": return "Конец повтора";
      case "foreach_file": return "Цикл по файлам: " + ev.folder + " / " + ev.pattern + " → {" + ev.var_name + "}";
      case "foreach_end": return "Конец цикла";
      case "if_window": return "Если окно " + (ev.negate ? "НЕ " : "") + "активно: " + ev.title;
      case "if_pixel": return "Если пиксель (" + ev.x + "," + ev.y + ") #" + ev.color + " ±" + ev.tolerance;
      case "if_image": return "Если найдено изображение: " + ev.path + " (допуск ±" + ev.tolerance + ")";
      case "endif": return "Конец условия";
      case "hotkey": return "Нажать " + ev.keys;
      case "window_layout": return "Окно «" + ev.title + "» → (" + ev.x + ", " + ev.y + "), " + ev.width + "×" + ev.height;
      default: return ev.type || "шаг";
    }
  };
  const risky = (events) => events.some((e) => e.type === "open_url" || e.type === "launch");

  const renderList = (items) => {
    all = items || [];
    list.innerHTML = "";
    if (!all.length) {
      list.innerHTML = '<li class="empty-hint">Макросов нет. Нажмите «Начать запись» или импортируйте JSON.</li>';
      return;
    }
    all.forEach((m) => {
      const li = document.createElement("li");
      const parts = [];
      parts.push("Шагов: " + (m.event_count || 0));
      parts.push("Длительность: " + fmtDur(m.duration_ms));
      if (m.folder) parts.push("Папка: " + m.folder);
      if (m.tags) parts.push("Теги: " + m.tags);
      if (m.window_title) parts.push("Окно: " + m.window_title);
      if (m.hotkey) parts.push("Хоткей: " + m.hotkey);
      li.innerHTML =
        '<span class="item-main"><label class="opt-check"><input type="checkbox" class="macro-check" data-id="' + m.id + '"' + (checked.has(m.id) ? " checked" : "") + ' /></label> ' +
        '<strong>' + (m.favorite ? "★ " : "") + escapeHtml(m.name || "Макрос") + '</strong>' +
        '<div class="item-sub">' + escapeHtml(parts.join(" · ")) + '</div></span>' +
        '<span class="item-actions">' +
        '<button class="tool-btn" data-act="play" data-id="' + m.id + '">▶</button>' +
        '<button class="tool-btn" data-act="steps" data-id="' + m.id + '">Шаги</button>' +
        '<button class="tool-btn" data-act="star" data-id="' + m.id + '">' + (m.favorite ? "☆" : "★") + '</button>' +
        '<button class="tool-btn" data-act="dup" data-id="' + m.id + '">Дублировать</button>' +
        '<button class="tool-btn" data-act="rename" data-id="' + m.id + '">Переименовать</button>' +
        '<button class="tool-btn danger" data-act="del" data-id="' + m.id + '">Удалить</button>' +
        '</span>';
      list.appendChild(li);
    });
  };

  async function refresh() {
    const q = ($("#macro-search") && $("#macro-search").value.trim()) || null;
    const fav = !!($("#macro-fav-filter") && $("#macro-fav-filter").checked);
    const items = await invoke("cmd_macro_list", { query: q, favoriteOnly: fav });
    renderList(Array.isArray(items) ? items : []);
  }
  async function refreshRuns() {
    const ul = $("#macro-runs");
    if (!ul) return;
    const runs = await invoke("cmd_macro_runs");
    ul.innerHTML = "";
    if (!Array.isArray(runs) || !runs.length) {
      ul.innerHTML = '<li class="empty-hint">Запусков пока не было.</li>';
      return;
    }
    runs.forEach((r) => {
      const li = document.createElement("li");
      const when = r.started_at ? new Date(r.started_at * 1000).toLocaleString("ru-RU") : "";
      li.innerHTML = '<span class="item-main"><strong>' + escapeHtml(r.name || "—") + '</strong><div class="item-sub">' +
        escapeHtml((when ? when + " · " : "") + "циклов: " + r.loops + " · " + fmtDur(r.duration_ms) + " · " + r.status) + '</div></span>';
      ul.appendChild(li);
    });
  }

  async function playMacro(id) {
    if (status.recording || status.playing) { msg("Сначала остановите текущую запись или воспроизведение."); return; }
    const d = await invoke("cmd_macro_get", { id });
    if (!d) { msg("Макрос не найден."); return; }
    const safeEl = $("#macro-safe-mode");
    const needConfirm = !safeEl || safeEl.checked || risky(d.events || []);
    if (needConfirm && !window.confirm("Запустить макрос «" + (d.name || "") + "»? Шагов: " + ((d.events || []).length) + (risky(d.events || []) ? " (есть сайты/программы/пароли)" : "") + ".")) return;
    const rep = Math.max(0, Math.min(9999, parseInt(($("#macro-repeat") || {}).value || "1", 10) || 0));
    const spd = Math.min(4, Math.max(0.25, parseFloat(($("#macro-speed") || {}).value || "1") || 1));
    const maxSecs = Math.max(0, parseInt(($("#macro-max-secs") || {}).value || "300", 10) || 0);
    const res = await invoke("cmd_macro_play", { id, repeat: rep, speed: spd, maxSecs });
    if (res) { msg("Воспроизведение: " + (d.name || "макрос") + (rep === 0 ? " (бесконечно)" : " ×" + rep) + " · " + spd + "×"); }
    else msg("Не удалось запустить макрос: проверьте, что запись остановлена и макрос не пуст.");
  }

  async function openEditor(id) {
    const d = await invoke("cmd_macro_get", { id });
    if (!d) { msg("Не удалось открыть макрос."); return; }
    detail = d;
    const ed = $("#macro-editor"); if (ed) ed.hidden = false;
    const empty = $("#macro-editor-empty"); if (empty) empty.hidden = true;
    $("#macro-edit-name").value = d.name || "";
    $("#macro-edit-hotkey").value = d.hotkey || "";
    $("#macro-edit-folder").value = d.folder || "";
    $("#macro-edit-tags").value = d.tags || "";
    $("#macro-edit-fav").checked = !!d.favorite;
    $("#macro-edit-window").textContent = d.window_title ? "Записан в окне: " + d.window_title : "Окно записи не указано";
    renderSteps();
  }
  function renderSteps() {
    const ul = $("#macro-steps"); if (!ul || !detail) return;
    const events = detail.events || [];
    $("#macro-editor-title").textContent = "Редактор шагов: " + (detail.name || "");
    $("#macro-editor-meta").textContent = "Шагов: " + events.length + " · " + fmtDur(events.reduce((s, e) => s + (Number(e.delay_ms) || 0), 0));
    ul.innerHTML = "";
    if (!events.length) { ul.innerHTML = '<li class="empty-hint">Шагов нет — добавьте шаг или паузу.</li>'; return; }
    events.forEach((ev, i) => {
      const li = document.createElement("li");
      li.draggable = true;
      li.dataset.i = i;
      li.innerHTML = '<span class="macro-drag" title="Перетащить">☰</span><span class="macro-num">' + (i + 1) + '.</span>' +
        '<span class="item-main"><div>' + escapeHtml(label(ev)) + '</div>' +
        '<div class="item-sub">' + escapeHtml(ev.type || "") + '</div></span>' +
        '<span class="item-actions">' +
        'задержка <input class="text-input small-input macro-delay" data-i="' + i + '" type="number" min="0" max="30000" value="' + (Number(ev.delay_ms) || 0) + '" /> мс ' +
        '<button class="tool-btn" data-act="edit" data-i="' + i + '">Изменить</button>' +
        '<button class="tool-btn" data-act="up" data-i="' + i + '">↑</button>' +
        '<button class="tool-btn" data-act="down" data-i="' + i + '">↓</button>' +
        '<button class="tool-btn" data-act="copy" data-i="' + i + '">⧉</button>' +
        '<button class="tool-btn danger" data-act="del" data-i="' + i + '">Удалить</button>' +
        '</span>';
      ul.appendChild(li);
    });
  }
  function editStep(ev) {
    const ask = (prompt, cur) => { const v = window.prompt(prompt, cur == null ? "" : String(cur)); return v == null ? null : v; };
    let v;
    switch (ev.type) {
      case "wait": v = ask("Пауза, мс:", ev.ms); if (v == null) return; ev.ms = Math.max(0, parseInt(v, 10) || 0); break;
      case "text": v = ask("Текст (можно {переменная}):", ev.text); if (v == null) return; ev.text = v; break;
      case "type_secret": v = ask("ID записи в сейфе паролей:", ev.secret_id); if (v == null) return; ev.secret_id = parseInt(v, 10) || 0; break;
      case "open_url": v = ask("URL:", ev.url); if (v == null) return; ev.url = v; break;
      case "launch": v = ask("Путь/программа:", ev.path); if (v == null) return; ev.path = v; break;
      case "focus_window": v = ask("Заголовок окна:", ev.title); if (v == null) return; ev.title = v; break;
      case "set_var": v = ask("Имя=значение:", ev.name + "=" + ev.value); if (v == null) return; { const p = v.split("="); ev.name = (p.shift() || "").trim(); ev.value = p.join("="); } break;
      case "calc_var": v = ask("Имя=выражение (например x+5):", ev.name + "=" + ev.expr); if (v == null) return; { const p = v.split("="); ev.name = (p.shift() || "").trim(); ev.expr = p.join("="); } break;
      case "repeat_start": v = ask("Сколько раз повторить блок:", ev.count); if (v == null) return; ev.count = Math.max(1, parseInt(v, 10) || 1); break;
      case "foreach_file": v = ask("Папка|маска|переменная:", ev.folder + "|" + ev.pattern + "|" + ev.var_name); if (v == null) return; { const p = v.split("|"); ev.folder = (p[0] || "").trim(); ev.pattern = (p[1] || "*").trim(); ev.var_name = (p[2] || "file").trim(); } break;
      case "if_window": v = ask("Заголовок окна (префикс ! — НЕ активно):", ev.title); if (v == null) return; ev.negate = v.trim().startsWith("!"); ev.title = v.trim().replace(/^!/, ""); break;
      case "if_pixel": v = ask("x|y|RRGGBB|допуск:", ev.x + "|" + ev.y + "|" + ev.color + "|" + ev.tolerance); if (v == null) return; { const p = v.split("|"); ev.x = parseInt(p[0], 10) || 0; ev.y = parseInt(p[1], 10) || 0; ev.color = (p[2] || "").trim(); ev.tolerance = Math.min(255, parseInt(p[3], 10) || 10); } break;
      case "if_image": v = ask("Путь к картинке-образцу|допуск|! (отрицание):", ev.path + "|" + ev.tolerance + (ev.negate ? "|!" : "")); if (v == null) return; { const p = v.split("|"); ev.path = (p[0] || "").trim(); ev.tolerance = Math.min(255, parseInt(p[1], 10) || 10); ev.negate = (p[2] || "").trim() === "!"; } break;
      case "hotkey": v = ask("Сочетание (Ctrl+S, Tab, Enter, Alt+F4):", ev.keys); if (v == null) return; ev.keys = v.trim(); break;
      case "window_layout": v = ask("Заголовок окна|x|y|ширина|высота:", ev.title + "|" + ev.x + "|" + ev.y + "|" + ev.width + "|" + ev.height); if (v == null) return; { const p = v.split("|"); ev.title = (p[0] || "").trim(); ev.x = parseInt(p[1], 10) || 0; ev.y = parseInt(p[2], 10) || 0; ev.width = Math.max(1, parseInt(p[3], 10) || 800); ev.height = Math.max(1, parseInt(p[4], 10) || 600); } break;
      default: msg("У этого шага нет параметров для редактирования — можно изменить задержку."); return;
    }
    renderSteps();
  }
  function addStep() {
    if (!detail) return;
    const type = $("#macro-add-type").value;
    const ev = { type, delay_ms: 0 };
    if (type === "wait") { const v = window.prompt("Пауза, мс:", "500"); if (v == null) return; ev.ms = Math.max(0, parseInt(v, 10) || 0); }
    else if (type === "text") { const v = window.prompt("Текст:", ""); if (v == null) return; ev.text = v; }
    else if (type === "type_secret") { const v = window.prompt("ID пароля из сейфа паролей (сейф должен быть разблокирован при запуске):", ""); if (v == null) return; ev.secret_id = parseInt(v, 10) || 0; }
    else if (type === "open_url") { const v = window.prompt("URL:", "https://"); if (v == null) return; ev.url = v; }
    else if (type === "launch") { const v = window.prompt("Путь/программа:", ""); if (v == null) return; ev.path = v; }
    else if (type === "focus_window") { const v = window.prompt("Заголовок окна:", ""); if (v == null) return; ev.title = v; }
    else if (type === "set_var") { const v = window.prompt("Имя=значение:", ""); if (v == null) return; const p = v.split("="); ev.name = (p.shift() || "").trim(); ev.value = p.join("="); }
    else if (type === "calc_var") { const v = window.prompt("Имя=выражение:", ""); if (v == null) return; const p = v.split("="); ev.name = (p.shift() || "").trim(); ev.expr = p.join("="); }
    else if (type === "repeat_start") { const v = window.prompt("Повторить блок N раз:", "2"); if (v == null) return; ev.count = Math.max(1, parseInt(v, 10) || 1); }
    else if (type === "foreach_file") { const v = window.prompt("Папка|маска|переменная:", "C:\\Temp|*.txt|file"); if (v == null) return; const p = v.split("|"); ev.folder = p[0] || ""; ev.pattern = p[1] || "*"; ev.var_name = p[2] || "file"; }
    else if (type === "if_window") { const v = window.prompt("Заголовок окна (префикс ! — НЕ активно):", ""); if (v == null) return; ev.negate = v.trim().startsWith("!"); ev.title = v.trim().replace(/^!/, ""); }
    else if (type === "if_pixel") { const v = window.prompt("x|y|RRGGBB|допуск:", "0|0|FFFFFF|10"); if (v == null) return; const p = v.split("|"); ev.x = parseInt(p[0], 10) || 0; ev.y = parseInt(p[1], 10) || 0; ev.color = (p[2] || "").trim(); ev.tolerance = Math.min(255, parseInt(p[3], 10) || 10); }
    else if (type === "if_image") { const v = window.prompt("Путь к PNG/BMP-образцу|допуск|! (отрицание):", "C:\\Temp\\button.png|20"); if (v == null) return; const p = v.split("|"); ev.path = (p[0] || "").trim(); ev.tolerance = Math.min(255, parseInt(p[1], 10) || 20); ev.negate = (p[2] || "").trim() === "!"; }
    else if (type === "hotkey") { const v = window.prompt("Сочетание клавиш (Ctrl+S, Tab, Enter, Alt+F4):", "Tab"); if (v == null) return; ev.keys = v.trim(); }
    else if (type === "window_layout") { const v = window.prompt("Заголовок окна|x|y|ширина|высота:", "Блокнот|0|0|960|1080"); if (v == null) return; const p = v.split("|"); ev.title = (p[0] || "").trim(); ev.x = parseInt(p[1], 10) || 0; ev.y = parseInt(p[2], 10) || 0; ev.width = Math.max(1, parseInt(p[3], 10) || 960); ev.height = Math.max(1, parseInt(p[4], 10) || 1080); }
    ev.delay_ms = 0;
    detail.events.push(ev);
    renderSteps();
  }
  async function saveEditor() {
    if (!detail) return;
    const name = $("#macro-edit-name").value.trim() || detail.name;
    const hotkey = ($("#macro-edit-hotkey")?.value || "").trim();
    const folder = $("#macro-edit-folder").value.trim();
    const tags = $("#macro-edit-tags").value.trim();
    const favorite = $("#macro-edit-fav").checked;
    const res = await invoke("cmd_macro_update", { id: detail.id, name, events: detail.events, folder, tags, favorite, hotkey });
    if (Array.isArray(res)) {
      renderList(res);
      detail.name = name; detail.hotkey = hotkey; detail.folder = folder; detail.tags = tags; detail.favorite = favorite;
      msg("Макрос сохранён (резервная копия создана автоматически)." + (hotkey ? " Хоткей: " + hotkey : ""));
    } else msg("Не удалось сохранить макрос (проверьте формат хоткея).");
  }

  $("#macro-search")?.addEventListener("input", () => refresh());
  $("#macro-fav-filter")?.addEventListener("change", () => refresh());
  $("#macro-refresh")?.addEventListener("click", () => { refresh(); refreshRuns(); });
  $("#macro-open-folder")?.addEventListener("click", () => invoke("cmd_macro_open_folder", { path: null }));
  $("#macro-record-start")?.addEventListener("click", async () => {
    const st = await invoke("cmd_macro_record_start");
    if (st) { msg("Запись начнётся через 3 секунды — переключитесь в нужное окно."); applyStatus(st); }
    else msg("Не удалось начать запись: возможно, идёт воспроизведение.");
  });
  $("#macro-record-stop")?.addEventListener("click", async () => {
    const res = await invoke("cmd_macro_record_stop");
    if (res && res.id) { msg("Макрос сохранён: " + res.name + (res.window_title ? " (окно: " + res.window_title + ")" : "")); refresh(); }
    else msg("Не удалось сохранить макрос — возможно, он пуст.");
    const st = await invoke("cmd_macro_status"); if (st) applyStatus(st);
  });
  $("#macro-record-cancel")?.addEventListener("click", async () => {
    const st = await invoke("cmd_macro_record_cancel"); msg("Запись отменена."); if (st) applyStatus(st);
  });
  $("#macro-play-stop")?.addEventListener("click", async () => {
    const st = await invoke("cmd_macro_stop"); msg("Останавливаю воспроизведение…"); if (st) applyStatus(st);
  });
  $("#macro-pause")?.addEventListener("click", async () => {
    const st = status.paused ? await invoke("cmd_macro_resume") : await invoke("cmd_macro_pause");
    if (st) { applyStatus(st); msg(st.paused ? "Пауза — нажмите «Продолжить»." : "Продолжаю выполнение."); }
  });

  list.addEventListener("change", (e) => {
    const cb = e.target.closest(".macro-check");
    if (!cb) return;
    const id = Number(cb.dataset.id);
    if (cb.checked) checked.add(id); else checked.delete(id);
  });
  list.addEventListener("click", async (e) => {
    const btn = e.target.closest("button[data-act]");
    if (!btn) return;
    const act = btn.dataset.act;
    const id = Number(btn.dataset.id);
    const m = all.find((x) => x.id === id);
    if (act === "play") await playMacro(id);
    else if (act === "steps") openEditor(id);
    else if (act === "star") { const items = await invoke("cmd_macro_toggle_favorite", { id }); if (Array.isArray(items)) renderList(items); }
    else if (act === "dup") { const items = await invoke("cmd_macro_duplicate", { id }); if (Array.isArray(items)) renderList(items); }
    else if (act === "rename") {
      const nn = window.prompt("Новое название макроса:", m ? m.name : "");
      if (nn && nn.trim()) { const items = await invoke("cmd_macro_rename", { id, name: nn.trim() }); if (Array.isArray(items)) renderList(items); if (detail && detail.id === id) { detail.name = nn.trim(); renderSteps(); } }
    } else if (act === "del") {
      if (!window.confirm("Удалить макрос «" + (m ? m.name : "Макрос") + "»?")) return;
      if (detail && detail.id === id) { detail = null; const ed = $("#macro-editor"); if (ed) ed.hidden = true; }
      const items = await invoke("cmd_macro_delete", { id });
      if (Array.isArray(items)) renderList(items);
    }
  });

  const stepsEl = $("#macro-steps");
  stepsEl?.addEventListener("click", (e) => {
    const btn = e.target.closest("button[data-act]"); if (!btn || !detail) return;
    const act = btn.dataset.act; const i = Number(btn.dataset.i);
    const evs = detail.events;
    if (act === "edit") return editStep(evs[i]);
    if (act === "del") evs.splice(i, 1);
    else if (act === "copy") evs.splice(i + 1, 0, JSON.parse(JSON.stringify(evs[i])));
    else if (act === "up" && i > 0) { [evs[i - 1], evs[i]] = [evs[i], evs[i - 1]]; }
    else if (act === "down" && i < evs.length - 1) { [evs[i + 1], evs[i]] = [evs[i], evs[i + 1]]; }
    renderSteps();
  });
  stepsEl?.addEventListener("change", (e) => {
    const inp = e.target.closest(".macro-delay"); if (!inp || !detail) return;
    const i = Number(inp.dataset.i);
    detail.events[i].delay_ms = Math.max(0, Math.min(30000, parseInt(inp.value, 10) || 0));
    renderSteps();
  });
  let dragIndex = null;
  stepsEl?.addEventListener("dragstart", (e) => {
    const li = e.target.closest("li[data-i]"); if (!li) return;
    dragIndex = Number(li.dataset.i);
    e.dataTransfer.effectAllowed = "move";
    try { e.dataTransfer.setData("text/plain", String(dragIndex)); } catch (_) {}
  });
  stepsEl?.addEventListener("dragover", (e) => { if (dragIndex != null) e.preventDefault(); });
  stepsEl?.addEventListener("drop", (e) => {
    if (dragIndex == null || !detail) return;
    e.preventDefault();
    const li = e.target.closest("li[data-i]"); if (!li) return;
    const to = Number(li.dataset.i);
    const evs = detail.events;
    if (to !== dragIndex) { const [moved] = evs.splice(dragIndex, 1); evs.splice(to, 0, moved); }
    dragIndex = null;
    renderSteps();
  });
  $("#macro-add-step")?.addEventListener("click", addStep);
  $("#macro-add-pause")?.addEventListener("click", () => {
    if (!detail) return;
    detail.events.push({ type: "wait", ms: 500, delay_ms: 0 });
    renderSteps();
  });
  $("#macro-preview-play")?.addEventListener("click", () => { if (detail) playMacro(detail.id); });
  $("#macro-edit-save")?.addEventListener("click", saveEditor);
  $("#macro-edit-close")?.addEventListener("click", () => {
    detail = null; const ed = $("#macro-editor"); if (ed) ed.hidden = true;
    const empty = $("#macro-editor-empty"); if (empty) empty.hidden = false;
  });
  $("#macro-preview")?.addEventListener("click", () => {
    if (!detail) { msg("Сначала откройте макрос кнопкой «Шаги»."); return; }
    const lines = (detail.events || []).map((e, i) => (i + 1) + ". " + label(e) + (Number(e.delay_ms) ? " [задержка " + e.delay_ms + " мс]" : ""));
    window.alert("Предпросмотр макроса «" + (detail.name || "") + "» — шагов: " + lines.length + ":\n\n" + lines.join("\n"));
  });
  $("#macro-shot-region")?.addEventListener("click", async () => {
    const x = parseInt(($("#macro-shot-x") || {}).value || "0", 10) || 0;
    const y = parseInt(($("#macro-shot-y") || {}).value || "0", 10) || 0;
    const w = Math.max(1, parseInt(($("#macro-shot-w") || {}).value || "800", 10) || 800);
    const h = Math.max(1, parseInt(($("#macro-shot-h") || {}).value || "600", 10) || 600);
    const shotMsg = $("#macro-shot-msg");
    if (shotMsg) shotMsg.textContent = "Снимаю…";
    const out = await invoke("cmd_macro_screenshot_region", { x, y, width: w, height: h });
    if (typeof out === "string" && out) {
      lastShotPath = out;
      if (shotMsg) shotMsg.textContent = "Сохранено: " + out;
      msg("Снимок участка сохранён: " + out);
    } else if (shotMsg) shotMsg.textContent = "Не удалось сделать снимок";
  });
  $("#macro-shot-open")?.addEventListener("click", () => {
    if (!lastShotPath) { msg("Сначала сделайте снимок участка — папка откроется по последнему снимку."); return; }
    const dir = lastShotPath.replace(/[\\/][^\\/]+$/, "");
    invoke("cmd_macro_open_folder", { path: dir });
  });
  async function runCleanup(auto) {
    const days = Math.max(0, parseInt(($("#macro-cleanup-days") || {}).value || "30", 10) || 0);
    const res = await invoke("cmd_macro_cleanup", { days });
    const out = $("#macro-cleanup-msg");
    if (out) out.textContent = typeof res === "string" ? res : "Очистка выполнена";
    return res;
  }
  $("#macro-cleanup-run")?.addEventListener("click", () => runCleanup(false));
  const autoCleanupCb = $("#macro-cleanup-auto");
  if (autoCleanupCb) {
    try {
      if (localStorage.getItem("macroCleanupAuto") === "1") autoCleanupCb.checked = true;
    } catch (_) {}
    autoCleanupCb.addEventListener("change", () => {
      try { localStorage.setItem("macroCleanupAuto", autoCleanupCb.checked ? "1" : "0"); } catch (_) {}
      if (autoCleanupCb.checked) runCleanup(true);
    });
    try {
      const last = Number(localStorage.getItem("macroCleanupLast") || "0");
      if (autoCleanupCb.checked && Date.now() - last > 86400000) {
        runCleanup(true).then(() => { try { localStorage.setItem("macroCleanupLast", String(Date.now())); } catch (_) {} });
      }
    } catch (_) {}
  }
  setInterval(() => {
    try {
      if (autoCleanupCb && autoCleanupCb.checked) {
        const last = Number(localStorage.getItem("macroCleanupLast") || "0");
        if (Date.now() - last > 86400000) runCleanup(true).then(() => localStorage.setItem("macroCleanupLast", String(Date.now())));
      }
    } catch (_) {}
  }, 3600000);
  async function createTemplate(name, events) {
    const json = JSON.stringify({ format: "deskpilot-macro", version: 2, name, events });
    const items = await invoke("cmd_macro_import_json", { json });
    if (!Array.isArray(items)) { msg("Не удалось создать шаблон."); return; }
    renderList(items);
    const created = items.find((m) => m.name === name) || items[0];
    if (created) await openEditor(created.id);
    msg("Шаблон «" + name + "» создан — отредактируйте шаги под себя и сохраните.");
  }
  $("#macro-tpl-site")?.addEventListener("click", async () => {
    const url = (window.prompt("Адрес сайта:", "https://") || "").trim();
    if (!url) return;
    await createTemplate("Открыть сайт", [
      { type: "open_url", url, delay_ms: 0 },
      { type: "wait", ms: 3000, delay_ms: 0 }
    ]);
  });
  $("#macro-tpl-login")?.addEventListener("click", async () => {
    const url = (window.prompt("Адрес страницы входа:", "https://") || "").trim();
    if (!url) return;
    const login = (window.prompt("Логин или email (оставьте пустым, если не нужно):", "") || "").trim();
    const secretRaw = (window.prompt("ID пароля в сейфе паролей (0 — без пароля). Сейф должен быть разблокирован при запуске:", "1") || "0").trim();
    const secretId = parseInt(secretRaw, 10) || 0;
    const events = [
      { type: "open_url", url, delay_ms: 0 },
      { type: "wait", ms: 3000, delay_ms: 0 }
    ];
    if (login) {
      events.push({ type: "text", text: login, delay_ms: 0 });
      events.push({ type: "hotkey", keys: "Tab", delay_ms: 250 });
    }
    if (secretId > 0) events.push({ type: "type_secret", secret_id: secretId, delay_ms: 0 });
    events.push({ type: "hotkey", keys: "Enter", delay_ms: 250 });
    await createTemplate("Вход на сайт", events);
  });
  $("#macro-tpl-report")?.addEventListener("click", async () => {
    const url = (window.prompt("Ссылка на отчёт или страницу скачивания:", "https://") || "").trim();
    if (!url) return;
    const path = (window.prompt("Куда сохранить файл (полный путь):", "C:\\Users\\Public\\report.pdf") || "").trim();
    if (!path) return;
    await createTemplate("Скачать отчёт", [
      { type: "open_url", url, delay_ms: 0 },
      { type: "wait", ms: 4000, delay_ms: 0 },
      { type: "hotkey", keys: "Ctrl+S", delay_ms: 0 },
      { type: "wait", ms: 1200, delay_ms: 0 },
      { type: "text", text: path, delay_ms: 0 },
      { type: "hotkey", keys: "Enter", delay_ms: 300 },
      { type: "wait", ms: 800, delay_ms: 0 }
    ]);
  });
  $("#macro-tpl-work")?.addEventListener("click", async () => {
    const pathsRaw = (window.prompt("Пути к программам или файлам через ;", "notepad.exe") || "").trim();
    if (!pathsRaw) return;
    const titlesRaw = (window.prompt("Заголовки окон для расстановки через ; (можно пусто)", "Блокнот") || "").trim();
    const paths = pathsRaw.split(";").map((s) => s.trim().replace(/^\"|\"$/g, "")).filter(Boolean);
    const titles = titlesRaw.split(";").map((s) => s.trim()).filter(Boolean);
    const events = [];
    paths.forEach((p, i) => events.push({ type: "launch", path: p, delay_ms: i === 0 ? 0 : 1200 }));
    events.push({ type: "wait", ms: 2000, delay_ms: 0 });
    if (titles.length) {
      const sw = Math.floor(window.screen && window.screen.availWidth ? window.screen.availWidth : 1920);
      const sh = Math.floor(window.screen && window.screen.availHeight ? window.screen.availHeight : 1080);
      const cols = Math.ceil(Math.sqrt(titles.length));
      const rows = Math.ceil(titles.length / cols);
      const cw = Math.floor(sw / cols);
      const ch = Math.floor(sh / rows);
      titles.forEach((title, i) => events.push({
        type: "window_layout", title,
        x: (i % cols) * cw, y: Math.floor(i / cols) * ch,
        width: cw, height: ch, delay_ms: i === 0 ? 300 : 150
      }));
    }
    await createTemplate("Рабочий режим", events);
  });

  const MACRO_LIBRARY = [
    { name: "Свернуть все окна", events: [{ type: "hotkey", keys: "Super+D", delay_ms: 0 }] },
    { name: "Переключить окно (Alt+Tab)", events: [{ type: "hotkey", keys: "Alt+Tab", delay_ms: 0 }] },
    { name: "Заблокировать экран (Win+L)", events: [{ type: "hotkey", keys: "Super+L", delay_ms: 0 }] },
    { name: "Сохранить документ (Ctrl+S)", events: [{ type: "hotkey", keys: "Ctrl+S", delay_ms: 0 }] },
    { name: "Печать документа (Ctrl+P)", events: [{ type: "hotkey", keys: "Ctrl+P", delay_ms: 0 }] },
    { name: "Диспетчер задач", events: [{ type: "hotkey", keys: "Ctrl+Shift+Esc", delay_ms: 0 }] },
    { name: "Открыть Блокнот и напечатать", events: [{ type: "launch", path: "notepad.exe", delay_ms: 0 }, { type: "wait", ms: 1500, delay_ms: 0 }, { type: "text", text: "DeskPilot", delay_ms: 0 }] },
    { name: "Открыть Калькулятор", events: [{ type: "launch", path: "calc.exe", delay_ms: 0 }, { type: "wait", ms: 1200, delay_ms: 0 }] },
    { name: "Открыть Загрузки", events: [{ type: "launch", path: "%USERPROFILE%\\Downloads", delay_ms: 0 }, { type: "wait", ms: 1200, delay_ms: 0 }] },
    { name: "Открыть сайт погоды", events: [{ type: "open_url", url: "https://yandex.ru/pogoda", delay_ms: 0 }, { type: "wait", ms: 3000, delay_ms: 0 }] },
    { name: "Пауза 5 минут", events: [{ type: "wait", ms: 300000, delay_ms: 0 }] },
    { name: "Рабочий режим: Блокнот + Калькулятор", events: [
      { type: "launch", path: "notepad.exe", delay_ms: 0 },
      { type: "launch", path: "calc.exe", delay_ms: 1000 },
      { type: "wait", ms: 1500, delay_ms: 0 },
      { type: "window_layout", title: "Блокнот", x: 0, y: 0, width: 960, height: 1040, delay_ms: 200 },
      { type: "window_layout", title: "Калькулятор", x: 960, y: 0, width: 960, height: 1040, delay_ms: 200 }
    ] },
    { name: "Открыть отчёт по ссылке", events: [{ type: "open_url", url: "https://", delay_ms: 0 }, { type: "wait", ms: 3000, delay_ms: 0 }] }
  ];
  function renderLibrary() {
    const ul = $("#macro-library-list"); if (!ul) return;
    ul.innerHTML = "";
    MACRO_LIBRARY.forEach((item, i) => {
      const li = document.createElement("li");
      li.innerHTML = '<span class="item-main"><strong>' + escapeHtml(item.name) + '</strong><div class="item-sub">Шагов: ' + item.events.length + '</div></span>' +
        '<span class="item-actions"><button class="tool-btn" data-lib-import="' + i + '">Импортировать</button></span>';
      ul.appendChild(li);
    });
  }
  $("#macro-open-library")?.addEventListener("click", () => {
    const box = $("#macro-library"); if (!box) return;
    box.hidden = !box.hidden;
    if (!box.hidden) renderLibrary();
  });
  $("#macro-library-list")?.addEventListener("click", async (e) => {
    const btn = e.target.closest("button[data-lib-import]"); if (!btn) return;
    const item = MACRO_LIBRARY[Number(btn.dataset.libImport)]; if (!item) return;
    await createTemplate(item.name, JSON.parse(JSON.stringify(item.events)));
  });
  $("#macro-import-file-btn")?.addEventListener("click", () => $("#macro-import-file")?.click());
  $("#macro-import-file")?.addEventListener("change", async (e) => {
    const file = e.target.files && e.target.files[0];
    const status = $("#macro-import-msg");
    if (!file) return;
    try {
      const text = await file.text();
      const items = await invoke("cmd_macro_import_json", { json: text });
      if (Array.isArray(items)) {
        renderList(items);
        if (status) status.textContent = "Импортировано из файла: " + file.name;
        msg("Макросы импортированы из файла " + file.name + ".");
      } else if (status) status.textContent = "Не удалось импортировать файл";
    } catch (err) {
      if (status) status.textContent = "Ошибка чтения файла";
    } finally { e.target.value = ""; }
  });

  $("#macro-export-selected")?.addEventListener("click", async () => {
    if (!detail) { msg("Сначала откройте макрос кнопкой «Шаги»."); return; }
    const json = await invoke("cmd_macro_export_json", { id: detail.id });
    if (typeof json === "string") { $("#macro-json").value = json; msg("JSON выбранного макроса готов — скопируйте его из поля."); }
  });
  $("#macro-import-json")?.addEventListener("click", async () => {
    const json = ($("#macro-json")?.value || "").trim();
    if (!json) { msg("Вставьте JSON в поле ниже."); return; }
    const items = await invoke("cmd_macro_import_json", { json });
    if (Array.isArray(items)) { renderList(items); msg("Макросы импортированы."); } else msg("Не удалось импортировать JSON.");
  });
  $("#macro-merge-selected")?.addEventListener("click", async () => {
    const ids = Array.from(checked);
    if (ids.length < 2) { msg("Отметьте флажками хотя бы два макроса."); return; }
    if (!window.confirm("Объединить шаги выбранных макросов (" + ids.length + ") в один новый макрос?")) return;
    const items = await invoke("cmd_macro_merge", { ids, name: null });
    if (Array.isArray(items)) { checked.clear(); renderList(items); msg("Создан объединённый макрос."); }
  });

  function applyStatus(st) {
    if (!st) return;
    status = st;
    const chip = $("#macro-status-chip");
    if (chip) {
      chip.textContent = st.recording ? "Запись…" : st.playing ? (st.paused ? "Пауза" : "Воспроизведение…") : "Готово";
      chip.className = "chip" + (st.recording || st.playing ? " chip-teal" : "");
    }
    const info = $("#macro-record-info");
    if (info) {
      if (st.recording) info.textContent = st.countdown_ms > 0 ? "Обратный отсчёт: " + Math.ceil(st.countdown_ms / 1000) + " с" : "Записано шагов: " + (st.recorded_events || 0);
      else if (st.playing) info.textContent = "Повтор " + ((st.done_loops || 0) + 1) + (st.repeat === 0 ? " (бесконечно)" : " из " + st.repeat);
      else info.textContent = "";
    }
    $("#macro-record-start").hidden = st.recording || st.playing;
    $("#macro-record-stop").hidden = !st.recording;
    $("#macro-record-cancel").hidden = !st.recording;
    $("#macro-play-stop").hidden = !st.playing;
    $("#macro-pause").hidden = !st.playing;
    $("#macro-pause").textContent = st.paused ? "▶ Продолжить" : "⏸ Пауза";
  }
  let prev = { recording: false, playing: false };
  async function poll() {
    const st = await invoke("cmd_macro_status");
    if (st) {
      const was = prev;
      prev = { recording: !!st.recording, playing: !!st.playing };
      applyStatus(st);
      if ((was.recording && !st.recording) || (was.playing && !st.playing)) { await refresh(); await refreshRuns(); }
    }
    setTimeout(poll, 500);
  }
  await refresh();
  refreshRuns();
  poll();
}

let __cursorAssets = null;
const __cursorAssetCache = new Map();
const CURSOR_APP_KEYS = ["arrow", "pointer", "text", "crosshair", "wait", "progress", "help", "not_allowed", "move", "ns", "we", "nwse", "nesw"];

function cursorVarName(key) { return "--dp-cur-" + key.replace(/_/g, "-"); }

function clampCursorSize(v) {
  const n = parseInt(v, 10);
  return Math.max(16, Math.min(96, Number.isFinite(n) ? n : 32));
}

function clampRenderCursorSize(v) {
  const n = parseInt(v, 10);
  return Math.max(16, Math.min(256, Number.isFinite(n) ? n : 32));
}

// Стандартные размеры Windows: 32, 48, 64, 80, 96 (шаг 16 от 32).
function clampSystemCursorSize(v) {
  const n = clampCursorSize(v);
  if (n <= 32) return 32;
  return Math.min(96, 32 + Math.round((n - 32) / 16) * 16);
}

function normalizeCursorState(st) {
  if (!st) st = { pack: "", scope: "system", size: 32, effective_size: 32 };
  st.scope = st.scope === "app" ? "app" : "system";
  st.size = st.scope === "app" ? clampCursorSize(st.size || 32) : clampSystemCursorSize(st.size || 32);
  st.effective_size = st.scope === "app" ? st.size : clampRenderCursorSize(st.effective_size || st.size || 32);
  return st;
}

function cursorStateDisplaySize(st) {
  if (!st) return 32;
  if (st.scope === "app") return clampCursorSize(st.size || 32);
  return clampRenderCursorSize(st.effective_size || st.size || 32);
}

function applyCursorPackCss(assets) {
  const root = document.documentElement;
  root.classList.add("dp-cursor-pack");
  CURSOR_APP_KEYS.forEach((key) => {
    const a = assets && assets[key];
    if (a && a.url) {
      const hs = Array.isArray(a.hotspot) ? a.hotspot : [0, 0];
      root.style.setProperty(cursorVarName(key), 'url("' + a.url + '") ' + hs[0] + ' ' + hs[1] + ', auto');
    } else {
      root.style.removeProperty(cursorVarName(key));
    }
  });
}

function clearCursorPackCss() {
  const root = document.documentElement;
  root.classList.remove("dp-cursor-pack");
  CURSOR_APP_KEYS.forEach((key) => root.style.removeProperty(cursorVarName(key)));
  __cursorAssets = null;
}

async function getCursorAssets(packId, size) {
  const sz = clampRenderCursorSize(size);
  const key = packId + ":" + sz;
  if (__cursorAssetCache.has(key)) return __cursorAssetCache.get(key);
  const assets = await invoke("cmd_cursor_pack_assets", { packId, size: sz });
  if (assets && assets.arrow) {
    __cursorAssetCache.set(key, assets);
    return assets;
  }
  return null;
}

async function syncCursorPackTheme() {
  const raw = await invoke("cmd_cursor_state_get");
  const st = normalizeCursorState(raw);
  if (st.pack && st.scope === "app") {
    const assets = await getCursorAssets(st.pack, st.size);
    if (assets) {
      __cursorAssets = assets;
      applyCursorPackCss(assets);
      return st;
    }
  }
  clearCursorPackCss();
  return st;
}

async function initCursorPacks() {
  let state = await syncCursorPackTheme();
  const box = $("#cursor-packs"); if (!box) return;
  const msg = $("#cursor-pack-msg");
  const appOnly = $("#cursor-app-only");
  const hint = $("#cursor-scope-hint");
  const sizeInput = $("#cursor-size");
  const sizeVal = $("#cursor-size-val");
  const sizePresets = $$(".cursor-size-preset");
  const previewEmpty = $("#cursor-preview-empty");
  const previewContent = $("#cursor-preview-content");
  const previewTitle = $("#cursor-preview-title");
  const previewSize = $("#cursor-preview-size");
  const previewItems = $("#cursor-preview-items");
  const sizeHint = $("#cursor-size-hint");
  if (!state) state = normalizeCursorState({});
  let currentSize = state.size;
  const initialStoredSize = state.size;
  const initialEffectiveSize = state.effective_size;
  let previewPack = null;
  let previewOverride = null;
  let sizeTimer = null;
  let packs = [];
  let importFiles = [];

  if (appOnly) appOnly.checked = state.scope === "app";

  function isAppScope() { return !!(appOnly && appOnly.checked); }

  function previewSizeNow() {
    if (previewOverride != null) return isAppScope() ? clampCursorSize(previewOverride) : clampRenderCursorSize(previewOverride);
    return cursorStateDisplaySize(state);
  }

  function updateHint() {
    if (!hint) return;
    const app = isAppScope();
    hint.textContent = app
      ? "Сейчас выбран режим «Только в приложении»: курсор изменится только внутри окон DeskPilot, системные курсоры Windows останутся прежними."
      : "Сейчас выбран режим «Для всего ПК»: курсор будет изменён во всех программах Windows.";
    if (sizeHint) {
      let text = app
        ? "Размер применяется к предпросмотру и выбранному набору внутри DeskPilot: от 16 до 96 px с шагом 4 px."
        : "Для всего ПК доступны стандартные размеры Windows: 32, 48, 64, 80 и 96 px (шаг 16 px). Меньше 32 px можно выбрать только в режиме «Только в приложении».";
      if (!app && state.effective_size && state.effective_size !== state.size) {
        text += " Windows сейчас отображает курсор " + state.effective_size + " px.";
      }
      sizeHint.textContent = text;
    }
  }

  function renderSizeUi() {
    if (sizeInput) sizeInput.value = String(currentSize);
    if (sizeVal) {
      let label = currentSize + " px";
      if (!isAppScope() && previewOverride == null && state.effective_size && state.effective_size !== currentSize) {
        label += " (Windows: " + state.effective_size + " px)";
      }
      sizeVal.textContent = label;
    }
    sizePresets.forEach((b) => {
      const s = Number(b.dataset.size);
      b.classList.toggle("active", s === currentSize);
      b.disabled = !isAppScope() && s < 32;
    });
  }

  function applyScopeConstraints(scope) {
    const app = scope === "app";
    state.scope = app ? "app" : "system";
    if (appOnly) appOnly.checked = app;
    if (sizeInput) {
      sizeInput.min = app ? "16" : "32";
      sizeInput.max = "96";
      sizeInput.step = app ? "4" : "16";
    }
    if (app) {
      currentSize = clampCursorSize(currentSize);
      state.effective_size = currentSize;
    } else {
      currentSize = clampSystemCursorSize(currentSize);
    }
    state.size = currentSize;
    previewOverride = null;
    renderSizeUi();
    updateHint();
    if (previewPack) showPreview(previewPack, null);
  }
  applyScopeConstraints(state.scope);

  function markActive(st) {
    box.querySelectorAll(".cursor-pack").forEach((b) => b.classList.toggle("active", !!(st && st.pack && b.dataset.cursorPack === st.pack)));
  }

  function renderPacks() {
    const badge = (p) => p.imported ? '<em class="cursor-pack-badge">импорт</em>' : (p.custom ? '<em class="cursor-pack-badge">свой</em>' : "");
    box.innerHTML = packs.map((p) => '<button class="cursor-pack" data-cursor-pack="' + escapeHtml(p.id) + '" title="Наведите для предпросмотра, нажмите, чтобы применить"><span class="cursor-dot" style="background:' + escapeHtml(p.accent) + '"></span><span><b>' + escapeHtml(p.name) + badge(p) + '</b><small>' + escapeHtml(p.description) + '</small></span></button>').join("");
    markActive(state);
  }

  async function reloadPacks(previewId) {
    packs = (await invoke("cmd_cursor_packs_list")) || [];
    renderPacks();
    if (previewId) {
      previewPack = previewId;
      await showPreview(previewId, null);
    } else if (previewPack && !packs.some((p) => p.id === previewPack)) {
      previewPack = null;
    }
  }

  function renderPreview(pack, assets, size) {
    if (!previewEmpty || !previewContent || !previewTitle || !previewItems) return;
    previewEmpty.hidden = true;
    previewContent.hidden = false;
    previewTitle.textContent = pack.name;
    if (previewSize) previewSize.textContent = size + " px";
    const roles = [
      ["arrow", "Обычный"], ["pointer", "Ссылка"], ["text", "Текст"],
      ["crosshair", "Прицел"], ["not_allowed", "Запрещено"], ["wait", "Загрузка"]
    ];
    previewItems.innerHTML = roles.map(([key, label]) => {
      const a = assets && assets[key];
      if (!a || !a.url) return "";
      return '<div class="cursor-preview-tile"><img src="' + a.url + '" alt="' + escapeHtml(label) + '" width="' + size + '" height="' + size + '" style="width:' + size + 'px;height:' + size + 'px" /><span>' + escapeHtml(label) + '</span></div>';
    }).join("");
  }

  async function showPreview(packId, card) {
    const pack = packs.find((p) => p.id === packId); if (!pack) return;
    previewPack = packId;
    const sz = previewSizeNow();
    const reqKey = packId + ":" + sz;
    const assets = await getCursorAssets(packId, sz);
    if (previewPack !== packId || reqKey !== packId + ":" + previewSizeNow()) return;
    if (!assets) {
      if (previewEmpty && previewContent) {
        previewEmpty.hidden = false;
        previewContent.hidden = true;
        previewEmpty.textContent = "Не удалось загрузить предпросмотр набора.";
      }
      return;
    }
    renderPreview(pack, assets, sz);
    if (card && assets.arrow && assets.arrow.url) {
      const hs = Array.isArray(assets.arrow.hotspot) ? assets.arrow.hotspot : [0, 0];
      card.style.setProperty("cursor", 'url("' + assets.arrow.url + '") ' + hs[0] + ' ' + hs[1] + ', pointer', "important");
    }
  }

  box.addEventListener("mouseover", (e) => {
    const card = e.target.closest(".cursor-pack");
    if (!card || (e.relatedTarget && card.contains(e.relatedTarget))) return;
    showPreview(card.dataset.cursorPack, card);
  });
  box.addEventListener("mouseout", (e) => {
    const card = e.target.closest(".cursor-pack");
    if (!card || (e.relatedTarget && card.contains(e.relatedTarget))) return;
    card.style.removeProperty("cursor");
  });
  box.addEventListener("focusin", (e) => {
    const card = e.target.closest(".cursor-pack");
    if (card) showPreview(card.dataset.cursorPack, card);
  });
  box.addEventListener("focusout", (e) => {
    const card = e.target.closest(".cursor-pack");
    if (card) card.style.removeProperty("cursor");
  });

  await reloadPacks(null);
  markActive(state);

  async function applyPack(packId) {
    const scope = isAppScope() ? "app" : "system";
    if (msg) msg.textContent = "Применяю…";
    try {
      const r = await invoke("cmd_cursor_pack_apply", { packId, scope, size: currentSize });
      if (!r || !r.state) {
        if (msg) msg.textContent = "Не удалось применить набор" + (window.__lastError ? ": " + window.__lastError : "");
        return;
      }
      state = normalizeCursorState(r.state);
      currentSize = state.size;
      const displaySize = cursorStateDisplaySize(state);
      if (r.assets) __cursorAssetCache.set(packId + ":" + displaySize, r.assets);
      if (appOnly) appOnly.checked = state.scope === "app";
      applyScopeConstraints(state.scope);
      if (state.scope === "app" && r.assets) {
        __cursorAssets = r.assets;
        applyCursorPackCss(r.assets);
      } else {
        clearCursorPackCss();
      }
      markActive(state);
      if (previewPack) showPreview(previewPack, null);
      if (msg) msg.textContent = r.message || "Готово";
    } catch (err) {
      if (msg) msg.textContent = "Не удалось применить набор" + (window.__lastError ? ": " + window.__lastError : "");
    }
  }

  async function persistSize(apply) {
    clearTimeout(sizeTimer);
    const scope = isAppScope() ? "app" : "system";
    try {
      const raw = await invoke("cmd_cursor_set_size", { size: currentSize, scope });
      if (raw) {
        state = normalizeCursorState(raw);
        if (appOnly) appOnly.checked = state.scope === "app";
        currentSize = state.size;
        if (state.scope === "system" && !state.pack) previewOverride = null;
        renderSizeUi();
        updateHint();
      }
    } catch (err) {}
    if (apply && state && state.pack) {
      await applyPack(state.pack);
    } else if (apply) {
      previewOverride = null;
      renderSizeUi();
      updateHint();
      if (previewPack) showPreview(previewPack, null);
      if (msg) msg.textContent = state.scope === "app"
        ? "Курсор приложения: " + currentSize + " px"
        : (state.effective_size !== currentSize
            ? "Windows использует " + state.effective_size + " px (выбрано " + currentSize + " px)"
            : "Размер системного курсора Windows: " + currentSize + " px");
    } else if (previewPack) {
      showPreview(previewPack, null);
    }
  }

  function setSize(value) {
    const app = isAppScope();
    currentSize = app ? clampCursorSize(value) : clampSystemCursorSize(value);
    state.size = currentSize;
    previewOverride = app ? currentSize : clampRenderCursorSize(currentSize);
    renderSizeUi();
    if (previewPack) showPreview(previewPack, null);
  }

  if (sizeInput) {
    sizeInput.addEventListener("input", () => {
      setSize(sizeInput.value);
      clearTimeout(sizeTimer);
      sizeTimer = setTimeout(() => persistSize(false), 400);
    });
    sizeInput.addEventListener("change", () => {
      setSize(sizeInput.value);
      persistSize(true);
    });
  }
  sizePresets.forEach((btn) => btn.addEventListener("click", () => {
    setSize(btn.dataset.size);
    persistSize(true);
  }));

  box.addEventListener("click", async (e) => {
    const btn = e.target.closest("[data-cursor-pack]"); if (!btn) return;
    await applyPack(btn.dataset.cursorPack);
  });
  if (appOnly) appOnly.addEventListener("change", async () => {
    updateHint();
    applyScopeConstraints(appOnly.checked ? "app" : "system");
    if (state && state.pack) {
      await applyPack(state.pack);
    } else {
      await persistSize(appOnly.checked ? false : true);
    }
  });
  $("#cursor-restore-system")?.addEventListener("click", async () => {
    if (msg) msg.textContent = "Восстанавливаю…";
    try {
      const r = await invoke("cmd_cursor_restore_system");
      if (r && r.state) {
        state = normalizeCursorState(r.state);
        currentSize = state.size;
        previewOverride = null;
        if (appOnly) appOnly.checked = state.scope === "app";
        applyScopeConstraints(state.scope);
        markActive(state);
        if (state.scope === "app" && state.pack) {
          const assets = await getCursorAssets(state.pack, currentSize);
          if (assets) applyCursorPackCss(assets);
        } else {
          clearCursorPackCss();
        }
        if (previewPack) showPreview(previewPack, null);
        if (msg) msg.textContent = r.message || "Готово";
      } else if (msg) msg.textContent = "Не удалось восстановить курсоры";
    } catch (err) {
      if (msg) msg.textContent = "Не удалось восстановить курсоры" + (window.__lastError ? ": " + window.__lastError : "");
    }
  });
  $("#cursor-reset-app")?.addEventListener("click", async () => {
    if (msg) msg.textContent = "Сбрасываю…";
    try {
      const r = await invoke("cmd_cursor_reset_app");
      if (r && r.state) {
        state = normalizeCursorState(r.state);
        currentSize = state.size;
        previewOverride = null;
        if (appOnly) appOnly.checked = state.scope === "app";
        applyScopeConstraints(state.scope);
        clearCursorPackCss();
        markActive(state);
        if (previewPack) showPreview(previewPack, null);
        if (msg) msg.textContent = r.message || "Курсор приложения сброшен";
      }
    } catch (err) {
      if (msg) msg.textContent = "Не удалось сбросить курсор приложения" + (window.__lastError ? ": " + window.__lastError : "");
    }
  });

  const importNameInput = $("#cursor-import-name");
  const importFilesInput = $("#cursor-import-files");
  const importBtn = $("#cursor-import-btn");
  const importInfo = $("#cursor-import-info");
  const customNameInput = $("#cursor-custom-name");
  const customAccentInput = $("#cursor-custom-accent");
  const customFillInput = $("#cursor-custom-fill");
  const customCreateBtn = $("#cursor-custom-create");
  const customInfo = $("#cursor-custom-info");

  importFilesInput?.addEventListener("change", () => {
    importFiles = Array.from(importFilesInput.files || []).filter((f) => /\.(cur|ani)$/i.test(f.name));
    if (importInfo) {
      importInfo.textContent = importFiles.length
        ? "Выбрано файлов: " + importFiles.length + " — " + importFiles.map((f) => f.name).join(", ")
        : "Файлы .cur/.ani не выбраны.";
    }
  });

  function readFileAsBase64(file) {
    return new Promise((resolve, reject) => {
      const fr = new FileReader();
      fr.onload = () => {
        const s = String(fr.result || "");
        const i = s.indexOf(",");
        resolve(i >= 0 ? s.slice(i + 1) : s);
      };
      fr.onerror = () => reject(fr.error || new Error("read error"));
      fr.readAsDataURL(file);
    });
  }

  importBtn?.addEventListener("click", async () => {
    if (!importFiles.length) {
      if (importInfo) importInfo.textContent = "Сначала выберите файлы .cur или .ani.";
      return;
    }
    if (importInfo) importInfo.textContent = "Импортирую…";
    try {
      const payload = [];
      for (const f of importFiles) {
        if (f.size > 4 * 1024 * 1024) throw new Error("Файл " + f.name + " больше 4 МБ");
        payload.push({ name: f.name, data: await readFileAsBase64(f) });
      }
      const name = (importNameInput && importNameInput.value.trim()) || "Импортированный набор";
      const created = await invoke("cmd_cursor_pack_import", { name, files: payload });
      if (!created || !created.id) throw new Error(window.__lastError || "Не удалось импортировать набор");
      if (importNameInput) importNameInput.value = "";
      if (importFilesInput) importFilesInput.value = "";
      importFiles = [];
      await reloadPacks(created.id);
      if (importInfo) importInfo.textContent = "Набор «" + created.name + "» импортирован. Наведите на него для предпросмотра или нажмите, чтобы применить.";
      if (msg) msg.textContent = "Набор «" + created.name + "» импортирован";
    } catch (err) {
      if (importInfo) importInfo.textContent = "Не удалось импортировать: " + (window.__lastError || (err && err.message) || err);
    }
  });

  customCreateBtn?.addEventListener("click", async () => {
    const name = customNameInput ? customNameInput.value.trim() : "";
    if (!name) {
      if (customInfo) customInfo.textContent = "Введите название набора.";
      return;
    }
    if (customInfo) customInfo.textContent = "Создаю…";
    try {
      const created = await invoke("cmd_cursor_pack_save_custom", {
        name,
        accent: customAccentInput ? customAccentInput.value : "#22d3ee",
        fill: customFillInput ? customFillInput.value : "#0c1224",
      });
      if (!created || !created.id) throw new Error(window.__lastError || "Не удалось создать набор");
      if (customNameInput) customNameInput.value = "";
      await reloadPacks(created.id);
      if (customInfo) customInfo.textContent = "Набор «" + created.name + "» создан. Нажмите на него в списке, чтобы применить.";
      if (msg) msg.textContent = "Набор «" + created.name + "» создан";
    } catch (err) {
      if (customInfo) customInfo.textContent = "Не удалось создать набор: " + (window.__lastError || (err && err.message) || err);
    }
  });

  // Синхронизируем активный системный набор при запуске: размер берётся из фактического
  // состояния Windows (в т.ч. после нестандартных/отклонённых размеров), файлы и предпросмотр совпадают.
  if (state.scope === "system" && state.pack) {
    await applyPack(state.pack);
  }
}

async function initSystem() {
  const info = $("#system-info");
  const infoText = {
    "ОС": navigator.userAgent.includes("Windows") ? "Windows" : "Неизвестно",
    "Платформа": navigator.platform || "—",
    "Ядра": navigator.hardwareConcurrency ? navigator.hardwareConcurrency + " (logical)" : "—",
  };
  info.innerHTML = Object.entries(infoText)
    .map((kv) => "<dt>" + escapeHtml(kv[0]) + "</dt><dd>" + escapeHtml(kv[1]) + "</dd>")
    .join("");

  const els = $$("#set-windows-theme");
  els.forEach((btn) => btn.addEventListener("click", () => {
    $("#system-status").textContent = "Тема Windows: " + btn.dataset.theme;
    $("#system-status").className = "chip chip-teal";
  }));

  $("#clean-temp").addEventListener("click", async () => {
    const res = await invoke("cmd_clean_temp");
    const out = $("#clean-result");
    if (out) out.textContent = res && res.message ? res.message : "Очистка выполнена (пусто).";
  });
}

async function initSchedule() {
  const cur = await invoke("cmd_get_settings");
  if (cur) {
    $("#interval-hours").value = cur.settings.rule_interval_hours || 1;
    $("#backup-days").value = cur.settings.backup_interval_days || 1;
  }

  $("#save-interval").addEventListener("click", async () => {
    const cur = await invoke("cmd_get_settings");
    const settings = cur ? cur.settings : {};
    settings.rule_interval_hours = Math.max(1, parseInt($("#interval-hours").value, 10) || 1);
    const res = await invoke("cmd_save_settings", { settings });
    $("#schedule-status").textContent = res && res.ok ? "Интервал сохранён" : "Ошибка";
  });

  $("#save-backup").addEventListener("click", async () => {
    const cur = await invoke("cmd_get_settings");
    const settings = cur ? cur.settings : {};
    settings.backup_interval_days = Math.max(1, parseInt($("#backup-days").value, 10) || 1);
    const res = await invoke("cmd_save_settings", { settings });
    $("#schedule-status").textContent = res && res.ok ? "Интервал бэкапа сохранён" : "Ошибка";
  });

  const powerLabels = { sleep: "Режим сна", lock: "Блокировка экрана", shutdown: "Выключение компьютера" };
  let powerItems = [];
  const powerStatus = (t) => { const el = $("#power-status"); if (el) el.textContent = t || ""; };
  const fmtPowerAt = (ts) => new Date(Number(ts) * 1000).toLocaleString("ru-RU", { day: "2-digit", month: "2-digit", hour: "2-digit", minute: "2-digit" });
  const fmtPowerRemain = (sec) => {
    if (sec <= 0) return "выполняется…";
    const h = Math.floor(sec / 3600), m = Math.floor((sec % 3600) / 60), s = sec % 60;
    return (h ? h + " ч " : "") + (m ? m + " мин " : "") + s + " с";
  };
  function renderPowerList() {
    const ul = $("#power-list"); if (!ul) return;
    ul.innerHTML = "";
    if (!powerItems.length) { ul.innerHTML = '<li class="empty-hint">Активных таймеров нет.</li>'; return; }
    const now = Date.now() / 1000;
    powerItems.forEach((p) => {
      const li = document.createElement("li");
      li.innerHTML = '<span class="item-main"><strong>' + escapeHtml(powerLabels[p.action] || p.action) + '</strong>' +
        '<div class="item-sub">' + escapeHtml(fmtPowerAt(p.run_at) + (p.repeat_daily ? " · ежедневно" : "") + " · осталось " + fmtPowerRemain(Math.ceil(p.run_at - now))) + '</div></span>' +
        '<span class="item-actions"><button class="tool-btn danger" data-power-cancel="' + p.id + '">Отменить</button></span>';
      ul.appendChild(li);
    });
  }
  async function refreshPowerList() {
    const items = await invoke("cmd_power_list");
    if (Array.isArray(items)) { powerItems = items; renderPowerList(); }
  }
  function syncPowerMode() {
    const mode = $("#power-mode") ? $("#power-mode").value : "after";
    const after = $("#power-after-wrap"), at = $("#power-at-wrap");
    if (after) after.hidden = mode !== "after";
    if (at) at.hidden = mode !== "at";
  }
  $("#power-mode")?.addEventListener("change", syncPowerMode);
  syncPowerMode();
  $("#power-add")?.addEventListener("click", async () => {
    const action = $("#power-action").value;
    const mode = $("#power-mode").value;
    let runAt, daily = false;
    if (mode === "after") {
      const minutes = Math.max(1, Math.min(10080, parseInt(($("#power-minutes") || {}).value || "30", 10) || 30));
      runAt = Math.floor(Date.now() / 1000) + minutes * 60;
    } else {
      const t = ($("#power-time") || {}).value || "23:00";
      const parts = t.split(":").map(Number);
      const d = new Date();
      d.setHours(parts[0] || 23, parts[1] || 0, 0, 0);
      if (d.getTime() <= Date.now() + 3000) d.setDate(d.getDate() + 1);
      runAt = Math.floor(d.getTime() / 1000);
      daily = !!($("#power-daily") || {}).checked;
    }
    const label = powerLabels[action] || action;
    if (!window.confirm("Запланировать: " + label + " — " + fmtPowerAt(runAt) + (daily ? " (ежедневно)" : "") + "?")) return;
    const items = await invoke("cmd_power_add", { action, runAt, daily });
    if (Array.isArray(items)) { powerItems = items; renderPowerList(); powerStatus("Таймер добавлен: " + label + " на " + fmtPowerAt(runAt)); }
    else powerStatus("Не удалось добавить таймер.");
  });
  $("#power-list")?.addEventListener("click", async (e) => {
    const btn = e.target.closest("button[data-power-cancel]"); if (!btn) return;
    const id = Number(btn.dataset.powerCancel);
    const items = await invoke("cmd_power_cancel", { id });
    if (Array.isArray(items)) { powerItems = items; renderPowerList(); powerStatus("Таймер отменён."); }
  });
  $("#power-cancel-all")?.addEventListener("click", async () => {
    if (!window.confirm("Отменить все запланированные действия с питанием?")) return;
    const items = await invoke("cmd_power_cancel_all");
    powerItems = Array.isArray(items) ? items : [];
    renderPowerList();
    powerStatus("Все таймеры отменены.");
  });
  $("#power-now")?.addEventListener("click", async () => {
    const action = $("#power-action").value;
    const label = powerLabels[action] || action;
    if (!window.confirm("Выполнить сейчас: " + label + "?")) return;
    const res = await invoke("cmd_power_now", { action });
    powerStatus(typeof res === "string" ? res : "Не удалось выполнить действие.");
  });
  $("#power-cancel-system")?.addEventListener("click", async () => {
    const res = await invoke("cmd_power_cancel_system_shutdown");
    powerStatus(typeof res === "string" ? res : "Нет запланированного выключения Windows.");
  });
  await refreshPowerList();
  setInterval(renderPowerList, 1000);
  setInterval(refreshPowerList, 5000);
}

// ======== Горячие клавиши: индивидуальные сочетания ========
const HOTKEY_FIELDS = [
  ["palette", "hotkey", "Ctrl+Space", "Палитра поиска"],
  ["clipboard", "hotkey_clipboard", "Ctrl+Shift+V", "История буфера"],
  ["passwords", "hotkey_passwords", "Ctrl+Shift+P", "Быстрая вставка пароля"],
  ["minipanel", "hotkey_minipanel", "Ctrl+Shift+Space", "Мини-панель"],
  ["topmost", "hotkey_topmost", "Ctrl+Shift+T", "Закрепить окно поверх"],
  ["screenshot", "hotkey_screenshot", "Ctrl+Shift+S", "Скриншот + OCR"],
  ["win_v", "hotkey_win_v", "Super+V", "Win+V"],
  ["macro_record", "hotkey_macro_record", "Ctrl+Alt+R", "Макрос: запись"],
  ["macro_play", "hotkey_macro_play", "Ctrl+Alt+P", "Макрос: воспроизвести"],
  ["macro_stop", "hotkey_macro_stop", "Ctrl+Alt+S", "Макрос: стоп"],
];

const HOTKEY_CODE_NAMES = {
  Space: "Space", Enter: "Enter", NumpadEnter: "Enter", Tab: "Tab",
  Home: "Home", End: "End", PageUp: "PageUp", PageDown: "PageDown", Insert: "Insert",
  ArrowUp: "Up", ArrowDown: "Down", ArrowLeft: "Left", ArrowRight: "Right",
  Minus: "Minus", Equal: "Equal", BracketLeft: "BracketLeft", BracketRight: "BracketRight",
  Backslash: "Backslash", Semicolon: "Semicolon", Quote: "Quote", Backquote: "Backquote",
  Comma: "Comma", Period: "Period", Slash: "Slash",
};

function hkKeyFromEvent(e) {
  const code = e.code || "";
  if (/^Key[A-Z]$/.test(code)) return code.slice(3);
  if (/^Digit[0-9]$/.test(code)) return code.slice(5);
  if (/^Numpad[0-9]$/.test(code)) return "Numpad" + code.slice(6);
  if (/^F([1-9]|1[0-2])$/.test(code)) return code;
  if (HOTKEY_CODE_NAMES[code]) return HOTKEY_CODE_NAMES[code];
  const k = (e.key || "").trim();
  if (k.length === 1 && /[a-zA-Z0-9]/.test(k)) return k.toUpperCase();
  return null;
}

function hkComboFromEvent(e) {
  const key = hkKeyFromEvent(e);
  if (!key) return null;
  const mods = [];
  if (e.ctrlKey) mods.push("Ctrl");
  if (e.altKey) mods.push("Alt");
  if (e.shiftKey) mods.push("Shift");
  if (e.metaKey) mods.push("Super");
  const isFn = /^F([1-9]|1[0-2])$/.test(key);
  if (!mods.length && !isFn) return null;
  return mods.concat([key]).join("+");
}

function hkNormalizeCombo(raw) {
  const s = String(raw || "").trim();
  if (!s) return "";
  const parts = s.split("+").map((x) => x.trim()).filter(Boolean);
  if (!parts.length) return "";
  const mods = [];
  let key = "";
  for (const p of parts) {
    const l = p.toLowerCase();
    if (l === "ctrl" || l === "control") { if (!mods.includes("ctrl")) mods.push("ctrl"); }
    else if (l === "alt") { if (!mods.includes("alt")) mods.push("alt"); }
    else if (l === "shift") { if (!mods.includes("shift")) mods.push("shift"); }
    else if (l === "super" || l === "win" || l === "cmd" || l === "meta") { if (!mods.includes("super")) mods.push("super"); }
    else key = l;
  }
  if (!key) return "";
  if (key === "return") key = "enter";
  if (key === "esc") key = "escape";
  if (key === "up" || key === "arrowup") key = "arrowup";
  if (key === "down" || key === "arrowdown") key = "arrowdown";
  if (key === "left" || key === "arrowleft") key = "arrowleft";
  if (key === "right" || key === "arrowright") key = "arrowright";
  const order = ["ctrl", "alt", "shift", "super"].filter((m) => mods.includes(m));
  return order.concat([key]).join("+");
}

function hkFieldValue(el) {
  return el ? el.value.trim() : "";
}

async function initHotkeys() {
  const page = $("#keys-page");
  if (!page) return;
  const msg = $("#hk-msg");

  function conflictList() {
    const byCombo = new Map();
    HOTKEY_FIELDS.forEach(([id, , , label]) => {
      const el = $("#hk-" + id);
      if (!el) return;
      let val = hkFieldValue(el);
      if (id === "win_v" && window.__settings && window.__settings.win_v_clipboard === false) val = "";
      const norm = hkNormalizeCombo(val);
      if (!norm) return;
      if (!byCombo.has(norm)) byCombo.set(norm, []);
      byCombo.get(norm).push({ id, label: label || id, value: val });
    });
    const out = [];
    byCombo.forEach((items) => {
      if (items.length > 1) out.push(items);
    });
    return out;
  }

  function updateConflicts(showMessage) {
    const conflicts = conflictList();
    const bad = new Set();
    conflicts.forEach((items) => items.forEach((it) => bad.add(it.id)));
    HOTKEY_FIELDS.forEach(([id]) => {
      const el = $("#hk-" + id);
      if (el) el.classList.toggle("conflict", bad.has(id));
    });
    if (conflicts.length) {
      if (msg) {
        msg.textContent = "Конфликт сочетаний: " + conflicts
          .map((items) => items.map((x) => x.label + " (" + x.value + ")").join(" = "))
          .join("; ") + ". Назначьте разные сочетания или удалите лишнее.";
      }
      return false;
    }
    if (showMessage && msg && msg.textContent.startsWith("Конфликт")) msg.textContent = "";
    return true;
  }

  async function load() {
    const cur = await invoke("cmd_get_settings");
    const s = (cur && cur.settings) || {};
    HOTKEY_FIELDS.forEach(([id, field, def]) => {
      const el = $("#hk-" + id);
      if (el) el.value = s[field] !== undefined ? s[field] : def;
    });
    const kbd = $("#search-kbd");
    if (kbd) kbd.textContent = s.hotkey || "—";
    updateConflicts(false);
    const statuses = await invoke("cmd_hotkeys_apply");
    renderStatuses(statuses || []);
  }

  function renderStatuses(list) {
    const box = $("#hk-status-list");
    if (box) box.innerHTML = "";
    let hasError = false;
    HOTKEY_FIELDS.forEach(([id, , , label]) => {
      const st = (list || []).find((x) => x.id === id);
      const line = document.createElement("div");
      line.className = "hk-status";
      if (!st) return;
      if (!st.ok) {
        hasError = true;
        line.classList.add("err");
        line.textContent = "✗ " + (label || id) + ": " + st.message;
      } else if (!st.active) {
        line.classList.add("off");
        line.textContent = "— " + (label || id) + ": отключено";
      } else {
        line.classList.add("ok");
        line.textContent = "✓ " + (label || id) + ": " + st.active + (st.active !== st.gesture ? " (" + st.message + ")" : "");
      }
      if (box) box.appendChild(line);
    });
    return hasError;
  }

  // Захват сочетания по нажатию клавиш: название вводить не нужно.
  HOTKEY_FIELDS.forEach(([id]) => {
    const el = $("#hk-" + id);
    if (!el) return;
    let before = "";
    el.addEventListener("focus", () => {
      before = el.value;
      el.classList.add("capturing");
      if (msg) msg.textContent = "Нажмите нужное сочетание клавиш… Esc — отмена, Delete/Backspace — удалить.";
    });
    el.addEventListener("blur", () => {
      el.classList.remove("capturing");
    });
    el.addEventListener("keydown", (e) => {
      e.preventDefault();
      e.stopPropagation();
      if (e.key === "Escape") {
        el.value = before;
        el.blur();
        updateConflicts(false);
        return;
      }
      if (e.key === "Backspace" || e.key === "Delete") {
        el.value = "";
        updateConflicts(false);
        if (msg) msg.textContent = "Сочетание удалено. Нажмите «Сохранить клавиши».";
        return;
      }
      if (["Control", "Shift", "Alt", "Meta", "OS", "CapsLock"].includes(e.key)) return;
      const combo = hkComboFromEvent(e);
      if (!combo) {
        if (msg) msg.textContent = "Добавьте к клавише Ctrl, Alt или Win (или используйте F1–F12).";
        return;
      }
      el.value = combo;
      updateConflicts(false);
      if (msg) msg.textContent = "Захвачено: " + combo + ". Нажмите «Сохранить клавиши».";
    });
  });

  $$(".hk-clear").forEach((btn) => {
    btn.addEventListener("click", () => {
      const id = btn.dataset.hkClear;
      const el = $("#hk-" + (id || ""));
      if (el) {
        el.value = "";
        el.classList.remove("conflict");
      }
      updateConflicts(false);
      if (msg) msg.textContent = "Сочетание удалено. Нажмите «Сохранить клавиши».";
    });
  });

  async function saveValues() {
    if (!updateConflicts(true)) return;
    const cur = await invoke("cmd_get_settings");
    if (!cur || !cur.settings) { if (msg) msg.textContent = "Не удалось прочитать настройки"; return; }
    const settings = cur.settings;
    HOTKEY_FIELDS.forEach(([id, field]) => {
      const el = $("#hk-" + id);
      if (el) settings[field] = hkFieldValue(el);
    });
    const res = await invoke("cmd_save_settings", { settings });
    if (!res || !res.ok) { if (msg) msg.textContent = "Ошибка сохранения клавиш"; return; }
    window.__settings = settings;
    const statuses = await invoke("cmd_hotkeys_apply");
    const hasError = renderStatuses(statuses || []);
    if (msg) msg.textContent = hasError
      ? "Сохранено, но есть проблемы с сочетаниями — подробности в списке ниже."
      : "Сохранено: сочетания применены.";
    const kbd = $("#search-kbd");
    if (kbd) kbd.textContent = settings.hotkey || "—";
  }
  const saveBtn = $("#hk-save");
  if (saveBtn) saveBtn.addEventListener("click", saveValues);
  const resetBtn = $("#hk-reset");
  if (resetBtn) resetBtn.addEventListener("click", async () => {
    HOTKEY_FIELDS.forEach(([id, , def]) => {
      const el = $("#hk-" + id);
      if (el) el.value = def;
    });
    updateConflicts(false);
    await saveValues();
    if (msg) msg.textContent = "Клавиши сброшены по умолчанию. " + (msg.textContent || "");
  });
  await load();
}

// ======== Менеджер паролей ========
async function pmCall(cmd, args) {
  try {
    const data = await tauri.core.invoke(cmd, args || {});
    return { ok: true, data };
  } catch (e) {
    return { ok: false, error: String(e) };
  }
}

function looksLikePassword(text) {
  if (typeof text !== "string") return false;
  const s = text.trim();
  if (s.length < 8 || s.length > 128) return false;
  if (/\s/.test(s)) return false;
  if (/^https?:\/\//i.test(s)) return false;
  if (/^[a-z]:\\/i.test(s) || s.includes("\\\\")) return false;
  if (/^[^@\s]+@[^@\s]+\.[a-z]{2,}$/i.test(s)) return false;
  let cats = 0;
  if (/[a-z]/.test(s)) cats++;
  if (/[A-Z]/.test(s)) cats++;
  if (/\d/.test(s)) cats++;
  if (/[^A-Za-z0-9]/.test(s)) cats++;
  if (cats < 2) return false;
  if (/^(.)\1+$/.test(s)) return false;
  return true;
}

async function initPasswords() {
  const setupBox = $("#pm-setup");
  if (!setupBox) return;
  const lockedBox = $("#pm-locked");
  const openBox = $("#pm-open");
  const listEl = $("#pm-list");
  let editingId = null;
  let pendingPassword = null;
  let lastSuggested = "";
  let passwordBannerText = "";
  let bannerTimer = null;
  let authResolve = null;
  let authTitle = "";

  function pmFormMsg(text) {
    const el = $("#pm-form-msg");
    if (el) el.textContent = text || "";
  }
  function pmMsg(id, text) {
    const el = $(id);
    if (el) el.textContent = text || "";
  }
  function showSection(st) {
    setupBox.hidden = !st || st.initialized;
    lockedBox.hidden = !st || !st.initialized || st.unlocked;
    openBox.hidden = !st || !st.initialized || !st.unlocked;
  }

  function resetForm() {
    editingId = null;
    ["#pm-service", "#pm-login", "#pm-password", "#pm-notes"].forEach((s) => {
      const el = $(s);
      if (el) el.value = "";
    });
    const p = $("#pm-password");
    if (p) p.placeholder = "Пароль";
    const c = $("#pm-cancel-btn");
    if (c) c.hidden = true;
  }

  async function pmLoadList() {
    const res = await pmCall("cmd_pm_list");
    if (!res.ok) return;
    const items = res.data || [];
    listEl.innerHTML = "";
    if (!items.length) {
      listEl.innerHTML = '<li class="empty-hint">Сохранённых паролей пока нет</li>';
      return;
    }
    items.forEach((it) => {
      const li = document.createElement("li");
      li.className = "pm-item";
      const info = document.createElement("div");
      info.className = "pm-item-info";
      const title = document.createElement("b");
      title.textContent = it.service || "(без названия)";
      info.appendChild(title);
      if (it.login) {
        const login = document.createElement("span");
        login.className = "caption";
        login.textContent = " · " + it.login;
        info.appendChild(login);
      }
      if (it.notes) {
        const notes = document.createElement("div");
        notes.className = "caption";
        notes.textContent = it.notes;
        info.appendChild(notes);
      }
      li.appendChild(info);
      const actions = document.createElement("div");
      actions.className = "pm-actions";
      const mkBtn = (label, cls, fn) => {
        const b = document.createElement("button");
        b.className = "btn btn-mini " + (cls || "");
        b.textContent = label;
        b.addEventListener("click", fn);
        actions.appendChild(b);
        return b;
      };
      mkBtn("Показать", "", async () => {
        const master = await askMaster("Показать пароль: " + (it.service || ""));
        if (!master) return;
        const r = await pmCall("cmd_pm_reveal", { id: it.id, master });
        if (!r.ok) { pmFormMsg(r.error); return; }
        let rev = li.querySelector(".pm-revealed");
        if (!rev) {
          rev = document.createElement("code");
          rev.className = "pm-revealed";
          li.appendChild(rev);
        }
        rev.textContent = r.data;
        setTimeout(() => { if (rev && rev.parentNode) rev.remove(); }, 15000);
      });
      mkBtn("Копировать", "", async () => {
        const master = await askMaster("Копировать пароль: " + (it.service || ""));
        if (!master) return;
        const r = await pmCall("cmd_pm_copy", { id: it.id, master, paste: false });
        pmFormMsg(r.ok ? "Пароль скопирован в буфер" : r.error);
      });
      mkBtn("Вставить", "btn-primary", async () => {
        const master = await askMaster("Вставить пароль: " + (it.service || ""));
        if (!master) return;
        const r = await pmCall("cmd_pm_copy", { id: it.id, master, paste: true });
        pmFormMsg(r.ok ? "Пароль вставлен в активное окно" : r.error);
      });
      mkBtn("Изменить", "", () => {
        editingId = it.id;
        $("#pm-service").value = it.service || "";
        $("#pm-login").value = it.login || "";
        $("#pm-password").value = "";
        $("#pm-notes").value = it.notes || "";
        $("#pm-password").placeholder = "Новый пароль (пусто — оставить прежний)";
        $("#pm-cancel-btn").hidden = false;
        $("#pm-service").focus();
      });
      mkBtn("Удалить", "", async () => {
        if (!window.confirm("Удалить запись «" + (it.service || "") + "»?")) return;
        const r = await pmCall("cmd_pm_delete", { id: it.id });
        if (!r.ok) { pmFormMsg(r.error); return; }
        await pmRefresh();
      });
      li.appendChild(actions);
      listEl.appendChild(li);
    });
  }

  async function pmRefresh() {
    const st = await invoke("cmd_pm_status");
    if (!st) return;
    showSection(st);
    if (st.unlocked) {
      const info = $("#pm-open-info");
      if (info) {
        info.textContent = "Записей: " + st.count + " · автоблокировка через " + Math.round((st.auto_lock_secs || 300) / 60) + " мин бездействия";
      }
      await pmLoadList();
      const pwdEl = $("#pm-password");
      if (pendingPassword && pwdEl) {
        pwdEl.value = pendingPassword;
        pendingPassword = null;
        const svc = $("#pm-service");
        if (svc) svc.focus();
        pmFormMsg("Пароль из буфера подставлен в форму — укажите сервис и сохраните.");
      }
    }
  }

  const authOverlay = $("#pm-auth-overlay");
  const authInput = $("#pm-auth-input");
  function closeAuth(val) {
    if (authOverlay) authOverlay.hidden = true;
    if (authInput) authInput.value = "";
    const title = $("#pm-auth-title");
    if (title) title.textContent = "Подтвердите мастер-пароль";
    const msg = $("#pm-auth-msg");
    if (msg) msg.textContent = "";
    const r = authResolve;
    authResolve = null;
    if (r) r(val);
  }
  function askMaster(title) {
    return new Promise((resolve) => {
      authResolve = resolve;
      authTitle = title || "Подтвердите мастер-пароль";
      const t = $("#pm-auth-title");
      if (t) t.textContent = authTitle;
      const msg = $("#pm-auth-msg");
      if (msg) msg.textContent = "Введите мастер-пароль сейфа";
      if (authOverlay) authOverlay.hidden = false;
      if (authInput) { authInput.value = ""; authInput.focus(); }
    });
  }
  const authOk = () => {
    const v = authInput ? authInput.value : "";
    if (!v) {
      const m = $("#pm-auth-msg");
      if (m) m.textContent = "Введите мастер-пароль";
      return;
    }
    closeAuth(v);
  };
  const authOkBtn = $("#pm-auth-ok");
  if (authOkBtn) authOkBtn.addEventListener("click", authOk);
  const authCancelBtn = $("#pm-auth-cancel");
  if (authCancelBtn) authCancelBtn.addEventListener("click", () => closeAuth(null));
  if (authInput) authInput.addEventListener("keydown", (e) => {
    if (e.key === "Enter") { e.preventDefault(); authOk(); }
    else if (e.key === "Escape") closeAuth(null);
  });
  if (authOverlay) authOverlay.addEventListener("mousedown", (e) => {
    if (e.target === authOverlay) closeAuth(null);
  });

  const createBtn = $("#pm-create-btn");
  if (createBtn) createBtn.addEventListener("click", async () => {
    const m1 = ($("#pm-new-master") || {}).value || "";
    const m2 = ($("#pm-new-master2") || {}).value || "";
    if (m1.length < 8) { pmMsg("#pm-setup-msg", "Мастер-пароль должен быть не короче 8 символов"); return; }
    if (m1 !== m2) { pmMsg("#pm-setup-msg", "Пароли не совпадают"); return; }
    const r = await pmCall("cmd_pm_create", { master: m1 });
    if (!r.ok) { pmMsg("#pm-setup-msg", r.error); return; }
    pmMsg("#pm-setup-msg", "");
    if ($("#pm-new-master")) $("#pm-new-master").value = "";
    if ($("#pm-new-master2")) $("#pm-new-master2").value = "";
    await pmRefresh();
  });

  async function unlock() {
    const master = ($("#pm-unlock-master") || {}).value || "";
    if (!master) { pmMsg("#pm-unlock-msg", "Введите мастер-пароль"); return; }
    const r = await pmCall("cmd_pm_unlock", { master });
    if (!r.ok) { pmMsg("#pm-unlock-msg", r.error); return; }
    pmMsg("#pm-unlock-msg", "");
    if ($("#pm-unlock-master")) $("#pm-unlock-master").value = "";
    await pmRefresh();
  }
  const unlockBtn = $("#pm-unlock-btn");
  if (unlockBtn) unlockBtn.addEventListener("click", unlock);
  const unlockInput = $("#pm-unlock-master");
  if (unlockInput) unlockInput.addEventListener("keydown", (e) => {
    if (e.key === "Enter") { e.preventDefault(); unlock(); }
  });

  const lockBtn = $("#pm-lock-btn");
  if (lockBtn) lockBtn.addEventListener("click", async () => {
    await invoke("cmd_pm_lock");
    resetForm();
    pmFormMsg("");
    await pmRefresh();
  });
  const cancelBtn = $("#pm-cancel-btn");
  if (cancelBtn) cancelBtn.addEventListener("click", resetForm);

  const saveBtn = $("#pm-save-btn");
  if (saveBtn) saveBtn.addEventListener("click", async () => {
    const entry = {
      id: editingId,
      service: ($("#pm-service") || {}).value || "",
      login: ($("#pm-login") || {}).value || "",
      password: ($("#pm-password") || {}).value || "",
      notes: ($("#pm-notes") || {}).value || "",
    };
    const r = await pmCall("cmd_pm_save", { entry });
    if (!r.ok) { pmFormMsg(r.error); return; }
    pmFormMsg("Запись сохранена");
    resetForm();
    await pmRefresh();
  });

  // --- Предложение сохранить скопированный пароль ---
  const banner = $("#pm-save-banner");
  function hideBanner() {
    if (banner) banner.hidden = true;
    if (bannerTimer) { clearTimeout(bannerTimer); bannerTimer = null; }
  }
  function showBanner(text) {
    if (!banner) return;
    passwordBannerText = text;
    banner.hidden = false;
    if (bannerTimer) clearTimeout(bannerTimer);
    bannerTimer = setTimeout(() => { banner.hidden = true; }, 15000);
  }
  const bannerClose = $("#pm-save-banner-close");
  if (bannerClose) bannerClose.addEventListener("click", hideBanner);
  const bannerSave = $("#pm-save-banner-save");
  if (bannerSave) bannerSave.addEventListener("click", async () => {
    const text = passwordBannerText;
    hideBanner();
    if (!text) return;
    const nav = document.querySelector('.nav-item[data-tab="settings"]');
    if (nav) nav.click();
    const tab = document.querySelector('.settings-tab[data-page="passwords"]');
    if (tab) tab.click();
    const st = await invoke("cmd_pm_status");
    if (st && st.unlocked) {
      const pwdEl = $("#pm-password");
      if (pwdEl) pwdEl.value = text;
      const svc = $("#pm-service");
      if (svc) svc.focus();
      pmFormMsg("Пароль из буфера подставлен в форму — укажите сервис и сохраните.");
    } else {
      pendingPassword = text;
      if (st && st.initialized) {
        pmMsg("#pm-unlock-msg", "Введите мастер-пароль, чтобы сохранить скопированный пароль.");
        const ui = $("#pm-unlock-master");
        if (ui) ui.focus();
      } else {
        pmMsg("#pm-setup-msg", "Создайте сейф, чтобы сохранить скопированный пароль.");
        const ni = $("#pm-new-master");
        if (ni) ni.focus();
      }
    }
  });

  const ev = window.__TAURI__ && window.__TAURI__.event;
  if (ev && ev.listen) {
    ev.listen("clip-updated", async () => {
      const items = await invoke("cmd_clip_list", { query: null });
      if (!items || !items.length) return;
      let latest = items[0];
      for (const it of items) {
        if (it && typeof it.id === "number" && (!latest || it.id > latest.id)) latest = it;
      }
      const text = latest && latest.kind === "text" ? (latest.text || "") : "";
      if (!looksLikePassword(text) || text === lastSuggested) return;
      const has = await invoke("cmd_pm_has_password", { text });
      if (has) return;
      lastSuggested = text;
      showBanner(text);
    });
  }

  await pmRefresh();
}

// ======== Умная сортировка рабочего стола ========
async function initDesktopSort() {
  const btnP = $("#desk-sort-preview");
  if (!btnP) return;
  const status = $("#desk-sort-status");
  const list = $("#desk-sort-list");
  const setStatus = (t) => { if (status) status.textContent = t || ""; };
  const call = async (cmd, args) => {
    try {
      if (!tauri || !tauri.core) throw new Error("Tauri недоступен");
      return await tauri.core.invoke(cmd, args || {});
    } catch (e) {
      setStatus("Ошибка: " + String(e && e.message ? e.message : e));
      return null;
    }
  };
  function renderPreview(p) {
    list.innerHTML = "";
    const moves = (p && p.moves) || [];
    moves.forEach((m) => {
      const li = document.createElement("li");
      const target = (m.to || "").split(/[\\/]/).pop();
      li.textContent = m.name + " → " + m.category + "/" + target;
      list.appendChild(li);
    });
    setStatus(moves.length ? "К сортировке: " + moves.length + " файл(ов)" : "На рабочем столе нечего сортировать");
    return moves.length;
  }
  btnP.addEventListener("click", async () => {
    setStatus("Сканирую рабочий стол…");
    const p = await call("cmd_desktop_sort_preview");
    if (!p) return;
    renderPreview(p);
  });
  const btnA = $("#desk-sort-apply");
  if (btnA) btnA.addEventListener("click", async () => {
    setStatus("Сканирую рабочий стол…");
    const p = await call("cmd_desktop_sort_preview");
    if (!p) return;
    const n = renderPreview(p);
    if (!n) return;
    if (!window.confirm("Переместить " + n + " файл(ов) в папки по категориям? Последнюю сортировку можно отменить.")) return;
    const r = await call("cmd_desktop_sort_apply");
    if (!r) return;
    setStatus("Перенесено файлов: " + r.moved + (r.failed && r.failed.length ? " · ошибок: " + r.failed.length + " (" + r.failed[0] + ")" : ""));
    list.innerHTML = "";
  });
  const btnU = $("#desk-sort-undo");
  if (btnU) btnU.addEventListener("click", async () => {
    const n = await call("cmd_desktop_sort_undo");
    list.innerHTML = "";
    if (n !== null) setStatus(n ? ("Возвращено файлов: " + n) : "Отменять нечего");
  });
}

// ======== Проверка файлов: VirusTotal (по согласию) ========
async function initSecurity() {
  const keyInput = $("#vt-api-key");
  if (!keyInput) return;
  const status = $("#vt-status");
  const promptCb = $("#vt-prompt-toggle");
  const cur = await invoke("cmd_get_settings");
  const s0 = (cur && cur.settings) || {};
  keyInput.value = s0.vt_api_key || "";
  if (promptCb) promptCb.checked = s0.vt_prompt_downloads !== false;

  async function saveVt(patch, msg) {
    const c = await invoke("cmd_get_settings");
    if (!c || !c.settings) return;
    const settings = c.settings;
    Object.assign(settings, patch);
    const res = await invoke("cmd_save_settings", { settings });
    if (res && res.ok) window.__settings = settings;
    if (status) status.textContent = res && res.ok ? (msg || "Сохранено") : "Ошибка сохранения";
  }
  const saveBtn = $("#vt-save-key");
  if (saveBtn) saveBtn.addEventListener("click", () => {
    const key = keyInput.value.trim();
    keyInput.value = key;
    saveVt({ vt_api_key: key }, key ? "Ключ VirusTotal сохранён" : "Ключ VirusTotal очищен");
  });
  if (promptCb) promptCb.addEventListener("change", () => {
    saveVt({ vt_prompt_downloads: promptCb.checked }, promptCb.checked ? "Предложение проверки включено" : "Предложение проверки отключено");
  });

  const banner = $("#vt-download-banner");
  const text = $("#vt-download-text");
  let current = null;
  let timer = null;
  function hide() {
    if (banner) banner.hidden = true;
    if (timer) { clearTimeout(timer); timer = null; }
    current = null;
  }
  const ev = window.__TAURI__ && window.__TAURI__.event;
  if (ev && ev.listen) {
    ev.listen("download-detected", async (e) => {
      const p = e && e.payload;
      if (!p || !p.path) return;
      const c = await invoke("cmd_get_settings");
      const s = (c && c.settings) || {};
      if (s.vt_prompt_downloads === false) return;
      current = p;
      if (text) text.textContent = "Скачан файл: " + (p.name || p.path) + ". Проверить на VirusTotal?";
      if (banner) {
        banner.hidden = false;
        if (timer) clearTimeout(timer);
        timer = setTimeout(hide, 30000);
      }
    });
  }
  const skip = $("#vt-download-skip");
  if (skip) skip.addEventListener("click", hide);
  const check = $("#vt-download-check");
  if (check)   check.addEventListener("click", async () => {
    const f = current;
    hide();
    if (!f) return;
    if (status) status.textContent = "Проверяю файл на VirusTotal…";
    const res = await invoke("cmd_security_check_file", { path: f.path });
    if (status) status.textContent = res && res.message ? res.message : "Не удалось выполнить проверку";
  });
}

// ======== Окно проверки скачанного файла (поверх всех окон) ========
async function initDownloadCheck() {
  document.body.classList.add("downloadcheck-window");
  const shell = document.getElementById("app-shell");
  if (shell) shell.hidden = true;
  const overlay = document.getElementById("downloadcheck-overlay");
  if (overlay) overlay.hidden = false;
  const nameEl = $("#downloadcheck-name");
  const statusEl = $("#downloadcheck-status");
  const checkBtn = $("#downloadcheck-check");
  const skipBtn = $("#downloadcheck-skip");
  let pending = null;
  let busy = false;
  const core = (tauri && tauri.core) ? tauri.core : null;

  async function refresh() {
    if (!core) return;
    let p = null;
    try { p = await core.invoke("cmd_security_pending_download"); } catch (_) { p = null; }
    if (!p || !p.path) {
      if (nameEl) nameEl.textContent = "Нет новых загрузок";
      if (checkBtn) checkBtn.disabled = true;
      return;
    }
    pending = p;
    if (nameEl) {
      nameEl.textContent = p.name || p.path;
      nameEl.title = p.path;
    }
    if (statusEl) statusEl.textContent = "";
    if (checkBtn) {
      checkBtn.disabled = !!busy;
      checkBtn.hidden = false;
    }
    if (skipBtn) skipBtn.textContent = "Пропустить";
  }

  if (core) {
    const ev = tauri.event;
    if (ev && ev.listen) ev.listen("download-prompt", refresh);
  }

  if (checkBtn) checkBtn.addEventListener("click", async () => {
    if (!pending || !core || busy) return;
    busy = true;
    checkBtn.disabled = true;
    if (skipBtn) skipBtn.disabled = true;
    if (statusEl) statusEl.textContent = "Проверяю файл на VirusTotal…";
    try {
      const res = await core.invoke("cmd_security_check_file", { path: pending.path });
      if (statusEl) statusEl.textContent = (res && res.message) ? res.message : "Проверка выполнена.";
      const done = document.createElement("div");
      done.textContent = "";
    } catch (e) {
      if (statusEl) statusEl.textContent = "Ошибка проверки: " + String(e);
    } finally {
      busy = false;
      if (skipBtn) {
        skipBtn.disabled = false;
        skipBtn.textContent = "Закрыть";
      }
      if (checkBtn) checkBtn.hidden = true;
    }
  });

  if (skipBtn) skipBtn.addEventListener("click", async () => {
    if (busy || !core) return;
    try { await core.invoke("cmd_security_dismiss_download"); } catch (_) {}
    if (overlay) overlay.hidden = true;
  });

  await refresh();
}

// ======== Автообновления ========
async function initUpdater() {
  const feedInput = $("#update-feed-url");
  if (!feedInput) return;
  const tokenInput = $("#update-token");
  const autoCb = $("#update-auto-toggle");
  const status = $("#update-status");
  const notes = $("#update-notes");
  const checkBtn = $("#update-check-btn");
  const installBtn = $("#update-install-btn");
  const banner = $("#update-banner");
  const bannerText = $("#update-banner-text");
  const bannerInstall = $("#update-banner-install");
  const bannerLater = $("#update-banner-later");
  const curVersion = $("#update-current-version");
  const appInfo = await invoke("cmd_app_info");
  if (appInfo && curVersion) curVersion.textContent = appInfo.version;
  const info = await invoke("cmd_get_settings");
  const s0 = (info && info.settings) || {};
  feedInput.value = s0.update_feed_url || "";
  if (tokenInput) tokenInput.value = s0.update_token || "";
  if (autoCb) autoCb.checked = s0.update_auto_check !== false;

  let pending = null;
  let checking = false;
  let installing = false;
  let dismissedVersion = "";

  async function saveUpdater(patch, msg) {
    const c = await invoke("cmd_get_settings");
    if (!c || !c.settings) return;
    const settings = c.settings;
    Object.assign(settings, patch);
    const res = await invoke("cmd_save_settings", { settings });
    if (res && res.ok) window.__settings = settings;
    if (status) status.textContent = res && res.ok ? (msg || "Сохранено") : "Ошибка сохранения";
  }

  function setNotes(text) {
    if (!notes) return;
    if (text && text.trim()) {
      notes.textContent = text.trim();
      notes.hidden = false;
    } else {
      notes.textContent = "";
      notes.hidden = true;
    }
  }

  function hideBanner() {
    if (banner) banner.hidden = true;
  }

  function showBanner(res) {
    pending = res;
    if (dismissedVersion && dismissedVersion === res.latest_version) return;
    if (bannerText) bannerText.textContent = "Доступно обновление DeskPilot v" + res.latest_version;
    if (banner) banner.hidden = false;
  }

  async function doCheck(manual) {
    if (checking || installing) return;
    checking = true;
    if (manual && status) status.textContent = "Проверяю обновления…";
    if (manual && checkBtn) checkBtn.disabled = true;
    try {
      const u = feedInput.value.trim();
      const t = tokenInput ? tokenInput.value.trim() : "";
      const res = await invoke("cmd_updater_check", { url: u || null, token: t });
      if (res && res.available) {
        pending = res;
        setNotes(res.notes || "");
        if (status) status.textContent = "Доступна версия v" + res.latest_version + " (текущая v" + res.current_version + ").";
        if (installBtn) installBtn.hidden = false;
        showBanner(res);
      } else {
        pending = null;
        setNotes("");
        if (status) status.textContent = "Установлена последняя версия" + (res && res.current_version ? " (v" + res.current_version + ")" : "") + ".";
        if (installBtn) installBtn.hidden = true;
        hideBanner();
      }
    } catch (e) {
      if (manual) {
        if (status) status.textContent = "Не удалось проверить обновления: " + String(e);
      }
      if (installBtn) installBtn.hidden = true;
    } finally {
      checking = false;
      if (checkBtn) checkBtn.disabled = false;
    }
  }

  async function doInstall() {
    if (installing) return;
    if (!pending) {
      await doCheck(true);
      if (!pending) return;
    }
    installing = true;
    const label = "Скачиваю обновление… Приложение перезапустится автоматически.";
    if (status) status.textContent = label;
    if (bannerText) bannerText.textContent = "Скачиваю обновление…";
    if (installBtn) {
      installBtn.disabled = true;
      installBtn.textContent = "Скачивание…";
    }
    if (bannerInstall) {
      bannerInstall.disabled = true;
      bannerInstall.textContent = "Скачивание…";
    }
    try {
      const res = await invoke("cmd_updater_install", {
        url: feedInput.value.trim() || null,
        token: tokenInput ? tokenInput.value.trim() : "",
      });
      const msg = res && res.message ? res.message : "Обновление установлено. Перезапуск…";
      if (status) status.textContent = msg;
      if (bannerText) bannerText.textContent = msg;
    } catch (e) {
      installing = false;
      if (status) status.textContent = "Не удалось установить обновление: " + String(e);
      if (bannerText) bannerText.textContent = "Ошибка обновления";
      if (installBtn) {
        installBtn.disabled = false;
        installBtn.textContent = "Обновить сейчас";
      }
      if (bannerInstall) {
        bannerInstall.disabled = false;
        bannerInstall.textContent = "Обновить";
      }
    }
  }

  if (autoCb) autoCb.addEventListener("change", () => {
    saveUpdater(
      { update_auto_check: autoCb.checked },
      autoCb.checked ? "Автопроверка обновлений включена" : "Автопроверка обновлений отключена"
    );
  });
  const saveFeed = $("#update-save-feed");
  if (saveFeed) saveFeed.addEventListener("click", () => {
    const u = feedInput.value.trim();
    const t = tokenInput ? tokenInput.value.trim() : "";
    feedInput.value = u;
    if (tokenInput) tokenInput.value = t;
    saveUpdater({ update_feed_url: u, update_token: t }, "Настройки обновлений сохранены");
  });
  if (checkBtn) checkBtn.addEventListener("click", () => doCheck(true));
  if (installBtn) installBtn.addEventListener("click", doInstall);
  if (bannerInstall) bannerInstall.addEventListener("click", doInstall);
  if (bannerLater) bannerLater.addEventListener("click", () => {
    dismissedVersion = pending && pending.latest_version ? pending.latest_version : "";
    hideBanner();
  });

  if (s0.update_auto_check !== false) {
    setTimeout(() => doCheck(false), 4000);
    setInterval(() => doCheck(false), 6 * 60 * 60 * 1000);
  }
}
