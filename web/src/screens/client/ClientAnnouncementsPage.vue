<template>
  <AppShell title="Анонсы" mode="client">
    <header class="page-header">
      <h1 class="page-title">Анонсы мастеров</h1>
      <p class="page-sub">
        Короткие новости от мастеров, с которыми вы знакомы. Отписаться от любого мастера можно в один клик.
      </p>
    </header>

    <p v-if="pageError" class="feedback is-error" role="alert">{{ pageError }}</p>
    <p v-if="pageSuccess" class="feedback is-ok" role="status">{{ pageSuccess }}</p>

    <section v-if="auth.initialized && !marketingGranted" class="card info-banner">
      <div class="info-copy">
        <h2 class="info-title">Получение анонсов отключено</h2>
        <p class="info-desc">
          В настройках профиля отключено согласие на анонсы мастеров. Вы можете включить его в любой момент.
        </p>
      </div>
      <RouterLink to="/app/profile" class="banner-link">Открыть настройки</RouterLink>
    </section>

    <div v-if="store.loading && !store.clientLoaded" class="card">Загружаем анонсы...</div>

    <section v-else-if="store.clientAnnouncements.length === 0" class="card empty-card">
      <div class="empty-icon">
        <AppIcon name="bell" :size="24" />
      </div>
      <h2 class="empty-title">Новых анонсов пока нет</h2>
      <p class="empty-desc">
        Здесь отображаются сообщения от ваших мастеров о новых изделиях и открытых записях на мастер-классы.
      </p>
      <RouterLink to="/app/client/masters" class="primary-link">Перейти к «Моим мастерам»</RouterLink>
    </section>

    <section v-else class="feed-list">
      <article
        v-for="item in store.clientAnnouncements"
        :key="item.id"
        class="card feed-card"
      >
        <div class="feed-head">
          <RouterLink :to="`/@${item.master_slug}`" class="master-name-link">
            {{ item.master_name }}
          </RouterLink>
          <span class="feed-date num">{{ formatDate(item.created_at) }}</span>
        </div>

        <h2 class="feed-title">{{ item.title }}</h2>
        <p class="feed-body">{{ item.body }}</p>

        <div class="feed-actions">
          <RouterLink :to="`/@${item.master_slug}`" class="store-link">
            Открыть витрину
            <AppIcon name="arrow-right" :size="15" />
          </RouterLink>
          <button
            type="button"
            class="unsub-btn"
            data-testid="client-unsubscribe-btn"
            @click="handleUnsubscribe(item.master_id, item.master_name)"
          >
            Отписаться от мастера
          </button>
        </div>
      </article>

      <div v-if="store.clientNextCursor" class="load-more-row">
        <BaseButton
          variant="secondary"
          size="md"
          :disabled="store.loading"
          @click="store.loadClientAnnouncements(true)"
        >
          {{ store.loading ? 'Загружаем...' : 'Показать ещё' }}
        </BaseButton>
      </div>
    </section>
  </AppShell>
</template>

<script setup lang="ts">
import { computed, onMounted, onUnmounted, ref } from 'vue';
import { RouterLink } from 'vue-router';
import { ApiClientError } from '../../api/client';
import { useAuthStore } from '../../stores/authStore';
import { useMessagingStore } from '../../stores/messagingStore';
import { useRealtimeStore } from '../../stores/realtimeStore';
import AppIcon from '../../ui/components/AppIcon.vue';
import AppShell from '../../ui/components/AppShell.vue';
import BaseButton from '../../ui/components/BaseButton.vue';

const auth = useAuthStore();
const store = useMessagingStore();
const realtime = useRealtimeStore();

const pageError = ref('');
const pageSuccess = ref('');
let stopListening: (() => void) | null = null;

const marketingGranted = computed(() => {
  const latest = auth.consents.find((c) => c.consent_type === 'marketing_announcements');
  return latest ? latest.granted : false;
});

const dateFormatter = new Intl.DateTimeFormat('ru-RU', {
  dateStyle: 'medium',
  timeStyle: 'short',
});

function formatDate(iso: string): string {
  const d = new Date(iso);
  return Number.isNaN(d.getTime()) ? iso : dateFormatter.format(d);
}

async function handleUnsubscribe(masterId: string, masterName: string) {
  pageError.value = '';
  pageSuccess.value = '';
  try {
    await store.unsubscribeMaster(masterId);
    pageSuccess.value = `Вы отписались от анонсов «${masterName}»`;
  } catch (err) {
    pageError.value =
      err instanceof ApiClientError ? err.message : 'Не удалось выполнить отписку';
  }
}

