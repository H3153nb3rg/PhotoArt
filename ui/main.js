// SPDX-License-Identifier: GPL-3.0-or-later
// PhotoArt Oberfläche: ruft den Rust-Kern über Tauri-Befehle auf.
"use strict";

const T = window.__TAURI__;
const invoke = T.core.invoke;
const $ = (id) => document.getElementById(id);

const MAX_LAYERS = 3;
const IMAGE_EXTENSIONS = ["jpg", "jpeg", "png", "tif", "tiff", "webp"];

const state = {
  styles: [], // { key, label, group }
  layers: [], // { style, weight (0–100) }
  strength: 80,
  color: 0,
  image: null, // Antwort von open_image
  mode: "slider",
  split: 50,
  rendering: false,
  pending: false,
  urls: { before: null, after: null },
  thumbs: {},
};

// ---------- Hilfsfunktionen ----------

function setStatus(text, isError = false) {
  const el = $("status");
  el.textContent = text;
  el.style.color = isError ? "#ff8a80" : "";
}

function setBusy(on) {
  $("busy").classList.toggle("hidden", !on);
}

function toUrl(buffer) {
  return URL.createObjectURL(new Blob([buffer], { type: "image/jpeg" }));
}

function replaceUrl(slot, url) {
  if (state.urls[slot] && state.urls[slot] !== state.urls.before) URL.revokeObjectURL(state.urls[slot]);
  state.urls[slot] = url;
}

function styleLabel(key) {
  return state.styles.find((s) => s.key === key)?.label ?? key;
}

function settings() {
  return {
    layers: state.layers.map((l) => ({ style: l.style, weight: l.weight / 100 })),
    strength: state.strength / 100,
    colorFidelity: state.color / 100,
  };
}

async function showError(err) {
  const msg = String(err);
  setStatus(msg, true);
  try {
    await T.dialog.message(msg, { title: "PhotoArt", kind: "error" });
  } catch (_) {
    /* Dialog nicht verfügbar */
  }
}

// ---------- Stilbibliothek ----------

function renderStyleList() {
  const list = $("style-list");
  list.innerHTML = "";
  const groups = [...new Set(state.styles.map((s) => s.group))];
  for (const group of groups) {
    const title = document.createElement("div");
    title.className = "group-title";
    title.textContent = group;
    list.appendChild(title);
    for (const s of state.styles.filter((x) => x.group === group)) {
      const idx = state.layers.findIndex((l) => l.style === s.key);
      const card = document.createElement("button");
      card.className = "style-card" + (idx >= 0 ? " active" : "");
      card.disabled = !state.image || (idx < 0 && state.layers.length >= MAX_LAYERS);
      card.title = idx >= 0 ? "Klicken zum Entfernen" : "Klicken zum Hinzufügen";
      const thumb = document.createElement("div");
      thumb.className = "thumb";
      if (state.thumbs[s.key]) thumb.style.backgroundImage = `url(${state.thumbs[s.key]})`;
      const name = document.createElement("span");
      name.className = "name";
      name.textContent = s.label;
      card.append(thumb, name);
      if (idx >= 0) {
        const order = document.createElement("span");
        order.className = "order";
        order.textContent = String(idx + 1);
        card.appendChild(order);
      }
      card.addEventListener("click", () => toggleStyle(s.key));
      list.appendChild(card);
    }
  }
}

function toggleStyle(key) {
  const idx = state.layers.findIndex((l) => l.style === key);
  if (idx >= 0) state.layers.splice(idx, 1);
  else if (state.layers.length < MAX_LAYERS) state.layers.push({ style: key, weight: 100 });
  renderStyleList();
  renderMixList();
  requestRender();
}

function renderMixList() {
  const box = $("mix-list");
  box.innerHTML = "";
  if (state.layers.length === 0) {
    box.innerHTML = '<p class="hint">Noch kein Stil gewählt.</p>';
    return;
  }
  const total = state.layers.reduce((a, l) => a + l.weight, 0) || 1;
  state.layers.forEach((layer, i) => {
    const row = document.createElement("div");
    row.className = "mix-row";
    const head = document.createElement("div");
    head.className = "head";
    const label = document.createElement("strong");
    label.textContent = `${i + 1}. ${styleLabel(layer.style)}`;
    const pct = document.createElement("span");
    pct.className = "pct";
    pct.textContent = `${Math.round((layer.weight / total) * 100)} % Anteil`;
    const remove = document.createElement("button");
    remove.className = "remove";
    remove.title = "Entfernen";
    remove.textContent = "×";
    remove.addEventListener("click", () => toggleStyle(layer.style));
    head.append(label, pct, remove);
    const slider = document.createElement("input");
    slider.type = "range";
    slider.min = "0";
    slider.max = "100";
    slider.value = String(layer.weight);
    slider.disabled = state.layers.length < 2;
    slider.title = "Gewicht in der Mischung";
    slider.addEventListener("input", () => {
      layer.weight = Number(slider.value);
      const t = state.layers.reduce((a, l) => a + l.weight, 0) || 1;
      box.querySelectorAll(".pct").forEach((el, j) => {
        el.textContent = `${Math.round((state.layers[j].weight / t) * 100)} % Anteil`;
      });
      requestRender();
    });
    row.append(head, slider);
    box.appendChild(row);
  });
}

