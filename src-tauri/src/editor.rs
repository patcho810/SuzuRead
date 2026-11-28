//! `editor.json` sidecar —— 翻译工程的编辑器私有状态。
//!
//! 核心原则：**srpkg 结构 = 内容真相；本文件描述的 metadata = 编辑状态**。
//! 导出 .srpkg 时整个 sidecar 丢弃，绝不打包。放 App 侧（不放 srpkg-core）：
//! 编辑态是编辑器私有概念，core 只管「格式真相 + 读写校验」，CLI 也不需要它。
//!
//! 与前端 `src/types/editor.ts` 逐字段 camelCase 对齐（手工镜像，同 srpkg.ts 约定）。
//!
//! 稀疏存储：`sentences` / `blocks` 只存「至少有一字段非默认」的条目，查不到 key
//! 用 `Default` 兜底。新建工程时都是空 `{}`，避免大书铺满无意义默认值。

use std::collections::HashMap;

use serde::{Deserialize, Serialize};

/// `editor.json` 顶层结构版本，随 sidecar schema 演进递增。
pub const EDITOR_STATE_VERSION: u32 = 1;

/// editor.json 的完整内容。缺失字段用 serde default 兜底（老 sidecar 向后兼容）。
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct EditorState {
    /// sidecar 结构版本。
    pub version: u32,
    /// 来源 txt 的文件名（仅文件名，不存全路径）。
    #[serde(default)]
    pub txt_source: Option<String>,
    /// 续编定位。
    #[serde(default)]
    pub current_position: Option<EditPosition>,
    /// 译者给本书的翻译要求（文体、人称等），生成 AI 基稿时附带。不进 srpkg。
    #[serde(default)]
    pub translation_brief: String,
    /// key = sentence.id，稀疏存储。
    #[serde(default)]
    pub sentences: HashMap<String, SentenceEditState>,
    /// 已删除 id（防复用，避免笔记 / 进度锚点错位）。语义是集合，序列化为数组。
    #[serde(default)]
    pub deleted_ids: Vec<String>,
    /// 旧版本存在 sidecar 里的术语；只在启动迁移时读出并转入术语表，不再写回。
    #[serde(default, skip_serializing)]
    pub glossary: Vec<GlossaryEntry>,
}

impl Default for EditorState {
    fn default() -> Self {
        Self {
            version: EDITOR_STATE_VERSION,
            txt_source: None,
            current_position: None,
            translation_brief: String::new(),
            sentences: HashMap::new(),
            deleted_ids: Vec::new(),
            glossary: Vec::new(),
        }
    }
}

/// 单句编辑态。旧 sidecar 里的 translated / reviewNeeded 等字段读入时直接忽略。
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SentenceEditState {
    /// 原文被改过。
    #[serde(default)]
    pub text_modified: bool,
    /// 改 text 后置真，重分词后清。
    #[serde(default)]
    pub tokens_stale: bool,
}
/// 一条术语：本书编辑期的常用参考（原文 → 译名 + 备注）。
///
/// 存 sidecar，导出时随 editor.json 一起丢弃（不进包，读者看不到）。
/// `id` 由前端生成（防复用同 deletedIds 语义无关，术语增删不涉及内容锚点）。
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct GlossaryEntry {
    /// 稳定 id（前端生成，用于列表 key / 增删定位）。
    pub id: String,
    /// 术语原文。
    pub term: String,
    /// 读音 / 注音（可选，如日文假名）。
    #[serde(default)]
    pub reading: Option<String>,
    /// 译名（这本书里统一采用的译法）。
    #[serde(default)]
    pub gloss: String,
    /// 备注（可选，如用法 / 出处提示）。
    #[serde(default)]
    pub note: Option<String>,
}

/// 续编定位：章 + 章内块 + 句。
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct EditPosition {
    pub chapter_file: String,
    #[serde(default)]
    pub block_id: Option<String>,
    #[serde(default)]
    pub sentence_id: Option<String>,
}

/// 一条校验问题（保存 / 导出校验回传给 UI）。
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ValidationIssue {
    pub chapter_file: String,
    pub block_id: String,
    #[serde(default)]
    pub sentence_id: Option<String>,
    pub code: String,
    pub message: String,
}

#[cfg(test)]
mod tests {
    use super::*;

    /// 老 sidecar（无 `glossary` 字段）应能反序列化，`glossary` 靠 serde default 兜底为空。
    #[test]
    fn old_sidecar_without_glossary_loads() {
        let json = r#"{"version":1,"txtSource":"book.txt","sentences":{},"blocks":{}}"#;
        let state: EditorState = serde_json::from_str(json).expect("老 sidecar 应能加载");
        assert!(state.glossary.is_empty());
        assert_eq!(state.txt_source.as_deref(), Some("book.txt"));
    }

    /// 旧 sidecar 里的术语与审校字段能读出（供迁移），但不会再写回。
    #[test]
    fn legacy_fields_are_read_but_not_written() {
        let json = r#"{"version":1,"sentences":{"s1":{"translated":true,"reviewNeeded":true,"tokensStale":true}},
            "blocks":{"b1":{"reviewNeeded":true}},"lastValidation":[],
            "glossary":[{"id":"g-1","term":"魔法","reading":"まほう","gloss":"magic"}]}"#;
        let state: EditorState = serde_json::from_str(json).expect("旧 sidecar 应能加载");
        assert_eq!(state.glossary[0].reading.as_deref(), Some("まほう"));
        assert!(state.sentences["s1"].tokens_stale);
        let written = serde_json::to_value(&state).unwrap();
        assert!(written.get("glossary").is_none());
        assert_eq!(
            written["sentences"]["s1"],
            serde_json::json!({"textModified": false, "tokensStale": true})
        );
    }
}
