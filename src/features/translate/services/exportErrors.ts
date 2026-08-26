import type { ValidationIssue } from "../../../types/editor";

/** 导出校验失败的领域错误，供页面区别于网络或文件系统错误。 */
export class ExportCheckFailed extends Error {
  constructor(public issues: ValidationIssue[]) {
    super("导出校验未通过");
    this.name = "ExportCheckFailed";
  }
}

/** Rust 当前通过错误字符串携带 JSON issues；解析失败即视为普通错误。 */
export function parseExportIssues(error: unknown): ValidationIssue[] | null {
  const message =
    typeof error === "string" ? error : error instanceof Error ? error.message : String(error);
  const start = message.indexOf("[");
  const end = message.lastIndexOf("]");
  if (start === -1 || end < start) return null;
  try {
    const parsed: unknown = JSON.parse(message.slice(start, end + 1));
    return Array.isArray(parsed) ? (parsed as ValidationIssue[]) : null;
  } catch {
    return null;
  }
}
