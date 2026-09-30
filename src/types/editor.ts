// 与 src-tauri/src/editor.rs 的 serde 结构一一对齐（手工镜像，同 srpkg.ts 约定）。
//
// editor.json sidecar：编辑器私有状态，导出 .srpkg 时丢弃。
// 核心原则：srpkg 结构 = 内容真相；本文件描述的 metadata = 编辑状态。
// 绝不把 text / tokens / translation 塞进 editor 状态（那会变成第二套内容格式）。
//
// 稀疏存储：sentences / blocks 只存「至少有一字段非默认」的条目，
// 查不到 key 用 defaultSentenceEditState() / defaultBlockEditState() 兜底。

/** editor.json 顶层结构版本，随 sidecar schema 演进递增。 */
export const EDITOR_STATE_VERSION = 1;

export interface EditorState {
  /** sidecar 结构版本。 */
  version: number;
  /** 来源 txt 的文件名（仅文件名，不存全路径）。 */
  txtSource: string | null;
  /** 续编定位。 */
  currentPosition: EditPosition | null;
  /** 上次校验遗留的问题（导出/保存回填，供 UI 展示）。 */
  lastValidation: ValidationIssue[];
  /** key = sentence.id，稀疏存储（见文件头）。 */
  sentences: Record<string, SentenceEditState>;
  /** key = block.id，稀疏存储。 */
  blocks: Record<string, BlockEditState>;
  /** 已删除 id（防复用，避免笔记/进度锚点错位）。运行时当 Set 用，序列化为数组。 */
  deletedIds: string[];
  /** 本书术语列表（编辑期私有参考，导出时随 sidecar 丢弃，不进包）。 */
  glossary: GlossaryEntry[];
}

/** 一条术语：本书编辑期常用参考（原文 → 译名 + 备注）。存 sidecar，导出丢弃，读者看不到。 */
export interface GlossaryEntry {
  /** 稳定 id（前端生成，列表 key / 增删定位）。 */
  id: string;
  /** 术语原文。 */
  term: string;
  /** 读音/注音（可选，如日文假名）。 */
  reading?: string | null;
  /** 译名（这本书里统一采用的译法）。 */
  gloss: string;
  /** 备注（可选，如用法/出处提示）。 */
  note?: string | null;
}

export interface SentenceEditState {
  /** 包内已有译文；确认不会改变来源。 */
  translationImported?: boolean;
  /** 译文已人工注入/确认。 */
  translated: boolean;
  /** 原文被改过。 */
  textModified: boolean;
  /** 改 text 后置真，重分词后清。 */
  tokensStale: boolean;
  /** 原文已改但保留旧译文 → UI「原文已改，译文待复核」。 */
  translationStale: boolean;
  /** 人工打标待复核。 */
  reviewNeeded: boolean;
}

export interface BlockEditState {
  reviewNeeded: boolean;
}

export interface EditPosition {
  chapterFile: string;
  blockId: string | null;
  sentenceId: string | null;
}

export interface ValidationIssue {
  chapterFile: string;
  blockId: string;
  sentenceId: string | null;
  code: string;
  message: string;
}

/** 句编辑态默认值：未译 / 未改 / 不 stale / 不需复核。 */
export function defaultSentenceEditState(): SentenceEditState {
  return {
    translated: false,
    textModified: false,
    tokensStale: false,
    translationStale: false,
    reviewNeeded: false,
  };
}

/** 块编辑态默认值。 */
export function defaultBlockEditState(): BlockEditState {
  return { reviewNeeded: false };
}

/** 空 sidecar：新建工程 / editor.json 缺失时的兜底。 */
export function emptyEditorState(): EditorState {
  return {
    version: EDITOR_STATE_VERSION,
    txtSource: null,
    currentPosition: null,
    lastValidation: [],
    sentences: {},
    blocks: {},
    deletedIds: [],
    glossary: [],
  };
}

/** 句编辑态是否全为默认（用于稀疏 GC：全默认的 key 保存时丢弃）。 */
export function isDefaultSentenceEditState(s: SentenceEditState): boolean {
  return (
    !s.translationImported &&
    !s.translated &&
    !s.textModified &&
    !s.tokensStale &&
    !s.translationStale &&
    !s.reviewNeeded
  );
}

/** 块编辑态是否全为默认。 */
export function isDefaultBlockEditState(b: BlockEditState): boolean {
  return !b.reviewNeeded;
}
