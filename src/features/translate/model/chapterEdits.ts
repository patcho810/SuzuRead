// 翻译工程编辑模型 —— 对内存 Chapter 的纯函数变更（§3/§4/§7 定死的规则）。
//
// 设计：所有导出函数都是纯函数——不改动入参，返回全新的 { chapter, editor }。
// 内容真相落在 Chapter（srpkg 结构），编辑态落在 EditorState sidecar（按 id 键控、稀疏存储）。
// 这样编辑会话可用返回值做 dirty 追踪与撤销/重做快照，纯逻辑也便于单测。
//
// 关键不变量：
// - id 唯一：allocId 扫描当前章所有 block/sentence id + editor.deletedIds 取未占用序号，
//   已删 id 记入 deletedIds 永不复用（防笔记/进度锚点错位）。block id 是跨语言对齐键尤其不能复用。
// - token 偏移是句内 UTF-16 下标：改 text / split / merge 后 tokens 一律清空并置 tokensStale。
// - 结构变化保留旧译文但标 translationStale（用户可参考旧译），不直接清空。
// - 文本块恒含至少一句（对齐 core 的 check_block_shape，方案 A）：insertBlock 带一个空句，
//   deleteSentence 删到最后一句时连块一起删。

import { toRaw } from "vue";
import type { Block, BlockType, Chapter, Sentence, Translation } from "../../../types/srpkg";
import {
  defaultBlockEditState,
  defaultSentenceEditState,
  isDefaultBlockEditState,
  isDefaultSentenceEditState,
  type BlockEditState,
  type EditorState,
  type SentenceEditState,
} from "../../../types/editor";

/** 一次编辑的产物：全新的 chapter + editor（入参不被改动）。 */
export interface EditResult {
  chapter: Chapter;
  editor: EditorState;
}

// ---- 内部工具 ---------------------------------------------------------------

/**
 * 深拷贝内容 + 编辑态，保证纯函数语义（入参不被改动）。
 *
 * toRaw 先剥响应式：会话层传进来的 chapter/editor 可能是 Vue 的 reactive Proxy，而
 * structuredClone 遇到任何 Proxy 都抛 DataCloneError（V8 行为）。剥到原始对象再 clone。
 * 会话层 chapter 是 shallowRef、editor 是 deep ref，两者 .value 都可能被包成 Proxy，
 * 统一 toRaw 兜底（对已是原始对象的入参 toRaw 是恒等，单测直接传 POJO 也安全）。
 */
function cloneState(chapter: Chapter, editor: EditorState): EditResult {
  return {
    chapter: structuredClone(toRaw(chapter)),
    editor: structuredClone(toRaw(editor)),
  };
}

function escapeRegExp(s: string): string {
  return s.replace(/[.*+?^${}()|[\]\\]/g, "\\$&");
}

/**
 * 分配一个未占用的 id：`{prefix}{NNN}`（三位补零）。
 * 扫描当前章所有 block/sentence id 外加 editor.deletedIds，取最大序号 +1。
 * deletedIds 运行时转 Set 查重（§7）。
 */
export function allocId(prefix: string, chapter: Chapter, editor: EditorState): string {
  const used = new Set<string>(editor.deletedIds);
  for (const block of chapter.blocks) {
    used.add(block.id);
    for (const s of block.sentences) used.add(s.id);
  }
  const re = new RegExp(`^${escapeRegExp(prefix)}(\\d+)$`);
  let max = 0;
  for (const id of used) {
    const m = id.match(re);
    if (m) {
      const n = Number.parseInt(m[1], 10);
      if (n > max) max = n;
    }
  }
  return `${prefix}${String(max + 1).padStart(3, "0")}`;
}

function findBlock(chapter: Chapter, blockId: string): Block {
  const block = chapter.blocks.find((b) => b.id === blockId);
  if (!block) throw new Error(`block not found: ${blockId}`);
  return block;
}

function sentenceIndex(block: Block, sentenceId: string): number {
  const idx = block.sentences.findIndex((s) => s.id === sentenceId);
  if (idx < 0) throw new Error(`sentence not found: ${sentenceId} in ${block.id}`);
  return idx;
}

function isTextBlock(block: Block): boolean {
  return block.type !== "image";
}

