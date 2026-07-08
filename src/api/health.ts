// invoke 封装 —— 前端与 Rust 命令层的唯一通道。
import { invoke } from "@tauri-apps/api/core";

export interface HealthReport {
  migration_version: number | null;
  ok: boolean;
}

/** 探活：确认前端 → invoke → Rust → SQLite 链路通。 */
export function healthCheck(): Promise<HealthReport> {
  return invoke<HealthReport>("health_check");
}
