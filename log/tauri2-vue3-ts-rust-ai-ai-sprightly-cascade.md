# SuzuRead — 阅读 / 翻译 / 学习 三合一桌面应用

## Context

从零立项，目标是一款桌面应用，把"沉浸式阅读外语作品"与"主动语言学习"串成闭环：

- **阅读**：打开预先打包好的 `.srpkg` 文件，默认仅显示原文；用户可切换到注音、双语等模式；可选词句调 AI 翻译并自动入库历史。除了 AI 翻译，还需要"精译文本"（人工高质量译文）作为段落级参考，因此需要自定义文件格式承载原文 + 分词 + 注音 + 精译的对齐。
- **翻译（v0.2）**：用户导入原文 → 工具辅助翻译 → 打包成 `.srpkg` 发布。
- **学习（v0.3）**：基于阅读期间积累的词句历史，做听音辨词、看词选义等练习。

技术栈已定：Tauri 2 + Vue 3 + TS + Rust。MVP 聚焦阅读模块，顺手做一个最简 CLI 打包工具解决"无内容可读"的问题。多语言走通用框架（先搭骨架，不绑死任一语言），AI 同时支持云端 API（OpenAI 兼容 / Anthropic）与本地（Ollama）。

## 关键技术决策

| 项 | 选择 | 理由 |
|---|---|---|
| 包格式 | `.srpkg` = Zip 容器 + JSON 元数据，类 EPUB | 业界通用心智模型；调试可直接解压查看；增量更新友好 |
| 对齐粒度 | 段（block）级 | 句级在跨语言情况下成本极高、收益有限；段级足够支撑双语对照 |
| 注音承载 | 包内预生成 tokens（含 surface/phonetic/lemma），运行时仅渲染 | 客户端不必内置分词器，多语言扩展只需打包侧实现 |
| UI 库 | Naive UI | TS 完善、零额外依赖、桌面观感 |
| 状态 | Pinia | Vue 3 原生方案 |
| DB | SQLite，**Rust 侧直接用 `sqlx::SqlitePool`**，前端只通过 invoke 调用命令 | 核心逻辑全在 Rust，前端不应直接执行 SQL；避免在 capabilities 中开放 `sql:*` 权限；迁移用 `sqlx::migrate!` |
| AI 流式传输 | Tauri 2 `Channel<T>` | 不向 invoke 暴露 `BoxStream`；command 返回 `()` 或 stream_id，chunk 通过 channel 推到前端 |
| AI 密钥 | `keyring` crate → OS 密钥环 | 不要明文落盘 |
| AI 抽象 | Rust trait `AiProvider`，OpenAI 兼容 / Anthropic / Ollama 三实现 | 覆盖国内大多数 OpenAI 兼容服务（DeepSeek / 智谱 / Moonshot），通过 base_url 切换 |
| 工作区 | **Cargo workspace**，root 一个 `Cargo.toml` | `src-tauri` / `tools/srpkg-cli` / `crates/srpkg-core` 共用格式定义与读写代码 |
| Token offset | **UTF-16 code unit** | 与 JS 字符串原生一致，前端选区/高亮直接映射；Rust 端用 `encode_utf16()` 转换；CI 中加校验 |
| TS 类型生成 | **`ts-rs`** 由 `srpkg-core` 与 `src-tauri` 的 serde 结构自动产出 `src/types/generated/*.ts` | 手写易漂移；MVP 即接入；`cargo test` 触发生成，CI 校验生成结果未漂 |
| 内部库主键 | **`library_id`**（uuid v4，DB 生成）；manifest 里的 `package_id` 改名 `manifest_package_id` 仅作来源标识 | `.srpkg` 是不可信输入，恶意包可伪造 `package_id` 覆盖进度/历史；DB 主键必须由我们生成；用 `checksum`（sha256）去重 |
| 资产读取 | 自定义协议 `srpkg://{library_id}/{asset_path}` 由 Rust 注册处理器 | 不开 `fs:*` 又要在前端 `<img src>` 显示包内封面/插图；自定义协议天然支持 webview 引用，且能在 Rust 内做路径与 library_id 鉴权 |

