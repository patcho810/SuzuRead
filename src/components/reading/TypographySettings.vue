<script setup lang="ts">
// 阅读排版设置：从顶栏 ⋯ 弹出，逐项滑块调节缩进/字距/行距/段距/正文边距。
// 只读写阅读排版 store；数值即时落到 CSS 变量（阅读页与翻译页的预览共用）。
import { NButton, NPopover, NSlider, NSwitch } from "naive-ui";
import { storeToRefs } from "pinia";
import { useReadingTypographyStore, TYPOGRAPHY_RANGES } from "../../stores/readingTypography";
import { useReadingPalette } from "../../theme/useReadingPalette";

const store = useReadingTypographyStore();
const { prefs } = storeToRefs(store);

// 面板内容被 NPopover teleport 到 body，拿不到 .reader-shell 上的 --r-* 继承，自己绑一份。
const readerVars = useReadingPalette();

// 每行一项：字段 key + 中文标签 + 数值格式化（滑块 tooltip / 右侧读数共用）。
const rows: {
  key: keyof typeof TYPOGRAPHY_RANGES;
  label: string;
  format: (v: number) => string;
}[] = [
  { key: "fontSize", label: "字号", format: (v) => `${v}px` },
  { key: "indent", label: "段首缩进", format: (v) => `${v} 字` },
  { key: "letterSpacing", label: "字间距", format: (v) => v.toFixed(2) },
  { key: "lineHeight", label: "行间距", format: (v) => v.toFixed(2) },
  { key: "paragraphGap", label: "段间距", format: (v) => `${v}px` },
  { key: "pagePadding", label: "正文边距", format: (v) => `${v}px` },
];
</script>

<template>
  <NPopover trigger="click" placement="bottom-end" :width="288">
    <!-- No hover tooltip here: it would stay up over the open panel. -->
    <template #trigger>
      <NButton quaternary circle aria-label="阅读排版" title="阅读排版">Aa</NButton>
    </template>

    <div class="typo-panel" :style="readerVars">
      <div class="typo-panel__head">
        <strong>阅读排版</strong>
        <NButton text size="tiny" class="reset-btn" @click="store.reset()">恢复默认</NButton>
      </div>

      <div v-for="row in rows" :key="row.key" class="typo-row">
        <div class="typo-row__label">
          <span>{{ row.label }}</span>
          <span class="typo-row__value">{{ row.format(prefs[row.key]) }}</span>
        </div>
        <NSlider
          v-model:value="prefs[row.key]"
          :min="TYPOGRAPHY_RANGES[row.key].min"
          :max="TYPOGRAPHY_RANGES[row.key].max"
          :step="TYPOGRAPHY_RANGES[row.key].step"
          :tooltip="false"
        />
      </div>

      <div class="typo-row typo-row--switch">
        <span>翻页模式</span>
        <NSwitch v-model:value="prefs.paged" size="small" />
      </div>
    </div>
  </NPopover>
</template>

<style scoped>
.typo-panel__head {
  display: flex;
  align-items: center;
  justify-content: space-between;
  margin-bottom: 8px;
  border-bottom: 1px solid var(--r-border);
  padding-bottom: 8px;
}

.typo-row {
  padding: 6px 0;
}

.typo-row__label {
  display: flex;
  align-items: center;
  justify-content: space-between;
  font-size: 13px;
}

.typo-row__value {
  color: var(--r-text-faint);
  font-variant-numeric: tabular-nums;
}

/* 布尔开关行：标签与开关左右对齐，与滑块行区分。 */
.typo-row--switch {
  display: flex;
  align-items: center;
  justify-content: space-between;
  margin-top: 4px;
  padding-top: 12px;
  border-top: 1px solid var(--r-border);
  font-size: 13px;
}
</style>
