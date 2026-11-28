// 与 src-tauri/src/editor.rs 的 serde 结构一一对齐（手工镜像，同 srpkg.ts 约定）。
//
// editor.json sidecar：编辑器私有状态，导出 .srpkg 时丢弃。
// 核心原则：srpkg 结构 = 内容真相；本文件描述的 metadata = 编辑状态。
// 绝不把 text / tokens / translation 塞进 editor 状态（那会变成第二套内容格式）。
//
// 稀疏存储：sentences / blocks 只存「至少有一字段非默认」的条目，
// 查不到 key 用 defaultSentenceEditState() 兜底。

/** editor.json 顶层结构版本，随 sidecar schema 演进递增。 */
export const EDITOR_STATE_VERSION = 1;

export interface EditorState {
  /** sidecar 结构版本。 */
  version: number;
  /** 来源 txt 的文件名（仅文件名，不存全路径）。 */
  txtSource: string | null;
  /** 续编定位。 */
  currentPosition: EditPosition | null;
  /** 译者给本书的翻译要求（文体、人称等），生成 AI 基稿时附带。旧 sidecar 没有此字段。 */
  translationBrief?: string;
  /** key = sentence.id，稀疏存储（见文件头）。旧 sidecar 里的其他字段读入后忽略。 */
  sentences: Record<string, SentenceEditState>;
  /** 已删除 id（防复用，避免笔记/进度锚点错位）。运行时当 Set 用，序列化为数组。 */
  deletedIds: string[];
}

export interface SentenceEditState {
  /** 原文被改过。 */
  textModified: boolean;
  /** 改 text 后置真，重分词后清。 */
  tokensStale: boolean;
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

/** 句编辑态默认值：未改原文。 */
export function defaultSentenceEditState(): SentenceEditState {
  return { textModified: false, tokensStale: false };
}

/** 空 sidecar：新建工程 / editor.json 缺失时的兜底。 */
export function emptyEditorState(): EditorState {
  return {
    version: EDITOR_STATE_VERSION,
    txtSource: null,
    currentPosition: null,
    translationBrief: "",
    sentences: {},
    deletedIds: [],
  };
}

/** 句编辑态是否全为默认（用于稀疏 GC：全默认的 key 保存时丢弃）。 */
export function isDefaultSentenceEditState(s: SentenceEditState): boolean {
  return !s.textModified && !s.tokensStale;
}
