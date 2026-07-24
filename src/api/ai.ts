import { invoke } from "@tauri-apps/api/core";

export interface AiSettings {
  baseUrl: string;
  model: string;
  noAuth: boolean;
  /** 仅表示 keyring 中是否已有密钥；后端永远不会返回明文。 */
  hasApiKey: boolean;
}

export interface AiSettingsInput {
  baseUrl: string;
  model: string;
  noAuth: boolean;
  /** null 表示沿用已保存的密钥；无需鉴权时后端会忽略并清除旧密钥。 */
  apiKey: string | null;
}

export interface AiConnectionTestResult {
  ok: boolean;
  message: string;
  latencyMs: number;
  httpStatus: number | null;
  model: string | null;
}

export function getAiSettings(): Promise<AiSettings> {
  return invoke<AiSettings>("get_ai_settings");
}

export function saveAiSettings(input: AiSettingsInput): Promise<AiSettings> {
  return invoke<AiSettings>("save_ai_settings", { input });
}

export function testAiConnection(input: AiSettingsInput): Promise<AiConnectionTestResult> {
  return invoke<AiConnectionTestResult>("test_ai_connection", { input });
}
