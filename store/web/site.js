(function () {
  "use strict";

  // Кастомный курсор: CSS-стрелка + мягкое кольцо, следящее за указателем.
  try {
    const finePointer = window.matchMedia && window.matchMedia("(pointer: fine)").matches;
    const reduceMotion = window.matchMedia && window.matchMedia("(prefers-reduced-motion: reduce)").matches;
    if (finePointer && !reduceMotion) {
      const ring = document.createElement("div");
      ring.className = "cursor-ring";
      ring.setAttribute("aria-hidden", "true");
      document.body.appendChild(ring);
      let x = window.innerWidth / 2;
      let y = window.innerHeight / 2;
      let visible = false;
      let raf = 0;
      const draw = () => {
        ring.style.transform = "translate3d(" + x + "px," + y + "px,0) translate(-50%,-50%)";
        raf = 0;
      };
      const move = (e) => {
        x = e.clientX;
        y = e.clientY;
        if (!visible) {
          visible = true;
          ring.classList.add("visible");
        }
        if (!raf) raf = requestAnimationFrame(draw);
      };
      document.addEventListener("pointermove", move, { passive: true });
      document.addEventListener("pointerover", (e) => {
        const hit = e.target && e.target.closest && e.target.closest(
          "a, button, .btn, select, summary, .product-card, .doc-card, .info-card, .faq-item, .showcase-card, .contact-card, label"
        );
        ring.classList.toggle("hover", !!hit);
      }, { passive: true });
      document.addEventListener("pointerdown", () => ring.classList.add("down"), { passive: true });
      document.addEventListener("pointerup", () => ring.classList.remove("down"), { passive: true });
      document.documentElement.addEventListener("mouseleave", () => {
        visible = false;
        ring.classList.remove("visible");
      });
      window.addEventListener("blur", () => {
        visible = false;
        ring.classList.remove("visible");
      });
    }
  } catch (_) { /* кастомный курсор не критичен */ }

  // Подсветка активного пункта меню.
  try {
    const normalize = (p) => {
      let s = (p || "/").replace(/\/+$/, "");
      if (!s) s = "/";
      return s.replace(/\.html$/, "") || "/";
    };
    let path = normalize(location.pathname);
    if (path === "/index") path = "/";
    if (path === "/license" || path.startsWith("/legal/")) path = "/documents";
    document.querySelectorAll(".nav a").forEach((a) => {
      try {
        const u = new URL(a.getAttribute("href"), location.origin);
        const p = normalize(u.pathname);
        if (p === path) a.classList.add("active");
      } catch (_) {}
    });
  } catch (_) {}

  // Контакты и ссылки сообщества из /api/site-info.
  fetch("/api/site-info")
    .then((r) => (r.ok ? r.json() : null))
    .then((info) => {
      if (!info) return;
      const setContact = (key, email) => {
        if (!email) return;
        document.querySelectorAll('[data-contact="' + key + '"]').forEach((el) => {
          el.textContent = email;
          if (el.tagName === "A") el.href = "mailto:" + email;
        });
      };
      const setLink = (key, url) => {
        if (!url) return;
        document.querySelectorAll('[data-site-link="' + key + '"]').forEach((el) => {
          el.href = url;
          el.hidden = false;
        });
      };
      setContact("support", info.support_email);
      setContact("developer", info.developer_email);
      setLink("telegram_bot", info.telegram_bot_url);
      setLink("telegram_channel", info.telegram_channel_url);
      setLink("discord", info.discord_url);
      if (info.telegram_channel_url) {
        document.querySelectorAll('[data-social-placeholder="telegram_channel"]').forEach((el) => { el.hidden = true; });
      }
      if (info.discord_url) {
        document.querySelectorAll('[data-social-placeholder="discord"]').forEach((el) => { el.hidden = true; });
      }
    })
    .catch(() => {});
})();
