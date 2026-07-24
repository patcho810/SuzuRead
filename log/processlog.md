# SuzuRead 前端代码质量与可读性重构清单 (Process Log)

## 🎯 重构目标
通过优化 Vue 3 / TypeScript 前端代码的排版结构、语义化命名、CSS 规范及业务逻辑抽离，降低大脑认知负荷，提升代码的可读性、可维护性与可拓展性。

---

## 📌 重构规范与原则
1. **拒绝“压缩饼干”**：禁止单行堆叠 `try/catch`、多 DOM 节点及单行 CSS 规则。
2. **结构规范化**：`<script setup>` 按 Imports -> Props/Emits -> State -> Computeds -> Handlers -> Lifecycle 顺序对齐。
3. **语义化 CSS**：使用层级清晰的规范选择器（避免 `.a div > span` 深层挂钩），单行属性拆分为标准 CSS 多行块。
4. **关注点分离**：将视图组件（View）中的异步请求、过滤与全局命令解耦提取至逻辑组合式函数（Composables）。
5. **显式类型**：补齐补充 Props/Emits 类型定义与注释。

---

## 📋 重构任务清单

### 阶段一：主界面与外壳框架 (Main Shell & Layout)
- [x] **[App.vue](file:///d:/MyProject/SuzuRead/SuzuRead/src/App.vue)**
  - 格式化 `<style scoped>` 单行规则为多行规范
  - 整理 `<script setup>` 响应式变量与主题逻辑
- [x] **[AppTitlebar.vue](file:///d:/MyProject/SuzuRead/SuzuRead/src/components/AppTitlebar.vue)**
  - 拆分单行控制函数 (`minimize`, `toggleMaximize`, `closeWindow`)
  - 整理下拉菜单 (File / View / Help) 渲染与事件代理
  - 规范无边框窗口双击与拖拽手势交互代码
  - 格式化 `<style scoped>` 样式块
- [x] **[AppNav.vue](file:///d:/MyProject/SuzuRead/SuzuRead/src/components/AppNav.vue)**
  - 提取导航菜单项配置类型
  - 整理导航激活状态计算 (`resolveActiveNav`)
  - 格式化 `<style scoped>` 样式块
- [x] **[BrandLogo.vue](file:///d:/MyProject/SuzuRead/SuzuRead/src/components/BrandLogo.vue)**
  - 规范 Logo SVG 属性与大小映射
  - 补齐 Prop 类型注释与格式化

---

### 阶段二：主要视图页面 (Core Views)
- [ ] **[LibraryView.vue](file:///d:/MyProject/SuzuRead/SuzuRead/src/features/library/LibraryView.vue)**
  - 提取 `useLibrary` 组合式函数（处理 `listPackages`, `importPackage`, `deletePackage` 及搜索过滤）
  - 清理行内单行 `try/catch` 与模板行内节点堆叠
  - 格式化 `<style scoped>` 样式
- [ ] **[ProjectsView.vue](file:///d:/MyProject/SuzuRead/SuzuRead/src/features/translate/views/ProjectsView.vue)**
  - 提取 `useProjects` 组合式函数
  - 展开单行压缩的 `<article>` 模板节点
  - 格式化日期转换格式化逻辑与 CSS
- [ ] **[ReaderView.vue](file:///d:/MyProject/SuzuRead/SuzuRead/src/features/reader/ReaderView.vue)**
  - 梳理阅读器主视图架构
  - 优化章节切换与工具栏交互

---

### 阶段三：功能子组件 (Sub-components)
- [ ] **[QueryHistory.vue](file:///d:/MyProject/SuzuRead/SuzuRead/src/features/reader/components/QueryHistory.vue)**
  - 重构深层依赖 CSS 选择器为语义化 BEM 类名
  - 替换文本 `↻` 为 Lucide `RotateCw` 图标
  - 补充 Props/Emits 明确定义
- [ ] **[BookCard.vue](file:///d:/MyProject/SuzuRead/SuzuRead/src/features/library/components/BookCard.vue)**
  - 整理组件 Props 命名与交互事件
- [ ] **[NewProjectDialog.vue](file:///d:/MyProject/SuzuRead/SuzuRead/src/features/translate/components/NewProjectDialog.vue)**
  - 整理弹窗表单状态与提交校验

---

### 阶段四：验证与质量检查 (Verification)
- [ ] 运行 `pnpm exec vue-tsc --noEmit` 进行 TypeScript 严格类型检查
- [ ] 运行 `pnpm build` 或 `pnpm tauri dev` 确认没有运行时或样式断裂