async function loadThumbnails(openedName) {
  for (const s of state.styles) {
    try {
      const buf = await invoke("style_thumbnail", { style: s.key });
      if (state.image?.name !== openedName) return; // inzwischen anderes Bild
      if (state.thumbs[s.key]) URL.revokeObjectURL(state.thumbs[s.key]);
      state.thumbs[s.key] = toUrl(buf);
      renderStyleList();
    } catch (err) {
      console.warn("Vorschaubild", s.key, err);
    }
  }
}

// ---------- Bild öffnen ----------

async function chooseAndOpen() {
  const path = await T.dialog.open({
    multiple: false,
    directory: false,
    filters: [{ name: "Bilder", extensions: IMAGE_EXTENSIONS }],
  });
  if (path) await openPath(path);
}

async function openPath(path) {
  setBusy(true);
  setStatus("Lade Bild …");
  try {
    const info = await invoke("open_image", { path });
    const before = toUrl(await invoke("original_preview"));
    if (state.urls.before) URL.revokeObjectURL(state.urls.before);
    if (state.urls.after && state.urls.after !== state.urls.before) URL.revokeObjectURL(state.urls.after);
    state.urls = { before, after: before };
    state.image = info;
    for (const url of Object.values(state.thumbs)) URL.revokeObjectURL(url);
    state.thumbs = {};
    $("img-before").src = before;
    $("img-after").src = before;
    $("empty").classList.add("hidden");
    $("compare").classList.remove("hidden");
    $("btn-export-png").disabled = false;
    $("btn-export-tiff").disabled = false;
    if (state.layers.length === 0) state.layers.push({ style: "watercolor", weight: 100 });
    renderStyleList();
    renderMixList();
    renderInfo();
    layoutCompare();
    setStatus(`${info.name} geöffnet (${info.millis} ms)`);
    await requestRender();
    loadThumbnails(info.name);
  } catch (err) {
    await showError(err);
  } finally {
    setBusy(false);
  }
}

function renderInfo(previewMs) {
  const i = state.image;
  if (!i) return;
  const rows = [
    ["Datei", i.name],
    ["Original", `${i.width} × ${i.height} px`],
    ["Vorschau", `${i.previewWidth} × ${i.previewHeight} px`],
  ];
  if (previewMs !== undefined) rows.push(["Vorschau-Rendering", `${previewMs} ms`]);
  $("info").innerHTML = "";
  for (const [k, v] of rows) {
    const dt = document.createElement("dt");
    dt.textContent = k;
    const dd = document.createElement("dd");
    dd.textContent = v;
    $("info").append(dt, dd);
  }
}

// ---------- Rendering ----------

// Höchstens ein Auftrag gleichzeitig; Änderungen währenddessen werden
// zusammengefasst und danach mit dem neuesten Stand gerechnet.
async function requestRender() {
  if (!state.image) return;
  if (state.rendering) {
    state.pending = true;
    return;
  }
  state.rendering = true;
  setBusy(true);
  try {
    do {
      state.pending = false;
      if (state.layers.length === 0 || state.strength === 0) {
        replaceUrl("after", state.urls.before);
        $("img-after").src = state.urls.before;
        continue;
      }
      const t0 = performance.now();
      const buf = await invoke("render_preview", { settings: settings() });
      const url = toUrl(buf);
      replaceUrl("after", url);
      $("img-after").src = url;
      renderInfo(Math.round(performance.now() - t0));
    } while (state.pending);
  } catch (err) {
    await showError(err);
  } finally {
    state.rendering = false;
    setBusy(false);
  }
}

// ---------- Export ----------

async function exportImage(ext) {
  if (!state.image) return;
  if (state.layers.length === 0) {
    setStatus("Bitte zuerst einen Stil wählen.", true);
    return;
  }
  const stem = state.image.name.replace(/\.[^.]+$/, "");
  const styles = state.layers.map((l) => l.style).join("+");
  let path = await T.dialog.save({
    defaultPath: `${stem}_${styles}.${ext}`,
    filters: [{ name: ext === "png" ? "PNG" : "TIFF (16 Bit)", extensions: ext === "png" ? ["png"] : ["tiff", "tif"] }],
  });
  if (!path) return;
  if (!/\.(png|tiff?)$/i.test(path)) path += `.${ext}`;
  setBusy(true);
  setStatus("Exportiere in voller Auflösung …");
  try {
    const r = await invoke("export_image", { path, settings: settings() });
    setStatus(`Gespeichert: ${r.path} (${r.width} × ${r.height}, ${(r.millis / 1000).toFixed(1)} s)`);
  } catch (err) {
    await showError(err);
  } finally {
    setBusy(false);
  }
}

