// 阅读模块共享类型（跨组件复用的小类型放这里）。
/** 翻译预览模式：bilingual = 段落对照；interlinear = 逐句对照。 */
export type ViewMode = "original" | "bilingual" | "interlinear";

export interface TokenAnchor {
  top: number;
  right: number;
  bottom: number;
  left: number;
  width: number;
  height: number;
}
