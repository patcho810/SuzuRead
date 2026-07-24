<script setup lang="ts">
/**
 * 品牌 Logo 组件 (SuzuRead 双铃铛图标)
 */
interface Props {
  /** 图标尺寸 (px)，默认 28 */
  size?: number;
  /** 是否在图标右侧显示应用名称 "SuzuRead" */
  label?: boolean;
}

withDefaults(defineProps<Props>(), {
  size: 28,
  label: false,
});
</script>

<template>
  <span class="brand-logo" :class="{ 'brand-logo--labelled': label }">
    <svg
      :width="size"
      :height="size"
      viewBox="0 0 32 32"
      role="img"
      aria-label="SuzuRead Double Bell Logo"
    >
      <g
        stroke="currentColor"
        stroke-width="2.2"
        stroke-linecap="round"
        stroke-linejoin="round"
      >
        <!-- Ring -->
        <circle cx="15.5" cy="4.5" r="2" fill="none" />

        <!-- Bell B (Top Right) -->
        <circle cx="20" cy="12" r="7" fill="var(--surface)" />
        <line x1="12.5" y1="16.3" x2="27.5" y2="7.7" fill="none" />
        <line x1="20" y1="12" x2="22" y2="15.5" fill="none" />
        <circle cx="22" cy="15.5" r="1.5" fill="currentColor" stroke="none" />

        <!-- Bell A (Bottom Left) -->
        <circle cx="12" cy="20" r="7" fill="var(--surface)" />
        <line x1="4.5" y1="24.3" x2="19.5" y2="15.7" fill="none" />
        <line x1="12" y1="20" x2="14" y2="23.5" fill="none" />
        <circle cx="14" cy="23.5" r="1.5" fill="currentColor" stroke="none" />
      </g>
    </svg>
    <strong v-if="label">SuzuRead</strong>
  </span>
</template>

<style scoped>
.brand-logo {
  display: inline-flex;
  align-items: center;
  justify-content: center;
  color: var(--accent);
}

.brand-logo svg {
  overflow: visible;
}

.brand-logo--labelled {
  gap: 8px;
}

.brand-logo strong {
  color: var(--text);
  font-size: 15px;
  font-weight: 750;
  letter-spacing: 0;
}
</style>