/** 稀疏写入句编辑态：合并 patch，落回全默认则删 key（保持 sidecar 精简）。 */
function patchSentenceState(
  editor: EditorState,
  id: string,
  patch: Partial<SentenceEditState>,
): void {
  const cur = editor.sentences[id] ?? defaultSentenceEditState();
  const next = { ...cur, ...patch };
  if (isDefaultSentenceEditState(next)) delete editor.sentences[id];
  else editor.sentences[id] = next;
}

/** 稀疏写入块编辑态。 */
function patchBlockState(editor: EditorState, id: string, patch: Partial<BlockEditState>): void {
  const cur = editor.blocks[id] ?? defaultBlockEditState();
  const next = { ...cur, ...patch };
  if (isDefaultBlockEditState(next)) delete editor.blocks[id];
  else editor.blocks[id] = next;
}

/** 记录已删 id（Set 语义，序列化为数组）；顺带清除其稀疏编辑态。 */
function recordDeleted(editor: EditorState, ...ids: string[]): void {
  const set = new Set(editor.deletedIds);
  for (const id of ids) {
    set.add(id);
    delete editor.sentences[id];
    delete editor.blocks[id];
  }
  editor.deletedIds = [...set];
}

function isHighSurrogate(code: number): boolean {
  return code >= 0xd800 && code <= 0xdbff;
}

function isLowSurrogate(code: number): boolean {
  return code >= 0xdc00 && code <= 0xdfff;
}

/** 空/空白译文视作「无译文」。 */
function hasTranslation(t: Translation | null): boolean {
  return t !== null && t.text.length > 0;
}

// ---- 句级编辑 ---------------------------------------------------------------

/**
 * 改某句原文：清空 tokens 并置 stale。text 一变 token 的 UTF-16 偏移即失效（validate 必拒），
 * MVP 无分词器故清空而非重算。若已有译文，保留 text 但置 translationStale（原文已改，译文待复核）。
 * 允许 newText 为空（草稿中间态；导出前的 project_export_check 才拦空句）。
 */
export function editSentenceText(
  chapter: Chapter,
  editor: EditorState,
  blockId: string,
  sentenceId: string,
  newText: string,
): EditResult {
  const next = cloneState(chapter, editor);
  const block = findBlock(next.chapter, blockId);
  const sentence = block.sentences[sentenceIndex(block, sentenceId)];

  const hadTranslation = hasTranslation(sentence.translation);
  sentence.text = newText;
  sentence.tokens = [];

  patchSentenceState(next.editor, sentenceId, {
    textModified: true,
    tokensStale: true,
    ...(hadTranslation ? { translationStale: true } : {}),
  });
  return next;
}

/**
 * 以 UTF-16 偏移把一句拆成两句。原句保留原 id（前半），新片段取新 id（后半）。
 * 两句 tokens 都清空；原译文保留给前半句并置 translationStale（可参考旧译）；后半句无译文。
 * offset 硬校验：必须是合法 UTF-16 字符边界（不切 surrogate pair）、`0 < offset < text.length`
 * （禁止空切分）；非法即抛错，不产出空句。
 */
export function splitSentence(
  chapter: Chapter,
  editor: EditorState,
  blockId: string,
  sentenceId: string,
  offsetUtf16: number,
): EditResult {
  const next = cloneState(chapter, editor);
  const block = findBlock(next.chapter, blockId);
  const idx = sentenceIndex(block, sentenceId);
  const sentence = block.sentences[idx];
  const text = sentence.text;

  if (!Number.isInteger(offsetUtf16)) {
    throw new Error(`split offset must be an integer, got ${offsetUtf16}`);
  }
  if (offsetUtf16 <= 0 || offsetUtf16 >= text.length) {
    throw new Error(
      `split offset ${offsetUtf16} out of range (0, ${text.length}) — empty split not allowed`,
    );
  }
  if (
    isHighSurrogate(text.charCodeAt(offsetUtf16 - 1)) &&
    isLowSurrogate(text.charCodeAt(offsetUtf16))
  ) {
    throw new Error(`split offset ${offsetUtf16} falls inside a surrogate pair`);
  }

  const firstText = text.slice(0, offsetUtf16);
  const secondText = text.slice(offsetUtf16);
  const hadTranslation = hasTranslation(sentence.translation);

  // 前半句：保留原 id + 原译文（置 stale），tokens 清空。
  sentence.text = firstText;
  sentence.tokens = [];

  // 后半句：新 id，续写行（line_start=false），无译文。
  const fragmentId = allocId(`${blockId}-s`, next.chapter, next.editor);
  const fragment: Sentence = {
    id: fragmentId,
    text: secondText,
    tokens: [],
    translation: null,
    indent: false,
    line_start: false,
  };
  block.sentences.splice(idx + 1, 0, fragment);

  patchSentenceState(next.editor, sentenceId, {
    textModified: true,
    tokensStale: true,
    ...(hadTranslation ? { translationStale: true } : {}),
  });
  patchSentenceState(next.editor, fragmentId, { tokensStale: true });
  return next;
}