onMounted(async () => {
  pageError.value = '';
  try {
    if (!auth.initialized) {
      await auth.loadSession();
    }
    if (auth.user) {
      await store.loadClientAnnouncements(false);
      realtime.connect();
      stopListening = realtime.subscribe((ev) => {
        if (ev.type === 'announcement.published') {
          void store.loadClientAnnouncements(false);
        }
      });
    }
  } catch (err) {
    pageError.value =
      err instanceof ApiClientError ? err.message : 'Не удалось загрузить анонсы';
  }
});

onUnmounted(() => {
  stopListening?.();
  stopListening = null;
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
  max-width: 58ch;
}

.card {
  background: var(--surface);
  border: 1px solid var(--border);
  border-radius: var(--r-l);
  padding: 18px;
  box-shadow: var(--shadow-card);
}

.info-banner {
  display: flex;
  flex-direction: column;
  gap: 12px;
  background: var(--surface-muted);
}

@media (min-width: 560px) {
  .info-banner {
    flex-direction: row;
    align-items: center;
    justify-content: space-between;
  }
}

.info-copy {
  display: flex;
  flex-direction: column;
  gap: 4px;
}

.info-title {
  font-family: var(--font-display);
  font-size: 15.5px;
  font-weight: 700;
}

.info-desc {
  font-size: 13.5px;
  color: var(--ink-2);
}

.banner-link {
  display: inline-flex;
  align-items: center;
  justify-content: center;
  min-height: 44px;
  padding: 0 14px;
  border-radius: var(--r-s);
  border: 1px solid var(--border-strong);
  background: var(--surface);
  color: var(--ink);
  font-size: 13.5px;
  font-weight: 600;
  text-decoration: none;
  white-space: nowrap;
}

.empty-card {
  display: flex;
  flex-direction: column;
  align-items: flex-start;
  gap: 12px;
  padding: 28px 24px;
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
  max-width: 52ch;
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

.feed-list {
  display: flex;
  flex-direction: column;
  gap: 14px;
}

.feed-card {
  display: flex;
  flex-direction: column;
  gap: 10px;
}

.feed-head {
  display: flex;
  flex-wrap: wrap;
  align-items: center;
  justify-content: space-between;
  gap: 8px;
}

.master-name-link {
  display: inline-flex;
  align-items: center;
  min-height: 44px;
  font-size: 14px;
  font-weight: 700;
  color: var(--ink);
  text-decoration: none;
}

.master-name-link:hover {
  text-decoration: underline;
  text-underline-offset: 3px;
}

.feed-date {
  font-size: 12.5px;
  color: var(--ink-3);
}

.feed-title {
  font-family: var(--font-display);
  font-size: 17.5px;
  font-weight: 700;
  line-height: 1.3;
  overflow-wrap: anywhere;
}

.feed-body {
  font-size: 14.5px;
  color: var(--ink-2);
  line-height: 1.55;
  white-space: pre-wrap;
  overflow-wrap: anywhere;
}

.feed-actions {
  display: flex;
  flex-direction: column;
  align-items: stretch;
  gap: 8px;
  padding-top: 10px;
  border-top: 1px solid var(--border);
}

@media (min-width: 480px) {
  .feed-actions {
    flex-direction: row;
    align-items: center;
    justify-content: space-between;
  }
  .unsub-btn {
    margin-right: -12px;
  }
}

.store-link {
  display: inline-flex;
  align-items: center;
  justify-content: center;
  gap: 6px;
  min-height: 44px;
  padding: 0 14px;
  border-radius: var(--r-s);
  background: var(--surface-muted);
  color: var(--ink);
  font-size: 13.5px;
  font-weight: 600;
  text-decoration: none;
}

.unsub-btn {
  display: inline-flex;
  align-items: center;
  justify-content: center;
  min-height: 44px;
  padding: 0 12px;
  border-radius: var(--r-s);
  font-size: 13px;
  font-weight: 600;
  color: var(--ink-3);
}

.unsub-btn:hover {
  color: var(--danger);
  background: var(--danger-tint);
}

.load-more-row {
  display: flex;
  justify-content: center;
}

.feedback {
  font-size: 13px;
  padding: 10px 12px;
  border-radius: var(--r-s);
}

.feedback.is-error {
  background: var(--danger-tint);
  color: var(--danger);
}

.feedback.is-ok {
  background: var(--jade-tint);
  color: var(--jade-ink);
  font-weight: 600;
}
</style>
