<template>
  <Teleport to="body">
    <div v-if="open" class="sheet-backdrop" role="dialog" aria-modal="true" :aria-label="title" @click.self="emit('close')">
      <div class="sheet-panel">
        <div class="sheet-handle" aria-hidden="true"></div>
        <div class="sheet-head">
          <h2 class="sheet-title">{{ title }}</h2>
          <button type="button" class="close-btn" aria-label="Закрыть окно" @click="emit('close')">
            <AppIcon name="close" :size="18" />
          </button>
        </div>
        <div class="sheet-body">
          <slot />
        </div>
      </div>
    </div>
  </Teleport>
</template>

<script setup lang="ts">
import { onBeforeUnmount, watch } from 'vue';
import AppIcon from './AppIcon.vue';

const props = defineProps<{
  open: boolean;
  title: string;
}>();

const emit = defineEmits<{
  (e: 'close'): void;
}>();

function onKeyDown(ev: KeyboardEvent) {
  if (ev.key === 'Escape' && props.open) {
    emit('close');
  }
}

watch(
  () => props.open,
  (isOpen) => {
    if (isOpen) {
      window.addEventListener('keydown', onKeyDown);
    } else {
      window.removeEventListener('keydown', onKeyDown);
    }
  },
  { immediate: true }
);

onBeforeUnmount(() => {
  window.removeEventListener('keydown', onKeyDown);
});
</script>

<style scoped>
.sheet-backdrop {
  position: fixed;
  inset: 0;
  z-index: 60;
  background: rgba(8, 11, 16, 0.56);
  display: flex;
  align-items: flex-end;
  justify-content: center;
}

.sheet-panel {
  width: 100%;
  max-height: 92vh;
  background: var(--surface);
  border-top-left-radius: var(--r-xl);
  border-top-right-radius: var(--r-xl);
  border: 1px solid var(--border);
  box-shadow: var(--shadow-sheet);
  display: flex;
  flex-direction: column;
  overflow: hidden;
}

.sheet-handle {
  width: 40px;
  height: 4px;
  border-radius: var(--r-pill);
  background: var(--border-strong);
  margin: 10px auto 4px;
  flex-shrink: 0;
}

.sheet-head {
  padding: 8px 16px 12px 20px;
  border-bottom: 1px solid var(--border);
  display: flex;
  align-items: center;
  justify-content: space-between;
  gap: 12px;
}

.sheet-title {
  font-family: var(--font-display);
  font-size: 18px;
  font-weight: 700;
  letter-spacing: -0.02em;
}

.close-btn {
  width: 44px;
  height: 44px;
  border-radius: var(--r-s);
  background: var(--surface-muted);
  color: var(--ink-2);
  display: grid;
  place-items: center;
  flex-shrink: 0;
}

.sheet-body {
  padding: 18px 20px calc(24px + env(safe-area-inset-bottom, 0px));
  overflow-y: auto;
  display: flex;
  flex-direction: column;
  gap: 14px;
}

@media (min-width: 960px) {
  .sheet-backdrop {
    align-items: center;
    padding: 24px;
  }

  .sheet-panel {
    max-width: 560px;
    border-radius: var(--r-l);
  }

  .sheet-handle {
    display: none;
  }

  .sheet-head {
    padding: 16px 16px 14px 22px;
  }
}
</style>
