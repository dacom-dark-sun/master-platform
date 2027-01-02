<template>
  <AppShell title="Мои мастера" mode="client">
    <header class="page-header">
      <h1 class="page-title">Мои мастера</h1>
      <p class="page-sub">
        Здесь отображаются только мастера, к&nbsp;которым вы&nbsp;перешли по&nbsp;прямой ссылке или QR-коду, вместе с&nbsp;вашим локальным бонусным балансом у&nbsp;каждого мастера.
      </p>
    </header>

    <p v-if="pageError" class="feedback is-error" role="alert">{{ pageError }}</p>

    <div v-if="crm.myMastersLoading && !crm.myMastersLoaded" class="card">
      Загружаем список ваших мастеров...
    </div>

    <section v-else-if="crm.myMasters.length === 0" class="card empty-card">
      <div class="empty-icon">
        <AppIcon name="store" :size="24" />
      </div>
      <h2 class="empty-title">У вас пока нет сохранённых мастеров</h2>
      <p class="empty-desc">
        Откройте витрину мастера по&nbsp;его персональной ссылке или отсканируйте QR-код на&nbsp;ярмарке и&nbsp;оформите первую заявку.
      </p>
    </section>

    <section v-else class="masters-grid">
      <article
        v-for="m in crm.myMasters"
        :key="m.client_id"
        class="master-card"
        :data-testid="`my-master-${m.master_slug}`"
      >
        <div class="master-head">
          <div class="master-avatar" aria-hidden="true">
            <img v-if="m.master_avatar_url" :src="m.master_avatar_url" :alt="m.master_display_name" />
            <span v-else>{{ initialsOf(m.master_display_name) }}</span>
          </div>
          <div class="master-copy">
            <h2 class="master-name">{{ m.master_display_name }}</h2>
            <p v-if="m.master_specialty || m.master_city" class="master-spec">
              <span>{{ m.master_specialty }}</span>
              <span v-if="m.master_specialty && m.master_city"> · </span>
              <span>{{ m.master_city }}</span>
            </p>
          </div>
        </div>

        <!-- Сбалансированный тональный блок метрик (без нагромождения) -->
        <div class="master-metrics">
          <div class="metric-cell">
            <span class="metric-lbl">Бонусный баланс</span>
            <span class="metric-val display-num is-jade">{{ m.bonus_balance }}&nbsp;б.</span>
          </div>
          <div class="metric-cell">
            <span class="metric-lbl">Ваши заказы</span>
            <span class="metric-val display-num">{{ m.orders_count }}</span>
          </div>
        </div>

        <div class="master-footer">
          <StatusBadge v-if="m.source_label" tone="neutral" shape="dot">
            {{ m.source_label }}
          </StatusBadge>
          <RouterLink
            :to="`/@${m.master_slug}`"
            class="open-store-btn"
            data-testid="open-storefront-link"
          >
            Открыть витрину
            <AppIcon name="arrow-right" :size="15" />
          </RouterLink>
        </div>
      </article>
    </section>

    <div v-if="crm.myMastersNextCursor" class="load-more-wrap">
      <BaseButton
        variant="secondary"
        size="md"
        :disabled="crm.myMastersLoading"
        @click="crm.loadMyMasters(true)"
      >
        Показать ещё мастеров
      </BaseButton>
    </div>
  </AppShell>
</template>

<script setup lang="ts">
import { onMounted, onUnmounted, ref } from 'vue';
import { RouterLink } from 'vue-router';
import { ApiClientError } from '../../api/client';
import { useAuthStore } from '../../stores/authStore';
import { useCrmStore } from '../../stores/crmStore';
import { useRealtimeStore } from '../../stores/realtimeStore';
import AppIcon from '../../ui/components/AppIcon.vue';
import AppShell from '../../ui/components/AppShell.vue';
import BaseButton from '../../ui/components/BaseButton.vue';
import StatusBadge from '../../ui/components/StatusBadge.vue';

