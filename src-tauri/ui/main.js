// DeskPilot 2 — фронтенд Tauri.
const tauri = window.__TAURI__;
const qs = new URLSearchParams(location.search);
const isPaletteWindow = qs.get("palette") === "1";
const isMiniWindow = qs.get("mini") === "1";
const isDownloadCheckWindow = qs.get("downloadcheck") === "1";
const isPetWindow = qs.get("pet") === "1";
const isBatteryBarWindow = qs.get("batterybar") === "1";
const isRadialWindow = qs.get("radial") === "1";
const isQuickToolsWindow = qs.get("quicktools") === "1";
const isVoiceWindow = qs.get("voice") === "1";
const isVoiceFxWindow = qs.get("voicefx") === "1";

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
  // Шрифт интерфейса (переменная --font используется во всех стилях).
  const FONTS = {
    system: '"Segoe UI", system-ui, -apple-system, sans-serif',
    segoe: '"Segoe UI", system-ui, sans-serif',
    georgia: 'Georgia, "Times New Roman", serif',
    consolas: 'Consolas, "Courier New", monospace',
  };
  const fontVal = FONTS[s.font_family] || FONTS.system;
  if (s.font_family && s.font_family !== "system") b.setProperty("--font", fontVal);
  else b.removeProperty("--font");
  // Скорость анимации питомца (множитель длительности keyframes).
  const petK = s.pet_speed === "slow" ? 1.6 : s.pet_speed === "fast" ? 0.6 : 1;
  b.setProperty("--pet-k", String(petK));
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
} else if (isPetWindow) {
  initPetWindow();
} else if (isBatteryBarWindow) {
  initBatteryBarWindow();
} else if (isRadialWindow) {
  initRadialWindow();
} else if (isQuickToolsWindow) {
  initQuickToolsWindow();
} else if (isVoiceWindow) {
  initVoiceWindow();
} else if (isVoiceFxWindow) {
  initVoiceFxWindow();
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
  initBatteryUi();
  initPetUi();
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
  initDiagnostics();
  initTools();
  initMusicUi();
  initAiChat();
  initAssistantUi();
  initDesktop();
}

// ======== ГОЛОС И AI: кнопки быстрого запуска ========
function initAssistantUi() {
  const openBtn = $("#assistant-voice-open");
  const modeBtn = $("#assistant-voice-mode");
  const chip = $("#assistant-voice-chip");
  const run = (args) => invoke("cmd_voice_open", args).catch((e) => {
    if (chip) chip.textContent = typeof e === "string" ? e : (e && e.message) || String(e);
  });
  if (openBtn) openBtn.addEventListener("click", () => run({ start: false, voice_mode: false }));
  if (modeBtn) modeBtn.addEventListener("click", () => run({ start: false, voice_mode: true }));
  if (chip) chip.textContent = "Ctrl+Alt+V";
  const fxBtn = $("#assistant-voicefx-open");
  if (fxBtn) fxBtn.addEventListener("click", () => invoke("cmd_voicefx_open"));
}

// ======== Рабочий стол в стиле iTop: управление из основного окна ========
async function initDesktop() {
  const view = $("#view-desktop");
  if (!view) return;
  const byId = (id) => document.getElementById(id);
  const setMsg = (id, t) => { const el = byId(id); if (el) el.textContent = t || ""; };
  const errText = (e) => (typeof e === "string" ? e : (e && e.message) || String(e));
  const parseExts = (s) => String(s || "").split(/[,\s;]+/).map((x) => x.trim()).filter(Boolean);
  let state = null;

  function applyDeskState(st) {
    if (!st || !st.doc) return;
    state = st;
    const info = byId("desk-info");
    if (info) {
      info.textContent = "Боксов: " + st.doc.boxes.length + " из " + st.max_boxes + (st.is_pro ? " (Pro)" : " (бесплатная версия)") + " · страниц: " + st.doc.pages.length;
    }
    const r = st.doc.rules || {};
    if (byId("desk-rules-docs")) byId("desk-rules-docs").value = (r.docs || []).join(", ");
    if (byId("desk-rules-images")) byId("desk-rules-images").value = (r.images || []).join(", ");
    if (byId("desk-rules-apps")) byId("desk-rules-apps").value = (r.apps || []).join(", ");
  }

  async function loadDeskState() {
    try { applyDeskState(await invoke("cmd_desk_state")); } catch (e) { setMsg("desk-msg", errText(e)); }
  }

  const toggle = byId("desk-enabled-toggle");
  if (toggle) {
    try {
      const c = await invoke("cmd_get_settings");
      if (c && c.settings) toggle.checked = !!c.settings.desk_enabled;
    } catch (_) {}
    toggle.addEventListener("change", async () => {
      try {
        const cur = await invoke("cmd_get_settings");
        const settings = Object.assign({}, cur ? cur.settings : {}, { desk_enabled: toggle.checked });
        const res = await invoke("cmd_save_settings", { settings });
        if (res && res.ok) {
          window.__settings = settings;
          setMsg("desk-msg", toggle.checked ? "Рабочий стол DeskPilot включён: иконки Windows скрыты" : "Включены стандартные иконки Windows");
        } else {
          setMsg("desk-msg", "Ошибка сохранения настроек");
        }
      } catch (e) { setMsg("desk-msg", errText(e)); }
    });
  }

  byId("desk-open-btn")?.addEventListener("click", async () => {
    try {
      const c = await invoke("cmd_get_settings");
      if (c && c.settings && !c.settings.desk_enabled) {
        setMsg("desk-msg", "Сначала включите переключатель «Рабочий стол DeskPilot».");
        return;
      }
      await invoke("cmd_show_window", { label: "desk" });
    } catch (e) { setMsg("desk-msg", errText(e)); }
  });
  byId("desk-scan-btn")?.addEventListener("click", async () => {
    try { applyDeskState(await invoke("cmd_desk_scan")); setMsg("desk-msg", "Иконки рабочего стола синхронизированы"); }
    catch (e) { setMsg("desk-msg", errText(e)); }
  });
  byId("desk-sort-btn")?.addEventListener("click", async () => {
    try {
      applyDeskState(await invoke("cmd_desk_auto_sort"));
      setMsg("desk-msg", "Иконки разложены по группам в боксы. Откройте рабочий стол, чтобы увидеть результат.");
    } catch (e) { setMsg("desk-msg", errText(e)); }
  });
  byId("desk-rules-save")?.addEventListener("click", async () => {
    const rules = {
      docs: parseExts((byId("desk-rules-docs") || {}).value),
      images: parseExts((byId("desk-rules-images") || {}).value),
      apps: parseExts((byId("desk-rules-apps") || {}).value),
    };
    try {
      applyDeskState(await invoke("cmd_desk_rules_set", { rules }));
      setMsg("desk-rules-msg", "Правила сохранены");
    } catch (e) { setMsg("desk-rules-msg", errText(e)); }
  });

  // --- Скриншоты ---
  const shotStatus = (t) => setMsg("shot-result", t);
  const copyOn = () => { const el = byId("shot-clip"); return el ? !!el.checked : true; };
  const bindShot = (id, fn) => byId(id)?.addEventListener("click", async () => {
    try { await fn(); } catch (e) { shotStatus("Ошибка: " + errText(e)); }
  });
  bindShot("shot-full", async () => { shotStatus("Снимаю экран…"); await invoke("cmd_shot_full", { copy: copyOn() }); });
  bindShot("shot-window", async () => { shotStatus("Снимаю активное окно…"); await invoke("cmd_shot_window", { copy: copyOn() }); });
  bindShot("shot-region", async () => { shotStatus("Выделите область на экране…"); await invoke("cmd_shot_region_start"); });
  bindShot("shot-scroll", async () => { shotStatus("Прокручиваю окно и склеиваю кадры…"); await invoke("cmd_shot_scroll", { copy: copyOn() }); });
  const ev = window.__TAURI__ && window.__TAURI__.event;
  if (ev && ev.listen) ev.listen("shot-result", (e) => {
    const p = e && e.payload ? e.payload : {};
    shotStatus((p.message || "") + (p.path ? " — " + p.path : ""));
  });

  // --- Кастомизация панели, боксов и виджетов рабочего стола ---
  let dcCfg = {};
  async function dcLoad() {
    try { const c = await invoke("cmd_get_settings"); dcCfg = Object.assign({}, c && c.settings); } catch (_) { dcCfg = {}; }
    const pos = byId("dc-bar-pos");
    if (pos) pos.value = ["bottom", "top", "left", "right"].includes(dcCfg.desk_bar_position) ? dcCfg.desk_bar_position : "bottom";
    const bc = byId("dc-bar-collapse"); if (bc) bc.checked = !!dcCfg.desk_bar_collapse;
    const bo = byId("dc-bar-opacity"), bov = byId("dc-bar-opacity-val");
    if (bo) { const v = Math.max(35, Math.min(100, parseInt(dcCfg.desk_bar_opacity, 10) || 94)); bo.value = v; if (bov) bov.textContent = v + "%"; }
    const bs = byId("dc-bar-scale"), bsv = byId("dc-bar-scale-val");
    if (bs) { const v = Math.max(80, Math.min(130, parseInt(dcCfg.desk_bar_scale, 10) || 100)); bs.value = v; if (bsv) bsv.textContent = v + "%"; }
    const bh = byId("dc-boxes-hover"); if (bh) bh.checked = !!dcCfg.desk_boxes_hover_collapse;
    const wo = byId("dc-widgets-opacity"), wov = byId("dc-widgets-opacity-val");
    if (wo) { const v = Math.max(1, Math.min(100, parseInt(dcCfg.desk_widgets_opacity, 10) || 100)); wo.value = v; if (wov) wov.textContent = v + "%"; }
    const wh = byId("dc-widgets-hover"); if (wh) wh.checked = !!dcCfg.desk_widgets_hover_collapse;
  }
  async function dcSave(patch, msg) {
    try {
      const cur = await invoke("cmd_get_settings");
      const settings = Object.assign({}, cur ? cur.settings : {}, patch);
      const res = await invoke("cmd_save_settings", { settings });
      if (res && res.ok) {
        window.__settings = settings;
        setMsg("dc-msg", msg || "Сохранено");
      } else {
        setMsg("dc-msg", "Ошибка сохранения настроек");
      }
    } catch (e) { setMsg("dc-msg", errText(e)); }
  }
  await dcLoad();
  byId("dc-bar-pos")?.addEventListener("change", (e) => dcSave({ desk_bar_position: e.target.value }, "Позиция панели сохранена"));
  byId("dc-bar-collapse")?.addEventListener("change", (e) => dcSave({ desk_bar_collapse: !!e.target.checked }, e.target.checked ? "Панель будет сворачиваться" : "Панель всегда развёрнута"));
  const dcBarOp = byId("dc-bar-opacity");
  if (dcBarOp) {
    dcBarOp.addEventListener("input", () => { const v = byId("dc-bar-opacity-val"); if (v) v.textContent = dcBarOp.value + "%"; });
    dcBarOp.addEventListener("change", () => dcSave({ desk_bar_opacity: parseInt(dcBarOp.value, 10) || 94 }, "Прозрачность панели сохранена"));
  }
  const dcBarScale = byId("dc-bar-scale");
  if (dcBarScale) {
    dcBarScale.addEventListener("input", () => { const v = byId("dc-bar-scale-val"); if (v) v.textContent = dcBarScale.value + "%"; });
    dcBarScale.addEventListener("change", () => dcSave({ desk_bar_scale: parseInt(dcBarScale.value, 10) || 100 }, "Размер панели сохранён"));
  }
  byId("dc-boxes-hover")?.addEventListener("change", (e) => dcSave({ desk_boxes_hover_collapse: !!e.target.checked }, e.target.checked ? "Боксы будут сворачиваться" : "Боксы всегда развёрнуты"));
  const dcWOp = byId("dc-widgets-opacity");
  if (dcWOp) {
    dcWOp.addEventListener("input", () => { const v = byId("dc-widgets-opacity-val"); if (v) v.textContent = dcWOp.value + "%"; });
    dcWOp.addEventListener("change", () => dcSave({ desk_widgets_opacity: Math.max(1, Math.min(100, parseInt(dcWOp.value, 10) || 100)) }, "Прозрачность виджетов сохранена"));
  }
  byId("dc-widgets-hover")?.addEventListener("change", (e) => dcSave({ desk_widgets_hover_collapse: !!e.target.checked }, e.target.checked ? "Виджеты будут сворачиваться" : "Виджеты всегда развёрнуты"));

  await loadDeskState();
}

// ======== Утилиты: пипет, конвертер, заметки, скриншот с задержкой ========
async function initTools() {
  const toolsView = $("#view-tools");
  if (!toolsView) return;
  const status = $("#tools-status");

  // --- Цветовой пипет ---
  const pickBtn = $("#pick-color-btn");
  const swatch = $("#pick-color-swatch");
  const hexEl = $("#pick-color-hex");
  const rgbEl = $("#pick-color-rgb");
  const pickStatus = $("#pick-color-status");
  const pickCopy = $("#pick-color-copy");
  let pickedHex = "";
  if (pickBtn) {
    let countdownTimer = null;
    pickBtn.addEventListener("click", () => {
      if (countdownTimer) return;
      if (pickStatus) pickStatus.textContent = "Наведите курсор на нужную точку экрана…";
      let left = 3;
      pickBtn.disabled = true;
      pickBtn.textContent = "Определяем… " + left;
      countdownTimer = setInterval(async () => {
        left -= 1;
        if (left > 0) {
          pickBtn.textContent = "Определяем… " + left;
          return;
        }
        clearInterval(countdownTimer);
        countdownTimer = null;
        try {
          const res = await invoke("cmd_pick_pixel_color");
          if (res && res.hex) {
            pickedHex = res.hex;
            if (swatch) swatch.style.background = res.hex;
            if (hexEl) hexEl.textContent = res.hex;
            if (rgbEl) rgbEl.textContent = "rgb(" + res.r + ", " + res.g + ", " + res.b + ") · x=" + res.x + ", y=" + res.y;
            if (pickCopy) pickCopy.hidden = false;
            if (pickStatus) pickStatus.textContent = "Цвет взят из точки под курсором";
          } else {
            if (pickStatus) pickStatus.textContent = "Не удалось определить цвет под курсором";
          }
        } catch (e) {
          if (pickStatus) pickStatus.textContent = "Ошибка пипета: " + String(e);
        } finally {
          pickBtn.disabled = false;
          pickBtn.textContent = "Определить цвет (3 с)";
        }
      }, 1000);
    });
  }
  if (pickCopy) pickCopy.addEventListener("click", async () => {
    if (!pickedHex) return;
    try {
      await navigator.clipboard.writeText(pickedHex);
      if (pickStatus) pickStatus.textContent = "HEX скопирован в буфер: " + pickedHex;
    } catch (_) {
      if (pickStatus) pickStatus.textContent = "Не удалось скопировать HEX";
    }
  });

  // --- Конвертер единиц ---
  const convCat = $("#conv-cat");
  const convValue = $("#conv-value");
  const convFrom = $("#conv-from");
  const convTo = $("#conv-to");
  const convResult = $("#conv-result");
  const convSwap = $("#conv-swap");
  const CONV = {
    data: {
      units: { b: "Байты", kb: "Килобайты", mb: "Мегабайты", gb: "Гигабайты", tb: "Терабайты", bit: "Биты" },
      base: { b: 1, kb: 1024, mb: 1048576, gb: 1073741824, tb: 1099511627776, bit: 1 / 8 },
    },
    temp: { units: { c: "°C", f: "°F", k: "К" }, special: true },
    len: {
      units: { mm: "мм", cm: "см", m: "м", km: "км", inch: "дюйм", ft: "фут", mi: "миля" },
      base: { mm: 0.001, cm: 0.01, m: 1, km: 1000, inch: 0.0254, ft: 0.3048, mi: 1609.344 },
    },
    mass: {
      units: { mg: "мг", g: "г", kg: "кг", t: "т", oz: "унц.", lb: "фунт" },
      base: { mg: 0.000001, g: 0.001, kg: 1, t: 1000, oz: 0.028349523125, lb: 0.45359237 },
    },
  };
  function fillConvUnits() {
    if (!convCat || !convFrom || !convTo) return;
    const cfg = CONV[convCat.value] || CONV.data;
    const keys = Object.keys(cfg.units);
    [convFrom, convTo].forEach((sel, idx) => {
      sel.innerHTML = "";
      keys.forEach((k) => {
        const o = document.createElement("option");
        o.value = k;
        o.textContent = cfg.units[k];
        sel.appendChild(o);
      });
      sel.value = keys[Math.min(idx === 0 ? 0 : 1, keys.length - 1)];
    });
    if (convCat.value === "temp") {
      convFrom.value = "c";
      convTo.value = "f";
    }
    convert();
  }
  function convert() {
    if (!convResult || !convCat || !convValue || !convFrom || !convTo) return;
    const v = parseFloat(convValue.value);
    if (!isFinite(v)) {
      convResult.textContent = "—";
      return;
    }
    const cat = convCat.value;
    let out;
    if (cat === "temp") {
      let c = v;
      if (convFrom.value === "f") c = (v - 32) * 5 / 9;
      else if (convFrom.value === "k") c = v - 273.15;
      if (convTo.value === "c") out = c;
      else if (convTo.value === "f") out = c * 9 / 5 + 32;
      else out = c + 273.15;
    } else {
      const cfg = CONV[cat] || CONV.data;
      const from = cfg.base[convFrom.value];
      const to = cfg.base[convTo.value];
      out = (from && to) ? v * from / to : NaN;
    }
    if (!isFinite(out)) {
      convResult.textContent = "—";
      return;
    }
    const pretty = Math.abs(out) >= 1e12 || (Math.abs(out) > 0 && Math.abs(out) < 1e-6)
      ? out.toExponential(6)
      : out.toLocaleString("ru-RU", { maximumFractionDigits: 8 });
    const label = (CONV[cat] || CONV.data).units[convTo.value] || "";
    convResult.textContent = pretty + " " + label;
  }
  if (convCat) {
    convCat.addEventListener("change", fillConvUnits);
    convValue.addEventListener("input", convert);
    convFrom.addEventListener("change", convert);
    convTo.addEventListener("change", convert);
    if (convSwap) convSwap.addEventListener("click", () => {
      const a = convFrom.value;
      convFrom.value = convTo.value;
      convTo.value = a;
      convert();
    });
  }
  fillConvUnits();

  // --- Заметки ---
  const noteTitle = $("#note-title");
  const noteText = $("#note-text");
  const noteSave = $("#note-save");
  const noteNew = $("#note-new");
  const noteDelete = $("#note-delete");
  const noteStatus = $("#note-status");
  const notesList = $("#notes-list");
  let notes = [];
  let currentNoteId = null;

  function renderNotes() {
    if (!notesList) return;
    notesList.innerHTML = "";
    if (!notes.length) {
      notesList.innerHTML = '<li class="empty-hint">Заметок пока нет</li>';
      return;
    }
    notes.forEach((n) => {
      const li = document.createElement("li");
      li.style.cursor = "pointer";
      const title = (n.title || "").trim() || "(без заголовка)";
      const preview = (n.text || "").replace(/\s+/g, " ").slice(0, 80);
      li.innerHTML =
        '<span class="item-main"><strong>' + escapeHtml(title) + "</strong>" +
        '<div class="item-sub">' + escapeHtml(preview) + "</div></span>" +
        '<span class="item-actions"><span class="badge ' + (n.id === currentNoteId ? "on" : "off") + '">' +
        (n.id === currentNoteId ? "открыта" : "заметка") + "</span></span>";
      li.addEventListener("click", () => {
        currentNoteId = n.id;
        if (noteTitle) noteTitle.value = n.title || "";
        if (noteText) noteText.value = n.text || "";
        renderNotes();
      });
      notesList.appendChild(li);
    });
  }
  async function saveNotes() {
    const ok = await invoke("cmd_notes_save", { notes });
    if (noteStatus) noteStatus.textContent = ok ? "Сохранено" : "Не удалось сохранить заметки";
    return ok;
  }
  async function loadNotes() {
    const data = await invoke("cmd_notes_load");
    notes = Array.isArray(data) ? data : [];
    renderNotes();
  }
  if (noteSave) noteSave.addEventListener("click", async () => {
    const title = (noteTitle && noteTitle.value || "").trim();
    const text = (noteText && noteText.value || "");
    if (!title && !text.trim()) {
      if (noteStatus) noteStatus.textContent = "Пустая заметка — нечего сохранять";
      return;
    }
    const now = Math.floor(Date.now() / 1000);
    if (currentNoteId) {
      const n = notes.find((x) => x.id === currentNoteId);
      if (n) {
        n.title = title;
        n.text = text;
        n.updated_at = now;
      }
    } else {
      const id = "n" + Date.now();
      notes.unshift({ id, title, text, updated_at: now });
      currentNoteId = id;
    }
    if (await saveNotes()) renderNotes();
  });
  if (noteNew) noteNew.addEventListener("click", () => {
    currentNoteId = null;
    if (noteTitle) noteTitle.value = "";
    if (noteText) noteText.value = "";
    if (noteStatus) noteStatus.textContent = "Новая заметка";
    renderNotes();
  });
  if (noteDelete) noteDelete.addEventListener("click", async () => {
    if (!currentNoteId) {
      if (noteStatus) noteStatus.textContent = "Выберите заметку в списке";
      return;
    }
    notes = notes.filter((x) => x.id !== currentNoteId);
    currentNoteId = null;
    if (noteTitle) noteTitle.value = "";
    if (noteText) noteText.value = "";
    if (await saveNotes()) {
      if (noteStatus) noteStatus.textContent = "Заметка удалена";
      renderNotes();
    }
  });
  await loadNotes();

  // --- Скриншот с задержкой ---
  const shotDelay = $("#shot-delay");
  const shotBtn = $("#shot-delayed");
  const shotStatus = $("#shot-status");
  if (shotBtn) {
    let counting = null;
    shotBtn.addEventListener("click", () => {
      if (counting) return;
      const secs = parseInt((shotDelay && shotDelay.value) || "0", 10) || 0;
      if (secs <= 0) {
        doShot();
        return;
      }
      let left = secs;
      shotBtn.disabled = true;
      shotBtn.textContent = "Снимок через " + left + " с";
      if (shotStatus) shotStatus.textContent = "Приготовьтесь…";
      counting = setInterval(() => {
        left -= 1;
        if (left > 0) {
          shotBtn.textContent = "Снимок через " + left + " с";
          return;
        }
        clearInterval(counting);
        counting = null;
        doShot();
      }, 1000);
    });
  }
  async function doShot() {
    if (shotStatus) shotStatus.textContent = "Делаю снимок…";
    try {
      const path = await invoke("cmd_screenshot");
      if (shotStatus) shotStatus.textContent = path ? "Скриншот сохранён: " + path : "Не удалось сделать скриншот";
      if (status) status.textContent = path ? "Скриншот готов" : "";
    } catch (e) {
      if (shotStatus) shotStatus.textContent = "Ошибка скриншота: " + String(e);
    } finally {
      if (shotBtn) {
        shotBtn.disabled = false;
        shotBtn.textContent = "Сделать скриншот";
      }
    }
  }
}

