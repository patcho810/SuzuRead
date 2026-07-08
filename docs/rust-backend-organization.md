# Rust Backend Code Organization

这份文档说明 SuzuRead 的 Rust 后端代码怎么组织，以及以后新增功能时应该放在哪。类比 Vue 3 项目：Vue 里会把页面、组件、composable、store、api wrapper 分开；Rust 后端也应该按“边界、领域、数据访问、命令入口”拆开。

真正代码目录：

```text
D:\MyProject\SuzuRead\SuzuRead
```

Rust 后端相关目录主要有三块：

```text
crates/srpkg-core/      # .srpkg 领域核心库
src-tauri/              # Tauri 应用后端
tools/srpkg-cli/        # 命令行打包工具
```

## 1. 总体分层

```text
Vue 前端
└─ src/api/*.ts
   └─ invoke(...)
      ↓
src-tauri/src/commands/*.rs
      ↓
src-tauri/src/db/*.rs / state.rs / 业务模块
      ↓
crates/srpkg-core
      ↓
.srpkg 文件 / SQLite
```

类比 Vue：

```text
Vue Page/View              Rust command
Vue composable             Rust service/helper module
Vue store                  Rust AppState + DB 表
Vue api wrapper            Tauri command 函数
Vue types/*.ts             Rust serde struct + TS mirror
Vue router                 Tauri invoke_handler 注册表
```

## 2. crates/srpkg-core

路径：

```text
crates/srpkg-core/src/
```

这是 `.srpkg` 格式的领域核心库。它不应该知道 Tauri、SQLite、前端、窗口、设置页这些东西。

可以理解为 Vue 项目里的：

```text
shared/domain/
shared/utils/
shared/types/
```

当前文件：

```text
lib.rs
manifest.rs
reader.rs
writer.rs
validate.rs
segment.rs
limits.rs
error.rs
```

### lib.rs

模块出口。

职责：

```text
声明 mod
pub use 对外暴露的重要类型和函数
提供 sha256_hex 之类共享工具
```

类比：

```text
src/shared/index.ts
```

### manifest.rs

`.srpkg` 数据结构定义。

职责：

```text
Manifest
ChapterMeta
Chapter
Block
Sentence
Token
Translation
ImagePayload
SPEC_VERSION
```

类比：

```text
src/types/srpkg.ts
```

区别是 Rust 这里是后端 canonical source，前端 `src/types/srpkg.ts` 只是手写镜像。

规则：

```text
改 .srpkg 字段，先改 manifest.rs
再同步 src/types/srpkg.ts
再补 validate.rs 测试
最后重打 samples/demo.srpkg
```

### reader.rs

安全读取 `.srpkg`。

职责：

```text
SafeZipReader
sanitize_entry_name
读取 manifest
读取章节 raw bytes
限制 zip entry 数量
限制解压大小
防路径逃逸
防 zip bomb
```

类比：

```text
一个专门处理外部输入的安全 composable / service
```

但它比普通 helper 更重要：所有 `.srpkg` 读取都必须经过这里。

不要在别处直接：

```text
ZipArchive::new(...)
archive.by_name(...)
```

### writer.rs

写 `.srpkg`。

职责：

```text
PackageBuilder
写 manifest.json
写 content/*.json
写 assets/*
输出 zip bytes
```

类比：

```text
export service
```

目前主要被 `tools/srpkg-cli` 使用。

### validate.rs

格式校验。

职责：

```text
spec_version 检查
manifest 检查
chapter 检查
block shape 检查
token UTF-16 偏移检查
block/sentence id 唯一性检查
```

类比：

```text
schema validator + domain invariant tests
```

如果一个规则会影响包能不能被安全/正确阅读，就应该放这里，而不是只在 UI 层判断。

### segment.rs

源文本自动分句。

职责：

```text
split_sentences(text)
```

它只是标点扫描，不是分词器。

类比：

```text
文本处理 composable
```

当前被 CLI 的源格式 `paragraphs` 输入使用。

### limits.rs

资源限制常量。

职责：

```text
max_entries
max_manifest_uncompressed
max_file_uncompressed
```

类比：

```text
config/constants
```

### error.rs

`srpkg-core` 自己的错误类型。

职责：

```text
UnsafePath
MissingEntry
EntryTooLarge
InvalidPackage
Zip
Json
Io
```

类比：

```text
domain error definitions
```

注意：这里的 error 不应该依赖 Tauri 的 error。

## 3. src-tauri

路径：

```text
src-tauri/src/
```

这是桌面应用后端。它负责 Tauri 生命周期、命令入口、数据库、系统权限、OS 目录、后续 AI provider。

当前文件结构：

```text
src-tauri/src/
├─ main.rs
├─ lib.rs
├─ state.rs
├─ error.rs
├─ commands/
│  ├─ mod.rs
│  └─ package.rs
└─ db/
   ├─ mod.rs
   └─ packages.rs
```

## 4. src-tauri/src/main.rs