## `.srpkg` 文件格式（v1.0）

```
my-novel.srpkg (Zip)
├── manifest.json          # 包元信息
├── content/
│   ├── ch01.json          # 每章一个 JSON，懒加载
│   └── ch02.json
├── assets/                # 可选：封面、插图、音频
│   └── cover.jpg
└── extras/notes.json      # 可选：术语表、译者注
```

**manifest.json**（关键字段）

```jsonc
{
  "spec_version": "1.0",
  "manifest_package_id": "uuid",   // 来源标识，仅参考；DB 主键另用 library_id
  "title": "...", "authors": ["..."], "description": "...",
  "cover": "assets/cover.jpg",
  "source_lang": "ja", "target_lang": "zh-CN",
  "features": {
    "phonetic": true,         // tokens 是否带注音
    "fine_translation": true, // 是否带精译
    "tokenized": true,
    "audio": false
  },
  "chapters": [
    { "id": "ch01", "title": "...", "file": "content/ch01.json", "word_count": 1234 }
  ],
  "extensions": {}            // 留口
}
```

**章节 JSON**（核心是 block 对齐）

```jsonc
{
  "chapter_id": "ch01",
  "blocks": [
    {
      "id": "ch01-s001",           // 稳定 ID = 跨语言对齐键
      "type": "paragraph",          // paragraph | heading | image | note
      "original": {
        "text": "今日は晴れです。",
        "tokens": [                  // 可选；存在则可渲染 ruby
          // s/e 为 UTF-16 code unit 偏移（与 JS String 原生一致）
          { "s": 0, "e": 2, "surface": "今日", "phonetic": "きょう",
            "lemma": "今日", "pos": "noun" }
        ]
      },
      "translation": {               // 精译，与 block.id 一对一
        "text": "今天是晴天。",
        "translator": "human"        // human | mt | ai
      },
      "notes": []
    }
  ]
}
```

## 项目结构（Cargo workspace）

root `Cargo.toml` 声明 workspace，三成员共享依赖版本：

```toml
[workspace]
resolver = "2"
members = ["src-tauri", "tools/srpkg-cli", "crates/srpkg-core"]

[workspace.dependencies]
serde = { version = "1", features = ["derive"] }
serde_json = "1"
zip = { version = "2", default-features = false, features = ["deflate"] }
thiserror = "1"
anyhow = "1"
tokio = { version = "1", features = ["macros", "rt-multi-thread", "fs", "io-util"] }
uuid = { version = "1", features = ["v4", "serde"] }
sha2 = "0.10"
```

`crates/srpkg-core` 暴露格式相关的 serde 结构（`Manifest`、`Chapter`、`Block`、`Token`）和读 / 写 / 校验函数；`src-tauri` 与 `srpkg-cli` 都依赖它，保证打包与运行时对同一格式定义。

