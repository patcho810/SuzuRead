# SuzuRead Project Architecture

## 2026-09-29 统一书籍更新

书架统一使用 `BookRecord`；旧 `packages.library_id` 保持稳定，通过新 `books` 表关联一个 editable project。阅读、图片协议、精译访问同一份工程内容，词表以 SQLite `book_terms` 为真相。TXT / srpkg 导入拆为 Rust 原生选择与预览、配置确认两阶段；取消不入书架。旧包首次打开时迁移内容，旧工程首次列书时建立独立书籍身份，历史和续读 ID 保持。

`get_language_capabilities` 向导入/阅读/独立词典页提供统一能力清单。日语继续使用 IPADIC/JMdict；英语词边界内置，ECDICT 是单独安装的 SQLite lexicon。点词和手动查询共用结果组件，AI 结果独立呈现。主导航为书架、词典、查询历史；`/projects` 兼容重定向至书架，旧精译深链仍有效。

快照携带 `extensions.suzuread` 词表与读音修订，不自动继承“已确认”状态。详见 [统一书籍方案](unified-books.md) 与 [存储设计](../src-tauri/src/books/DESIGN.md)。以下旧分层介绍中“包内容只读”仅指原始导入 ZIP，不再指运行时书籍内容。

这份文档用于快速理解当前 SuzuRead 项目的整体结构。真正代码目录在：

```text
D:\MyProject\SuzuRead\SuzuRead
```

上一级 `D:\MyProject\SuzuRead` 主要放项目说明、约束文档和辅助笔记。

## 1. 项目目标

SuzuRead 是一个 Tauri 2 桌面应用，目标是把外语阅读、AI 辅助翻译、主动学习串成闭环。

当前 MVP 分阶段推进：

```text
W1  脚手架：Tauri + Vue + Rust workspace + SQLite
W2  .srpkg 核心格式、CLI 打包、导入、书架
W3  阅读界面
W4  AI provider 设置与调用
W5  选区翻译、查询历史入库
W6  CLI 打磨、错误状态、快捷键、文档
```

当前代码状态（2026-09-29）：阅读器、翻译工程、离线分词/查词已实现；OpenAI-compatible 流式调用与查询历史持久化已接通。旧 W1–W6 是最初规划，最新进度见 [progress.md](progress.md)。

## 2. 技术栈

```text
桌面壳        Tauri 2
前端          Vue 3 + TypeScript + Naive UI + Pinia + Vue Router
后端          Rust
数据库        SQLite，Rust 侧通过 sqlx::SqlitePool 访问
包格式        .srpkg = ZIP + JSON manifest + chapter JSON + assets
包工具        Rust CLI: srpkg-cli
构建工具      pnpm + Vite + Cargo workspace
```

## 3. 顶层目录

```text
SuzuRead/
├─ Cargo.toml
├─ package.json
├─ vite.config.ts
├─ src/
├─ src-tauri/
├─ crates/
│  └─ srpkg-core/
├─ tools/
│  └─ srpkg-cli/
├─ samples/
├─ log/
└─ dist/ / target/ / node_modules/
```

关键点：

- `Cargo.toml` 是 Rust workspace 根。
- `package.json` 管 Vue/Tauri 前端命令。
- `src/` 是 Vue 前端。
- `src-tauri/` 是 Tauri Rust 后端。
- `crates/srpkg-core/` 是 `.srpkg` 格式核心库。
- `tools/srpkg-cli/` 是打包 CLI。
- `samples/demo/` 是 demo 包源目录。
- `samples/demo.srpkg` 是已打好的 demo 包。

## 4. Rust Workspace

根 `Cargo.toml` 声明六个 workspace member：

```text
Cargo workspace
├─ crates/srpkg-core
├─ crates/srpkg-lang
├─ src-tauri
├─ tools/srpkg-cli
├─ tools/dictionary-pack
└─ tools/jmdict-pack
```

### crates/srpkg-core

这是最核心、最底层的包格式库，不依赖 Tauri，也不访问数据库。

职责：

```text
manifest.rs   .srpkg 数据结构定义
reader.rs     SafeZipReader，安全读取 ZIP
writer.rs     PackageBuilder，写入 ZIP 包
validate.rs   格式完整性校验
segment.rs    源文本自动分句
limits.rs     ZIP 读取大小和数量限制
error.rs      格式库错误类型
```

所有 `.srpkg` 生产者和消费者都依赖它：

```text
srpkg-cli  ─┐
            ├─ depends on srpkg-core
Tauri app ──┘
```

这样打包工具和运行时不会各自维护一套格式定义。

### src-tauri

Tauri 应用后端。

职责：

