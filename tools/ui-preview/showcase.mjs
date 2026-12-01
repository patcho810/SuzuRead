// Spec 2.3 rendering checks on samples/format-showcase (see docs/plans/rich-format-import.md §9).
// Each scenario takes a screenshot; DOM checks throw so shoot.mjs reports FAIL.
// Usage: pnpm exec vite --port 1431 --strictPort, then
//        node tools/ui-preview/shoot.mjs <out-dir> tools/ui-preview/showcase.mjs

/** Run checks in the page: `checks` is the body of a function returning a list of failures. */
async function expectInPage(page, checks) {
  const failures = await page.eval(`(() => { const failures = [];
    const fail = (message) => failures.push(message);
    const one = (selector) => document.querySelector(selector);
    const all = (selector) => [...document.querySelectorAll(selector)];
    ${checks}
    return failures; })()`);
  if (failures.length) throw new Error(failures.join("; "));
}

/** Select one sentence's whole text and dispatch a copy event; returns what the page copied. */
function copyExpression(sentenceId) {
  return `(() => {
    const target = document.querySelector('.book-sentence[data-sentence-id="${sentenceId}"]');
    target.scrollIntoView({ block: "center" });
    const range = document.createRange();
    range.selectNodeContents(target);
    const selection = getSelection();
    selection.removeAllRanges();
    selection.addRange(range);
    const event = new ClipboardEvent("copy", { clipboardData: new DataTransfer(), bubbles: true, cancelable: true });
    target.dispatchEvent(event);
    return { text: event.clipboardData.getData("text/plain"), handled: event.defaultPrevented };
  })()`;
}

const readerChecks = `
  const units = all(".book-flow .book-inline-image");
  if (units.length !== 5) fail("expected 5 inline image units, got " + units.length);
  if (units.some((u) => u.dataset.sourceStart !== undefined || u.dataset.imageStart === undefined))
    fail("image units must carry data-image-* only");
  if (units.some((u) => !u.querySelector("img")?.complete)) fail("an inline image did not load");
  // The two-character gaiji: one unit covering both stand-in characters, note marker right after it.
  const wide = units.find((u) => u.dataset.imageEnd - u.dataset.imageStart === 2);
  if (!wide) fail("no image unit covers the two-character stand-in");
  else if (!wide.nextElementSibling?.matches(".book-note-marker"))
    fail("note ending inside the image should show its marker after the image");
  if (wide && wide.dataset.tokenStart !== "3") fail("image straddling a token should belong to the token holding its start");
  // A reading over a gaiji stays a ruby around the image unit.
  const ruby = units.find((u) => u.closest("ruby"));
  if (!ruby || ruby.closest("ruby").querySelector("rt")?.textContent !== "しつ") fail("gaiji reading missing");
  const text = (selector) => all(selector).map((el) => el.textContent);
  const expectMark = (selector, expected) => {
    if (!text(selector).some((t) => t === expected)) fail(selector + " should wrap " + expected + ", got " + text(selector));
  };
  expectMark(".mark-bold", "太字");
  expectMark(".mark-italic", "斜体");
  expectMark(".mark-underline", "下線");
  expectMark(".mark-strike", "取り消し線");
  expectMark(".mark-sub", "2");
  expectMark(".mark-sup", "2");
  expectMark(".mark-emphasis--sesame", "傍点");
  expectMark(".mark-emphasis--circle.mark-emphasis--open", "丸の傍点");
  expectMark(".mark-size", "大きく");
  expectMark(".mark-font--gothic", "ゴシック体");
  expectMark(".mark-bold.mark-emphasis--dot", "強調");
  const big = one(".mark-size");
  if (big && Math.abs(parseFloat(getComputedStyle(big).fontSize) / parseFloat(getComputedStyle(big.parentElement).fontSize) - 1.6) > 0.05)
    fail("inline size 1.6 not applied");
  if (all(".flow-block--separator hr").length !== 2) fail("expected 2 separators");
  const quote = all(".flow-block").find((b) => b.textContent.startsWith("引用は"));
  const em = parseFloat(getComputedStyle(quote).fontSize);
  if (Math.abs(parseFloat(getComputedStyle(quote).paddingInlineStart) - 2 * em) > 1) fail("start_indent 2em not applied");
  const hanging = all(".flow-block").find((b) => b.textContent.startsWith("※"));
  const firstLine = hanging?.querySelector(".book-source");
  if (!firstLine || Math.abs(parseFloat(getComputedStyle(firstLine).textIndent) + em) > 1) fail("hanging indent not applied");
  const afterBreak = all(".flow-block").find((b) => b.textContent.startsWith("改ページ後"));
  if (!afterBreak?.classList.contains("flow-block--break")) fail("page_break_after should break before the next block");
  const message = all(".flow-block--font-gothic .book-source")[0];
  if (!message || !getComputedStyle(message).fontFamily.includes("Gothic")) fail("block font role gothic not applied");
  if (!getComputedStyle(one(".mark-font--gothic")).fontFamily.includes("Gothic")) fail("inline font role gothic not applied");
  const art = one(".flow-block--no-wrap .book-source");
  if (!art || getComputedStyle(art).whiteSpace !== "pre") fail("no_wrap block should not wrap");
  if (!all(".book-source").some((p) => p.textContent.includes("間をあけて　　　　ここに続く")))
    fail("spaces inside text must be kept");
`;