// ---------- Vergleichsansicht ----------

function layoutCompare() {
  const img = state.image;
  if (!img) return;
  const stage = $("stage");
  const cs = getComputedStyle(stage);
  const availW = stage.clientWidth - parseFloat(cs.paddingLeft) - parseFloat(cs.paddingRight);
  const availH = stage.clientHeight - parseFloat(cs.paddingTop) - parseFloat(cs.paddingBottom);
  const aspect = img.previewWidth / img.previewHeight;
  const gap = 12;
  const side = state.mode === "side";
  const paneW = side ? (availW - gap) / 2 : availW;
  let w = paneW;
  let h = w / aspect;
  if (h > availH) {
    h = availH;
    w = h * aspect;
  }
  const c = $("compare");
  c.style.width = `${Math.floor(side ? w * 2 + gap : w)}px`;
  c.style.height = `${Math.floor(h)}px`;
  applySplit();
}

function applySplit() {
  document.querySelector(".pane-after").style.clipPath = `inset(0 0 0 ${state.split}%)`;
  $("divider").style.left = `${state.split}%`;
}

function setMode(mode) {
  state.mode = mode;
  const c = $("compare");
  c.classList.toggle("side", mode === "side");
  c.classList.toggle("result", mode === "result");
  document.querySelectorAll(".segmented button").forEach((b) => b.classList.toggle("active", b.dataset.mode === mode));
  layoutCompare();
}

function initCompare() {
  const c = $("compare");
  let dragging = false;
  const move = (e) => {
    const r = c.getBoundingClientRect();
    state.split = Math.min(100, Math.max(0, ((e.clientX - r.left) / r.width) * 100));
    applySplit();
  };
  c.addEventListener("pointerdown", (e) => {
    if (state.mode !== "slider") return;
    dragging = true;
    c.setPointerCapture(e.pointerId);
    move(e);
  });
  c.addEventListener("pointermove", (e) => dragging && move(e));
  c.addEventListener("pointerup", () => (dragging = false));
  c.addEventListener("pointercancel", () => (dragging = false));

  document.querySelectorAll(".segmented button").forEach((b) => b.addEventListener("click", () => setMode(b.dataset.mode)));
  new ResizeObserver(layoutCompare).observe($("stage"));

  window.addEventListener("keydown", (e) => {
    if (e.code === "Space" && !e.repeat && state.image) {
      e.preventDefault();
      c.classList.add("peek");
    }
    if ((e.ctrlKey || e.metaKey) && e.key.toLowerCase() === "o") {
      e.preventDefault();
      chooseAndOpen();
    }
  });
  window.addEventListener("keyup", (e) => {
    if (e.code === "Space") c.classList.remove("peek");
  });
  window.addEventListener("blur", () => c.classList.remove("peek"));
}

// ---------- Drag & Drop ----------

async function initDragDrop() {
  const stage = $("stage");
  await T.event.listen("tauri://drag-enter", () => stage.classList.add("dragover"));
  await T.event.listen("tauri://drag-leave", () => stage.classList.remove("dragover"));
  await T.event.listen("tauri://drag-drop", (e) => {
    stage.classList.remove("dragover");
    const path = (e.payload?.paths ?? []).find((p) => IMAGE_EXTENSIONS.some((x) => p.toLowerCase().endsWith("." + x)));
    if (path) openPath(path);
    else setStatus("Bitte eine Bilddatei ablegen (JPEG, PNG, TIFF, WebP).", true);
  });
}

// ---------- Start ----------

function bindSlider(id, outId, key) {
  const input = $(id);
  const out = $(outId);
  input.addEventListener("input", () => {
    state[key] = Number(input.value);
    out.textContent = `${input.value} %`;
    requestRender();
  });
}

async function init() {
  $("btn-open").addEventListener("click", chooseAndOpen);
  $("btn-export-png").addEventListener("click", () => exportImage("png"));
  $("btn-export-tiff").addEventListener("click", () => exportImage("tiff"));
  bindSlider("strength", "out-strength", "strength");
  bindSlider("color", "out-color", "color");
  initCompare();
  try {
    state.styles = await invoke("list_styles");
    renderStyleList();
    await initDragDrop();
    const file = await invoke("startup_file");
    if (file) await openPath(file);
  } catch (err) {
    await showError(err);
  }
}

init();