Tauri 可执行入口。

职责通常很薄：

```text
调用 suzuread_lib::run()
```

类比：

```text
src/main.ts
```

原则：

```text
不要在 main.rs 堆业务逻辑
```

## 5. src-tauri/src/lib.rs

Tauri 应用启动和 wiring。

职责：

```text
mod 声明
注册 Tauri plugin
setup 阶段初始化 app_data_dir
初始化 SQLite pool
manage(AppState)
注册 invoke_handler
启动 app
```

类比 Vue：

```text
main.ts + app.use(...) + router/store 注册
```

当前关键代码概念：

```text
tauri::Builder::default()
  .plugin(...)
  .setup(...)
  .invoke_handler(tauri::generate_handler![...])
  .run(...)
```

以后新增 command 时，通常要在这里注册：

```text
commands::xxx::some_command
```

## 6. state.rs

应用级共享状态。

当前：

```text
AppState {
  pool: SqlitePool
}
```

以后可能扩展：

```text
AppState {
  pool: SqlitePool,
  ai_registry: AiRegistry,
  cancellation_map: ...
}
```

类比 Vue：

```text
Pinia root store
provide/inject 的全局依赖
```

但区别是 Rust 的 `AppState` 是后端全局状态，通过 Tauri 的 `State<'_, AppState>` 注入 command。

使用方式：

```rust
#[tauri::command]
async fn list_packages(state: State<'_, AppState>) -> Result<Vec<PackageRecord>> {
    packages::list(&state.pool).await
}
```

## 7. error.rs

Tauri 后端统一错误类型。

职责：

```text
定义 AppError
定义 Result<T>
把 sqlx/io/srpkg_core 等错误转成 AppError
让 command 可以返回 Result<T>
```

类比 Vue：

```text
api error adapter
```

但后端这里更关键，因为 Tauri command 的错误要能序列化给前端。

原则：

```text
command 不直接返回 anyhow::Error
command 尽量返回 crate::error::Result<T>
```

## 8. commands/

路径：

```text
src-tauri/src/commands/
```

这是前端 `invoke(...)` 能调用的后端 API 层。

类比 Vue：

```text
后端 controller
或前端 src/api/*.ts 对应的 server endpoint
```

当前：

```text
commands/mod.rs
commands/package.rs
```

### commands/mod.rs

命令模块聚合，以及简单命令。

当前包含：

```text
health_check
pub mod package
```

以后新增模块：

```text
pub mod history;
pub mod ai;
pub mod settings;
pub mod progress;
```

### commands/package.rs

包导入和阅读相关命令。

当前 command：

```text
import_package
list_packages
open_package
load_chapter
delete_package
```

职责：

```text
接收前端 invoke 参数
调用 dialog / db / srpkg-core
处理 app_data_dir
返回可序列化数据
```

类比：

```text
controller + use case glue
```

注意：

```text
commands/package.rs 可以协调多个模块
但不要把底层 SQL 细节写在这里
SQL 细节放 db/packages.rs
```

## 9. db/

路径：

```text
src-tauri/src/db/
```

数据库层。

类比 Vue：

```text
repository/data access layer
```

当前：

```text
db/mod.rs
db/packages.rs
```

### db/mod.rs

数据库初始化。

职责：

```text
创建 SQLite 连接池
设置 WAL / foreign_keys
运行 sqlx::migrate!
导出子模块
```

类比：

```text
database plugin setup
```

### db/packages.rs

`packages` 表访问层。

职责：

```text
PackageRecord
NewPackage
find_by_checksum
insert
get
list
file_path
touch_last_opened
delete
```

类比：

```text
packages repository
```

原则：

```text
一张核心表一个 db/*.rs 文件
SQL 尽量收敛在 db 层
command 调 db 函数，不直接拼 SQL
```

以后可以新增：

```text
db/history.rs
db/progress.rs
db/settings.rs
db/vocabulary.rs
db/ai_cache.rs
```

## 10. migrations/

路径：

```text
src-tauri/migrations/
```

SQLite schema 迁移。

当前：

```text
20260626000001_init.sql
```

类比：

```text
Prisma migrations
Rails migrations
数据库版本脚本
```

规则：

