// SPDX-License-Identifier: GPL-3.0-or-later
// KI-Veredelung (Render-Stufe 3): Render-Server verbinden, Untermalung
// übermalen lassen, Fortschritt zeigen, Blindtest Stufe 1 gegen KI.
"use strict";

const ki = {
  server: { url: localStorage.getItem("ki.url") || "http://127.0.0.1:8765", token: localStorage.getItem("ki.token") || "" },
  connected: null, // Antwort von ki_connect
  recipes: [],
  style: "",
  styleAuto: true,
  strength: 50,
  form: 60,
  steps: 30,
  edge: 1152,
  source: "untermalung",
  prompt: "",
  running: false,
  cancelRequested: false,
  hasResult: false,
  stale: false,
  view: "stufe1",
  urls: { ki: null, stufe1: null, preview: null },
  previewSeq: 0,
  blind: null, // { order: ["ki","stufe1"] oder umgekehrt }
};

function kiRecipe(key) {
  return ki.recipes.find((r) => r.key === key);
}

function kiAccess() {
  return { url: ki.server.url, token: ki.server.token || null };
}

function kiSetConn(text, cls = "") {
  const el = $("ki-conn");
  el.textContent = text;
  el.className = "ki-conn " + cls;
}

function kiUpdateBadge() {
  const b = $("badge-backend");
  const remote = ki.connected && !ki.connected.local;
  b.classList.toggle("cloud", !!remote);
  if (remote) {
    const host = ki.server.url.replace(/^https?:\/\//, "").replace(/\/.*$/, "");
    b.textContent = `KI: ${host}`;
    b.title = "Für die KI-Veredelung wird das Foto an diesen Render-Server geschickt. Stufe 1 bleibt lokal.";
  } else {
    b.textContent = "Lokal";
    b.title = "Alle Bilder werden auf diesem Rechner verarbeitet";
  }
}

function kiSetOut(id, text) {
  $(id).textContent = text;
}

function kiApplyRecipe() {
  const r = kiRecipe(ki.style);
  if (!r) return;
  ki.strength = Math.round(r.strength * 100);
  ki.form = Math.round(r.form * 100);
  ki.steps = r.steps;
  kiSyncControls();
}

function kiSyncControls() {
  $("ki-strength").value = ki.strength;
  kiSetOut("out-ki-strength", `${ki.strength} %`);
  $("ki-form").value = ki.form;
  kiSetOut("out-ki-form", `${ki.form} %`);
  $("ki-steps").value = ki.steps;
  kiSetOut("out-ki-steps", String(ki.steps));
  $("ki-style").value = ki.style;
  $("ki-edge").value = String(ki.edge);
  $("ki-source").value = ki.source;
}

function kiRenderStyleSelect() {
  const sel = $("ki-style");
  sel.innerHTML = "";
  const focus = ki.recipes.filter((r) => r.focus);
  const rest = ki.recipes.filter((r) => !r.focus);
  const add = (label, list) => {
    if (!list.length) return;
    const g = document.createElement("optgroup");
    g.label = label;
    for (const r of list) {
      const o = document.createElement("option");
      o.value = r.key;
      o.textContent = (r.focus ? "★ " : "") + r.label;
      g.appendChild(o);
    }
    sel.appendChild(g);
  };
  add("Im Prototyp gemessen", focus);
  add("Weitere (experimentell)", rest);
}

function kiFollowLayers() {
  if (!ki.styleAuto || !ki.recipes.length) return;
  const first = state.layers.find((l) => kiRecipe(l.style));
  const key = first ? first.style : ki.recipes.find((r) => r.focus)?.key || ki.recipes[0].key;
  if (key !== ki.style) {
    ki.style = key;
    kiApplyRecipe();
  }
}

async function kiConnect(quiet = false) {
  kiSetConn("Verbinde …");
  try {
    const c = await invoke("ki_connect", { server: kiAccess() });
    ki.connected = c;
    ki.recipes = c.styles;
    kiRenderStyleSelect();
    ki.style = "";
    kiFollowLayers();
    const i = c.info;
    const dev = i.device === "cuda" && i.vramMb ? `GPU, ${(i.vramMb / 1024).toFixed(0)} GB` : i.device;
    const where = c.local ? "auf diesem Rechner" : "im Netz";
    const model = i.backend === "fake" ? "Testmodus ohne Modell" : `${i.model.split("/").pop()} (${dev})`;
    kiSetConn(`Verbunden ${where}: ${model}${i.ready ? "" : ", Modell lädt beim ersten Auftrag"}`, "ok");
    $("ki-controls").classList.remove("disabled");
    $("ki-server").open = false;
    kiLoadTally();
  } catch (err) {
    ki.connected = null;
    $("ki-controls").classList.add("disabled");
    kiSetConn(quiet ? "Kein Render-Server gefunden – Adresse unter „Render-Server“ eintragen" : String(err), "err");
    if (!quiet) $("ki-server").open = true;
  }
  kiUpdateBadge();
}

function kiOptions() {
  return {
    style: ki.style,
    source: ki.source,
    strength: ki.strength / 100,
    form: ki.form / 100,
    steps: ki.steps,
    chaos: state.chaos / 100,
    seed: state.seed,
    promptExtra: ki.prompt,
    longEdge: ki.edge,
  };
}

function kiProgress(text, frac) {
  const box = $("ki-progress");
  box.classList.remove("hidden");
  box.querySelector(".bar").style.width = `${Math.round((frac || 0) * 100)}%`;
  box.querySelector(".label").textContent = text;
}

function kiShowUrl(url) {
  $("img-after").src = url;
}

function kiSetView(view) {
  ki.view = view;
  document.querySelectorAll("#ki-view button").forEach((b) => b.classList.toggle("active", b.dataset.view === view));
  if (view === "ki" && ki.urls.ki) kiShowUrl(ki.urls.ki);
  else kiShowUrl(state.urls.after);
  document.querySelector(".pane-after .tag").textContent = view === "ki" ? "KI" + (ki.stale ? " (alte Einstellungen)" : "") : "Nachher";
}

function kiReplace(slot, url) {
  if (ki.urls[slot]) URL.revokeObjectURL(ki.urls[slot]);
  ki.urls[slot] = url;
}

const sleep = (ms) => new Promise((r) => setTimeout(r, ms));

async function kiRun() {
  if (!state.image || ki.running) return;
  if (!ki.connected) return kiConnect();
  ki.running = true;
  ki.cancelRequested = false;
  ki.previewSeq = 0;
  $("ki-run").classList.add("hidden");
  $("ki-stop").classList.remove("hidden");
  $("ki-blind").disabled = true;
  $("ki-export").disabled = true;
  kiProgress("Untermalung wird gerechnet …", 0);
  const t0 = performance.now();
  try {
    let st = await invoke("ki_start", { server: kiAccess(), settings: settings(), options: kiOptions() });
    $("ki-view").classList.remove("hidden");
    while (true) {
      await sleep(400);
      const p = await invoke("ki_poll");
      st = p.status;
      const secs = ((performance.now() - t0) / 1000).toFixed(0);
      if (st.state === "queued") kiProgress(`Wartet in der Warteschlange (Platz ${st.queuePosition ?? "?"}) · ${secs} s`, 0);
      else if (st.state === "running" && st.steps === 0) kiProgress(`Modell wird geladen … ${secs} s`, 0);
      else if (st.state === "running") kiProgress(`Schritt ${st.step} von ${st.steps} · ${secs} s`, st.step / st.steps);
      if (st.state === "running" && st.previewSeq > ki.previewSeq) {
        ki.previewSeq = st.previewSeq;
        const buf = await invoke("ki_preview");
        if (buf.byteLength) {
          kiReplace("preview", toUrl(buf));
          ki.view = "ki";
          kiShowUrl(ki.urls.preview);
        }
      }
      if (p.ready || ["failed", "cancelled"].includes(st.state)) break;
    }
    if (st.state === "failed") throw new Error(st.error || "KI-Rendering fehlgeschlagen");
    if (st.state === "cancelled") {
      kiProgress("Abgebrochen", 0);
      kiSetView(ki.hasResult ? ki.view : "stufe1");
      return;
    }
    kiReplace("ki", toUrl(await invoke("ki_image", { which: "ki" })));
    kiReplace("stufe1", toUrl(await invoke("ki_image", { which: "stufe1" })));
    ki.hasResult = true;
    ki.stale = false;
    kiSetView("ki");
    const ms = st.stats?.millis ?? st.elapsedMs;
    const vram = st.stats?.peakVramMb ? ` · ${(st.stats.peakVramMb / 1024).toFixed(1)} GB Grafikspeicher` : "";
    kiProgress(`Fertig: ${st.width} × ${st.height} px in ${(ms / 1000).toFixed(1)} s${vram}`, 1);
    setStatus(`KI-Ergebnis ${kiRecipe(ki.style)?.label ?? ki.style}: ${(ms / 1000).toFixed(1)} s`);
    $("ki-blind").disabled = false;
    $("ki-export").disabled = false;
  } catch (err) {
    kiProgress("Fehler", 0);
    await showError(err);
    kiSetView(ki.hasResult ? "ki" : "stufe1");
  } finally {
    ki.running = false;
    $("ki-run").classList.remove("hidden");
    $("ki-stop").classList.add("hidden");
  }
}

async function kiStop() {
  ki.cancelRequested = true;
  kiProgress("Breche ab …", 0);
  try {
    await invoke("ki_cancel");
  } catch (err) {
    await showError(err);
  }
}

async function kiExport(ext) {
  const stem = state.image.name.replace(/\.[^.]+$/, "");
  let path = await T.dialog.save({
    defaultPath: `${stem}_${ki.style}_ki.${ext}`,
    filters: [{ name: ext === "png" ? "PNG" : "TIFF (16 Bit)", extensions: ext === "png" ? ["png"] : ["tiff", "tif"] }],
  });
  if (!path) return;
  if (!/\.(png|tiff?)$/i.test(path)) path += `.${ext}`;
  try {
    const r = await invoke("ki_export", { path });
    setStatus(`KI-Ergebnis gespeichert: ${r.path} (${r.width} × ${r.height})`);
  } catch (err) {
    await showError(err);
  }
}

// ---------- Blindtest ----------

function kiTallyHtml(styles) {
  const keys = Object.keys(styles);
  if (!keys.length) return "";
  let html = "<table><tr><th>Blindtest</th><th>KI</th><th>Stufe 1</th><th>gleich</th><th>Form ✗</th></tr>";
  for (const k of keys) {
    const t = styles[k];
    const n = t.ki + t.stufe1 + t.gleich;
    const share = n ? Math.round((t.ki / n) * 100) : 0;
    const label = kiRecipe(k)?.label ?? k;
    html += `<tr><td>${label}</td><td class="${share >= 70 ? "win" : ""}">${t.ki} (${share} %)</td><td>${t.stufe1}</td><td>${t.gleich}</td><td>${t.formDefect}</td></tr>`;
  }
  return html + "</table><small>Ziel: KI gewinnt ≥ 70 % bei mindestens 10 Fotos je Stil.</small>";
}

async function kiLoadTally() {
  try {
    const s = await invoke("ki_votes");
    $("ki-tally").innerHTML = kiTallyHtml(s.styles);
    $("ki-tally").title = `Gespeichert in ${s.file}`;
  } catch (_) {
    /* noch keine Auswertung */
  }
}

function kiBlindOpen() {
  if (!ki.hasResult) return;
  const order = Math.random() < 0.5 ? ["ki", "stufe1"] : ["stufe1", "ki"];
  ki.blind = { order, voted: false };
  $("blind-a").src = ki.urls[order[0]];
  $("blind-b").src = ki.urls[order[1]];
  $("blind-a-tag").textContent = "";
  $("blind-b-tag").textContent = "";
  $("blind-defect").checked = false;
  $("blind-result").textContent = "";
  document.querySelectorAll("[data-vote]").forEach((b) => (b.disabled = false));
  $("blind").classList.remove("hidden");
}

async function kiBlindVote(choice) {
  if (!ki.blind || ki.blind.voted) return;
  ki.blind.voted = true;
  const { order } = ki.blind;
  const winner = choice === "gleich" ? "gleich" : order[choice === "a" ? 0 : 1];
  const name = (k) => (k === "ki" ? "KI" : "Stufe 1");
  $("blind-a-tag").textContent = `= ${name(order[0])}`;
  $("blind-b-tag").textContent = `= ${name(order[1])}`;
  document.querySelectorAll("[data-vote]").forEach((b) => (b.disabled = true));
  try {
    const s = await invoke("ki_vote", { vote: { winner, formDefect: $("blind-defect").checked, image: state.image?.name ?? "" } });
    const t = s.styles[ki.style];
    const n = t.ki + t.stufe1 + t.gleich;
    $("blind-result").textContent =
      `Gewählt: ${winner === "gleich" ? "gleich gut" : name(winner)}. ` +
      `${kiRecipe(ki.style)?.label ?? ki.style} bisher: KI ${t.ki} von ${n} (${Math.round((t.ki / n) * 100)} %).`;
    $("ki-tally").innerHTML = kiTallyHtml(s.styles);
  } catch (err) {
    await showError(err);
  }
}

// ---------- Hooks aus main.js ----------

window.kiOnStage1 = () => {
  kiFollowLayers();
  if (ki.hasResult) {
    ki.stale = true;
    if (!ki.running) kiSetView("stufe1");
  }
};

window.kiOnOpen = () => {
  ki.hasResult = false;
  ki.stale = false;
  ki.view = "stufe1";
  $("ki-view").classList.add("hidden");
  $("ki-progress").classList.add("hidden");
  $("ki-blind").disabled = true;
  $("ki-export").disabled = true;
};

window.kiShowing = () => ki.hasResult && ki.view === "ki";
window.kiExport = kiExport;

// ---------- Start ----------

function kiBind(id, outId, key, fmt) {
  $(id).addEventListener("input", (e) => {
    ki[key] = Number(e.target.value);
    $(outId).textContent = fmt(ki[key]);
  });
}

function kiInit() {
  $("ki-url").value = ki.server.url;
  $("ki-token").value = ki.server.token;
  $("ki-connect").addEventListener("click", () => {
    ki.server.url = $("ki-url").value.trim() || "http://127.0.0.1:8765";
    ki.server.token = $("ki-token").value.trim();
    localStorage.setItem("ki.url", ki.server.url);
    localStorage.setItem("ki.token", ki.server.token);
    kiConnect();
  });
  $("ki-style").addEventListener("change", (e) => {
    ki.style = e.target.value;
    ki.styleAuto = false;
    kiApplyRecipe();
  });
  kiBind("ki-strength", "out-ki-strength", "strength", (v) => `${v} %`);
  kiBind("ki-form", "out-ki-form", "form", (v) => `${v} %`);
  kiBind("ki-steps", "out-ki-steps", "steps", (v) => String(v));
  $("ki-edge").addEventListener("change", (e) => (ki.edge = Number(e.target.value)));
  $("ki-source").addEventListener("change", (e) => (ki.source = e.target.value));
  $("ki-prompt").addEventListener("input", (e) => (ki.prompt = e.target.value));
  $("ki-reset").addEventListener("click", kiApplyRecipe);
  $("ki-run").addEventListener("click", kiRun);
  $("ki-stop").addEventListener("click", kiStop);
  $("ki-export").addEventListener("click", () => kiExport("png"));
  $("ki-blind").addEventListener("click", kiBlindOpen);
  $("blind-close").addEventListener("click", () => $("blind").classList.add("hidden"));
  document.querySelectorAll("[data-vote]").forEach((b) => b.addEventListener("click", () => kiBlindVote(b.dataset.vote)));
  document.querySelectorAll("#ki-view button").forEach((b) =>
    b.addEventListener("click", () => {
      if (b.dataset.view === "ki" && !ki.urls.ki) return;
      kiSetView(b.dataset.view);
    }),
  );
  window.addEventListener("keydown", (e) => {
    if ($("blind").classList.contains("hidden")) return;
    if (e.key === "Escape") $("blind").classList.add("hidden");
    if (e.key.toLowerCase() === "a") kiBlindVote("a");
    if (e.key.toLowerCase() === "b") kiBlindVote("b");
  });
  kiSyncControls();
  kiConnect(true);
}

kiInit();
