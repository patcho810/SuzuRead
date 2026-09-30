# ECDICT resource builder

将 [ECDICT](https://github.com/skywind3000/ECDICT) 的基础 CSV 转为 SuzuRead 离线英汉词典。Python 仅用标准库；运行时由 Rust/SQLite 查词，无网络依赖。

## 构建

使用固定版本 `bc015ed2e24a7abef49fc6dbbb7fe32c1dadaf8b` 的 `ecdict.csv` 与 `LICENSE`（MIT）。CSV SHA256 必须为 `1a6947e04785db63613a92e14903cdae7954f7e84860b10e68e5c7cbb3f9c3cf`；脚本拒绝其他输入，升级来源需同时更新版本、校验值与 golden 测试。

```powershell
python tools/ecdict-pack/build.py target/ecdict-source/ecdict.csv target/ecdict-source/LICENSE.txt target/ecdict-package
```

输出目录须没有已有 SQLite，以免覆盖上一次构建。产物 `en-ecdict-20250328.1.zip` 恰含 `ecdict.sqlite3`、`SOURCE.json`、`LICENSE.txt`，另输出 `SHA256.txt`。当前基础库 770,611 词条，ZIP 校验值 `5e9d8f6116859f8c69cd232482449cb0187d4f5ff593ed6f153c453225408df7`。

## 安装与测试

设置 → 语言资源 → 安装本地 ECDICT 词典包，选择生成的 ZIP。导入页和词典页也有入口。安装写入现有资源管理目录和 SQLite 索引，可在设置中卸载；坏包不覆盖已安装资源。当前未发布线上英语资源 catalog，使用此本地安装入口。

```powershell
$env:SUZUREAD_ECDICT_ZIP = (Resolve-Path target/ecdict-package/en-ecdict-20250328.1.zip).Path
cargo test -p suzuread real_ecdict_install_and_offline_lookup --offline -- --ignored
```

该测试实际安装 ZIP，再创建新 DictionaryManager，以本地文件查询 HELLO、running、went、children、mother-in-law；不调用网络。小词库单测随普通 Cargo 测试运行。

设计见 [DESIGN.md](DESIGN.md)。数据和发布包属于构建产物，不提交进源码仓库。