/**
 * 合并两句相邻句（second 紧跟 first）。保留首句 id，次句 id 记入 deletedIds。
 * text = first.text + second.text；tokens 清空。译文合并（§3）：
 * 都有 → 拼接并 stale；仅一句有 → 留那句并 stale；都无 → null。
 * 合并后 translated=false（需重新确认）。
 */
export function mergeSentences(
  chapter: Chapter,
  editor: EditorState,
  blockId: string,
  firstId: string,
  secondId: string,
): EditResult {
  const next = cloneState(chapter, editor);
  const block = findBlock(next.chapter, blockId);
  const firstIdx = sentenceIndex(block, firstId);
  const secondIdx = sentenceIndex(block, secondId);
  if (secondIdx !== firstIdx + 1) {
    throw new Error(`mergeSentences requires adjacent sentences (${firstId}, ${secondId})`);
  }
  const first = block.sentences[firstIdx];
  const second = block.sentences[secondIdx];

  const firstHas = hasTranslation(first.translation);
  const secondHas = hasTranslation(second.translation);
  let merged: Translation | null;
  if (firstHas && secondHas) {
    merged = {
      text: first.translation!.text + second.translation!.text,
      translator: first.translation!.translator,
    };
  } else if (firstHas) {
    merged = first.translation;
  } else if (secondHas) {
    merged = second.translation;
  } else {
    merged = null;
  }

  first.text = first.text + second.text;
  first.tokens = [];
  first.translation = merged;
  block.sentences.splice(secondIdx, 1);

  patchSentenceState(next.editor, firstId, {
    textModified: true,
    tokensStale: true,
    translated: false,
    translationStale: merged !== null,
  });
  recordDeleted(next.editor, secondId);
  return next;
}

/**
 * 在 afterSentenceId 之后插入一空句（afterSentenceId 为 null 则插到块首）。
 * 新 id、空 text / 空 tokens / null translation、独立成行。编辑态默认（未译/未改）。
 */
export function insertSentence(
  chapter: Chapter,
  editor: EditorState,
  blockId: string,
  afterSentenceId: string | null,
): EditResult {
  const next = cloneState(chapter, editor);
  const block = findBlock(next.chapter, blockId);
  if (!isTextBlock(block)) throw new Error(`cannot insert sentence into image block ${blockId}`);

  const at = afterSentenceId === null ? 0 : sentenceIndex(block, afterSentenceId) + 1;
  const id = allocId(`${blockId}-s`, next.chapter, next.editor);
  const sentence: Sentence = {
    id,
    text: "",
    tokens: [],
    translation: null,
    indent: false,
    line_start: true,
  };
  block.sentences.splice(at, 0, sentence);
  return next;
}

/**
 * 删除一句：id 记入 deletedIds。若这是文本块的最后一句，连块一起删（方案 A：文本块恒含句）。
 */
export function deleteSentence(
  chapter: Chapter,
  editor: EditorState,
  blockId: string,
  sentenceId: string,
): EditResult {
  const next = cloneState(chapter, editor);
  const blockIdx = next.chapter.blocks.findIndex((b) => b.id === blockId);
  if (blockIdx < 0) throw new Error(`block not found: ${blockId}`);
  const block = next.chapter.blocks[blockIdx];
  const idx = sentenceIndex(block, sentenceId);

  block.sentences.splice(idx, 1);

  if (block.sentences.length === 0 && isTextBlock(block)) {
    // 文本块删空 → 连块一起删，块 id 也记入 deletedIds。
    next.chapter.blocks.splice(blockIdx, 1);
    recordDeleted(next.editor, sentenceId, blockId);
  } else {
    recordDeleted(next.editor, sentenceId);
  }
  return next;
}