```text
改表结构，新建 migration
不要只改当前 Rust struct
不要在启动代码里临时 CREATE/ALTER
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

## 11. capabilities/

路径：

```text
src-tauri/capabilities/default.json
```

Tauri 权限清单。

类比：

```text
浏览器权限 / Electron preload 暴露范围 / API allowlist
```

当前安全策略：

```text
前端不开放 fs
前端不开放 sql
前端不开放 http
前端不开放 shell
前端不开放 store
dialog 也不开放给前端
```

如果未来有人想让前端直接读文件，要先停下来，因为这违反当前架构约束。

## 12. tools/srpkg-cli

路径：

```text
tools/srpkg-cli/src/main.rs
```

CLI 工具，不是 Tauri 后端，但属于 Rust workspace。

职责：

```text
解析命令行参数
读取输入目录
调用 srpkg-core writer
调用 srpkg-core validate 自检
输出 .srpkg
```

类比：

```text
scripts/build-content.ts
```

原则：

```text
CLI 可以依赖 srpkg-core
CLI 不应该依赖 src-tauri
CLI 不应该访问 app SQLite
```

## 13. 推荐的未来模块组织

随着 W4/W5/W6 推进，可以逐步长成：

```text
src-tauri/src/
├─ commands/
│  ├─ mod.rs
│  ├─ package.rs
│  ├─ history.rs
│  ├─ ai.rs
│  ├─ settings.rs
│  └─ progress.rs
├─ db/
│  ├─ mod.rs
│  ├─ packages.rs
│  ├─ history.rs
│  ├─ progress.rs
│  ├─ settings.rs
│  ├─ vocabulary.rs
│  └─ ai_cache.rs
├─ ai/
│  ├─ mod.rs
│  ├─ provider.rs
│  ├─ openai.rs
│  ├─ anthropic.rs
│  ├─ ollama.rs
│  ├─ stream.rs
│  └─ prompt.rs
├─ lang/
│  ├─ mod.rs
│  ├─ registry.rs
│  └─ traits.rs
├─ state.rs
├─ error.rs
├─ lib.rs
└─ main.rs
```

## 14. 新功能应该放哪里

### 新增一个前端可调用操作

例如“保存阅读进度”。

应该新增：

```text
src-tauri/src/commands/progress.rs
src-tauri/src/db/progress.rs
src/api/progress.ts
```

并在：

```text
src-tauri/src/lib.rs
```

注册 command。

### 新增一张表

例如 provider 设置表。

应该新增：

```text
src-tauri/migrations/YYYYMMDDHHMMSS_xxx.sql
src-tauri/src/db/settings.rs
```

然后 command 调 db 层。

### 新增 AI provider

例如 DeepSeek/OpenAI 兼容。

应该放：

```text
src-tauri/src/ai/openai.rs
```

因为 DeepSeek、Moonshot、智谱等都可以走 OpenAI-compatible base_url。

command 只负责：

```text
接收请求
选择 provider
把 stream 转发给前端
写 history/cache
```

### 新增 `.srpkg` 字段

例如给 `Sentence` 加 `audio_range`。

应该改：

```text
crates/srpkg-core/src/manifest.rs
crates/srpkg-core/src/validate.rs
src/types/srpkg.ts
samples/demo/*
```

如果 CLI 也要生成这个字段，再改：

```text
tools/srpkg-cli/src/main.rs
```

### 新增文本处理算法

例如日语分词。

如果是包格式或 CLI 生成需要：

```text
crates/srpkg-core/src/
```

如果是运行时语言插件：

```text
src-tauri/src/lang/
```

## 15. Rust 后端类比 Vue 3

```text
Vue 3 概念                  Rust 后端对应
------------------------------------------------------------
main.ts                     src-tauri/src/main.rs + lib.rs
router/index.ts             invoke_handler 注册表
views/*.vue                 commands/*.rs
components/*.vue            小的纯渲染模块，Rust 中较少对应
composables/useX.ts         业务 helper / service module
stores/*.ts                 AppState + db 表
api/*.ts                    commands/*.rs 的前端 wrapper
types/*.ts                  serde struct / domain types
utils/*.ts                  独立 helper 函数
schema validation           validate.rs
repository                  db/*.rs
domain package              crates/srpkg-core
build script/tooling        tools/srpkg-cli
```

## 16. 判断代码是否放错地方

### commands 里代码太多

如果 command 里开始出现大量 SQL、复杂校验、算法逻辑，通常该拆出去：

```text
SQL       -> db/*.rs
格式校验  -> srpkg-core/validate.rs
AI 逻辑   -> ai/*.rs
纯算法    -> 独立 module
```

### db 层知道太多 UI 语义

如果 `db/*.rs` 开始关心按钮、页面状态、toast 文案，说明放错了。

db 层只负责：

```text
读写数据
组装 record
处理数据库错误
```

### srpkg-core 依赖了 Tauri

如果 `crates/srpkg-core` 里出现：

```text
tauri
sqlx
AppHandle
State
window
dialog
```

基本就是架构破坏。

`srpkg-core` 应保持纯格式库。

### 前端拿到了本地路径

如果前端代码里出现：

```text
C:\...
D:\...
file_path
PathBuf 字符串
```

要警惕。当前约束是前端只能拿 `library_id`。

## 17. 当前最重要的后端边界

```text
src-tauri/src/commands/package.rs
```

是“应用用例层”。

```text
src-tauri/src/db/packages.rs
```

是“数据库访问层”。

```text
crates/srpkg-core/src/reader.rs
```

是“不可信包输入的安全边界”。

```text
crates/srpkg-core/src/manifest.rs
```

是“.srpkg 格式契约”。

这四处是当前后端理解和改动时最该先看的地方。