// ======== Диагностика и список изменений ========
async function initDiagnostics() {
  const out = $("#diag-output");
  const status = $("#diag-status");
  if (!out) return;
  let report = "";

  async function refresh() {
    const info = await invoke("cmd_diagnostics_info");
    if (!info) {
      if (status) status.textContent = "Не удалось собрать отчёт";
      return;
    }
    report = info.report || "";
    out.textContent = report;
    out.hidden = false;
    if (status) status.textContent = "Отчёт от " + new Date().toLocaleTimeString("ru-RU");
  }

  const btnRefresh = $("#diag-refresh");
  if (btnRefresh) btnRefresh.addEventListener("click", refresh);
  const btnExport = $("#diag-export");
  if (btnExport) btnExport.addEventListener("click", async () => {
    const p = await invoke("cmd_diagnostics_export");
    if (status) status.textContent = p ? "Сохранено: " + p : "Ошибка сохранения отчёта";
  });
  const btnCopy = $("#diag-copy");
  if (btnCopy) btnCopy.addEventListener("click", async () => {
    if (!report) await refresh();
    if (!report) return;
    try {
      await navigator.clipboard.writeText(report);
      if (status) status.textContent = "Отчёт скопирован в буфер";
    } catch (_) {
      if (status) status.textContent = "Не удалось скопировать отчёт";
    }
  });
  await refresh();

  // Список изменений (CHANGELOG.md, встроен в сборку).
  const chBtn = $("#changelog-toggle");
  const chBox = $("#changelog-box");
  if (chBtn && chBox) {
    let loaded = false;
    chBtn.addEventListener("click", async () => {
      if (!loaded) {
        const text = await invoke("cmd_changelog");
        chBox.textContent = text || "Список изменений недоступен";
        loaded = true;
      }
      chBox.hidden = !chBox.hidden;
      chBtn.textContent = chBox.hidden ? "Показать список изменений" : "Скрыть список изменений";
    });
  }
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
    const trialLine = $("#license-trial-line");
    const trialLeft = $("#license-trial-left");
    if (trialLine && trialLeft) {
      if (st.state === "trial") {
        trialLeft.textContent = (st.trial_days_left != null ? st.trial_days_left : "—") + " из " + (st.trial_total_days || 7) + " дн.";
        trialLine.hidden = false;
      } else {
        trialLine.hidden = true;
      }
    }
    const expLine = $("#license-exp-line");
    const expEl = $("#license-expires");
    if (expLine && expEl) {
      if (st.expires_at) {
        expEl.textContent = new Date(st.expires_at * 1000).toLocaleDateString("ru-RU");
        expLine.hidden = false;
      } else {
        expLine.hidden = true;
      }
    }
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

  // --- Шрифт интерфейса ---
  const fontSeg = $$("#font-seg .seg2");
  const setFontActive = (f) => fontSeg.forEach((b) => b.classList.toggle("active", (b.dataset.font || "system") === f));
  fontSeg.forEach((btn) => btn.addEventListener("click", () => {
    const f = btn.dataset.font || "system";
    setFontActive(f);
    savePatch({ font_family: f }, "Шрифт сохранён");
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
    if (fontSeg.length) setFontActive(c.font_family || "system");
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

  // Шаблоны правил: одно нажатие — готовое правило с переименованием по дате.
  const RULE_TEMPLATES = {
    pdf: { name: "PDF: имя с датой", exts: ["pdf"] },
    screenshots: { name: "Скриншоты: имя с датой", exts: ["png", "jpg", "jpeg", "bmp", "webp"] },
    photos: { name: "Фото: имя с датой", exts: ["jpg", "jpeg", "png", "heic", "webp", "bmp"] },
    docs: { name: "Документы Office: имя с датой", exts: ["doc", "docx", "xls", "xlsx", "ppt", "pptx", "odt", "rtf"] },
  };
  const tplMsg = $("#rule-templates-msg");
  const tplWrap = $("#rule-templates");
  if (tplWrap) tplWrap.addEventListener("click", async (e) => {
    const btn = e.target.closest("[data-tpl]");
    if (!btn) return;
    const tpl = RULE_TEMPLATES[btn.dataset.tpl];
    if (!tpl) return;
    const rule = {
      id: 0,
      name: tpl.name,
      enabled: true,
      condition: { ext: tpl.exts, name_regex: null, name_starts_with: null, name_ends_with: null, size_bytes: null, modified_days: null, path_under: [] },
      action: { type: "rename", target: null, template: "{date}_{name}{ext}" },
    };
    const res = await invoke("cmd_save_rule", { rule });
    if (tplMsg) tplMsg.textContent = res && res.ok ? "Шаблон добавлен: " + tpl.name : "Не удалось добавить шаблон";
    await renderRules();
  });

  renderRules();

  // Автоприменение правил к новым файлам (настройка rules_watch_enabled).
  const watchToggle = $("#rules-watch-toggle");
  if (watchToggle) {
    watchToggle.checked = !!(window.__settings && window.__settings.rules_watch_enabled);
    watchToggle.addEventListener("change", async () => {
      const settings = Object.assign({}, window.__settings || {}, { rules_watch_enabled: watchToggle.checked });
      const res = await invoke("cmd_save_settings", { settings });
      if (res && res.ok) {
        window.__settings = settings;
        if (tplMsg) tplMsg.textContent = watchToggle.checked ? "Автоприменение правил включено" : "Автоприменение правил выключено";
      } else {
        watchToggle.checked = !watchToggle.checked;
      }
    });
  }
}

async function initJournal() {
  const list = $("#journal-list");
  const activeCb = $("#journal-active");
  const searchEl = $("#journal-search");
  const opSel = $("#journal-op");
  const statusEl = $("#journal-status");
  const exportBtn = $("#journal-export");
  const undoAllBtn = $("#undo-all-active");
  const byId = new Map();
  let allEntries = [];
  let visibleEntries = [];

  function filterEntries(entries) {
    const q = (searchEl && searchEl.value || "").trim().toLowerCase();
    const op = opSel ? opSel.value : "";
    return entries.filter((e) => {
      if (op) {
        const code = String(e.op || "").toLowerCase();
        const isRename = code.includes("rename") || code === "переименование";
        if (op === "rename" && !isRename) return false;
        if (op === "move" && isRename) return false;
      }
      if (!q) return true;
      const hay = [e.op, e.rule_name, e.source_path, e.destination_path, e.ts, e.message].join(" ").toLowerCase();
      return hay.includes(q);
    });
  }

  function csvCell(v) {
    const s = String(v == null ? "" : v);
    return '"' + s.replace(/"/g, '""') + '"';
  }

  async function render() {
    const data = await invoke("cmd_journal", { activeOnly: activeCb.checked });
    list.innerHTML = "";
    byId.clear();
    allEntries = (data && data.entries) || [];
    visibleEntries = filterEntries(allEntries);
    if (statusEl) {
      statusEl.textContent = allEntries.length
        ? "Показано " + visibleEntries.length + " из " + allEntries.length
        : "";
    }
    if (visibleEntries.length === 0) {
      list.innerHTML = '<li class="empty-hint">' + (allEntries.length ? "Ничего не найдено" : "Журнал пуст") + "</li>";
      return;
    }
    visibleEntries.forEach((entry) => {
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
  if (searchEl) searchEl.addEventListener("input", render);
  if (opSel) opSel.addEventListener("change", render);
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
  if (undoAllBtn) undoAllBtn.addEventListener("click", async () => {
    // Отменяем все активные записи текущего сеанса (в обратном порядке).
    const data = await invoke("cmd_journal", { activeOnly: true });
    const active = ((data && data.entries) || []).filter((e) => !e.undone);
    if (active.length === 0) {
      if (statusEl) statusEl.textContent = "Нет активных операций для отмены";
      return;
    }
    active.sort((a, b) => b.id - a.id);
    const res = await invoke("cmd_undo", { entries: active });
    if (statusEl && res) statusEl.textContent = "Отменено " + res.undone + " из " + res.total;
    await render();
  });
  if (exportBtn) exportBtn.addEventListener("click", () => {
    const rows = visibleEntries.length ? visibleEntries : allEntries;
    if (!rows.length) {
      if (statusEl) statusEl.textContent = "Журнал пуст — нечего экспортировать";
      return;
    }
    const head = ["id", "ts", "op", "rule_name", "source_path", "destination_path", "result", "message", "undone"];
    const lines = [head.join(",")];
    rows.forEach((e) => {
      lines.push([e.id, e.ts, e.op, e.rule_name, e.source_path, e.destination_path, e.result, e.message, e.undone ? 1 : 0].map(csvCell).join(","));
    });
    const blob = new Blob(["\uFEFF" + lines.join("\r\n")], { type: "text/csv;charset=utf-8" });
    const url = URL.createObjectURL(blob);
    const a = document.createElement("a");
    const stamp = new Date().toISOString().slice(0, 19).replace(/[:T]/g, "-");
    a.href = url;
    a.download = "deskpilot-journal-" + stamp + ".csv";
    document.body.appendChild(a);
    a.click();
    setTimeout(() => { URL.revokeObjectURL(url); a.remove(); }, 500);
    if (statusEl) statusEl.textContent = "Экспортировано записей: " + rows.length;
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

  async function loadClipMeta() {
    const folderEl = $("#clip-folder-filter");
    const tagEl = $("#clip-tag-filter");
    if (!folderEl && !tagEl) return;
    const meta = await invoke("cmd_clip_meta");
    if (!meta) return;
    const fill = (sel, list, allLabel) => {
      if (!sel) return;
      const cur = sel.value;
      sel.innerHTML = "";
      const o0 = document.createElement("option");
      o0.value = "";
      o0.textContent = allLabel;
      sel.appendChild(o0);
      (list || []).forEach((v) => {
        const o = document.createElement("option");
        o.value = v;
        o.textContent = v;
        sel.appendChild(o);
      });
      sel.value = (list || []).includes(cur) ? cur : "";
    };
    fill(folderEl, meta.folders, "Все папки");
    fill(tagEl, meta.tags, "Все теги");
  }

  async function render() {
    const my = ++seq;
    const q = search ? search.value.trim() : "";
    const folderEl = $("#clip-folder-filter");
    const tagEl = $("#clip-tag-filter");
    const fSel = folderEl ? folderEl.value : "";
    const tSel = tagEl ? tagEl.value : "";
    const items = await invoke("cmd_clip_list", { query: q || null, folder: fSel || null, tag: tSel || null });
    if (my !== seq) return;
    list.innerHTML = "";
    const arr = items || [];
    if (arr.length === 0) {
      list.innerHTML = '<li class="empty-hint">' + (q || fSel || tSel ? "Ничего не найдено" : "История буфера пуста — скопируйте что-нибудь") + "</li>";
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
          '<div class="item-sub">' + escapeHtml(metaKind) + " · " + escapeHtml(c.sub) + " · " + escapeHtml(c.ts) + (c.pinned ? " · 📌 закреплено" : "") + (c.folder ? " · 📁 " + escapeHtml(c.folder) : "") + (c.tags ? " · 🏷 " + escapeHtml(c.tags) : "") + "</div>" +
        "</span>" +
        '<span class="item-actions">' +
          '<button class="tool-btn" data-act="copy">Копировать</button>' +
          '<button class="tool-btn" data-act="paste">Вставить</button>' +
          (c.has_image && !autoThumb ? '<button class="tool-btn" data-act="preview">Показать</button>' : "") +
          (c.kind === "image" ? '<button class="tool-btn" data-act="ocr">Текст (OCR)</button>' : "") +
          '<button class="tool-btn" data-act="meta">Метки</button>' +
          '<button class="tool-btn" data-act="pin">' + (c.pinned ? "Открепить" : "Закрепить") + "</button>" +
          '<button class="tool-btn danger" data-act="del">Удалить</button>' +
        "</span>";
      li.querySelectorAll("button").forEach((btn) => btn.addEventListener("click", async (e) => {
        e.stopPropagation();
        const act = btn.dataset.act;
        if (act === "copy") { await invoke("cmd_clip_copy", { id: c.id, paste: false }); }
        else if (act === "paste") { await invoke("cmd_clip_copy", { id: c.id, paste: true }); }
        else if (act === "meta") {
          const fVal = window.prompt("Папка (пусто — без папки):", c.folder || "");
          if (fVal === null) return;
          const tVal = window.prompt("Теги через запятую:", c.tags || "");
          if (tVal === null) return;
          await invoke("cmd_clip_set_meta", { id: c.id, folder: String(fVal).slice(0, 60), tags: String(tVal) });
          await loadClipMeta();
          render();
        }
        else if (act === "pin") { await invoke("cmd_clip_pin", { id: c.id, pinned: !c.pinned }); render(); }
        else if (act === "del") { await invoke("cmd_clip_delete", { id: c.id }); loadClipMeta(); render(); }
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
  const clipFolderFilter = $("#clip-folder-filter");
  const clipTagFilter = $("#clip-tag-filter");
  if (clipFolderFilter) clipFolderFilter.addEventListener("change", render);
  if (clipTagFilter) clipTagFilter.addEventListener("change", render);
  const cleanupMsg = (text) => {
    const el = $("#clip-cleanup-msg");
    if (el) el.textContent = text || "";
  };
  const clearBtn = $("#clip-clear");
  if (clearBtn) clearBtn.addEventListener("click", async () => {
    if (!window.confirm("Очистить историю буфера? Закреплённые записи останутся.")) return;
    await invoke("cmd_clip_clear", { keepPinned: true });
    cleanupMsg("");
    await loadClipMeta();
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

  await loadClipMeta();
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

  const folderFilter = $("#macro-folder-filter");
  const tagFilter = $("#macro-tag-filter");
  const parseTags = (s) => String(s || "").split(",").map((t) => t.trim()).filter(Boolean);
  function updateMacroFilters(items) {
    const folders = [];
    const tags = [];
    (items || []).forEach((m) => {
      const f = String(m.folder || "").trim();
      if (f && !folders.some((x) => x.toLowerCase() === f.toLowerCase())) folders.push(f);
      parseTags(m.tags).forEach((t) => { if (!tags.some((x) => x.toLowerCase() === t.toLowerCase())) tags.push(t); });
    });
    folders.sort((a, b) => a.localeCompare(b, "ru"));
    tags.sort((a, b) => a.localeCompare(b, "ru"));
    const fill = (sel, list, label) => {
      if (!sel) return;
      const cur = sel.value;
      sel.innerHTML = "";
      const o0 = document.createElement("option");
      o0.value = "";
      o0.textContent = label;
      sel.appendChild(o0);
      list.forEach((v) => {
        const o = document.createElement("option");
        o.value = v;
        o.textContent = v;
        sel.appendChild(o);
      });
      sel.value = list.includes(cur) ? cur : "";
    };
    fill(folderFilter, folders, "Все папки");
    fill(tagFilter, tags, "Все теги");
  }

  const renderList = (items) => {
    all = items || [];
    updateMacroFilters(all);
    const fWant = folderFilter ? folderFilter.value.toLowerCase() : "";
    const tWant = tagFilter ? tagFilter.value.toLowerCase() : "";
    const shown = all.filter((m) => {
      if (fWant && String(m.folder || "").trim().toLowerCase() !== fWant) return false;
      if (tWant && !parseTags(m.tags).some((t) => t.toLowerCase() === tWant)) return false;
      return true;
    });
    list.innerHTML = "";
    if (!shown.length) {
      list.innerHTML = '<li class="empty-hint">' + (all.length ? "По выбранной папке или тегу макросов нет." : "Макросов нет. Нажмите «Начать запись» или импортируйте JSON.") + "</li>";
      return;
    }
    shown.forEach((m) => {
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
  if (folderFilter) folderFilter.addEventListener("change", () => renderList(all));
  if (tagFilter) tagFilter.addEventListener("change", () => renderList(all));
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
    { name: "Свернуть все окна", cat: "system", events: [{ type: "hotkey", keys: "Super+D", delay_ms: 0 }] },
    { name: "Переключить окно (Alt+Tab)", cat: "system", events: [{ type: "hotkey", keys: "Alt+Tab", delay_ms: 0 }] },
    { name: "Заблокировать экран (Win+L)", cat: "system", events: [{ type: "hotkey", keys: "Super+L", delay_ms: 0 }] },
    { name: "Сохранить документ (Ctrl+S)", cat: "work", events: [{ type: "hotkey", keys: "Ctrl+S", delay_ms: 0 }] },
    { name: "Печать документа (Ctrl+P)", cat: "work", events: [{ type: "hotkey", keys: "Ctrl+P", delay_ms: 0 }] },
    { name: "Диспетчер задач", cat: "system", events: [{ type: "hotkey", keys: "Ctrl+Shift+Esc", delay_ms: 0 }] },
    { name: "Открыть Блокнот и напечатать", cat: "programs", events: [{ type: "launch", path: "notepad.exe", delay_ms: 0 }, { type: "wait", ms: 1500, delay_ms: 0 }, { type: "text", text: "DeskPilot", delay_ms: 0 }] },
    { name: "Открыть Калькулятор", cat: "programs", events: [{ type: "launch", path: "calc.exe", delay_ms: 0 }, { type: "wait", ms: 1200, delay_ms: 0 }] },
    { name: "Открыть Загрузки", cat: "programs", events: [{ type: "launch", path: "%USERPROFILE%\\Downloads", delay_ms: 0 }, { type: "wait", ms: 1200, delay_ms: 0 }] },
    { name: "Открыть сайт погоды", cat: "web", events: [{ type: "open_url", url: "https://yandex.ru/pogoda", delay_ms: 0 }, { type: "wait", ms: 3000, delay_ms: 0 }] },
    { name: "Пауза 5 минут", cat: "work", events: [{ type: "wait", ms: 300000, delay_ms: 0 }] },
    { name: "Рабочий режим: Блокнот + Калькулятор", cat: "work", events: [
      { type: "launch", path: "notepad.exe", delay_ms: 0 },
      { type: "launch", path: "calc.exe", delay_ms: 1000 },
      { type: "wait", ms: 1500, delay_ms: 0 },
      { type: "window_layout", title: "Блокнот", x: 0, y: 0, width: 960, height: 1040, delay_ms: 200 },
      { type: "window_layout", title: "Калькулятор", x: 960, y: 0, width: 960, height: 1040, delay_ms: 200 }
    ] },
    { name: "Открыть отчёт по ссылке", cat: "web", events: [{ type: "open_url", url: "https://", delay_ms: 0 }, { type: "wait", ms: 3000, delay_ms: 0 }] }
  ];
  const LIB_CATS = { system: "Система и окна", programs: "Программы и файлы", web: "Интернет", work: "Работа", custom: "Мои шаблоны" };
  const USER_LIB_KEY = "dp_macro_library_v1";
  function loadUserLibrary() {
    try {
      const raw = localStorage.getItem(USER_LIB_KEY);
      const arr = raw ? JSON.parse(raw) : [];
      return Array.isArray(arr) ? arr.filter((x) => x && typeof x.name === "string" && Array.isArray(x.events)) : [];
    } catch (_) { return []; }
  }
  function saveUserLibrary(arr) {
    try { localStorage.setItem(USER_LIB_KEY, JSON.stringify(arr)); } catch (_) {}
  }
  let libView = [];
  function renderLibrary() {
    const ul = $("#macro-library-list"); if (!ul) return;
    const catSel = $("#macro-library-cat");
    const cat = catSel ? catSel.value : "";
    const user = loadUserLibrary();
    const items = [];
    MACRO_LIBRARY.forEach((item) => { if (!cat || item.cat === cat) items.push({ name: item.name, events: item.events, cat: item.cat, custom: -1 }); });
    user.forEach((item, idx) => {
      const c = item.cat || "custom";
      if (!cat || cat === "custom" || c === cat) items.push({ name: item.name, events: item.events, cat: c, custom: idx });
    });
    libView = items;
    ul.innerHTML = "";
    if (!items.length) {
      ul.innerHTML = '<li class="empty-hint">В этой категории шаблонов пока нет.</li>';
      return;
    }
    items.forEach((item, i) => {
      const li = document.createElement("li");
      const catLabel = LIB_CATS[item.cat] || "Шаблон";
      li.innerHTML = '<span class="item-main"><strong>' + escapeHtml(item.name) + (item.custom >= 0 ? ' <span class="badge on">мой</span>' : '') + '</strong>' +
        '<div class="item-sub">' + escapeHtml(catLabel) + ' · Шагов: ' + item.events.length + '</div></span>' +
        '<span class="item-actions"><button class="tool-btn" data-lib-import="' + i + '">Импортировать</button>' +
        (item.custom >= 0 ? '<button class="tool-btn danger" data-lib-remove="' + item.custom + '">Убрать</button>' : '') + '</span>';
      ul.appendChild(li);
    });
  }
  $("#macro-open-library")?.addEventListener("click", () => {
    const box = $("#macro-library"); if (!box) return;
    box.hidden = !box.hidden;
    if (!box.hidden) renderLibrary();
  });
  $("#macro-library-cat")?.addEventListener("change", renderLibrary);
  $("#macro-save-library")?.addEventListener("click", () => {
    if (!detail || !Array.isArray(detail.events) || !detail.events.length) {
      msg("Сначала откройте макрос кнопкой «Шаги» — в библиотеку сохранятся его шаги.");
      return;
    }
    const name = window.prompt("Название шаблона в библиотеке:", detail.name || "Мой шаблон");
    if (name === null) return;
    const clean = String(name).trim().slice(0, 60) || "Мой шаблон";
    const user = loadUserLibrary();
    user.push({ name: clean, cat: "custom", events: JSON.parse(JSON.stringify(detail.events)) });
    saveUserLibrary(user.slice(-50));
    msg("Шаблон «" + clean + "» сохранён в библиотеку (категория «Мои шаблоны»).");
    const box = $("#macro-library"); if (box && !box.hidden) renderLibrary();
  });
  $("#macro-library-list")?.addEventListener("click", async (e) => {
    const rem = e.target.closest("button[data-lib-remove]");
    if (rem) {
      const idx = Number(rem.dataset.libRemove);
      const user = loadUserLibrary();
      if (idx >= 0 && idx < user.length) {
        user.splice(idx, 1);
        saveUserLibrary(user);
        renderLibrary();
      }
      return;
    }
    const btn = e.target.closest("button[data-lib-import]"); if (!btn) return;
    const item = libView[Number(btn.dataset.libImport)]; if (!item) return;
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

  // --- Здоровье ПК: процессор, память, диск, аптайм, батарея ---
  const healthGrid = $("#health-grid");
  const healthChip = $("#health-chip");
  const healthSummary = $("#health-summary");
  const fmtUptime = (sec) => {
    const s = Math.max(0, parseInt(sec, 10) || 0);
    const d = Math.floor(s / 86400), h = Math.floor((s % 86400) / 3600), m = Math.floor((s % 3600) / 60);
    return (d ? d + " д " : "") + (h ? h + " ч " : "") + m + " мин";
  };
  const healthTile = (label, value, sub) =>
    '<div class="health-tile"><div class="health-tile-label">' + escapeHtml(label) + '</div>' +
    '<div class="health-tile-value">' + escapeHtml(value) + '</div>' +
    '<div class="health-tile-sub">' + escapeHtml(sub || "") + '</div></div>';
  async function refreshHealth() {
    if (!healthGrid) return;
    try {
      const h = await invoke("cmd_health_dashboard");
      if (!h) return;
      const cpu = Number(h.cpu_percent) || 0;
      const ramPct = parseInt(h.ram_percent, 10) || 0;
      const diskPct = parseInt(h.disk_percent, 10) || 0;
      const hasBat = h.battery_percent !== null && h.battery_percent !== undefined;
      const batText = hasBat ? (parseInt(h.battery_percent, 10) + "%") : "Нет батареи";
      const batSub = hasBat ? (h.battery_charging ? "заряжается" : "от батареи") : "системная батарея не найдена";
      healthGrid.innerHTML =
        healthTile("Процессор", cpu.toFixed(0) + "%", "текущая загрузка") +
        healthTile("Память", ramPct + "%", (h.ram_used_mb || 0) + " из " + (h.ram_total_mb || 0) + " МБ") +
        healthTile("Диск C:", diskPct + "%", "свободно " + (h.disk_free_gb || 0) + " из " + (h.disk_total_gb || 0) + " ГБ") +
        healthTile("Аптайм", fmtUptime(h.uptime_secs), "с последней загрузки") +
        healthTile("Батарея", batText, batSub);
      const score = Number(h.score) || 0;
      if (healthChip) {
        healthChip.textContent = (h.score != null ? score + "/100 · " : "") + (h.verdict || "");
        healthChip.className = "chip " + (score >= 70 ? "chip-green" : score >= 50 ? "chip-teal" : "chip-red");
      }
      if (healthSummary) {
        healthSummary.textContent = "Оценка " + (h.score != null ? score : "—") + " из 100 — " + (h.verdict || "—") +
          ". Процессор " + cpu.toFixed(0) + "%, память " + ramPct + "%, диск C: занято " + diskPct + "%.";
      }
      const st = $("#health-status");
      if (st) st.textContent = "Обновлено в " + new Date().toLocaleTimeString("ru-RU");
    } catch (e) {
      const st = $("#health-status");
      if (st) st.textContent = "Не удалось получить показатели";
    }
  }
  const healthRefresh = $("#health-refresh");
  if (healthRefresh) healthRefresh.addEventListener("click", refreshHealth);
  refreshHealth();
  setInterval(() => {
    const v = document.getElementById("view-system");
    if (v && v.classList.contains("active") && !document.hidden) refreshHealth();
  }, 5000);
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
      const kind = p.trigger_kind || "time";
      let sub;
      if (kind === "idle") sub = "при простое " + (p.trigger_value || 0) + " мин · ожидание";
      else if (kind === "battery_low") sub = "при заряде батареи ниже " + (p.trigger_value || 0) + "% · ожидание";
      else sub = fmtPowerAt(p.run_at) + (p.repeat_daily ? " · ежедневно" : "") + " · осталось " + fmtPowerRemain(Math.ceil(p.run_at - now));
      li.innerHTML = '<span class="item-main"><strong>' + escapeHtml(powerLabels[p.action] || p.action) + '</strong>' +
        '<div class="item-sub">' + escapeHtml(sub) + '</div></span>' +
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
  function syncPowerTrigger() {
    const trig = $("#power-trigger") ? $("#power-trigger").value : "time";
    const tg = $("#power-time-group"), iw = $("#power-idle-wrap"), bw = $("#power-battery-wrap");
    if (tg) tg.hidden = trig !== "time";
    if (iw) iw.hidden = trig !== "idle";
    if (bw) bw.hidden = trig !== "battery_low";
    syncPowerMode();
  }
  $("#power-mode")?.addEventListener("change", syncPowerMode);
  $("#power-trigger")?.addEventListener("change", syncPowerTrigger);
  syncPowerTrigger();
  $("#power-add")?.addEventListener("click", async () => {
    const action = $("#power-action").value;
    const triggerKind = $("#power-trigger") ? $("#power-trigger").value : "time";
    let runAt = 0, daily = false, triggerValue = 0, conditionText;
    if (triggerKind === "time") {
      const mode = $("#power-mode").value;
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
      conditionText = fmtPowerAt(runAt) + (daily ? " (ежедневно)" : "");
    } else if (triggerKind === "idle") {
      triggerValue = Math.max(1, Math.min(1440, parseInt(($("#power-idle-minutes") || {}).value || "15", 10) || 15));
      if ($("#power-idle-minutes")) $("#power-idle-minutes").value = triggerValue;
      conditionText = "при простое " + triggerValue + " мин";
    } else {
      triggerValue = Math.max(5, Math.min(50, parseInt(($("#power-battery-pct") || {}).value || "20", 10) || 20));
      if ($("#power-battery-pct")) $("#power-battery-pct").value = triggerValue;
      conditionText = "при заряде батареи ниже " + triggerValue + "%";
    }
    const label = powerLabels[action] || action;
    if (!window.confirm("Запланировать: " + label + " — " + conditionText + "?")) return;
    const items = await invoke("cmd_power_add", { action, runAt, daily, triggerKind, triggerValue });
    if (Array.isArray(items)) { powerItems = items; renderPowerList(); powerStatus("Добавлено: " + label + " — " + conditionText); }
    else powerStatus("Не удалось добавить условие.");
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
  setInterval(() => {
    const v = document.getElementById("view-schedule");
    if (!document.hidden && v && v.classList.contains("active")) renderPowerList();
  }, 1000);
  setInterval(() => {
    const v = document.getElementById("view-schedule");
    if (!document.hidden && v && v.classList.contains("active")) refreshPowerList();
  }, 5000);
}

// ======== Горячие клавиши: индивидуальные сочетания ========
const HOTKEY_FIELDS = [
  ["palette", "hotkey", "Ctrl+Space", "Палитра поиска"],
  ["clipboard", "hotkey_clipboard", "Ctrl+Shift+V", "История буфера"],
  ["passwords", "hotkey_passwords", "Ctrl+Shift+P", "Быстрая вставка пароля"],
  ["minipanel", "hotkey_minipanel", "Ctrl+Shift+Space", "Мини-панель"],
  ["topmost", "hotkey_topmost", "Ctrl+Shift+T", "Закрепить окно поверх"],
  ["screenshot", "hotkey_screenshot", "Ctrl+Shift+S", "Скриншот + OCR"],
  ["quicktools", "hotkey_quick_tools", "Ctrl+Alt+Space", "Быстрые инструменты"],
  ["voice", "hotkey_voice", "Ctrl+Alt+V", "Голосовой режим"],
  ["shazam", "hotkey_shazam", "Ctrl+Alt+M", "Шазам"],
  ["voicefx", "hotkey_voicefx", "Ctrl+Alt+G", "Изменить голос"],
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

  // --- Генератор паролей (локально, без сохранения) ---
  const genOut = $("#pm-gen-out");
  const genLen = $("#pm-gen-len");
  if (genOut && genLen) {
    const LOWER = "abcdefghijklmnopqrstuvwxyz";
    const UPPER = "ABCDEFGHIJKLMNOPQRSTUVWXYZ";
    const DIGITS = "0123456789";
    const SYMBOLS = "!@#$%^&*()-_=+[]{};:,.?";
    const AMBIGUOUS = /[0O1lI|`'"~]/;
    const lenVal = $("#pm-gen-len-val");

    function genRandomInt(max) {
      const arr = new Uint32Array(1);
      const limit = Math.floor(0xFFFFFFFF / max) * max;
      let v = 0;
      do { crypto.getRandomValues(arr); v = arr[0]; } while (v >= limit);
      return v % max;
    }

    function generatePassword() {
      const len = Math.max(8, Math.min(64, parseInt(genLen.value, 10) || 20));
      const pools = [LOWER];
      if ($("#pm-gen-upper") && $("#pm-gen-upper").checked) pools.push(UPPER);
      if ($("#pm-gen-digits") && $("#pm-gen-digits").checked) pools.push(DIGITS);
      if ($("#pm-gen-symbols") && $("#pm-gen-symbols").checked) pools.push(SYMBOLS);
      const clean = (s) => (($("#pm-gen-ambig") && $("#pm-gen-ambig").checked) ? [...s].filter((c) => !AMBIGUOUS.test(c)).join("") : s);
      const cleanPools = pools.map(clean).filter(Boolean);
      const chars = cleanPools.join("");
      if (!chars) return "";
      const out = [];
      // По одному символу из каждого выбранного набора — чтобы все категории были в пароле.
      cleanPools.forEach((p) => out.push(p[genRandomInt(p.length)]));
      for (let i = out.length; i < len; i++) out.push(chars[genRandomInt(chars.length)]);
      // Перемешиваем Фишером–Йетсом.
      for (let i = out.length - 1; i > 0; i--) {
        const j = genRandomInt(i + 1);
        [out[i], out[j]] = [out[j], out[i]];
      }
      return out.join("");
    }

    function strengthOf(pwd) {
      if (!pwd) return { pct: 0, label: "—" };
      const pool = (/[a-z]/.test(pwd) ? 26 : 0) + (/[A-Z]/.test(pwd) ? 26 : 0) + (/\d/.test(pwd) ? 10 : 0) + (/[^A-Za-z0-9]/.test(pwd) ? 28 : 0);
      const bits = pwd.length * Math.log2(Math.max(2, pool));
      const pct = Math.max(4, Math.min(100, Math.round((bits / 128) * 100)));
      const label = bits < 40 ? "слабый" : bits < 60 ? "средний" : bits < 90 ? "надёжный" : "очень надёжный";
      return { pct, label };
    }

    function renderGenerator() {
      const pwd = generatePassword();
      genOut.value = pwd;
      const st = strengthOf(pwd);
      const meter = $("#pm-gen-meter");
      if (meter) {
        meter.style.width = st.pct + "%";
        meter.style.background = st.pct < 40 ? "#f87171" : st.pct < 65 ? "#fbbf24" : "#34d399";
      }
      const lbl = $("#pm-gen-strength");
      if (lbl) lbl.textContent = st.label;
    }

    if (lenVal) lenVal.textContent = genLen.value;
    genLen.addEventListener("input", () => {
      if (lenVal) lenVal.textContent = genLen.value;
      renderGenerator();
    });
    ["#pm-gen-upper", "#pm-gen-digits", "#pm-gen-symbols", "#pm-gen-ambig"].forEach((sel) => {
      const cb = $(sel);
      if (cb) cb.addEventListener("change", renderGenerator);
    });
    const genBtn = $("#pm-gen-btn");
    if (genBtn) genBtn.addEventListener("click", renderGenerator);
    const genCopy = $("#pm-gen-copy");
    if (genCopy) genCopy.addEventListener("click", async () => {
      if (!genOut.value) renderGenerator();
      try {
        await navigator.clipboard.writeText(genOut.value);
        pmFormMsg("Пароль из генератора скопирован в буфер.");
      } catch (_) {
        genOut.select();
        document.execCommand("copy");
        pmFormMsg("Пароль из генератора скопирован в буфер.");
      }
    });
    const genUse = $("#pm-gen-use");
    if (genUse) genUse.addEventListener("click", () => {
      if (!genOut.value) renderGenerator();
      const pwdEl = $("#pm-password");
      if (pwdEl) {
        pwdEl.value = genOut.value;
        pwdEl.focus();
        pmFormMsg("Пароль из генератора подставлен в форму.");
      }
    });
    renderGenerator();
  }

  // --- Очистка буфера после копирования пароля (pm_clip_clear_secs) ---
  const clipSeg = $("#pm-clip-clear-seg");
  if (clipSeg) {
    const btns = $$("#pm-clip-clear-seg .seg2");
    const c0 = await invoke("cmd_get_settings");
    const savedSecs = parseInt(((c0 && c0.settings) || {}).pm_clip_clear_secs, 10);
    const syncSecs = (v) => btns.forEach((b) => b.classList.toggle("active", parseInt(b.dataset.secs, 10) === v));
    syncSecs(Number.isFinite(savedSecs) ? savedSecs : 30);
    btns.forEach((b) => b.addEventListener("click", async () => {
      const secs = parseInt(b.dataset.secs, 10) || 0;
      const c = await invoke("cmd_get_settings");
      if (!c || !c.settings) return;
      const settings = Object.assign({}, c.settings, { pm_clip_clear_secs: secs });
      const res = await invoke("cmd_save_settings", { settings });
      if (res && res.ok) {
        window.__settings = settings;
        syncSecs(secs);
        pmFormMsg(secs > 0 ? "Буфер будет очищаться через " + secs + " с" : "Очистка буфера отключена");
      }
    }));
  }

  // --- Журнал безопасности ---
  const secList = $("#seclog-list");
  if (secList) {
    const secStatus = $("#seclog-status");
    const kindLabel = { passwords: "Пароли", safe: "Сейф", clipboard: "Буфер", quarantine: "Карантин" };
    async function renderSecLog() {
      const entries = await invoke("cmd_seclog_list", { limit: 100 });
      secList.innerHTML = "";
      const rows = Array.isArray(entries) ? entries : [];
      if (secStatus) secStatus.textContent = rows.length ? "Записей: " + rows.length : "";
      if (!rows.length) {
        secList.innerHTML = '<li class="empty-hint">Событий пока нет</li>';
        return;
      }
      rows.forEach((e) => {
        const li = document.createElement("li");
        li.innerHTML =
          '<span class="item-main">' +
            "<strong>" + escapeHtml(kindLabel[e.kind] || e.kind || "Событие") + "</strong>" +
            '<div class="item-sub">' + escapeHtml(e.text || "") + "</div>" +
            '<div class="item-sub">' + escapeHtml(new Date((e.ts || 0) * 1000).toLocaleString("ru-RU")) + "</div>" +
          "</span>";
        secList.appendChild(li);
      });
    }
    const secRefresh = $("#seclog-refresh");
    if (secRefresh) secRefresh.addEventListener("click", renderSecLog);
    const secClear = $("#seclog-clear");
    if (secClear) secClear.addEventListener("click", async () => {
      const ok = await invoke("cmd_seclog_clear");
      if (secStatus) secStatus.textContent = ok === false ? "Не удалось очистить журнал" : "Журнал очищен";
      renderSecLog();
    });
    renderSecLog();
  }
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

  // --- Исключения: не предлагать проверку для указанных расширений ---
  const excludeInput = $("#vt-exclude-exts");
  if (excludeInput) {
    excludeInput.value = Array.isArray(s0.vt_exclude_exts) ? s0.vt_exclude_exts.join(", ") : "";
  }
  const saveExcludeBtn = $("#vt-save-exclude");
  if (saveExcludeBtn) saveExcludeBtn.addEventListener("click", () => {
    const raw = (excludeInput && excludeInput.value) || "";
    const exts = raw.split(/[,\s;]+/).map((x) => x.trim().toLowerCase()).filter(Boolean);
    const norm = [...new Set(exts.map((e) => (e.startsWith(".") ? e : "." + e)))];
    if (excludeInput) excludeInput.value = norm.join(", ");
    saveVt({ vt_exclude_exts: norm }, norm.length ? "Исключения сохранены" : "Исключения очищены");
  });

  // --- Карантин загрузок ---
  const qList = $("#quarantine-list");
  const qStatus = $("#quarantine-status");
  async function renderQuarantine() {
    if (!qList) return;
    const items = await invoke("cmd_security_quarantine_list");
    qList.innerHTML = "";
    const list = Array.isArray(items) ? items : [];
    if (qStatus) qStatus.textContent = list.length ? "Файлов в карантине: " + list.length : "";
    if (!list.length) {
      qList.innerHTML = '<li class="empty-hint">Карантин пуст</li>';
      return;
    }
    list.forEach((it) => {
      const li = document.createElement("li");
      const mb = ((it.size || 0) / 1048576).toFixed(2);
      li.innerHTML =
        '<span class="item-main"><strong>' + escapeHtml(it.name) + "</strong>" +
        '<div class="item-sub">' + escapeHtml(it.original_path) + "</div>" +
        '<div class="item-sub">' + mb + " МБ · " + new Date((it.added_at || 0) * 1000).toLocaleString("ru-RU") + "</div></span>" +
        '<span class="item-actions">' +
          '<button class="tool-btn" data-act="restore" data-id="' + escapeHtml(it.id) + '">Вернуть</button>' +
          '<button class="tool-btn danger" data-act="del" data-id="' + escapeHtml(it.id) + '">Удалить</button>' +
        "</span>";
      li.querySelector('[data-act="restore"]').addEventListener("click", async () => {
        const res = await invoke("cmd_security_quarantine_restore", { id: it.id });
        if (qStatus) qStatus.textContent = res ? "Возвращено: " + res : "Не удалось вернуть файл";
        renderQuarantine();
      });
      li.querySelector('[data-act="del"]').addEventListener("click", async () => {
        const res = await invoke("cmd_security_quarantine_delete", { id: it.id });
        if (qStatus) qStatus.textContent = res === false ? "Не удалось удалить файл" : "Файл удалён из карантина";
        renderQuarantine();
      });
      qList.appendChild(li);
    });
  }
  const qRefresh = $("#quarantine-refresh");
  if (qRefresh) qRefresh.addEventListener("click", renderQuarantine);
  renderQuarantine();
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
  const qBtn = $("#downloadcheck-quarantine");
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
    if (qBtn) {
      qBtn.disabled = !!busy;
      qBtn.hidden = false;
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

  if (qBtn) qBtn.addEventListener("click", async () => {
    if (!pending || !core || busy) return;
    busy = true;
    qBtn.disabled = true;
    if (checkBtn) checkBtn.disabled = true;
    if (skipBtn) skipBtn.disabled = true;
    if (statusEl) statusEl.textContent = "Перемещаю файл в карантин…";
    try {
      await core.invoke("cmd_security_quarantine_file", { path: pending.path });
      try { await core.invoke("cmd_security_dismiss_download"); } catch (_) {}
      if (overlay) overlay.hidden = true;
    } catch (e) {
      if (statusEl) statusEl.textContent = "Не удалось поместить в карантин: " + String(e);
      busy = false;
      if (qBtn) qBtn.disabled = false;
      if (checkBtn) checkBtn.disabled = false;
      if (skipBtn) skipBtn.disabled = false;
    }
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

// ======== Батареи (BatteryHub) ========
function batteryIconSvg(kind) {
  switch (kind) {
    case "mouse": return '<svg viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="1.9" stroke-linecap="round" stroke-linejoin="round"><rect x="6" y="3" width="12" height="18" rx="6"/><path d="M12 3v7"/></svg>';
    case "headphones": return '<svg viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="1.9" stroke-linecap="round" stroke-linejoin="round"><path d="M4 14v-2a8 8 0 0 1 16 0v2"/><rect x="3" y="13" width="4" height="7" rx="2"/><rect x="17" y="13" width="4" height="7" rx="2"/></svg>';
    case "keyboard": return '<svg viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="1.9" stroke-linecap="round" stroke-linejoin="round"><rect x="2.5" y="6" width="19" height="12" rx="3"/><path d="M6 10h.01M9.5 10h.01M13 10h.01M16.5 10h.01M8 14h8"/></svg>';
    case "gamepad": return '<svg viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="1.9" stroke-linecap="round" stroke-linejoin="round"><path d="M7 8h10a5 5 0 0 1 4.6 7l-.7 1.8a2.6 2.6 0 0 1-4.5.6L15 16H9l-1.4 1.4a2.6 2.6 0 0 1-4.5-.6L2.4 15A5 5 0 0 1 7 8Z"/><path d="M7.5 12.5v3M6 14h3M16 12.5h.01M18 14.5h.01"/></svg>';
    case "system": return '<svg viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="1.9" stroke-linecap="round" stroke-linejoin="round"><rect x="5" y="3" width="14" height="18" rx="3"/><rect x="8" y="6" width="8" height="7" rx="1.5"/><path d="M10 19h4"/></svg>';
    default: return '<svg viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="1.9" stroke-linecap="round" stroke-linejoin="round"><rect x="2.5" y="7" width="16" height="10" rx="2.5"/><path d="M21 10v4"/><path d="M5.5 12h6"/></svg>';
  }
}
function batteryKindLabel(kind) {
  return ({ mouse: "Мышь", headphones: "Наушники", keyboard: "Клавиатура", gamepad: "Геймпад", system: "Системная батарея", other: "Устройство" })[kind] || "Устройство";
}
function batterySourceLabel(source) {
  switch (source) {
    case "ble": return "Bluetooth LE";
    case "hidpp": return "USB-донгл · Logitech HID++";
    case "g435": return "USB-донгл · LIGHTSPEED";
    case "system": return "Системная";
    default: return "";
  }
}
function batteryChipHtml(d, threshold) {
  const lvl = typeof d.level === "number" ? d.level : null;
  const low = lvl !== null && lvl <= threshold && d.charging !== true;
  const charging = d.charging === true ? " charging" : "";
  return '<span class="battery-chip' + (low ? " low" : "") + charging + '" title="' + escapeHtml(d.name) + '">' + batteryIconSvg(d.kind) + (lvl !== null ? '<span>' + lvl + "%</span>" : "") + "</span>";
}
function renderBatterySnapshot(snap) {
  if (!snap) return;
  window.__batterySnap = snap;
  const threshold = typeof snap.threshold === "number" ? snap.threshold : 20;
  const devices = Array.isArray(snap.devices) ? snap.devices : [];
  const bar = document.getElementById("batterybar-items");
  if (bar) {
    bar.innerHTML = devices.length
      ? devices.map((d) => batteryChipHtml(d, threshold)).join("")
      : '<span class="batterybar-empty">' + (snap.updated_at ? "Устройства не найдены" : "Сканируем…") + "</span>";
  }
  const mini = document.getElementById("mini-battery");
  if (mini) {
    if (devices.length) {
      mini.innerHTML = devices.map((d) => batteryChipHtml(d, threshold)).join("");
      mini.hidden = false;
    } else {
      mini.innerHTML = "";
      mini.hidden = true;
    }
  }
  const list = document.getElementById("battery-settings-list");
  if (list) {
    if (!devices.length) {
      list.innerHTML = '<p class="caption">' + (snap.updated_at ? "Устройства с зарядом не найдены. Подключите Bluetooth-устройство и нажмите «Обновить сейчас»." : "Сканируем устройства…") + "</p>";
    } else {
      list.innerHTML = devices.map((d) => {
        const lvl = typeof d.level === "number" ? d.level : null;
        const low = lvl !== null && lvl <= threshold && d.charging !== true;
        return '<div class="battery-row' + (low ? " low" : "") + '">' +
          '<span class="battery-ico">' + batteryIconSvg(d.kind) + "</span>" +
          '<div class="battery-meta"><div class="battery-name">' + escapeHtml(d.name) + "</div>" +
          '<div class="battery-kind">' + escapeHtml(batteryKindLabel(d.kind)) + (batterySourceLabel(d.source) ? " · " + escapeHtml(batterySourceLabel(d.source)) : "") + (d.charging === true ? " · заряжается" : "") + "</div>" +
          (lvl !== null ? '<div class="battery-bar"><div class="battery-fill" style="width:' + Math.max(0, Math.min(100, lvl)) + '%"></div></div>' : "") +
          "</div>" +
          '<div class="battery-pct">' + (lvl !== null ? lvl + "%" : "—") + "</div></div>";
      }).join("");
    }
  }
  const status = document.getElementById("battery-status");
  if (status && snap.updated_at) {
    const t = new Date(snap.updated_at * 1000);
    status.textContent = "Обновлено в " + t.toLocaleTimeString("ru-RU", { hour: "2-digit", minute: "2-digit" });
  }
}
function initBatteryUi() {
  const byId = (id) => document.getElementById(id);
  const thrSeg = $$("#battery-threshold-seg .seg2");
  const critSeg = $$("#battery-critical-seg .seg2");
  const pollSeg = $$("#battery-poll-seg .seg2");
  const widthSeg = $$("#battery-width-seg .seg2");
  const heightSeg = $$("#battery-height-seg .seg2");
  function syncBatteryControls() {
    const s = window.__settings || {};
    const mon = byId("battery-monitor-toggle");
    if (mon) mon.checked = s.battery_monitor_enabled !== false;
    const barT = byId("battery-bar-toggle");
    if (barT) barT.checked = s.battery_bar_enabled !== false;
    const barDesktop = byId("battery-desktop-only-toggle");
    if (barDesktop) barDesktop.checked = s.battery_bar_desktop_only !== false;
    const thr = parseInt(s.battery_low_threshold, 10) || 20;
    thrSeg.forEach((b) => b.classList.toggle("active", parseInt(b.dataset.threshold, 10) === thr));
    const crit = parseInt(s.battery_critical_threshold, 10) || 10;
    critSeg.forEach((b) => b.classList.toggle("active", parseInt(b.dataset.critical, 10) === crit));
    const poll = parseInt(s.battery_poll_secs, 10) || 60;
    pollSeg.forEach((b) => b.classList.toggle("active", parseInt(b.dataset.poll, 10) === poll));
    const w = parseInt(s.battery_bar_width, 10) || 320;
    widthSeg.forEach((b) => b.classList.toggle("active", parseInt(b.dataset.w, 10) === w));
    const h = parseInt(s.battery_bar_height, 10) || 54;
    heightSeg.forEach((b) => b.classList.toggle("active", parseInt(b.dataset.h, 10) === h));
    const posSel = byId("battery-bar-pos");
    if (posSel) {
      const pos = ["corner", "bottom", "top", "left", "right", "custom"].includes(s.battery_bar_position) ? s.battery_bar_position : "corner";
      posSel.value = pos;
    }
    const colT = byId("battery-bar-collapse");
    if (colT) colT.checked = !!s.battery_bar_collapse;
    const bOp = byId("battery-bar-opacity"), bOpVal = byId("battery-bar-opacity-val");
    if (bOp) {
      const v = Math.max(1, Math.min(100, parseInt(s.battery_bar_opacity, 10) || 94));
      bOp.value = v;
      if (bOpVal) bOpVal.textContent = v + "%";
    }
  }
  window.__syncBatteryControls = syncBatteryControls;
  syncBatteryControls();
  async function saveBattery(patch, msg) {
    const settings = Object.assign({}, window.__settings || {}, patch);
    const res = await invoke("cmd_save_settings", { settings });
    if (res && res.ok) {
      window.__settings = settings;
      syncBatteryControls();
      const st = byId("battery-status");
      if (st && msg) st.textContent = msg;
    }
  }
  const mon = byId("battery-monitor-toggle");
  if (mon) mon.addEventListener("change", () => saveBattery({ battery_monitor_enabled: mon.checked }, mon.checked ? "Мониторинг включён" : "Мониторинг выключен"));
  const barT = byId("battery-bar-toggle");
  if (barT) barT.addEventListener("change", () => saveBattery({ battery_bar_enabled: barT.checked }, barT.checked ? "Панель заряда показана" : "Панель заряда скрыта"));
  const barDesktopToggle = byId("battery-desktop-only-toggle");
  if (barDesktopToggle) barDesktopToggle.addEventListener("change", () => saveBattery({ battery_bar_desktop_only: barDesktopToggle.checked }, barDesktopToggle.checked ? "Панель заряда только на рабочем столе" : "Панель заряда поверх окон"));
  thrSeg.forEach((b) => b.addEventListener("click", () => saveBattery({ battery_low_threshold: parseInt(b.dataset.threshold, 10) || 20 }, "Порог сохранён")));
  critSeg.forEach((b) => b.addEventListener("click", () => saveBattery({ battery_critical_threshold: parseInt(b.dataset.critical, 10) || 10 }, "Критический порог сохранён")));
  pollSeg.forEach((b) => b.addEventListener("click", () => saveBattery({ battery_poll_secs: parseInt(b.dataset.poll, 10) || 60 }, "Интервал сохранён")));
  widthSeg.forEach((b) => b.addEventListener("click", () => saveBattery({ battery_bar_width: parseInt(b.dataset.w, 10) || 320 }, "Ширина панели сохранена")));
  heightSeg.forEach((b) => b.addEventListener("click", () => saveBattery({ battery_bar_height: parseInt(b.dataset.h, 10) || 54 }, "Высота панели сохранена")));
  const barPosSel = byId("battery-bar-pos");
  if (barPosSel) barPosSel.addEventListener("change", () => {
    saveBattery({ battery_bar_position: barPosSel.value, battery_bar_x: -1, battery_bar_y: -1 }, "Позиция панели заряда сохранена");
  });
  const barColT = byId("battery-bar-collapse");
  if (barColT) barColT.addEventListener("change", () => saveBattery({ battery_bar_collapse: barColT.checked }, barColT.checked ? "Панель заряда будет сворачиваться" : "Панель заряда всегда развёрнута"));
  const barOp = byId("battery-bar-opacity");
  if (barOp) {
    barOp.addEventListener("input", () => { const v = byId("battery-bar-opacity-val"); if (v) v.textContent = barOp.value + "%"; });
    barOp.addEventListener("change", () => saveBattery({ battery_bar_opacity: Math.max(1, Math.min(100, parseInt(barOp.value, 10) || 94)) }, "Прозрачность панели заряда сохранена"));
  }
  const resetBar = byId("battery-bar-reset");
  if (resetBar) resetBar.addEventListener("click", async () => {
    await invoke("cmd_battery_bar_reset");
    try {
      const r = await invoke("cmd_get_settings");
      if (r && r.settings) {
        window.__settings = r.settings;
        syncBatteryControls();
      }
    } catch (e) {}
    const st = byId("battery-status");
    if (st) st.textContent = "Панель возвращена на место";
  });
  const refresh = byId("battery-refresh");
  if (refresh) refresh.addEventListener("click", () => {
    const st = byId("battery-status");
    if (st) st.textContent = "Сканируем…";
    invoke("cmd_battery_refresh");
  });
  const ev = window.__TAURI__ && window.__TAURI__.event;
  if (ev && ev.listen) ev.listen("battery-update", (e) => { if (e && e.payload) { renderBatterySnapshot(e.payload); loadBatteryHistory(); } });

  // --- История заряда ---
  const histList = byId("battery-history-list");
  const histStatus = byId("battery-history-status");
  const fmtHistTime = (ts) => new Date(Number(ts) * 1000).toLocaleString("ru-RU", { day: "2-digit", month: "2-digit", hour: "2-digit", minute: "2-digit" });
  async function loadBatteryHistory() {
    if (!histList) return;
    try {
      const items = await invoke("cmd_battery_history", { limit: 40 });
      const list = Array.isArray(items) ? items : [];
      histList.innerHTML = "";
      if (!list.length) {
        histList.innerHTML = '<li class="empty-hint">История пока пуста — замеры появятся после первого сканирования.</li>';
        if (histStatus) histStatus.textContent = "";
        return;
      }
      list.forEach((p) => {
        const li = document.createElement("li");
        const lvl = (p.level === null || p.level === undefined) ? "—" : p.level + "%";
        const stateText = p.charging === true ? "заряжается" : p.charging === false ? "от батареи" : "";
        li.innerHTML = '<span class="item-main"><strong>' + escapeHtml(p.name) + "</strong>" +
          '<div class="item-sub">' + escapeHtml(fmtHistTime(p.ts) + (stateText ? " · " + stateText : "")) + "</div></span>" +
          '<span class="item-actions"><span class="badge">' + escapeHtml(lvl) + "</span></span>";
        histList.appendChild(li);
      });
      if (histStatus) histStatus.textContent = "Записей: " + list.length;
    } catch (e) { if (histStatus) histStatus.textContent = "Не удалось загрузить историю"; }
  }
  const histRefresh = byId("battery-history-refresh");
  if (histRefresh) histRefresh.addEventListener("click", loadBatteryHistory);
  const histClear = byId("battery-history-clear");
  if (histClear) histClear.addEventListener("click", async () => {
    if (!window.confirm("Очистить историю заряда устройств?")) return;
    const ok = await invoke("cmd_battery_history_clear");
    if (histStatus) histStatus.textContent = ok ? "История очищена" : "Не удалось очистить историю";
    loadBatteryHistory();
  });
  loadBatteryHistory();

  invoke("cmd_battery_list").then((snap) => { if (snap) renderBatterySnapshot(snap); });
}

// ======== Питомцы рабочего стола ========
function initPetUi() {
  const byId = (id) => document.getElementById(id);
  const enabledEl = byId("pet-enabled-toggle");
  const wanderEl = byId("pet-wander-toggle");
  const desktopOnlyEl = byId("pet-desktop-only-toggle");
  const toggleBtn = byId("pet-toggle-btn");
  const centerBtn = byId("pet-center-btn");
  const statusEl = byId("pet-status");
  const cards = $$("#pet-kind-seg .pet-card");
  const scaleSeg = $$("#pet-scale-seg .seg2");
  const speedSeg = $$("#pet-speed-seg .seg2");
  const soundToggle = byId("pet-sound-toggle");
  const accSeg = $$("#pet-accessory-seg .seg2");
  const nameInput = byId("pet-name-input");
  const bodyInput = byId("pet-body-color");
  const accentInput = byId("pet-accent-color");
  const colorReset = byId("pet-color-reset");
  const uploadBtn = byId("pet-upload-btn");
  const imageClear = byId("pet-image-clear");
  const imageInput = byId("pet-image-input");
  const imageHint = byId("pet-image-hint");
  const savePresetBtn = byId("pet-save-preset");
  const presetsEl = byId("pet-presets");
  const previewEl = byId("pet-preview");
  let nameTimer = null;

  function currentCfg() {
    const s = window.__settings || {};
    return {
      pet_kind: s.pet_kind || "cat",
      pet_name: (s.pet_name || "").trim(),
      pet_body_color: s.pet_body_color || "",
      pet_accent_color: s.pet_accent_color || "",
      pet_accessory: s.pet_accessory || "none",
      pet_image: s.pet_image || "",
    };
  }
  function renderPresets() {
    if (!presetsEl) return;
    const s = window.__settings || {};
    const list = Array.isArray(s.pet_presets) ? s.pet_presets : [];
    if (!list.length) {
      presetsEl.innerHTML = '<p class="caption">Пока пусто. Настройте внешность или загрузите картинку и сохраните — питомец появится здесь.</p>';
      return;
    }
    presetsEl.innerHTML = list.map((p, i) =>
      '<div class="pet-preset-card" data-idx="' + i + '">' +
        '<div class="pet-preset-thumb">' + renderPetHtml(p) + '</div>' +
        '<div class="pet-preset-meta"><div class="pet-preset-name">' + escapeHtml(p.name || "Мой питомец") + '</div>' +
        '<small>' + escapeHtml(petKindTitle(p.kind)) + (p.accessory && p.accessory !== "none" ? " · " + escapeHtml(petAccessoryTitle(p.accessory)) : "") + '</small></div>' +
        '<button class="btn btn-mini pet-preset-apply" data-idx="' + i + '" title="Выбрать питомца">Выбрать</button>' +
        '<button class="btn btn-mini pet-preset-del" data-idx="' + i + '" title="Удалить питомца">×</button>' +
      '</div>'
    ).join("");
    presetsEl.querySelectorAll(".pet-preset-apply").forEach((b) => b.addEventListener("click", () => {
      const p = list[parseInt(b.dataset.idx, 10)];
      if (!p) return;
      savePet({
        pet_name: p.name || "Мой питомец",
        pet_kind: p.kind || "cat",
        pet_body_color: p.body_color || "",
        pet_accent_color: p.accent_color || "",
        pet_accessory: p.accessory || "none",
        pet_image: p.image || "",
      }, "Питомец выбран: " + (p.name || "Мой питомец"));
    }));
    presetsEl.querySelectorAll(".pet-preset-del").forEach((b) => b.addEventListener("click", () => {
      const idx = parseInt(b.dataset.idx, 10);
      const next = list.slice();
      next.splice(idx, 1);
      savePet({ pet_presets: next }, "Питомец удалён");
    }));
  }
  function updatePreview() {
    if (previewEl) previewEl.innerHTML = renderPetHtml(currentCfg());
  }
  function syncPetControls() {
    const s = window.__settings || {};
    if (enabledEl) enabledEl.checked = !!s.pet_enabled;
    if (wanderEl) wanderEl.checked = s.pet_wander !== false;
    if (desktopOnlyEl) desktopOnlyEl.checked = s.pet_desktop_only !== false;
    const kind = s.pet_kind || "cat";
    cards.forEach((c) => c.classList.toggle("active", c.dataset.pet === kind));
    const scale = parseInt(s.pet_scale, 10) || 100;
    scaleSeg.forEach((b) => b.classList.toggle("active", parseInt(b.dataset.scale, 10) === scale));
    const acc = s.pet_accessory || "none";
    accSeg.forEach((b) => b.classList.toggle("active", (b.dataset.acc || "none") === acc));
    const speed = s.pet_speed || "normal";
    speedSeg.forEach((b) => b.classList.toggle("active", (b.dataset.speed || "normal") === speed));
    if (soundToggle) soundToggle.checked = !!s.pet_sound;
    if (nameInput && document.activeElement !== nameInput) nameInput.value = s.pet_name || "";
    const defs = petDefaultColors(kind === "custom" ? "cat" : kind);
    if (bodyInput) bodyInput.value = s.pet_body_color || defs.body;
    if (accentInput) accentInput.value = s.pet_accent_color || defs.accent;
    const hasImg = !!(s.pet_kind === "custom" && s.pet_image);
    if (imageClear) imageClear.hidden = !hasImg;
    if (imageHint) imageHint.textContent = hasImg ? "Загружено своё изображение питомца." : "PNG, JPG, WebP, GIF или SVG до 6 МБ — ваш питомец будет выглядеть как эта картинка.";
    if (toggleBtn) toggleBtn.textContent = s.pet_enabled ? "Скрыть питомца" : "Показать питомца";
    if (statusEl) statusEl.textContent = s.pet_enabled ? "Питомец на рабочем столе" : "";
    renderPresets();
    updatePreview();
  }
  window.__syncPetControls = syncPetControls;
  syncPetControls();
  async function savePet(patch, msg) {
    const settings = Object.assign({}, window.__settings || {}, patch);
    const res = await invoke("cmd_save_settings", { settings });
    if (res && res.ok) {
      window.__settings = settings;
      syncPetControls();
      if (statusEl && msg) statusEl.textContent = msg;
      return true;
    }
    if (statusEl) statusEl.textContent = "Ошибка сохранения";
    return false;
  }
  if (enabledEl) enabledEl.addEventListener("change", () => savePet({ pet_enabled: enabledEl.checked }));
  if (wanderEl) wanderEl.addEventListener("change", () => savePet({ pet_wander: wanderEl.checked }, wanderEl.checked ? "Питомец гуляет" : "Питомец сидит на месте"));
  if (desktopOnlyEl) desktopOnlyEl.addEventListener("change", () => savePet({ pet_desktop_only: desktopOnlyEl.checked }, desktopOnlyEl.checked ? "Питомец только на рабочем столе" : "Питомец поверх окон"));
  cards.forEach((c) => c.addEventListener("click", () => savePet({ pet_kind: c.dataset.pet || "cat" }, "Питомец выбран")));
  scaleSeg.forEach((b) => b.addEventListener("click", () => savePet({ pet_scale: parseInt(b.dataset.scale, 10) || 100 }, "Размер сохранён")));
  accSeg.forEach((b) => b.addEventListener("click", () => savePet({ pet_accessory: b.dataset.acc || "none" }, "Аксессуар выбран")));
  speedSeg.forEach((b) => b.addEventListener("click", () => savePet({ pet_speed: b.dataset.speed || "normal" }, "Скорость анимации сохранена")));
  if (soundToggle) soundToggle.addEventListener("change", () => savePet({ pet_sound: soundToggle.checked }, soundToggle.checked ? "Звуки питомца включены" : "Звуки питомца выключены"));
  if (nameInput) {
    nameInput.addEventListener("input", () => {
      clearTimeout(nameTimer);
      nameTimer = setTimeout(() => savePet({ pet_name: nameInput.value.trim() }, "Имя сохранено"), 450);
    });
  }
  if (bodyInput) bodyInput.addEventListener("change", () => savePet({ pet_body_color: bodyInput.value }, "Цвет сохранён"));
  if (accentInput) accentInput.addEventListener("change", () => savePet({ pet_accent_color: accentInput.value }, "Цвет сохранён"));
  if (colorReset) colorReset.addEventListener("click", () => savePet({ pet_body_color: "", pet_accent_color: "" }, "Цвета по умолчанию"));
  if (uploadBtn && imageInput) {
    uploadBtn.addEventListener("click", () => imageInput.click());
    imageInput.addEventListener("change", async () => {
      const f = imageInput.files && imageInput.files[0];
      if (!f) return;
      if (f.size > 6 * 1024 * 1024) {
        if (statusEl) statusEl.textContent = "Файл больше 6 МБ";
        imageInput.value = "";
        return;
      }
      const dataUrl = await new Promise((resolve, reject) => {
        const r = new FileReader();
        r.onload = () => resolve(r.result);
        r.onerror = () => reject(r.error);
        r.readAsDataURL(f);
      }).catch(() => null);
      imageInput.value = "";
      if (!dataUrl) return;
      try {
        const path = await invoke("cmd_pet_upload_image", { data: String(dataUrl) });
        if (path) {
          const baseName = f.name.replace(/\.[^.]+$/, "").slice(0, 32);
          await savePet({
            pet_kind: "custom",
            pet_image: path,
            pet_name: (nameInput && nameInput.value.trim()) || baseName,
          }, "Свой питомец загружен");
        }
      } catch (e) {
        if (statusEl) statusEl.textContent = "Не удалось загрузить картинку: " + String(e);
      }
    });
  }
  if (imageClear) imageClear.addEventListener("click", () => savePet({ pet_kind: "cat", pet_image: "" }, "Своё изображение убрано"));
  if (savePresetBtn) savePresetBtn.addEventListener("click", () => {
    const s = window.__settings || {};
    if (s.pet_kind === "custom" && !s.pet_image) {
      if (statusEl) statusEl.textContent = "Сначала загрузите картинку";
      return;
    }
    const preset = {
      name: (s.pet_name || "").trim() || (s.pet_kind === "custom" ? "Мой питомец" : "Питомец"),
      kind: s.pet_kind || "cat",
      body_color: s.pet_body_color || "",
      accent_color: s.pet_accent_color || "",
      accessory: s.pet_accessory || "none",
      image: s.pet_image || "",
    };
    const list = Array.isArray(s.pet_presets) ? s.pet_presets.slice() : [];
    if (list.length >= 24) list.shift();
    list.push(preset);
    savePet({ pet_presets: list }, "Питомец сохранён в «Мои питомцы»");
  });
  if (toggleBtn) toggleBtn.addEventListener("click", () => {
    const s = window.__settings || {};
    savePet({ pet_enabled: !s.pet_enabled });
  });
  if (centerBtn) centerBtn.addEventListener("click", async () => {
    await invoke("cmd_pet_reset_position");
    const r = await invoke("cmd_get_settings");
    if (r && r.settings) {
      window.__settings = r.settings;
      syncPetControls();
    }
    if (statusEl) statusEl.textContent = "Питомец возвращён на место";
  });
  const ev = window.__TAURI__ && window.__TAURI__.event;
  if (ev && ev.listen) ev.listen("settings-updated", (e) => {
    if (e && e.payload) {
      window.__settings = e.payload;
      syncPetControls();
      if (typeof window.__syncBatteryControls === "function") window.__syncBatteryControls();
    }
  });
}

const PET_SPRITES = {
  cat: '<svg viewBox="0 0 160 160" class="pet-svg"><defs><radialGradient id="pSh" cx="50%" cy="50%" r="50%"><stop offset="0" stop-color="#000" stop-opacity=".35"/><stop offset="1" stop-color="#000" stop-opacity="0"/></radialGradient></defs><ellipse cx="80" cy="146" rx="46" ry="10" fill="url(#pSh)"/><g class="pet-body"><path class="pet-tail" d="M118 128 C 150 124, 150 92, 132 88" fill="none" stroke="#f59e0b" stroke-width="10" stroke-linecap="round"/><path d="M52 118 C 46 86, 62 70, 80 70 C 98 70, 114 86, 108 118 C 104 134, 92 138, 80 138 C 68 138, 56 134, 52 118 Z" fill="#fbbf24"/><path d="M56 96 C 44 84, 40 66, 46 58 C 58 62, 68 72, 70 82 Z" fill="#fbbf24"/><path d="M104 96 C 116 84, 120 66, 114 58 C 102 62, 92 72, 90 82 Z" fill="#fbbf24"/><path d="M56 84 C 50 78, 48 70, 50 66 C 56 68, 62 74, 64 80 Z" fill="#f9a8d4"/><path d="M104 84 C 110 78, 112 70, 110 66 C 104 68, 98 74, 96 80 Z" fill="#f9a8d4"/><ellipse cx="80" cy="92" rx="30" ry="26" fill="#fcd34d"/><ellipse cx="64" cy="112" rx="10" ry="7" fill="#fef3c7" opacity=".7"/><ellipse cx="96" cy="112" rx="10" ry="7" fill="#fef3c7" opacity=".7"/><g class="pet-eyes"><ellipse class="pet-eye" cx="68" cy="88" rx="4.5" ry="6" fill="#1f2937"/><ellipse class="pet-eye" cx="92" cy="88" rx="4.5" ry="6" fill="#1f2937"/></g><circle cx="66.5" cy="86" r="1.6" fill="#fff"/><circle cx="90.5" cy="86" r="1.6" fill="#fff"/><path d="M77 99 L 80 102 L 83 99" fill="none" stroke="#1f2937" stroke-width="2" stroke-linecap="round" stroke-linejoin="round"/><path d="M74 102 C 76 106, 78 106, 80 102 C 82 106, 84 106, 86 102" fill="none" stroke="#92400e" stroke-width="2" stroke-linecap="round"/><path d="M50 100 L 38 98 M50 104 L 39 106" stroke="#92400e" stroke-width="1.7" stroke-linecap="round" opacity=".6"/><path d="M110 100 L 122 98 M110 104 L 121 106" stroke="#92400e" stroke-width="1.7" stroke-linecap="round" opacity=".6"/></g></svg>',
  fox: '<svg viewBox="0 0 160 160" class="pet-svg"><defs><radialGradient id="pSh" cx="50%" cy="50%" r="50%"><stop offset="0" stop-color="#000" stop-opacity=".35"/><stop offset="1" stop-color="#000" stop-opacity="0"/></radialGradient></defs><ellipse cx="80" cy="146" rx="44" ry="10" fill="url(#pSh)"/><g class="pet-body"><path class="pet-tail" d="M112 126 C 146 132, 156 102, 134 92 C 128 90, 122 94, 124 102" fill="#fb923c" stroke="#ea580c" stroke-width="2"/><path d="M132 96 C 140 94, 146 100, 142 108 C 138 112, 130 110, 126 106 Z" fill="#fff7ed"/><path d="M52 118 C 50 88, 62 72, 80 72 C 98 72, 110 88, 108 118 C 104 136, 92 140, 80 140 C 68 140, 56 136, 52 118 Z" fill="#fb923c"/><path d="M56 96 C 42 86, 38 62, 46 52 C 58 58, 68 70, 72 82 Z" fill="#fb923c" stroke="#ea580c" stroke-width="1.5"/><path d="M104 96 C 118 86, 122 62, 114 52 C 102 58, 92 70, 88 82 Z" fill="#fb923c" stroke="#ea580c" stroke-width="1.5"/><path d="M58 84 C 50 78, 46 68, 48 62 C 54 66, 62 74, 64 80 Z" fill="#fed7aa"/><path d="M102 84 C 110 78, 114 68, 112 62 C 106 66, 98 74, 96 80 Z" fill="#fed7aa"/><ellipse cx="80" cy="94" rx="30" ry="26" fill="#fdba74"/><path d="M80 108 C 72 124, 66 138, 74 140 C 78 140, 79 132, 80 126 C 81 132, 82 140, 86 140 C 94 138, 88 124, 80 108 Z" fill="#fff7ed"/><g class="pet-eyes"><ellipse class="pet-eye" cx="68" cy="90" rx="4.5" ry="6" fill="#1f2937"/><ellipse class="pet-eye" cx="92" cy="90" rx="4.5" ry="6" fill="#1f2937"/></g><circle cx="66.5" cy="88" r="1.6" fill="#fff"/><circle cx="90.5" cy="88" r="1.6" fill="#fff"/><path d="M78 99 L 80 102 L 82 99" fill="#1f2937"/><path d="M75 105 C 77 108, 79 108, 80 105 C 81 108, 83 108, 85 105" fill="none" stroke="#7c2d12" stroke-width="2" stroke-linecap="round"/></g></svg>',
  dragon: '<svg viewBox="0 0 160 160" class="pet-svg"><defs><radialGradient id="pSh" cx="50%" cy="50%" r="50%"><stop offset="0" stop-color="#000" stop-opacity=".35"/><stop offset="1" stop-color="#000" stop-opacity="0"/></radialGradient></defs><ellipse cx="80" cy="146" rx="44" ry="10" fill="url(#pSh)"/><g class="pet-body"><path class="pet-wing" d="M58 98 C 30 78, 20 50, 34 40 C 46 46, 56 62, 62 82 Z" fill="#34d399" stroke="#059669" stroke-width="2"/><path class="pet-wing" d="M102 98 C 130 78, 140 50, 126 40 C 114 46, 104 62, 98 82 Z" fill="#34d399" stroke="#059669" stroke-width="2"/><path class="pet-tail" d="M112 126 C 144 128, 150 104, 136 96 C 144 108, 132 116, 116 116 Z" fill="#10b981" stroke="#059669" stroke-width="2"/><path d="M52 118 C 48 84, 64 70, 80 70 C 96 70, 112 84, 108 118 C 104 136, 92 140, 80 140 C 68 140, 56 136, 52 118 Z" fill="#34d399"/><ellipse cx="80" cy="116" rx="18" ry="20" fill="#a7f3d0" opacity=".8"/><path d="M58 74 C 60 60, 70 54, 78 56 C 74 62, 70 70, 68 78 Z" fill="#6ee7b7"/><path d="M102 74 C 100 60, 90 54, 82 56 C 86 62, 90 70, 92 78 Z" fill="#6ee7b7"/><path d="M78 70 L 80 60 L 82 70 Z" fill="#fbbf24"/><ellipse cx="80" cy="92" rx="30" ry="25" fill="#6ee7b7"/><g class="pet-eyes"><ellipse class="pet-eye" cx="68" cy="88" rx="5" ry="7" fill="#0f172a"/><ellipse class="pet-eye" cx="92" cy="88" rx="5" ry="7" fill="#0f172a"/></g><circle cx="66.3" cy="85.5" r="1.8" fill="#fff"/><circle cx="90.3" cy="85.5" r="1.8" fill="#fff"/><path d="M74 100 C 76 103, 79 103, 80 100 C 81 103, 84 103, 86 100" fill="none" stroke="#065f46" stroke-width="2" stroke-linecap="round"/><circle cx="72" cy="103" r="1.4" fill="#f97316"/><circle cx="88" cy="103" r="1.4" fill="#f97316"/></g></svg>',
  robot: '<svg viewBox="0 0 160 160" class="pet-svg"><defs><radialGradient id="pSh" cx="50%" cy="50%" r="50%"><stop offset="0" stop-color="#000" stop-opacity=".35"/><stop offset="1" stop-color="#000" stop-opacity="0"/></radialGradient></defs><ellipse cx="80" cy="146" rx="40" ry="9" fill="url(#pSh)"/><g class="pet-body"><path d="M80 40 L 80 30" stroke="#60a5fa" stroke-width="4" stroke-linecap="round"/><circle class="pet-antenna" cx="80" cy="26" r="6" fill="#f472b6"/><rect x="42" y="42" width="76" height="58" rx="20" fill="#93c5fd" stroke="#3b82f6" stroke-width="3"/><rect x="52" y="52" width="56" height="38" rx="12" fill="#0f172a"/><g class="pet-eyes"><circle class="pet-eye" cx="68" cy="70" r="6" fill="#38bdf8"/><circle class="pet-eye" cx="92" cy="70" r="6" fill="#38bdf8"/></g><circle cx="66.5" cy="68" r="1.8" fill="#e0f2fe"/><circle cx="90.5" cy="68" r="1.8" fill="#e0f2fe"/><path d="M70 78 C 75 83, 85 83, 90 78" fill="none" stroke="#38bdf8" stroke-width="2.5" stroke-linecap="round"/><rect x="56" y="104" width="48" height="36" rx="14" fill="#93c5fd" stroke="#3b82f6" stroke-width="3"/><circle cx="80" cy="120" r="9" fill="#e0f2fe" stroke="#3b82f6" stroke-width="2"/><circle cx="80" cy="120" r="3.5" fill="#3b82f6"/><ellipse cx="54" cy="112" rx="9" ry="14" fill="#93c5fd" stroke="#3b82f6" stroke-width="3" transform="rotate(18 54 112)"/><ellipse cx="106" cy="112" rx="9" ry="14" fill="#93c5fd" stroke="#3b82f6" stroke-width="3" transform="rotate(-18 106 112)"/><rect x="56" y="134" width="16" height="12" rx="5" fill="#60a5fa"/><rect x="88" y="134" width="16" height="12" rx="5" fill="#60a5fa"/></g></svg>',
};
const PET_LINES = {
  cat: ["Мурр!", "Мяу!", "Погладь меня"],
  fox: ["Тяв!", "Хитрый план готов", "Я не сплю!"],
  dragon: ["Р-р-р!", "Пых!", "Искры летят!"],
  robot: ["Бип-буп!", "Система в норме", "Привет!"],
  custom: ["Привет!", "Я рядом!", "Погладь меня"],
};
const PET_PALETTES = {
  cat: { body: ["#fbbf24", "#fcd34d"], accent: ["#f59e0b", "#f9a8d4"] },
  fox: { body: ["#fb923c", "#fdba74"], accent: ["#ea580c", "#fed7aa"] },
  dragon: { body: ["#34d399", "#6ee7b7"], accent: ["#10b981", "#059669"] },
  robot: { body: ["#93c5fd", "#60a5fa"], accent: ["#3b82f6", "#f472b6"] },
};
function petKindTitle(kind) {
  return ({ cat: "Котик", fox: "Лисёнок", dragon: "Дракончик", robot: "Робот", custom: "Своя картинка" })[kind] || "Питомец";
}
function petAccessoryTitle(acc) {
  return ({ none: "без аксессуара", hat: "шляпа", glasses: "очки", crown: "корона", bow: "бантик", headphones: "наушники" })[acc] || "";
}
function petDefaultColors(kind) {
  const pal = PET_PALETTES[kind] || PET_PALETTES.cat;
  return { body: pal.body[0], accent: pal.accent[0] };
}
function petCfg(cfg) {
  cfg = cfg || {};
  return {
    pet_kind: cfg.pet_kind || cfg.kind || "cat",
    pet_name: cfg.pet_name || cfg.name || "",
    pet_body_color: cfg.pet_body_color || cfg.body_color || "",
    pet_accent_color: cfg.pet_accent_color || cfg.accent_color || "",
    pet_accessory: cfg.pet_accessory || cfg.accessory || "none",
    pet_image: cfg.pet_image || cfg.image || "",
  };
}
function applyPetColors(svg, kind, c) {
  let out = svg;
  const pal = PET_PALETTES[kind];
  if (pal && c.pet_body_color) pal.body.forEach((col) => { out = out.split(col).join(c.pet_body_color); });
  if (pal && c.pet_accent_color) pal.accent.forEach((col) => { out = out.split(col).join(c.pet_accent_color); });
  return out;
}
function petAccessorySvg(acc, kind) {
  if (!acc || acc === "none") return "";
  const eyeY = kind === "robot" ? 70 : 89;
  switch (acc) {
    case "hat":
      return '<g class="pet-accessory"><ellipse cx="80" cy="52" rx="35" ry="8" fill="#1f2937"/><path d="M57 50 L61 15 Q80 9 99 15 L103 50 Z" fill="#111827"/><rect x="57" y="41" width="46" height="9" fill="#f59e0b"/></g>';
    case "glasses":
      return '<g class="pet-accessory" fill="rgba(255,255,255,.14)" stroke="#0f172a" stroke-width="3"><circle cx="68" cy="' + eyeY + '" r="12"/><circle cx="92" cy="' + eyeY + '" r="12"/><path d="M80 ' + eyeY + ' h0 M56 ' + (eyeY - 2) + ' L47 ' + (eyeY - 6) + ' M104 ' + (eyeY - 2) + ' L113 ' + (eyeY - 6) + '" fill="none"/></g>';
    case "crown":
      return '<g class="pet-accessory"><path d="M53 36 L64 11 L80 26 L96 11 L107 36 Z" fill="#fbbf24" stroke="#d97706" stroke-width="2" stroke-linejoin="round"/><circle cx="64" cy="13" r="3" fill="#fde68a"/><circle cx="80" cy="27" r="3" fill="#fde68a"/><circle cx="96" cy="13" r="3" fill="#fde68a"/></g>';
    case "bow":
      return '<g class="pet-accessory"><path d="M80 126 L60 115 L60 137 Z" fill="#ec4899" stroke="#be185d" stroke-width="2"/><path d="M80 126 L100 115 L100 137 Z" fill="#ec4899" stroke="#be185d" stroke-width="2"/><circle cx="80" cy="126" r="5" fill="#f472b6"/></g>';
    case "headphones":
      return '<g class="pet-accessory"><path d="M44 84 Q80 20 116 84" fill="none" stroke="#111827" stroke-width="6" stroke-linecap="round"/><rect x="34" y="78" width="14" height="26" rx="6" fill="#ef4444"/><rect x="112" y="78" width="14" height="26" rx="6" fill="#ef4444"/></g>';
    default:
      return "";
  }
}
function petImageSrc(path) {
  if (!path) return "";
  try {
    if (window.__TAURI__ && window.__TAURI__.core && typeof window.__TAURI__.core.convertFileSrc === "function") {
      return window.__TAURI__.core.convertFileSrc(path);
    }
  } catch (e) {}
  return path;
}
function renderPetHtml(cfg) {
  const c = petCfg(cfg);
  if (c.pet_kind === "custom" && c.pet_image) {
    return '<img class="pet-custom-img" src="' + escapeHtml(petImageSrc(c.pet_image)) + '" alt="' + escapeHtml(c.pet_name || "Питомец") + '" draggable="false" />';
  }
  const k = PET_SPRITES[c.pet_kind] ? c.pet_kind : "cat";
  let svg = applyPetColors(PET_SPRITES[k], k, c);
  const acc = petAccessorySvg(c.pet_accessory, k);
  if (acc) svg = svg.replace(/<\/svg>\s*$/, acc + "</svg>");
  return svg;
}

async function initBatteryBarWindow() {
  document.body.classList.add("batterybar-window");
  const shell = document.getElementById("app-shell");
  if (shell) shell.hidden = true;
  const glow = document.getElementById("ambient-glow");
  if (glow) glow.hidden = true;
  const bar = document.getElementById("batterybar");
  if (bar) bar.hidden = false;
  const grip = document.getElementById("batterybar-grip");
  const ev = window.__TAURI__ && window.__TAURI__.event;
  if (ev && ev.listen) ev.listen("battery-update", (e) => { if (e && e.payload) renderBatterySnapshot(e.payload); });

  // Кастомизация панели заряда: прозрачность (до 1%) и сворачивание в индикатор с раскрытием при наведении.
  let barSettings = {};
  let collapsedNow = false;
  let hoverIn = false;
  let collapseTimer = null;
  function applyBarLook(s) {
    barSettings = s || {};
    if (bar) {
      const op = Math.max(1, Math.min(100, parseInt(barSettings.battery_bar_opacity, 10) || 94));
      bar.style.opacity = String(op / 100);
    }
  }
  function setCollapsed(c) {
    if (collapsedNow === c) return;
    collapsedNow = c;
    if (bar) bar.classList.toggle("collapsed", c);
    invoke("cmd_battery_bar_collapse", { collapsed: c }).catch(() => {});
  }
  function syncCollapse() {
    if (!barSettings.battery_bar_collapse) {
      clearTimeout(collapseTimer);
      if (bar) bar.classList.remove("collapsed");
      if (collapsedNow) setCollapsed(false);
      return;
    }
    if (hoverIn) setCollapsed(false); else setCollapsed(true);
  }
  if (bar) {
    bar.addEventListener("mouseenter", () => {
      hoverIn = true;
      clearTimeout(collapseTimer);
      if (barSettings.battery_bar_collapse) setCollapsed(false);
    });
    bar.addEventListener("mouseleave", () => {
      hoverIn = false;
      clearTimeout(collapseTimer);
      if (barSettings.battery_bar_collapse) collapseTimer = setTimeout(() => { if (!hoverIn) setCollapsed(true); }, 240);
    });
  }
  try {
    const r = await invoke("cmd_get_settings");
    applyBarLook((r && r.settings) || {});
  } catch (_) {}
  if (ev && ev.listen) ev.listen("settings-updated", (e) => {
    if (e && e.payload) { applyBarLook(e.payload); syncCollapse(); }
  });
  if (barSettings.battery_bar_collapse) {
    // Стартуем свёрнутым индикатором; раскроется при наведении.
    if (bar) bar.classList.add("collapsed");
    collapsedNow = true;
    invoke("cmd_battery_bar_collapse", { collapsed: true }).catch(() => {});
  }
  const snap = await invoke("cmd_battery_list");
  if (snap) renderBatterySnapshot(snap);

  function saveBarPos() {
    invoke("cmd_battery_bar_position").then((p) => {
      if (p && typeof p.x === "number" && typeof p.y === "number") {
        invoke("cmd_battery_bar_save_position", { x: p.x, y: p.y });
      }
    });
  }
  let down = null;
  let dragged = false;
  if (bar) {
    bar.addEventListener("mousedown", (e) => {
      if (e.button !== 0) return;
      if (grip && grip.contains(e.target)) return;
      down = { x: e.screenX, y: e.screenY };
      dragged = false;
    });
    window.addEventListener("mousemove", (e) => {
      if (!down) return;
      if (Math.abs(e.screenX - down.x) > 4 || Math.abs(e.screenY - down.y) > 4) {
        down = null;
        dragged = true;
        invoke("cmd_window_start_drag");
        setTimeout(saveBarPos, 350);
        setTimeout(saveBarPos, 900);
        setTimeout(saveBarPos, 1600);
      }
    });
    window.addEventListener("mouseup", () => { down = null; if (dragged) setTimeout(saveBarPos, 150); });
    bar.addEventListener("click", (e) => {
      if (dragged) { dragged = false; return; }
      if (grip && grip.contains(e.target)) return;
      invoke("cmd_battery_open_settings");
    });
  }
  if (grip) {
    grip.addEventListener("mousedown", (e) => {
      if (e.button !== 0) return;
      e.preventDefault();
      e.stopPropagation();
      const sx = e.screenX;
      const sy = e.screenY;
      invoke("cmd_battery_bar_position").then((p) => {
        if (!p || typeof p.width !== "number") return;
        const dpr = window.devicePixelRatio || 1;
        const start = { w: p.width / dpr, h: p.height / dpr };
        let last = null;
        let raf = 0;
        const move = (me) => {
          const w = Math.round(start.w + (me.screenX - sx) / dpr);
          const h = Math.round(start.h + (me.screenY - sy) / dpr);
          last = { w: Math.max(220, Math.min(720, w)), h: Math.max(36, Math.min(140, h)) };
          if (raf) return;
          raf = requestAnimationFrame(() => {
            raf = 0;
            if (last) invoke("cmd_battery_bar_resize", { width: last.w, height: last.h, save: false });
          });
        };
        const up = () => {
          window.removeEventListener("mousemove", move);
          window.removeEventListener("mouseup", up);
          if (last) invoke("cmd_battery_bar_resize", { width: last.w, height: last.h, save: true });
        };
        window.addEventListener("mousemove", move);
        window.addEventListener("mouseup", up);
      });
    });
  }
}

async function initPetWindow() {
  document.body.classList.add("pet-window");
  const shell = document.getElementById("app-shell");
  if (shell) shell.hidden = true;
  const glow = document.getElementById("ambient-glow");
  if (glow) glow.hidden = true;
  const stage = document.getElementById("pet-stage");
  const charEl = document.getElementById("pet-character");
  const bubble = document.getElementById("pet-bubble");
  if (stage) stage.hidden = false;
  let settings = {};
  try {
    const r = await invoke("cmd_get_settings");
    settings = (r && r.settings) || {};
  } catch (e) {}
  function applyPetSpeed() {
    const k = settings.pet_speed === "slow" ? 1.6 : settings.pet_speed === "fast" ? 0.6 : 1;
    document.body.style.setProperty("--pet-k", String(k));
  }
  let petAudio = null;
  function playPetSound(kind) {
    if (!settings.pet_sound) return;
    try {
      const AC = window.AudioContext || window.webkitAudioContext;
      if (!AC) return;
      if (!petAudio) petAudio = new AC();
      if (petAudio.state === "suspended") petAudio.resume().catch(() => {});
      const now = petAudio.currentTime;
      const osc = petAudio.createOscillator();
      const gain = petAudio.createGain();
      const base = kind === "robot" ? 880 : kind === "dragon" ? 220 : kind === "fox" ? 620 : 520;
      osc.type = kind === "robot" ? "square" : "sine";
      osc.frequency.setValueAtTime(base, now);
      osc.frequency.exponentialRampToValueAtTime(base * 1.4, now + 0.09);
      gain.gain.setValueAtTime(0.0001, now);
      gain.gain.exponentialRampToValueAtTime(0.06, now + 0.02);
      gain.gain.exponentialRampToValueAtTime(0.0001, now + 0.14);
      osc.connect(gain).connect(petAudio.destination);
      osc.start(now);
      osc.stop(now + 0.16);
    } catch (_) { /* звук недоступен */ }
  }
  // ---- Хитбокс питомца только по контуру ----
  // Растеризуем текущего питомца (SVG-спрайт или свою картинку) в маску непрозрачных
  // пикселей 160×160 и отправляем в Rust: прозрачные участки окна пропускают клики.
  const PET_MASK_SIZE = 160;
  let petMaskSeq = 0;
  let petMaskTimer = null;

  function petMaskLoadImage(url) {
    return new Promise((resolve, reject) => {
      const im = new Image();
      im.onload = () => resolve(im);
      im.onerror = () => reject(new Error("pet mask image load failed"));
      im.src = url;
    });
  }

  function petMaskBase64(bytes) {
    let bin = "";
    const chunk = 0x8000;
    for (let i = 0; i < bytes.length; i += chunk) {
      bin += String.fromCharCode.apply(null, bytes.subarray(i, i + chunk));
    }
    return btoa(bin);
  }

  // Расширяет маску на radius пикселей, чтобы дыхание/взмахи хвоста и крыльев
  // не выходили за пределы хитбокса.
  function petMaskDilate(bits, w, h, radius) {
    if (!radius) return bits;
    const out = new Uint8Array(bits.length);
    for (let y = 0; y < h; y++) {
      for (let x = 0; x < w; x++) {
        if (!bits[y * w + x]) continue;
        const y0 = Math.max(0, y - radius), y1 = Math.min(h - 1, y + radius);
        const x0 = Math.max(0, x - radius), x1 = Math.min(w - 1, x + radius);
        for (let yy = y0; yy <= y1; yy++) {
          for (let xx = x0; xx <= x1; xx++) out[yy * w + xx] = 1;
        }
      }
    }
    return out;
  }

  async function petMaskSend(bits, width, height) {
    try { await invoke("cmd_pet_set_mask", { width, height, data: petMaskBase64(bits) }); } catch (_) {}
  }

  async function buildPetMask() {
    if (!charEl) return;
    const seq = ++petMaskSeq;
    const W = PET_MASK_SIZE, H = PET_MASK_SIZE;
    const cv = document.createElement("canvas");
    cv.width = W;
    cv.height = H;
    const ctx = cv.getContext("2d", { willReadFrequently: true });
    if (!ctx) return;
    ctx.clearRect(0, 0, W, H);
    const svgEl = charEl.querySelector("svg");
    const imgEl = charEl.querySelector("img.pet-custom-img");
    let fallbackRect = null;
    try {
      if (svgEl) {
        const clone = svgEl.cloneNode(true);
        clone.setAttribute("xmlns", "http://www.w3.org/2000/svg");
        clone.setAttribute("width", String(W));
        clone.setAttribute("height", String(H));
        const svgText = new XMLSerializer().serializeToString(clone);
        const url = "data:image/svg+xml;charset=utf-8," + encodeURIComponent(svgText);
        const im = await petMaskLoadImage(url);
        if (seq !== petMaskSeq) return;
        ctx.drawImage(im, 0, 0, W, H);
        fallbackRect = [0, 0, W, H];
      } else if (imgEl) {
        if (!(imgEl.complete && imgEl.naturalWidth > 0)) {
          await new Promise((resolve) => {
            const done = () => resolve();
            imgEl.addEventListener("load", done, { once: true });
            imgEl.addEventListener("error", done, { once: true });
            setTimeout(done, 2500);
          });
        }
        if (seq !== petMaskSeq) return;
        const iw = imgEl.naturalWidth || W, ih = imgEl.naturalHeight || H;
        const s = Math.min(W / iw, H / ih);
        const dw = iw * s, dh = ih * s;
        const dx = (W - dw) / 2, dy = (H - dh) / 2;
        fallbackRect = [dx, dy, dw, dh];
        let pixelOk = false;
        try {
          ctx.drawImage(imgEl, dx, dy, dw, dh);
          ctx.getImageData(0, 0, 1, 1);
          pixelOk = true;
        } catch (_) { pixelOk = false; }
        if (!pixelOk) {
          // Картинка с asset-протокола может «пачкать» canvas — пробуем через fetch/blob.
          try {
            const resp = await fetch(imgEl.src, { cache: "force-cache" });
            if (resp.ok) {
              const blob = await resp.blob();
              const objUrl = URL.createObjectURL(blob);
              const im2 = await petMaskLoadImage(objUrl);
              if (seq !== petMaskSeq) { URL.revokeObjectURL(objUrl); return; }
              ctx.clearRect(0, 0, W, H);
              ctx.drawImage(im2, dx, dy, dw, dh);
              ctx.getImageData(0, 0, 1, 1);
              pixelOk = true;
              URL.revokeObjectURL(objUrl);
            }
          } catch (_) { pixelOk = false; }
        }
        if (!pixelOk) {
          // Доступа к пикселям нет — хитбокс по области, куда вписана картинка.
          ctx.clearRect(0, 0, W, H);
          ctx.fillStyle = "#ffffff";
          ctx.fillRect(dx, dy, dw, dh);
        }
      } else {
        return;
      }
      let data;
      try { data = ctx.getImageData(0, 0, W, H).data; }
      catch (_) {
        if (!fallbackRect) return;
        ctx.clearRect(0, 0, W, H);
        ctx.fillStyle = "#ffffff";
        ctx.fillRect(fallbackRect[0], fallbackRect[1], fallbackRect[2], fallbackRect[3]);
        data = ctx.getImageData(0, 0, W, H).data;
      }
      let bits = new Uint8Array(W * H);
      for (let i = 0, p = 0; i < bits.length; i++, p += 4) {
        // Порог 110/255 отсекает полупрозрачную тень под питомцем, оставляя контур.
        if (data[p + 3] >= 110) bits[i] = 1;
      }
      bits = petMaskDilate(bits, W, H, 2);
      if (seq !== petMaskSeq) return;
      await petMaskSend(bits, W, H);
    } catch (_) {
      // Если контур не удалось построить — не оставляем окно «дырявым» без маски:
      // отправляем прямоугольник, чтобы питомец оставался кликабельным.
      if (seq !== petMaskSeq) return;
      const rectBits = new Uint8Array(W * H);
      rectBits.fill(1);
      await petMaskSend(rectBits, W, H);
    }
  }

  function schedulePetMask() {
    clearTimeout(petMaskTimer);
    petMaskTimer = setTimeout(() => { buildPetMask(); }, 50);
  }

  function renderKind() {
    if (!charEl) return;
    const c = petCfg(settings);
    const k = c.pet_kind === "custom" && c.pet_image ? "custom" : (PET_SPRITES[c.pet_kind] ? c.pet_kind : "cat");
    charEl.dataset.pet = k;
    charEl.innerHTML = renderPetHtml(c);
    applyPetSpeed();
    schedulePetMask();
  }
  renderKind();
  let nameShown = false;
  let down = null;
  let dragged = false;
  let lastInteract = Date.now();
  if (stage) {
    stage.addEventListener("mousedown", (e) => {
      if (e.button !== 0) return;
      down = { x: e.screenX, y: e.screenY };
      dragged = false;
      lastInteract = Date.now();
    });
  }
  window.addEventListener("mousemove", (e) => {
    if (!down) return;
    if (Math.abs(e.screenX - down.x) > 4 || Math.abs(e.screenY - down.y) > 4) {
      down = null;
      dragged = true;
      lastInteract = Date.now();
      invoke("cmd_pet_set_dragging", { dragging: true })
        .catch(() => {})
        .then(() => invoke("cmd_window_start_drag"))
        .catch(() => {})
        .finally(() => {
          invoke("cmd_pet_set_dragging", { dragging: false }).catch(() => {});
          savePetPos();
        });
      setTimeout(savePetPos, 650);
      setTimeout(savePetPos, 1400);
    }
  });
  window.addEventListener("mouseup", () => { down = null; lastInteract = Date.now(); });
  function savePetPos() {
    invoke("cmd_pet_position").then((p) => {
      if (p && typeof p.x === "number" && typeof p.y === "number") invoke("cmd_pet_save_position", { x: p.x, y: p.y });
    });
  }
  let happyTimer = null;
  function react() {
    if (!charEl) return;
    lastInteract = Date.now();
    charEl.classList.remove("happy");
    void charEl.offsetWidth;
    charEl.classList.add("happy");
    clearTimeout(happyTimer);
    happyTimer = setTimeout(() => charEl.classList.remove("happy"), 750);
    const kind = charEl.dataset.pet || "cat";
    playPetSound(kind);
    const lines = PET_LINES[kind] || PET_LINES.cat;
    const petName = (settings.pet_name || "").trim();
    if (bubble) {
      const line = lines[Math.floor(Math.random() * lines.length)];
      bubble.textContent = petName ? petName + ": " + line : line;
      bubble.classList.add("show");
      setTimeout(() => bubble.classList.remove("show"), 1600);
    }
    if (stage) {
      for (let i = 0; i < 3; i++) {
        const s = document.createElement("span");
        s.className = "pet-spark";
        s.textContent = kind === "robot" ? "⚡" : kind === "dragon" ? "✦" : "♥";
        s.style.left = (34 + Math.random() * 32) + "%";
        s.style.animationDelay = (i * 0.09) + "s";
        stage.appendChild(s);
        setTimeout(() => s.remove(), 1200);
      }
    }
  }
  if (charEl) {
    charEl.addEventListener("click", () => {
      if (dragged) { dragged = false; return; }
      // По клику открываем радиальное меню вокруг питомца; звук и подпрыгивание
      // остаются как отклик, пузырь с фразой не показываем — его место занимает меню.
      const kind = charEl.dataset.pet || "cat";
      playPetSound(kind);
      charEl.classList.remove("happy");
      void charEl.offsetWidth;
      charEl.classList.add("happy");
      clearTimeout(happyTimer);
      happyTimer = setTimeout(() => charEl.classList.remove("happy"), 750);
      lastInteract = Date.now();
      invoke("cmd_radial_open");
    });
    charEl.addEventListener("dblclick", () => invoke("cmd_show_window", { label: "main" }));
  }
  const ev = window.__TAURI__ && window.__TAURI__.event;
  if (ev && ev.listen) {
    ev.listen("pet-config", (e) => { if (e && e.payload) { settings = Object.assign({}, settings, e.payload); renderKind(); } });
    ev.listen("settings-updated", (e) => { if (e && e.payload) { settings = e.payload; renderKind(); } });
  }
  if (!nameShown && bubble && (settings.pet_name || "").trim()) {
    nameShown = true;
    setTimeout(() => {
      bubble.textContent = "Я — " + settings.pet_name.trim();
      bubble.classList.add("show");
      setTimeout(() => bubble.classList.remove("show"), 2400);
    }, 900);
  }
  let wandering = false;
  setInterval(async () => {
    if (document.hidden || wandering || !settings.pet_wander || !settings.pet_enabled) return;
    if (Date.now() - lastInteract < 9000) return;
    if (Math.random() > 0.6) return;
    const b = await invoke("cmd_pet_bounds");
    const p = await invoke("cmd_pet_position");
    if (!b || !p || typeof p.x !== "number") return;
    const minX = b.left + 8, maxX = b.right - p.width - 8, minY = b.top + 8, maxY = b.bottom - p.height - 8;
    if (maxX <= minX || maxY <= minY) return;
    const dist = 40 + Math.floor(Math.random() * 120);
    const tx = Math.max(minX, Math.min(maxX, p.x + (Math.random() < 0.5 ? -dist : dist)));
    const ty = Math.max(minY, Math.min(maxY, p.y + (Math.random() - 0.5) * 36));
    if (charEl) charEl.classList.toggle("flip", tx < p.x);
    wandering = true;
    const steps = 16;
    for (let i = 1; i <= steps; i++) {
      const t = i / steps;
      const x = Math.round(p.x + (tx - p.x) * t);
      const y = Math.round(p.y + (ty - p.y) * t);
      const ok = await invoke("cmd_pet_move", { x, y });
      if (!ok) break;
      await new Promise((r) => setTimeout(r, 35));
    }
    wandering = false;
    if (charEl) charEl.classList.remove("flip");
    savePetPos();
  }, 9000);
}

// ======== РАДИАЛЬНОЕ МЕНЮ ВОКРУГ ПИТОМЦА ========
function initRadialWindow() {
  document.body.classList.add("radial-window");
  const shell = document.getElementById("app-shell");
  if (shell) shell.hidden = true;
  const glow = document.getElementById("ambient-glow");
  if (glow) glow.hidden = true;
  const stage = document.getElementById("radial-stage");
  const ring = document.getElementById("radial-ring");
  if (stage) stage.hidden = false;
  if (!ring) return;

  // Пункты равномерно распределяются по кругу; верх остаётся свободным под пузырь питомца.
  const RADIAL_ITEMS = [
    { id: "quicktools", icon: "🧰", label: "Quick Tools" },
    { id: "search", icon: "🔍", label: "Поиск" },
    { id: "screenshot", icon: "📸", label: "Скриншот" },
    { id: "voice", icon: "🎙", label: "Голос" },
    { id: "pet", icon: "🐾", label: "Питомцы" },
    { id: "settings", icon: "⚙", label: "Настройки" },
    { id: "hide", icon: "✕", label: "Скрыть" },
  ];
  const RADIUS = 124;
  const CENTER = 190;
  ring.innerHTML = "";
  RADIAL_ITEMS.forEach((it, i) => {
    const step = 360 / RADIAL_ITEMS.length;
    const angle = -90 + step / 2 + i * step;
    const rad = (angle * Math.PI) / 180;
    const b = document.createElement("button");
    b.type = "button";
    b.className = "radial-item";
    b.dataset.radial = it.id;
    b.style.left = (CENTER + Math.cos(rad) * RADIUS).toFixed(1) + "px";
    b.style.top = (CENTER + Math.sin(rad) * RADIUS).toFixed(1) + "px";
    b.style.setProperty("--i", String(i));
    b.title = it.label;
    b.innerHTML = '<span class="radial-ico">' + it.icon + '</span><span class="radial-label">' + it.label + "</span>";
    b.addEventListener("click", (e) => {
      e.stopPropagation();
      radialAction(it.id);
    });
    ring.appendChild(b);
  });

  async function radialAction(id) {
    invoke("cmd_radial_close");
    if (id === "quicktools") {
      await invoke("cmd_quick_tools_open");
      return;
    }
    if (id === "hide") {
      await invoke("cmd_pet_toggle");
      return;
    }
    await invoke("cmd_quick_action", { action: id });
  }

  // Клик по прозрачному фону вокруг кнопок и Esc закрывают меню.
  if (stage) stage.addEventListener("mousedown", (e) => {
    if (e.target === stage) invoke("cmd_radial_close");
  });
  window.addEventListener("keydown", (e) => {
    if (e.key === "Escape") invoke("cmd_radial_close");
  });

  function replay() {
    ring.classList.remove("in");
    void ring.offsetWidth;
    ring.classList.add("in");
  }
  const ev = window.__TAURI__ && window.__TAURI__.event;
  if (ev && ev.listen) ev.listen("radial-open", replay);
  replay();
}

// ======== ОВЕРЛЕЙ БЫСТРЫХ ИНСТРУМЕНТОВ (QUICK TOOLS) ========
function initQuickToolsWindow() {
  document.body.classList.add("quicktools-window");
  const shell = document.getElementById("app-shell");
  if (shell) shell.hidden = true;
  const glow = document.getElementById("ambient-glow");
  if (glow) glow.hidden = true;
  const root = document.getElementById("quicktools");
  if (root) root.hidden = false;
  const panel = document.getElementById("qt-panel");
  const pickBox = document.getElementById("qt-pick");
  const noteBox = document.getElementById("qt-note");

  function showPanel(which) {
    if (!panel) return;
    const target = which || "";
    const closing = !target || panel.dataset.panel === target;
    const next = closing ? "" : target;
    panel.dataset.panel = next;
    panel.hidden = !next;
    if (pickBox) pickBox.hidden = next !== "pick";
    if (noteBox) noteBox.hidden = next !== "note";
  }

  // --- Пипет цвета ---
  const pickBtn = document.getElementById("qt-pick-btn");
  const pickSwatch = document.getElementById("qt-pick-swatch");
  const pickHex = document.getElementById("qt-pick-hex");
  const pickRgb = document.getElementById("qt-pick-rgb");
  const pickStatus = document.getElementById("qt-pick-status");
  let pickedHex = "";
  if (pickSwatch) pickSwatch.addEventListener("click", () => {
    if (!pickedHex) return;
    try {
      navigator.clipboard.writeText(pickedHex).then(() => {
        if (pickStatus) pickStatus.textContent = "HEX скопирован: " + pickedHex;
      }).catch(() => {});
    } catch (_) {}
  });
  if (pickBtn) {
    let countdown = null;
    pickBtn.addEventListener("click", () => {
      if (countdown) return;
      let left = 3;
      pickBtn.disabled = true;
      pickBtn.textContent = "Определяем… " + left;
      if (pickStatus) pickStatus.textContent = "Наведите курсор на нужную точку экрана…";
      countdown = setInterval(async () => {
        left -= 1;
        if (left > 0) {
          pickBtn.textContent = "Определяем… " + left;
          return;
        }
        clearInterval(countdown);
        countdown = null;
        try {
          const res = await invoke("cmd_pick_pixel_color");
          if (res && res.hex) {
            pickedHex = res.hex;
            if (pickSwatch) pickSwatch.style.background = res.hex;
            if (pickHex) pickHex.textContent = res.hex;
            if (pickRgb) pickRgb.textContent = "rgb(" + res.r + ", " + res.g + ", " + res.b + ")";
            if (pickStatus) pickStatus.textContent = "Цвет под курсором — щёлкните по образцу, чтобы скопировать HEX";
          } else if (pickStatus) {
            pickStatus.textContent = "Не удалось определить цвет под курсором";
          }
        } catch (e) {
          if (pickStatus) pickStatus.textContent = "Ошибка пипета: " + String(e);
        } finally {
          pickBtn.disabled = false;
          pickBtn.textContent = "Определить цвет (3 с)";
        }
      }, 1000);
    });
  }

  // --- Быстрая заметка ---
  const noteTitle = document.getElementById("qt-note-title");
  const noteText = document.getElementById("qt-note-text");
  const noteSave = document.getElementById("qt-note-save");
  const noteStatus = document.getElementById("qt-note-status");
  if (noteSave) noteSave.addEventListener("click", async () => {
    const title = (noteTitle && noteTitle.value || "").trim();
    const text = (noteText && noteText.value || "");
    if (!title && !text.trim()) {
      if (noteStatus) noteStatus.textContent = "Пустая заметка — нечего сохранять";
      return;
    }
    const data = await invoke("cmd_notes_load");
    const notes = Array.isArray(data) ? data : [];
    notes.unshift({ id: "n" + Date.now(), title, text, updated_at: Math.floor(Date.now() / 1000) });
    const ok = await invoke("cmd_notes_save", { notes });
    if (noteStatus) noteStatus.textContent = ok ? "Заметка сохранена" : "Не удалось сохранить заметку";
    if (ok) {
      if (noteTitle) noteTitle.value = "";
      if (noteText) noteText.value = "";
    }
  });

  // --- Плитки действий ---
  root && root.querySelectorAll("[data-qt]").forEach((btn) => {
    btn.addEventListener("click", async () => {
      const id = btn.dataset.qt;
      if (id === "pick") { showPanel("pick"); return; }
      if (id === "note") { showPanel("note"); return; }
      await invoke("cmd_quick_action", { action: id });
      invoke("cmd_quick_tools_close");
    });
  });

  const closeBtn = document.getElementById("qt-close");
  if (closeBtn) closeBtn.addEventListener("click", () => invoke("cmd_quick_tools_close"));
  window.addEventListener("keydown", (e) => {
    if (e.key === "Escape") invoke("cmd_quick_tools_close");
  });
  const ev = window.__TAURI__ && window.__TAURI__.event;
  if (ev && ev.listen) ev.listen("quicktools-open", () => {
    showPanel("");
    if (pickStatus) pickStatus.textContent = "Нажмите кнопку и наведите курсор на нужную точку экрана.";
  });
}

// ======== РАСПОЗНАВАНИЕ МУЗЫКИ ========
async function initMusicUi() {
  const searchBtn = $("#music-search-btn");
  if (!searchBtn) return;
  const queryEl = $("#music-query");
  const resultsEl = $("#music-results");
  const statusEl = $("#music-status");
  const srcSel = $("#music-source");
  const listenBtn = $("#music-listen-btn");
  const listenStatus = $("#music-listen-status");
  const soundResult = $("#music-sound-result");
  const tokenInput = $("#music-token");
  const tokenSave = $("#music-token-save");
  const tokenStatus = $("#music-token-status");

  async function raw(cmd, args) {
    try { return await tauri.core.invoke(cmd, args || {}); }
    catch (e) { throw new Error(typeof e === "string" ? e : (e && e.message) || String(e)); }
  }
  function setStatus(t) { if (statusEl) statusEl.textContent = t || ""; }
  function itemHtml(t, openAttr) {
    const cover = t.cover
      ? '<img class="music-cover" src="' + escapeHtml(t.cover) + '" alt="" />'
      : '<span class="music-cover music-cover-ph">♪</span>';
    return '<div class="music-item">' + cover +
      '<div class="music-meta"><div class="music-title">' + escapeHtml(t.title || "") + '</div>' +
      '<div class="music-artist">' + escapeHtml(t.artist || "") + (t.album ? " · " + escapeHtml(t.album) : "") + '</div></div>' +
      (t.link ? '<button class="btn btn-mini" type="button" ' + openAttr + '>Открыть</button>' : "") +
      "</div>";
  }
  function openUrl(url) {
    if (!url) return;
    invoke("cmd_activate", { path: "url:" + url });
  }

  try {
    const r = await invoke("cmd_get_settings");
    const s = (r && r.settings) || {};
    if (tokenInput) tokenInput.value = s.music_api_token || "";
    if (srcSel) srcSel.value = s.music_source === "mic" ? "mic" : "loopback";
  } catch (_) {}

  async function saveSetting(patch) {
    try {
      const r = await raw("cmd_get_settings");
      const s = (r && r.settings) || {};
      Object.assign(s, patch);
      const res = await raw("cmd_save_settings", { settings: s });
      return !!(res && res.ok);
    } catch (_) { return false; }
  }

  if (srcSel) srcSel.addEventListener("change", () => {
    saveSetting({ music_source: srcSel.value === "mic" ? "mic" : "loopback" });
  });
  if (tokenSave) tokenSave.addEventListener("click", async () => {
    const tok = (tokenInput && tokenInput.value || "").trim();
    const ok = await saveSetting({ music_api_token: tok });
    if (tokenStatus) tokenStatus.textContent = ok ? "Токен сохранён" : "Не удалось сохранить";
  });

  let lastTracks = [];
  async function doSearch() {
    const q = (queryEl && queryEl.value || "").trim();
    if (q.length < 2) { setStatus("Введите строку из песни или название"); return; }
    setStatus("Ищу…");
    if (resultsEl) resultsEl.innerHTML = "";
    searchBtn.disabled = true;
    try {
      const list = await raw("cmd_music_search_text", { query: q });
      lastTracks = Array.isArray(list) ? list : [];
      if (!lastTracks.length) { setStatus("Ничего не найдено"); return; }
      setStatus("Найдено: " + lastTracks.length);
      if (resultsEl) {
        resultsEl.innerHTML = lastTracks.map((t, i) => itemHtml(t, 'data-music-open="' + i + '"')).join("");
        resultsEl.querySelectorAll("[data-music-open]").forEach((b) => b.addEventListener("click", () => {
          const t = lastTracks[Number(b.dataset.musicOpen)];
          if (t) openUrl(t.link);
        }));
      }
    } catch (e) {
      setStatus(e.message);
    } finally {
      searchBtn.disabled = false;
    }
  }
  searchBtn.addEventListener("click", doSearch);
  if (queryEl) queryEl.addEventListener("keydown", (e) => { if (e.key === "Enter") { e.preventDefault(); doSearch(); } });

  if (listenBtn) listenBtn.addEventListener("click", async () => {
    listenBtn.disabled = true;
    if (soundResult) { soundResult.hidden = true; soundResult.innerHTML = ""; }
    let left = 10;
    if (listenStatus) listenStatus.textContent = "Слушаю… 10 с";
    const timer = setInterval(() => {
      left -= 1;
      if (left > 0 && listenStatus) listenStatus.textContent = "Слушаю… " + left + " с";
    }, 1000);
    try {
      const res = await raw("cmd_music_recognize", { source: srcSel ? srcSel.value : "loopback" });
      if (listenStatus) listenStatus.textContent = "";
      if (res && res.found) {
        if (soundResult) {
          soundResult.hidden = false;
          soundResult.innerHTML = itemHtml({ title: res.title, artist: res.artist, album: res.album, link: res.link, cover: "" }, 'data-music-sound-open="1"');
          const b = soundResult.querySelector("[data-music-sound-open]");
          if (b) b.addEventListener("click", () => openUrl(res.link));
        }
      } else if (listenStatus) {
        listenStatus.textContent = (res && res.message) || "Трек не распознан";
      }
    } catch (e) {
      if (listenStatus) listenStatus.textContent = e.message;
    } finally {
      clearInterval(timer);
      listenBtn.disabled = false;
    }
  });

  // Запуск «Шазама» из трея или по горячей клавише (событие из Rust после переключения на вкладку).
  const mEv = window.__TAURI__ && window.__TAURI__.event;
  if (mEv && mEv.listen) mEv.listen("music-shazam-start", () => {
    if (listenBtn && !listenBtn.disabled) { try { listenBtn.click(); } catch (_) {} }
  });
}

// ======== ГОЛОСОВОЙ РЕЖИМ ========
function initVoiceWindow() {
  document.body.classList.add("voice-window");
  const shell = document.getElementById("app-shell");
  if (shell) shell.hidden = true;
  const glow = document.getElementById("ambient-glow");
  if (glow) glow.hidden = true;
  const stage = document.getElementById("voice-stage");
  if (stage) stage.hidden = false;

  const statusEl = $("#voice-status");
  const textEl = $("#voice-text");
  const answerEl = $("#voice-answer");
  const orb = $("#voice-orb");
  const askInput = $("#voice-ask-input");
  const askBtn = $("#voice-ask-btn");
  const settingsBox = $("#voice-settings");
  const mainBox = $("#voice-main");
  const chatEl = $("#voice-chat");
  const modeBtn = $("#voice-mode-toggle");
  let busy = false;
  let voiceMode = false;
  let loopToken = 0;
  let history = [];

  async function raw(cmd, args) {
    try { return await tauri.core.invoke(cmd, args || {}); }
    catch (e) { throw new Error(typeof e === "string" ? e : (e && e.message) || String(e)); }
  }
  function setStatus(text, cls) {
    if (!statusEl) return;
    statusEl.textContent = text;
    statusEl.className = "voice-status" + (cls ? " " + cls : "");
  }
  function showAnswer(text) { if (answerEl) answerEl.textContent = text || ""; }
  function addChat(role, text) {
    if (!chatEl || !text) return;
    const item = document.createElement("div");
    item.className = "voice-msg " + (role === "user" ? "user" : "assistant");
    const who = document.createElement("span");
    who.className = "voice-msg-who";
    who.textContent = role === "user" ? "Вы" : "DeskPilot";
    const body = document.createElement("span");
    body.className = "voice-msg-text";
    body.textContent = text;
    item.appendChild(who);
    item.appendChild(body);
    chatEl.appendChild(item);
    chatEl.scrollTop = chatEl.scrollHeight;
    while (chatEl.children.length > 60) chatEl.removeChild(chatEl.firstChild);
  }
  function setModeButton() {
    if (modeBtn) {
      modeBtn.textContent = voiceMode ? "⏹ Стоп Voice Mode" : "🔁 Voice Mode";
      modeBtn.classList.toggle("active", voiceMode);
    }
    document.body.classList.toggle("voice-mode-on", voiceMode);
  }

  async function askText(text) {
    const q = String(text || "").trim();
    if (busy || !q) return false;
    busy = true;
    if (orb) orb.disabled = true;
    showAnswer("");
    if (textEl) textEl.textContent = "Вы: " + q;
    addChat("user", q);
    setStatus("Думаю…", "thinking");
    try {
      const ans = await raw("cmd_voice_ask", { text: q, history: history.slice(-16) });
      showAnswer(ans);
      addChat("assistant", ans);
      history.push({ role: "user", content: q });
      history.push({ role: "assistant", content: ans });
      if (history.length > 16) history = history.slice(-16);
      setStatus("Говорю…", "speaking");
      try { await raw("cmd_voice_speak", { text: ans }); }
      catch (e) { if (textEl) textEl.textContent = "Озвучка: " + e.message; }
      setStatus(voiceMode ? "Слушаю…" : "Готов", voiceMode ? "listening" : "");
      return true;
    } catch (e) {
      showAnswer("Ошибка: " + e.message);
      addChat("assistant", "Ошибка: " + e.message);
      setStatus("Ошибка", "");
      return false;
    } finally {
      busy = false;
      if (orb) orb.disabled = false;
    }
  }

  async function listenOnce() {
    busy = true;
    if (orb) orb.disabled = true;
    showAnswer("");
    setStatus("Слушаю…", "listening");
    if (textEl) textEl.textContent = voiceMode ? "Voice Mode: слушаю… говорите (пауза завершит запись)" : "Говорите… (пауза завершит запись)";
    try {
      const heard = await raw("cmd_voice_listen");
      return String(heard || "").trim();
    } catch (e) {
      if (textEl) textEl.textContent = e.message;
      return "";
    } finally {
      busy = false;
      if (orb) orb.disabled = false;
    }
  }

  async function listenCycle() {
    if (busy || voiceMode) return;
    const heard = await listenOnce();
    if (heard) await askText(heard);
    else setStatus("Готов", "");
  }

  // Voice Mode: непрерывный диалог — слушаю → распознаю → AI → озвучка → снова слушаю.
  async function startVoiceMode() {
    if (voiceMode) return;
    voiceMode = true;
    setModeButton();
    if (textEl) textEl.textContent = "Voice Mode включён — слушаю…";
    const token = ++loopToken;
    while (voiceMode && token === loopToken) {
      if (busy) { await new Promise((r) => setTimeout(r, 200)); continue; }
      const heard = await listenOnce();
      if (!voiceMode || token !== loopToken) break;
      if (heard) {
        await askText(heard);
      } else {
        if (!voiceMode || token !== loopToken) break;
        setStatus("Слушаю…", "listening");
        if (textEl) textEl.textContent = "Не слышу вас — слушаю снова… (нажмите «Стоп Voice Mode», чтобы выйти)";
        await new Promise((r) => setTimeout(r, 700));
      }
    }
  }

  function stopVoiceMode() {
    voiceMode = false;
    loopToken += 1;
    busy = false;
    if (orb) orb.disabled = false;
    setModeButton();
    setStatus("Готов", "");
    if (textEl) textEl.textContent = "Voice Mode выключен. Нажмите на микрофон, Ctrl+Alt+V или «Voice Mode».";
  }
  function toggleVoiceMode() { if (voiceMode) stopVoiceMode(); else startVoiceMode(); }

  if (orb) orb.addEventListener("click", listenCycle);
  if (modeBtn) modeBtn.addEventListener("click", toggleVoiceMode);
  if (askBtn) askBtn.addEventListener("click", () => {
    const t = (askInput && askInput.value || "").trim();
    if (!t) return;
    if (askInput) askInput.value = "";
    askText(t);
  });
  if (askInput) askInput.addEventListener("keydown", (e) => {
    if (e.key === "Enter") { e.preventDefault(); if (askBtn) askBtn.click(); }
  });
  const closeBtn = $("#voice-close");
  if (closeBtn) closeBtn.addEventListener("click", () => { stopVoiceMode(); raw("cmd_voice_close").catch(() => {}); });

  function agentRowHtml(a) {
    const v = (x) => escapeHtml(x == null ? "" : String(x));
    return '<div class="agent-row" data-id="' + v(a.id || "") + '">' +
      '<div class="agent-top">' +
      '<input class="text-input" data-af="name" placeholder="Название (например, Мой агент)" value="' + v(a.name) + '" />' +
      '<button class="btn btn-mini agent-del" type="button" title="Удалить агента" aria-label="Удалить агента">✕</button>' +
      "</div>" +
      '<div class="agent-grid">' +
      '<input class="text-input" data-af="base_url" placeholder="Базовый URL: https://api.example.com/v1" value="' + v(a.base_url) + '" />' +
      '<input class="text-input" data-af="model" placeholder="Модель" value="' + v(a.model) + '" />' +
      '<input class="text-input" data-af="api_key" type="password" autocomplete="off" placeholder="API-ключ" value="' + v(a.api_key) + '" />' +
      '<input class="text-input" data-af="system_prompt" placeholder="Системная подсказка (необязательно)" value="' + v(a.system_prompt) + '" />' +
      "</div>" +
      "</div>";
  }

  function renderAgents(list) {
    const box = $("#vs-agents");
    if (!box) return;
    box.innerHTML = (list || []).map(agentRowHtml).join("");
  }

  function collectAgents() {
    const box = $("#vs-agents");
    if (!box) return [];
    return Array.from(box.querySelectorAll(".agent-row")).map((row) => {
      const g = (f) => { const el = row.querySelector('[data-af="' + f + '"]'); return el ? String(el.value || "").trim() : ""; };
      return { id: row.dataset.id || "", name: g("name"), base_url: g("base_url"), model: g("model"), api_key: g("api_key"), system_prompt: g("system_prompt") };
    }).filter((a) => a.name || a.base_url);
  }

  function fillAgentSelect(sel, agents, builtinLabel) {
    if (!sel) return;
    const cur = sel.value;
    sel.innerHTML = "";
    const first = document.createElement("option");
    first.value = "";
    first.textContent = builtinLabel;
    sel.appendChild(first);
    (agents || []).forEach((a) => {
      const o = document.createElement("option");
      o.value = a.id || "";
      o.textContent = a.name || a.id || "Агент";
      sel.appendChild(o);
    });
    if (cur && Array.from(sel.options).some((o) => o.value === cur)) sel.value = cur;
  }

  async function loadVoiceSettings() {
    try {
      const r = await raw("cmd_get_settings");
      const s = (r && r.settings) || {};
      const set = (id, v) => { const el = $(id); if (el) el.value = v == null ? "" : v; };
      set("#vs-provider", s.ai_provider || "openai");
      set("#vs-model", s.ai_model || "");
      set("#vs-base", s.ai_base_url || "");
      set("#vs-key", s.ai_api_key || "");
      set("#vs-folder", s.ai_folder_id || "");
      set("#vs-stt", s.stt_api_key || "");
      set("#vs-tts", s.tts_provider || "auto");
      set("#vs-tts-voice", s.tts_voice || "");
      set("#vs-stt-engine", s.stt_engine || "yandex");
      set("#vs-whisper-exe", s.whisper_exe || "");
      set("#vs-whisper-model", s.whisper_model || "");
      set("#vs-stt-lang", s.stt_lang || "ru");
      set("#vs-piper-exe", s.piper_exe || "");
      set("#vs-piper-model", s.piper_model || "");
      renderAgents(s.ai_agents || []);
      fillAgentSelect($("#vs-agent"), s.ai_agents || [], "Встроенный провайдер (поля ниже)");
      set("#vs-agent", s.ai_agent || "");
    } catch (_) {}
  }
  const agentsBox = $("#vs-agents");
  if (agentsBox) agentsBox.addEventListener("click", (e) => {
    const btn = e.target && e.target.closest ? e.target.closest(".agent-del") : null;
    if (!btn) return;
    const row = btn.closest(".agent-row");
    if (row) row.remove();
  });
  const agentAdd = $("#vs-agent-add");
  if (agentAdd) agentAdd.addEventListener("click", () => {
    const box = $("#vs-agents");
    if (!box) return;
    box.insertAdjacentHTML("beforeend", agentRowHtml({ id: "", name: "", base_url: "", model: "", api_key: "", system_prompt: "" }));
    const rows = box.querySelectorAll(".agent-row");
    const row = rows[rows.length - 1];
    const nameInput = row && row.querySelector('[data-af="name"]');
    if (nameInput) nameInput.focus();
  });
  const stToggle = $("#voice-settings-toggle");
  if (stToggle) stToggle.addEventListener("click", () => {
    if (!settingsBox) return;
    const show = settingsBox.hidden;
    settingsBox.hidden = !show;
    if (mainBox) mainBox.hidden = show;
    if (show) loadVoiceSettings();
  });
  const vsSave = $("#vs-save");
  if (vsSave) vsSave.addEventListener("click", async () => {
    const vs = $("#vs-status");
    try {
      const r = await raw("cmd_get_settings");
      const s = (r && r.settings) || {};
      const val = (id) => { const el = $(id); return el ? String(el.value || "").trim() : ""; };
      s.ai_provider = val("#vs-provider") || "openai";
      s.ai_model = val("#vs-model");
      s.ai_base_url = val("#vs-base");
      s.ai_api_key = val("#vs-key");
      s.ai_folder_id = val("#vs-folder");
      s.stt_api_key = val("#vs-stt");
      s.tts_provider = val("#vs-tts") || "auto";
      s.tts_voice = val("#vs-tts-voice");
      s.stt_engine = val("#vs-stt-engine") || "yandex";
      s.whisper_exe = val("#vs-whisper-exe");
      s.whisper_model = val("#vs-whisper-model");
      s.stt_lang = val("#vs-stt-lang") || "ru";
      s.piper_exe = val("#vs-piper-exe");
      s.piper_model = val("#vs-piper-model");
      s.ai_agents = collectAgents();
      s.ai_agent = val("#vs-agent");
      const res = await raw("cmd_save_settings", { settings: s });
      if (res && res.ok) {
        if (vs) vs.textContent = "Сохранено";
        await loadVoiceSettings();
        try { document.dispatchEvent(new Event("dp-settings-saved")); } catch (_) {}
      } else if (vs) {
        vs.textContent = "Не удалось сохранить";
      }
    } catch (e) {
      if (vs) vs.textContent = "Ошибка: " + e.message;
    }
  });

  window.addEventListener("keydown", (e) => {
    if (e.key === "Escape") {
      stopVoiceMode();
      raw("cmd_voice_close").catch(() => {});
    }
  });
  const ev = window.__TAURI__ && window.__TAURI__.event;
  if (ev && ev.listen) {
    ev.listen("voice-start", () => { if (!voiceMode) listenCycle(); });
    ev.listen("voice-mode-start", () => { if (!voiceMode) startVoiceMode(); });
  }
  loadVoiceSettings();
}

// ======== ИЗМЕНЕНИЕ ГОЛОСА (Voice Changer) ========
function initVoiceFxWindow() {
  document.body.classList.add("voice-window");
  const shell = document.getElementById("app-shell");
  if (shell) shell.hidden = true;
  const glow = document.getElementById("ambient-glow");
  if (glow) glow.hidden = true;
  const stage = document.getElementById("voicefx-stage");
  if (stage) stage.hidden = false;

  const statusEl = $("#vfx-status");
  const toggleBtn = $("#vfx-toggle");
  const recBtn = $("#vfx-record");
  const recStatus = $("#vfx-rec-status");
  const resultEl = $("#vfx-result");
  const presetsEl = $("#vfx-presets");
  const meterBar = $("#vfx-meter-bar");
  const outSel = $("#vfx-output");
  const vbStatus = $("#vfx-vbcable-status");
  const vbBtn = $("#vfx-vbcable-install");
  const vbMsg = $("#vfx-vbcable-msg");

  let params = {
    preset: "none", pitch: 0, formant: 0, robot: 0, robot_hz: 55, phone: 0,
    drive: 0, chorus: 0, space: 0, echo: 0, gate: 0.25, gain: 1, mix: 1,
  };
  let running = false;
  let recording = false;
  let presets = [];
  let outputMode = "default";
  let vbcableInstalled = false;

  async function raw(cmd, args) {
    try { return await tauri.core.invoke(cmd, args || {}); }
    catch (e) { throw new Error(typeof e === "string" ? e : (e && e.message) || String(e)); }
  }
  const pct = (v) => Math.round(Number(v) * 100) + "%";
  function readParams(pr, id) {
    pr = pr || {};
    const n = (v, def) => (v != null && Number.isFinite(Number(v)) ? Number(v) : def);
    return {
      preset: id || pr.preset || "none",
      pitch: n(pr.pitch, 0),
      formant: n(pr.formant, 0),
      robot: n(pr.robot, 0),
      robot_hz: n(pr.robot_hz, 55),
      phone: n(pr.phone, 0),
      drive: n(pr.drive, 0),
      chorus: n(pr.chorus, 0),
      space: n(pr.space, 0),
      echo: n(pr.echo, 0),
      gate: n(pr.gate, 0.25),
      gain: n(pr.gain, 1),
      mix: n(pr.mix, 1),
    };
  }
  const sliders = {
    pitch: { el: $("#vfx-pitch"), out: $("#vfx-pitch-val"), val: (p) => p.pitch, apply: (p, v) => { p.pitch = v; }, fmt: (v) => (v > 0 ? "+" : "") + Number(v).toFixed(1) + " пт" },
    formant: { el: $("#vfx-formant"), out: $("#vfx-formant-val"), val: (p) => p.formant * 100, apply: (p, v) => { p.formant = v / 100; }, fmt: (v) => (v > 0 ? "+" : "") + Math.round(v * 100) + "%" },
    robot: { el: $("#vfx-robot"), out: $("#vfx-robot-val"), val: (p) => p.robot * 100, apply: (p, v) => { p.robot = v / 100; }, fmt: pct },
    robot_hz: { el: $("#vfx-robot-hz"), out: $("#vfx-robot-hz-val"), val: (p) => p.robot_hz, apply: (p, v) => { p.robot_hz = v; }, fmt: (v) => Math.round(Number(v)) + " Гц" },
    phone: { el: $("#vfx-phone"), out: $("#vfx-phone-val"), val: (p) => p.phone * 100, apply: (p, v) => { p.phone = v / 100; }, fmt: pct },
    drive: { el: $("#vfx-drive"), out: $("#vfx-drive-val"), val: (p) => p.drive * 100, apply: (p, v) => { p.drive = v / 100; }, fmt: pct },
    chorus: { el: $("#vfx-chorus"), out: $("#vfx-chorus-val"), val: (p) => p.chorus * 100, apply: (p, v) => { p.chorus = v / 100; }, fmt: pct },
    space: { el: $("#vfx-space"), out: $("#vfx-space-val"), val: (p) => p.space * 100, apply: (p, v) => { p.space = v / 100; }, fmt: pct },
    echo: { el: $("#vfx-echo"), out: $("#vfx-echo-val"), val: (p) => p.echo * 100, apply: (p, v) => { p.echo = v / 100; }, fmt: pct },
    gate: { el: $("#vfx-gate"), out: $("#vfx-gate-val"), val: (p) => p.gate * 100, apply: (p, v) => { p.gate = v / 100; }, fmt: pct },
    mix: { el: $("#vfx-mix"), out: $("#vfx-mix-val"), val: (p) => p.mix * 100, apply: (p, v) => { p.mix = v / 100; }, fmt: pct },
    gain: { el: $("#vfx-gain"), out: $("#vfx-gain-val"), val: (p) => p.gain * 100, apply: (p, v) => { p.gain = v / 100; }, fmt: pct },
  };
  function syncSliders() {
    Object.keys(sliders).forEach((key) => {
      const s = sliders[key];
      if (s.el) s.el.value = String(Math.round(s.val(params) * 100) / 100);
      if (s.out) s.out.textContent = s.fmt(params[key]);
    });
  }
  function syncPresets() {
    if (!presetsEl) return;
    presetsEl.querySelectorAll("button[data-preset]").forEach((b) => {
      b.classList.toggle("active", b.dataset.preset === params.preset);
    });
  }
  function setStatus(text, cls) {
    if (!statusEl) return;
    statusEl.textContent = text;
    statusEl.className = "voice-status" + (cls ? " " + cls : "");
  }
  function showResult(text) {
    if (resultEl) resultEl.textContent = text || "";
  }
  function currentParams() {
    return Object.assign({}, params);
  }
  let applyTimer = null;
  function pushParams() {
    clearTimeout(applyTimer);
    applyTimer = setTimeout(() => {
      if (!running) return;
      raw("cmd_voicefx_set_params", { params: currentParams() }).catch(() => {});
    }, 40);
  }
  function applyStatus(st) {
    if (!st) return;
    running = !!st.running;
    recording = !!st.recording;
    if (toggleBtn) {
      toggleBtn.textContent = running ? "⏹ Остановить" : "▶ Включить";
      toggleBtn.classList.toggle("btn-primary", !running);
    }
    if (recBtn) {
      recBtn.textContent = recording ? "⏹ Остановить запись" : "⏺ Записать";
      recBtn.classList.toggle("btn-primary", recording);
      recBtn.disabled = !running && !recording;
    }
    setStatus(running ? (recording ? "Запись" : "Обработка голоса") : "Выключено", running ? "speaking" : "");
    const lvl = Math.max(0, Math.min(1, Number(st.level) || 0));
    if (meterBar) meterBar.style.width = Math.round(Math.min(100, lvl * 220)) + "%";
    if (st.last_file && resultEl && resultEl.dataset.shown !== st.last_file) {
      resultEl.dataset.shown = st.last_file;
      resultEl.textContent = "Сохранено: " + st.last_file;
    }
    if (recStatus) {
      if (recording) {
        const sec = Math.round((Number(st.recorded_ms) || 0) / 100) / 10;
        recStatus.textContent = "Идёт запись… " + sec.toFixed(1) + " с";
      } else {
        recStatus.textContent = "";
      }
    }
  }
  async function refreshStatus() {
    try { applyStatus(await raw("cmd_voicefx_status")); } catch (_) {}
  }
  function renderPresets() {
    if (!presetsEl) return;
    presetsEl.innerHTML = "";
    const groups = [];
    const byGroup = {};
    (presets || []).forEach((p) => {
      const g = p.group || "Пресеты";
      if (!byGroup[g]) { byGroup[g] = []; groups.push(g); }
      byGroup[g].push(p);
    });
    groups.forEach((g) => {
      const wrap = document.createElement("div");
      wrap.className = "vfx-presets-group";
      const title = document.createElement("div");
      title.className = "vfx-preset-title";
      title.textContent = g;
      wrap.appendChild(title);
      const row = document.createElement("div");
      row.className = "vfx-presets";
      byGroup[g].forEach((p) => {
        const chip = document.createElement("span");
        chip.className = "vfx-preset-chip";
        const b = document.createElement("button");
        b.type = "button";
        b.className = "btn";
        b.dataset.preset = p.id;
        b.textContent = p.name;
        b.addEventListener("click", () => {
          params = readParams(p.params, p.id);
          syncSliders();
          syncPresets();
          pushParams();
          showResult("");
        });
        chip.appendChild(b);
        if (String(p.id).startsWith("user-")) {
          const del = document.createElement("button");
          del.type = "button";
          del.className = "btn vfx-preset-del";
          del.title = "Удалить пресет";
          del.textContent = "×";
          del.addEventListener("click", async (e) => {
            e.stopPropagation();
            try {
              presets = await raw("cmd_voicefx_delete_preset", { id: p.id });
              if (params.preset === p.id) params.preset = "custom";
              renderPresets();
              syncPresets();
              showResult("Голос «" + p.name + "» удалён");
            } catch (err) { showResult(err.message); }
          });
          chip.appendChild(del);
        }
        row.appendChild(chip);
      });
      wrap.appendChild(row);
      presetsEl.appendChild(wrap);
    });
    syncPresets();
  }
  async function loadPresets() {
    try { presets = await raw("cmd_voicefx_presets"); } catch (_) { presets = []; }
    renderPresets();
  }
  Object.keys(sliders).forEach((key) => {
    const s = sliders[key];
    if (!s.el) return;
    s.el.addEventListener("input", () => {
      const v = Number(s.el.value) || 0;
      s.apply(params, v);
      params.preset = "custom";
      if (s.out) s.out.textContent = s.fmt(params[key]);
      syncPresets();
      pushParams();
    });
  });
  if (toggleBtn) toggleBtn.addEventListener("click", async () => {
    if (running) {
      toggleBtn.disabled = true;
      try { applyStatus(await raw("cmd_voicefx_stop")); }
      catch (e) { showResult(e.message); }
      finally { toggleBtn.disabled = false; }
      return;
    }
    toggleBtn.disabled = true;
    showResult("");
    try {
      const st = await raw("cmd_voicefx_start", { params: currentParams(), output: outputMode });
      applyStatus(st);
    } catch (e) {
      setStatus("Ошибка", "");
      showResult("Не удалось включить: " + e.message);
    } finally {
      toggleBtn.disabled = false;
    }
  });
  if (recBtn) recBtn.addEventListener("click", async () => {
    if (recording) {
      try {
        await raw("cmd_voicefx_record_stop");
        await refreshStatus();
      } catch (e) {
        showResult(e.message);
        await refreshStatus();
      }
      return;
    }
    try {
      const st = await raw("cmd_voicefx_record_start");
      applyStatus(st);
    } catch (e) {
      showResult(e.message);
    }
  });
  function loadOutputMode() {
    try {
      const v = localStorage.getItem("dp-vfx-output");
      if (v) outputMode = v;
    } catch (_) {}
  }
  function updateCableUi(list) {
    const cable = (list || []).find((d) => d.is_cable);
    if (cable) vbcableInstalled = true;
    if (vbStatus) {
      vbStatus.textContent = vbcableInstalled
        ? (cable ? "VB-CABLE установлен" : "VB-CABLE установлен (возможно, нужна перезагрузка)")
        : "VB-CABLE не установлен";
      vbStatus.classList.toggle("ok", vbcableInstalled);
    }
    if (vbBtn) vbBtn.disabled = vbcableInstalled || vbBtn.dataset.busy === "1";
  }
  async function loadOutputs() {
    let list = [];
    try { list = await raw("cmd_voicefx_outputs"); } catch (_) { list = []; }
    if (!outSel) return;
    outSel.innerHTML = "";
    const add = (value, text) => {
      const o = document.createElement("option");
      o.value = value;
      o.textContent = text;
      outSel.appendChild(o);
    };
    add("default", "Колонки / наушники по умолчанию");
    (list || []).forEach((d) => {
      add(d.id, (d.is_cable ? "🎛 " : "") + d.name + (d.is_cable ? " — виртуальный кабель (для игр и звонков)" : ""));
    });
    if (!Array.from(outSel.options).some((o) => o.value === outputMode)) outputMode = "default";
    outSel.value = outputMode;
    updateCableUi(list);
  }
  async function refreshVbcable() {
    try {
      const st = await raw("cmd_voicefx_vbcable_status");
      vbcableInstalled = !!st.installed;
      if (vbStatus) {
        vbStatus.textContent = vbcableInstalled
          ? (st.cable_name ? "VB-CABLE установлен: " + st.cable_name : "VB-CABLE установлен")
          : "VB-CABLE не установлен";
        vbStatus.classList.toggle("ok", vbcableInstalled);
      }
      if (vbBtn) vbBtn.disabled = vbcableInstalled || vbBtn.dataset.busy === "1";
    } catch (_) {}
  }
  if (outSel) outSel.addEventListener("change", async () => {
    outputMode = outSel.value || "default";
    try { localStorage.setItem("dp-vfx-output", outputMode); } catch (_) {}
    if (running) {
      try {
        const st = await raw("cmd_voicefx_start", { params: currentParams(), output: outputMode });
        applyStatus(st);
        showResult("");
      } catch (e) {
        showResult("Не удалось переключить вывод: " + e.message);
        await refreshStatus();
      }
    }
  });
  if (vbBtn) vbBtn.addEventListener("click", async () => {
    if (vbBtn.dataset.busy === "1") return;
    vbBtn.dataset.busy = "1";
    vbBtn.disabled = true;
    if (vbMsg) vbMsg.textContent = "Скачиваю официальный пакет VB-CABLE с vb-audio.com, проверяю подпись и запускаю установщик…";
    try {
      const msg = await raw("cmd_voicefx_vbcable_install");
      if (vbMsg) vbMsg.textContent = msg || "Установщик VB-CABLE запущен";
      await loadOutputs();
      await refreshVbcable();
    } catch (e) {
      if (vbMsg) vbMsg.textContent = "Ошибка: " + e.message;
    } finally {
      vbBtn.dataset.busy = "";
      vbBtn.disabled = vbcableInstalled;
    }
  });
  const randomBtn = $("#vfx-random");
  const presetNameInput = $("#vfx-preset-name");
  const savePresetBtn = $("#vfx-preset-save");
  if (randomBtn) randomBtn.addEventListener("click", () => {
    const pool = (presets || []).filter((p) => p.id !== "none" && p.id !== "custom");
    const list = pool.length ? pool : (presets || []);
    if (!list.length) return;
    let idx = Math.floor(Math.random() * list.length);
    if (list.length > 1 && list[idx].id === params.preset) idx = (idx + 1) % list.length;
    const pick = list[idx];
    params = readParams(pick.params, pick.id);
    syncSliders();
    syncPresets();
    pushParams();
    showResult("");
  });
  if (savePresetBtn) savePresetBtn.addEventListener("click", async () => {
    const name = ((presetNameInput && presetNameInput.value) || "").trim();
    if (!name) { showResult("Введите название своего голоса"); if (presetNameInput) presetNameInput.focus(); return; }
    try {
      presets = await raw("cmd_voicefx_save_preset", { name, params: currentParams() });
      const saved = (presets || []).find((x) => String(x.id).startsWith("user-") && x.name === name);
      if (saved) params.preset = saved.id;
      if (presetNameInput) presetNameInput.value = "";
      renderPresets();
      syncPresets();
      showResult("Голос «" + name + "» сохранён");
    } catch (e) { showResult(e.message); }
  });

  // Обработка MP3/WAV-файла
  const dropEl = $("#vfx-drop");
  const filePickBtn = $("#vfx-file-pick");
  const fileStatus = $("#vfx-file-status");
  const fileResult = $("#vfx-file-result");
  const fileNameEl = $("#vfx-file-name");
  const filePlayBtn = $("#vfx-file-play");
  const fileRevealBtn = $("#vfx-file-reveal");
  let processedPath = "";
  let processing = false;
  async function processFile(path) {
    if (!path || processing) return;
    processing = true;
    if (fileStatus) fileStatus.textContent = "Обрабатываю…";
    if (fileResult) fileResult.hidden = true;
    if (filePickBtn) filePickBtn.disabled = true;
    try {
      const res = await raw("cmd_voicefx_process_file", { path, params: currentParams() });
      processedPath = (res && res.path) || "";
      const base = processedPath.split(/[\\/]/).pop() || "";
      if (fileNameEl) fileNameEl.textContent = (res && res.name ? res.name + " → " : "") + base + " · " + Number((res && res.seconds) || 0).toFixed(1) + " с";
      if (fileResult) fileResult.hidden = false;
      if (fileStatus) fileStatus.textContent = "Готово: WAV 24 бит, " + Math.round(Number((res && res.rate) || 0)) + " Гц";
    } catch (e) {
      if (fileStatus) fileStatus.textContent = "Ошибка: " + e.message;
    } finally {
      processing = false;
      if (filePickBtn) filePickBtn.disabled = false;
    }
  }
  if (filePickBtn) filePickBtn.addEventListener("click", async () => {
    try {
      const path = await raw("cmd_voicefx_pick_file");
      if (path) await processFile(path);
    } catch (e) {
      if (fileStatus) fileStatus.textContent = e.message;
    }
  });
  if (filePlayBtn) filePlayBtn.addEventListener("click", async () => {
    if (!processedPath) return;
    try { await raw("cmd_voicefx_play_file", { path: processedPath }); }
    catch (e) { if (fileStatus) fileStatus.textContent = e.message; }
  });
  if (fileRevealBtn) fileRevealBtn.addEventListener("click", async () => {
    if (!processedPath) return;
    try { await raw("cmd_voicefx_reveal_file", { path: processedPath }); }
    catch (e) { if (fileStatus) fileStatus.textContent = e.message; }
  });
  if (dropEl) {
    ["dragenter", "dragover"].forEach((t) => dropEl.addEventListener(t, (e) => { e.preventDefault(); dropEl.classList.add("drag"); }));
    ["dragleave", "drop"].forEach((t) => dropEl.addEventListener(t, (e) => { e.preventDefault(); dropEl.classList.remove("drag"); }));
    dropEl.addEventListener("drop", (e) => {
      const f = e.dataTransfer && e.dataTransfer.files && e.dataTransfer.files[0];
      if (!f) return;
      const p = f.path || "";
      if (/\.(mp3|wav)$/i.test(p)) processFile(p);
      else if (fileStatus) fileStatus.textContent = "Поддерживаются MP3 и WAV";
    });
  }

  async function closeWindow() {
    if (recording) {
      try { await raw("cmd_voicefx_record_stop"); } catch (_) {}
    }
    try { await raw("cmd_voicefx_close"); } catch (_) {}
  }
  const closeBtn = $("#vfx-close");
  if (closeBtn) closeBtn.addEventListener("click", closeWindow);
  window.addEventListener("keydown", (e) => {
    if (e.key === "Escape") closeWindow();
  });
  const ev = window.__TAURI__ && window.__TAURI__.event;
  if (ev && ev.listen) {
    ev.listen("voicefx-focus", () => { refreshStatus(); });
    ev.listen("tauri://drag-enter", () => { if (dropEl) dropEl.classList.add("drag"); });
    ev.listen("tauri://drag-leave", () => { if (dropEl) dropEl.classList.remove("drag"); });
    ev.listen("tauri://drag-drop", (e) => {
      if (dropEl) dropEl.classList.remove("drag");
      const paths = (e && e.payload && e.payload.paths) || [];
      const p = (paths || []).find((x) => /\.(mp3|wav)$/i.test(String(x)));
      if (p) processFile(p);
      else if (paths.length && fileStatus) fileStatus.textContent = "Поддерживаются MP3 и WAV";
    });
  }
  setInterval(() => {
    if (!document.hidden && (running || recording)) refreshStatus();
  }, 150);
  syncSliders();
  loadOutputMode();
  loadPresets();
  loadOutputs();
  refreshVbcable();
  refreshStatus();
}

// ======== AI-АССИСТЕНТ (чат) ========
function initAiChat() {
  const logEl = $("#ai-chat-log");
  if (!logEl) return;
  const inputEl = $("#ai-chat-input");
  const sendBtn = $("#ai-chat-send");
  const clearBtn = $("#ai-chat-clear");
  const agentSel = $("#ai-chat-agent");
  const statusEl = $("#ai-chat-status");
  let history = [];
  let busy = false;

  async function raw(cmd, args) {
    try { return await tauri.core.invoke(cmd, args || {}); }
    catch (e) { throw new Error(typeof e === "string" ? e : (e && e.message) || String(e)); }
  }
  function setStatus(t) { if (statusEl) statusEl.textContent = t || ""; }

  async function refreshAgents() {
    try {
      const r = await raw("cmd_get_settings");
      const s = (r && r.settings) || {};
      if (agentSel) {
        const cur = agentSel.value;
        agentSel.innerHTML = "";
        const first = document.createElement("option");
        first.value = "";
        first.textContent = "Встроенный AI-провайдер";
        agentSel.appendChild(first);
        (s.ai_agents || []).forEach((a) => {
          const o = document.createElement("option");
          o.value = a.id || "";
          o.textContent = a.name || a.id || "Агент";
          agentSel.appendChild(o);
        });
        if (cur && Array.from(agentSel.options).some((o) => o.value === cur)) agentSel.value = cur;
        else if (s.ai_agent) agentSel.value = s.ai_agent;
      }
    } catch (_) {}
  }

  function addMsg(cls, text) {
    const div = document.createElement("div");
    div.className = "ai-chat-msg " + cls;
    div.textContent = text;
    logEl.appendChild(div);
    logEl.scrollTop = logEl.scrollHeight;
    return div;
  }

  async function send() {
    const text = (inputEl && inputEl.value || "").trim();
    if (busy || !text) return;
    busy = true;
    if (sendBtn) sendBtn.disabled = true;
    if (inputEl) inputEl.value = "";
    addMsg("user", text);
    setStatus("Думаю…");
    const pending = addMsg("bot", "…");
    try {
      const ans = await raw("cmd_ai_chat", {
        text: text,
        history: history.slice(-16),
        agent: agentSel ? (agentSel.value || "") : ""
      });
      pending.textContent = ans;
      pending.className = "ai-chat-msg bot";
      history.push({ role: "user", content: text });
      history.push({ role: "assistant", content: ans });
      if (history.length > 32) history = history.slice(-32);
      setStatus("");
    } catch (e) {
      pending.textContent = "Ошибка: " + e.message;
      pending.className = "ai-chat-msg err";
      setStatus("Ошибка");
    } finally {
      busy = false;
      if (sendBtn) sendBtn.disabled = false;
    }
  }

  if (sendBtn) sendBtn.addEventListener("click", send);
  if (inputEl) inputEl.addEventListener("keydown", (e) => {
    if (e.key === "Enter" && !e.shiftKey) { e.preventDefault(); send(); }
  });
  if (clearBtn) clearBtn.addEventListener("click", () => {
    history = [];
    logEl.innerHTML = "";
    setStatus("");
  });
  document.addEventListener("dp-settings-saved", refreshAgents);
  refreshAgents();
}
