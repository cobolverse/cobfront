// cobfront in the browser (and in node, for tools/web/check-site.mjs).
// The WebAssembly module is the same Rust crate as the command-line tool,
// built with web/wasm: one JSON request in, one JSON reply out.

export async function loadCobfront(source) {
  const imports = { env: { now_us: () => performance.now() * 1000 } };
  let instance;
  if (source instanceof ArrayBuffer || ArrayBuffer.isView(source)) {
    ({ instance } = await WebAssembly.instantiate(source, imports));
  } else {
    const resp = fetch(source);
    try {
      ({ instance } = await WebAssembly.instantiateStreaming(resp, imports));
    } catch (_) {
      // a server that doesn't say application/wasm
      ({ instance } = await WebAssembly.instantiate(await (await fetch(source)).arrayBuffer(), imports));
    }
  }
  const e = instance.exports;
  const enc = new TextEncoder(), dec = new TextDecoder();
  return function run(req) {
    const bytes = enc.encode(JSON.stringify({ ...req, copybooks: copybookKeys(req.copybooks || {}) }));
    const p = e.cf_alloc(bytes.length);
    new Uint8Array(e.memory.buffer, p, bytes.length).set(bytes);
    e.cf_run(p, bytes.length);
    return JSON.parse(dec.decode(new Uint8Array(e.memory.buffer, e.cf_out_ptr(), e.cf_out_len())));
  };
}

// The in-memory library matches COPY names exactly (case aside), so a copybook
// file "lib/REC.cpy" is also offered as "lib/REC", "REC.cpy" and "REC", the way
// the file-system loader tries extensions and library directories.
export function copybookKeys(books) {
  const out = {};
  const add = (k, v) => { if (!(k.toUpperCase() in out)) out[k.toUpperCase()] = v; };
  for (const [name, text] of Object.entries(books)) add(name, text);
  for (const [name, text] of Object.entries(books)) {
    const noext = name.replace(/\.(cpy|copy|cbl|cob)$/i, "");
    add(noext, text);
    const base = name.split("/").pop();
    add(base, text);
    add(base.replace(/\.(cpy|copy|cbl|cob)$/i, ""), text);
  }
  return out;
}