/**
 * 注入/更新一句译文。空/空白 text 视作清除译文（translation=null）。
 * 非空则写 translation.text + translator，置 translated=true、清 translationStale。
 */
export function injectTranslation(
  chapter: Chapter,
  editor: EditorState,
  blockId: string,
  sentenceId: string,
  text: string,
  translator: Translation["translator"] = "human",
): EditResult {
  const next = cloneState(chapter, editor);
  const block = findBlock(next.chapter, blockId);
  const sentence = block.sentences[sentenceIndex(block, sentenceId)];

  if (text.trim().length === 0) {
    sentence.translation = null;
    patchSentenceState(next.editor, sentenceId, {
      translated: false,
      translationStale: false,
      translationImported: false,
      reviewNeeded: false,
    });
  } else {
    sentence.translation = { text, translator };
    patchSentenceState(next.editor, sentenceId, {
      translated: translator === "human",
      translationStale: false,
      translationImported: false,
      reviewNeeded: translator !== "human",
    });
  }
  return next;
}

// ---- 块级编辑 ---------------------------------------------------------------

/**
 * 把一个文本块从 atSentenceId 处拆成两块。前块保留原 id + 前半句，后块取新块 id + 后半句。
 * 句 id 保持不变（保护笔记/进度锚点）。要求切点两侧都非空（`0 < idx < len`，满足方案 A）。
 */
export function splitBlock(
  chapter: Chapter,
  editor: EditorState,
  blockId: string,
  atSentenceId: string,
): EditResult {
  const next = cloneState(chapter, editor);
  const blockIdx = next.chapter.blocks.findIndex((b) => b.id === blockId);
  if (blockIdx < 0) throw new Error(`block not found: ${blockId}`);
  const block = next.chapter.blocks[blockIdx];
  if (!isTextBlock(block)) throw new Error(`cannot split image block ${blockId}`);
  const idx = sentenceIndex(block, atSentenceId);
  if (idx <= 0 || idx >= block.sentences.length) {
    throw new Error(`splitBlock at ${atSentenceId} would leave an empty block`);
  }

  const tail = block.sentences.splice(idx);
  const newBlockId = allocId(`${next.chapter.chapter_id}-b`, next.chapter, next.editor);
  const newBlock: Block = {
    id: newBlockId,
    type: block.type,
    sentences: tail,
    image: null,
    translation: null,
    notes: [],
    gap_before: 0,
  };
  next.chapter.blocks.splice(blockIdx + 1, 0, newBlock);
  return next;
}

/**
 * 合并两个相邻文本块（second 紧跟 first）。保留首块 id，次块 id 记入 deletedIds。
 * 次块的句直接追加到首块（句 id 保持不变）。图片块不可合并。
 */
export function mergeBlocks(
  chapter: Chapter,
  editor: EditorState,
  firstBlockId: string,
  secondBlockId: string,
): EditResult {
  const next = cloneState(chapter, editor);
  const firstIdx = next.chapter.blocks.findIndex((b) => b.id === firstBlockId);
  const secondIdx = next.chapter.blocks.findIndex((b) => b.id === secondBlockId);
  if (firstIdx < 0) throw new Error(`block not found: ${firstBlockId}`);
  if (secondIdx < 0) throw new Error(`block not found: ${secondBlockId}`);
  if (secondIdx !== firstIdx + 1) {
    throw new Error(`mergeBlocks requires adjacent blocks (${firstBlockId}, ${secondBlockId})`);
  }
  const first = next.chapter.blocks[firstIdx];
  const second = next.chapter.blocks[secondIdx];
  if (!isTextBlock(first) || !isTextBlock(second)) {
    throw new Error(`cannot merge image blocks (${firstBlockId}, ${secondBlockId})`);
  }

  first.sentences.push(...second.sentences);
  next.chapter.blocks.splice(secondIdx, 1);
  recordDeleted(next.editor, secondBlockId);
  return next;
}

