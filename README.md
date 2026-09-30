# SuzuRead

面向外语阅读与翻译的 Tauri 2 桌面应用，使用 Vue 3 / TypeScript 前端与 Rust / SQLite 后端。

目前支持日英 TXT / `.srpkg` 预览导入、统一书籍的阅读与精译模式、日语注音纠错、JMdict / ECDICT 离线查词、共享本书词表、快照导出、OpenAI-compatible 流式 AI 助手，以及查询历史保存、搜索和来源定位。

## 开发

需要 Node.js、pnpm、Rust 和 Tauri 2 对应平台的构建环境。在本目录执行：

```sh
pnpm install
pnpm tauri dev
```

`pnpm dev` 只启动前端；文件、数据库、词典和 AI 调用需要 Tauri 宿主。API Key 在设置页填写，由 Rust 保存在系统 keyring 中。

## 检查

```sh
pnpm check:frontend
cargo fmt --all -- --check
cargo clippy --workspace --all-targets -- -D warnings
cargo test --workspace
```

`pnpm check` 会依次运行上述前后端检查。`pnpm build` 执行 TypeScript 检查与前端生产构建。

## 项目结构

- `src/features/`：阅读、翻译、助手、历史、词典设置等业务界面与状态逻辑。
- `src/api/`：Tauri 调用封装，前端不直接访问文件、数据库或 AI 网络接口。
- `src-tauri/`：命令、服务、数据库与迁移。
- `crates/srpkg-core/`：共享的包格式读写与校验；所有不可信包读取经过 SafeZipReader。
- `crates/srpkg-lang/`：语言及分词能力。
- `tools/`：书籍、词典打包工具；`samples/`：示例内容。

## 文档

- [当前进度](docs/progress.md)
- [统一书籍与语言能力](docs/unified-books.md)
- [ECDICT 构建与本地安装](tools/ecdict-pack/README.md)
- [项目架构](docs/project-architecture.md)
- [阅读器布局与数据流](docs/reader-layout-structure.md)
- [词典资源](docs/dictionary-resources.md)
- [读音纠错与本书词表](docs/reading-corrections.md)
- [AI 翻译工作流设计（待实现）](docs/ai-translation-workflow.md)
- [查询历史设计](src/features/history/DESIGN.md)

查询历史保存成功的词典结果和已完成的 AI 回答；聊天会话本身仍为内存态。AI 缓存、任意选区翻译、学习/复习模块尚待实现。

读音纠错入口为日语阅读页点词后的「修正读音」；顶部「本书词表」管理固定读音、译名和备注。阅读与精译共用修订，重开保留，并随 `.srpkg` 快照携带。英语词边界内置，ECDICT 通过设置中的「安装本地 ECDICT 词典包」安装一次后即可断网查询；本轮尚未发布英语词典的线上资源。
