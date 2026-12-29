<template>
  <div class="screen view-enter" :class="{ 'is-desktop': state.viewportMode === 'desktop' }">
    <div class="layout-grid">
      <section class="composer-card">
        <div class="comp-head">
          <div>
            <h2 class="sec-title">Новый анонс по базе</h2>
            <p class="sec-sub num">
              Лимит защиты от спама: {{ state.weeklyBroadcastUsed }} из {{ state.weeklyBroadcastLimit }} на этой неделе
            </p>
          </div>
          <StatusBadge tone="jade" shape="dot">{{ targetCount }} получателей</StatusBadge>
        </div>

        <div class="seg-row" role="group" aria-label="Сегмент аудитории">
          <button
            v-for="seg in segments"
            :key="seg.id"
            type="button"
            class="seg-chip"
            :class="{ 'is-on': selectedSegment === seg.id }"
            @click="selectedSegment = seg.id"
          >
            {{ seg.label }}
          </button>
        </div>

        <div class="field">
          <label for="anTitle">Заголовок</label>
          <input id="anTitle" v-model="annTitle" type="text" placeholder="Например: Приглашаю на субботний маркет" />
        </div>

        <div class="field">
          <label for="anBody">Текст сообщения</label>
          <textarea
            id="anBody"
            v-model="annBody"
            rows="4"
            placeholder="Коротко расскажите о новинке, выставке или свободном месте на мастер-класс..."
          ></textarea>
        </div>

        <div class="comp-foot">
          <span class="sec-sub">В каждом сообщении есть отписка в 1 клик.</span>
          <BaseButton
            variant="jade"
            size="sm"
            :disabled="!annBody.trim() || state.weeklyBroadcastUsed >= state.weeklyBroadcastLimit"
            @click="submitBroadcast"
          >
            <AppIcon name="send" :size="15" />
            Отправить анонс
          </BaseButton>
        </div>
      </section>

      <section class="history-col">
        <div class="hist-head">
          <h2 class="sec-title">Отправленные анонсы</h2>
          <span class="sec-sub num">{{ masterAnnouncements.length }} за месяц</span>
        </div>

        <div class="history-list">
          <article v-for="ann in masterAnnouncements" :key="ann.id" class="hist-card">
            <div class="hist-top">
              <h3 class="hist-title">{{ ann.title }}</h3>
              <span class="hist-time">{{ ann.time }}</span>
            </div>
            <p class="hist-body">{{ ann.body }}</p>
            <div class="hist-meta num">
              Доставлено: {{ ann.recipients }} · Каналы: PWA, Telegram, ВК, Email
            </div>
          </article>
        </div>
      </section>
    </div>
  </div>
</template>

<script setup>
import { ref, computed } from 'vue';
import { state, sendAnnouncement } from '../../store/appStore';
import BaseButton from '../../ui/components/BaseButton.vue';
import StatusBadge from '../../ui/components/StatusBadge.vue';
import AppIcon from '../../ui/components/AppIcon.vue';

const annTitle = ref('Вечерний обжиг и свободные места в субботу');
const annBody = ref('Достаю из печи 6 новых кружек и открываю 2 места на гончарный круг. Ваши бонусные баллы действуют прямо в заявке.');
const selectedSegment = ref('all');

const segments = [
  { id: 'all', label: 'Вся база' },
  { id: 'Ярмарка 18 мая', label: 'Ярмарка 18 мая' },
  { id: 'Шапка Instagram', label: 'Instagram' },
  { id: 'Карточка в упаковку', label: 'Упаковка' },
];

const targetCount = computed(() => {
  const subs = state.clients.filter(c => c.subscribed);
  if (selectedSegment.value === 'all') return subs.length;
  return subs.filter(c => c.sourceTag === selectedSegment.value).length;
});

const masterAnnouncements = computed(() =>
  state.announcements.filter(a => a.masterId === 'anna')
);

function submitBroadcast() {
  sendAnnouncement({ title: annTitle.value, body: annBody.value });
  annTitle.value = '';
  annBody.value = '';
}
</script>

<style scoped>
.screen {
  display: flex;
  flex-direction: column;
  gap: 16px;
  min-width: 0;
}

.layout-grid {
  display: grid;
  grid-template-columns: minmax(0, 1fr);
  gap: 18px;
  align-items: start;
  min-width: 0;
}

.screen.is-desktop .layout-grid {
  grid-template-columns: minmax(0, 1.15fr) minmax(0, 0.85fr);
  gap: 20px;
}

.composer-card {
  min-width: 0;
  max-width: 100%;
  background: var(--surface);
  border: 1px solid var(--border);
  border-radius: var(--r-l);
  padding: 16px;
  box-shadow: var(--shadow-card);
  display: flex;
  flex-direction: column;
  gap: 14px;
}

.comp-head {
  display: flex;
  justify-content: space-between;
  align-items: flex-start;
  gap: 10px;
  flex-wrap: wrap;
}

.sec-title {
  font-family: var(--font-display);
  font-size: 17px;
  font-weight: 700;
  letter-spacing: -0.02em;
}

.sec-sub {
  font-size: 12.5px;
  color: var(--ink-3);
  margin-top: 2px;
}

.seg-row {
  display: flex;
  gap: 6px;
  overflow-x: auto;
  scrollbar-width: none;
  padding-bottom: 2px;
}
.seg-row::-webkit-scrollbar { display: none; }

.seg-chip {
  flex-shrink: 0;
  white-space: nowrap;
  min-height: 34px;
  padding: 0 12px;
  border-radius: var(--r-pill);
  background: var(--surface-muted);
  color: var(--ink-2);
  font-size: 12.5px;
  font-weight: 600;
  transition: background-color var(--t-ui) ease, color var(--t-ui) ease;
}

.seg-chip.is-on {
  background: var(--primary);
  color: var(--on-primary);
}

.field { display: flex; flex-direction: column; gap: 5px; }
.field label { font-size: 12.5px; font-weight: 600; color: var(--ink-2); }
.field input,
.field textarea {
  width: 100%;
  padding: 11px 13px;
  border-radius: var(--r-s);
  border: 1px solid var(--border-strong);
  background: var(--bg);
  color: var(--ink);
  font-size: 14px;
}

.comp-foot {
  display: flex;
  align-items: center;
  justify-content: space-between;
  gap: 10px;
  flex-wrap: wrap;
  padding-top: 4px;
}

.history-col { display: flex; flex-direction: column; gap: 12px; min-width: 0; }
.hist-head { display: flex; align-items: baseline; justify-content: space-between; gap: 8px; }
.history-list { display: flex; flex-direction: column; gap: 12px; min-width: 0; }

.hist-card {
  min-width: 0;
  max-width: 100%;
  background: var(--surface);
  border: 1px solid var(--border);
  border-radius: var(--r-l);
  padding: 16px;
  box-shadow: var(--shadow-card);
  display: flex;
  flex-direction: column;
  gap: 8px;
}

.hist-top { display: flex; justify-content: space-between; align-items: flex-start; gap: 10px; }
.hist-title { font-family: var(--font-display); font-size: 15px; font-weight: 600; letter-spacing: -0.015em; }
.hist-time { font-size: 12px; color: var(--ink-3); white-space: nowrap; }
.hist-body { font-size: 13.5px; color: var(--ink-2); line-height: 1.48; }
.hist-meta {
  font-size: 12px;
  color: var(--ink-3);
  padding-top: 8px;
  border-top: 1px solid var(--border);
}
</style>