```
D:/MyProject/SuzuRead/
├── Cargo.toml                              # workspace root（仅 Rust）
├── package.json, pnpm-lock.yaml, vite.config.ts, tsconfig.json, index.html
├── src/                                    # Vue 前端
│   ├── main.ts, App.vue
│   ├── router/index.ts
│   ├── stores/ (library, reader, history, settings)
│   ├── api/ (package, library, ai, history)     # invoke 封装
│   ├── features/
│   │   ├── library/   (LibraryView, PackageCard)
│   │   ├── reader/    (ReaderView, BlockRenderer, RubyToken, BilingualBlock,
│   │   │              SelectionPopover, TranslationDrawer, ViewModeSwitcher,
│   │   │              useSelection, useReadingProgress, useViewMode)
│   │   ├── translate/ (v0.2 占位)
│   │   ├── learn/     (v0.3 占位)
│   │   ├── history/
│   │   └── settings/  (AiProviderEditor)
│   ├── types/ (srpkg.ts, ai.ts, db.ts)     # 与 Rust serde 对齐
│   ├── styles/, locales/
├── crates/srpkg-core/                      # 共享：格式定义 + 读写 + 校验
│   ├── Cargo.toml
│   └── src/
│       ├── lib.rs
│       ├── manifest.rs                     # Manifest / Chapter / Block / Token serde
│       ├── reader.rs                       # 安全 zip 读取（见"Zip 安全"）
│       ├── writer.rs                       # zip 打包
│       └── validate.rs                     # spec_version、tokens 边界、UTF-16 offset 校验
├── src-tauri/                              # Tauri 应用主体
│   ├── Cargo.toml                          # depends on srpkg-core
│   ├── build.rs, tauri.conf.json
│   ├── capabilities/default.json           # Tauri 2 能力清单（具体见下）
│   ├── migrations/                         # sqlx::migrate! 读取
│   │   └── 20260626000001_init.sql
│   └── src/
│       ├── main.rs, lib.rs, error.rs, config.rs
│       ├── state.rs                        # AppState { pool: SqlitePool, ai: AiRegistry, ... }
│       ├── commands/  (library, package, ai, history)
│       ├── ai/        (mod, openai, anthropic, ollama, prompt, keyring, stream)
│       ├── lang/      (traits, registry)   # MVP 仅骨架
│       └── db/        (mod, packages, history, progress, vocabulary)
├── tools/srpkg-cli/                        # 顺手做的打包 CLI
│   ├── Cargo.toml                          # depends on srpkg-core
│   └── src/main.rs
└── samples/                                # 本地样例包，gitignore
```

## Zip 安全（按不可信输入处理）

`crates/srpkg-core/src/reader.rs` 实现一层 `SafeZipReader`，所有读路径必须经过它：

- **路径合法化**：拒绝绝对路径、`..` 段、反斜杠、控制字符；解压前把 entry 名规整成 `Path::new` 后逐段校验，禁止逃逸出包根虚拟目录。
- **符号链接**：`zip` crate 默认不展开 symlink，但仍要在 entry 类型上显式拒绝非常规条目（设备文件、目录硬链接等）。
- **预算上限**（常量定义在 `srpkg_core::limits`，可被调用方覆盖）：
  - `MAX_TOTAL_UNCOMPRESSED`：默认 512 MiB
  - `MAX_FILE_UNCOMPRESSED`：单文件默认 32 MiB（章节）/ 16 MiB（manifest）
  - `MAX_ENTRIES`：默认 4096
  - `MAX_MANIFEST_BYTES`：1 MiB，先读 manifest 拒绝过大文件，再决定是否继续
- **边解压边计数（核心防御）**：不信任 zip header 报的 `uncompressed_size`，每个 entry 通过 `Read::take(limit).read_to_end(&mut buf)` 包装，单文件超 `MAX_FILE_UNCOMPRESSED` 立即中止；累加 `MAX_TOTAL_UNCOMPRESSED`，超出立即中止。这一步先于压缩比检查。
- **压缩比**：作为告警阈值而非硬失败——`MAX_COMPRESSION_RATIO`（默认 ≥ 1000，JSON 高度可压缩属正常）只用于日志/审计上报；真正的 bomb 防御靠上面"边解压边计数"+ 文件/总量上限。
- **校验时机**：导入入库前完整跑一遍 `validate::full_check(pkg)`，对每个 block 的 tokens：
  - `0 <= s < e <= text.encode_utf16().count()`（严格 `s < e`，空 token 直接拒绝）
  - `s`、`e` 必须落在 Rust `char` 边界对应的 UTF-16 index 上——不能切进 surrogate pair。实现上把原文做一次 `(char_idx_in_utf16, byte_idx)` 映射，token 端点必须命中映射点。
  - `decode_utf16_slice(text, s..e) == token.surface`，文本与 token 表面形不一致直接拒绝。
  - tokens 按 `s` 升序、互不交叉（`tokens[i].e <= tokens[i+1].s`）。
  - 此外校验：manifest schema、`spec_version` 兼容、章节文件存在、`block.id` 唯一。
- **运行时读取**：`load_chapter` 仍走同一 `SafeZipReader`，不缓存原始 zip 解压结果到磁盘（避免遗留路径）；按需读 + 内存中 LRU。

## Tauri 2 Capabilities

