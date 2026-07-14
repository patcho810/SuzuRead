<script setup lang="ts">
// 翻译工程列表页：新建（从 txt）/ 打开 / 删除。生产态入口，与书架（消费态）分开。
import { ref, onMounted } from "vue";
import { useRouter } from "vue-router";
import {
  NButton,
  NSpace,
  NText,
  NEmpty,
  NGrid,
  NGridItem,
  NCard,
  NTag,
  NSpin,
  NPopconfirm,
  useMessage,
} from "naive-ui";
import {
  listProjects,
  deleteProject,
  type ProjectRecord,
} from "../../../api/project";
import NewProjectDialog from "../components/NewProjectDialog.vue";

const router = useRouter();
const message = useMessage();

const projects = ref<ProjectRecord[]>([]);
const loading = ref(false);
const showNewDialog = ref(false);

async function refresh() {
  loading.value = true;
  try {
    projects.value = await listProjects();
  } catch (e) {
    message.error(`加载工程列表失败：${String(e)}`);
  } finally {
    loading.value = false;
  }
}

function openEditor(project: ProjectRecord) {
  router.push({ name: "translate", params: { projectId: project.projectId } });
}

function onCreated(project: ProjectRecord) {
  // 建好直接进编辑器。
  openEditor(project);
}

async function onDelete(project: ProjectRecord) {
  try {
    await deleteProject(project.projectId);
    message.success(`已删除工程《${project.title}》`);
    await refresh();
  } catch (e) {
    message.error(`删除失败：${String(e)}`);
  }
}

onMounted(refresh);
</script>

<template>
  <NSpace vertical size="large">
    <NSpace justify="end" align="center">
      <NButton type="primary" @click="showNewDialog = true">从 TXT 新建工程</NButton>
    </NSpace>

    <NSpin :show="loading">
      <NEmpty
        v-if="!loading && projects.length === 0"
        description="还没有翻译工程，从一个 txt 新建一个开始"
      >
        <template #extra>
          <NButton size="small" @click="showNewDialog = true">从 TXT 新建工程</NButton>
        </template>
      </NEmpty>

      <NGrid v-else :cols="4" :x-gap="16" :y-gap="16" responsive="screen">
        <NGridItem v-for="project in projects" :key="project.projectId">
          <NCard
            hoverable
            :title="project.title"
            size="small"
            style="cursor: pointer"
            @click="openEditor(project)"
          >
            <template #header-extra>
              <NTag size="small" :bordered="false">
                {{ project.sourceLang }} → {{ project.targetLang }}
              </NTag>
            </template>
            <NSpace vertical size="small">
              <NText depth="3" style="font-size: 13px">
                {{ project.authors.length ? project.authors.join("、") : "未知作者" }}
              </NText>
              <NPopconfirm @positive-click="onDelete(project)">
                <template #trigger>
                  <NButton text size="tiny" type="error" @click.stop>删除</NButton>
                </template>
                确定删除工程《{{ project.title }}》？工程目录会一并删除，此操作不可撤销。
              </NPopconfirm>
            </NSpace>
          </NCard>
        </NGridItem>
      </NGrid>
    </NSpin>

    <NewProjectDialog v-model:show="showNewDialog" @created="onCreated" />
  </NSpace>
</template>