/**
 * 在 afterBlockId 之后插入一个新文本块（afterBlockId 为 null 则插到章首）。
 * 新块带一个空句（方案 A：文本块恒含句，对齐 check_block_shape）。
 */
export function insertBlock(
  chapter: Chapter,
  editor: EditorState,
  afterBlockId: string | null,
  blockType: BlockType = "paragraph",
): EditResult {
  if (blockType === "image") throw new Error("insertBlock does not support image blocks (MVP)");
  const next = cloneState(chapter, editor);

  const at =
    afterBlockId === null ? 0 : next.chapter.blocks.findIndex((b) => b.id === afterBlockId) + 1;
  if (afterBlockId !== null && at === 0) throw new Error(`block not found: ${afterBlockId}`);

  const blockId = allocId(`${next.chapter.chapter_id}-b`, next.chapter, next.editor);
  const sentence: Sentence = {
    id: `${blockId}-s001`,
    text: "",
    tokens: [],
    translation: null,
    indent: false,
    line_start: true,
  };
  const block: Block = {
    id: blockId,
    type: blockType,
    sentences: [sentence],
    image: null,
    translation: null,
    notes: [],
    gap_before: 0,
  };
  next.chapter.blocks.splice(at, 0, block);
  return next;
}

/**
 * 删除整块：块 id 与其所有句 id 都记入 deletedIds（防复用）。
 */
export function deleteBlock(chapter: Chapter, editor: EditorState, blockId: string): EditResult {
  const next = cloneState(chapter, editor);
  const blockIdx = next.chapter.blocks.findIndex((b) => b.id === blockId);
  if (blockIdx < 0) throw new Error(`block not found: ${blockId}`);
  const block = next.chapter.blocks[blockIdx];

  const ids = [blockId, ...block.sentences.map((s) => s.id)];
  next.chapter.blocks.splice(blockIdx, 1);
  recordDeleted(next.editor, ...ids);
  return next;
}

/**
 * 改块类型（paragraph/heading/note 互转；不涉及 image）。句内容不变。
 */
export function setBlockType(
  chapter: Chapter,
  editor: EditorState,
  blockId: string,
  blockType: BlockType,
): EditResult {
  if (blockType === "image")
    throw new Error("setBlockType cannot turn a block into an image (MVP)");
  const next = cloneState(chapter, editor);
  const block = findBlock(next.chapter, blockId);
  if (!isTextBlock(block)) throw new Error(`cannot retype image block ${blockId}`);
  block.type = blockType;
  return next;
}

/**
 * 人工打标/清除某块的「待复核」。纯编辑态变更（不动内容），稀疏写入 sidecar。
 */
export function setBlockReviewNeeded(
  chapter: Chapter,
  editor: EditorState,
  blockId: string,
  reviewNeeded: boolean,
): EditResult {
  const next = cloneState(chapter, editor);
  findBlock(next.chapter, blockId); // 归属校验：块须存在。
  patchBlockState(next.editor, blockId, { reviewNeeded });
  return next;
}

/**
 * 人工标记/清除某句的“待复核”。只改 sidecar，不动正文内容。
 */
export function setSentenceReviewNeeded(
  chapter: Chapter,
  editor: EditorState,
  blockId: string,
  sentenceId: string,
  reviewNeeded: boolean,
): EditResult {
  const next = cloneState(chapter, editor);
  const block = findBlock(next.chapter, blockId);
  sentenceIndex(block, sentenceId);
  patchSentenceState(next.editor, sentenceId, { reviewNeeded });
  return next;
}

/** Human confirmation changes review state, never the translation's origin. */
export function confirmTranslation(
  chapter: Chapter,
  editor: EditorState,
  blockId: string,
  sentenceId: string,
): EditResult {
  const next = cloneState(chapter, editor);
  const block = findBlock(next.chapter, blockId);
  const sentence = block.sentences[sentenceIndex(block, sentenceId)];
  if (sentence.translation?.text.trim())
    patchSentenceState(next.editor, sentenceId, {
      translated: true,
      translationStale: false,
      reviewNeeded: false,
    });
  return next;
}
