<template>
  <section
    class="qr-pass"
    :class="{ 'is-desktop': state.viewportMode === 'desktop' }"
    aria-label="Активный QR события"
  >
    <div class="qr-left" role="button" tabindex="0" @click="$emit('manage')" @keydown.enter="$emit('manage')">
      <div class="qr-glyph" aria-hidden="true">
        <AppIcon name="qr" :size="22" />
      </div>
      <div class="qr-info">
        <div class="qr-name">{{ qr.label }}</div>
        <div class="qr-meta num">
          {{ qr.scans }} скана · {{ qr.crmClients }} в CRM
        </div>
      </div>
    </div>
    <div class="qr-actions">
      <BaseButton
        v-if="state.viewportMode === 'desktop'"
        variant="ghost"
        size="sm"
        @click="$emit('manage')"
      >
        Все QR
      </BaseButton>
      <BaseButton variant="jade" size="sm" @click="$emit('open', qr.id)">
        Показать
      </BaseButton>
    </div>
  </section>
</template>

<script setup>
import { state } from '../../store/appStore';
import AppIcon from './AppIcon.vue';
import BaseButton from './BaseButton.vue';

defineProps({
  qr: { type: Object, required: true },
});
defineEmits(['open', 'manage']);
</script>

<style scoped>
.qr-pass {
  background: var(--surface);
  border: 1px solid var(--border);
  border-radius: var(--r-l);
  padding: 13px 14px;
  box-shadow: var(--shadow-card);
  display: flex;
  align-items: center;
  justify-content: space-between;
  gap: 10px;
}

.qr-left {
  display: flex;
  align-items: center;
  gap: 11px;
  min-width: 0;
  flex: 1;
  cursor: pointer;
}

.qr-glyph {
  width: 42px;
  height: 42px;
  border-radius: 13px;
  background: var(--jade-tint);
  color: var(--jade-ink);
  display: grid;
  place-items: center;
  flex-shrink: 0;
}

.qr-info {
  min-width: 0;
  flex: 1;
}

.qr-name {
  font-family: var(--font-display);
  font-weight: 700;
  font-size: 15px;
  letter-spacing: -0.02em;
  line-height: 1.2;
  white-space: nowrap;
  overflow: hidden;
  text-overflow: ellipsis;
}

.qr-meta {
  font-size: 12.5px;
  color: var(--ink-3);
  margin-top: 2px;
  white-space: nowrap;
}

.qr-actions {
  display: flex;
  align-items: center;
  gap: 6px;
  flex-shrink: 0;
}
</style>
