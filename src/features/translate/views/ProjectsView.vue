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
      <h1 class="view-title">翻译工程</h1>
      <button
        class="surface-button surface-button--primary new-button"
        type="button"
        @click="showNewDialog = true"
      >
        <Plus :size="17" />新建工程
      </button>
    </header>

    <div class="projects-toolbar">
      <NInput v-model:value="search" clearable class="project-search" placeholder="搜索工程或作者"
        ><template #prefix><Search :size="17" /></template
      ></NInput>
      <span>{{ filtered.length }} 个工程</span>
    </div>

    <div v-if="loading" class="project-list">
      <article v-for="index in 4" :key="index" class="project-skeleton">
        <NSkeleton circle size="medium" />
        <div><NSkeleton text style="width: 44%" /><NSkeleton text style="width: 70%" /></div>
      </article>
    </div>

    <section v-else-if="projects.length === 0" class="empty-projects">
      <span><FolderKanban :size="34" /></span>
      <h2>开始第一个翻译工程</h2>
      <p>选择一个 TXT 原稿，SuzuRead 会创建可逐句编辑和随时保存的本地工程。</p>
      <button
        class="surface-button surface-button--primary"
        type="button"
        @click="showNewDialog = true"
      >
        <Plus :size="17" />从 TXT 新建
      </button>
    </section>

    <NEmpty v-else-if="filtered.length === 0" description="没有匹配的工程" class="project-empty" />

    <div v-else class="project-list">
      <article
        v-for="project in filtered"
        :key="project.projectId"
        class="project-row"
        @click="openEditor(project)"
      >
        <span class="project-icon"><FileText :size="20" /></span>
        <div class="project-main">
          <h2>{{ project.title }}</h2>
          <p>{{ project.authors.length ? project.authors.join("、") : "未知作者" }}</p>
        </div>
        <span class="lang-pair"
          >{{ project.sourceLang.toUpperCase() }} → {{ project.targetLang.toUpperCase() }}</span
        >
        <time :datetime="project.updatedAt">更新于 {{ formatDate(project.updatedAt) }}</time>
        <NPopconfirm @positive-click="onDelete(project)">
          <template #trigger
            ><button class="row-menu" type="button" aria-label="删除工程" @click.stop>
              <MoreHorizontal :size="18" /></button
          ></template>
          确定删除工程《{{ project.title }}》？工程目录会一并删除，此操作不可撤销。
        </NPopconfirm>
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
  gap: 24px;
}
.new-button,
.empty-projects button {
  display: inline-flex;
  align-items: center;
  gap: 7px;
  white-space: nowrap;
}
.projects-toolbar {
  min-height: 64px;
  display: flex;
  align-items: center;
  gap: 14px;
  margin: 28px 0 12px;
  border-top: 1px solid var(--border);
  border-bottom: 1px solid var(--border);
}
.project-search {
  width: min(380px, 54vw);
}
.projects-toolbar > span {
  margin-left: auto;
  color: var(--text-faint);
  font: 11px var(--font-label);
}
.project-list {
  display: grid;
}
.project-row,
.project-skeleton {
  min-width: 0;
  min-height: 82px;
  display: grid;
  grid-template-columns: 42px minmax(0, 1fr) auto auto 32px;
  align-items: center;
  gap: 14px;
  border-bottom: 1px solid var(--border);
  padding: 11px 6px;
  cursor: pointer;
}
.project-row:hover {
  background: color-mix(in srgb, var(--surface) 72%, transparent);
}
.project-icon {
  width: 38px;
  height: 38px;
  display: grid;
  place-items: center;
  border-radius: 9px;
  color: var(--accent);
  background: var(--accent-soft);
}
.project-main {
  min-width: 0;
}
.project-main h2 {
  margin: 0;
  overflow: hidden;
  font-size: 14px;
  text-overflow: ellipsis;
  white-space: nowrap;
}
.project-main p {
  margin: 5px 0 0;
  color: var(--text-muted);
  font-size: 11px;
}
.lang-pair {
  border-radius: 6px;
  padding: 4px 7px;
  color: var(--accent-hover);
  background: var(--accent-soft);
  font: 9px var(--font-label);
}
.project-row time {
  color: var(--text-faint);
  font: 10px var(--font-label);
  white-space: nowrap;
}
.row-menu {
  width: 30px;
  height: 30px;
  display: grid;
  place-items: center;
  border: 0;
  border-radius: 6px;
  color: var(--text-faint);
  background: transparent;
  cursor: pointer;
  opacity: 0;
}
.project-row:hover .row-menu,
.row-menu:focus-visible {
  opacity: 1;
}
.row-menu:hover {
  color: var(--text);
  background: var(--surface-muted);
}
.project-skeleton {
  grid-template-columns: 42px 1fr;
  cursor: default;
}
.project-skeleton > div {
  display: grid;
  gap: 7px;
}
.empty-projects {
  min-height: 350px;
  display: grid;
  justify-items: center;
  align-content: center;
  text-align: center;
}
.empty-projects > span {
  width: 70px;
  height: 70px;
  display: grid;
  place-items: center;
  border-radius: 50%;
  color: var(--accent);
  background: var(--accent-soft);
}
.empty-projects h2 {
  margin: 18px 0 7px;
  font-size: 20px;
}
.empty-projects p {
  max-width: 48ch;
  margin: 0 0 20px;
  color: var(--text-muted);
  line-height: 1.65;
}
.project-empty {
  padding: 80px 0;
}
@media (max-width: 800px) {
  .project-row {
    grid-template-columns: 42px minmax(0, 1fr) auto 32px;
  }
  .project-row time {
    display: none;
  }
}
</style>
