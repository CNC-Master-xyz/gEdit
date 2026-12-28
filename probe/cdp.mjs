// Reads the running gEdit (WebView2) over the DevTools protocol: one line of JSON per window.
//   node cdp.mjs state            tabs (* = active, the path as the tab holds it), status, machine
//   node cdp.mjs python           what `python_check` (Settings, Scripts, Test) answers
//   node cdp.mjs close-window     ask the window to close itself the way the user's close does
const port = 9222;
const mode = process.argv[2] ?? 'state';

const EXPRESSIONS = {
  state: `JSON.stringify((() => {
    const all = (s) => [...document.querySelectorAll(s)];
    const m = document.querySelector('[data-item="machine"]');
    return {
      ready: document.querySelector('[data-testid="app-shell"]')?.dataset.ready ?? null,
      tabs: all('[data-testid="doc-tab"]').map((t) => (t.dataset.active === '1' ? '*' : '') + (t.dataset.path || '(untitled)')),
      status: document.querySelector('[data-testid="status-message"]')?.textContent?.trim() ?? null,
      machine: m ? { id: m.dataset.machineId, choice: m.dataset.choice, text: m.textContent.trim(), folderLine: m.title.split('\\n').filter((l) => /folder/i.test(l)).join(' / ') } : null,
      dialogs: all('[role="dialog"], [role="alertdialog"]').map((d) => d.textContent.replace(/\\s+/g, ' ').trim().slice(0, 200)),
    };
  })())`,
  python: `window.__TAURI_INTERNALS__.invoke('python_check').then((r) => JSON.stringify(r))`,
};

async function targets() {
  const res = await fetch(`http://127.0.0.1:${port}/json/list`, { signal: AbortSignal.timeout(2000) });
  return (await res.json()).filter((t) => t.type === 'page');
}

function evaluate(url, expression) {
  return new Promise((resolve, reject) => {
    const ws = new WebSocket(url);
    const timer = setTimeout(() => reject(new Error('timeout')), 40000);
    ws.onopen = () => ws.send(JSON.stringify({ id: 1, method: 'Runtime.evaluate', params: { expression, awaitPromise: true, returnByValue: true } }));
    ws.onerror = () => reject(new Error('websocket error'));
    ws.onmessage = (event) => {
      const msg = JSON.parse(event.data);
      if (msg.id !== 1) return;
      clearTimeout(timer);
      ws.close();
      resolve(msg.result?.result?.value ?? JSON.stringify(msg.result ?? msg.error));
    };
  });
}

try {
  const pages = await targets();
  if (pages.length === 0) console.log('no page target');
  for (const page of pages) console.log(await evaluate(page.webSocketDebuggerUrl, EXPRESSIONS[mode]));
} catch (error) {
  console.log(`cdp: ${error.cause?.code ?? error.message}`);
}
process.exit(0);
