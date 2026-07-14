<script setup lang="ts">
// 新建工程对话框：填元信息（标题 / 作者 / 源语言 / 目标语言）→ 弹选择器挑 txt → 建工程。
// txt 无法可靠推断这些字段，故表单填。选择器在 Rust 侧拉起（前端不接触路径）。
import { ref } from "vue";
import {
  NModal,
  NCard,
  NForm,
  NFormItem,
  NInput,
  NDynamicInput,
  NButton,
  NSpace,
  useMessage,
} from "naive-ui";
import { createProjectFromTxt, type ProjectRecord } from "../../../api/project";

const show = defineModel<boolean>("show", { required: true });
const emit = defineEmits<{ created: [project: ProjectRecord] }>();

const message = useMessage();

// 语言默认值：日文原文 → 简中译文（本项目主用场景）。用户可改。
const title = ref("");
const authors = ref<string[]>([]);
const sourceLang = ref("ja");
const targetLang = ref("zh-CN");
const creating = ref(false);

function reset() {
  title.value = "";
  authors.value = [];
  sourceLang.value = "ja";
  targetLang.value = "zh-CN";
}

async function onCreate() {
  if (!sourceLang.value.trim() || !targetLang.value.trim()) {
    message.warning("请填写源语言与目标语言");
    return;
  }
  creating.value = true;
  try {
    const project = await createProjectFromTxt({
      // 标题留空则后端用 txt 文件名兜底。
      title: title.value.trim() || null,
      authors: authors.value.map((a) => a.trim()).filter(Boolean),
      sourceLang: sourceLang.value.trim(),
      targetLang: targetLang.value.trim(),
    });
    if (!project) {
      return; // 用户在选择器取消。
    }
    message.success(`已创建工程《${project.title}》`);
    emit("created", project);
    show.value = false;
    reset();
  } catch (e) {
    message.error(`创建失败：${String(e)}`);
  } finally {
    creating.value = false;
  }
}
</script>

<template>
  <NModal v-model:show="show">
    <NCard style="width: 460px" title="从 TXT 新建翻译工程" :bordered="false" role="dialog">
      <NForm label-placement="left" label-width="80">
        <NFormItem label="标题">
          <NInput v-model:value="title" placeholder="留空则用 txt 文件名" />
        </NFormItem>
        <NFormItem label="作者">
          <NDynamicInput
            v-model:value="authors"
            :min="0"
            placeholder="作者名"
            #="{ index }"
          >
            <NInput v-model:value="authors[index]" placeholder="作者名" />
          </NDynamicInput>
        </NFormItem>
        <NFormItem label="源语言">
          <NInput v-model:value="sourceLang" placeholder="如 ja" />
        </NFormItem>
        <NFormItem label="目标语言">
          <NInput v-model:value="targetLang" placeholder="如 zh-CN" />
        </NFormItem>
      </NForm>
      <template #footer>
        <NSpace justify="end">
          <NButton @click="show = false">取消</NButton>
          <NButton type="primary" :loading="creating" @click="onCreate">
            选择 txt 并创建
          </NButton>
        </NSpace>
      </template>
    </NCard>
  </NModal>
</template>
