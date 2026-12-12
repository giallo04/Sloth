// Command centre: every `sloth` subcommand as a form. Uses the editor's theme tokens.
(() => {
  const $ = s => document.querySelector(s);
  const el = (tag, props = {}, ...kids) => { const n = Object.assign(document.createElement(tag), props); n.append(...kids); return n; };
  const text = (k, label, ph = '', value = '') => ({k, label, ph, value});
  const pick = (k, label, values) => ({k, label, values});
  const many = (k, label, values, on = []) => ({k, label, values, on, many: true});
  const flag = (k, label) => ({k, label, flag: true});
  const SET = text('set', 'Parameters', 'width=40mm; count=3');
  const LIMIT = text('limit', 'Limits', 'max_triangles=500000');
  const T = {
    build: ['Export', 'Build the open file and download the results.', [many('export', 'Formats', ['stl', '3mf', 'obj', 'ply', 'glb', 'png'], ['stl', '3mf']), text('only', 'Only these parts', 'Body,Lid'), SET, LIMIT, text('dfam', 'Printability severity', 'P0008=warning'), flag('stats', 'Show statistics')]],
    preview: ['Images', 'Render PNG views, cutaways and turntables.', [many('view', 'Views', ['iso', 'front', 'back', 'left', 'right', 'top', 'bottom'], ['iso']), text('only', 'Only these parts', 'Body,Lid'), text('cutaway', 'Cutaway', 'z=10mm'), text('zoom', 'Zoom', '1.5'), text('size', 'Size in pixels', '800'), text('turntable', 'Turntable frames', '12'), text('smooth', 'Smoothing angle', '30'), flag('no_legend', 'Hide the color legend'), SET]],
    check: ['Check', 'Find errors without building geometry.', [flag('fix', 'Apply safe fixes to the file')]],
    estimate: ['Estimate', 'Predict cells and triangles before a long build.', [SET, LIMIT]],
    fmt: ['Format', 'Tidy the source of the open file.', [flag('check', 'Only report, do not change the file')]],
    calibrate: ['Calibration print', 'Create a test file with holes, pegs, bridges and overhangs.', [text('path', 'New file name', '', 'calibrate.sloth'), text('printer', 'Printer', '', 'bambu-a1')]],
    docs: ['Documentation', 'Read the guide generated from the builtins.', [text('topic', 'Topic (module)'), pick('bundle', 'Bundle', ['', 'min', 'full']), pick('format', 'Format', ['md', 'json'])]],
    builtins: ['Builtins', 'List every builtin as JSON.', []],
    schema: ['Schemas', 'JSON schema of diagnostics and reports.', [pick('what', 'Schema', ['diagnostic', 'report'])]],
    version: ['Version', 'Show which Sloth is running.', []],
  };
  const usesFile = ['build', 'preview', 'check', 'estimate', 'fmt'];

  document.head.append(el('style', {textContent: `
    #tools{width:min(1100px,96vw);height:min(760px,92dvh);padding:0;border:1px solid var(--line);border-radius:12px;background:var(--bg);color:var(--ink);font:14px var(--sans)}
    #tools[open]{display:grid;grid-template-columns:200px minmax(240px,320px) 1fr}
    #tools::backdrop{background:#0007}
    #tools nav{background:var(--chrome);padding:12px;display:flex;flex-direction:column;gap:2px;overflow:auto;border-right:1px solid var(--line)}
    #tools nav button{all:unset;padding:8px 10px;border-radius:6px;cursor:pointer}
    #tools nav button[aria-current=true]{background:var(--sel);font-weight:600}
    #tools nav button:focus-visible{outline:2px solid var(--accent)}
    #tform,#tout{padding:18px;overflow:auto;min-width:0}
    #tform{display:flex;flex-direction:column;gap:12px;border-right:1px solid var(--line)}
    #tform h2{margin:0;font-size:20px} #tform p{margin:0;color:var(--mute)}
    #tform label{display:flex;flex-direction:column;gap:4px} #tform label.c{flex-direction:row;align-items:center;gap:6px}
    #tform input:not([type=checkbox]),#tform select{font:inherit;padding:7px 8px;border:1px solid var(--line);border-radius:6px;background:var(--editor);color:inherit}
    #tform fieldset{border:0;padding:0;margin:0;display:flex;flex-wrap:wrap;gap:6px 14px}
    #tout pre{font:12px/1.5 var(--mono);white-space:pre-wrap;overflow-wrap:anywhere;margin:8px 0}
    #tout img{max-width:100%;border:1px solid var(--line);border-radius:8px}
    #tout a{color:var(--ink);display:block;margin:6px 0}
    @media(max-width:760px){#tools[open]{display:block;overflow:auto}#tools nav{flex-direction:row;flex-wrap:wrap}}`}));

  const nav = el('nav', {ariaLabel: 'Tools'}), form = el('form', {id: 'tform'}), out = el('div', {id: 'tout', ariaLive: 'polite'});
  const dlg = el('dialog', {id: 'tools', ariaLabel: 'Tools'}, nav, form, out);
  document.body.append(dlg);
  const openBtn = el('button', {className: 'b', textContent: 'Tools', title: 'All commands (Ctrl+K)', onclick: () => dlg.showModal()});
  const newBtn = el('button', {className: 'b', textContent: 'New file', onclick: newFile});
  $('#optb').before(newBtn, openBtn);
  addEventListener('keydown', e => { if ((e.ctrlKey || e.metaKey) && e.key === 'k') { e.preventDefault(); dlg.open ? dlg.close() : dlg.showModal(); } });

  async function api(url, body, method) {
    let token = ''; try { token = sessionStorage.getItem('sloth-token') || ''; } catch {}
    const r = await fetch(url, {method, credentials: 'same-origin', headers: {'content-type': 'application/json', ...(token && {'x-sloth-token': token})}, body: JSON.stringify(body)});
    if (!r.ok) throw new Error(await r.text());
    return r.json();
  }
  function open(path) {
    const s = $('#files');
    if (![...s.options].some(o => o.value === path)) s.append(new Option(path, path));
    s.value = path; s.dispatchEvent(new Event('change', {bubbles: true}));
  }
  const save = () => $('#files').value && api('/api/file', {path: $('#files').value, content: $('#src').value}, 'PUT');
  async function newFile() {
    let name = prompt('Name of the new file', 'model.sloth');
    if (!name) return;
    if (!name.endsWith('.sloth')) name += '.sloth';
    if ([...$('#files').options].some(o => o.value === name)) return alert('That file already exists.');
    try { await save(); await api('/api/file', {path: name, content: 'sloth 1.2;\n\npart Model() {\n    box(size: [20mm, 20mm, 10mm])\n}\n'}, 'PUT'); open(name); }
    catch (e) { alert(e.message); }
  }

  function field(f) {
    if (f.flag) return el('label', {className: 'c'}, el('input', {type: 'checkbox', name: f.k}), f.label);
    if (f.many) return el('fieldset', {}, el('legend', {textContent: f.label}), ...f.values.map(v => el('label', {className: 'c'}, el('input', {type: 'checkbox', name: f.k, value: v, checked: f.on.includes(v)}), v)));
    const input = f.values ? el('select', {name: f.k}, ...f.values.map(v => new Option(v || 'default', v))) : el('input', {name: f.k, placeholder: f.ph, value: f.value});
    return el('label', {}, f.label, input);
  }
  function show(id) {
    const [title, help, fields] = T[id];
    nav.querySelectorAll('button').forEach(b => b.ariaCurrent = String(b.dataset.id === id));
    const run = el('button', {className: 'b go', textContent: 'Run'});
    const close = el('button', {className: 'b', type: 'button', textContent: 'Close', onclick: () => dlg.close()});
    form.replaceChildren(el('h2', {textContent: title}), el('p', {textContent: help}), ...fields.map(field), run, close);
    out.replaceChildren(el('p', {textContent: 'Results appear here.'}));
    form.onsubmit = async e => {
      e.preventDefault();
      const body = {command: id};
      for (const f of fields) {
        const all = [...form.querySelectorAll(`[name="${f.k}"]`)];
        body[f.k] = f.flag ? all[0].checked : f.many ? all.filter(i => i.checked).map(i => i.value) : all[0].value;
      }
      if (usesFile.includes(id)) body.path = $('#files').value;
      if (id === 'calibrate' && !body.path.endsWith('.sloth')) body.path += '.sloth';
      run.disabled = true; out.replaceChildren(el('p', {textContent: 'Running…'}));
      try {
        if (usesFile.includes(id)) await save();
        render(await api('/api/run', body, 'POST'));
        if (id === 'calibrate') open(body.path);
        if ((id === 'fmt' && !body.check) || body.fix) open(body.path);
      } catch (err) { out.replaceChildren(el('p', {textContent: err.message})); }
      run.disabled = false;
    };
  }
  function render(r) {
    const log = (r.stdout + r.stderr).trim();
    const links = r.files.map(f => {
      const href = `/api/files/${r.job}/${f.split('/').map(encodeURIComponent).join('/')}`;
      const a = el('a', {href, download: f.split('/').pop(), textContent: 'Download ' + f});
      return f.endsWith('.png') ? el('div', {}, el('img', {src: href, alt: f}), a) : a;
    });
    const copy = el('button', {className: 'b', type: 'button', textContent: 'Copy output', onclick: () => navigator.clipboard.writeText(log)});
    out.replaceChildren(el('strong', {textContent: r.code === 0 ? 'Done' : `Finished with exit code ${r.code}`}), ...links, el('pre', {textContent: log}), copy, el('pre', {textContent: r.command}));
  }
  for (const [id, [title]] of Object.entries(T)) nav.append(el('button', {type: 'button', textContent: title, onclick: () => show(id)}));
  [...nav.children].forEach((b, i) => b.dataset.id = Object.keys(T)[i]);
  show('build');
})();
