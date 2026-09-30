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
    /// 上次校验遗留的问题（导出 / 保存回填，供 UI 展示）。
    #[serde(default)]
    pub last_validation: Vec<ValidationIssue>,
    /// key = sentence.id，稀疏存储。
    #[serde(default)]
    pub sentences: HashMap<String, SentenceEditState>,
    /// key = block.id，稀疏存储。
    #[serde(default)]
    pub blocks: HashMap<String, BlockEditState>,
    /// 已删除 id（防复用，避免笔记 / 进度锚点错位）。语义是集合，序列化为数组。
    #[serde(default)]
    pub deleted_ids: Vec<String>,
    /// 本书术语列表（编辑期私有参考，导出时随 sidecar 丢弃，不进包）。
    #[serde(default)]
    pub glossary: Vec<GlossaryEntry>,
}

impl Default for EditorState {
    fn default() -> Self {
        Self {
            version: EDITOR_STATE_VERSION,
            txt_source: None,
            current_position: None,
            last_validation: Vec::new(),
            sentences: HashMap::new(),
            blocks: HashMap::new(),
            deleted_ids: Vec::new(),
            glossary: Vec::new(),
        }
    }
}

impl EditorState {
    /// 新建工程的初始 sidecar：只记 txt 来源文件名，其余全空（稀疏）。
    pub fn new(txt_source: Option<String>) -> Self {
        Self {
            txt_source,
            ..Self::default()
        }
    }
}

/// 单句编辑态。全 false = 默认（未译 / 未改 / 不 stale / 不需复核）。
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SentenceEditState {
    /// Imported source is independent of whether a person later confirms it.
    #[serde(default)]
    pub translation_imported: bool,
    /// 译文已人工注入 / 确认。
    #[serde(default)]
    pub translated: bool,
    /// 原文被改过。
    #[serde(default)]
    pub text_modified: bool,
    /// 改 text 后置真，重分词后清。
    #[serde(default)]
    pub tokens_stale: bool,
    /// 原文已改但保留旧译文 → UI「原文已改，译文待复核」。
    #[serde(default)]
    pub translation_stale: bool,
    /// 人工打标待复核。
    #[serde(default)]
    pub review_needed: bool,
}

/// 块编辑态。
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct BlockEditState {
    #[serde(default)]
    pub review_needed: bool,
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

    /// 术语列表 round-trip：序列化再反序列化，字段（含可选 reading/note）保持一致。
    #[test]
    fn glossary_round_trips() {
        let mut state = EditorState::new(None);
        state.glossary.push(GlossaryEntry {
            id: "g-1".into(),
            term: "魔法".into(),
            reading: Some("まほう".into()),
            gloss: "magic".into(),
            note: None,
        });
        let json = serde_json::to_string(&state).expect("序列化");
        let back: EditorState = serde_json::from_str(&json).expect("反序列化");
        assert_eq!(back.glossary.len(), 1);
        let entry = &back.glossary[0];
        assert_eq!(entry.term, "魔法");
        assert_eq!(entry.reading.as_deref(), Some("まほう"));
        assert_eq!(entry.gloss, "magic");
        assert!(entry.note.is_none());
    }
}
