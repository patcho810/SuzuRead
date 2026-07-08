// 与 crates/srpkg-core/src/manifest.rs 的 serde 结构一一对齐。
// W1: 手写。计划中的 ts-rs 自动生成在后续接入，替换本文件。

export const SPEC_VERSION = "2.0";

export interface Manifest {
  spec_version: string;
  /** 来源标识，仅参考；DB 主键另用自生成的 library_id。 */
  manifest_package_id: string;
  title: string;
  authors: string[];
  description: string | null;
  cover: string | null;
  source_lang: string;
  target_lang: string;
  features: Features;
  chapters: ChapterMeta[];
  extensions: unknown;
}

export interface Features {
  phonetic: boolean;
  fine_translation: boolean;
  tokenized: boolean;
  audio: boolean;
}

export interface ChapterMeta {
  id: string;
  title: string;
  file: string;
  word_count: number | null;
}

export interface Chapter {
  chapter_id: string;
  blocks: Block[];
}

export type BlockType = "paragraph" | "heading" | "image" | "note";

// sentences / image 并存且互斥。文本类块（paragraph/heading/note）带非空
// sentences；image 块带 image。互斥性由 Rust 侧 validate 的 check_block_shape
// 保证，前端渲染按 type 分支即可。tagged enum 备选见记忆 srpkg-block-model。
export interface Block {
  id: string;
  type: BlockType;
  /** 文本类块的句数组（句级对齐 / 高亮单位）；图片块为空。 */
  sentences: Sentence[];
  /** 图片块的图片载荷；文本类块为 null。 */
  image: ImagePayload | null;
  /** 图片块的图注精译（文本块译文下沉到各句，不用此字段）。 */
  translation: Translation | null;
  notes: Note[];
}

/** 句级单位：高亮 / 切换 / 双语对齐的基本粒度。token 偏移相对本句 text。 */
export interface Sentence {
  /** 句稳定 ID，章内唯一（续读定位 / 笔记锚点）。 */
  id: string;
  text: string;
  tokens: Token[];
  /** 本句精译，与句一对一。 */
  translation: Translation | null;
}

/** 图片块载荷。src 为包内相对路径，读取走 Tauri 命令返回字节，前端不直连文件系统。 */
export interface ImagePayload {
  src: string;
  alt: string | null;
  caption: string | null;
  width: number | null;
  height: number | null;
}

export interface Token {
  /** 句内 UTF-16 code unit 起始下标（含）。 */
  s: number;
  /** 句内 UTF-16 code unit 结束下标（不含）；严格 s < e。 */
  e: number;
  surface: string;
  phonetic: string | null;
  lemma: string | null;
  pos: string | null;
}

export type TranslatorKind = "human" | "mt" | "ai";

export interface Translation {
  text: string;
  translator: TranslatorKind;
}

export interface Note {
  text: string;
  anchor: string | null;
}
