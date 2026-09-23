<script setup lang="ts">
import { computed, onMounted, ref } from "vue";
import { useRouter } from "vue-router";
import { FileText, FolderKanban, MoreHorizontal, Plus, Search } from "@lucide/vue";
import { NEmpty, NInput, NPopconfirm, NSkeleton, useMessage } from "naive-ui";
import { deleteProject, listProjects, type ProjectRecord } from "../../../api/project";
import NewProjectDialog from "../components/NewProjectDialog.vue";

const router = useRouter();
const message = useMessage();
const projects = ref<ProjectRecord[]>([]);
const loading = ref(false);
const showNewDialog = ref(false);
const search = ref("");

const filtered = computed(() => {
  const query = search.value.trim().toLocaleLowerCase();
  if (!query) return projects.value;
  return projects.value.filter((project) =>
    [project.title, ...project.authors].some((value) => value.toLocaleLowerCase().includes(query)),
  );
});

async function refresh() {
  loading.value = true;
  try {
    projects.value = await listProjects();
  } catch (error) {
    message.error(`加载工程列表失败：${String(error)}`);
  } finally {
    loading.value = false;
  }
}
function openEditor(project: ProjectRecord) {
  void router.push({ name: "translate", params: { projectId: project.projectId } });
}
function onCreated(project: ProjectRecord) {
  openEditor(project);
}
async function onDelete(project: ProjectRecord) {
  try {
    await deleteProject(project.projectId);
    message.success(`已删除工程《${project.title}》`);
    await refresh();
  } catch (error) {
    message.error(`删除失败：${String(error)}`);
  }
}
function formatDate(value: string) {
  const date = new Date(value);
  return Number.isNaN(date.getTime())
    ? value
    : new Intl.DateTimeFormat("zh-CN", {
        month: "short",
        day: "numeric",
        hour: "2-digit",
        minute: "2-digit",
      }).format(date);
}
onMounted(refresh);
</script>

<template>
  <div class="projects-view route-view">
    <header class="projects-head">
      <div class="projects-head__info">
        <h1 class="view-title">翻译工程</h1>
        <p class="view-description">逐句翻译校对、术语库管理与导出离线双语包</p>
      </div>
      <button
        class="surface-button surface-button--primary new-button"
        type="button"
        @click="showNewDialog = true"
      >
        <Plus :size="16" />
        <span>新建工程</span>
      </button>
    </header>

    <div class="projects-toolbar">
      <div class="search-wrapper">
        <NInput
          v-model:value="search"
          clearable
          class="project-search"
          placeholder="搜索工程标题、作者..."
          aria-label="搜索工程"
        >
          <template #prefix><Search :size="16" class="search-icon" /></template>
        </NInput>
      </div>
      <span class="project-count">共 {{ filtered.length }} 个工程</span>
    </div>

    <div v-if="loading" class="project-grid">
      <article v-for="index in 4" :key="index" class="project-skeleton">
        <NSkeleton circle size="medium" />
        <div class="skeleton-text">
          <NSkeleton text style="width: 50%" />
          <NSkeleton text style="width: 75%" />
        </div>
      </article>
    </div>

    <section v-else-if="projects.length === 0" class="empty-projects">
      <div class="empty-projects__card">
        <div class="empty-projects__icon-wrap">
          <FolderKanban :size="32" />
        </div>
        <h2>开启您的第一个翻译工程</h2>
        <p>导入 TXT 原文，SuzuRead 会自动拆句并提供双栏对照、术语库辅助与实时保存。</p>
        <button
          class="surface-button surface-button--primary empty-create-btn"
          type="button"
          @click="showNewDialog = true"
        >
          <Plus :size="16" />
          <span>从 TXT 导入新建</span>
        </button>
      </div>
    </section>

    <NEmpty
      v-else-if="filtered.length === 0"
      description="没有找到匹配的工程"
      class="project-empty"
    />

    <div v-else class="project-grid">
      <article
        v-for="project in filtered"
        :key="project.projectId"
        class="project-card"
        @click="openEditor(project)"
      >
        <div class="project-card__top">
          <div class="project-icon">
            <FileText :size="20" />
          </div>
          <span class="lang-badge">
            {{ project.sourceLang.toUpperCase() }} → {{ project.targetLang.toUpperCase() }}
          </span>
          <div class="project-menu-wrap">
            <NPopconfirm @positive-click="onDelete(project)">
              <template #trigger>
                <button
                  class="row-menu"
                  type="button"
                  aria-label="删除工程"
                  title="删除工程"
                  @click.stop
                >
                  <MoreHorizontal :size="16" />
                </button>
              </template>
              确定删除工程《{{ project.title }}》？此操作不可撤销。
            </NPopconfirm>
          </div>
        </div>

        <div class="project-card__body">
          <h2 :title="project.title">{{ project.title }}</h2>
          <p class="project-author">
            {{ project.authors.length ? project.authors.join("、") : "未知作者" }}
          </p>
        </div>

        <div class="project-card__footer">
          <time :datetime="project.updatedAt">更新于 {{ formatDate(project.updatedAt) }}</time>
        </div>
      </article>
    </div>

    <NewProjectDialog v-model:show="showNewDialog" @created="onCreated" />
  </div>
