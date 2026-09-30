# Unified books

`BookStore`（相邻的 `books.rs`）统一书架身份、可编辑内容、导入预览和词表。阅读与精译访问同一本书；导出只创建快照。

依赖 Rust 文件操作、SQLite `packages/books/projects`、`srpkg-core::SafeZipReader` 和现有 `EditorState`。前端经 `src/api/books.ts` 调用 `commands/books.rs`；只传应用生成的 ID，不传文件系统路径。

使用：书架选择 TXT 或 `.srpkg` → 确认语言/信息/辅助方式 → 导入。阅读顶部「精译」进入同书编辑；「阅读」先保存再返回。

测试：`cargo test -p suzuread books:: --offline`。`tests.rs` 覆盖导入取消/失败重试/去重、日英重开、旧包/工程迁移、词表共享、快照往返与路径隔离。

参见 [设计](DESIGN.md)、[完整方案](../../../../docs/unified-books.md)。
