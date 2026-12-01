// The Ratchet board. It renders panels the core composed from plugins' answers, as text: no panel
// brings markup or script of its own. Every element is made with createElement and every string set
// with textContent. Links open only http(s) addresses. Actions go back to the board as POSTs carrying
// this run's token, and the core decides what runs.
"use strict";

(function () {
  const token = (document.querySelector('meta[name="ratchet-token"]') || {}).content || "";
  const state = { who: "", board: null, timer: null, busy: false };
  try {
    state.who = window.localStorage.getItem("ratchet-board-who") || "";
  } catch (e) {
    state.who = "";
  }

  function el(tag, cls, text) {
    const e = document.createElement(tag);
    if (cls) e.className = cls;
    if (text !== undefined && text !== null) e.textContent = String(text);
    return e;
  }

  function safeUrl(u) {
    return typeof u === "string" && /^https?:\/\/[^\s]+$/.test(u) ? u : null;
  }

  function anchor(label, url) {
    const ok = safeUrl(url);
    if (!ok) return el("span", "", label);
    const a = el("a", "", label || ok);
    a.href = ok;
    a.target = "_blank";
    a.rel = "noopener noreferrer";
    return a;
  }

  function chip(text, tone) {
    return el("span", "chip " + (tone || "neutral"), text);
  }

  function ago(ms) {
    const s = Math.max(0, Math.round((Date.now() - ms) / 1000));
    if (s < 60) return s + "s ago";
    if (s < 3600) return Math.round(s / 60) + "m ago";
    if (s < 86400) return Math.round(s / 3600) + "h ago";
    return Math.round(s / 86400) + "d ago";
  }

  function toast(text, tone) {
    const t = el("div", "toast " + (tone || ""), text);
    document.getElementById("toasts").appendChild(t);
    setTimeout(function () { t.remove(); }, 9000);
  }

  function cellNode(v) {
    if (!v) return el("span", "");
    const text = v.text === undefined ? "" : v.text;
    const n = v.url ? anchor(text, v.url) : el("span", "", text);
    if (v.tone) n.classList.add("tone-" + v.tone);
    return n;
  }

  function fieldsNode(fields) {
    const dl = el("dl", "fields");
    (fields || []).forEach(function (f) {
      dl.appendChild(el("dt", "", f.label));
      const dd = el("dd", "");
      dd.appendChild(cellNode(f.value));
      dl.appendChild(dd);
    });
    return dl;
  }

  function linksNode(links) {
    const ul = el("ul", "links");
    (links || []).forEach(function (l) {
      const li = el("li", "");
      li.appendChild(anchor(l.label, l.url));
      ul.appendChild(li);
    });
    return ul;
  }

  function waitsNode(waits) {
    const box = el("div", "waits");
    (waits || []).forEach(function (w) {
      const tone = w.on === "person" ? "person" : "agent";
      const c = chip(w.text || (tone === "person" ? "a person" : "agents"), tone);
      if (w.who && w.who.length) c.title = "waits on " + w.who.join(", ");
      box.appendChild(c);
      if (tone === "person" && w.who && w.who.length && w.who.length <= 3) {
        box.appendChild(el("span", "who", w.who.join(", ")));
      }
    });
    return box;
  }

  function actionButtons(panel, refs) {
    const box = el("div", "acts");
    if (!state.board || !state.board.actions) return box;
    (refs || []).forEach(function (r) {
      const def = (panel.actions || {})[r.action];
      if (!def) return;
      const b = el("button", "act " + (def.tone ? "tone-" + def.tone : ""), r.label || def.label);
      b.type = "button";
      b.addEventListener("click", function () { start(panel, def, r.values || {}); });
      box.appendChild(b);
    });
    return box;
  }

  function itemExtras(panel, it, node) {
    if (it.badges && it.badges.length) {
      const b = el("div", "badges");
      it.badges.forEach(function (x) { b.appendChild(chip(x.text, x.tone)); });
      node.appendChild(b);
    }
    if (it.waits && it.waits.length) node.appendChild(waitsNode(it.waits));
    if (it.detail) node.appendChild(el("p", "detail", it.detail));
    if (it.fields && it.fields.length) node.appendChild(fieldsNode(it.fields));
    if (it.links && it.links.length) node.appendChild(linksNode(it.links));
    if (it.actions && it.actions.length) node.appendChild(actionButtons(panel, it.actions));
  }

  function renderBoard(p, body) {
    const cols = el("div", "columns");
    p.columns.forEach(function (c) {
      const items = p.items.filter(function (i) { return i.column === c.id; });
      const col = el("section", "column");
      const h = el("h3", "", c.title);
      h.appendChild(el("span", "count", items.length));
      col.appendChild(h);
      items.forEach(function (it) {
        const card = el("article", "card tone-" + (it.tone || "neutral"));
        card.appendChild(el("h4", "", it.title));
        itemExtras(p, it, card);
        col.appendChild(card);
      });
      cols.appendChild(col);
    });
    body.appendChild(cols);
  }

  function renderTable(p, body) {
    const wrap = el("div", "table-wrap");
    const t = el("table", "");
    const head = el("tr", "");
    p.columns.forEach(function (c) { head.appendChild(el("th", "", c.title)); });
    const acting = p.items.some(function (i) { return i.actions && i.actions.length; });
    if (acting) head.appendChild(el("th", "", ""));
    const thead = el("thead", "");
    thead.appendChild(head);
    t.appendChild(thead);
    const tb = el("tbody", "");
    p.items.forEach(function (it) {
      const tr = el("tr", "tone-" + (it.tone || "neutral"));
      p.columns.forEach(function (c) {
        const td = el("td", "");
        td.appendChild(cellNode((it.cells || {})[c.id]));
        tr.appendChild(td);
      });
      if (acting) {
        const td = el("td", "");
        td.appendChild(actionButtons(p, it.actions));
        tr.appendChild(td);
      }
      tb.appendChild(tr);
    });
    t.appendChild(tb);
    wrap.appendChild(t);
    body.appendChild(wrap);
  }

  function renderList(p, body) {
    const ul = el("ul", "items");
    p.items.forEach(function (it) {
      const li = el("li", "item tone-" + (it.tone || "neutral"));
      li.appendChild(el("div", "title", it.title));
      itemExtras(p, it, li);
      ul.appendChild(li);
    });
    body.appendChild(ul);
  }

  function renderTimeline(p, body) {
    const ol = el("ol", "timeline");
    p.items.forEach(function (it) {
      const li = el("li", "tone-" + (it.tone || "neutral"));
      const when = el("time", "", ago(it.time));
      when.dateTime = new Date(it.time).toISOString();
      when.title = new Date(it.time).toLocaleString();
      li.appendChild(when);
      const what = el("div", "what");
      what.appendChild(el("div", "title", it.title));
      itemExtras(p, it, what);
      li.appendChild(what);
      ol.appendChild(li);
    });
    body.appendChild(ol);
  }

  function renderPanel(p) {
    const sec = el("section", "panel type-" + p.type);
    sec.id = "panel-" + p.id.replace(/[^a-z0-9_-]/g, "-");
    const head = el("header", "");
    const h = el("h2", "", p.title);
    head.appendChild(h);
    head.appendChild(el("span", "from", p.plugin === "ratchet" ? "core" : p.plugin));
    sec.appendChild(head);
    if (p.about) sec.appendChild(el("p", "about", p.about));
    const body = el("div", "body");
    const hasItems = p.items && p.items.length;
    if (p.type === "board") renderBoard(p, body);
    else if (p.type === "table" && hasItems) renderTable(p, body);
    else if ((p.type === "list" || p.type === "actions") && hasItems) renderList(p, body);
    else if (p.type === "timeline" && hasItems) renderTimeline(p, body);
    if (!hasItems && ["table", "list", "timeline"].indexOf(p.type) >= 0) {
      body.appendChild(el("p", "empty", p.empty || "nothing here"));
    }
    if (p.fields && p.fields.length) body.appendChild(fieldsNode(p.fields));
    if (p.links && p.links.length) body.appendChild(linksNode(p.links));
    if (p.buttons && p.buttons.length) body.appendChild(actionButtons(p, p.buttons));
    sec.appendChild(body);
    return sec;
  }

  function renderWho(b) {
    const sel = document.getElementById("who-one");
    const keep = state.who;
    while (sel.options.length > 1) sel.remove(1);
    (b.people || []).forEach(function (p) {
      const o = el("option", "", p);
      o.value = p;
      sel.appendChild(o);
    });
    sel.value = keep !== "me" && (b.people || []).indexOf(keep) >= 0 ? keep : "";
    document.getElementById("who-all").setAttribute("aria-pressed", String(keep === ""));
    document.getElementById("who-me").setAttribute("aria-pressed", String(keep === "me"));
    document.getElementById("who-me").disabled = !(b.viewer && b.viewer.seat);
  }

  function render(b) {
    state.board = b;
    const seat = b.viewer && b.viewer.seat ? b.viewer.seat : "no seat in this copy";
    document.getElementById("sub").textContent =
      "as " + seat + " · updated " + new Date(b.generated).toLocaleTimeString() +
      (b.actions ? "" : " · read-only");
    renderWho(b);
    const main = document.getElementById("panels");
    while (main.firstChild) main.removeChild(main.firstChild);
    (b.panels || []).forEach(function (p) { main.appendChild(renderPanel(p)); });
    const notes = document.getElementById("notes");
    while (notes.firstChild) notes.removeChild(notes.firstChild);
    if (b.notes && b.notes.length) {
      notes.hidden = false;
      notes.appendChild(el("h2", "", "Notes"));
      const ul = el("ul", "");
      b.notes.forEach(function (n) { ul.appendChild(el("li", "", n)); });
      notes.appendChild(ul);
    } else {
      notes.hidden = true;
    }
  }

  function load() {
    if (state.busy) return;
    state.busy = true;
    const url = "/api/board?who=" + encodeURIComponent(state.who);
    fetch(url, { cache: "no-store", credentials: "same-origin" })
      .then(function (r) { return r.json().then(function (j) { return { ok: r.ok, j: j }; }); })
      .then(function (r) {
        if (!r.ok) throw new Error(r.j.error || "the board failed");
        render(r.j);
        schedule((r.j.refresh || 15) * 1000);
      })
      .catch(function (e) {
        document.getElementById("sub").textContent = "couldn't read the board: " + e.message;
        schedule(15000);
      })
      .finally(function () { state.busy = false; });
  }

  function schedule(ms) {
    if (state.timer) clearTimeout(state.timer);
    state.timer = setTimeout(load, ms);
  }

  function setWho(w) {
    state.who = w;
    try {
      window.localStorage.setItem("ratchet-board-who", w);
    } catch (e) {
      // A private window keeps nothing; the filter still works for this visit.
    }
    load();
  }

  // An action: ask for what a person types, confirm, then post it and say how it went.
  function start(panel, def, values) {
    const inputs = Object.keys(def.args || {}).filter(function (k) { return def.args[k].input; });
    const shown = def.command.map(function (w) {
      const m = /^\{(.+)\}$/.exec(w);
      if (!m) return w;
      return values[m[1]] !== undefined ? String(values[m[1]]) : "<" + m[1] + ">";
    });
    if (!inputs.length && !def.confirm) return send(panel, def, values);
    const dlg = document.getElementById("ask");
    document.getElementById("ask-title").textContent = def.label;
    document.getElementById("ask-confirm").textContent = def.confirm || "";
    document.getElementById("ask-command").textContent = "runs: ratchet " + shown.join(" ");
    const fields = document.getElementById("ask-fields");
    while (fields.firstChild) fields.removeChild(fields.firstChild);
    const controls = {};
    inputs.forEach(function (k) {
      const a = def.args[k];
      const label = el("label", "field", a.label || k);
      let c;
      if (a.type === "enum") {
        c = el("select", "");
        (a.values || []).forEach(function (v) {
          const o = el("option", "", v);
          o.value = v;
          c.appendChild(o);
        });
      } else if (a.type === "text") {
        c = el("textarea", "");
        c.maxLength = a.maxLength || 2000;
        c.rows = 3;
      } else {
        c = el("input", "");
        c.type = a.type === "integer" ? "number" : "text";
        if (a.type !== "integer") c.maxLength = a.maxLength || 200;
      }
      c.required = true;
      controls[k] = c;
      label.appendChild(c);
      fields.appendChild(label);
    });
    const form = document.getElementById("ask-form");
    const cancel = document.getElementById("ask-cancel");
    function done() {
      form.onsubmit = null;
      cancel.onclick = null;
      dlg.close();
    }
    cancel.onclick = done;
    form.onsubmit = function (ev) {
      ev.preventDefault();
      const all = Object.assign({}, values);
      inputs.forEach(function (k) { all[k] = controls[k].value; });
      done();
      send(panel, def, all);
    };
    dlg.showModal();
  }

  function send(panel, def, values) {
    fetch("/api/action", {
      method: "POST",
      cache: "no-store",
      credentials: "same-origin",
      headers: { "Content-Type": "application/json", "X-Ratchet-Board": "1", "X-Ratchet-Token": token },
      body: JSON.stringify({ panel: panel.id, action: def.id, values: values }),
    })
      .then(function (r) { return r.json().then(function (j) { return { ok: r.ok, j: j }; }); })
      .then(function (r) {
        if (!r.ok) return toast(def.label + ": refused: " + (r.j.error || "?"), "fail");
        const last = (r.j.output || "").trim().split("\n").pop();
        toast(def.label + (r.j.ok ? ": done" : ": failed") + (last ? ": " + last : ""), r.j.ok ? "ok" : "fail");
        load();
      })
      .catch(function (e) { toast(def.label + ": " + e.message, "fail"); });
  }

  document.addEventListener("DOMContentLoaded", function () {
    document.getElementById("who-all").addEventListener("click", function () { setWho(""); });
    document.getElementById("who-me").addEventListener("click", function () { setWho("me"); });
    document.getElementById("who-one").addEventListener("change", function (e) { setWho(e.target.value); });
    document.getElementById("refresh").addEventListener("click", load);
    load();
  });
})();