```text
lib.rs                 Tauri app 启动、插件、AppState、command 注册
state.rs               AppState：SqlitePool、AiService、DictionaryManager
error.rs               后端统一错误类型
db/mod.rs              SQLite 初始化、迁移
db/packages.rs         packages 表访问层
db/history.rs          查询结果归档、字面搜索、游标分页与删除
db/readings.rs         本书词表、读音纠错、按书籍隔离与事务替换
db/projects.rs         翻译工程索引
commands/package.rs    导入、列表、打开、读章、删除
commands/readings.rs   修订命令、对照书包校验原文 UTF-16 位置
migrations/*.sql       SQLite 表结构
capabilities/*.json    Tauri 权限清单
```

后端是系统安全边界。前端不能直接访问文件、DB、网络，必须通过 Tauri command。

### tools/srpkg-cli

命令行打包工具。

当前主要命令：

```text
cargo run -p srpkg-cli -- pack samples/demo -o samples/demo.srpkg
```

它会：

```text
读取 manifest.json
读取 content/*.json
收集 assets
写成 .srpkg zip
再用 SafeZipReader + validate::full_check 自检
```

CLI 支持两种章节输入：

```text
完整格式：blocks
源格式：paragraphs，CLI 自动分句成 sentences
```

## 5. 前端架构

前端在 `src/`：

```text
src/
├─ main.ts
├─ App.vue
├─ router/
│  └─ index.ts
├─ api/
│  ├─ health.ts
│  └─ package.ts
├─ stores/
│  └─ settings.ts
├─ types/
│  └─ srpkg.ts
└─ features/
   ├─ library/
   ├─ reader/
   ├─ history/
   └─ settings/
```

### App.vue

应用外壳：

```text
NConfigProvider
└─ NLayout
   ├─ 左侧导航栏
   └─ 内容区 RouterView
```

当前 reader 路由会隐藏左侧导航，让阅读界面全屏显示。

### router/index.ts

当前路由：

```text
/library             书架
/reader/:libraryId   阅读页
/projects            翻译工程列表
/translate/:projectId 翻译工作台
/history             历史
/settings            设置
/about               关于
```

### api/package.ts

前端对 Tauri command 的封装。

```text
importPackage()
listPackages()
openPackage(libraryId)
loadChapter(libraryId, chapterFile)
deletePackage(libraryId)
```

前端不碰路径，只传 `libraryId` 和章节文件名。

### types/srpkg.ts

前端手写的 `.srpkg` 类型镜像，必须和 Rust 的 `manifest.rs` 保持同步。

后续如果改格式，要同步改：

```text
crates/srpkg-core/src/manifest.rs
src/types/srpkg.ts
crates/srpkg-core/src/validate.rs tests
samples/demo.srpkg
```

## 6. `.srpkg` 格式

当前 spec 是 `2.1`，兼容旧 `2.0` 包。

包结构：

```text
book.srpkg
├─ manifest.json
├─ content/
│  ├─ ch01.json
│  └─ ch02.json
└─ assets/
   └─ ...
```

核心数据模型：

```text
Manifest
└─ chapters: ChapterMeta[]

Chapter
└─ blocks: Block[]

Block
├─ paragraph / heading / note
│  └─ sentences: Sentence[]
└─ image
   └─ image: ImagePayload

Sentence
├─ id
├─ text
├─ tokens: Token[]
└─ translation
```

token 偏移规则非常重要：

```text
Token.s / Token.e 是 UTF-16 code unit 下标
相对的是所在 Sentence.text
不是整个 block
也不是 Rust byte index
```

这样前端可以直接按 JS `String` 下标渲染 ruby 注音。

## 7. 安全边界

这是项目最重要的架构约束。

### 前端没有直接权限

前端不应该有：

```text
fs:*
sql:*
http:*
store:*
shell:*
```

前端只能：

```text
Vue UI
└─ invoke(...)
   └─ Rust command
      ├─ SQLite
      ├─ 文件读取
      ├─ AI HTTP
      └─ OS dialog/keyring
```

### `.srpkg` 永远是不可信输入

所有读取必须经过：

```text
SafeZipReader
```

它负责：

```text
拒绝绝对路径
拒绝 ..
拒绝反斜杠
拒绝 Windows 盘符路径
拒绝控制字符
限制 entry 数量
限制单文件大小
边解压边计数，防 zip bomb
```

包内任何路径，包括 `chapter.file`、`image.src`，都必须走安全校验。

### DB 主键不信任包内 ID

数据库主键：

```text
library_id = Rust 后端生成的 UUID v4
```

manifest 里的：

```text
manifest_package_id
```

只作为来源标识保存，不作为数据库主键。

这样恶意包不能伪造 ID 覆盖另一本书的进度或历史。

## 8. 数据库架构

SQLite 迁移在：

```text
src-tauri/migrations/20260626000001_init.sql
```

当前表：

```text
packages
reading_progress
history
vocabulary
ai_cache
settings
```

当前已实现访问层：

```text
db/packages.rs
db/progress.rs
db/projects.rs
db/dictionaries.rs
db/settings.rs
db/history.rs
db/readings.rs
```

