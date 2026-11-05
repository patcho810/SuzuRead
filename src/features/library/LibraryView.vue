<script setup lang="ts">
import { computed, onMounted, onBeforeUnmount, ref, watch } from "vue";
import { useRouter } from "vue-router";
import { BookOpenText, Grid2X2, List, Plus, Search, Upload } from "@lucide/vue";
import { NEmpty, NInput, NSelect, NSkeleton, useMessage } from "naive-ui";
import { deletePackage, type PackageRecord } from "../../api/package";
import {
  listBooks,
  prepareBookImport,
  cancelBookImport,
  type ImportPreview,
  type BookRecord,
} from "../../api/books";
import ImportBookDialog from "./components/ImportBookDialog.vue";
import { useAppCommandsStore } from "../../stores/appCommands";
import BookCard from "./components/BookCard.vue";
import { backupBook, restoreBookBackup } from "../../api/backup";

const router = useRouter();
const message = useMessage();
const commands = useAppCommandsStore();
const packages = ref<PackageRecord[]>([]);
const loading = ref(false);
const importing = ref(false);
const backupBusy = ref(false);
async function onBackup(pkg?: PackageRecord) {
  if (backupBusy.value) return;
  backupBusy.value = true;
  try {
    if (pkg) {
      if (await backupBook(pkg.library_id))
        message.success("作品备份已保存，包含编辑状态、阅读位置和关联术语表。");
    } else {
      const restored = await restoreBookBackup();
      if (restored) {
        message.success(`已恢复为新副本《${restored.title}》`);
        await refresh();
      }
    }
  } catch (cause) {
    message.error(String(cause));
  } finally {
    backupBusy.value = false;
  }
}
const preview = ref<ImportPreview | null>(null);
const language = ref<string | null>(null);
let disposed = false;
const search = ref("");
const view = ref<"grid" | "list">("grid");

const filtered = computed(() => {
  const query = search.value.trim().toLocaleLowerCase();
  return packages.value.filter(
    (item) =>
      (!language.value || item.source_lang.split(/[-_]/)[0].toLowerCase() === language.value) &&
      [item.title, ...item.authors].some((value) => value.toLocaleLowerCase().includes(query)),
  );
});

async function refresh() {
  loading.value = true;
  try {
    packages.value = await listBooks();
  } catch (error) {
    message.error(`加载书架失败：${String(error)}`);
  } finally {
    loading.value = false;
  }
}

async function onImport() {
  if (importing.value || preview.value) return;
  importing.value = true;
  try {
    const result = await prepareBookImport();
    if (!result) return;
    if (disposed) {
      await cancelBookImport(result.importId);
      return;
    }
    preview.value = result;
  } catch (error) {
    message.error(`导入失败：${String(error)}`);
  } finally {
    importing.value = false;
  }
}

function closeImport() {
  const id = preview.value?.importId;
  preview.value = null;
  if (id) void cancelBookImport(id).catch((error) => message.error(String(error)));
}
function imported(book: BookRecord, existed: boolean) {
  preview.value = null;
  message[existed ? "info" : "success"](
    existed ? `《${book.title}》已存在，保留原有设置与修订` : `已导入《${book.title}》`,
  );
  void refresh();
}
onBeforeUnmount(() => {
  disposed = true;
  const id = preview.value?.importId;
  if (id) void cancelBookImport(id).catch(() => {});
});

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
      <div class="library-head__info">
        <h1 class="view-title">我的书架</h1>
        <p class="view-description">管理并沉浸阅读导入的双语书籍与长篇作品</p>
      </div>
      <button
        class="surface-button surface-button--primary import-button"
        type="button"
        :disabled="importing"
        @click="onImport"
      >
        <Upload :size="16" />
        <span>{{ importing ? "正在导入..." : "导入书籍" }}</span>
      </button>
    </header>

    <div class="library-toolbar">
      <button class="surface-button" :disabled="backupBusy" @click="onBackup()">恢复备份</button>
      <NSelect
        v-model:value="language"
        clearable
        placeholder="全部语言"
        :style="{ width: '140px' }"
        :options="[
          { label: '日语', value: 'ja' },
          { label: '英语', value: 'en' },
        ]"
      />
      <div class="search-wrapper">
        <NInput
          v-model:value="search"
          clearable
          class="library-search"
          placeholder="搜索书名、作者..."
          aria-label="搜索书架"
        >
          <template #prefix><Search :size="16" class="search-icon" /></template>
        </NInput>
      </div>
      <div class="toolbar-right">
        <span class="library-count">共 {{ filtered.length }} 本书</span>
        <div class="view-switch" aria-label="显示方式">
          <button
            type="button"
            title="网格视图"
            aria-label="网格视图"
            :class="{ active: view === 'grid' }"
            @click="view = 'grid'"
          >
            <Grid2X2 :size="16" />
          </button>
          <button
            type="button"
            title="列表视图"
            aria-label="列表视图"
            :class="{ active: view === 'list' }"
            @click="view = 'list'"
          >
            <List :size="16" />
          </button>
        </div>
      </div>
    </div>

    <div v-if="loading" class="book-grid" aria-label="正在加载书架">
      <div v-for="index in 6" :key="index" class="book-skeleton">
        <NSkeleton class="book-skeleton__cover" />
        <NSkeleton text style="width: 82%; margin-top: 8px" />
        <NSkeleton text style="width: 50%; margin-top: 4px" />
      </div>
    </div>

    <section v-else-if="packages.length === 0" class="empty-library">
      <div class="empty-library__card">
        <div class="empty-library__icon-wrap">
          <BookOpenText :size="32" />
        </div>
        <h2>书架空空如也</h2>
        <p>导入 TXT 或 .srpkg 阅读包，在同一本书中阅读、查词和继续精译。</p>
        <button
          class="surface-button surface-button--primary empty-import-btn"
          type="button"
          @click="onImport"
        >
          <Plus :size="16" />
          <span>导入第一本书</span>
        </button>
      </div>
    </section>

    <NEmpty
      v-else-if="filtered.length === 0"
      description="没有找到匹配的书籍"
      class="search-empty"
    />

    <div v-else :class="view === 'grid' ? 'book-grid' : 'book-list'">
      <BookCard
        v-for="(pkg, index) in filtered"
        :key="pkg.library_id"
        :pkg="pkg"
        :index="index"
        :compact="view === 'list'"
        @click="openReader(pkg)"
        @delete="onDelete(pkg)"
        @backup="onBackup(pkg)"
      />
      <button v-if="view === 'grid'" class="add-book-card" type="button" @click="onImport">
        <div class="add-book-card__icon">
          <Plus :size="22" />
        </div>
        <strong>导入新书籍</strong>
        <span>支持 TXT 和 .srpkg</span>
      </button>
    </div>
    <ImportBookDialog v-if="preview" :preview="preview" @close="closeImport" @imported="imported" />
  </div>
