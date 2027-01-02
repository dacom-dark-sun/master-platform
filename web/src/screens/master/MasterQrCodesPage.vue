<template>
  <AppShell title="QR-коды" mode="master">
    <header class="page-header">
      <div class="ph-copy">
        <h1 class="page-title">Размеченные QR-коды</h1>
        <p class="page-sub">
          Создавайте отдельные QR-коды для ярмарок, визиток и&nbsp;упаковки. Метка источника закрепляется за&nbsp;клиентом в&nbsp;CRM бессрочно.
        </p>
      </div>
      <div class="ph-actions">
        <BaseButton
          variant="primary"
          size="md"
          data-testid="create-qr-btn"
          @click="openCreateSheet"
        >
          <AppIcon name="plus" :size="16" />
          Новый QR-код
        </BaseButton>
      </div>
    </header>

    <p v-if="pageError" class="feedback is-error" role="alert">{{ pageError }}</p>

    <div v-if="store.loading && !store.loaded" class="card">Загружаем QR-коды...</div>

    <section v-else-if="!showcase.profile" class="card empty-card">
      <h2 class="empty-title">Сначала создайте витрину</h2>
      <p class="empty-desc">
        QR-коды ведут прямо на&nbsp;вашу витрину `/@slug`. Создайте профиль витрины, чтобы выпускать коды для мероприятий.
      </p>
      <RouterLink to="/app/master/showcase" class="primary-link">Создать витрину</RouterLink>
    </section>

    <template v-else>
      <!-- Фирменная обсидиановая карточка активного QR-события (QrPassCard из DESIGN.md) -->
      <section v-if="store.pinnedQr" class="qr-pass-card">
        <div class="pass-top">
          <div class="pass-copy">
            <div class="pass-live">
              <span class="pulse-dot" aria-hidden="true"></span>
              <span>Активный QR-код</span>
            </div>
            <h2 class="pass-title">{{ store.pinnedQr.label }}</h2>
            <p class="pass-slug num">/q/{{ store.pinnedQr.code }}</p>
          </div>

          <button
            type="button"
            class="pass-cta"
            data-testid="open-active-qr-btn"
            @click="previewQr = store.pinnedQr"
          >
            <AppIcon name="qr" :size="18" />
            Показать QR
          </button>
        </div>

        <div class="pass-stats">
          <div class="stat-cell">
            <span class="stat-num display-num">{{ store.pinnedQr.scans_count }}</span>
            <span class="stat-lbl">Переходы</span>
          </div>
          <div class="stat-cell">
            <span class="stat-num display-num">{{ store.pinnedQr.clients_count }}</span>
            <span class="stat-lbl">Клиенты</span>
          </div>
          <div class="stat-cell">
            <span class="stat-num display-num">{{ store.pinnedQr.orders_count }}</span>
            <span class="stat-lbl">Заказы</span>
          </div>
        </div>
      </section>

      <!-- Пустой список QR -->
      <section v-if="store.qrCodes.length === 0" class="card empty-card">
        <div class="empty-icon">
          <AppIcon name="qr" :size="24" />
        </div>
        <h2 class="empty-title">Выпустите первый QR-код</h2>
        <p class="empty-desc">
          Назовите его по&nbsp;событию или месту (например, «Выставка 18&nbsp;мая» или «Карточка в&nbsp;упаковку») и&nbsp;скачайте готовый макет для печати.
        </p>
        <BaseButton variant="primary" size="md" @click="openCreateSheet">
          <AppIcon name="plus" :size="16" />
          Создать QR-код
        </BaseButton>
      </section>

      <!-- Чистая сетка QR-кодов без повторения «PNG/SVG/PDF» на каждой карточке -->
      <section v-else class="qr-grid">
        <article v-for="qr in store.qrCodes" :key="qr.id" class="qr-card">
          <div class="qr-head">
            <div class="qr-title-wrap">
              <h3 class="qr-label">{{ qr.label }}</h3>
              <span class="qr-code-pill num">/q/{{ qr.code }}</span>
            </div>
            <div class="qr-badges">
              <StatusBadge v-if="qr.is_pinned" tone="jade" shape="check">Закреплён</StatusBadge>
              <StatusBadge v-if="qr.welcome_bonus_points > 0" tone="jade" shape="dot">
                +{{ qr.welcome_bonus_points }}&nbsp;б.
              </StatusBadge>
            </div>
          </div>

          <div class="qr-metrics">
            <div class="metric-item">
              <span class="metric-val num">{{ qr.scans_count }}</span>
              <span class="metric-lbl">Переходы</span>
            </div>
            <div class="metric-item">
              <span class="metric-val num">{{ qr.clients_count }}</span>
              <span class="metric-lbl">Клиенты</span>
            </div>
            <div class="metric-item">
              <span class="metric-val num">{{ qr.orders_count }}</span>
              <span class="metric-lbl">Заказы</span>
            </div>
          </div>

          <div class="qr-actions">
            <BaseButton variant="secondary" size="sm" @click="previewQr = qr">
              <AppIcon name="qr" :size="15" />
              Макет и печать
            </BaseButton>
            <div class="qr-right-actions">
              <button
                v-if="!qr.is_pinned"
                type="button"
                class="text-btn"
                @click="handlePin(qr.id)"
              >
                Закрепить
              </button>
              <button
                type="button"
                class="text-btn is-danger"
                @click="handleDelete(qr.id)"
              >
                Удалить
              </button>
            </div>
          </div>
        </article>
      </section>
    </template>

    <!-- Шторка создания нового QR-кода -->
    <BottomSheet :open="createOpen" title="Новый размеченный QR-код" @close="createOpen = false">
      <form class="form-grid" @submit.prevent="handleCreate">
        <label class="field">
          <span class="field-label">Метка источника</span>
          <input
            v-model.trim="form.label"
            data-testid="qr-label-input"
            type="text"
            maxlength="80"
            required
            placeholder="Ярмарка 18 мая, стенд Б-4"
            class="input"
          />
          <span class="field-hint">Отобразится в карточке каждого клиента, перешедшего по этому коду</span>
        </label>

        <div class="two-cols">
          <label class="field">
            <span class="field-label">Короткий код (необязательно)</span>
            <input
              v-model.trim="form.code"
              data-testid="qr-code-input"
              type="text"
              maxlength="48"
              placeholder="fair-may-18"
              class="input"
            />
          </label>

          <label class="field">
            <span class="field-label">Приветственные баллы мастера</span>
            <input
              v-model.number="form.welcome_bonus_points"
              data-testid="qr-bonus-input"
              type="number"
              min="0"
              max="10000"
              class="input num"
            />
          </label>
        </div>

        <label class="check-row">
          <input v-model="form.is_pinned" type="checkbox" class="check-input" />
          <span class="check-text">Закрепить как активный QR-код на главном экране</span>
        </label>

        <p v-if="formError" class="feedback is-error" role="alert">{{ formError }}</p>

        <div class="sheet-actions">
          <BaseButton variant="secondary" size="md" type="button" @click="createOpen = false">
            Отмена
          </BaseButton>
          <BaseButton
            variant="primary"
            size="md"
            type="submit"
            :disabled="saving"
            data-testid="qr-save-btn"
          >
            {{ saving ? 'Создаём...' : 'Создать QR-код' }}
          </BaseButton>
        </div>
      </form>
    </BottomSheet>

    <!-- Шторка показа на ярмарке и скачивания макета (SVG / PNG / PDF) -->
    <BottomSheet
      :open="previewQr !== null"
      :title="previewQr?.label ?? 'QR-код'"
      @close="previewQr = null"
    >
      <template v-if="previewQr">
        <div class="qr-preview-frame">
          <img
            :src="qrDownloadUrl(previewQr.id, 'svg')"
            :alt="`QR-код ${previewQr.label}`"
            class="qr-svg-img"
          />
        </div>

        <div class="url-copy-row">
          <span class="url-text num">{{ previewQr.short_url }}</span>
          <button type="button" class="copy-small-btn" @click="copyUrl(previewQr.short_url)">
            <AppIcon name="copy" :size="15" />
            <span>{{ copied ? 'Скопировано' : 'Копировать' }}</span>
          </button>
        </div>

        <div class="download-row">
          <a
            :href="qrDownloadUrl(previewQr.id, 'svg')"
            :download="`qr-${previewQr.code}.svg`"
            class="dl-btn"
          >
            <AppIcon name="download" :size="15" />
            SVG
          </a>
          <a
            :href="qrDownloadUrl(previewQr.id, 'png')"
            :download="`qr-${previewQr.code}.png`"
            class="dl-btn"
          >
            <AppIcon name="download" :size="15" />
            PNG
          </a>
          <a
            :href="qrDownloadUrl(previewQr.id, 'pdf')"
            :download="`qr-${previewQr.code}.pdf`"
            class="dl-btn is-primary"
          >
            <AppIcon name="download" :size="15" />
            PDF для печати
          </a>
        </div>
      </template>
    </BottomSheet>
  </AppShell>
