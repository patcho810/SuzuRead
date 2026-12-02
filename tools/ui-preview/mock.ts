// 假后端：只为看界面，数据全在内存里，刷新即重置。
import { mockConvertFileSrc, mockIPC, mockWindows } from "@tauri-apps/api/mocks";

type Args = Record<string, unknown>;

const WORDS: Record<string, { phonetic: string; lemma: string; pos: string; gloss: string }> = {
  図書館: { phonetic: "としょかん", lemma: "図書館", pos: "noun", gloss: "图书馆" },
  鈴: { phonetic: "すず", lemma: "鈴", pos: "noun", gloss: "铃，铃铛" },
  少女: { phonetic: "しょうじょ", lemma: "少女", pos: "noun", gloss: "少女" },
  窓: { phonetic: "まど", lemma: "窓", pos: "noun", gloss: "窗户" },
  静か: { phonetic: "しずか", lemma: "静か", pos: "adj", gloss: "安静的" },
  本: { phonetic: "ほん", lemma: "本", pos: "noun", gloss: "书" },
  読: { phonetic: "よ", lemma: "読む", pos: "verb", gloss: "读" },
  雨: { phonetic: "あめ", lemma: "雨", pos: "noun", gloss: "雨" },
  言葉: { phonetic: "ことば", lemma: "言葉", pos: "noun", gloss: "语言；话语" },
  夕暮れ: { phonetic: "ゆうぐれ", lemma: "夕暮れ", pos: "noun", gloss: "黄昏" },
};

function tokenize(text: string) {
  const tokens: { s: number; e: number; surface: string; phonetic: string; lemma: string; pos: string }[] =
    [];
  for (const [surface, info] of Object.entries(WORDS)) {
    let from = 0;
    for (;;) {
      const s = text.indexOf(surface, from);
      if (s < 0) break;
      tokens.push({ s, e: s + surface.length, surface, phonetic: info.phonetic, lemma: info.lemma, pos: info.pos });
      from = s + surface.length;
    }
  }
  tokens.sort((a, b) => a.s - b.s);
  return tokens.filter((token, index) => index === 0 || token.s >= tokens[index - 1].e);
}

// [原文, 译文]；译文为空表示未译。原文是为预览自写的短文。
const PARAGRAPHS: [string, string][] = [
  ["　丘の上の図書館には、古い鈴がひとつ掛かっている。", "山丘上的图书馆里，挂着一只旧铃。"],
  ["　扉を開けるたびに、それは小さく鳴った。誰もその音を気に留めなかった。", "每次推开门，它都会轻轻响一声。谁也不曾留意那声音。"],
  ["「こんにちは」", "“你好。”"],
  ["　少女は窓のそばの席に座り、鞄から一冊の本を取り出した。外では雨が降りはじめていた。", "少女在窗边的位子坐下，从书包里取出一本书。外面下起了雨。"],
  ["　静かな午後だった。ページをめくる音だけが、部屋の中をゆっくりと流れていく。", "那是个安静的下午。只有翻页的声音，在房间里缓缓流淌。"],
  ["「その本、おもしろい？」", "“那本书，有意思吗？”"],
  ["　声のほうを見ると、司書の老人が立っていた。手には湯気の立つ茶碗を持っている。", ""],
  ["「まだ分かりません。知らない言葉が多くて」", ""],
  ["　老人は笑って、向かいの椅子に腰を下ろした。", ""],
  ["「知らない言葉は、まだ歩いていない道のようなものだよ。急がなくていい」", ""],
  ["　夕暮れが近づくと、窓の外の雨は細くなり、鈴がもう一度だけ鳴った。", ""],
];

