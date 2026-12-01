// 与 crates/srpkg-core/src/manifest.rs 的 serde 结构一一对齐。
// W1: 手写。计划中的 ts-rs 自动生成在后续接入，替换本文件。

import type { BlockLayout, InlineImage, InlineMark, RubyAnnotation, TextRange } from "./layout";

export const SPEC_VERSION = "2.3";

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
  /** Recorded only; the reader always lays text out horizontally. */
  writing_mode?: "horizontal" | "vertical" | null;
  page_progression?: "ltr" | "rtl" | null;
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

export type BlockType = "paragraph" | "heading" | "image" | "note" | "separator";

/** Text blocks carry sentences; image and separator blocks never do. */
export function isTextBlockType(type: BlockType): boolean {
  return type === "paragraph" || type === "heading" || type === "note";
}

// sentences / image 并存且互斥。文本类块（paragraph/heading/note）带非空
// sentences；image 块带 image；separator（分隔线）两者都没有。形状由 Rust 侧
// validate 的 check_block_shape 保证，前端按 type 分支即可。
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
  /**
   * 本块之前的额外空行数（排版信号，spec 2.1）。
   * 0 = 常规段距；n > 0 = 源文此块前多空了 n 行，渲染时放大块间留白。
   * 老 2.0 包无此字段，serde 缺省为 0。
   */
  gap_before: number;
  /** Literal normalized whitespace from import; preserved by editing and export. */
  source_spacing?: { before: string; after: string } | null;
  /** Spec 2.2; absent on legacy packages. */
  layout?: BlockLayout | null;
}

/** 句级单位：高亮 / 切换 / 双语对齐的基本粒度。token 偏移相对本句 text。 */
export interface Sentence {
  /** 句稳定 ID，章内唯一（续读定位 / 笔记锚点）。 */
  id: string;
  text: string;
  tokens: Token[];
  /** 本句精译，与句一对一。 */
  translation: Translation | null;
  /**
   * 本句所在源码行是否有段首缩进（排版信号，spec 2.1）。
   * true = 叙述行，渲染时首行缩进两格；false = 对话/顶格行。
   * 老 2.0 包无此字段，serde 缺省为 false。
   */
  indent: boolean;
  /**
   * 本句是否为其所在源码行的起始句（排版信号，spec 2.1）。
   * true = 行首句，渲染时另起一行；false = 同行续写句，内联接在前句后。
   * 分句仍逐句独立（点句翻译 / 高亮粒度），仅渲染分组用此字段。
   * 老 2.0 包无此字段，serde 缺省为 true（每句各自成行）。
   */
  line_start: boolean;
  ruby?: RubyAnnotation[];
  /** Inline styling; one value per character per attribute. */
  marks?: InlineMark[];
  /** Inline images displayed in place of the text they cover. */
  inline_images?: InlineImage[];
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
  id?: string | null;
  text: string;
  anchor: string | null;
  ranges?: TextRange[];
}
