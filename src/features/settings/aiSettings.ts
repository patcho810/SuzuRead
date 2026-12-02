import type { AiService, AiServiceInput } from "../../api/ai";

/** 与 Rust 侧一致的上下文长度默认值与范围（单位：字）。 */
export const DEFAULT_CONTEXT_CHARS = 32_000;
export const MIN_CONTEXT_CHARS = 8_000;
export const MAX_CONTEXT_CHARS = 400_000;
export const CONTEXT_PRESETS = [
  { label: "省钱", chars: 8_000 },
  { label: "标准", chars: DEFAULT_CONTEXT_CHARS },
  { label: "充分", chars: 80_000 },
] as const;

export interface AiServiceDraft {
  /** null 表示正在添加新服务。 */
  id: string | null;
  name: string;
  baseUrl: string;
  model: string;
  noAuth: boolean;
  contextChars: number | null;
  apiKey: string;
}

export type AiConnectionState = "unverified" | "testing" | "success" | "error";

export function newServiceDraft(): AiServiceDraft {
  return {
    id: null,
    name: "",
    baseUrl: "",
    model: "",
    noAuth: false,
    contextChars: DEFAULT_CONTEXT_CHARS,
    apiKey: "",
  };
}

export function draftOf(service: AiService): AiServiceDraft {
  const { id, name, baseUrl, model, noAuth, contextChars } = service;
  return { id, name, baseUrl, model, noAuth, contextChars, apiKey: "" };
}

export function isServiceDraftReady(draft: AiServiceDraft): boolean {
  const chars = draft.contextChars;
  return (
    draft.baseUrl.trim().length > 0 &&
    draft.model.trim().length > 0 &&
    chars !== null &&
    chars >= MIN_CONTEXT_CHARS &&
    chars <= MAX_CONTEXT_CHARS
  );
}

export function toServiceInput(draft: AiServiceDraft): AiServiceInput {
  const apiKey = draft.apiKey.trim();
  return {
    id: draft.id,
    name: draft.name.trim(),
    baseUrl: draft.baseUrl.trim(),
    model: draft.model.trim(),
    noAuth: draft.noAuth,
    contextChars: Math.round(draft.contextChars ?? DEFAULT_CONTEXT_CHARS),
    apiKey: draft.noAuth || !apiKey ? null : apiKey,
  };
}
