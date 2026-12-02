// 截图场景。每个场景会按浅色、暗色各拍一张（名字后缀 -light / -dark）。
const base = [
  { name: "library", route: "/library" },
  {
    name: "library-menu",
    route: "/library",
    steps: async (p) => p.click(".book-menu"),
  },
  {
    name: "library-import",
    route: "/library",
    steps: async (p) => {
      await p.click("button", "导入书籍");
      await p.sleep(600);
    },
  },
  { name: "history", route: "/history" },
  { name: "settings", route: "/settings" },
  { name: "about", route: "/about" },
  { name: "reader", route: "/reader/book-1" },
  {
    name: "reader-bilingual",
    route: "/reader/book-1",
    steps: async (p) => p.click(".reader-topbar button", "双语"),
  },
  {
    name: "reader-sentence",
    route: "/reader/book-1",
    steps: async (p) => p.click(".reader-topbar button", "逐句"),
  },
  {
    name: "reader-word",
    route: "/reader/book-1",
    steps: async (p) => {
      await p.click(".book-token", "少女");
      await p.sleep(600);
    },
  },
  {
    name: "reader-more",
    route: "/reader/book-1",
    steps: async (p) => p.click(".reader-topbar button[aria-label='更多']"),
  },
  {
    name: "reader-typography",
    route: "/reader/book-1",
    steps: async (p) => p.click(".reader-topbar button", "Aa"),
  },
  {
    name: "reader-ai",
    route: "/reader/book-1",
    steps: async (p) => {
      await p.click(".reader-topbar button[aria-label='AI 伴读']");
      // 点句子里不属于任何词的字（点到词会弹查词，不会设为当前句）。
      const point = await p.eval(`(() => {
        const sentence = [...document.querySelectorAll("[data-sentence-id]")]
          .find((el) => el.textContent.includes("扉を開ける"));
        const walker = document.createTreeWalker(sentence, NodeFilter.SHOW_TEXT);
        for (let node = walker.nextNode(); node; node = walker.nextNode()) {
          if (node.parentElement.closest("[data-token-start]") || !node.data.trim()) continue;
          const range = document.createRange();
          range.setStart(node, 0);
          range.setEnd(node, 1);
          const r = range.getBoundingClientRect();
          return { x: r.left + r.width / 2, y: r.top + r.height / 2 };
        }
        return null;
      })()`);
      await p.mouse(point.x, point.y);
      await p.click("button", "解析这句");
      await p.sleep(1500);
    },
  },
  {
    // The saved session: a folded turn, a paragraph link and a suggestion to compare.
    name: "reader-ai-session",
    route: "/reader/book-1",
    steps: async (p) => {
      await p.click(".reader-topbar button[aria-label='AI 伴读']");
      await p.sleep(400);
      const missing = await p.eval(`[".fold-bar", ".rich-cite", ".compare-btn"]
        .filter((selector) => !document.querySelector(selector))`);
      if (missing.length) throw new Error("missing " + missing.join(", "));
    },
  },
  {
    name: "reader-ai-compare",
    route: "/reader/book-1",
    steps: async (p) => {
      await p.click(".reader-topbar button[aria-label='AI 伴读']");
      await p.click(".compare-btn");
      await p.sleep(600);
      const parts = await p.eval(`[...document.querySelectorAll(".focus-note__diff del, .focus-note__diff ins")]
        .map((el) => el.tagName + ":" + el.textContent)`);
      if (parts.join() !== "INS:地,DEL:声,INS:下")
        throw new Error("unexpected diff " + parts.join());
    },
  },
  {
    // 「接受」 writes the suggestion against the translation it was compared with.
    name: "reader-ai-accept",
    route: "/reader/book-1",
    steps: async (p) => {
      await p.click(".reader-topbar button[aria-label='AI 伴读']");
      await p.click(".compare-btn");
      await p.sleep(400);
      await p.click(".focus-note__compare-accept");
      await p.sleep(400);
      const state = await p.eval(`({
        write: (window.__previewWrites ?? []).at(-1),
        diff: Boolean(document.querySelector(".focus-note__diff")),
        note: document.querySelector(".focus-note__editable")?.textContent.trim(),
      })`);
      const write = state.write ?? {};
      if (write.translator !== "ai" || write.expected !== "每次推开门，它都会轻轻响一声。")
        throw new Error("unexpected write " + JSON.stringify(write));
      if (state.diff || !state.note?.includes("轻轻地响一下"))
        throw new Error("translation box not updated: " + JSON.stringify(state));
    },
  },
  {
    name: "reader-ai-improve",
    route: "/reader/book-1",
    steps: async (p) => {
      // Focus 「扉を開ける…」 by a character outside any word (measured before every click: the
      // page scrolls to the focus), then open its translation. A click on the focused paragraph
      // selects the sentence; Space, sent to the page so a focused word button cannot take it,
      // opens the translation box, which is editable once a sentence is selected.
      const pointOf = () =>
        p.eval(`(() => {
        const sentence = document.querySelector('[data-sentence-id="ch01-s0003"]');
        const walker = document.createTreeWalker(sentence, NodeFilter.SHOW_TEXT);
        for (let node = walker.nextNode(); node; node = walker.nextNode()) {
          if (node.parentElement.closest("[data-token-start]") || !node.data.trim()) continue;
          const range = document.createRange();
          range.setStart(node, 0);
          range.setEnd(node, 1);
          const r = range.getBoundingClientRect();
          return { x: r.left + r.width / 2, y: r.top + r.height / 2 };
        }
        return null;
      })()`);
      const space = `document.body.dispatchEvent(new KeyboardEvent("keydown", { key: " ", bubbles: true }))`;
      for (let attempt = 0; attempt < 3; attempt += 1) {
        const point = await pointOf();
        await p.mouse(point.x, point.y);
        await p.sleep(300);
        await p.eval(space);
        await p.sleep(400);
        if (await p.eval(`Boolean(document.querySelector(".focus-note__edit-area"))`)) break;
        await p.eval(space);
      }
      await p.hover(".focus-note__edit-area");
      await p.click(".focus-note__improve");
      await p.sleep(1500);
      if (!(await p.eval(`Boolean(document.querySelector(".focus-note__diff ins"))`)))
        throw new Error("the improve answer did not show a comparison");
    },
  },
  {
    name: "reader-search",
    route: "/reader/book-1",
    steps: async (p) => {
      await p.click(".reader-topbar button[aria-label='书内搜索']");
      await p.type("鈴");
      await p.sleep(600);
    },
  },
  {
    name: "reader-note",
    route: "/reader/book-1",
    steps: async (p) => p.click(".book-note-marker button"),
  },
  {
    name: "reader-dictionary",
    route: "/reader/book-1",
    steps: async (p) => {
      await p.click(".reader-topbar button[aria-label='更多']");
      await p.click(".n-dropdown-option", "查词典");
      await p.sleep(500);
    },
  },
  {
    name: "reader-glossary",
    route: "/reader/book-1",
    steps: async (p) => {
      await p.click(".reader-topbar button[aria-label='更多']");
      await p.click(".n-dropdown-option", "术语表");
      await p.sleep(500);
    },
  },
  { name: "translate", route: "/translate/book-1" },
  {
    name: "translate-context",
    route: "/translate/book-1",
    steps: async (p) => p.rightClick(".source-cell", "扉を開ける"),
  },
  {
    name: "translate-side",
    route: "/translate/book-1",
    steps: async (p) => p.click(".project-topbar button[aria-label='术语与 AI']"),
  },
  {
    name: "translate-preview",
    route: "/translate/book-1",
    steps: async (p) => p.click(".project-topbar button[aria-label='阅读预览']"),
  },
  {
    name: "translate-draft",
    route: "/translate/book-1",
    steps: async (p) => {
      await p.click(".project-topbar button[aria-label='AI 工具']");
      await p.click(".n-dropdown-option", "生成译文基稿");
      await p.sleep(600);
    },
  },
  {
    name: "translate-structure",
    route: "/translate/book-1",
    steps: async (p) => {
      await p.click(".project-topbar button[aria-label='AI 工具']");
      await p.click(".n-dropdown-option", "整理结构");
      await p.sleep(600);
    },
  },
  {
    name: "translate-structure-ai",
    route: "/translate/book-1",
    steps: async (p) => {
      await p.click(".project-topbar button[aria-label='AI 工具']");
      await p.click(".n-dropdown-option", "整理结构");
      await p.sleep(600);
      await p.click("button", "让 AI 判断");
      await p.sleep(2500);
    },
  },
  {
    name: "translate-format",
    route: "/translate/book-1",
    steps: async (p) => {
      await p.rightClick(".source-cell", "扉を開ける");
      await p.click(".n-dropdown-option", "段落格式");
      await p.sleep(500);
    },
  },
  {
    name: "translate-edit-source",
    route: "/translate/book-1",
    steps: async (p) => {
      await p.rightClick(".source-cell", "扉を開ける");
      await p.click(".n-dropdown-option", "编辑原文");
      await p.sleep(500);
    },
  },
];

export default base.flatMap((scenario) =>
  ["light", "dark"].map((theme) => ({ ...scenario, theme, name: `${scenario.name}-${theme}` })),
);