</template>

<style scoped>
.library-head {
  display: flex;
  align-items: flex-end;
  justify-content: space-between;
  gap: 20px;
}

.library-head__info {
  flex: 1;
}

.import-button {
  flex-shrink: 0;
}

.library-toolbar {
  display: flex;
  align-items: center;
  justify-content: space-between;
  gap: 16px;
  margin: 24px 0 28px;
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

.toolbar-right {
  display: flex;
  align-items: center;
  gap: 16px;
}

.library-count {
  color: var(--text-muted);
  font-size: 13px;
}

.view-switch {
  display: flex;
  background: var(--surface-muted);
  padding: 3px;
  border-radius: var(--radius-sm);
  border: 1px solid var(--border);
}

.view-switch button {
  width: 32px;
  height: 28px;
  display: grid;
  place-items: center;
  border: 0;
  border-radius: 6px;
  color: var(--text-muted);
  background: transparent;
  cursor: pointer;
  transition: all var(--transition-base);
}

.view-switch button:hover {
  color: var(--text);
}

.view-switch button.active {
  color: var(--accent);
  background: var(--surface);
  box-shadow: var(--shadow-sm);
}

.book-grid {
  display: grid;
  grid-template-columns: repeat(auto-fill, minmax(160px, 1fr));
  gap: 32px 24px;
}

.book-list {
  display: flex;
  flex-direction: column;
  gap: 8px;
}

.book-skeleton {
  min-width: 0;
}

.book-skeleton__cover {
  aspect-ratio: 0.72;
  border-radius: var(--radius-md);
}

.add-book-card {
  aspect-ratio: 0.72;
  display: flex;
  flex-direction: column;
  align-items: center;
  justify-content: center;
  gap: 8px;
  border: 1.5px dashed var(--border-strong);
  border-radius: var(--radius-md);
  color: var(--text-muted);
  background: transparent;
  cursor: pointer;
  transition: all var(--transition-base);
}

.add-book-card__icon {
  width: 44px;
  height: 44px;
  display: grid;
  place-items: center;
  border-radius: 50%;
  background: var(--surface-muted);
  color: var(--text-muted);
  transition: all var(--transition-base);
}

.add-book-card:hover {
  border-color: var(--accent);
  background: var(--accent-soft);
}

.add-book-card:hover .add-book-card__icon {
  background: var(--accent);
  color: #ffffff;
  transform: scale(1.08);
}

.add-book-card strong {
  color: var(--text);
  font-size: 13px;
  font-weight: 600;
}

.add-book-card span {
  font-size: 11px;
  color: var(--text-faint);
}

.empty-library {
  padding: 60px 0;
  display: grid;
  place-items: center;
}

.empty-library__card {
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

.empty-library__icon-wrap {
  width: 64px;
  height: 64px;
  display: grid;
  place-items: center;
  border-radius: 50%;
  color: var(--accent);
  background: var(--accent-soft);
  margin-bottom: 18px;
}

.empty-library h2 {
  margin: 0 0 8px;
  font-size: 18px;
  font-weight: 700;
  color: var(--text);
}

.empty-library p {
  margin: 0 0 24px;
  color: var(--text-muted);
  font-size: 13px;
  line-height: 1.6;
}

.empty-import-btn {
  padding: 0 20px;
  height: 38px;
}

.search-empty {
  padding: 80px 0;
}

@media (max-width: 760px) {
  .library-head {
    flex-direction: column;
    align-items: flex-start;
  }
  .library-toolbar {
    flex-direction: column;
    align-items: stretch;
  }
  .search-wrapper {
    max-width: 100%;
  }
  .book-grid {
    grid-template-columns: repeat(auto-fill, minmax(136px, 1fr));
    gap: 20px 16px;
  }
}
</style>
