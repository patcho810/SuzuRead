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
  border: 1px solid var(--border);
  border-radius: var(--radius-md);
  background: var(--surface);
  box-shadow: var(--shadow-sm);
  margin-bottom: 16px;
  overflow: hidden;
  transition:
    border-color var(--transition-base),
    box-shadow var(--transition-base);
}

.settings-section:hover {
  border-color: var(--border-strong);
}

.section-head {
  display: flex;
  align-items: center;
  justify-content: space-between;
  gap: 20px;
  min-height: 72px;
  padding: 16px 20px;
}

.section-toggle {
  min-width: 0;
  display: flex;
  align-items: center;
  gap: 10px;
  border: 0;
  padding: 0;
  color: var(--text);
  background: transparent;
  text-align: left;
  cursor: pointer;
  transition: color var(--transition-base);
}

.section-toggle:hover {
  color: var(--accent);
}

.section-chevron {
  flex: 0 0 18px;
  color: var(--text-faint);
  transform: rotate(-90deg);
  transition:
    transform var(--transition-base),
    color var(--transition-base);
}

.section-chevron.open {
  color: var(--accent);
  transform: rotate(0deg);
}

h2 {
  margin: 0;
  font-size: 15.5px;
  font-weight: 650;
  color: var(--text);
}

p {
  margin: 4px 0 0 28px;
  color: var(--text-muted);
  font-size: 12.5px;
  line-height: 1.5;
}

.section-content {
  min-width: 0;
  padding: 0 20px 20px 20px;
  border-top: 1px solid var(--border);
  padding-top: 20px;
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
