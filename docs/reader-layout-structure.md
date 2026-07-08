# SuzuRead Reader Layout Structure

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
      └─ aside.ai-panel
         ├─ section.ai-chat
         │  ├─ .panel-title
         │  ├─ .chat-stream
         │  │  └─ .bubble.bubble--user / .bubble--assistant
         │  └─ form.ask-box
         │     ├─ input
         │     └─ submit button
         └─ section.history-panel
            ├─ .history-head
            ├─ .history-empty
            └─ ul.history-list
               └─ li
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
         └─ chapter.blocks 渲染正文
```

点击行为：

```text
点击 token
└─ askToken(token, sentence)
   ├─ 右侧 chat 增加 user + assistant bubble
   └─ history list 增加一条词记录

点击 sentence
└─ askSentence(sentence)
   ├─ 右侧 chat 增加 user + assistant bubble
   └─ history list 增加一条句记录
```

## 当前占位说明

- 右侧 AI 对话现在是本地假交互，后续 W4/W5 接真实 provider 和流式响应。
- 下方查询历史现在只存在于 `ReaderView` 内存中，后续接 SQLite `history` 表。
- 图片块目前显示占位框，还没有接包内资产读取协议或字节命令。
- 
