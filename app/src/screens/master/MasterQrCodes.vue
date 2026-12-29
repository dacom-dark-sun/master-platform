<template>
  <div class="screen view-enter" :class="{ 'is-desktop': state.viewportMode === 'desktop' }">
    <div class="top-bar">
      <p class="top-hint">Отдельные QR-коды для выставок, визиток и упаковки. Метка источника закрепляется за клиентом навсегда.</p>
      <BaseButton variant="primary" size="sm" @click="state.addQrSheetOpen = true">
        <AppIcon name="plus" :size="15" />
        Новый QR
      </BaseButton>
    </div>

    <div class="qr-grid">
      <article v-for="qr in state.qrCodes" :key="qr.id" class="qr-card">
        <div class="qr-head">
          <h2 class="qr-title">{{ qr.label }}</h2>
          <StatusBadge v-if="qr.active" tone="jade" shape="dot">На главном экране</StatusBadge>
        </div>

        <button
          type="button"
          class="qr-link-pill"
          :title="`Скопировать masters.ru/@${state.settings.slug}?src=${qr.slug}`"
          @click="copyQrLink(qr)"
        >
          <AppIcon name="copy" :size="13" />
          <span class="qr-link-text">masters.ru/@{{ state.settings.slug }}?src={{ qr.slug }}</span>
        </button>

        <div class="qr-metrics">
          <div class="m-cell">
            <div class="m-val display-num">{{ qr.scans }}</div>
            <div class="m-lbl">Сканов</div>
          </div>
          <div class="m-cell">
            <div class="m-val display-num is-jade">{{ qr.crmClients }}</div>
            <div class="m-lbl">В CRM</div>
          </div>
          <div class="m-cell">
            <div class="m-val display-num">{{ qr.orders }}</div>
            <div class="m-lbl">Заказов</div>
          </div>
          <div class="m-cell">
            <div class="m-val display-num">+{{ qr.welcomeBonus }}</div>
            <div class="m-lbl">Баллов</div>
          </div>
        </div>

        <div class="qr-foot">
          <button
            v-if="!qr.active"
            type="button"
            class="pin-link"
            @click="setActiveQr(qr.id)"
          >
            Закрепить в «Заказах»
          </button>
          <span v-else class="pin-active">Показывается в «Заказах»</span>
          <BaseButton variant="jade" size="sm" @click="state.qrSheetId = qr.id">
            <AppIcon name="qr" :size="15" />
            Открыть QR
          </BaseButton>
        </div>
      </article>
    </div>
  </div>
</template>

<script setup>
import { state, showToast } from '../../store/appStore';
import BaseButton from '../../ui/components/BaseButton.vue';
import StatusBadge from '../../ui/components/StatusBadge.vue';
import AppIcon from '../../ui/components/AppIcon.vue';

function setActiveQr(id) {
  state.qrCodes.forEach(q => {
    q.active = q.id === id;
  });
  const target = state.qrCodes.find(q => q.id === id);
  showToast(`QR «${target?.label}» закреплён в верхней карточке заказов`);
}

function copyQrLink(qr) {
  const url = `https://masters.ru/@${state.settings.slug}?src=${qr.slug}`;
  if (navigator.clipboard) navigator.clipboard.writeText(url).catch(() => {});
  showToast(`Ссылка для «${qr.label}» скопирована`);
}
</script>

<style scoped>
.screen { display: flex; flex-direction: column; gap: 14px; }

.top-bar {
  display: flex;
  align-items: center;
  justify-content: space-between;
  gap: 12px;
  flex-wrap: wrap;
}

.top-hint {
  font-size: 13px;
  color: var(--ink-3);
  line-height: 1.45;
  flex: 1;
  min-width: 200px;
}

.qr-grid {
  display: grid;
  grid-template-columns: 1fr;
  gap: 14px;
}

.screen.is-desktop .qr-grid {
  grid-template-columns: repeat(2, 1fr);
  gap: 18px;
}

.qr-card {
  background: var(--surface);
  border: 1px solid var(--border);
  border-radius: var(--r-l);
  padding: 16px;
  box-shadow: var(--shadow-card);
  display: flex;
  flex-direction: column;
  gap: 12px;
  min-width: 0;
}

.qr-head {
  display: flex;
  justify-content: space-between;
  align-items: center;
  gap: 10px;
  flex-wrap: wrap;
}

.qr-title {
  font-family: var(--font-display);
  font-size: 16.5px;
  font-weight: 700;
  letter-spacing: -0.02em;
}

.qr-link-pill {
  display: inline-flex;
  align-items: center;
  gap: 6px;
  max-width: 100%;
  padding: 6px 10px;
  border-radius: var(--r-s);
  background: var(--surface-muted);
  color: var(--ink-2);
  font-size: 12px;
  text-align: left;
  transition: background-color var(--t-ui) ease;
}

.qr-link-pill svg { flex-shrink: 0; color: var(--ink-3); }

.qr-link-text {
  overflow: hidden;
  text-overflow: ellipsis;
  white-space: nowrap;
}

.qr-metrics {
  display: grid;
  grid-template-columns: repeat(4, 1fr);
  gap: 8px;
  padding: 12px;
  border-radius: var(--r-m);
  background: var(--surface-muted);
}

.m-cell { text-align: center; }
.m-val { font-size: 18px; font-weight: 700; line-height: 1.15; }
.m-val.is-jade { color: var(--jade); }
.m-lbl { font-size: 11.5px; color: var(--ink-3); margin-top: 2px; }

.qr-foot {
  display: flex;
  align-items: center;
  justify-content: space-between;
  gap: 10px;
  padding-top: 10px;
  border-top: 1px solid var(--border);
  margin-top: auto;
}

.pin-link {
  font-size: 12.5px;
  font-weight: 600;
  color: var(--ink-2);
  text-decoration: underline;
  text-underline-offset: 3px;
}

.pin-active {
  font-size: 12px;
  color: var(--ink-3);
}
</style>
