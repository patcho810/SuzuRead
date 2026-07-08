<script setup lang="ts">
// 书架首页。W2: 导入 .srpkg（Rust 侧弹选择器）、列表、打开、删除。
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
  importPackage,
  listPackages,
  deletePackage,
  type PackageRecord,
} from "../../api/package";

const router = useRouter();
const message = useMessage();

const packages = ref<PackageRecord[]>([]);
const loading = ref(false);
const importing = ref(false);

async function refresh() {
  loading.value = true;
  try {
    packages.value = await listPackages();
  } catch (e) {
    message.error(`加载书架失败：${String(e)}`);
  } finally {
    loading.value = false;
  }
}

async function onImport() {
  importing.value = true;
  try {
    const result = await importPackage();
    if (!result) {
      return; // 用户取消。
    }
    if (result.alreadyExisted) {
      message.info(`《${result.record.title}》已在书架中`);
    } else {
      message.success(`已导入《${result.record.title}》`);
    }
    await refresh();
  } catch (e) {
    message.error(`导入失败：${String(e)}`);
  } finally {
    importing.value = false;
  }
}

function openReader(pkg: PackageRecord) {
  router.push({ name: "reader", params: { libraryId: pkg.library_id } });
}

async function onDelete(pkg: PackageRecord) {
  try {
    await deletePackage(pkg.library_id);
    message.success(`已移除《${pkg.title}》`);
    await refresh();
  } catch (e) {
    message.error(`移除失败：${String(e)}`);
  }
}

onMounted(refresh);
</script>

<template>
  <NSpace vertical size="large">
    <NSpace justify="end" align="center">
      <NButton type="primary" :loading="importing" @click="onImport">
        导入 .srpkg
      </NButton>
    </NSpace>

    <NSpin :show="loading">
      <NEmpty
        v-if="!loading && packages.length === 0"
        description="书架还是空的，导入一个 .srpkg 开始阅读"
      >
        <template #extra>
          <NButton size="small" :loading="importing" @click="onImport">
            导入 .srpkg
          </NButton>
        </template>
      </NEmpty>

      <NGrid v-else :cols="4" :x-gap="16" :y-gap="16" responsive="screen">
        <NGridItem v-for="pkg in packages" :key="pkg.library_id">
          <NCard
            hoverable
            :title="pkg.title"
            size="small"
            style="cursor: pointer"
            @click="openReader(pkg)"
          >
            <template #header-extra>
              <NTag size="small" :bordered="false">
                {{ pkg.source_lang }} → {{ pkg.target_lang }}
              </NTag>
            </template>
            <NSpace vertical size="small">
              <NText depth="3" style="font-size: 13px">
                {{ pkg.authors.length ? pkg.authors.join("、") : "未知作者" }}
              </NText>
              <NPopconfirm @positive-click="onDelete(pkg)">
                <template #trigger>
                  <NButton
                    text
                    size="tiny"
                    type="error"
                    @click.stop
                  >
                    移除
                  </NButton>
                </template>
                确定从书架移除《{{ pkg.title }}》？阅读进度也会一并删除。
              </NPopconfirm>
            </NSpace>
          </NCard>
        </NGridItem>
      </NGrid>
    </NSpin>
  </NSpace>
</template>
