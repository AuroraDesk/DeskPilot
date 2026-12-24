(function () {
  "use strict";
  const params = new URLSearchParams(location.search);
  const orderId = params.get("order_id") || "";
  const title = document.getElementById("title");
  const subtitle = document.getElementById("subtitle");
  const statusPill = document.getElementById("status-pill");
  const paidBlock = document.getElementById("paid-block");
  const meta = document.getElementById("order-meta");
  const keyBox = document.getElementById("key-box");
  const copyBtn = document.getElementById("copy-key");
  const copyHint = document.getElementById("copy-hint");
  const dl = document.getElementById("download-link");
  const eula = document.getElementById("eula-link");
  const instructions = document.getElementById("instructions");
  const errEl = document.getElementById("error");
  const idLine = document.getElementById("order-id-line");

  if (!orderId) {
    title.textContent = "Заказ не указан";
    subtitle.textContent = "Вернитесь в магазин и оформите заказ.";
    statusPill.style.display = "none";
    return;
  }
  idLine.textContent = "Номер заказа: " + orderId;

  function esc(s) {
    return String(s == null ? "" : s)
      .replace(/&/g, "&amp;").replace(/</g, "&lt;").replace(/>/g, "&gt;")
      .replace(/"/g, "&quot;");
  }
  function money(n) {
    return Number(n || 0).toLocaleString("ru-RU");
  }
  function renderPaid(o) {
    title.textContent = "Спасибо за покупку!";
    subtitle.textContent = "Оплата получена, лицензионный ключ готов.";
    statusPill.textContent = "Оплачен";
    statusPill.classList.add("paid");
    paidBlock.hidden = false;
    meta.innerHTML =
      "<span>Товар</span><span>" + esc(o.product_name) + "</span>" +
      "<span>Email</span><span>" + esc(o.email) + "</span>" +
      "<span>Сумма</span><span>" + money(o.amount_kopecks / 100) + " " + esc(o.currency) + "</span>" +
      "<span>Заказ</span><span>" + esc(o.order_id) + "</span>";
    keyBox.textContent = o.license_key || "";
    dl.href = o.download_url || "#";
    eula.href = o.eula_url || "/legal/eula";
    instructions.textContent = o.instructions || "";
  }
  function poll() {
    fetch("/api/orders/" + encodeURIComponent(orderId))
      .then((r) => {
        if (r.status === 404) throw new Error("Заказ не найден");
        if (!r.ok) throw new Error("HTTP " + r.status);
        return r.json();
      })
      .then((o) => {
        if (o.status === "paid" && o.license_key) {
          renderPaid(o);
          return;
        }
        if (o.status === "failed" || o.status === "canceled") {
          title.textContent = "Оплата не завершена";
          subtitle.textContent = "Заказ " + o.status + ". Оформите новый заказ в магазине.";
          statusPill.textContent = "Не оплачен";
          return;
        }
        setTimeout(poll, 2500);
      })
      .catch((e) => {
        errEl.hidden = false;
        errEl.textContent = "Ошибка проверки статуса: " + e.message;
        setTimeout(poll, 5000);
      });
  }
  copyBtn.addEventListener("click", async () => {
    try {
      await navigator.clipboard.writeText(keyBox.textContent);
      copyHint.textContent = "скопировано";
      setTimeout(() => { copyHint.textContent = ""; }, 2500);
    } catch (_) {
      copyHint.textContent = "выделите ключ и скопируйте вручную";
    }
  });
  poll();
})();