</template>

<style scoped>
.projects-head {
  display: flex;
  align-items: flex-end;
  justify-content: space-between;
  gap: 20px;
}

.projects-head__info {
  flex: 1;
}

.new-button {
  flex-shrink: 0;
}

.projects-toolbar {
  display: flex;
  align-items: center;
  justify-content: space-between;
  gap: 16px;
  margin: 24px 0 24px;
  padding-bottom: 16px;
  border-bottom: 1px solid var(--border);
}

.search-wrapper {
  flex: 1;
  max-width: 360px;
}

.search-icon {
  color: var(--text-faint);
}

.project-count {
  color: var(--text-muted);
  font-size: 13px;
}

.project-grid {
  display: grid;
  grid-template-columns: repeat(auto-fill, minmax(280px, 1fr));
  gap: 18px;
}

.project-card {
  position: relative;
  display: flex;
  flex-direction: column;
  justify-content: space-between;
  min-height: 140px;
  padding: 16px 18px;
  border: 1px solid var(--border);
  border-radius: var(--radius-md);
  background: var(--surface);
  box-shadow: var(--shadow-sm);
  cursor: pointer;
  transition:
    transform var(--transition-base),
    border-color var(--transition-base),
    box-shadow var(--transition-base);
}

.project-card:hover {
  transform: translateY(-3px);
  border-color: var(--border-strong);
  box-shadow: var(--shadow-md);
}

.project-card__top {
  display: flex;
  align-items: center;
  justify-content: space-between;
  gap: 10px;
  margin-bottom: 12px;
}

.project-icon {
  width: 36px;
  height: 36px;
  display: grid;
  place-items: center;
  border-radius: var(--radius-sm);
  color: var(--accent);
  background: var(--accent-soft);
}

.lang-badge {
  font: 10.5px var(--font-label);
  font-weight: 600;
  padding: 2px 8px;
  border-radius: var(--radius-xs);
  color: var(--accent);
  background: var(--accent-soft);
}

.project-menu-wrap {
  margin-left: auto;
}

.row-menu {
  width: 26px;
  height: 26px;
  display: grid;
  place-items: center;
  border: 0;
  border-radius: var(--radius-xs);
  color: var(--text-faint);
  background: transparent;
  cursor: pointer;
  opacity: 0;
  transition: all var(--transition-base);
}

.project-card:hover .row-menu,
.row-menu:focus-visible {
  opacity: 1;
}

.row-menu:hover {
  color: var(--text);
  background: var(--surface-muted);
}

.project-card__body {
  flex: 1;
  display: flex;
  flex-direction: column;
  gap: 4px;
}

.project-card__body h2 {
  margin: 0;
  font-size: 14.5px;
  font-weight: 650;
  color: var(--text);
  line-height: 1.4;
  white-space: nowrap;
  overflow: hidden;
  text-overflow: ellipsis;
}

.project-author {
  margin: 0;
  font-size: 12px;
  color: var(--text-muted);
  white-space: nowrap;
  overflow: hidden;
  text-overflow: ellipsis;
}

.project-card__footer {
  margin-top: 14px;
  padding-top: 10px;
  border-top: 1px solid var(--border);
}

.project-card__footer time {
  color: var(--text-faint);
  font: 11px var(--font-label);
}

.project-skeleton {
  display: flex;
  align-items: center;
  gap: 14px;
  padding: 20px;
  border: 1px solid var(--border);
  border-radius: var(--radius-md);
  background: var(--surface);
}

.skeleton-text {
  flex: 1;
  display: flex;
  flex-direction: column;
  gap: 8px;
}

.empty-projects {
  padding: 60px 0;
  display: grid;
  place-items: center;
}

.empty-projects__card {
  max-width: 420px;
  padding: 40px 32px;
  display: flex;
  flex-direction: column;
  align-items: center;
  text-align: center;
  background: var(--surface);
  border: 1px solid var(--border);
  border-radius: var(--radius-lg);
  box-shadow: var(--shadow-sm);
}

.empty-projects__icon-wrap {
  width: 64px;
  height: 64px;
  display: grid;
  place-items: center;
  border-radius: 50%;
  color: var(--accent);
  background: var(--accent-soft);
  margin-bottom: 18px;
}

.empty-projects h2 {
  margin: 0 0 8px;
  font-size: 18px;
  font-weight: 700;
  color: var(--text);
}

.empty-projects p {
  margin: 0 0 24px;
  color: var(--text-muted);
  font-size: 13px;
  line-height: 1.6;
}

.empty-create-btn {
  padding: 0 20px;
  height: 38px;
}

.project-empty {
  padding: 80px 0;
}

@media (max-width: 760px) {
  .projects-head {
    flex-direction: column;
    align-items: flex-start;
  }
  .projects-toolbar {
    flex-direction: column;
    align-items: stretch;
  }
  .search-wrapper {
    max-width: 100%;
  }
  .project-grid {
    grid-template-columns: 1fr;
  }
}
</style>