const auth = useAuthStore();
const crm = useCrmStore();
const realtime = useRealtimeStore();
const pageError = ref('');

let unsubscribeSse: (() => void) | null = null;

function initialsOf(name: string): string {
  const parts = name.trim().split(/\s+/).filter(Boolean);
  if (parts.length >= 2) return `${parts[0][0]}${parts[1][0]}`.toUpperCase();
  return name.slice(0, 2).toUpperCase() || 'М';
}

onMounted(async () => {
  pageError.value = '';
  try {
    if (!auth.initialized) await auth.loadSession();
    if (auth.user) {
      await crm.loadMyMasters();
      unsubscribeSse = realtime.subscribe((ev) => {
        if (ev.type === 'bonus.updated' || ev.type.startsWith('order.')) {
          void crm.loadMyMasters();
        }
      });
    }
  } catch (err) {
    pageError.value = err instanceof ApiClientError ? err.message : 'Не удалось загрузить список мастеров';
  }
});

onUnmounted(() => {
  if (unsubscribeSse) {
    unsubscribeSse();
    unsubscribeSse = null;
  }
});
</script>

<style scoped>
.page-header {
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
  max-width: 60ch;
}

.card,
.master-card {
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

.masters-grid {
  display: grid;
  grid-template-columns: 1fr;
  gap: 16px;
}

@media (min-width: 720px) {
  .masters-grid {
    grid-template-columns: repeat(2, 1fr);
  }
}

.master-card {
  display: flex;
  flex-direction: column;
  gap: 14px;
}

.master-head {
  display: flex;
  align-items: center;
  gap: 14px;
}

.master-avatar {
  width: 50px;
  height: 50px;
  border-radius: 15px;
  background: var(--primary);
  color: var(--on-primary);
  font-family: var(--font-display);
  font-size: 16px;
  font-weight: 700;
  overflow: hidden;
  display: grid;
  place-items: center;
  flex-shrink: 0;
}

.master-avatar img {
  width: 100%;
  height: 100%;
  object-fit: cover;
}

.master-copy {
  display: flex;
  flex-direction: column;
  gap: 3px;
  min-width: 0;
}

.master-name {
  font-family: var(--font-display);
  font-size: 17px;
  font-weight: 700;
  line-height: 1.25;
}

.master-spec {
  font-size: 13px;
  color: var(--ink-2);
}

.master-metrics {
  display: grid;
  grid-template-columns: repeat(2, 1fr);
  gap: 12px;
  padding: 12px 14px;
  border-radius: var(--r-m);
  background: var(--surface-muted);
}

.metric-cell {
  display: flex;
  flex-direction: column;
  gap: 2px;
}

.metric-lbl {
  font-size: 12px;
  color: var(--ink-3);
}

.metric-val {
  font-family: var(--font-display);
  font-size: 18px;
  font-weight: 700;
  color: var(--ink);
}

.metric-val.is-jade {
  color: var(--jade-ink);
}

.master-footer {
  display: flex;
  flex-direction: column;
  align-items: stretch;
  gap: 10px;
  margin-top: auto;
  padding-top: 10px;
  border-top: 1px solid var(--border);
}

.open-store-btn {
  display: inline-flex;
  align-items: center;
  justify-content: center;
  gap: 7px;
  min-height: 44px;
  padding: 0 16px;
  border-radius: var(--r-s);
  background: var(--primary);
  color: var(--on-primary);
  font-size: 13.5px;
  font-weight: 600;
  text-decoration: none;
  width: 100%;
}

@media (min-width: 480px) {
  .master-footer {
    flex-direction: row;
    flex-wrap: wrap;
    align-items: center;
    justify-content: space-between;
  }
  .open-store-btn {
    width: auto;
    margin-left: auto;
  }
}

.load-more-wrap {
  display: flex;
  justify-content: center;
}

.feedback.is-error {
  font-size: 13px;
  font-weight: 600;
  padding: 10px 14px;
  border-radius: var(--r-s);
  background: var(--danger-tint);
  color: var(--danger);
}
</style>
