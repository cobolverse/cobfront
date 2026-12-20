// The cobfront site: a playground and two live demos, all run by the real parser
// (cobfront.wasm, built from web/wasm). No frameworks, no network after load.
import { loadCobfront } from "./cobfront.js";

const $ = (s, el = document) => el.querySelector(s);
const esc = (s) => String(s).replace(/[&<>"]/g, (c) => ({ "&": "&amp;", "<": "&lt;", ">": "&gt;", '"': "&quot;" }[c]));

const state = {
  examples: [],
  example: null,
  path: "prog.cbl",
  source: "",
  books: {},          // name -> text
  tab: "",            // "" is the program, otherwise a copybook name
  format: "",
  ext: "",
  reply: null,
  view: "ast",
  focus: null,        // {file, line}
};
let run = null;

// ---------- COBOL highlighting (display only; the parser is the authority) ----------
const KEYWORDS = new Set(`ACCEPT ACCESS ADD ADVANCING AFTER ALL ALPHABETIC ALSO ALTER AND ANY ARE AREA ASCENDING ASSIGN AT AUTHOR
BEFORE BINARY BLANK BLOCK BY CALL CANCEL CHARACTER CHARACTERS CLASS CLOSE CODE COMP COMP-1 COMP-2 COMP-3 COMP-4 COMP-5
COMPUTATIONAL COMPUTE CONFIGURATION CONTAINS CONTENT CONTINUE CONVERTING COPY CORR CORRESPONDING COUNT CURRENCY DATA
DATE-WRITTEN DECIMAL-POINT DECLARATIVES DELETE DELIMITED DELIMITER DEPENDING DESCENDING DISPLAY DIVIDE DIVISION DOWN
DYNAMIC ELSE END END-ADD END-CALL END-COMPUTE END-DELETE END-DIVIDE END-EVALUATE END-IF END-MULTIPLY END-PERFORM END-READ
END-RETURN END-REWRITE END-SEARCH END-START END-STRING END-SUBTRACT END-UNSTRING END-WRITE ENTRY ENVIRONMENT EQUAL ERROR
EVALUATE EXCEPTION EXIT EXTEND EXTERNAL FALSE FD FILE FILE-CONTROL FILLER FIRST FOR FROM FUNCTION GIVING GLOBAL GO GOBACK
GREATER GROUP IDENTIFICATION IF IN INDEX INDEXED INITIAL INITIALIZE INPUT INPUT-OUTPUT INSPECT INTO INVALID IS JUST
JUSTIFIED KEY LABEL LEADING LESS LINE LINKAGE LOCAL-STORAGE LOW-VALUE LOW-VALUES HIGH-VALUE HIGH-VALUES MERGE MODE MOVE
MULTIPLY NEXT NOT NUMERIC OCCURS OF OFF ON OPEN OPTIONAL OR ORGANIZATION OTHER OUTPUT OVERFLOW PACKED-DECIMAL PERFORM PIC
PICTURE POINTER PROCEDURE PROGRAM PROGRAM-ID QUOTE QUOTES RANDOM READ RECORD RECORDING RECORDS REDEFINES REFERENCE
RELATIVE RELEASE REMAINDER RENAMES REPLACE REPLACING RETURN RETURNING REWRITE ROUNDED RUN SEARCH SECTION SELECT SENTENCE
SEPARATE SEQUENTIAL SET SIGN SIZE SORT SOURCE SOURCE-COMPUTER SPACE SPACES SPECIAL-NAMES STANDARD START STATUS STOP
STRING SUBTRACT SUPPRESS TALLYING TEST THAN THEN THROUGH THRU TIMES TO TRAILING TRUE UNSTRING UNTIL UP UPON USAGE USING
VALUE VALUES VARYING WHEN WITH WORKING-STORAGE WRITE ZERO ZEROES ZEROS OBJECT-COMPUTER FORMAT FREE FIXED`.split(/\s+/));

function guessFixed(text) {
  if (/^\s*>>\s*SOURCE\s+(FORMAT\s+)?(IS\s+)?FREE/im.test(text.slice(0, 400))) return false;
  const lines = text.split("\n").filter((l) => l.trim());
  if (!lines.length) return true;
  return lines.filter((l) => /^.{6}[ *\/\-dD]/.test(l) || /^\s{7}/.test(l)).length >= lines.length * 0.6;
}

function hlCode(s) {
  let out = "", i = 0;
  while (i < s.length) {
    const c = s[i];
    if (c === "*" && s[i + 1] === ">") { out += `<span class="c">${esc(s.slice(i))}</span>`; break; }
    if (c === '"' || c === "'") {
      let j = i + 1;
      while (j < s.length && s[j] !== c) j++;
      out += `<span class="s">${esc(s.slice(i, j + 1))}</span>`; i = j + 1; continue;
    }
    const m = /^[A-Za-z0-9][A-Za-z0-9\-_]*/.exec(s.slice(i));
    if (m) {
      const w = m[0], up = w.toUpperCase();
      if (/^\d+$/.test(w)) out += `<span class="n">${w}</span>`;
      else if (KEYWORDS.has(up)) out += `<span class="k">${esc(w)}</span>`;
      else out += esc(w);
      i += w.length; continue;
    }
    out += esc(c); i++;
  }
  return out;
}

function highlight(text, fixed) {
  return text.split("\n").map((line) => {
    if (fixed && !/^\s*>>/.test(line) && line.length > 6) {
      const seq = line.slice(0, 6), ind = line[6] || "", body = line.slice(7, 72), tail = line.slice(72);
      let h = `<span class="seq">${esc(seq)}</span>`;
      if (ind === "*" || ind === "/") return h + `<span class="c">${esc(line.slice(6, 72))}</span><span class="seq">${esc(tail)}</span>`;
      h += ind === "-" || ind === "D" || ind === "d" ? `<span class="d">${esc(ind)}</span>` : esc(ind);
      return h + hlCode(body) + `<span class="seq">${esc(tail)}</span>`;
    }
    if (/^\s*>>/.test(line)) return `<span class="d">${esc(line)}</span>`;
    return hlCode(line);
  });
}

// ---------- editor ----------
const ta = $("#src"), hl = $("#hl"), gutter = $("#gutter"), editor = $("#editor");

function currentText() { return state.tab ? state.books[state.tab] ?? "" : state.source; }
function currentFileIndex() {
  const files = state.reply?.files || [];
  if (!state.tab) return 0;
  const up = state.tab.toUpperCase();
  const stripped = up.replace(/\.(CPY|COPY|CBL|COB)$/, "");
  const base = stripped.split("/").pop();
  return files.findIndex((f, i) => i > 0 && [up, stripped, base, up.split("/").pop()].includes(f.toUpperCase()));
}

function paintEditor() {
  const text = currentText();
  const fixed = state.format ? state.format !== "free" : guessFixed(state.tab ? state.source : text) ;
  const lines = highlight(text, fixed);
  const fi = currentFileIndex();
  const errs = new Map();
  for (const d of state.reply?.diagnostics || []) {
    if (d.pos.file === fi) errs.set(d.pos.line, d.severity === "error" ? "err" : (errs.get(d.pos.line) || "warn"));
  }
  const focusLine = state.focus && state.focus.file === fi ? state.focus.line : -1;
  hl.innerHTML = lines.map((h, i) => {
    let cls = [];
    if (i + 1 === focusLine) cls.push("line-focus");
    if (errs.get(i + 1) === "err") cls.push("line-err");
    return cls.length ? `<span class="${cls.join(" ")}">${h || " "}</span>` : h;
  }).join("\n") + "\n";
  gutter.innerHTML = lines.map((_, i) => {
    const n = i + 1, c = [errs.get(n) || "", n === focusLine ? "focus" : ""].join(" ").trim();
    return `<div${c ? ` class="${c}"` : ""}>${n}</div>`;
  }).join("");
  ta.style.height = "0";
  ta.style.height = Math.max(ta.scrollHeight, editor.clientHeight) + "px";
}

function renderSrcTabs() {
  const tabs = $("#src-tabs");
  const names = ["", ...Object.keys(state.books)];
  tabs.innerHTML = names.map((n) => {
    const label = n || state.path;
    const close = n ? `<span class="x" data-close="${esc(n)}" title="Remove this copybook">&times;</span>` : "";
    return `<button data-tab="${esc(n)}" class="${n === state.tab ? "on" : ""}">${esc(label)}${n ? "" : ""}${close}</button>`;
  }).join("");
  const ex = state.example;
  $("#src-origin").innerHTML = ex
    ? `from <a href="https://github.com/cobolverse/cobfront/blob/main/${esc(ex.from)}">${esc(ex.from)}</a>`
    : "your program";
}

$("#src-tabs").addEventListener("click", (e) => {
  const close = e.target.closest("[data-close]");
  if (close) {
    delete state.books[close.dataset.close];
    if (state.tab === close.dataset.close) state.tab = "";
    renderSrcTabs(); openTab(state.tab); schedule(); return;
  }
  const b = e.target.closest("[data-tab]");
  if (b) openTab(b.dataset.tab);
});

function openTab(name) {
  state.tab = name;
  ta.value = currentText();
  renderSrcTabs();
  paintEditor();
}

$("#add-book").addEventListener("click", () => {
  const name = (window.prompt("Copybook name (as written after COPY):", "MYBOOK") || "").trim();
  if (!name) return;
  if (!(name in state.books)) state.books[name] = "       01  NEW-ITEM  PIC X(10).\n";
  state.example = null;
  openTab(name); schedule();
});

ta.addEventListener("input", () => {
  if (state.tab) state.books[state.tab] = ta.value; else state.source = ta.value;
  state.focus = null;
  paintEditor(); schedule();
});
ta.addEventListener("keydown", (e) => {
  if (e.key === "Tab" && !e.ctrlKey && !e.metaKey) {
    e.preventDefault();
    const s = ta.selectionStart;
    ta.setRangeText("    ", s, ta.selectionEnd, "end");
    ta.dispatchEvent(new Event("input"));
  }
});

function focusSource(pos) {
  if (!pos) return;
  const files = state.reply?.files || [];
  let tab = "";
  if (pos.file > 0) {
    const f = (files[pos.file] || "").toUpperCase();
    tab = Object.keys(state.books).find((n) => {
      const up = n.toUpperCase(), s = up.replace(/\.(CPY|COPY|CBL|COB)$/, "");
      return [up, s, s.split("/").pop(), up.split("/").pop()].includes(f);
    }) ?? "";
  }
  state.focus = { file: pos.file, line: pos.line };
  openTab(tab);
  const y = (pos.line - 1) * 20 - editor.clientHeight / 3;
  editor.scrollTo({ top: Math.max(0, y), behavior: "smooth" });
  const lines = currentText().split("\n");
  let off = 0;
  for (let i = 0; i < pos.line - 1 && i < lines.length; i++) off += lines[i].length + 1;
  ta.focus({ preventScroll: true });
  ta.setSelectionRange(off + Math.max(0, pos.col - 1), off + Math.max(0, pos.col - 1));
}

// ---------- running the parser ----------
let timer = 0;
function schedule() { clearTimeout(timer); timer = setTimeout(parseNow, 140); }

function parseNow() {
  if (!run) return;
  let reply;
  try {
    reply = run({ source: state.source, path: state.path, format: state.format || null, ext: state.ext || null, copybooks: state.books });
  } catch (err) {
    setStatus(`the parser crashed: ${err.message}. Please report it with this program.`, "err");
    return;
  }
  if (reply.error) { setStatus(reply.error, "err"); return; }
  state.reply = reply;
  const errs = reply.diagnostics.filter((d) => d.severity === "error").length;
  const warns = reply.diagnostics.length - errs;
  const ms = (reply.micros / 1000).toFixed(reply.micros < 10000 ? 2 : 0);
  const progs = reply.programs.length;
  const summary = `parsed in ${ms} ms · ${progs} program${progs === 1 ? "" : "s"} · ${reply.tokens.length} tokens · ${reply.files.length - 1} copybook${reply.files.length === 2 ? "" : "s"} · ${reply.format ?? "?"} format`;
  setStatus(errs ? `${errs} error${errs > 1 ? "s" : ""} · ${summary}` : summary, errs ? "err" : warns ? "warn" : "ok");
  const badge = $("#diag-count");
  badge.textContent = reply.diagnostics.length;
  badge.className = "badge" + (errs ? " err" : warns ? " warn" : "");
  paintEditor();
  renderOut();
  saveHash();
}

function setStatus(text, cls) { const s = $("#status"); s.textContent = text; s.className = "pg-status " + (cls || ""); }

// ---------- output views ----------
$("#out-tabs").addEventListener("click", (e) => {
  const b = e.target.closest("[data-view]");
  if (!b) return;
  state.view = b.dataset.view;
  for (const x of $("#out-tabs").children) x.classList.toggle("on", x === b);
  renderOut();
});

function renderOut() {
  const out = $("#out"), r = state.reply;
  if (!r) return;
  const v = state.view;
  if (v === "ast") {
    out.innerHTML = "";
    if (!r.programs.length) { out.innerHTML = `<p class="empty">No programs. Is there an IDENTIFICATION DIVISION?</p>`; return; }
    const ul = document.createElement("ul");
    ul.className = "tree";
    r.programs.forEach((p, i) => ul.appendChild(treeNode(`programs[${i}]`, p, 0, "programs")));
    out.appendChild(ul);
  } else if (v === "printed") {
    out.innerHTML = `<pre>${highlight(r.printed, false).join("\n")}</pre>` + cobcNote();
  } else if (v === "pre") {
    out.innerHTML = `<pre>${highlight(r.preprocessed, false).join("\n")}</pre>`;
  } else if (v === "tokens") {
    const rows = r.tokens.slice(0, 5000).map((t, i) =>
      `<tr data-i="${i}"><td class="p">${esc(r.files[t[0]])}:${t[1]}:${t[2]}</td><td class="k">${esc(t[3])}</td><td>${esc(t[4])}</td></tr>`).join("");
    out.innerHTML = `<table class="tok">${rows}</table>` + (r.tokens.length > 5000 ? `<p class="empty">… and ${r.tokens.length - 5000} more</p>` : "");
  } else if (v === "diag") {
    out.innerHTML = r.diagnostics.length
      ? `<ul class="diag">${r.diagnostics.map((d, i) => `<li class="${d.severity}" data-d="${i}">${esc(r.rendered[i])}</li>`).join("")}</ul>`
      : `<p class="ok-msg">No diagnostics. Every statement parsed.</p>`;
  } else if (v === "json") {
    const j = JSON.stringify({ files: r.files, format: r.format, copies: r.copies, directives: r.directives,
                               diagnostics: r.diagnostics, programs: r.programs }, null, 2);
    out.innerHTML = `<pre>${esc(j.length > 2e6 ? j.slice(0, 2e6) + "\n…" : j)}</pre>`;
  }
}

function cobcNote() {
  const ex = state.example;
  if (!ex || !ex.cobc_output || state.source !== ex.source) {
    return `<p class="cobc-note">Every condition is parenthesised and every scope terminator explicit. In CI, the original and this reprint are both compiled with GnuCOBOL and must print the same thing.</p>`;
  }
  return `<p class="cobc-note">In CI, <code>tools/roundtrip.sh</code> compiles both the original and this reprint with GnuCOBOL. Both print:</p><pre class="cobc-note">${esc(ex.cobc_output)}</pre>`;
}

$("#out").addEventListener("click", (e) => {
  const pos = e.target.closest("[data-pos]");
  if (pos) { focusSource(JSON.parse(pos.dataset.pos)); return; }
  const tw = e.target.closest(".tw");
  if (tw) { toggle(tw.closest("li")); return; }
  const tr = e.target.closest("tr[data-i]");
  if (tr) { const t = state.reply.tokens[+tr.dataset.i]; focusSource({ file: t[0], line: t[1], col: t[2] }); return; }
  const d = e.target.closest("li[data-d]");
  if (d) focusSource(state.reply.diagnostics[+d.dataset.d].pos);
});

// The AST as a tree. Children are built when first opened: statements.cbl alone is
// tens of thousands of nodes as JSON.
const isEmpty = (v) => v === null || v === false || (Array.isArray(v) && v.length === 0) || v === "";
function summary(v) {
  if (Array.isArray(v)) return `<span class="cnt">[${v.length}]</span>`;
  const bits = [];
  const ty = v.type ?? v.stmt?.type ?? (typeof v.kind === "string" ? v.kind : null);
  if (ty) bits.push(`<span class="ty">${esc(ty)}</span>`);
  if (typeof v.name === "string" && v.name) bits.push(`<span class="nm">${esc(v.name)}</span>`);
  else if (v.ident?.name) bits.push(`<span class="nm">${esc(v.ident.name)}</span>`);
  if (typeof v.text === "string") bits.push(`<span class="val">${esc(v.text.length > 40 ? v.text.slice(0, 40) + "…" : v.text)}</span>`);
  if (v.level != null && typeof v.level === "number") bits.unshift(`<span class="val lvl">${String(v.level).padStart(2, "0")}</span>`);
  if (v.picture?.text) bits.push(`<span class="key">PIC</span> <span class="val">${esc(v.picture.text)}</span>`);
  if (v.lit?.text) bits.push(`<span class="val">${esc(v.lit.text)}</span>`);
  return bits.join(" ");
}
function posChip(p) {
  return p && typeof p.line === "number"
    ? `<span class="pos" data-pos='${JSON.stringify(p)}' title="Show in source">${p.file ? esc(state.reply.files[p.file]) + ":" : ""}${p.line}:${p.col}</span>` : "";
}
function scalar(v) {
  if (v === null) return `<span class="val null">null</span>`;
  if (typeof v === "string") return `<span class="val">${esc(JSON.stringify(v))}</span>`;
  return `<span class="val ${typeof v === "number" ? "num" : "bool"}">${v}</span>`;
}
const OPEN_KEYS = new Set(["procedure", "sections", "paragraphs", "sentences", "statements", "data", "working_storage"]);
const OPEN_ITEMS = new Set(["programs", "sections", "paragraphs", "sentences"]);
function treeNode(key, v, depth, parent = "") {
  const li = document.createElement("li");
  if (v === null || typeof v !== "object") {
    li.innerHTML = `<div class="row"><span class="tw"></span><span class="key">${esc(key)}:</span> ${scalar(v)}</div>`;
    return li;
  }
  const pos = Array.isArray(v) ? null : v.pos;
  li.innerHTML = `<div class="row"><span class="tw">▾</span><span class="key">${esc(key)}</span> ${summary(v)} ${posChip(pos)}</div>`;
  li._v = v;
  li._key = key;
  const open = depth < 2 || OPEN_KEYS.has(key) || (/^\d+$/.test(key) && OPEN_ITEMS.has(parent));
  if (open && depth < 9) fill(li, depth); else { li.classList.add("closed"); $(".tw", li).textContent = "▸"; }
  li._depth = depth;
  return li;
}
function fill(li, depth) {
  const v = li._v, ul = document.createElement("ul"), key = li._key;
  const entries = Array.isArray(v) ? v.map((x, i) => [String(i), x]) : Object.entries(v).filter(([k, x]) => k !== "pos" && !isEmpty(x));
  for (const [k, x] of entries) ul.appendChild(treeNode(k, x, depth + 1, key));
  li.appendChild(ul);
  li._filled = true;
}
function toggle(li) {
  if (!li._v) return;
  if (!li._filled) fill(li, li._depth);
  li.classList.toggle("closed");
  $(".tw", li).textContent = li.classList.contains("closed") ? "▸" : "▾";
}

// ---------- examples and links ----------
function loadExample(ex) {
  state.example = ex;
  state.path = ex.path;
  state.source = ex.source;
  state.books = { ...ex.copybooks };
  state.focus = null;
  $("#example").value = ex.id;
  openTab("");
  editor.scrollTo(0, 0);
  parseNow();
}

$("#example").addEventListener("change", (e) => {
  const ex = state.examples.find((x) => x.id === e.target.value);
  if (ex) { history.replaceState(null, "", "#ex=" + ex.id); loadExample(ex); }
});
$("#format").addEventListener("change", (e) => { state.format = e.target.value; paintEditor(); parseNow(); });
$("#ext").addEventListener("change", (e) => { state.ext = e.target.value; parseNow(); });

async function packState() {
  const json = JSON.stringify({ s: state.source, b: state.books, f: state.format, e: state.ext, p: state.path });
  let bytes = new TextEncoder().encode(json), tag = "j";
  if (typeof CompressionStream !== "undefined") {
    const cs = new Blob([bytes]).stream().pipeThrough(new CompressionStream("deflate-raw"));
    bytes = new Uint8Array(await new Response(cs).arrayBuffer()); tag = "z";
  }
  let bin = "";
  for (const b of bytes) bin += String.fromCharCode(b);
  return tag + btoa(bin).replace(/\+/g, "-").replace(/\//g, "_").replace(/=+$/, "");
}
async function unpackState(s) {
  const tag = s[0], b64 = s.slice(1).replace(/-/g, "+").replace(/_/g, "/");
  let bytes = Uint8Array.from(atob(b64), (c) => c.charCodeAt(0));
  if (tag === "z") {
    const ds = new Blob([bytes]).stream().pipeThrough(new DecompressionStream("deflate-raw"));
    bytes = new Uint8Array(await new Response(ds).arrayBuffer());
  }
  return JSON.parse(new TextDecoder().decode(bytes));
}
let hashTimer = 0;
function saveHash() {
  if (state.example && state.source === state.example.source &&
      JSON.stringify(state.books) === JSON.stringify(state.example.copybooks)) return;
  clearTimeout(hashTimer);
  hashTimer = setTimeout(async () => history.replaceState(null, "", "#s=" + await packState()), 600);
}
$("#share").addEventListener("click", async () => {
  const url = location.href.split("#")[0] + (state.example && state.source === state.example.source
    ? "#ex=" + state.example.id : "#s=" + await packState());
  history.replaceState(null, "", url);
  try { await navigator.clipboard.writeText(url); $("#share").textContent = "Link copied"; }
  catch (_) { $("#share").textContent = "Link in address bar"; }
  setTimeout(() => ($("#share").textContent = "Copy link"), 1800);
});

// ---------- live demos ----------
function demoProgram(ws, proc) {
  return `       >>SOURCE FORMAT FREE\nIDENTIFICATION DIVISION.\nPROGRAM-ID. DEMO.\nDATA DIVISION.\nWORKING-STORAGE SECTION.\n${ws}\nPROCEDURE DIVISION.\n${proc}\n    STOP RUN.\n`;
}
const COND_WS = `01 A PIC S9(4).\n01 B PIC S9(4).\n01 C PIC S9(4).\n01 NAME-X PIC X(8).\n01 ST PIC X.\n   88 ACTIVE VALUE "A".\n   88 CLOSED VALUE "C" "X".`;
function runCond() {
  const cond = $("#cond-in").value;
  const r = run({ source: demoProgram(COND_WS, `    IF ${cond}\n        CONTINUE\n    END-IF`), path: "demo.cbl" });
  const errs = r.diagnostics.filter((d) => d.severity === "error");
  const out = $("#cond-out");
  if (errs.length) { out.innerHTML = `<span class="err">${esc(errs[0].message)}</span>`; return; }
  const line = r.printed.split("\n").find((l) => /^\s*IF /.test(l)) || "";
  const text = line.trim().replace(/^IF\s+/, "");
  out.innerHTML = esc(text).replace(/\b(AND|OR|NOT)\b/g, `<span class="op">$1</span>`) +
    `\n<span style="color:var(--muted)">-- A, B, C are numeric; ACTIVE and CLOSED are 88-levels of ST</span>`;
}
const PIC_PRESETS = ["S9(5)V99", "$$,$$9.99-", "***,**9.99CR", "SVPP999", "XX99XX", "9999/99/99", "+9.9(8)E+99", "N(8)"];
function runPic() {
  const pic = $("#pic-in").value.trim();
  const out = $("#pic-out");
  if (!pic) { out.innerHTML = ""; return; }
  const r = run({ source: demoProgram(`01 F PIC ${pic}.`, "    CONTINUE"), path: "demo.cbl" });
  const item = r.programs[0]?.data?.working_storage?.[0];
  const errs = r.diagnostics.filter((d) => d.severity === "error");
  if (errs.length || !item?.picture) {
    out.innerHTML = `<div class="wide"><span class="err">${esc(errs[0]?.message || "no PICTURE found")}</span></div>`;
    return;
  }
  const p = item.picture;
  const cell = (label, val, wide) => `<div${wide ? ` class="wide"` : ""}><b>${esc(val)}</b><span>${label}</span></div>`;
  out.innerHTML = cell("category", p.category) + cell("size (bytes, DISPLAY)", p.size) + cell("digits", p.digits) +
    cell("scale", p.scale) + cell("signed", p.signed ? "yes" : "no") + cell("expanded", p.expanded, true);
}
$("#cond-in").addEventListener("input", () => run && runCond());
$("#pic-in").addEventListener("input", () => run && runPic());
$("#pic-chips").innerHTML = PIC_PRESETS.slice(1, 5).map((p) => `<button data-pic="${esc(p)}">${esc(p)}</button>`).join("");
$("#pic-chips").addEventListener("click", (e) => {
  const b = e.target.closest("[data-pic]");
  if (b) { $("#pic-in").value = b.dataset.pic; runPic(); }
});

// ---------- start ----------
async function start() {
  const [examples, site] = await Promise.all([
    fetch("data/examples.json").then((r) => r.json()),
    fetch("data/site.json").then((r) => r.json()).catch(() => null),
  ]);
  state.examples = examples;
  $("#example").innerHTML = examples.map((e) => `<option value="${esc(e.id)}">${esc(e.title)}</option>`).join("");
  if (site) {
    $("#ver").textContent = "v" + site.version;
    $("#stat-wasm").textContent = Math.round(site.wasm_bytes / 1024) + " KB";
    $("#stat-wasm-label").textContent = "of WebAssembly: the library has no dependencies, so the whole parser runs on this page";
    $("#built").innerHTML = `built ${esc(site.built)} from <a href="https://github.com/cobolverse/cobfront/commit/${esc(site.commit)}">${esc(site.commit.slice(0, 12))}</a> · ${site.src_lines.toLocaleString()} lines of Rust`;
  }
  try {
    run = await loadCobfront("cobfront.wasm");
  } catch (err) {
    setStatus(`could not load cobfront.wasm: ${err.message}`, "err");
    return;
  }
  const h = location.hash;
  let loaded = false;
  if (h.startsWith("#s=")) {
    try {
      const s = await unpackState(h.slice(3));
      state.example = null; state.source = s.s || ""; state.books = s.b || {}; state.format = s.f || ""; state.ext = s.e || ""; state.path = s.p || "prog.cbl";
      $("#format").value = state.format; $("#ext").value = state.ext; $("#example").value = "";
      openTab(""); parseNow(); loaded = true;
    } catch (_) { /* a damaged link: fall back to the first example */ }
  } else if (h.startsWith("#ex=")) {
    const ex = examples.find((e) => e.id === h.slice(4));
    if (ex) { loadExample(ex); loaded = true; }
  }
  if (!loaded) loadExample(examples[0]);
  runCond();
  runPic();
}
start();
