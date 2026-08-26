<script setup lang="ts">
import { computed, onMounted, ref, watch } from "vue";
import { useRouter } from "vue-router";
import { BookOpenText, Grid2X2, List, Plus, Search, Upload } from "@lucide/vue";
import { NEmpty, NInput, NSkeleton, useMessage } from "naive-ui";
import { importPackage, listPackages, deletePackage, type PackageRecord } from "../../api/package";
import { useAppCommandsStore } from "../../stores/appCommands";
import BookCard from "./components/BookCard.vue";

const router = useRouter();
const message = useMessage();
const commands = useAppCommandsStore();
const packages = ref<PackageRecord[]>([]);
const loading = ref(false);
const importing = ref(false);
const search = ref("");
const view = ref<"grid" | "list">("grid");

const filtered = computed(() => {
  const query = search.value.trim().toLocaleLowerCase();
  if (!query) return packages.value;
  return packages.value.filter((item) =>
    [item.title, ...item.authors].some((value) => value.toLocaleLowerCase().includes(query)),
  );
});

async function refresh() {
  loading.value = true;
  try {
    packages.value = await listPackages();
  } catch (error) {
    message.error(`加载书架失败：${String(error)}`);
  } finally {
    loading.value = false;
  }
}

async function onImport() {
  if (importing.value) return;
  importing.value = true;
  try {
    const result = await importPackage();
    if (!result) return;
    message[result.alreadyExisted ? "info" : "success"](
      result.alreadyExisted
        ? `《${result.record.title}》已在书架中`
        : `已导入《${result.record.title}》`,
    );
    await refresh();
  } catch (error) {
    message.error(`导入失败：${String(error)}`);
  } finally {
    importing.value = false;
  }
}

function openReader(pkg: PackageRecord) {
  void router.push({ name: "reader", params: { libraryId: pkg.library_id } });
}

async function onDelete(pkg: PackageRecord) {
  try {
    await deletePackage(pkg.library_id);
    message.success(`已移除《${pkg.title}》`);
    await refresh();
  } catch (error) {
    message.error(`移除失败：${String(error)}`);
  }
}

watch(
  () => commands.pending,
  (command) => {
    if (command?.type !== "import-books") return;
    commands.consume(command.id);
    void onImport();
  },
  { immediate: true, deep: true },
);

onMounted(refresh);
</script>

<template>
  <div class="library-view route-view">
    <header class="library-head">
      <div>
        <h1 class="view-title">我的书架</h1>
      </div>
      <button
        class="surface-button surface-button--primary import-button"
        type="button"
        :disabled="importing"
        @click="onImport"
      >
        <Upload :size="17" />{{ importing ? "正在导入" : "导入书籍" }}
      </button>
    </header>

    <div class="library-toolbar">
      <NInput
        v-model:value="search"
        clearable
        class="library-search"
        placeholder="搜索书名或作者"
        aria-label="搜索书架"
      >
        <template #prefix><Search :size="17" /></template>
      </NInput>
      <span class="library-count">{{ filtered.length }} 本书</span>
      <div class="view-switch" aria-label="显示方式">
        <button
          type="button"
          aria-label="网格视图"
          :aria-pressed="view === 'grid'"
          @click="view = 'grid'"
        >
          <Grid2X2 :size="17" />
        </button>
        <button
          type="button"
          aria-label="列表视图"
          :aria-pressed="view === 'list'"
          @click="view = 'list'"
        >
          <List :size="18" />
        </button>
      </div>
    </div>

    <div v-if="loading" class="book-grid" aria-label="正在加载书架">
      <div v-for="index in 5" :key="index" class="book-skeleton">
        <NSkeleton class="book-skeleton__cover" />
        <NSkeleton text style="width: 82%" />
        <NSkeleton text style="width: 55%" />
      </div>
    </div>

    <section v-else-if="packages.length === 0" class="empty-library">
      <span class="empty-library__icon"><BookOpenText :size="35" /></span>
      <h2>给书架放入第一本书</h2>
      <p>导入 .srpkg 阅读包，正文、译文和阅读进度都会保存在本机。</p>
      <button class="surface-button surface-button--primary" type="button" @click="onImport">
        <Plus :size="17" />导入书籍
      </button>
    </section>

    <NEmpty v-else-if="filtered.length === 0" description="没有匹配的书籍" class="search-empty" />

    <div v-else :class="view === 'grid' ? 'book-grid' : 'book-list'">
      <BookCard
        v-for="(pkg, index) in filtered"
        :key="pkg.library_id"
        :pkg="pkg"
        :index="index"
        :compact="view === 'list'"
        @click="openReader(pkg)"
        @delete="onDelete(pkg)"
      />
      <button v-if="view === 'grid'" class="add-book-card" type="button" @click="onImport">
        <Plus :size="25" />
        <strong>添加书籍</strong>
        <span>导入新的 .srpkg 内容</span>
      </button>
    </div>
  </div>