</template>

<script setup lang="ts">
import { onMounted, reactive, ref } from 'vue';
import { RouterLink } from 'vue-router';
import { ApiClientError, qrDownloadUrl, type QrCodeDto } from '../../api/client';
import { useAuthStore } from '../../stores/authStore';
import { useQrStore } from '../../stores/qrStore';
import { useShowcaseStore } from '../../stores/showcaseStore';
import AppIcon from '../../ui/components/AppIcon.vue';
import AppShell from '../../ui/components/AppShell.vue';
import BaseButton from '../../ui/components/BaseButton.vue';
import BottomSheet from '../../ui/components/BottomSheet.vue';
import StatusBadge from '../../ui/components/StatusBadge.vue';

const auth = useAuthStore();
const showcase = useShowcaseStore();
const store = useQrStore();

const createOpen = ref(false);
const previewQr = ref<QrCodeDto | null>(null);
const saving = ref(false);
const copied = ref(false);
const pageError = ref('');
const formError = ref('');

const form = reactive({
  label: '',
  code: '',
  welcome_bonus_points: 100,
  is_pinned: true,
});

function openCreateSheet() {
  formError.value = '';
  form.label = '';
  form.code = '';
  form.welcome_bonus_points = showcase.profile?.bonus_welcome_points ?? 100;
  form.is_pinned = store.qrCodes.length === 0;
  createOpen.value = true;
}