function buildChapter(id: string, title: string, repeat: number, withMarkers: boolean) {
  const blocks: unknown[] = [];
  let n = 0;
  const sentence = (text: string, translation: string, lineStart = true) => {
    n += 1;
    const trimmed = text.replace(/^　/, "");
    return {
      id: `${id}-s${String(n).padStart(4, "0")}`,
      text: trimmed,
      tokens: tokenize(trimmed),
      translation: translation ? { text: translation, translator: n % 5 === 0 ? "ai" : "human" } : null,
      indent: text.startsWith("　"),
      line_start: lineStart,
    };
  };
  const block = (type: string, sentences: unknown[], extra: object = {}) => {
    blocks.push({
      id: `${id}-b${String(blocks.length + 1).padStart(4, "0")}`,
      type,
      sentences,
      image: null,
      translation: null,
      notes: [],
      gap_before: 0,
      ...extra,
    });
  };
  block("heading", [sentence(title, title === "第一章　鈴の音" ? "第一章　铃声" : "")], {
    layout: { page_break_before: false, page_break_after: false, align: "center", heading_level: 2 },
  });
  for (let round = 0; round < repeat; round += 1) {
    if (withMarkers && round > 0) {
      block("paragraph", [sentence(`### 第${round + 1}页`, "")]);
      if (round === 1) block("paragraph", [sentence("tt", "")]);
      if (round === 2) block("paragraph", [sentence("> **底本**：丘の図書館", "")]);
      if (round === 2) block("paragraph", [sentence("幕間", "")]);
    }
    for (const [ja, zh] of PARAGRAPHS) {
      const translated = round === 0 ? zh : round === 1 && zh ? zh : "";
      const parts = ja.match(/[^。？]+[。？」]*/g) ?? [ja];
      const zhParts = translated ? (translated.match(/[^。？]+[。？”]*/g) ?? [translated]) : [];
      block(
        "paragraph",
        parts.map((part, index) => sentence(part, zhParts[index] ?? "", index === 0)),
      );
    }
  }
  // 给第一段加一条注释和一个特殊注音，方便看弹出效果。
  const first = blocks[1] as { sentences: { id: string; text: string; ruby?: unknown[] }[]; notes: unknown[] };
  const s0 = first.sentences[0];
  const at = s0.text.indexOf("鈴");
  first.notes.push({
    id: "note-1",
    text: "这里的「鈴」指挂在门上的小铃铛，全书多次出现。",
    anchor: null,
    ranges: [{ sentence_id: s0.id, start: at, end: at + 1 }],
  });
  const lib = s0.text.indexOf("図書館");
  s0.ruby = [{ id: "ruby-1", start: lib, end: lib + 3, text: "ライブラリ", style: "above" }];
  return { chapter_id: id, blocks };
}

const chapters: Record<string, ReturnType<typeof buildChapter>> = {
  "content/ch01.json": buildChapter("ch01", "第一章　鈴の音", 6, true),
  "content/ch02.json": buildChapter("ch02", "第二章　雨の午後", 3, false),
};

const manifest = {
  spec_version: "2.2",
  manifest_package_id: "preview",
  title: "丘の図書館",
  authors: ["鈴原 しおり"],
  description: null,
  cover: null,
  source_lang: "ja",
  target_lang: "zh-CN",
  features: { phonetic: true, fine_translation: true, tokenized: true, audio: false },
  chapters: [
    { id: "ch01", title: "第一章　鈴の音", file: "content/ch01.json", word_count: 1800 },
    { id: "ch02", title: "第二章　雨の午後", file: "content/ch02.json", word_count: 900 },
  ],
  extensions: {},
};

const book = (index: number, title: string, author: string, opened: string | null) => ({
  library_id: `book-${index}`,
  bookId: `book-${index}`,
  projectId: `book-${index}`,
  manifest_package_id: null,
  title,
  authors: [author],
  source_lang: "ja",
  target_lang: "zh-CN",
  cover_blob_path: null,
  added_at: "2026-11-01T08:00:00Z",
  last_opened_at: opened,
  wordMode: "auto",
  sourceFormat: index % 2 ? "txt" : "srpkg",
});

