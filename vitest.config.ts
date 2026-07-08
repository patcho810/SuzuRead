import { defineConfig } from "vitest/config";

// 单元测试配置，与 Tauri 专用的 vite.config.ts 分开，互不干扰。
// 目前只测纯逻辑（utils/composables），不需要浏览器环境，用默认 node environment。
export default defineConfig({
  test: {
    include: ["src/**/*.{test,spec}.ts"],
    environment: "node",
  },
});
