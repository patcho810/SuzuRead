// 阅读模块共享类型（跨组件复用的小类型放这里）。
export type ViewMode = "original" | "ruby" | "bilingual";

export interface TokenAnchor {
  top: number;
  right: number;
  bottom: number;
  left: number;
  width: number;
  height: number;
}