</template>

<style scoped>
.library-head {
  display: flex;
  align-items: flex-end;
  justify-content: space-between;
  gap: 24px;
}
.import-button {
  display: inline-flex;
  align-items: center;
  gap: 8px;
  white-space: nowrap;
}
.library-toolbar {
  min-height: 64px;
  display: flex;
  align-items: center;
  gap: 12px;
  margin: 28px 0 24px;
  border-top: 1px solid var(--border);
  border-bottom: 1px solid var(--border);
}
.library-search {
  width: min(380px, 52vw);
}
.library-count {
  margin-left: auto;
  color: var(--text-faint);
  font: 12px var(--font-label);
}
.view-switch {
  display: flex;
  border: 1px solid var(--border);
  border-radius: var(--radius-sm);
  overflow: hidden;
}
.view-switch button {
  width: 35px;
  height: 32px;
  display: grid;
  place-items: center;
  border: 0;
  color: var(--text-muted);
  background: var(--surface-raised);
  cursor: pointer;
}
.view-switch button + button {
  border-left: 1px solid var(--border);
}
.view-switch button[aria-pressed="true"] {
  color: var(--accent);
  background: var(--accent-soft);
}
.book-grid {
  display: grid;
  grid-template-columns: repeat(auto-fill, minmax(154px, 1fr));
  gap: 32px 24px;
}
.book-list {
  display: grid;
  gap: 8px;
}
.book-skeleton {
  min-width: 0;
}
.book-skeleton__cover {
  aspect-ratio: 0.7;
  margin-bottom: 12px;
  border-radius: var(--radius-md);
}
.add-book-card {
  min-height: 260px;
  display: flex;
  flex-direction: column;
  align-items: center;
  justify-content: center;
  gap: 8px;
  border: 1px dashed var(--border-strong);
  border-radius: var(--radius-md);
  color: var(--text-muted);
  background: transparent;
  cursor: pointer;
}
.add-book-card:hover {
  border-color: var(--accent);
  color: var(--accent);
  background: var(--accent-soft);
}
.add-book-card strong {
  color: currentColor;
  font-size: 13px;
}
.add-book-card span {
  font-size: 11px;
}
.empty-library {
  min-height: 350px;
  display: grid;
  justify-items: center;
  align-content: center;
  text-align: center;
}
.empty-library__icon {
  width: 70px;
  height: 70px;
  display: grid;
  place-items: center;
  border-radius: 50%;
  color: var(--accent);
  background: var(--accent-soft);
}
.empty-library h2 {
  margin: 18px 0 7px;
  font-size: 20px;
}
.empty-library p {
  max-width: 46ch;
  margin: 0 0 20px;
  color: var(--text-muted);
  line-height: 1.65;
}
.empty-library button {
  display: inline-flex;
  align-items: center;
  gap: 7px;
}
.search-empty {
  padding: 80px 0;
}
@media (max-width: 760px) {
  .library-head {
    align-items: flex-start;
  }
  .book-grid {
    grid-template-columns: repeat(auto-fill, minmax(132px, 1fr));
    gap: 24px 18px;
  }
  .library-count {
    display: none;
  }
}
</style>