`src-tauri/capabilities/default.json` 按需列权限，不用 `core:default`（它会展开 app/event/image/menu/path/resources/tray/webview/window 的默认集合，对桌面阅读应用过宽）。**capability 文件是严格 JSON，不能带注释**——下面示例中的中文注释只用于说明，实际写入文件时全部删掉；要带注释的话改用 `default.toml`（Tauri 同样支持）。

```json
{
  "$schema": "../gen/schemas/desktop-schema.json",
  "identifier": "default",
  "description": "SuzuRead default capability set",
  "windows": ["main"],
  "permissions": [
    "core:event:default",
    "core:path:default",
    "core:window:default",
    "core:window:allow-set-title",
    "core:webview:default",
    "core:resources:default",
    {
      "identifier": "opener:allow-open-url",
      "allow": [
        { "url": "https://github.com/*" },
        { "url": "https://suzuread.app/*" }
      ]
    }
  ]
}
```

字段说明（**只在本文档**）：

- core 部分按需而非 `core:default`：`event` 收 onDragDropEvent；`path` 解析 app_data_dir；`window` / `webview` 维持基础运行；`resources` 释放句柄。
- 不开任何 `dialog:*` 权限——dialog 插件仅在 Rust 侧用 `app.dialog().file().pick_file()`，前端不直接调；只要在 `tauri::Builder` 注册 `tauri_plugin_dialog::init()` 即可，permission 是给前端的，不给前端调就不必开。
- 不开 `dialog:allow-save`——MVP 不需要前端发起保存框；将来翻译工坊导出 `.srpkg` 改成 Rust command 内部弹 `save_file()`，同样无须前端权限。
- opener 用对象形式带 `allow` URL scope，限定 `https://github.com/*` 与 `https://suzuread.app/*`，绝不开放任意 URL。
- 自定义协议 `srpkg://` 通过 `tauri::Builder::register_uri_scheme_protocol("srpkg", ...)` 注册，**协议处理器在 Rust 内**，不通过 capabilities；前端在 `<img src="srpkg://...">` 中直接使用即可（见"包内资产读取链路"）。

**有意省略的权限**：

- `sql:*` —— DB 不经插件，前端无法直接执行 SQL。
- `fs:*` —— 不开放通用文件系统访问。
- `dialog:*` —— dialog 插件仅 Rust 侧使用，前端不调。
- `store:*` —— 非敏感配置改入 SQLite `settings` 表，去掉 `tauri-plugin-store`。
- `http:*` —— AI HTTP 调用在 Rust 侧用 `reqwest`，前端不直连外部 URL。
- `shell:*` —— 不需要执行外部进程。

> 备注：Tauri 2 的自定义 `#[tauri::command]` 默认对所有窗口开放，不通过 capabilities 白名单控制——这是 AppManifest 层的概念，与 capabilities 互不替代。要按窗口限制 command 时再单独配置。

## 包导入流程（不向前端泄露路径）

为了避免"前端拿到任意路径再传给 Rust"绕过 fs 限制，导入完全由 Rust 主导：

- **菜单/按钮导入**：前端调 `invoke('import_package')`，Rust 内部用 `app.dialog().file().add_filter("SuzuRead", &["srpkg"]).pick_file()` 拉起选择器，拿到 PathBuf 后立即跑 `SafeZipReader` + `validate::full_check`，通过则入库并返回 `package_id`。前端从头到尾不接触路径字符串。
- **拖拽导入**：监听 webview `onDrop` 事件（`core:event:default` 已开），事件 payload 自带 `Vec<PathBuf>`，由 Rust 处理（按扩展名 `.srpkg` 过滤、做完整 SafeZip 校验、入库），前端只收到 `package_id` 列表。
- **运行时**：`load_chapter(package_id, chapter_id)` 走 `package_id` 索引到 DB 中登记的内部存储路径，前端永远只见 ID。

## AI 流式契约（不暴露 `BoxStream` 给 invoke）

```rust
#[tauri::command]
async fn ai_translate_stream(
    state: State<'_, AppState>,
    req: TranslateRequest,
    on_chunk: Channel<ChatChunk>,    // Tauri 2 Channel<T>
) -> Result<(), AppError> { ... }
```