`vocabulary` 与 `ai_cache` 仍是预留表。后续迁移另有 `projects`、词典资源索引；20260929000001 迁移为 `history` 补充工程来源、句子定位与幂等键。

20260929000002 新增 `book_terms` 和 `reading_corrections`，按应用内 `library_id` 隔离，删除书籍时级联清理。它们是本地修订，不写回只读书包；详细决策和安全边界见 [读音纠错与词表](reading-corrections.md)。

主要数据含义：

```text
packages           已导入书籍
reading_progress   阅读进度
history            查询 / 翻译历史
book_terms         本书固定读音、译名与备注
reading_corrections 句内特定位置的读音修正
vocabulary         学习模块词库
ai_cache           AI 结果缓存
settings           非敏感设置 KV
```

## 9. 导入流程

导入 `.srpkg` 的完整链路：

```text
用户点击“导入 .srpkg”
└─ 前端 invoke("import_package")
   └─ Rust 弹出文件选择器
      └─ Rust 拿到本地路径
         ├─ tokio::fs::read
         ├─ sha256_hex 去重
         ├─ SafeZipReader::open
         ├─ validate::full_check
         ├─ 复制到 app_data_dir/packages/<library_id>.srpkg
         ├─ 写入 packages 表
         └─ 返回 PackageRecord 给前端
```

注意：文件路径不返回给前端。

## 10. 阅读流程

当前阅读页链路：

```text
用户在书架点击一本书
└─ router.push("/reader/:libraryId")
   └─ ReaderView mounted
      ├─ openPackage(libraryId)
      │  ├─ Rust 根据 library_id 找内部包路径
      │  ├─ SafeZipReader 打开
      │  ├─ 返回 manifest
      │  └─ 更新 last_opened_at
      └─ loadChapter(libraryId, chapterFile)
         ├─ Rust 读取内部 .srpkg
         ├─ SafeZipReader 读取章节 JSON
         └─ 返回 Chapter
```

前端根据 `chapter.blocks` 渲染：

```text
heading / paragraph / note  -> sentences
image                       -> image placeholder
```

当前模式：

```text
原文      只显示原文
注音      token 有 phonetic 时显示 ruby
双语      原文 + ruby + translation
```

## 11. 当前页面状态

已可用：

```text
书架导入
书架列表
删除书籍
打开阅读页
读取 manifest
读取章节
原文 / 注音 / 双语切换
reading_progress 续读
包内图片资产显示
设置页 AI 服务配置（OpenAI-compatible + keyring + 连接测试）
真实 AI 流式对话（阅读页 / 翻译工程右侧面板，Channel 推送，可停止 / 重试）
查词弹窗「问 AI」
查词弹窗「修正读音」、本书词表管理、本地持久化与 AI 词表参考
查询历史持久化：离线查词、AI 词/句解析、自由问答
历史页搜索 / 分类 / 分页 / 展开回答 / 删除 / 回到来源
翻译工程编辑 / 保存 / 撤销重做 / 术语表 / 导出
```

尚未接入：

```text
ai_cache 结果缓存
完整多轮会话恢复
任意拖选文字翻译
多 provider（Anthropic / Ollama 原生 API）
拖拽导入
学习模块
一键逐句 AI 翻译、阅读包转可编辑工程、词表随包携带（见 AI 翻译工作流设计）
```

## 12. 常用命令

都从内层目录执行：

```text
cd D:\MyProject\SuzuRead\SuzuRead
```

前端构建：

```text
pnpm build
```

Tauri 开发：

```text
pnpm tauri dev
```

Rust 测试：

```text
cargo test
```

重新打 demo 包：

```text
cargo run -p srpkg-cli -- pack samples/demo -o samples/demo.srpkg
```

只测核心库某类测试：

```text
cargo test -p srpkg-core split_sentences
```

## 13. 改动时的判断顺序

### 改 UI

通常只碰：

```text
src/features/*
src/App.vue
src/router/index.ts
src/api/*
```

如果需要后端数据，再新增 Tauri command。

### 改 `.srpkg` 格式

必须同步：

```text
crates/srpkg-core/src/manifest.rs
crates/srpkg-core/src/validate.rs
src/types/srpkg.ts
samples/demo/*
samples/demo.srpkg
```

### 改导入 / 读取逻辑

优先检查：

```text
crates/srpkg-core/src/reader.rs
crates/srpkg-core/src/validate.rs
src-tauri/src/commands/package.rs
```

不能绕过 `SafeZipReader`。

### 改数据库

需要：

```text
新增 migration
更新 db/*.rs 访问层
更新 command
更新前端 api wrapper
```

## 14. 一句话架构图

```text
Vue UI
  ↓ invoke
Tauri commands
  ↓
Rust AppState + SQLite + SafeZipReader
  ↓
.srpkg packages stored under app_data_dir

srpkg-cli
  ↓
srpkg-core
  ↓
produces .srpkg consumed by Tauri app
```
