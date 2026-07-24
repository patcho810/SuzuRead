import type { AiSettingsInput } from "../../api/ai";

export interface AiSettingsDraft {
  baseUrl: string;
  model: string;
  noAuth: boolean;
  apiKey: string;
}

export type AiConnectionState = "unconfigured" | "unverified" | "testing" | "success" | "error";

export interface AiStatusMeta {
  label: string;
  type: "default" | "info" | "success" | "error";
}

export function isAiSettingsReady(draft: AiSettingsDraft): boolean {
  return draft.baseUrl.trim().length > 0 && draft.model.trim().length > 0;
}

export function toAiSettingsInput(draft: AiSettingsDraft): AiSettingsInput {
  const apiKey = draft.apiKey.trim();
  return {
    baseUrl: draft.baseUrl.trim(),
    model: draft.model.trim(),
    noAuth: draft.noAuth,
    apiKey: draft.noAuth || !apiKey ? null : apiKey,
  };
}

export function aiStatusMeta(state: AiConnectionState): AiStatusMeta {
  if (state === "testing") return { label: "测试中", type: "info" };
  if (state === "success") return { label: "连接正常", type: "success" };
  if (state === "error") return { label: "测试失败", type: "error" };
  if (state === "unverified") return { label: "未验证", type: "default" };
  return { label: "未配置", type: "default" };
}