async function handleCreate() {
  formError.value = '';
  saving.value = true;
  try {
    await store.createQr({
      label: form.label,
      code: form.code || null,
      welcome_bonus_points: Number(form.welcome_bonus_points) || 0,
      is_pinned: form.is_pinned,
    });
    createOpen.value = false;
  } catch (err) {
    formError.value = err instanceof ApiClientError ? err.message : 'Не удалось создать QR-код';
  } finally {
    saving.value = false;
  }
}

async function handlePin(id: string) {
  pageError.value = '';
  try {
    await store.pinQr(id);
  } catch (err) {
    pageError.value = err instanceof ApiClientError ? err.message : 'Не удалось закрепить QR-код';
  }
}

async function handleDelete(id: string) {
  pageError.value = '';
  try {
    await store.removeQr(id);
    if (previewQr.value?.id === id) previewQr.value = null;
  } catch (err) {
    pageError.value = err instanceof ApiClientError ? err.message : 'Не удалось удалить QR-код';
  }
}

async function copyUrl(url: string) {
  try {
    await navigator.clipboard.writeText(url);
    copied.value = true;
    window.setTimeout(() => {
      copied.value = false;
    }, 2000);
  } catch {
    copied.value = false;
  }
}

onMounted(async () => {
  pageError.value = '';
  try {
    if (!auth.initialized) {
      await auth.loadSession();
    }
    if (auth.user) {
      if (!showcase.loaded) {
        await showcase.loadMasterWorkspace();
      }
      if (showcase.profile) {
        await store.loadQrCodes();
      }
    }
  } catch (err) {
    pageError.value = err instanceof ApiClientError ? err.message : 'Не удалось загрузить QR-коды';
  }
});
</script>

<style scoped>
.page-header {
  display: flex;
  flex-direction: column;
  gap: 14px;
}

@media (min-width: 720px) {
  .page-header {
    flex-direction: row;
    align-items: flex-end;
    justify-content: space-between;
  }
}

.ph-copy {
  display: flex;
  flex-direction: column;
  gap: 6px;
}

.page-title {
  font-family: var(--font-display);
  font-size: 24px;
  font-weight: 700;
  letter-spacing: -0.025em;
}

.page-sub {
  font-size: 14px;
  color: var(--ink-2);
  line-height: 1.5;
  max-width: 58ch;
}

.qr-pass-card {
  background: #0b111a;
  color: #f1f5f9;
  border-radius: var(--r-l);
  padding: 20px;
  border: 1px solid rgba(16, 185, 129, 0.24);
  background-image: radial-gradient(500px 240px at 95% 0%, rgba(16, 185, 129, 0.2), transparent 65%);
  display: flex;
  flex-direction: column;
  gap: 18px;
}

.pass-top {
  display: flex;
  flex-direction: column;
  gap: 14px;
}

@media (min-width: 560px) {
  .pass-top {
    flex-direction: row;
    align-items: center;
    justify-content: space-between;
  }
}

.pass-copy {
  display: flex;
  flex-direction: column;
  gap: 4px;
}

.pass-live {
  display: inline-flex;
  align-items: center;
  gap: 8px;
  font-size: 12px;
  font-weight: 600;
  color: #6ee7b7;
}