// The hand-written spec 2.3 sample (samples/format-showcase, gitignored). Absent → no extra book.
const showcaseFiles = import.meta.glob("../../samples/format-showcase/**/*.json", {
  eager: true,
  import: "default",
}) as Record<string, unknown>;
const SHOWCASE_DIR = "../../samples/format-showcase/";
const showcaseManifest = showcaseFiles[`${SHOWCASE_DIR}manifest.json`] as typeof manifest | undefined;
const showcaseChapter = (file: unknown) => showcaseFiles[`${SHOWCASE_DIR}${file as string}`];
const isShowcase = (id: unknown) => id === "showcase" && showcaseManifest !== undefined;

const books = [
  ...(showcaseManifest
    ? [{ ...book(0, showcaseManifest.title, "SuzuRead", "2026-11-29T10:00:00Z"), library_id: "showcase", bookId: "showcase", projectId: "showcase" }]
    : []),
  book(1, "丘の図書館", "鈴原 しおり", "2026-11-21T10:00:00Z"),
  book(2, "ネバーランドの地図", "朝倉 ゆい", "2026-11-19T10:00:00Z"),
  book(3, "彼女と夏の終わりのとても長い長い題名の物語", "三好 渚", "2026-11-12T10:00:00Z"),
  book(4, "The Lighthouse Keeper", "E. Marlowe", "2026-11-03T10:00:00Z"),
  book(5, "星を数える夜", "高瀬 悠", null),
  book(6, "猫と珈琲", "森 はるか", null),
];

const history = [
  ["図書館", "としょかん", "图书馆", "丘の上の図書館には、古い鈴がひとつ掛かっている。"],
  ["夕暮れ", "ゆうぐれ", "黄昏", "夕暮れが近づくと、窓の外の雨は細くなった。"],
  ["言葉", "ことば", "语言；话语", "知らない言葉が多くて"],
  ["静か", "しずか", "安静的", "静かな午後だった。"],
  ["鈴", "すず", "铃，铃铛", "鈴がもう一度だけ鳴った。"],
].map(([text, phonetic, translation, context], index) => ({
  id: 100 - index,
  kind: "word",
  origin: index === 2 ? "ai" : "dictionary",
  text,
  lang: "ja",
  context,
  translation,
  phonetic,
  createdAt: new Date(Date.UTC(2026, 10, 21 - index, 9, 30)).toISOString(),
  libraryId: "book-1",
  projectId: null,
  sourceTitle: "丘の図書館",
  chapterId: "ch01",
  chapterTitle: "第一章　鈴の音",
  chapterFile: "content/ch01.json",
  blockId: "ch01-b0002",
  sentenceId: "ch01-s0002",
}));

const glossary = {
  collections: [
    {
      id: "g1",
      name: "丘の図書館 术语",
      revision: 1,
      entries: [
        { id: "e1", term: "鈴", reading: "すず", gloss: "铃", note: "不译作“铃铛”" },
        { id: "e2", term: "司書", reading: "ししょ", gloss: "图书管理员", note: null },
        { id: "e3", term: "丘の図書館", reading: null, gloss: "山丘图书馆", note: "书名同" },
      ],
    },
    { id: "g2", name: "通用人名", revision: 1, entries: [] },
  ],
  linkedIds: ["g1"],
};

const resource = (id: string, kind: string, name: string, installed: boolean, mb: number) => ({
  id,
  kind,
  language: "ja",
  displayName: name,
  engine: kind === "tokenizer" ? "lindera" : "jmdict",
  version: "2026.10",
  archiveUrl: "https://example.invalid/x.zip",
  archiveSha256: "0".repeat(64),
  archiveBytes: mb * 1024 * 1024,
  installedBytes: mb * 3 * 1024 * 1024,
  licenseName: "CC BY-SA 4.0",
  licenseUrl: "https://example.invalid/license",
  installed: installed
    ? {
        dictionaryId: id,
        resourceKind: kind,
        language: "ja",
        engine: "x",
        version: "2026.10",
        sha256: "0".repeat(64),
        sizeBytes: mb * 3 * 1024 * 1024,
        installedAt: "2026-11-02T08:00:00Z",
      }
    : null,
  updateAvailable: false,
});
const resources = [
  resource("ja-unidic", "tokenizer", "日语分词（UniDic）", true, 48),
  resource("ja-jmdict", "lexicon", "日语词典（JMdict）", true, 22),
  resource("ko-mecab", "tokenizer", "韩语分词（mecab-ko）", false, 35),
];

