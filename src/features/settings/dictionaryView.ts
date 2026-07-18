import type { DictionaryInstallProgress, DictionaryResource } from "../../api/dictionary";

export type ResourceAction = "install" | "update" | "cancel" | "none";

export function resourceAction(
  resource: DictionaryResource,
  progress: DictionaryInstallProgress | undefined,
): ResourceAction {
  if (progress) return "cancel";
  if (!resource.installed) return "install";
  if (resource.updateAvailable) return "update";
  return "none";
}

export function formatBytes(bytes: number): string {
  if (bytes < 1024 * 1024) return `${Math.max(1, Math.round(bytes / 1024))} KB`;
  return `${(bytes / 1024 / 1024).toFixed(bytes < 10 * 1024 * 1024 ? 1 : 0)} MB`;
}

export function progressPercent(value: DictionaryInstallProgress): number {
  if (value.phase !== "downloading") return value.phase === "complete" ? 100 : 96;
  return value.totalBytes > 0
    ? Math.min(100, (value.downloadedBytes / value.totalBytes) * 100)
    : 0;
}

export function phaseLabel(value: DictionaryInstallProgress): string {
  if (value.phase === "verifying") return "正在校验";
  if (value.phase === "installing") return "正在安装";
  if (value.phase === "complete") return "安装完成";
  return `${formatBytes(value.downloadedBytes)} / ${formatBytes(value.totalBytes)}`;
}
