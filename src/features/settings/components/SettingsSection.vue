<script setup lang="ts">
import { ChevronDown } from "@lucide/vue";

const props = withDefaults(
  defineProps<{
    id: string;
    title: string;
    description: string;
    /** 父页面持有展开状态，区块本身只负责呈现和发出切换事件。 */
    open?: boolean;
  }>(),
  { open: false },
);

const emit = defineEmits<{
  (event: "update:open", value: boolean): void;
}>();

function toggle() {
  emit("update:open", !props.open);
}
</script>

<template>
  <section :id="id" class="settings-section">
    <div class="section-head">
      <div class="section-summary">
        <h2>
          <button
            class="section-toggle"
            type="button"
            :aria-expanded="open"
            :aria-controls="`${id}-content`"
            @click="toggle"
          >
            <ChevronDown class="section-chevron" aria-hidden="true" :class="{ open }" :size="18" />
            <span>{{ title }}</span>
          </button>
        </h2>
        <p>{{ description }}</p>
      </div>
      <slot name="action" />
    </div>
    <!-- v-show 保留子组件挂载状态，折叠时不会丢失表单草稿或事件监听。 -->
    <div v-show="open" :id="`${id}-content`" class="section-content">
      <slot />
    </div>
  </section>
</template>

<style scoped>
.settings-section {
  scroll-margin-top: 22px;
  border-top: 1px solid var(--n-border-color, #d8d8d2);
}

.section-head {
  display: flex;
  align-items: center;
  justify-content: space-between;
  gap: 24px;
  min-height: 76px;
  padding: 18px 2px;
}

.section-toggle {
  min-width: 0;
  display: flex;
  align-items: center;
  gap: 10px;
  border: 0;
  padding: 0;
  color: inherit;
  background: transparent;
  text-align: left;
  cursor: pointer;
}

.section-toggle:hover {
  color: var(--accent);
}

.section-chevron {
  flex: 0 0 18px;
  color: var(--text-faint);
  transform: rotate(-90deg);
  transition:
    transform 160ms ease,
    color 160ms ease;
}

.section-chevron.open {
  color: var(--accent);
  transform: rotate(0deg);
}

h2 {
  margin: 0;
  font-size: 16px;
  font-weight: 650;
  letter-spacing: 0;
}

p {
  margin: 4px 0 0 28px;
  color: var(--n-text-color-3, #777);
  font-size: 13px;
}

.section-content {
  min-width: 0;
}

@media (max-width: 560px) {
  .section-head {
    align-items: flex-start;
    gap: 12px;
  }

  .section-head :deep(.n-button-group) {
    flex-shrink: 0;
  }
}
</style>