.pulse-dot {
  width: 8px;
  height: 8px;
  border-radius: 50%;
  background: #10b981;
  box-shadow: 0 0 0 0 rgba(16, 185, 129, 0.55);
  animation: qrPulse 2s ease-out infinite;
}

@keyframes qrPulse {
  0% { box-shadow: 0 0 0 0 rgba(16, 185, 129, 0.55); }
  70% { box-shadow: 0 0 0 7px rgba(16, 185, 129, 0); }
  100% { box-shadow: 0 0 0 0 rgba(16, 185, 129, 0); }
}

@media (prefers-reduced-motion: reduce) {
  .pulse-dot {
    animation: none;
  }
}

.pass-title {
  font-family: var(--font-display);
  font-size: 20px;
  font-weight: 700;
  color: #ffffff;
}

.pass-slug {
  font-size: 13px;
  color: #94a3b8;
  overflow: hidden;
  text-overflow: ellipsis;
  white-space: nowrap;
}

.pass-cta {
  display: inline-flex;
  align-items: center;
  justify-content: center;
  gap: 8px;
  min-height: 44px;
  padding: 0 18px;
  border-radius: var(--r-s);
  background: #10b981;
  color: #04130d;
  font-size: 14px;
  font-weight: 700;
  white-space: nowrap;
  align-self: flex-start;
}

@media (min-width: 560px) {
  .pass-cta {
    align-self: center;
  }
}

.pass-stats {
  display: grid;
  grid-template-columns: repeat(3, 1fr);
  gap: 12px;
  padding-top: 14px;
  border-top: 1px solid rgba(241, 245, 249, 0.12);
}

.stat-cell {
  display: flex;
  flex-direction: column;
  gap: 2px;
}

.stat-num {
  font-size: 22px;
  font-weight: 700;
  color: #ffffff;
}

.stat-lbl {
  font-size: 12px;
  color: #94a3b8;
}

.card,
.qr-card {
  background: var(--surface);
  border: 1px solid var(--border);
  border-radius: var(--r-l);
  padding: 18px;
  box-shadow: var(--shadow-card);
}

.empty-card {
  display: flex;
  flex-direction: column;
  align-items: center;
  justify-content: center;
  text-align: center;
  gap: 12px;
  padding: 40px 24px;
}

.empty-icon {
  width: 48px;
  height: 48px;
  border-radius: var(--r-m);
  background: var(--surface-muted);
  color: var(--ink-2);
  display: grid;
  place-items: center;
}

.empty-title {
  font-family: var(--font-display);
  font-size: 18px;
  font-weight: 700;
}

.empty-desc {
  font-size: 14px;
  color: var(--ink-2);
  max-width: 50ch;
}

.primary-link {
  display: inline-flex;
  align-items: center;
  min-height: 44px;
  padding: 0 16px;
  border-radius: var(--r-s);
  background: var(--primary);
  color: var(--on-primary);
  font-size: 14px;
  font-weight: 600;
  text-decoration: none;
}

.qr-grid {
  display: grid;
  grid-template-columns: 1fr;
  gap: 14px;
}

@media (min-width: 720px) {
  .qr-grid {
    grid-template-columns: repeat(2, 1fr);
  }
}

.qr-card {
  display: flex;
  flex-direction: column;
  gap: 14px;
}

.qr-head {
  display: flex;
  flex-direction: column;
  gap: 8px;
}

@media (min-width: 520px) {
  .qr-head {
    flex-direction: row;
    align-items: flex-start;
    justify-content: space-between;
    gap: 10px;
  }
}

.qr-title-wrap {
  display: flex;
  flex-direction: column;
  gap: 6px;
  min-width: 0;
}

.qr-label {
  font-family: var(--font-display);
  font-size: 16.5px;
  font-weight: 700;
  line-height: 1.28;
}

.qr-code-pill {
  display: inline-block;
  width: fit-content;
  max-width: 100%;
  overflow: hidden;
  text-overflow: ellipsis;
  white-space: nowrap;
  font-size: 12.5px;
  font-weight: 600;
  color: var(--ink-2);
  background: var(--surface-muted);
  padding: 3px 9px;
  border-radius: var(--r-pill);
}

.qr-badges {
  display: flex;
  flex-wrap: wrap;
  justify-content: flex-start;
  gap: 6px;
  flex-shrink: 0;
}

@media (min-width: 520px) {
  .qr-badges {
    justify-content: flex-end;
  }
}