- Rust 侧拿到 provider 的 `BoxStream<ChatChunk>`，循环 `on_chunk.send(chunk)`；前端只见到一个普通 invoke + 一个 channel 回调。
- 取消：command 内部持有 `CancellationToken`，前端再调 `ai_cancel_stream(stream_id)`；或直接让前端丢弃 channel —— send 失败时 Rust 主动停。
- 错误：把 `ChatChunk` 设成 `{ kind: "delta" | "done" | "error", ... }` 的 tagged enum，错误也走同一通道，避免 Result 与流交织。
- 非流式 `translate` 仍是普通 `async fn -> Result<TranslateResult>`。

## SQLite Schema

迁移文件放在 `src-tauri/migrations/`，按 `YYYYMMDDHHMMSS_name.sql` 命名，启动时由 `sqlx::migrate!("./migrations").run(&pool).await?` 自动执行。DB 路径通过 `tauri::AppHandle::path().app_data_dir()` 解析到 OS 标准位置（Windows: `%APPDATA%\com.suzuread\`）。

- `packages` (id, file_path, title, authors_json, source_lang, target_lang, cover_blob_path, checksum, added_at, last_opened_at)
- `reading_progress` (package_id PK, chapter_id, block_id, scroll_ratio, updated_at)
- `history` (id, kind: word|sentence, text, lang, context, translation, provider_id, model, package_id, chapter_id, block_id, created_at) — 索引 (package_id), (created_at)
- `vocabulary` (id, term, lemma, lang, definition, phonetic, first_seen_history_id, review_count, ease, interval_days, due_at) — 学习模块用；MVP 仅建表
- `ai_cache` (hash PK, result, created_at) — 同请求复用
- `settings` (key, value) — KV 兜底

## AI Provider 抽象

```rust
// crate-internal trait — 不直接暴露给 invoke
#[async_trait]
trait AiProvider {
    fn id(&self) -> &str;
    fn capabilities(&self) -> Capabilities;       // streaming, local, max_context
    async fn translate(&self, req: TranslateRequest) -> Result<TranslateResult>;
    // BoxStream 仅 Rust 内部使用；commands 层把它桥接到 Channel<ChatChunk>
    async fn chat_stream(&self, req: ChatRequest) -> Result<BoxStream<'static, ChatChunk>>;
}
```

- `OpenAiProvider`：覆盖 OpenAI / DeepSeek / 智谱 / Moonshot 等所有 OpenAI 兼容服务（base_url 可配）
- `AnthropicProvider`：Claude messages API
- `OllamaProvider`：本地，默认 `http://127.0.0.1:11434`

**配置分层**：非敏感（provider 列表、激活项、模型、base_url、temperature、UI 偏好）→ SQLite `settings` 表（key/value，value 存 JSON 文本）；API Key → `keyring` crate（service=`suzuread`, account=provider_id）。**不引入 `tauri-plugin-store`**，避免多一处 `store:*` 权限暴露面和数据双源。

**翻译 prompt 输入**：source_text, source_lang, target_lang, context（前后段）, style（直译/意译/解释）, glossary（包级术语表，可由 manifest.extensions 提供）。

## 多语言扩展点（MVP 仅骨架）

```rust
trait Tokenizer  { fn tokenize(&self, text: &str) -> Vec<Token>; }
trait Phonetic   { fn phonetize(&self, tokens: &[Token]) -> Vec<PhoneticToken>; }
trait Dictionary { fn lookup(&self, lemma: &str) -> Option<DictEntry>; }
trait LangPlugin { /* name, code, 上述三个 + render_hint */ }
```

注册中心 `lang/registry.rs`，启动期静态注册。**MVP 不实装任何具体语言**——因为 `.srpkg` 自带 tokens，运行时不需要分词；v0.2 翻译工坊上线时再接入 `lindera`（日语）、`jieba-rs`（中文）等。新增语言只需新建子模块 + 在 registry 加一行。

## MVP 阅读模块闭环（6 周）

