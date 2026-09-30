# SuzuRead Reader Layout Structure

2026-09-29 更新：顶部新增查词、词级/句级切换和精译入口。阅读通过 `BookStore` 读取书籍关联的工程内容；精译返回前等待保存，返回后重新加载。`wordMode=sentence` 只隐藏显示副本中的 tokens，原始分词与修订保留。`DictionaryPanel` 可无 token 手动查词，并与独立词典页面复用；`DictionaryResults` 与点词弹窗共享释义渲染。资源状态来自 `get_language_capabilities`，支持日英两种语言能力组合。

当前阅读页由 `src/features/reader/views/ReaderView.vue` 实现，进入阅读路由时 `App.vue` 会隐藏左侧全局导航，让阅读页撑满整个窗口。

## App.vue 外壳

```text
NConfigProvider
└─ NLayout
   ├─ NLayoutSider                # 非 reader 路由显示；reader 路由隐藏
   │  ├─ brand
   │  ├─ NMenu
   │  └─ theme toggle
   └─ NLayoutContent.content
      └─ NMessageProvider
         └─ .page
            ├─ .page-head         # 非 reader 页面标题；reader 不显示
            └─ .page-body
               └─ RouterView
```

reader 路由时关键 class：

```text
.content.content--reader
.page.page--reader
.page-body
```

这些 class 负责去掉默认 padding、隐藏滚动容器外边距，并让 `ReaderView` 拿到完整 `100vh`。

## ReaderView 主结构

```text
.reader-shell
├─ .reader-topbar
│  ├─ .reader-title
│  │  ├─ 返回书架按钮
│  │  ├─ .reader-title__text
│  │  │  ├─ 当前章节标题
│  │  │  └─ 书名
│  │  └─ NSelect.chapter-select   # 多章节时显示
│  └─ .reader-actions
│     ├─ NButtonGroup             # 原文 / 注音 / 双语
│     ├─ 本书词表                 # BookGlossaryDrawer
│     └─ 更多按钮
└─ NSpin.reader-spin
   └─ .reader-grid
      ├─ article.reader-pane
      │  └─ .reader-pane__inner
      │     ├─ .chapter-kicker    # source_lang -> target_lang
      │     ├─ h1                 # 章节标题
      │     └─ .blocks
      │        └─ section.text-block
      │           ├─ .block-label
      │           ├─ .sentence
      │           │  ├─ text span
      │           │  └─ button.token
      │           │     └─ ruby / span
      │           └─ .translation # 双语模式显示
      └─ aside.ai-panel             # AiPanel 只管宽度与拖拽条，内容经插槽放 AiChat
         └─ section.ai-chat
            ├─ .panel-title          # 标题 + 清空对话 / 关闭
            ├─ .setup-notice         # 未配置 AI 服务时显示，可跳设置页
            ├─ .chat-stream
            │  └─ .bubble.bubble--user / .bubble--assistant（RichText）
            ├─ .focus-card           # 当前句 + 「解析这句」
            └─ form.ask-box
               ├─ input
               └─ 发送 / 停止按钮
```

## 桌面布局尺寸

```text
.reader-shell
height: 100vh

.reader-topbar
height: 78px

.reader-spin
height: calc(100vh - 78px)

.reader-grid
grid-template-columns: minmax(0, 1fr) 324px

.reader-pane
左侧正文区，可滚动

.reader-pane__inner
max-width: 760px
padding: 34px 24px 80px

.ai-panel
grid-template-rows: minmax(0, 1fr) 236px
```

## 响应式断点

```text
<= 960px
.reader-grid
grid-template-columns: 1fr
grid-template-rows: minmax(0, 1fr) 360px

.ai-panel
grid-template-columns: 1fr 1fr
grid-template-rows: 1fr

<= 680px
.reader-topbar
从横向变纵向，height 改为 auto / min-height: 78px

.reader-spin
height: calc(100vh - 116px)

.ai-panel
grid-template-columns: 1fr
grid-template-rows: 1fr 220px
```

## 数据流

```text
route params.libraryId
└─ openPackage(libraryId)
   ├─ manifest
   └─ currentChapterFile = manifest.chapters[0].file
      └─ loadChapter(libraryId, currentChapterFile)
         └─ 原始 chapter.blocks + useBookReadings 本地规则
            └─ applyReadingOverrides 生成显示副本，渲染正文
```

点击行为：

```text
点击 token
└─ lookupToken → WordLookupPopover（JMdict 离线释义）
   ├─ 弹窗「问 AI」→ 打开 AI 面板，把词所在句设为当前句
   │  └─ conversation.askWord → 流式回答
   └─ 弹窗「修正读音」→ ReadingCorrectionDialog
      └─ 保存当前位置修正 / 本书固定读音 → SQLite → 更新显示副本

点击 sentence（原文或译文）
└─ select-sentence → 设为 AI 面板的「当前句」（正文下划线高亮，不发请求）
   ├─ 再点同一句取消；拖选文字时不切换
   └─ 面板当前句卡片「解析这句」→ conversation.askFocus → 流式回答
```

AI 对话链路（`features/assistant/`）：

```text
AiChat（emit）
└─ useAssistantConversation（状态机：pending → streaming → done / cancelled / error）
   └─ api/ai.ts streamAiChat：invoke("stream_ai_chat", { request, onEvent: Channel })
      └─ Rust ai/：prompt::build_messages → openai_compatible::stream_chat（SSE）
         └─ Channel 推 ChatChunk：delta… + 恰好一个 done / cancelled / error
停止：cancelAiChat(requestId) → CancellationToken
```

- 对话在同一本书内跨章节保留（仅内存），换书或点「清空对话」时重置；切章只清掉当前句。
- 发给模型的上下文：书名、章节名、源/目标语言、当前句及其上下句、包内精译和本书相关词表；历史只带最近 6 轮。
- 回答经 `RichText` 渲染安全 Markdown 子集（段落 / 粗斜体 / 行内代码 / 列表 / 小标题 / 引用 / 代码块），不用 `v-html`。

## 当前占位说明

- 读音纠错与词表使用独立修订层，优先级、恢复与本地保存边界见 [设计说明](reading-corrections.md)。运行时分词只写原始章数据，词表/修订变化重新计算显示；打开纠错或词表时暂停阅读快捷键。

- 翻译页右栏展示本次会话的词/句摘要，可通过「全部历史」进入持久化历史页。
- 成功查词、明确完成的 AI 回答写入 SQLite `history`。归档保存发起查询时的来源位置，切章后完成或重试不会错记。
- 历史页「回到原文」通过章节/块/句子参数定位阅读页或翻译工程；来源删除后保留归档文本并隐藏跳转链接。
