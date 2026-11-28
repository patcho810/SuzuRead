// 无头浏览器截图。先启动预览服务器：pnpm exec vite --port 1431 --strictPort
// 用法：node tools/ui-preview/shoot.mjs <输出目录> <场景文件.mjs> [场景名过滤]
// 场景文件 default export 一个数组：{ name, route, theme?, size?, steps?: async (page) => void }
import { spawn } from "node:child_process";
import { mkdirSync, writeFileSync, existsSync, rmSync } from "node:fs";
import { resolve, join } from "node:path";
import { pathToFileURL } from "node:url";
import { tmpdir } from "node:os";

const [outDir, scenarioFile, filter] = process.argv.slice(2);
const BASE = process.env.PREVIEW_URL ?? "http://localhost:1431/tools/ui-preview/index.html";
const PORT = 9333;
const browser = [
  "C:/Program Files/Google/Chrome/Application/chrome.exe",
  "C:/Program Files (x86)/Microsoft/Edge/Application/msedge.exe",
].find(existsSync);

const scenarios = (await import(pathToFileURL(resolve(scenarioFile)).href)).default.filter(
  (s) => !filter || s.name.includes(filter),
);
mkdirSync(outDir, { recursive: true });
const profile = join(tmpdir(), `suzuread-preview-${process.pid}`);
const child = spawn(browser, [
  "--headless=new",
  `--remote-debugging-port=${PORT}`,
  `--user-data-dir=${profile}`,
  "--no-first-run",
  "--disable-gpu",
  "--hide-scrollbars=false",
  "about:blank",
]);
const sleep = (ms) => new Promise((r) => setTimeout(r, ms));

async function target() {
  for (let i = 0; i < 50; i += 1) {
    try {
      const list = await (await fetch(`http://127.0.0.1:${PORT}/json`)).json();
      const page = list.find((t) => t.type === "page");
      if (page) return page.webSocketDebuggerUrl;
    } catch {
      /* 浏览器还没起来 */
    }
    await sleep(200);
  }
  throw new Error("浏览器没有启动");
}

const ws = new WebSocket(await target());
await new Promise((r) => (ws.onopen = r));
let seq = 0;
const pending = new Map();
const logs = [];
ws.onmessage = (event) => {
  const msg = JSON.parse(event.data);
  if (msg.id && pending.has(msg.id)) {
    const { ok, fail } = pending.get(msg.id);
    pending.delete(msg.id);
    msg.error ? fail(new Error(msg.error.message)) : ok(msg.result);
  } else if (msg.method === "Runtime.consoleAPICalled" && ["error", "warning"].includes(msg.params.type)) {
    logs.push(`${msg.params.type}: ${msg.params.args.map((a) => a.value ?? a.description ?? "").join(" ")}`);
  } else if (msg.method === "Runtime.exceptionThrown") {
    logs.push(`exception: ${msg.params.exceptionDetails.exception?.description ?? msg.params.exceptionDetails.text}`);
  }
};
const send = (method, params = {}) =>
  new Promise((ok, fail) => {
    seq += 1;
    pending.set(seq, { ok, fail });
    ws.send(JSON.stringify({ id: seq, method, params }));
  });

await send("Runtime.enable");
await send("Page.enable");

const page = {
  sleep,
  /** 在页面里执行表达式并返回结果。 */
  async eval(expression) {
    const result = await send("Runtime.evaluate", { expression, awaitPromise: true, returnByValue: true });
    if (result.exceptionDetails) throw new Error(result.exceptionDetails.exception?.description ?? "eval 失败");
    return result.result.value;
  },
  /** 找到元素中心坐标；text 给定时按文字包含匹配（取最深的匹配元素）。 */
  async locate(selector, text) {
    const point = await page.eval(`(() => {
      const all = [...document.querySelectorAll(${JSON.stringify(selector)})]
        .filter((el) => el.getClientRects().length);
      const text = ${JSON.stringify(text ?? null)};
      const hit = text === null ? all[0]
        : all.filter((el) => el.textContent.includes(text)).sort((a, b) => a.textContent.length - b.textContent.length)[0];
      if (!hit) return null;
      hit.scrollIntoView({ block: "nearest" });
      const r = hit.getBoundingClientRect();
      return { x: r.left + r.width / 2, y: r.top + r.height / 2 };
    })()`);
    if (!point) throw new Error(`找不到元素：${selector} ${text ?? ""}`);
    return point;
  },
  async mouse(x, y, button = "left") {
    await send("Input.dispatchMouseEvent", { type: "mouseMoved", x, y });
    await send("Input.dispatchMouseEvent", { type: "mousePressed", x, y, button, clickCount: 1 });
    await send("Input.dispatchMouseEvent", { type: "mouseReleased", x, y, button, clickCount: 1 });
    await sleep(350);
  },
  async click(selector, text) {
    const { x, y } = await page.locate(selector, text);
    await page.mouse(x, y);
  },
  async rightClick(selector, text) {
    const { x, y } = await page.locate(selector, text);
    await page.mouse(x, y, "right");
  },
  async hover(selector, text) {
    const { x, y } = await page.locate(selector, text);
    await send("Input.dispatchMouseEvent", { type: "mouseMoved", x, y });
    await sleep(350);
  },
  async type(text) {
    await send("Input.insertText", { text });
    await sleep(150);
  },
  async key(key, code = key, keyCode = 0) {
    await send("Input.dispatchKeyEvent", { type: "keyDown", key, code, windowsVirtualKeyCode: keyCode });
    await send("Input.dispatchKeyEvent", { type: "keyUp", key, code, windowsVirtualKeyCode: keyCode });
    await sleep(200);
  },
  async shot(name) {
    const { data } = await send("Page.captureScreenshot", { format: "png" });
    writeFileSync(join(outDir, `${name}.png`), Buffer.from(data, "base64"));
  },
};

let failed = 0;
for (const scenario of scenarios) {
  const [width, height] = scenario.size ?? [1280, 800];
  logs.length = 0;
  try {
    await send("Emulation.setDeviceMetricsOverride", { width, height, deviceScaleFactor: 1, mobile: false });
    const url = `${BASE}?route=${encodeURIComponent(scenario.route)}&theme=${scenario.theme ?? "light"}&fresh=1`;
    await send("Page.navigate", { url: "about:blank" });
    await send("Page.navigate", { url });
    await sleep(scenario.wait ?? 1800);
    if (scenario.steps) await scenario.steps(page);
    await page.shot(scenario.name);
    console.log(`ok   ${scenario.name}`);
  } catch (error) {
    failed += 1;
    console.log(`FAIL ${scenario.name}: ${error.message}`);
    await page.shot(`${scenario.name}.FAILED`).catch(() => {});
  }
  for (const line of new Set(logs)) console.log(`     ${line.slice(0, 300)}`);
}

ws.close();
child.kill();
await sleep(300);
rmSync(profile, { recursive: true, force: true, maxRetries: 3 });
process.exit(failed ? 1 : 0);
