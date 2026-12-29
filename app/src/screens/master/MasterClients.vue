<template>
  <div class="screen view-enter" :class="{ 'is-desktop': state.viewportMode === 'desktop' }">
    <section class="kpi-grid" aria-label="Сводка клиентской базы">
      <div class="kpi-card">
        <div class="kpi-num display-num">{{ state.clients.length }}</div>
        <div class="kpi-lbl">Клиентов</div>
      </div>
      <div class="kpi-card">
        <div class="kpi-num display-num is-jade">{{ qrPercent }} %</div>
        <div class="kpi-lbl">Собрано по QR</div>
      </div>
      <div class="kpi-card">
        <div class="kpi-num display-num">{{ repeatCount }}</div>
        <div class="kpi-lbl">Повторных</div>
      </div>
    </section>

    <div class="crm-toolbar">
      <div class="search-box">
        <AppIcon name="search" :size="17" />
        <input
          v-model="query"
          type="search"
          placeholder="Имя, контакт или метка QR..."
          aria-label="Поиск по клиентской базе"
        />
      </div>
      <BaseButton variant="primary" size="sm" @click="state.addClientSheetOpen = true">
        <AppIcon name="plus" :size="15" />
        Добавить
      </BaseButton>
    </div>

    <div class="crm-list">
      <article v-for="cl in filteredClients" :key="cl.id" class="crm-card">
        <div class="crm-top">
          <div class="crm-title-group">
            <span class="crm-name">{{ cl.name }}</span>
            <StatusBadge v-if="!cl.linkedAccount" tone="neutral" shape="ring">Офлайн</StatusBadge>
          </div>
          <div class="crm-amount display-num">{{ cl.totalSpent.toLocaleString('ru-RU') }} ₽</div>
        </div>

        <div class="crm-meta">
          <span>{{ cl.sourceTag }}</span>
          <span class="sep">·</span>
          <span class="crm-contact">{{ cl.contact }}</span>
        </div>

        <p v-if="cl.note" class="crm-note">{{ cl.note }}</p>

        <div class="crm-foot">
          <span class="crm-orders num">Заказов: {{ cl.ordersCount }}</span>
          <span v-if="state.settings.bonusesEnabled" class="bonus-chip num">
            Бонусы: {{ cl.bonusBalance }} б.
          </span>
        </div>
      </article>
    </div>
  </div>
</template>

<script setup>
import { ref, computed } from 'vue';
import { state } from '../../store/appStore';
import BaseButton from '../../ui/components/BaseButton.vue';
import StatusBadge from '../../ui/components/StatusBadge.vue';
import AppIcon from '../../ui/components/AppIcon.vue';

const query = ref('');

const filteredClients = computed(() => {
  const q = query.value.trim().toLowerCase();
  if (!q) return state.clients;
  return state.clients.filter(
    c =>
      c.name.toLowerCase().includes(q) ||
      c.contact.toLowerCase().includes(q) ||
      c.sourceTag.toLowerCase().includes(q)
  );
});

const qrPercent = computed(() => {
  if (!state.clients.length) return 0;
  const fromQr = state.clients.filter(c => c.linkedAccount).length;
  return Math.round((fromQr / state.clients.length) * 100);
});

const repeatCount = computed(() => state.clients.filter(c => c.ordersCount >= 2).length);
</script>

<style scoped>
.screen { display: flex; flex-direction: column; gap: 14px; }

.kpi-grid {
  display: grid;
  grid-template-columns: repeat(3, 1fr);
  gap: 10px;
}

.kpi-card {
  background: var(--surface);
  border: 1px solid var(--border);
  border-radius: var(--r-m);
  padding: 13px 14px;
  box-shadow: var(--shadow-card);
}

.kpi-num {
  font-size: 22px;
  font-weight: 700;
  line-height: 1.1;
}

.kpi-num.is-jade { color: var(--jade); }

.kpi-lbl {
  font-size: var(--fs-cap);
  color: var(--ink-3);
  margin-top: 4px;
}

.crm-toolbar {
  display: flex;
  align-items: center;
  gap: 8px;
}

.search-box {
  flex: 1;
  min-width: 0;
  display: flex;
  align-items: center;
  gap: 8px;
  background: var(--surface);
  border: 1px solid var(--border-strong);
  border-radius: var(--r-s);
  padding: 0 12px;
  min-height: 40px;
  color: var(--ink-3);
}

.search-box input {
  width: 100%;
  min-width: 0;
  border: none;
  background: none;
  color: var(--ink);
  font-size: 14px;
}

.search-box input:focus { outline: none; }

.crm-list {
  display: grid;
  grid-template-columns: 1fr;
  gap: 12px;
}

.screen.is-desktop .crm-list {
  grid-template-columns: repeat(2, 1fr);
  gap: 16px;
}

.crm-card {
  background: var(--surface);
  border: 1px solid var(--border);
  border-radius: var(--r-l);
  padding: 16px;
  box-shadow: var(--shadow-card);
  display: flex;
  flex-direction: column;
  gap: 8px;
}

.crm-top {
  display: flex;
  align-items: baseline;
  justify-content: space-between;
  gap: 10px;
}

.crm-title-group {
  display: flex;
  align-items: center;
  gap: 7px;
  flex-wrap: wrap;
  min-width: 0;
}

.crm-name {
  font-family: var(--font-display);
  font-weight: 700;
  font-size: 15.5px;
  letter-spacing: -0.02em;
}

.crm-amount {
  font-weight: 700;
  font-size: 16px;
  white-space: nowrap;
  flex-shrink: 0;
}

.crm-meta {
  display: flex;
  align-items: center;
  gap: 6px;
  flex-wrap: wrap;
  font-size: 12.5px;
  color: var(--ink-3);
}

.sep { opacity: 0.6; }
.crm-contact { word-break: break-word; }

.crm-note {
  font-size: 13px;
  color: var(--ink-2);
  line-height: 1.45;
}

.crm-foot {
  margin-top: auto;
  padding-top: 10px;
  border-top: 1px solid var(--border);
  display: flex;
  align-items: center;
  justify-content: space-between;
  gap: 10px;
}

.crm-orders {
  font-size: 12.5px;
  font-weight: 600;
  color: var(--ink-2);
}

.bonus-chip {
  padding: 4px 10px;
  border-radius: var(--r-pill);
  background: var(--jade-tint);
  color: var(--jade-ink);
  font-size: 12px;
  font-weight: 600;
}
</style>