.qr-metrics {
  display: grid;
  grid-template-columns: repeat(3, 1fr);
  gap: 8px;
  padding: 10px 12px;
  border-radius: var(--r-m);
  background: var(--surface-muted);
}

.metric-item {
  display: flex;
  flex-direction: column;
  gap: 2px;
}

.metric-val {
  font-family: var(--font-display);
  font-size: 17px;
  font-weight: 700;
  color: var(--ink);
}

.metric-lbl {
  font-size: 12px;
  color: var(--ink-3);
}

.qr-actions {
  display: flex;
  flex-direction: column;
  align-items: stretch;
  gap: 8px;
  margin-top: auto;
  padding-top: 10px;
  border-top: 1px solid var(--border);
}

.qr-right-actions {
  display: flex;
  align-items: center;
  justify-content: space-between;
  gap: 8px;
}

@media (min-width: 480px) {
  .qr-actions {
    flex-direction: row;
    align-items: center;
    justify-content: space-between;
    gap: 10px;
  }
  .qr-right-actions {
    justify-content: flex-end;
  }
}

.text-btn {
  min-height: 44px;
  padding: 0 10px;
  border-radius: var(--r-s);
  font-size: 13px;
  font-weight: 600;
  color: var(--ink-2);
}

.text-btn.is-danger {
  color: var(--danger);
  margin-left: auto;
}

.form-grid {
  display: flex;
  flex-direction: column;
  gap: 14px;
}

.two-cols {
  display: grid;
  grid-template-columns: 1fr;
  gap: 12px;
}

@media (min-width: 520px) {
  .two-cols {
    grid-template-columns: 1fr 1fr;
  }
}

.field {
  display: flex;
  flex-direction: column;
  gap: 6px;
}

.field-label {
  font-size: 13px;
  font-weight: 600;
  color: var(--ink-2);
}

.field-hint {
  font-size: 12px;
  color: var(--ink-3);
}

.input {
  width: 100%;
  min-height: 44px;
  padding: 0 14px;
  border-radius: var(--r-s);
  border: 1px solid var(--border-strong);
  background: var(--surface-muted);
  color: var(--ink);
  font-size: 14.5px;
}

.check-row {
  display: flex;
  align-items: center;
  gap: 10px;
  min-height: 44px;
  cursor: pointer;
}

.check-input {
  width: 20px;
  height: 20px;
  accent-color: var(--jade);
}

.check-text {
  font-size: 13.5px;
  color: var(--ink-2);
}

.sheet-actions {
  display: flex;
  justify-content: flex-end;
  gap: 10px;
}

.qr-preview-frame {
  background: #ffffff;
  border: 1px solid var(--border);
  border-radius: var(--r-m);
  padding: 20px;
  display: grid;
  place-items: center;
}

.qr-svg-img {
  width: 220px;
  height: 220px;
  display: block;
}

.url-copy-row {
  display: flex;
  align-items: center;
  justify-content: space-between;
  gap: 10px;
  padding: 10px 12px;
  border-radius: var(--r-s);
  background: var(--surface-muted);
}

.url-text {
  font-size: 13px;
  color: var(--ink-2);
  overflow: hidden;
  text-overflow: ellipsis;
  white-space: nowrap;
}

.copy-small-btn {
  display: inline-flex;
  align-items: center;
  gap: 6px;
  min-height: 44px;
  padding: 0 12px;
  border-radius: 8px;
  background: var(--surface);
  border: 1px solid var(--border);
  font-size: 12.5px;
  font-weight: 600;
  color: var(--ink);
  white-space: nowrap;
}

.download-row {
  display: grid;
  grid-template-columns: repeat(2, 1fr);
  gap: 8px;
}

@media (min-width: 480px) {
  .download-row {
    grid-template-columns: 1fr 1fr 1.6fr;
  }
}

.dl-btn {
  display: inline-flex;
  align-items: center;
  justify-content: center;
  gap: 7px;
  min-height: 44px;
  padding: 0 14px;
  border-radius: var(--r-s);
  background: var(--surface-muted);
  border: 1px solid var(--border);
  color: var(--ink);
  font-size: 13.5px;
  font-weight: 600;
  text-decoration: none;
}

.dl-btn.is-primary {
  grid-column: 1 / -1;
  background: var(--primary);
  border-color: var(--primary);
  color: var(--on-primary);
}

@media (min-width: 480px) {
  .dl-btn.is-primary {
    grid-column: auto;
  }
}

.feedback.is-error {
  padding: 10px 12px;
  border-radius: var(--r-s);
  background: var(--danger-tint);
  color: var(--danger);
  font-size: 13px;
}
</style>