const AI_ANSWER =
  "这句话的主干是「鈴がひとつ掛かっている」。\n\n- **丘の上の**：山丘上的\n- **掛かっている**：「掛かる」的持续体，表示状态\n\n整体译为：山丘上的图书馆里，挂着一只旧铃。";

/** Streams `text`; a reading-page turn first announces its id and ends with its paragraph links. */
function stream(
  channel: { id: number },
  text: string,
  turn?: { turnId: number; refs: Record<string, string> },
) {
  const run = (window as unknown as { __TAURI_INTERNALS__: { runCallback(id: number, data: unknown): void } })
    .__TAURI_INTERNALS__.runCallback;
  const pieces = text.match(/[\s\S]{1,12}/g) ?? [];
  let index = 0;
  let sent = 0;
  if (turn) run(channel.id, { message: { kind: "turn", turnId: turn.turnId }, index: sent++ });
  return new Promise<void>((resolve) => {
    const tick = () => {
      if (index < pieces.length) {
        run(channel.id, { message: { kind: "delta", text: pieces[index] }, index: sent++ });
        index += 1;
        setTimeout(tick, 15);
      } else {
        const done = { kind: "done", finishReason: "stop", ...(turn ? { refs: turn.refs } : {}) };
        run(channel.id, { message: done, index: sent++ });
        resolve();
      }
    };
    tick();
  });
}

// Reading-page AI session: one turn already folded into memory, one answer with a paragraph
// link and a 【译文】 suggestion for 「扉を開けるたびに、それは小さく鳴った。」 (ch01-s0003).
const SUGGESTION = "【译文】每次推开门，它都会轻轻地响一下。";
type ReadingAskMock = { kind: string; sentenceId?: string; text?: string };
const aiTurns: unknown[] = [];
let nextTurnId = 1;
function addTurn(ask: ReadingAskMock, source: string | null, answer: string, refs: Record<string, string>, compressed = false) {
  const id = nextTurnId++;
  aiTurns.push({
    id,
    chapterId: "ch01",
    ask: {
      ask,
      chapterFile: "content/ch01.json",
      position: { blockId: "ch01-b0003", sentenceId: ask.sentenceId ?? null },
      focusTranslation: null,
      source,
    },
    answer,
    status: "done",
    refs,
    finishReason: "stop",
    error: null,
    compressed,
    createdAt: "2026-12-01 10:00:00",
  });
  return id;
}
addTurn(
  { kind: "question", text: "这本书讲的是什么？", focusSentenceId: null } as ReadingAskMock,
  null,
  "目前读到的部分里，故事发生在山丘上的图书馆 [P2]。",
  { "2": "ch01-b0002" },
  true,
);
addTurn(
  { kind: "sentence", sentenceId: "ch01-s0003" },
  "扉を開けるたびに、それは小さく鳴った。",
  `${SUGGESTION}\n\n「たびに」表示"每当……就……"，呼应 [P2] 里挂着的那只铃。`,
  { "2": "ch01-b0002" },
);

function readingAnswer(ask: ReadingAskMock) {
  if (ask.kind === "improve") return `${SUGGESTION}\n\n「响一下」比「响一声」更口语。`;
  if (ask.kind === "sentence") return `${SUGGESTION}\n\n${AI_ANSWER}`;
  return `${AI_ANSWER}\n\n铃第一次出现在 [P2]。`;
}

function taskAnswer(request: { kind: string; sentences?: string[]; lines?: unknown[] }) {
  if (request.kind === "draft") {
    return (request.sentences ?? []).map((_, i) => `[${i + 1}] （基稿）这是第 ${i + 1} 句的译文。`).join("\n");
  }
  return (request.lines ?? []).map((_, i) => `[${i + 1}] ${["heading", "noise", "body"][i % 3]}`).join("\n");
}