| 周 | 目标 |
|---|---|
| W1 | 脚手架：Tauri 2 + Vue 3 + Pinia + Naive UI + Router；workspace 三成员搭好；`sqlx::migrate!` 启动空页面跑通 |
| W2 | `srpkg-core`（manifest/reader/writer/validate）落地；`srpkg-cli pack`（最简 CLI，能把 `samples/demo/` 输入打成可用 `.srpkg`）；`import_package` 命令 + LibraryView 导入/列表/打开。**W2 末必须有可用 demo 包**——后续阅读/AI 都依赖它 |
| W3 | ReaderView：原文渲染 + 三视图模式（原文 / 注音 ruby / 双语段对照）；滚动续读 |
| W4 | AI Provider 抽象 + OpenAI 兼容实现 + 设置页 + keyring + 连通性测试 |
| W5 | 选区翻译流式抽屉 + history 写入 + HistoryView |
| W6 | CLI 参数完善（错误提示、--validate、--from-json）+ 打磨、错误状态、快捷键、文档、demo 内容扩充 |

**MVP 推后**：翻译工坊 UI、词汇表/复习、听音辨词练习、跨包搜索、标注高亮持久化、离线字典、主题精修、包签名。

## 关键文件

- `Cargo.toml` — workspace root，统一依赖版本
- `crates/srpkg-core/src/manifest.rs` — `Manifest` / `Chapter` / `Block` / `Token` serde 结构
- `crates/srpkg-core/src/reader.rs` — `SafeZipReader`，路径/大小/比率检查
- `crates/srpkg-core/src/writer.rs` — zip 打包
- `crates/srpkg-core/src/validate.rs` — schema、tokens UTF-16 边界、ID 唯一性校验
- `src-tauri/src/state.rs` — `AppState { pool: SqlitePool, ai: AiRegistry, ... }`
- `src-tauri/src/commands/package.rs` — `open_package` / `list_chapters` / `load_chapter`
- `src-tauri/src/commands/ai.rs` — `ai_translate` / `ai_translate_stream`（`Channel<ChatChunk>`）/ `list_providers`
- `src-tauri/src/ai/mod.rs` — `AiProvider` trait + registry（trait 仅内部使用）
- `src-tauri/src/ai/openai.rs` — OpenAI 兼容实现（覆盖国内多家服务）
- `src-tauri/src/ai/stream.rs` — BoxStream → Channel 桥接 + 取消
- `src-tauri/src/db/mod.rs` — `sqlx::SqlitePool` 初始化 + `sqlx::migrate!`
- `src-tauri/migrations/20260626000001_init.sql` — 全部表与索引
- `src-tauri/capabilities/default.json` — Tauri 2 能力清单（最小集合）
- `src/types/srpkg.ts` — 与 `srpkg-core` serde 一一对齐的类型
- `src/features/reader/views/ReaderView.vue` — 阅读主视图
- `src/features/reader/components/BlockRenderer.vue` — 单 block 渲染分发
- `src/features/reader/components/RubyToken.vue` — 注音 `<ruby>` 渲染
- `src/features/reader/composables/useSelection.ts` — 选区监听
- `tools/srpkg-cli/src/main.rs` — CLI 打包工具（依赖 `srpkg-core`）

## 验证

1. **CLI 打包**：`cargo run -p srpkg-cli -- pack samples/demo/ -o samples/demo.srpkg`，再用 `unzip -l` 检查结构，对照 spec。
2. **导入 / 续读**：启动应用 → 拖入 `demo.srpkg` → 打开 → 切章节 → 关闭重开应能续读到 block。
3. **三视图**：切换原文 / 注音（验证 ruby 渲染）/ 双语（验证段对齐）/ 纯译文。
4. **AI 翻译**：设置页加一个 OpenAI 兼容 provider → 连通性测试 → 在阅读视图选句 → 验证流式抽屉 + history 入库。
5. **离线**：断网后切换到 Ollama provider 验证本地链路。
6. **Rust 端**：`cargo test` 覆盖 manifest 解析、zip 读取、ai prompt 构造。
