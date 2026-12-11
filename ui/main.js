// SPDX-License-Identifier: GPL-3.0-or-later
// PhotoArt Oberfläche: ruft den Rust-Kern über Tauri-Befehle auf.
"use strict";

const T = window.__TAURI__;
const invoke = T.core.invoke;
const $ = (id) => document.getElementById(id);

const MAX_LAYERS = 3;
const IMAGE_EXTENSIONS = ["jpg", "jpeg", "png", "tif", "tiff", "webp"];

const state = {
  styles: [], // Stilkatalog: { key, label, group, description, params, substrate, tone }
  substrates: [], // { key, label }
  tones: [], // { name, rgb }
  layers: [], // { style, weight (0–100), params: { key: wert }, open }
  substrate: { kind: "", tone: "", custom: "#f5f0e3", relief: 60 },
  strength: 100,
  color: 0,
  chaos: 0,
  seed: 0,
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

function styleDef(key) {
  return state.styles.find((s) => s.key === key);
}

function styleLabel(key) {
  return styleDef(key)?.label ?? key;
}

function hexToRgb(hex) {
  const n = parseInt(hex.slice(1), 16);
  return [(n >> 16) & 255, (n >> 8) & 255, n & 255].map((v) => v / 255);
}

function substrateSettings() {
  const sub = state.substrate;
  let tone = null;
  if (sub.tone === "custom") tone = hexToRgb(sub.custom);
  else if (sub.tone !== "") tone = state.tones[Number(sub.tone)].rgb;
  return { kind: sub.kind || null, tone, relief: sub.relief / 100 };
}

function settings() {
  return {
    layers: state.layers.map((l) => ({ style: l.style, weight: l.weight / 100, params: { ...l.params } })),
    strength: state.strength / 100,
    colorFidelity: state.color / 100,
    substrate: substrateSettings(),
    chaos: state.chaos / 100,
    seed: state.seed,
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
      card.title = `${s.description}\n${idx >= 0 ? "Klicken zum Entfernen" : "Klicken zum Hinzufügen"}`;
      const thumb = document.createElement("div");
      thumb.className = "thumb";
      if (state.thumbs[s.key]) thumb.style.backgroundImage = `url(${state.thumbs[s.key]})`;
      const text = document.createElement("span");
      text.className = "text";
      const name = document.createElement("span");
      name.className = "name";
      name.textContent = s.label;
      const desc = document.createElement("span");
      desc.className = "desc";
      desc.textContent = s.description;
      text.append(name, desc);
      card.append(thumb, text);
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
  else if (state.layers.length < MAX_LAYERS) state.layers.push(newLayer(key));
  renderStyleList();
  renderMixList();
  renderSubstrateControls();
  requestRender();
}

function newLayer(key) {
  return { style: key, weight: 100, params: {}, open: state.layers.length === 0 };
}

function updateShares(box) {
  const t = state.layers.reduce((a, l) => a + l.weight, 0) || 1;
  box.querySelectorAll(".pct").forEach((el, j) => {
    el.textContent = state.layers.length > 1 ? `${Math.round((state.layers[j].weight / t) * 100)} % Anteil` : "";
  });
}

function paramControl(layer, spec) {
  const wrap = document.createElement("label");
  wrap.className = "param";
  wrap.dataset.key = spec.key;
  wrap.title = spec.hint;
  const head = document.createElement("span");
  const name = document.createElement("span");
  name.textContent = spec.label;
  head.appendChild(name);
  wrap.appendChild(head);
  const value = layer.params[spec.key] ?? spec.default;
  if (spec.kind === "choice") {
    const select = document.createElement("select");
    spec.options.forEach((o, i) => {
      const opt = document.createElement("option");
      opt.value = String(i);
      opt.textContent = o;
      select.appendChild(opt);
    });
    select.value = String(value);
    select.addEventListener("change", () => {
      layer.params[spec.key] = Number(select.value);
      if (spec.key === "direction") syncAngle(wrap.parentElement, spec, Number(select.value));
      requestRender();
    });
    wrap.appendChild(select);
  } else {
    const out = document.createElement("output");
    out.textContent = String(value);
    head.appendChild(out);
    const input = document.createElement("input");
    input.type = "range";
    input.min = String(spec.min);
    input.max = String(spec.max);
    input.step = String(spec.step);
    input.value = String(value);
    input.addEventListener("input", () => {
      layer.params[spec.key] = Number(input.value);
      out.textContent = input.value;
      requestRender();
    });
    wrap.appendChild(input);
  }
  return wrap;
}

// Der Winkelregler gilt nur für Strichführungen mit Winkel.
function syncAngle(container, dirSpec, value) {
  const angle = container?.querySelector('.param[data-key="angle"]');
  if (angle) angle.classList.toggle("hidden", !dirSpec.options[value]?.includes("Winkel"));
}

function renderMixList() {
  const box = $("mix-list");
  box.innerHTML = "";
  if (state.layers.length === 0) {
    box.innerHTML = '<p class="hint">Noch kein Stil gewählt.</p>';
    return;
  }
  state.layers.forEach((layer, i) => {
    const def = styleDef(layer.style);
    const row = document.createElement("div");
    row.className = "mix-row";
    const head = document.createElement("div");
    head.className = "head";
    const label = document.createElement("strong");
    label.textContent = `${i + 1}. ${styleLabel(layer.style)}`;
    const pct = document.createElement("span");
    pct.className = "pct";
    const remove = document.createElement("button");
    remove.className = "remove";
    remove.title = "Entfernen";
    remove.textContent = "×";
    remove.addEventListener("click", () => toggleStyle(layer.style));
    head.append(label, pct, remove);
    row.appendChild(head);
    if (state.layers.length > 1) {
      const wl = document.createElement("div");
      wl.className = "weight-label";
      wl.textContent = "Gewicht in der Mischung";
      const slider = document.createElement("input");
      slider.type = "range";
      slider.min = "0";
      slider.max = "100";
      slider.value = String(layer.weight);
      slider.addEventListener("input", () => {
        layer.weight = Number(slider.value);
        updateShares(box);
        requestRender();
      });
      row.append(wl, slider);
    }
    if (def?.params?.length) {
      const details = document.createElement("details");
      details.open = !!layer.open;
      details.addEventListener("toggle", () => (layer.open = details.open));
      const summary = document.createElement("summary");
      summary.textContent = `Regler (${def.params.length})`;
      details.appendChild(summary);
      for (const spec of def.params) details.appendChild(paramControl(layer, spec));
      const dir = def.params.find((p) => p.key === "direction");
      if (dir) syncAngle(details, dir, layer.params.direction ?? dir.default);
      const reset = document.createElement("button");
      reset.className = "reset";
      reset.textContent = "Auf Standard zurücksetzen";
      reset.addEventListener("click", () => {
        layer.params = {};
        layer.open = true;
        renderMixList();
        requestRender();
      });
      details.appendChild(reset);
      row.appendChild(details);
    }
    box.appendChild(row);
  });
  updateShares(box);
}

// ---------- Malgrund ----------

function renderSubstrateControls() {
  const first = styleDef(state.layers[0]?.style);
  const sel = $("substrate");
  const autoKind = state.substrates.find((x) => x.key === first?.substrate)?.label;
  sel.innerHTML = "";
  const auto = document.createElement("option");
  auto.value = "";
  auto.textContent = autoKind ? `Passend zum Stil (${autoKind})` : "Passend zum Stil";
  sel.appendChild(auto);
  for (const k of state.substrates) {
    const o = document.createElement("option");
    o.value = k.key;
    o.textContent = k.label;
    sel.appendChild(o);
  }
  sel.value = state.substrate.kind;

  const tone = $("tone");
  const autoTone = first ? state.tones[first.tone]?.name : null;
  tone.innerHTML = "";
  const ta = document.createElement("option");
  ta.value = "";
  ta.textContent = autoTone ? `Passend zum Stil (${autoTone})` : "Passend zum Stil";
  tone.appendChild(ta);
  state.tones.forEach((t, i) => {
    const o = document.createElement("option");
    o.value = String(i);
    o.textContent = t.name;
    tone.appendChild(o);
  });
  const custom = document.createElement("option");
  custom.value = "custom";
  custom.textContent = "Eigener Farbton …";
  tone.appendChild(custom);
  tone.value = state.substrate.tone;
  $("tone-custom").classList.toggle("hidden", state.substrate.tone !== "custom");
}

function initSubstrateControls() {
  $("substrate").addEventListener("change", (e) => {
    state.substrate.kind = e.target.value;
    requestRender();
  });
  $("tone").addEventListener("change", (e) => {
    state.substrate.tone = e.target.value;
    $("tone-custom").classList.toggle("hidden", e.target.value !== "custom");
    requestRender();
  });
  $("tone-custom").addEventListener("input", (e) => {
    state.substrate.custom = e.target.value;
    requestRender();
  });
  $("relief").addEventListener("input", (e) => {
    state.substrate.relief = Number(e.target.value);
    $("out-relief").textContent = `${e.target.value} %`;
    requestRender();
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
    if (state.layers.length === 0) state.layers.push(newLayer("watercolor"));
    window.kiOnOpen?.();
    renderStyleList();
    renderMixList();
    renderSubstrateControls();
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
      window.kiOnStage1?.();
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
  if (window.kiShowing?.()) return window.kiExport(ext);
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
  bindSlider("chaos", "out-chaos", "chaos");
  $("btn-variant").addEventListener("click", () => {
    state.seed += 1;
    $("out-seed").textContent = String(state.seed + 1);
    requestRender();
  });
  initSubstrateControls();
  initCompare();
  try {
    const catalog = await invoke("catalog");
    state.styles = catalog.styles;
    state.substrates = catalog.substrates;
    state.tones = catalog.tones;
    renderStyleList();
    renderSubstrateControls();
    await initDragDrop();
    const file = await invoke("startup_file");
    if (file) await openPath(file);
  } catch (err) {
    await showError(err);
  }
}

init();
