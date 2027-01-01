(function () {
  "use strict";
  const grid = document.getElementById("products-grid");
  const errEl = document.getElementById("catalog-error");
  const modal = document.getElementById("buy-modal");
  const form = document.getElementById("order-form");
  const productIdEl = document.getElementById("order-product-id");
  const emailEl = document.getElementById("order-email");
  const deviceField = document.getElementById("order-device-field");
  const deviceLabelEl = document.getElementById("order-device-label");
  const deviceHintEl = document.getElementById("order-device-hint");
  const deviceCodeEl = document.getElementById("order-device-code");
  const nameEl = document.getElementById("order-name");
  const submitBtn = document.getElementById("order-submit");
  const orderErr = document.getElementById("order-error");

  function esc(s) {
    return String(s == null ? "" : s)
      .replace(/&/g, "&amp;").replace(/</g, "&lt;").replace(/>/g, "&gt;")
      .replace(/"/g, "&quot;").replace(/'/g, "&#39;");
  }
  function money(n) {
    return Number(n || 0).toLocaleString("ru-RU");
  }
  function priceHtml(p) {
    return money(p.price_rub) + ' <small>' + esc(p.currency || "RUB") + "</small>";
  }

  function openModal(product) {
    productIdEl.value = product.id;
    document.getElementById("modal-product-name").textContent = product.name;
    document.getElementById("modal-product-tagline").textContent = product.tagline || "";
    document.getElementById("modal-product-price").innerHTML = priceHtml(product);
    const eulaLink = document.getElementById("order-eula-link");
    if (eulaLink) eulaLink.href = product.eula_url || "/legal/eula";
    const isDeskPilot = product.license_kind === "deskpilot";
    const needsDevice = isDeskPilot || (product.license_kind === "wallscape" && Number(product.devices || 1) <= 1);
    if (deviceField) deviceField.hidden = !needsDevice;
    if (deviceLabelEl && needsDevice) {
      deviceLabelEl.textContent = isDeskPilot ? "Код устройства DeskPilot" : "Код устройства WallScape";
    }
    if (deviceHintEl && needsDevice) {
      deviceHintEl.innerHTML = isDeskPilot
        ? "Показан в DeskPilot: «Настройки → Лицензия → Код устройства». Ключ выпускается только с привязкой к этому коду — его нельзя перенести на другой компьютер."
        : 'Показан в WallScape: «Настройки → Лицензия → Код устройства». Нужен до оплаты для тарифа на 1 Mac (для тарифа на 3 устройства не требуется). Установите WallScape (7 дней пробного периода): <a href="https://github.com/AuroraDesk/wallscape-releases/releases/tag/v3.0.4" target="_blank" rel="noopener">скачать с GitHub</a>.';
    }
    if (deviceCodeEl) {
      deviceCodeEl.required = needsDevice;
      deviceCodeEl.value = "";
    }
    orderErr.hidden = true;
    orderErr.textContent = "";
    submitBtn.disabled = false;
    submitBtn.textContent = "Перейти к оплате";
    modal.hidden = false;
    document.body.style.overflow = "hidden";
    setTimeout(() => emailEl.focus(), 30);
  }
  function closeModal() {
    modal.hidden = true;
    document.body.style.overflow = "";
  }
  document.getElementById("modal-close").addEventListener("click", closeModal);
  modal.addEventListener("click", (e) => { if (e.target === modal) closeModal(); });
  document.addEventListener("keydown", (e) => { if (e.key === "Escape" && !modal.hidden) closeModal(); });

  function renderProducts(products) {
    if (!products.length) {
      grid.innerHTML = '<div class="loading">Каталог пока пуст — загляните позже.</div>';
      return;
    }
    grid.innerHTML = "";
    products.forEach((p) => {
      const card = document.createElement("article");
      card.className = "product-card";
      const features = (p.features || []).map((f) => "<li>" + esc(f) + "</li>").join("");
      const icon = p.icon ? '<img class="product-icon" src="' + esc(p.icon) + '" alt="" width="44" height="44" />' : "";
      card.innerHTML =
        (p.badge ? '<span class="badge">' + esc(p.badge) + "</span>" : "") +
        '<div class="product-title-row">' + icon + '<h3 class="product-name">' + esc(p.name) + "</h3></div>" +
        (p.tagline ? '<p class="product-tagline">' + esc(p.tagline) + "</p>" : "") +
        '<p class="product-description">' + esc(p.description) + "</p>" +
        (features ? '<ul class="feature-list">' + features + "</ul>" : "") +
        '<div class="product-foot"><div class="price">' + priceHtml(p) + "</div>" +
        '<button class="btn primary" data-buy="' + esc(p.id) + '">Купить</button></div>';
      card.querySelector("[data-buy]").addEventListener("click", () => openModal(p));
      grid.appendChild(card);
    });
  }

  const requestedProduct = (new URLSearchParams(window.location.search).get("product") || "").trim().toLowerCase();
  function filterProducts(products) {
    if (!requestedProduct) return products;
    return products.filter((p) => String(p.id || "").toLowerCase().startsWith(requestedProduct));
  }
  if (requestedProduct) {
    const note = document.querySelector(".catalog-note");
    if (note) note.textContent = "Показаны только товары выбранного приложения.";
    const h2 = document.querySelector("#products .section-head h2");
    if (h2) h2.textContent = requestedProduct === "deskpilot" ? "DeskPilot" : requestedProduct === "wallscape" ? "WallScape" : "Выбранное приложение";
  }
  fetch("/api/products")
    .then((r) => { if (!r.ok) throw new Error("HTTP " + r.status); return r.json(); })
    .then((data) => renderProducts(filterProducts(data.products || [])))
    .catch((e) => {
      errEl.hidden = false;
      errEl.textContent = "Не удалось загрузить каталог: " + e.message;
      grid.innerHTML = "";
    });

  form.addEventListener("submit", async (e) => {
    e.preventDefault();
    orderErr.hidden = true;
    const email = emailEl.value.trim();
    if (!email) return;
    const deviceCode = deviceCodeEl && deviceField && !deviceField.hidden ? deviceCodeEl.value.trim() : "";
    submitBtn.disabled = true;
    submitBtn.textContent = "Создаём заказ…";
    try {
      const r = await fetch("/api/orders", {
        method: "POST",
        headers: { "Content-Type": "application/json" },
        body: JSON.stringify({ product_id: productIdEl.value, email: email, name: nameEl.value.trim(), device_code: deviceCode }),
      });
      const data = await r.json().catch(() => ({}));
      if (!r.ok) throw new Error(data.error || ("HTTP " + r.status));
      localStorage.setItem("aurora_last_order", JSON.stringify({ order_id: data.order_id, email: email, product: document.getElementById("modal-product-name").textContent }));
      window.location.href = data.payment_url || data.order_url;
    } catch (err) {
      submitBtn.disabled = false;
      submitBtn.textContent = "Перейти к оплате";
      orderErr.hidden = false;
      orderErr.textContent = "Не удалось создать заказ: " + err.message;
    }
  });
})();
