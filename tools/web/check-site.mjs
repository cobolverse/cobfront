// Check a built site (tools/web/build-site.sh) the way a visitor would use it:
// load cobfront.wasm, parse every example, and hold the playground to the same
// rules as the CLI tests. Usage: node tools/web/check-site.mjs [build/site]
import fs from "node:fs";
import path from "node:path";
import { pathToFileURL } from "node:url";

const dir = process.argv[2] || "build/site";
const { loadCobfront } = await import(pathToFileURL(path.resolve(dir, "cobfront.js")).href);
const run = await loadCobfront(fs.readFileSync(path.join(dir, "cobfront.wasm")));
const examples = JSON.parse(fs.readFileSync(path.join(dir, "data", "examples.json"), "utf8"));
let bad = 0;
const fail = (msg) => { console.log("FAIL " + msg); bad++; };

for (const f of ["index.html", "style.css", "app.js", "cobfront.js", "data/site.json"]) {
  if (!fs.existsSync(path.join(dir, f))) fail(`${f} is missing`);
}
if (examples.length < 5) fail(`only ${examples.length} examples`);

for (const ex of examples) {
  const r = run({ source: ex.source, path: ex.path, copybooks: ex.copybooks });
  const errors = r.diagnostics.filter((d) => d.severity === "error");
  const loud = ex.id.includes("fail-loudly");
  if (loud) {
    // this one exists to show errors, and the rest of the tree
    if (errors.length < 2) fail(`${ex.id}: expected errors, got ${errors.length}`);
    if (!r.programs.length) fail(`${ex.id}: no tree after errors`);
  } else if (r.diagnostics.length) {
    fail(`${ex.id}: ${r.rendered.join("; ")}`);
  }
  if (!r.programs.length) fail(`${ex.id}: no programs`);
  if (loud) { console.log(`ok   ${ex.id} (${errors.length} errors, as intended)`); continue; }
  // the reprint must parse cleanly and print the same again (printing is a fixpoint)
  const again = run({ source: r.printed, path: "reprint.cbl", format: "free" });
  if (again.diagnostics.length) fail(`${ex.id}: reprint has diagnostics: ${again.rendered.join("; ")}`);
  else if (again.printed !== r.printed) fail(`${ex.id}: printing is not a fixpoint`);
  else console.log(`ok   ${ex.id} (${r.tokens.length} tokens, ${r.files.length - 1} copybooks)`);
}

// the live demos on the page
const demo = (ws, proc) => `       >>SOURCE FORMAT FREE\nIDENTIFICATION DIVISION.\nPROGRAM-ID. DEMO.\nDATA DIVISION.\nWORKING-STORAGE SECTION.\n${ws}\nPROCEDURE DIVISION.\n${proc}\n    STOP RUN.\n`;
const html = fs.readFileSync(path.join(dir, "index.html"), "utf8");
const cond = /id="cond-in" value="([^"]*)"/.exec(html)[1].replace(/&gt;/g, ">").replace(/&lt;/g, "<");
const r = run({ source: demo(`01 A PIC S9(4).\n01 B PIC S9(4).\n01 ST PIC X.\n   88 ACTIVE VALUE "A".`, `    IF ${cond}\n        CONTINUE\n    END-IF`) });
const line = r.printed.split("\n").find((l) => /^\s*IF /.test(l))?.trim();
if (line !== "IF (((A = 1) OR (A = 2)) OR ((A > B) AND (NOT ACTIVE)))") fail(`condition demo: ${line}`);
const p = run({ source: demo("01 F PIC S9(5)V99.", "    CONTINUE") }).programs[0].data.working_storage[0].picture;
if (p.category !== "Numeric" || p.digits !== 7 || p.scale !== 2 || !p.signed) fail(`PICTURE demo: ${JSON.stringify(p)}`);

console.log(bad ? `${bad} problem(s)` : `site ok: ${examples.length} examples`);
process.exit(bad ? 1 : 0);
