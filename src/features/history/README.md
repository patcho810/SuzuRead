# 查询历史

保存并回顾成功的离线查词、AI 句子解析和自由问答，使阅读与翻译结果在离开页面后仍然可查。

## 职责与依赖

- `HistoryView.vue`：分页列表、类型筛选、搜索、展开回答、删除确认与来源链接。
- `useQueryHistory.ts`：异步分页、搜索防抖、过期请求隔离与删除状态。
- `queryArchive.ts`：Reader / Translate 提供来源快照，结果完成后调用归档接口。
- `historyLocation.ts`：来源路由参数；阅读页和翻译页只在现有章节内定位。
- `src/api/history.ts` → Tauri history commands → `src-tauri/src/db/history.rs` → SQLite。
- 回答复用 assistant 的安全 Markdown 渲染；词典结果以纯文本显示。

## 使用

在阅读页查词或使用 AI，在翻译页请求建议；完成后进入侧栏「历史记录」，或点击翻译页查询面板中的「全部历史」。搜索支持原文、上下文、回答与书名。展开可读完整结果，点击「回到原文」定位来源句子。

测试：`pnpm test` 与 `cargo test -p suzuread --lib db::history --offline`。

归档仅保存成功结果，不恢复完整聊天会话，不提供 AI 缓存或学习复习功能。详细取舍见 [DESIGN.md](DESIGN.md)。
