# ECDICT design

2026-09-29：英语词边界由内置 tokenizer 提供；离线释义由独立 `en-ecdict` / `ecdict-sqlite` 资源提供。词典缺失时英文阅读和精译仍可用。

使用基础 CSV 而非巨大增强库作为第一版。保存中文 translation、英文 definition、phonetic、pos 和 exchange；这些是词典字段，不表示句中词性或消歧结论。`entries.normalized` 与 `forms(form,entry_id)` 建索引，NFKC/大小写/弯引号规范化后查询原词与词形。保留多个匹配词条供用户判断。

ZIP 固定顺序和时间戳，SOURCE 记录来源 revision、SHA256、MIT 许可和数据条数。构建器确认输入 SHA256，避免把不同 CSV 错标为固定版本。SQLite 只读打开，安装前 quick_check/schema/基础查询验证。安装解压白名单，路径不可来自包；元数据限 1 MiB，下载/解压均有限额，失败不激活。包校验值记录在资源表中，来源元信息随安装保留。

选择本地资源安装作为首个交付入口，复用现有 staging/激活/备份/取消和资源列表。没有在本轮发布任何线上 Release。后续 catalog 可以提供相同格式的在线包，不改变书籍或查词接口。

已知限制：基本切词不推断上下文词性，连字符词/缩写可能需手动查询；词形仅来自词典 exchange，不生成不可靠词根。词义质量取决于上游；不同词条的读音不能替代上下文消歧。普通测试使用小词库，实际发布包通过环境变量启用完整安装 golden。