const aiServices = [
  {
    id: "default",
    name: "preview-model",
    baseUrl: "https://api.example.invalid/v1",
    model: "preview-model",
    noAuth: false,
    contextChars: 32000,
    hasApiKey: true,
  },
];
const aiRoles: { chat: string | null; translate: string | null; organize: string | null } = {
  chat: null,
  translate: null,
  organize: null,
};

const handlers: Record<string, (args: Args) => unknown> = {
  list_books: () => books,
  get_book: ({ bookId }) => books.find((b) => b.bookId === bookId) ?? books[0],
  book_for_project: ({ projectId }) => books.find((b) => b.projectId === projectId) ?? books[0],
  open_package: ({ libraryId }) => (isShowcase(libraryId) ? showcaseManifest : manifest),
  load_chapter: ({ libraryId, chapterFile }) =>
    isShowcase(libraryId) ? showcaseChapter(chapterFile) : chapters[chapterFile as string],
  load_project: ({ projectId }) => ({
    manifest: isShowcase(projectId) ? showcaseManifest : manifest,
    editor: {
      version: 1,
      txtSource: "preview.txt",
      currentPosition: null,
      translationBrief: "",
      sentences: {},
      deletedIds: [],
    },
  }),
  load_project_chapter: ({ projectId, chapterFile }) =>
    isShowcase(projectId) ? showcaseChapter(chapterFile) : chapters[chapterFile as string],
  save_project_chapter: () => [],
  save_editor_state: () => null,
  // Reader translation edits: applied to the in-memory chapters and recorded for scenario checks.
  apply_translations: ({ chapterFile, items }) => {
    const preview = window as unknown as { __previewWrites?: unknown[]; __failWrites?: boolean };
    if (preview.__failWrites) throw new Error("模拟写入失败");
    const writes = (preview.__previewWrites ??= []);
    const chapter = chapters[chapterFile as string];
    const applied: string[] = [];
    for (const item of items as { sentenceId: string; text: string; translator: string }[]) {
      writes.push({ chapterFile, ...item });
      const sentence = chapter?.blocks
        .flatMap((block) => (block as { sentences: { id: string; translation: unknown }[] }).sentences)
        .find((s) => s.id === item.sentenceId);
      if (!sentence) continue;
      sentence.translation = item.text.trim() ? { text: item.text, translator: item.translator } : null;
      applied.push(item.sentenceId);
    }
    return applied;
  },
  get_reading_progress: () => null,
  save_reading_progress: () => null,
  set_book_word_mode: () => null,
  prepare_book_import: () => ({
    importId: "imp-1",
    fileName: "新しい本.txt",
    format: "txt",
    title: "新しい本",
    authors: [],
    sourceLang: "ja",
    targetLang: "zh-CN",
    chapterCount: 1,
    sentenceCount: 4213,
    translatedCount: 0,
    hasTokens: false,
    hasPhonetics: false,
    excerpt: "丘の上の図書館には、古い鈴がひとつ掛かっている。扉を開けるたびに、それは小さく鳴った。",
  }),
  cancel_book_import: () => null,
  list_query_history: () => ({ items: history, nextCursor: null }),
  record_query_history: () => null,
  delete_query_history: () => null,
  glossary_workspace: () => glossary,
  save_glossary_collection: ({ collection }) => collection,
  link_book_glossaries: () => null,
  list_ai_services: () => aiServices,
  save_ai_service: ({ input }) => {
    const { apiKey: _key, ...fields } = input as Record<string, unknown> & { id: string | null };
    const id = fields.id ?? `svc-${aiServices.length + 1}`;
    const saved = { ...fields, id, name: fields.name || fields.model, hasApiKey: true };
    const index = aiServices.findIndex((s) => s.id === id);
    aiServices.splice(index < 0 ? aiServices.length : index, index < 0 ? 0 : 1, saved as never);
    return saved;
  },
  delete_ai_service: ({ serviceId }) => {
    aiServices.splice(aiServices.findIndex((s) => s.id === serviceId), 1);
    return null;
  },
  test_ai_service: () => ({ ok: true, message: "连接正常", latencyMs: 320, httpStatus: 200, model: "preview-model" }),
  get_ai_roles: () => {
    const effective = (id: string | null) =>
      aiServices.find((s) => s.id === id)?.id ?? aiServices[0]?.id ?? null;
    return { chat: effective(aiRoles.chat), translate: effective(aiRoles.translate), organize: effective(aiRoles.organize) };
  },
  save_ai_roles: ({ roles }) => Object.assign(aiRoles, roles as typeof aiRoles),
  stream_ai_chat: ({ onEvent }) => stream(onEvent as { id: number }, AI_ANSWER),
  stream_ai_task: ({ request, onEvent }) =>
    stream(onEvent as { id: number }, taskAnswer(request as { kind: string })),
  cancel_ai_chat: () => false,
  load_ai_session: () => aiTurns,
  clear_ai_session: () => void aiTurns.splice(0),
  stream_reading_chat: ({ request, onEvent }) => {
    const ask = (request as { ask: ReadingAskMock }).ask;
    const turnId = addTurn(ask, null, "", {});
    return stream(onEvent as { id: number }, readingAnswer(ask), { turnId, refs: { "2": "ch01-b0002" } }).then(
      () => turnId,
    );
  },
  retry_reading_turn: ({ turnId, onEvent }) =>
    stream(onEvent as { id: number }, AI_ANSWER, { turnId: turnId as number, refs: {} }).then(() => turnId),
  list_dictionary_resources: () => resources,
  refresh_dictionary_catalog: () => resources,
  get_language_capabilities: () => [
    {
      language: "ja",
      name: "日语",
      tokenizer: { status: "ready", name: "UniDic", resourceId: "ja-unidic" },
      lexicon: { status: "ready", name: "JMdict", resourceId: "ja-jmdict" },
    },
    {
      language: "ko",
      name: "韩语",
      tokenizer: { status: "missing", name: "mecab-ko", resourceId: "ko-mecab" },
      lexicon: { status: "unsupported", name: "", resourceId: null },
    },
  ],
  tokenize_text: ({ text }) => ({ status: "ok", tokens: tokenize(text as string) }),
  tokenize_texts: ({ texts }) => ({ status: "ok", tokens: (texts as string[]).map(tokenize) }),
  lookup_word: ({ surface, lemma }) => {
    const info = WORDS[(lemma as string) ?? ""] ?? WORDS[surface as string];
    if (!info) return { status: "not_found" };
    return {
      status: "ok",
      entries: [
        {
          sequence: 1,
          headwords: [info.lemma],
          readings: [info.phonetic],
          common: true,
          matchKind: "lemma",
          senses: [
            { pos: [info.pos], glosses: [{ language: "zh", text: info.gloss }] },
            { pos: [info.pos], glosses: [{ language: "en", text: "(preview) second sense" }] },
          ],
        },
      ],
    };
  },
};

export function installMockBackend() {
  mockWindows("main");
  mockConvertFileSrc("windows");
  // Book images: the showcase's come straight from the dev server, others stay unresolved.
  const internals = (window as unknown as { __TAURI_INTERNALS__: Record<string, unknown> })
    .__TAURI_INTERNALS__;
  const convert = internals.convertFileSrc as (path: string, protocol?: string) => string;
  internals.convertFileSrc = (path: string, protocol = "asset") =>
    protocol === "srpkg" && path.startsWith("showcase/")
      ? `/samples/format-showcase/${path.slice("showcase/".length)}`
      : convert(path, protocol);
  mockIPC(
    (cmd, args) => {
      const handler = handlers[cmd];
      if (handler) return handler((args ?? {}) as Args);
      if (cmd === "plugin:window|is_maximized") return false;
      if (!cmd.startsWith("plugin:")) console.warn(`[preview] 未模拟的命令：${cmd}`, args);
      return null;
    },
    { shouldMockEvents: true },
  );
}