export default [
  {
    name: "showcase-reader",
    route: "/reader/showcase",
    size: [1280, 2600],
    wait: 2500,
    steps: (p) => expectInPage(p, readerChecks),
  },
  {
    name: "showcase-reader-dark",
    route: "/reader/showcase",
    theme: "dark",
    size: [1280, 2600],
    wait: 2500,
  },
  {
    name: "showcase-reader-narrow",
    route: "/reader/showcase",
    size: [420, 2600],
    wait: 2500,
    steps: (p) =>
      expectInPage(
        p,
        `const art = one(".flow-block--no-wrap");
         if (!art || art.scrollWidth <= art.clientWidth) fail("long no-wrap line should scroll sideways when narrow");`,
      ),
  },
  {
    name: "showcase-copy",
    route: "/reader/showcase",
    size: [1280, 1400],
    wait: 2500,
    steps: async (p) => {
      // Original text only: no reading (しつ), no note number; the image gives its stand-in.
      const gaiji = await p.eval(copyExpression("ch001-b003-s001"));
      if (!gaiji.handled || gaiji.text !== "この〓という外字は画像で表示される。")
        throw new Error(`copy gave ${JSON.stringify(gaiji)}`);
      const noted = await p.eval(copyExpression("ch001-b003-s002"));
      if (noted.text !== "二文字分の〓〓も一つの画像になる。")
        throw new Error(`copy with a note marker gave ${JSON.stringify(noted)}`);
    },
  },
  {
    name: "showcase-image-lookup",
    route: "/reader/showcase",
    size: [1280, 1400],
    wait: 2500,
    steps: async (p) => {
      const unit = `[...document.querySelectorAll(".book-inline-image")]
        .find((u) => u.dataset.imageEnd - u.dataset.imageStart === 2)`;
      // Let the scroll settle first: scrolling closes the lookup popover.
      await p.eval(`${unit}.scrollIntoView({ block: "center" })`);
      await p.sleep(800);
      const point = await p.eval(`(() => {
        const r = ${unit}.getBoundingClientRect();
        return { x: r.left + r.width / 2, y: r.top + r.height / 2 };
      })()`);
      await p.mouse(point.x, point.y);
      await p.sleep(500);
      await expectInPage(p, `if (!one(".word-popover")) fail("clicking an image inside a token should open the lookup");`);
    },
  },
  {
    name: "showcase-image-fallback",
    route: "/reader/showcase",
    size: [1280, 1400],
    wait: 2500,
    steps: (p) =>
      expectInPage(
        p,
        `const unit = one(".book-inline-image");
         unit.querySelector("img").dispatchEvent(new Event("error"));
         if (unit.querySelector("img")) fail("failed image should be replaced");
         if (unit.dataset.sourceStart === undefined || unit.dataset.imageStart !== undefined)
           fail("fallback must become a text leaf");
         if (unit.textContent !== "〓") fail("fallback shows stand-in text, got " + unit.textContent);
         if (!(unit.firstChild instanceof Text)) fail("fallback leaf must directly contain its text node");`,
      ),
  },
  {
    name: "showcase-preview-indents",
    route: "/translate/showcase",
    size: [1600, 1600],
    wait: 2500,
    steps: async (p) => {
      await p.click("button[aria-label='阅读预览']");
      await p.sleep(1200);
      // Translations take the first-line indent; a page-alone block keeps its side indents.
      const checks = `
        const preview = one(".preview-pane") ?? document;
        const blocks = [...preview.querySelectorAll(".flow-block")];
        const hanging = blocks.find((b) => b.textContent.startsWith("※"));
        const first = hanging?.querySelector(".book-translation--first");
        if (!first) fail("hanging block has no first translation line");
        else {
          const indent = parseFloat(getComputedStyle(first).textIndent);
          const size = parseFloat(getComputedStyle(first).fontSize);
          if (Math.abs(indent + size) > 1) fail("translation should take text_indent -1em, got " + indent);
        }
        const alone = blocks.find((b) => b.classList.contains("flow-block--page"));
        if (!alone) fail("no page-alone block");
        else {
          const style = getComputedStyle(alone);
          const em = parseFloat(style.fontSize);
          if (Math.abs(parseFloat(style.paddingInlineStart) - 2 * em) > 1 || Math.abs(parseFloat(style.paddingInlineEnd) - em) > 1)
            fail("page-alone block lost its side indents: " + style.paddingInlineStart + " / " + style.paddingInlineEnd);
        }`;
      await expectInPage(p, checks);
      await p.click(".preview-modes button", "逐句");
      await p.sleep(800);
      await expectInPage(p, checks);
    },
  },
  {
    name: "showcase-translate",
    route: "/translate/showcase",
    size: [1280, 1600],
    wait: 2500,
    steps: (p) =>
      expectInPage(
        p,
        `if (all(".tc-separator").length !== 2) fail("translate view should show 2 separator rows");
         if (!all(".source-cell .mark-bold").some((el) => el.textContent === "太字")) fail("marks missing in source cells");
         if (all(".source-cell .book-inline-image--text").length !== 5) fail("translate source cells show image stand-ins as text");`,
      ),
  },
];
