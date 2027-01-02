<template>
  <AppShell title="Анонсы" mode="master">
    <header class="page-header">
      <div class="ph-copy">
        <h1 class="page-title">Анонсы и контент-план</h1>
        <p class="page-sub">
          Ведите ленту и синхронизируйте публикации с&nbsp;соцсетями из&nbsp;одного окна. Временные файлы удаляются сразу после выхода поста.
        </p>
      </div>
      <div class="ph-actions">
        <BaseButton
          v-if="activeTab === 'channels'"
          variant="primary"
          size="md"
          :disabled="!showcase.profile"
          data-testid="open-connect-social-btn"
          @click="openConnectSheet"
        >
          <AppIcon name="plus" :size="16" />
          Подключить соцсеть
        </BaseButton>
        <BaseButton
          v-else
          variant="primary"
          size="md"
          :disabled="!showcase.profile"
          data-testid="create-announcement-btn"
          @click="openCreateSheet"
        >
          <AppIcon name="send" :size="16" />
          Новая публикация
        </BaseButton>
      </div>
    </header>

    <p v-if="pageError" class="feedback is-error" role="alert">{{ pageError }}</p>
    <p v-if="pageSuccess" class="feedback is-ok" role="status">{{ pageSuccess }}</p>

    <div v-if="initialLoading" class="card">Загружаем ленту публикаций и каналы...</div>

    <section v-else-if="!showcase.profile" class="card empty-card">
      <h2 class="empty-title">Сначала создайте витрину</h2>
      <p class="empty-desc">
        Анонсы и публикации в соцсети привязаны к вашей мастерской. Создайте профиль витрины, чтобы начать работу.
      </p>
      <RouterLink to="/app/master/showcase" class="primary-link">Перейти к витрине</RouterLink>
    </section>

    <template v-else>
      <!-- Навигация по 3 режимам: В плане | История | Каналы -->
      <nav class="tabs-bar" aria-label="Разделы анонсов">
        <button
          type="button"
          class="tab-btn"
          :class="{ 'is-active': activeTab === 'plan' }"
          data-testid="tab-social-plan"
          @click="activeTab = 'plan'"
        >
          <AppIcon name="calendar" :size="16" />
          <span>В плане</span>
          <span class="tab-count num">{{ plannedPosts.length }}</span>
        </button>
        <button
          type="button"
          class="tab-btn"
          :class="{ 'is-active': activeTab === 'history' }"
          data-testid="tab-social-history"
          @click="activeTab = 'history'"
        >
          <AppIcon name="check" :size="16" />
          <span>История</span>
          <span class="tab-count num">{{ historyPosts.length + messaging.masterAnnouncements.length }}</span>
        </button>
        <button
          type="button"
          class="tab-btn"
          :class="{ 'is-active': activeTab === 'channels' }"
          data-testid="tab-social-channels"
          @click="activeTab = 'channels'"
        >
          <AppIcon name="sliders" :size="16" />
          <span>Каналы</span>
          <span class="tab-count num">{{ social.accounts.length }}</span>
        </button>
      </nav>

      <!-- ВКЛАДКА 1: В плане и черновики (формат ленты соцсети + 14-дневный календарь) -->
      <template v-if="activeTab === 'plan'">
        <section class="card calendar-card" aria-label="Контент-календарь на 14 дней">
          <div class="cal-head">
            <span class="cal-title">Горизонт планирования · 14 дней</span>
            <button
              v-if="selectedDayKey"
              type="button"
              class="cal-reset"
              @click="selectedDayKey = null"
            >
              Показать все дни
            </button>
          </div>
          <div class="cal-strip">
            <button
              v-for="day in calendarDays"
              :key="day.key"
              type="button"
              class="cal-day"
              :class="{
                'is-today': day.isToday,
                'is-selected': selectedDayKey === day.key,
                'has-posts': day.count > 0,
              }"
              :aria-label="`${day.weekday} ${day.dayNum}, публикаций: ${day.count}`"
              :aria-pressed="selectedDayKey === day.key"
              @click="selectedDayKey = selectedDayKey === day.key ? null : day.key"
            >
              <span class="cal-wd">{{ day.weekday }}</span>
              <span class="cal-num num">{{ day.dayNum }}</span>
              <span class="cal-dot-row">
                <span v-if="day.count > 0" class="cal-dot" />
              </span>
            </button>
          </div>
        </section>

        <section v-if="visiblePlannedPosts.length === 0" class="card empty-card">
          <div class="empty-icon">
            <AppIcon name="send" :size="24" />
          </div>
          <h2 class="empty-title">
            {{ selectedDayKey ? 'На этот день ничего не запланировано' : 'Лента публикаций пока пуста' }}
          </h2>
          <p class="empty-desc">
            Создайте публикацию с фото, видео или карточками — она синхронизируется с выбранными соцсетями и базой клиентов.
          </p>
          <BaseButton variant="primary" size="md" @click="openCreateSheet">
            <AppIcon name="plus" :size="16" />
            Создать публикацию
          </BaseButton>
        </section>

        <section v-else class="social-feed-stream" aria-label="Лента запланированных публикаций">
          <article
            v-for="post in visiblePlannedPosts"
            :key="post.id"
            class="card social-feed-card"
            data-testid="social-post-card"
          >
            <!-- Шапка поста в стиле соцсети: автор + дата + компактные иконки площадок -->
            <header class="sf-head">
              <div class="sf-author-wrap">
                <span class="sf-avatar" aria-hidden="true">{{ workshopInitials }}</span>
                <div class="sf-meta">
                  <div class="sf-author-row">
                    <span class="sf-author">{{ showcase.profile?.display_name }}</span>
                    <StatusBadge
                      v-if="post.status !== 'scheduled'"
                      :tone="postStatusTone(post.status)"
                      :shape="postStatusShape(post.status)"
                    >
                      {{ postStatusLabel(post.status) }}
                    </StatusBadge>
                    <StatusBadge v-if="post.created_by_agent" tone="info" shape="dot">
                      ИИ-агент
                    </StatusBadge>
                  </div>
                  <span class="sf-date num">
                    {{
                      post.scheduled_at
                        ? `Запланировано · ${formatDate(post.scheduled_at)}`
                        : `В очереди · ${formatDate(post.created_at)}`
                    }}
                  </span>
                </div>
              </div>

              <!-- Компактные круглые иконки задействованных соцсетей (как в Postiz) -->
              <div class="sf-channels-bar" role="group" aria-label="Каналы публикации">
                <button
                  v-if="post.publish_to_clients"
                  type="button"
                  class="ch-icon-btn"
                  :class="{
                    'is-active': isChannelExpanded(post.id, 'clients'),
                    'is-ok': Boolean(post.client_announcement_id),
                  }"
                  data-testid="channel-icon-btn"
                  :title="clientsChannelTooltip(post)"
                  :aria-label="clientsChannelTooltip(post)"
                  :aria-expanded="isChannelExpanded(post.id, 'clients')"
                  @click="toggleChannelDetail(post.id, 'clients')"
                >
                  <span class="ch-icon-circle">
                    <AppIcon name="megaphone" :size="16" />
                    <span
                      class="ch-status-dot"
                      :class="post.client_announcement_id ? 'is-jade' : 'is-info'"
                    />
                  </span>
                </button>

                <button
                  v-for="t in post.targets"
                  :key="t.id"
                  type="button"
                  class="ch-icon-btn"
                  :class="{
                    'is-active': isChannelExpanded(post.id, t.id),
                    'is-err': t.status === 'failed',
                  }"
                  data-testid="channel-icon-btn"
                  :title="targetTooltip(t)"
                  :aria-label="targetTooltip(t)"
                  :aria-expanded="isChannelExpanded(post.id, t.id)"
                  @click="toggleChannelDetail(post.id, t.id)"
                >
                  <span class="ch-icon-circle">
                    <AppIcon :name="platformIconName(t.platform)" :size="16" />
                    <span class="ch-status-dot" :class="targetDotClass(t.status)" />
                  </span>
                </button>
              </div>
            </header>

            <!-- Раскрываемая деталь по нажатой иконке соцсети -->
            <div
              v-if="isClientsDetailOpen(post)"
              class="sf-channel-detail"
              data-testid="channel-detail-panel"
            >
              <div class="scd-copy">
                <span class="scd-name">Клиенты мастерской</span>
                <span class="scd-sub">Рассылка по базе с согласием 152-ФЗ</span>
              </div>
              <StatusBadge
                :tone="post.client_announcement_id ? 'jade' : 'info'"
                :shape="post.client_announcement_id ? 'check' : 'dot'"
              >
                {{ post.client_announcement_id ? 'Отправлено' : 'В очереди' }}
              </StatusBadge>
            </div>
            <div
              v-else-if="selectedTargetForPost(post)"
              class="sf-channel-detail"
              data-testid="channel-detail-panel"
            >
              <div class="scd-copy">
                <span class="scd-name">
                  {{ platformLabel(selectedTargetForPost(post)!.platform) }}
                  · {{ kindLabel(selectedTargetForPost(post)!.post_kind) }}
                </span>
                <span class="scd-sub">
                  {{ selectedTargetForPost(post)!.account_display_name }}
                </span>
                <span
                  v-if="selectedTargetForPost(post)!.error_message"
                  class="scd-err"
                >
                  {{ selectedTargetForPost(post)!.error_message }}
                </span>
              </div>
              <div class="scd-right">
                <a
                  v-if="
                    selectedTargetForPost(post)!.external_url &&
                    selectedTargetForPost(post)!.external_url!.startsWith('https://')
                  "
                  :href="selectedTargetForPost(post)!.external_url!"
                  target="_blank"
                  rel="noopener noreferrer"
                  class="tp-link"
                >
                  Открыть
                  <AppIcon name="external" :size="13" />
                </a>
                <StatusBadge
                  :tone="targetStatusTone(selectedTargetForPost(post)!.status)"
                  :shape="targetStatusShape(selectedTargetForPost(post)!.status)"
                >
                  {{ targetStatusLabel(selectedTargetForPost(post)!.status) }}
                </StatusBadge>
              </div>
            </div>

            <!-- Развёрнутое медиа-превью как в настоящей соцсети (фото / видео / карусель) -->
            <div
              v-if="activeMediaForPost(post).length > 0"
              class="sf-media-stage"
              data-testid="social-post-media-stage"
            >
              <template v-if="currentSlideForPost(post)">
                <video
                  v-if="currentSlideForPost(post)!.media_kind === 'video'"
                  :src="currentSlideForPost(post)!.public_url"
                  controls
                  playsinline
                  preload="metadata"
                  class="sf-media-video"
                />
                <img
                  v-else
                  :src="currentSlideForPost(post)!.public_url"
                  :alt="post.title"
                  class="sf-media-img"
                />
              </template>

              <template v-if="activeMediaForPost(post).length > 1">
                <button
                  type="button"
                  class="carousel-nav is-prev"
                  aria-label="Предыдущий слайд"
                  @click="stepPostSlide(post.id, -1, activeMediaForPost(post).length)"
                >
                  <AppIcon name="chevron-left" :size="18" />
                </button>
                <button
                  type="button"
                  class="carousel-nav is-next"
                  aria-label="Следующий слайд"
                  @click="stepPostSlide(post.id, 1, activeMediaForPost(post).length)"
                >
                  <AppIcon name="chevron-right" :size="18" />
                </button>
                <span class="carousel-counter num">
                  {{ postSlideIndex(post.id) + 1 }} / {{ activeMediaForPost(post).length }}
                </span>
              </template>
            </div>

            <!-- Текст публикации -->
            <div class="sf-content">
              <h2 class="sf-title">{{ post.title }}</h2>
              <p v-if="post.body" class="sf-text">{{ post.body }}</p>
            </div>

            <!-- Действия -->
            <footer class="sf-foot">
              <BaseButton
                v-if="post.status === 'draft'"
                variant="jade"
                size="sm"
                :disabled="busyPostId === post.id"
                data-testid="approve-draft-btn"
                @click="handleApproveDraft(post)"
              >
                <AppIcon name="check" :size="14" />
                Утвердить и запустить
              </BaseButton>
              <BaseButton
                v-if="post.status === 'failed' || post.status === 'partial_failed'"
                variant="secondary"
                size="sm"
                :disabled="busyPostId === post.id"
                @click="handleRetryPost(post)"
              >
                <AppIcon name="repeat" :size="14" />
                Повторить
              </BaseButton>
              <BaseButton
                variant="secondary"
                size="sm"
                :disabled="busyPostId === post.id"
                @click="handleDuplicatePost(post)"
              >
                <AppIcon name="copy" :size="14" />
                Дублировать
              </BaseButton>
              <BaseButton
                v-if="post.status === 'draft' || post.status === 'scheduled'"
                variant="secondary"
                size="sm"
                :disabled="busyPostId === post.id"
                @click="handleCancelPost(post)"
              >
                Отменить
              </BaseButton>
            </footer>
          </article>

          <div v-if="social.nextCursor" class="load-more-row">
            <BaseButton
              variant="secondary"
              size="sm"
              :disabled="social.loading"
              @click="social.loadPosts(true)"
            >
              {{ social.loading ? 'Загружаем...' : 'Показать ещё' }}
            </BaseButton>
          </div>
        </section>
      </template>

      <!-- ВКЛАДКА 2: История вышедших публикаций (компактный архив синхронизации без хранения медиа) -->
      <template v-else-if="activeTab === 'history'">
        <section
          v-if="historyPosts.length === 0 && messaging.masterAnnouncements.length === 0"
          class="card empty-card"
        >
          <div class="empty-icon">
            <AppIcon name="check" :size="24" />
          </div>
          <h2 class="empty-title">История публикаций пока пуста</h2>
          <p class="empty-desc">
            Вышедшие посты переходят в этот архив: временные файлы удаляются, а ссылки на публикации в соцсетях остаются под рукой.
          </p>
        </section>

        <section v-else class="social-feed-stream" aria-label="История публикаций">
          <article
            v-for="post in historyPosts"
            :key="post.id"
            class="card history-card"
          >
            <header class="sf-head">
              <div class="sf-meta">
                <div class="sf-author-row">
                  <h2 class="sf-title">{{ post.title }}</h2>
                  <StatusBadge :tone="postStatusTone(post.status)" :shape="postStatusShape(post.status)">
                    {{ postStatusLabel(post.status) }}
                  </StatusBadge>
                </div>
                <span class="sf-date num">{{ formatDate(post.published_at || post.created_at) }}</span>
              </div>
              <div class="sf-channels-bar">
                <button
                  v-if="post.publish_to_clients"
                  type="button"
                  class="ch-icon-btn"
                  :class="{ 'is-active': isChannelExpanded(post.id, 'clients') }"
                  :title="clientsChannelTooltip(post)"
                  :aria-label="clientsChannelTooltip(post)"
                  :aria-expanded="isChannelExpanded(post.id, 'clients')"
                  @click="toggleChannelDetail(post.id, 'clients')"
                >
                  <span class="ch-icon-circle">
                    <AppIcon name="megaphone" :size="16" />
                    <span
                      class="ch-status-dot"
                      :class="post.client_announcement_id ? 'is-jade' : 'is-neutral'"
                    />
                  </span>
                </button>
                <button
                  v-for="t in post.targets"
                  :key="t.id"
                  type="button"
                  class="ch-icon-btn"
                  :class="{ 'is-active': isChannelExpanded(post.id, t.id) }"
                  :title="targetTooltip(t)"
                  :aria-label="targetTooltip(t)"
                  :aria-expanded="isChannelExpanded(post.id, t.id)"
                  @click="toggleChannelDetail(post.id, t.id)"
                >
                  <span class="ch-icon-circle">
                    <AppIcon :name="platformIconName(t.platform)" :size="16" />
                    <span class="ch-status-dot" :class="targetDotClass(t.status)" />
                  </span>
                </button>
              </div>
            </header>

            <div v-if="isClientsDetailOpen(post)" class="sf-channel-detail">
              <span class="scd-name">
                {{
                  post.client_announcement_id
                    ? 'Клиенты мастерской · доставлено'
                    : 'Клиенты мастерской · не отправлялось'
                }}
              </span>
            </div>
            <div v-else-if="selectedTargetForPost(post)" class="sf-channel-detail">
              <div class="scd-copy">
                <span class="scd-name">
                  {{ platformLabel(selectedTargetForPost(post)!.platform) }}
                  · {{ selectedTargetForPost(post)!.account_display_name }}
                </span>
              </div>
              <a
                v-if="
                  selectedTargetForPost(post)!.external_url &&
                  selectedTargetForPost(post)!.external_url!.startsWith('https://')
                "
                :href="selectedTargetForPost(post)!.external_url!"
                target="_blank"
                rel="noopener noreferrer"
                class="tp-link"
              >
                Открыть
                <AppIcon name="external" :size="13" />
              </a>
            </div>

            <p v-if="post.body" class="sf-text is-clamped">{{ post.body }}</p>

            <footer class="sf-foot is-spaced">
              <span class="history-note">
                {{
                  post.status === 'cancelled'
                    ? 'Публикация отменена'
                    : post.media.length > 0
                      ? 'Временные медиа удалены после публикации'
                      : 'Текстовая публикация'
                }}
              </span>
              <BaseButton
                variant="secondary"
                size="sm"
                :disabled="busyPostId === post.id"
                @click="handleDuplicatePost(post)"
              >
                <AppIcon name="copy" :size="14" />
                Повторить как черновик
              </BaseButton>
            </footer>
          </article>

          <article
            v-for="ann in messaging.masterAnnouncements"
            :key="ann.id"
            class="card history-card"
          >
            <header class="sf-head">
              <div class="sf-meta">
                <h3 class="sf-title">{{ ann.title }}</h3>
                <span class="sf-date num">{{ formatDate(ann.created_at) }}</span>
              </div>
              <StatusBadge
                :tone="ann.target_qr_label ? 'jade' : 'neutral'"
                :shape="ann.target_qr_label ? 'dot' : 'ring'"
              >
                {{ ann.target_qr_label ?? 'Клиенты мастерской' }}
              </StatusBadge>
            </header>
            <p class="sf-text is-clamped">{{ ann.body }}</p>
            <div class="ann-metrics">
              <span class="metric-inline">
                Получатели: <strong class="num">{{ ann.recipients_count }}</strong>
              </span>
              <span class="metric-inline">
                Доставлено: <strong class="num is-jade">{{ ann.delivered_count }}</strong>
              </span>
            </div>
          </article>
        </section>
      </template>

      <!-- ВКЛАДКА 3: Каналы соцсетей -->
      <template v-else>
        <section class="card buffer-banner">
          <div class="bb-copy">
            <span class="bb-title">Временное хранилище файлов</span>
            <p class="bb-desc">
              {{
                social.externalS3Configured
                  ? 'Облачное хранилище активно: файлы хранятся до выхода поста (максимум 14 дней) и удаляются сразу после публикации во всех каналах.'
                  : 'Файлы хранятся до выхода поста (максимум 14 дней) и удаляются сразу после публикации. Для Instagram требуется облачное хранилище.'
              }}
            </p>
          </div>
          <StatusBadge
            :tone="social.externalS3Configured ? 'jade' : 'warn'"
            :shape="social.externalS3Configured ? 'check' : 'dot'"
          >
            {{ social.externalS3Configured ? 'Облачное активно' : 'Встроенное' }}
          </StatusBadge>
        </section>

        <section v-if="social.accounts.length === 0" class="card empty-card">
          <div class="empty-icon">
            <AppIcon name="link" :size="24" />
          </div>
          <h2 class="empty-title">Соцсети пока не подключены</h2>
          <p class="empty-desc">
            Подключите Telegram-канал, сообщество ВКонтакте, Instagram или Telegram Stories, чтобы публиковать новости в одном месте.
          </p>
          <BaseButton variant="primary" size="md" @click="openConnectSheet">
            <AppIcon name="plus" :size="16" />
            Подключить первый канал
          </BaseButton>
        </section>

        <section v-else class="channels-grid">
          <article
            v-for="acc in social.accounts"
            :key="acc.id"
            class="card channel-card"
            data-testid="social-account-card"
          >
            <div class="ch-head">
              <div class="ch-info-row">
                <span class="ch-card-avatar">
                  <AppIcon :name="platformIconName(acc.platform)" :size="18" />
                </span>
                <div class="ch-info">
                  <span class="ch-platform">{{ platformLabel(acc.platform) }}</span>
                  <h2 class="ch-name">{{ acc.display_name }}</h2>
                  <span class="ch-ext num">{{ acc.external_id }}</span>
                </div>
              </div>
              <StatusBadge tone="jade" shape="check">Подключён</StatusBadge>
            </div>
            <div class="ch-foot">
              <span class="ch-meta">
                <template v-if="acc.platform === 'vk_group'">
                  {{ acc.has_secondary_token ? 'Посты, фото и видео' : 'Посты и фото' }}
                </template>
                <template v-else-if="acc.platform === 'instagram'">
                  Посты, Истории и Reels
                </template>
                <template v-else-if="acc.platform === 'telegram_stories'">
                  Личные истории
                </template>
                <template v-else>
                  Посты, фото, альбомы и видео
                </template>
              </span>
              <BaseButton
                variant="secondary"
                size="sm"
                @click="handleRemoveAccount(acc.id)"
              >
                Отключить
              </BaseButton>
            </div>
          </article>
        </section>
      </template>
    </template>

    <!-- ШТОРКА 1: Редактор публикации в стиле Postiz -->
    <BottomSheet :open="createOpen" title="Новая публикация" @close="closeCreateSheet">
      <form class="form-grid" @submit.prevent="handlePublish">
        <!-- 1. Горизонтальная панель иконок каналов (как в Postiz) -->
        <div class="composer-channels">
          <span class="field-label">Куда опубликовать</span>
          <div class="channel-picker-bar" role="group" aria-label="Выбор каналов">
            <button
              type="button"
              class="ch-toggle-chip"
              :class="{ 'is-selected': form.publishToClients }"
              :aria-pressed="form.publishToClients"
              @click="form.publishToClients = !form.publishToClients"
            >
              <AppIcon name="megaphone" :size="16" />
              <span>Клиенты</span>
            </button>

            <button
              v-for="acc in social.accounts"
              :key="acc.id"
              type="button"
              class="ch-toggle-chip"
              :class="{ 'is-selected': selectedAccountIds.includes(acc.id) }"
              :aria-pressed="selectedAccountIds.includes(acc.id)"
              @click="toggleSelectedAccount(acc.id)"
            >
              <AppIcon :name="platformIconName(acc.platform)" :size="16" />
              <span>{{ acc.display_name }}</span>
            </button>
          </div>

          <!-- Быстрый выбор формата для Instagram (Пост / История / Reels) -->
          <div
            v-for="acc in selectedInstagramAccounts"
            :key="acc.id"
            class="ig-format-bar"
          >
            <span class="ig-format-lbl">{{ acc.display_name }}:</span>
            <div class="pill-group" role="group" aria-label="Формат Instagram">
              <button
                v-for="opt in IG_KINDS"
                :key="opt.value"
                type="button"
                class="mini-pill"
                :class="{ 'is-active': (igKindsByAccount[acc.id] || 'post') === opt.value }"
                :data-testid="`ig-kind-${opt.value}`"
                @click="igKindsByAccount[acc.id] = opt.value"
              >
                {{ opt.label }}
              </button>
            </div>
          </div>

          <!-- Сегмент по QR для клиентской рассылки -->
          <label v-if="form.publishToClients && qrStore.qrCodes.length > 0" class="field">
            <span class="field-label">Аудитория клиентов</span>
            <span class="select-wrap">
              <select v-model="form.targetQrId" class="input select-input">
                <option value="">Все клиенты мастерской</option>
                <option v-for="qr in qrStore.qrCodes" :key="qr.id" :value="qr.id">
                  Только с QR «{{ qr.label }}»
                </option>
              </select>
              <AppIcon name="chevron-right" :size="15" class="select-chevron" aria-hidden="true" />
            </span>
          </label>
        </div>

        <!-- 2. Текст поста -->
        <label class="field">
          <span class="field-label">Заголовок</span>
          <input
            v-model.trim="form.title"
            data-testid="announcement-title-input"
            type="text"
            :minlength="form.publishToClients ? 3 : 2"
            :maxlength="form.publishToClients ? 120 : 140"
            required
            placeholder="Свежий обжиг: кружки и чайники"
            class="input"
          />
        </label>

        <label class="field">
          <div class="field-label-row">
            <span class="field-label">Текст публикации</span>
            <span class="char-counter num" :class="{ 'is-over': charLimitExceeded }">
              {{ form.body.length }} / {{ effectiveCharLimit }}
            </span>
          </div>
          <textarea
            v-model.trim="form.body"
            data-testid="announcement-body-input"
            rows="4"
            maxlength="4096"
            placeholder="В субботу с 12:00 достаём из печи новую серию кружек в нефритовой глазури."
            class="input textarea"
          />
        </label>

        <!-- 3. Медиа (фото / видео для Историй и Reels / автокарточки) + живой предпросмотр -->
        <div class="media-box">
          <div class="media-box-head">
            <span class="field-label">Фото, видео или карточки</span>
            <span class="media-hint">Фото до 10 МБ, видео до 50 МБ (подходит для Историй и Reels).</span>
          </div>

          <div class="media-tools">
            <label class="upload-pill">
              <AppIcon name="image" :size="15" />
              <span>{{ uploadingMedia ? 'Загружаем...' : 'Фото или видео' }}</span>
              <input
                type="file"
                accept="image/jpeg,image/png,image/webp,video/mp4,video/quicktime"
                class="sr-only"
                :disabled="uploadingMedia || attachedMedia.length >= 10"
                @change="handleFileSelect"
              />
            </label>

            <button
              type="button"
              class="card-gen-btn"
              data-testid="generate-story-card-btn"
              :disabled="generatingCard || (!form.title && !form.body)"
              @click="handleGenerateStoryCards"
            >
              <AppIcon name="sparkles" :size="15" />
              <span>{{ generatingCard ? 'Рисуем...' : 'Карточки из текста' }}</span>
            </button>
          </div>

          <div class="card-gen-opts">
            <div class="pill-group" role="group" aria-label="Тема карточки">
              <button
                v-for="t in CARD_THEMES"
                :key="t.value"
                type="button"
                class="mini-pill"
                :class="{ 'is-active': cardTheme === t.value }"
                @click="cardTheme = t.value"
              >
                {{ t.label }}
              </button>
            </div>
            <div class="pill-group" role="group" aria-label="Формат карточки">
              <button
                type="button"
                class="mini-pill"
                :class="{ 'is-active': cardFormat === 'story' }"
                @click="cardFormat = 'story'"
              >
                История 9:16
              </button>
              <button
                type="button"
                class="mini-pill"
                :class="{ 'is-active': cardFormat === 'post' }"
                @click="cardFormat = 'post'"
              >
                Пост 4:5
              </button>
            </div>
          </div>

          <!-- Живой развёрнутый предпросмотр прикреплённого медиа -->
          <div v-if="attachedMedia.length > 0" class="composer-preview-grid">
            <div v-for="(m, idx) in attachedMedia" :key="m.id" class="composer-preview-item">
              <video
                v-if="m.media_kind === 'video'"
                :src="m.previewUrl || m.public_url"
                controls
                playsinline
                muted
                class="cp-media"
              />
              <img
                v-else
                :src="m.previewUrl || m.public_url"
                :alt="`Слайд ${idx + 1}`"
                class="cp-media"
              />
              <div class="cp-overlay">
                <span class="cp-badge num">
                  {{ m.media_kind === 'video' ? 'Видео' : `Слайд ${idx + 1}` }} · {{ formatBytes(m.size_bytes) }}
                </span>
                <button
                  type="button"
                  class="remove-btn"
                  aria-label="Удалить файл"
                  @click="removeAttachedMedia(m.id)"
                >
                  <AppIcon name="close" :size="15" />
                </button>
              </div>
            </div>
          </div>
        </div>

        <!-- 4. Когда опубликовать -->
        <div class="schedule-box">
          <span class="field-label">Когда опубликовать</span>
          <div class="pill-group" role="group" aria-label="Время публикации">
            <button
              type="button"
              class="mini-pill"
              :class="{ 'is-active': form.publishMode === 'now' }"
              @click="form.publishMode = 'now'"
            >
              Сейчас
            </button>
            <button
              type="button"
              class="mini-pill"
              :class="{ 'is-active': form.publishMode === 'schedule' }"
              @click="form.publishMode = 'schedule'"
            >
              По плану (до 14 дней)
            </button>
            <button
              type="button"
              class="mini-pill"
              :class="{ 'is-active': form.publishMode === 'draft' }"
              @click="form.publishMode = 'draft'"
            >
              Черновик
            </button>
          </div>
          <label v-if="form.publishMode === 'schedule'" class="field">
            <span class="field-label">Дата и время</span>
            <input
              v-model="form.scheduledLocal"
              type="datetime-local"
              :min="minScheduleLocal"
              :max="maxScheduleLocal"
              required
              class="input num"
            />
          </label>
        </div>

        <p v-if="formError" class="feedback is-error" role="alert">{{ formError }}</p>

        <div class="sheet-actions">
          <BaseButton variant="secondary" size="md" type="button" @click="closeCreateSheet">
            Отмена
          </BaseButton>
          <BaseButton
            variant="primary"
            size="md"
            type="submit"
            :disabled="submitting || charLimitExceeded"
            data-testid="announcement-submit-btn"
          >
            {{
              submitting
                ? 'Сохраняем...'
                : form.publishMode === 'draft'
                  ? 'Сохранить черновик'
                  : form.publishMode === 'schedule'
                    ? 'Запланировать'
                    : 'Опубликовать'
            }}
          </BaseButton>
        </div>
      </form>
    </BottomSheet>

    <!-- ШТОРКА 2: Подключение соцсети -->
    <BottomSheet :open="connectOpen" title="Подключить канал соцсети" @close="connectOpen = false">
      <form class="form-grid" @submit.prevent="handleConnectAccount">
        <label class="field">
          <span class="field-label">Площадка</span>
          <span class="select-wrap">
            <select
              v-model="connectForm.platform"
              data-testid="connect-platform-select"
              class="input select-input"
            >
              <option value="telegram_channel">Telegram-канал (посты, фото, видео)</option>
              <option value="vk_group">ВКонтакте — сообщество (посты, фото, видео)</option>
              <option value="instagram">Instagram (посты, Истории, Reels)</option>
              <option value="telegram_stories">Telegram Stories (через Telegram Business)</option>
            </select>
            <AppIcon name="chevron-right" :size="15" class="select-chevron" aria-hidden="true" />
          </span>
        </label>

        <!-- Пошаговая инструкция для выбранной площадки -->
        <details
          :key="connectForm.platform"
          class="setup-guide"
          open
          data-testid="connect-setup-guide"
        >
          <summary class="sg-summary">
            <span class="sg-summary-left">
              <AppIcon :name="platformIconName(connectForm.platform)" :size="16" />
              <span>{{ activePlatformGuide.title }}</span>
            </span>
            <AppIcon name="chevron-right" :size="16" class="sg-chevron" />
          </summary>

          <div class="sg-body">
            <p v-if="activePlatformGuide.note" class="sg-note">
              {{ activePlatformGuide.note }}
            </p>
            <ol class="sg-steps">
              <li v-for="(step, idx) in activePlatformGuide.steps" :key="idx" class="sg-step">
                <span class="sg-num num" aria-hidden="true">{{ idx + 1 }}</span>
                <div class="sg-step-copy">
                  <p class="sg-step-text">{{ step.text }}</p>
                  <a
                    v-if="step.link"
                    :href="step.link.href"
                    target="_blank"
                    rel="noopener noreferrer"
                    class="sg-link"
                  >
                    <span>{{ step.link.label }}</span>
                    <AppIcon name="external" :size="13" />
                  </a>
                  <code v-if="step.code" class="sg-code num">
                    <template v-for="(seg, sIdx) in splitCodeSegments(step.code)" :key="sIdx">{{ seg }}<wbr /></template>
                  </code>
                </div>
              </li>
            </ol>
          </div>
        </details>

        <div v-if="connectForm.platform === 'instagram'" class="oauth-box">
          <BaseButton
            variant="secondary"
            size="sm"
            type="button"
            :disabled="connectingAccount"
            @click="handleInstagramOAuthStart"
          >
            <AppIcon name="instagram" :size="15" />
            Войти через Instagram
          </BaseButton>
          <span class="field-hint">
            Быстрая авторизация выдаст 60-дневный ключ автоматически, если оператор настроил приложение Meta. Либо заполните ID и ключ вручную ниже.
          </span>
        </div>

        <label class="field">
          <span class="field-label">Название канала</span>
          <input
            v-model.trim="connectForm.displayName"
            data-testid="connect-display-name-input"
            type="text"
            minlength="2"
            maxlength="120"
            required
            placeholder="Керамика Анны"
            class="input"
          />
          <span class="field-hint">Произвольное название для вашей ленты и календаря.</span>
        </label>

        <label class="field">
          <span class="field-label">{{ connectExternalIdLabel }}</span>
          <input
            v-model.trim="connectForm.externalId"
            data-testid="connect-external-id-input"
            type="text"
            required
            :placeholder="connectExternalIdPlaceholder"
            class="input num"
          />
          <span class="field-hint">{{ activePlatformGuide.externalIdHint }}</span>
        </label>

        <label
          v-if="connectForm.platform !== 'telegram_channel' && connectForm.platform !== 'telegram_stories'"
          class="field"
        >
          <span class="field-label">
            {{
              connectForm.platform === 'vk_group'
                ? 'Ключ доступа сообщества (vk1.a...)'
                : 'Ключ доступа Instagram Business'
            }}
          </span>
          <input
            v-model.trim="connectForm.accessToken"
            data-testid="connect-access-token-input"
            type="password"
            required
            autocomplete="off"
            placeholder="Хранится в зашифрованном виде"
            class="input num"
          />
          <span class="field-hint">{{ activePlatformGuide.tokenHint }}</span>
        </label>

        <label v-else class="field">
          <span class="field-label">Токен бота от @BotFather</span>
          <input
            v-model.trim="connectForm.accessToken"
            type="password"
            autocomplete="off"
            placeholder="123456789:AAH... (или пусто, если настроен бот платформы)"
            class="input num"
          />
          <span class="field-hint">{{ activePlatformGuide.tokenHint }}</span>
        </label>

        <label v-if="connectForm.platform === 'vk_group'" class="field">
          <span class="field-label">Ключ VK ID для видео и Клипов (необязательно)</span>
          <input
            v-model.trim="connectForm.secondaryToken"
            type="password"
            autocomplete="off"
            placeholder="Для постов и фото достаточно ключа сообщества"
            class="input num"
          />
          <span class="field-hint">{{ activePlatformGuide.secondaryHint }}</span>
        </label>

        <p v-if="connectError" class="feedback is-error" role="alert">{{ connectError }}</p>

        <div class="sheet-actions">
          <BaseButton variant="secondary" size="md" type="button" @click="connectOpen = false">
            Отмена
          </BaseButton>
          <BaseButton
            variant="primary"
            size="md"
            type="submit"
            :disabled="connectingAccount"
            data-testid="connect-social-submit-btn"
          >
            {{ connectingAccount ? 'Подключаем...' : 'Сохранить канал' }}
          </BaseButton>
        </div>
      </form>
    </BottomSheet>
  </AppShell>
</template>

<script setup lang="ts">
import { computed, onBeforeUnmount, onMounted, reactive, ref } from 'vue';
import { RouterLink, useRoute } from 'vue-router';
import { ApiClientError, startInstagramSocialOAuth } from '../../api/client';
import type {
  SocialMediaAssetDto,
  SocialPlatformType,
  SocialPostDto,
  SocialPostKindType,
  SocialPostTargetDto,
  SocialPostTargetRequest,
} from '../../api/socialTypes';
import { useAuthStore } from '../../stores/authStore';
import { useMessagingStore } from '../../stores/messagingStore';
import { useQrStore } from '../../stores/qrStore';
import { useShowcaseStore } from '../../stores/showcaseStore';
import { useSocialStore } from '../../stores/socialStore';
import AppIcon from '../../ui/components/AppIcon.vue';
import AppShell from '../../ui/components/AppShell.vue';
import BaseButton from '../../ui/components/BaseButton.vue';
import BottomSheet from '../../ui/components/BottomSheet.vue';
import StatusBadge from '../../ui/components/StatusBadge.vue';
import {
  renderTextCardSlides,
  type CardFormat,
  type CardTheme,
} from '../../utils/storyCardCanvas';

const route = useRoute();
const auth = useAuthStore();
const showcase = useShowcaseStore();
const qrStore = useQrStore();
const messaging = useMessagingStore();
const social = useSocialStore();

const activeTab = ref<'plan' | 'history' | 'channels'>('plan');
const selectedDayKey = ref<string | null>(null);
const initialLoading = ref(false);
const createOpen = ref(false);
const connectOpen = ref(false);
const submitting = ref(false);
const connectingAccount = ref(false);
const uploadingMedia = ref(false);
const generatingCard = ref(false);
const busyPostId = ref<string | null>(null);
const pageError = ref('');
const pageSuccess = ref('');
const formError = ref('');
const connectError = ref('');
const submitKey = ref('');

// Состояние раскрытой иконки соцсети и индекса слайда карусели для каждого поста
const expandedChannelByPost = reactive<Record<string, string | null>>({});
const slideIndexByPost = reactive<Record<string, number>>({});

const cardTheme = ref<CardTheme>('light');
const cardFormat = ref<CardFormat>('post');
const attachedMedia = ref<(SocialMediaAssetDto & { previewUrl?: string })[]>([]);
const selectedAccountIds = ref<string[]>([]);
const igKindsByAccount = reactive<Record<string, SocialPostKindType>>({});

const CARD_THEMES: { value: CardTheme; label: string }[] = [
  { value: 'light', label: 'Светлая' },
  { value: 'dark', label: 'Тёмная' },
  { value: 'jade', label: 'Нефрит' },
];

const IG_KINDS: { value: SocialPostKindType; label: string }[] = [
  { value: 'post', label: 'Пост' },
  { value: 'story', label: 'История' },
  { value: 'reel', label: 'Reels' },
];

const form = reactive({
  title: '',
  body: '',
  publishToClients: true,
  targetQrId: '',
  publishMode: 'now' as 'now' | 'schedule' | 'draft',
  scheduledLocal: '',
});

const connectForm = reactive({
  platform: 'telegram_channel' as SocialPlatformType,
  displayName: '',
  externalId: '',
  accessToken: '',
  secondaryToken: '',
});

const dateFormatter = new Intl.DateTimeFormat('ru-RU', {
  day: 'numeric',
  month: 'short',
  hour: '2-digit',
  minute: '2-digit',
});

const weekdayFormatter = new Intl.DateTimeFormat('ru-RU', { weekday: 'short' });

function toDayKey(d: Date): string {
  return `${d.getFullYear()}-${String(d.getMonth() + 1).padStart(2, '0')}-${String(d.getDate()).padStart(2, '0')}`;
}

function toLocalDatetimeInput(d: Date): string {
  const pad = (n: number) => String(n).padStart(2, '0');
  return `${d.getFullYear()}-${pad(d.getMonth() + 1)}-${pad(d.getDate())}T${pad(d.getHours())}:${pad(d.getMinutes())}`;
}

const minScheduleLocal = computed(() => toLocalDatetimeInput(new Date()));
const maxScheduleLocal = computed(() =>
  toLocalDatetimeInput(new Date(Date.now() + 14 * 24 * 3600 * 1000))
);

const workshopInitials = computed(() => {
  const raw = showcase.profile?.display_name || auth.user?.display_name || 'М';
  const parts = raw.trim().split(/\s+/).filter(Boolean);
  if (parts.length >= 2) {
    return `${parts[0][0]}${parts[1][0]}`.toUpperCase();
  }
  return raw.trim().slice(0, 2).toUpperCase();
});

const plannedPosts = computed(() =>
  social.posts.filter((p) => p.status !== 'published' && p.status !== 'cancelled')
);

const historyPosts = computed(() =>
  social.posts.filter((p) => p.status === 'published' || p.status === 'cancelled')
);

const calendarDays = computed(() => {
  const counts = new Map<string, number>();
  for (const p of plannedPosts.value) {
    const raw = p.scheduled_at || p.created_at;
    const key = toDayKey(new Date(raw));
    counts.set(key, (counts.get(key) || 0) + 1);
  }
  const today = new Date();
  const out = [];
  for (let i = 0; i < 14; i++) {
    const d = new Date(today.getFullYear(), today.getMonth(), today.getDate() + i);
    const key = toDayKey(d);
    out.push({
      key,
      weekday: weekdayFormatter.format(d).slice(0, 2),
      dayNum: d.getDate(),
      isToday: i === 0,
      count: counts.get(key) || 0,
    });
  }
  return out;
});

const visiblePlannedPosts = computed(() => {
  if (!selectedDayKey.value) return plannedPosts.value;
  return plannedPosts.value.filter(
    (p) => toDayKey(new Date(p.scheduled_at || p.created_at)) === selectedDayKey.value
  );
});

const selectedInstagramAccounts = computed(() =>
  social.accounts.filter(
    (a) => a.platform === 'instagram' && selectedAccountIds.value.includes(a.id)
  )
);

const effectiveCharLimit = computed(() => {
  let limit = form.publishToClients ? 2000 : 4096;
  const hasMedia = attachedMedia.value.length > 0;
  for (const acc of social.accounts) {
    if (!selectedAccountIds.value.includes(acc.id)) continue;
    if (acc.platform === 'telegram_channel') limit = Math.min(limit, hasMedia ? 1024 : 4096);
    if (acc.platform === 'telegram_stories') limit = Math.min(limit, 200);
    if (acc.platform === 'vk_group') limit = Math.min(limit, 2048);
    if (acc.platform === 'instagram') limit = Math.min(limit, 2200);
  }
  return limit;
});

const charLimitExceeded = computed(() => form.body.length > effectiveCharLimit.value);

const connectExternalIdLabel = computed(() => {
  switch (connectForm.platform) {
    case 'telegram_channel':
      return 'Адрес канала (@username или -100...)';
    case 'telegram_stories':
      return 'Business Connection ID';
    case 'vk_group':
      return 'Числовой ID сообщества (без минуса)';
    case 'instagram':
      return 'ID бизнес-аккаунта Instagram';
  }
});

const connectExternalIdPlaceholder = computed(() => {
  switch (connectForm.platform) {
    case 'telegram_channel':
      return '@anna_ceramics';
    case 'telegram_stories':
      return 'bc_019...';
    case 'vk_group':
      return '240268391';
    case 'instagram':
      return '17841400123456789';
  }
});

interface PlatformGuideStep {
  text: string;
  code?: string;
  link?: { label: string; href: string };
}

interface PlatformGuide {
  title: string;
  note?: string;
  steps: PlatformGuideStep[];
  externalIdHint: string;
  tokenHint: string;
  secondaryHint?: string;
}

const PLATFORM_GUIDES: Record<SocialPlatformType, PlatformGuide> = {
  telegram_channel: {
    title: 'Пошаговая инструкция: Telegram-канал',
    steps: [
      {
        text: 'Создайте бота в Telegram: откройте бота для разработчиков, отправьте команду /newbot, придумайте имя и скопируйте токен.',
        link: { label: 'Открыть @BotFather', href: 'https://t.me/BotFather' },
      },
      {
        text: 'Откройте ваш Telegram-канал → «Управление каналом» → «Администраторы» → «Добавить администратора». Найдите созданного бота и включите право «Публикация сообщений».',
      },
      {
        text: 'Узнайте адрес канала: для публичного канала укажите @имя_канала. Для закрытого канала перешлите любой пост в @username_to_id_bot и скопируйте ID вида -100...',
      },
      {
        text: 'Вставьте адрес канала и токен бота в поля ниже и нажмите «Сохранить канал».',
      },
    ],
    externalIdHint: 'Для открытого канала — @имя_канала, для закрытого — числовой ID вида -1001234567890.',
    tokenHint: 'Токен от @BotFather вида 123456789:AAH... Хранится на сервере в зашифрованном виде.',
  },
  telegram_stories: {
    title: 'Пошаговая инструкция: Telegram Stories',
    note: 'Требуется подписка Telegram Premium на аккаунте, в котором выходят личные истории.',
    steps: [
      {
        text: 'Создайте бота в @BotFather командой /newbot. Затем отправьте /mybots → выберите бота → Bot Settings → Business Mode → Turn on.',
        link: { label: 'Открыть @BotFather', href: 'https://t.me/BotFather' },
      },
      {
        text: 'В приложении Telegram откройте «Настройки» → «Telegram для бизнеса» → «Чат-боты», выберите своего бота и включите право «Управление историями» (Manage Stories).',
      },
      {
        text: 'Сразу после привязки бота откройте в браузере адрес ниже (подставьте свой токен вместо <ТОКЕН>) и скопируйте значение поля business_connection.id. Не пересылайте эту ссылку и не открывайте её на чужом устройстве:',
        code: 'https://api.telegram.org/bot<ТОКЕН>/getUpdates',
      },
      {
        text: 'Вставьте скопированный Business Connection ID и токен бота ниже. Для выхода истории прикрепите фото, видео или карточку.',
      },
    ],
    externalIdHint: 'Идентификатор связки из ответа getUpdates (поле result[].business_connection.id).',
    tokenHint: 'Токен того же бота от @BotFather с включённым режимом Business Mode.',
  },
  vk_group: {
    title: 'Пошаговая инструкция: сообщество ВКонтакте',
    steps: [
      {
        text: 'Откройте ваше сообщество, перейдите в «Управление» → «Настройки» → «Работа с API» → «Создать ключ».',
        link: { label: 'Мои сообщества ВК', href: 'https://vk.com/groups?tab=admin' },
      },
      {
        text: 'Отметьте галочками права: «Управление сообществом», «Стена», «Фотографии» и «Сообщения сообщества». Подтвердите создание и скопируйте ключ.',
      },
      {
        text: 'Узнайте числовой ID сообщества: откройте «Управление» → «Настройки» → «Адрес сообщества» или возьмите цифры из ссылки vk.com/club123456789 (без минуса).',
      },
      {
        text: 'Вставьте ID и ключ сообщества ниже. Ключ не имеет срока годности и работает для постов и фото.',
      },
    ],
    externalIdHint: 'Только цифры без минуса (например, 240268391).',
    tokenHint: 'Бессрочный ключ сообщества вида vk1.a... из раздела «Работа с API». Хранится в зашифрованном виде.',
    secondaryHint: 'Понадобится только для загрузки видеофайлов и Клипов через VK ID. Для текста и фото оставьте поле пустым.',
  },
  instagram: {
    title: 'Пошаговая инструкция: Instagram',
    note: 'Нужен профессиональный аккаунт Instagram (Бизнес или Автор), привязанный к странице Facebook.',
    steps: [
      {
        text: 'В приложении Instagram откройте «Настройки» → «Тип аккаунта» → переключите на «Профессиональный» и свяжите его со страницей Facebook в «Центре аккаунтов Meta».',
      },
      {
        text: 'Нажмите «Войти через Instagram» ниже для автоматического входа, либо получите токен вручную в Meta Graph API Explorer.',
        link: { label: 'Открыть Graph API Explorer', href: 'https://developers.facebook.com/tools/explorer/' },
      },
      {
        text: 'При ручном подключении выдайте приложению Meta права instagram_basic, instagram_content_publish и pages_show_list, затем обменяйте токен на 60-дневный.',
      },
      {
        text: 'Узнайте числовой ID бизнес-аккаунта (вид 178414...) запросом ниже и вставьте его вместе с токеном:',
        code: 'GET /me/accounts?fields=instagram_business_account',
      },
    ],
    externalIdHint: 'Числовой ID бизнес-аккаунта Instagram (обычно начинается с 178414...).',
    tokenHint: 'Долгоживущий (60-дневный) ключ Meta Graph API с правом instagram_content_publish. Сервер обновляет его автоматически.',
  },
};

const activePlatformGuide = computed(() => PLATFORM_GUIDES[connectForm.platform]);

function splitCodeSegments(code: string): string[] {
  return code.split(/(?<=[/?])/);
}

function formatDate(iso: string): string {
  const d = new Date(iso);
  return Number.isNaN(d.getTime()) ? iso : dateFormatter.format(d);
}

function formatBytes(n: number): string {
  if (n >= 1024 * 1024) return `${(n / (1024 * 1024)).toFixed(1)} МБ`;
  return `${Math.max(1, Math.round(n / 1024))} КБ`;
}

function platformIconName(p: string): string {
  switch (p) {
    case 'telegram_channel':
    case 'telegram_stories':
      return 'telegram';
    case 'vk_group':
      return 'vk';
    case 'instagram':
      return 'instagram';
    default:
      return 'send';
  }
}

function platformLabel(p: string): string {
  switch (p) {
    case 'telegram_channel':
      return 'Telegram-канал';
    case 'telegram_stories':
      return 'Telegram Stories';
    case 'vk_group':
      return 'ВКонтакте';
    case 'instagram':
      return 'Instagram';
    default:
      return p;
  }
}

function kindLabel(k: string): string {
  switch (k) {
    case 'story':
      return 'История';
    case 'reel':
      return 'Reels';
    default:
      return 'Пост';
  }
}

function postStatusLabel(s: string): string {
  switch (s) {
    case 'draft':
      return 'Черновик';
    case 'scheduled':
      return 'Запланировано';
    case 'publishing':
      return 'Публикуется';
    case 'published':
      return 'Опубликовано';
    case 'partial_failed':
      return 'Частично';
    case 'failed':
      return 'Ошибка';
    case 'cancelled':
      return 'Отменено';
    default:
      return s;
  }
}

function postStatusTone(s: string): 'jade' | 'info' | 'warn' | 'danger' | 'neutral' {
  switch (s) {
    case 'published':
      return 'jade';
    case 'scheduled':
    case 'publishing':
      return 'info';
    case 'partial_failed':
      return 'warn';
    case 'failed':
      return 'danger';
    default:
      return 'neutral';
  }
}

function postStatusShape(s: string): 'check' | 'dot' | 'ring' {
  if (s === 'published') return 'check';
  if (s === 'draft' || s === 'cancelled') return 'ring';
  return 'dot';
}

function targetStatusLabel(s: string): string {
  switch (s) {
    case 'draft':
      return 'Черновик';
    case 'scheduled':
      return 'В плане';
    case 'publishing':
      return 'Отправка';
    case 'awaiting_container':
      return 'Обработка видео';
    case 'published':
      return 'Опубликовано';
    case 'failed':
      return 'Ошибка';
    case 'cancelled':
      return 'Отменено';
    default:
      return s;
  }
}

function targetStatusTone(s: string): 'jade' | 'info' | 'warn' | 'danger' | 'neutral' {
  switch (s) {
    case 'published':
      return 'jade';
    case 'scheduled':
    case 'publishing':
    case 'awaiting_container':
      return 'info';
    case 'failed':
      return 'danger';
    default:
      return 'neutral';
  }
}

function targetStatusShape(s: string): 'check' | 'dot' | 'ring' {
  if (s === 'published') return 'check';
  if (s === 'draft' || s === 'cancelled') return 'ring';
  return 'dot';
}

function targetDotClass(s: string): string {
  if (s === 'published') return 'is-jade';
  if (s === 'failed') return 'is-danger';
  if (s === 'draft' || s === 'cancelled') return 'is-neutral';
  return 'is-info';
}

function clientsChannelTooltip(post: SocialPostDto): string {
  return post.client_announcement_id
    ? 'Клиенты мастерской — отправлено'
    : 'Клиенты мастерской — в очереди';
}

function targetTooltip(t: SocialPostTargetDto): string {
  return `${platformLabel(t.platform)} · ${kindLabel(t.post_kind)} (${t.account_display_name}) — ${targetStatusLabel(t.status)}`;
}

function isChannelExpanded(postId: string, key: string): boolean {
  return expandedChannelByPost[postId] === key;
}

function toggleChannelDetail(postId: string, key: string) {
  expandedChannelByPost[postId] = expandedChannelByPost[postId] === key ? null : key;
}

function isClientsDetailOpen(post: SocialPostDto): boolean {
  return expandedChannelByPost[post.id] === 'clients' && post.publish_to_clients;
}

function selectedTargetForPost(post: SocialPostDto): SocialPostTargetDto | null {
  const key = expandedChannelByPost[post.id];
  if (!key || key === 'clients') return null;
  return post.targets.find((t) => t.id === key) ?? null;
}

function activeMediaForPost(post: SocialPostDto): SocialMediaAssetDto[] {
  return post.media.filter((m) => !m.deleted_at);
}

function postSlideIndex(postId: string): number {
  return slideIndexByPost[postId] || 0;
}

function currentSlideForPost(post: SocialPostDto): SocialMediaAssetDto | null {
  const list = activeMediaForPost(post);
  if (list.length === 0) return null;
  const idx = Math.min(postSlideIndex(post.id), list.length - 1);
  return list[idx] || null;
}

function stepPostSlide(postId: string, delta: number, total: number) {
  if (total <= 1) return;
  const cur = postSlideIndex(postId);
  slideIndexByPost[postId] = (cur + delta + total) % total;
}

function toggleSelectedAccount(id: string) {
  if (selectedAccountIds.value.includes(id)) {
    selectedAccountIds.value = selectedAccountIds.value.filter((x) => x !== id);
  } else {
    selectedAccountIds.value = [...selectedAccountIds.value, id];
    const acc = social.accounts.find((a) => a.id === id);
    if (acc?.platform === 'instagram' && !igKindsByAccount[id]) {
      igKindsByAccount[id] = 'post';
    }
  }
}

function generateIdempotencyKey(): string {
  if (typeof crypto !== 'undefined' && typeof crypto.randomUUID === 'function') {
    return `pub-${crypto.randomUUID()}`;
  }
  return `pub-${Date.now()}-${Math.random().toString(36).slice(2, 10)}`;
}

function clearAttachedMedia() {
  for (const m of attachedMedia.value) {
    if (m.previewUrl) URL.revokeObjectURL(m.previewUrl);
  }
  attachedMedia.value = [];
}

function closeCreateSheet() {
  createOpen.value = false;
  clearAttachedMedia();
}

function openCreateSheet() {
  formError.value = '';
  form.title = '';
  form.body = '';
  form.publishToClients = true;
  form.targetQrId = '';
  form.publishMode = 'now';
  form.scheduledLocal = toLocalDatetimeInput(new Date(Date.now() + 2 * 3600 * 1000));
  clearAttachedMedia();
  selectedAccountIds.value = social.accounts.map((a) => a.id);
  for (const acc of social.accounts) {
    if (acc.platform === 'instagram' && !igKindsByAccount[acc.id]) {
      igKindsByAccount[acc.id] = 'post';
    }
  }
  submitKey.value = generateIdempotencyKey();
  createOpen.value = true;
}

function openConnectSheet() {
  connectError.value = '';
  connectForm.platform = 'telegram_channel';
  connectForm.displayName = '';
  connectForm.externalId = '';
  connectForm.accessToken = '';
  connectForm.secondaryToken = '';
  connectOpen.value = true;
}

async function handleFileSelect(ev: Event) {
  const input = ev.target as HTMLInputElement;
  const file = input.files?.[0];
  input.value = '';
  if (!file) return;
  formError.value = '';
  uploadingMedia.value = true;
  try {
    const asset = await social.uploadMediaFile(file, file.type || 'image/jpeg');
    attachedMedia.value.push({
      ...asset,
      previewUrl:
        file.type.startsWith('image/') || file.type.startsWith('video/')
          ? URL.createObjectURL(file)
          : undefined,
    });
  } catch (err) {
    formError.value = err instanceof ApiClientError ? err.message : 'Не удалось загрузить файл';
  } finally {
    uploadingMedia.value = false;
  }
}

async function handleGenerateStoryCards() {
  formError.value = '';
  generatingCard.value = true;
  try {
    const slides = await renderTextCardSlides({
      title: form.title,
      body: form.body,
      headerLabel: showcase.profile?.display_name || 'Платформа мастеров',
      footerSlug: showcase.profile?.slug,
      theme: cardTheme.value,
      alternateThemes: true,
      format: cardFormat.value,
    });
    for (const s of slides) {
      const asset = await social.uploadMediaFile(s.blob, 'image/jpeg', {
        width: s.width,
        height: s.height,
      });
      attachedMedia.value.push({
        ...asset,
        previewUrl: URL.createObjectURL(s.blob),
      });
    }
  } catch (err) {
    formError.value =
      err instanceof ApiClientError ? err.message : 'Не удалось сгенерировать карточку';
  } finally {
    generatingCard.value = false;
  }
}

function removeAttachedMedia(id: string) {
  const item = attachedMedia.value.find((m) => m.id === id);
  if (item?.previewUrl) URL.revokeObjectURL(item.previewUrl);
  attachedMedia.value = attachedMedia.value.filter((m) => m.id !== id);
}

async function handlePublish() {
  formError.value = '';
  pageSuccess.value = '';
  submitting.value = true;
  try {
    const targets: SocialPostTargetRequest[] = [];
    for (const accId of selectedAccountIds.value) {
      const acc = social.accounts.find((a) => a.id === accId);
      if (!acc) continue;
      let kind: SocialPostKindType = 'post';
      if (acc.platform === 'telegram_stories') kind = 'story';
      if (acc.platform === 'instagram') kind = igKindsByAccount[acc.id] || 'post';
      targets.push({
        social_account_id: acc.id,
        post_kind: kind,
        story_link_url:
          acc.platform === 'telegram_stories' && showcase.profile
            ? `${window.location.origin}/@${showcase.profile.slug}`
            : null,
      });
    }

    if (
      targets.length === 0 &&
      form.publishToClients &&
      form.publishMode === 'now' &&
      attachedMedia.value.length === 0
    ) {
      await messaging.publishAnnouncement(
        {
          title: form.title,
          body: form.body,
          target_qr_id: form.targetQrId || null,
          idempotency_key: submitKey.value,
        },
        submitKey.value
      );
      closeCreateSheet();
      activeTab.value = 'history';
      pageSuccess.value = 'Анонс поставлен в очередь доставки клиентам';
      return;
    }

    const scheduledIso =
      form.publishMode === 'schedule' && form.scheduledLocal
        ? new Date(form.scheduledLocal).toISOString()
        : null;

    await social.createPost(
      {
        title: form.title,
        body: form.body,
        save_as_draft: form.publishMode === 'draft',
        scheduled_at: scheduledIso,
        publish_to_clients: form.publishToClients,
        client_target_qr_id: form.targetQrId || null,
        media_ids: attachedMedia.value.map((m) => m.id),
        targets,
        idempotency_key: submitKey.value,
      },
      submitKey.value
    );
    closeCreateSheet();
    activeTab.value = 'plan';
    pageSuccess.value =
      form.publishMode === 'draft'
        ? 'Черновик сохранён'
        : form.publishMode === 'schedule'
          ? 'Публикация добавлена в контент-план'
          : 'Публикация отправлена в очередь доставки';
  } catch (err) {
    formError.value =
      err instanceof ApiClientError ? err.message : 'Не удалось сохранить публикацию';
  } finally {
    submitting.value = false;
  }
}

async function handleInstagramOAuthStart() {
  connectError.value = '';
  try {
    const res = await startInstagramSocialOAuth();
    if (res.configured && res.auth_url) {
      window.location.assign(res.auth_url);
      return;
    }
    connectError.value =
      'Авторизация через Instagram ещё не включена в настройках сервера. Введите ID и ключ вручную ниже.';
  } catch (err) {
    connectError.value =
      err instanceof ApiClientError ? err.message : 'Не удалось запустить авторизацию Instagram';
  }
}

async function handleConnectAccount() {
  connectError.value = '';
  pageSuccess.value = '';
  connectingAccount.value = true;
  try {
    await social.connectAccount({
      platform: connectForm.platform,
      display_name: connectForm.displayName,
      external_id: connectForm.externalId,
      access_token: connectForm.accessToken,
      secondary_token: connectForm.secondaryToken || null,
    });
    connectOpen.value = false;
    pageSuccess.value = 'Канал соцсети подключён';
  } catch (err) {
    connectError.value =
      err instanceof ApiClientError ? err.message : 'Не удалось подключить канал';
  } finally {
    connectingAccount.value = false;
  }
}

async function handleRemoveAccount(id: string) {
  pageError.value = '';
  pageSuccess.value = '';
  try {
    await social.removeAccount(id);
    pageSuccess.value = 'Канал отключён, ключи удалены';
  } catch (err) {
    pageError.value =
      err instanceof ApiClientError ? err.message : 'Не удалось отключить канал';
  }
}

async function handleApproveDraft(post: SocialPostDto) {
  busyPostId.value = post.id;
  pageError.value = '';
  try {
    await social.updatePost(post.id, { approve_and_schedule: true });
    pageSuccess.value = 'Черновик утверждён и отправлен в очередь';
  } catch (err) {
    pageError.value =
      err instanceof ApiClientError ? err.message : 'Не удалось утвердить черновик';
  } finally {
    busyPostId.value = null;
  }
}

async function handleDuplicatePost(post: SocialPostDto) {
  busyPostId.value = post.id;
  pageError.value = '';
  try {
    await social.duplicatePost(post.id, true);
    activeTab.value = 'plan';
    pageSuccess.value = 'Создан черновик-копия публикации';
  } catch (err) {
    pageError.value =
      err instanceof ApiClientError ? err.message : 'Не удалось дублировать публикацию';
  } finally {
    busyPostId.value = null;
  }
}

async function handleCancelPost(post: SocialPostDto) {
  busyPostId.value = post.id;
  pageError.value = '';
  try {
    await social.cancelPost(post.id);
    pageSuccess.value = 'Публикация отменена, временные файлы поставлены на очистку';
  } catch (err) {
    pageError.value = err instanceof ApiClientError ? err.message : 'Не удалось отменить пост';
  } finally {
    busyPostId.value = null;
  }
}

async function handleRetryPost(post: SocialPostDto) {
  busyPostId.value = post.id;
  pageError.value = '';
  try {
    await social.retryPost(post.id);
    pageSuccess.value = 'Неудачные каналы отправлены на повтор';
  } catch (err) {
    pageError.value = err instanceof ApiClientError ? err.message : 'Не удалось повторить отправку';
  } finally {
    busyPostId.value = null;
  }
}

onBeforeUnmount(() => {
  clearAttachedMedia();
});

onMounted(async () => {
  if (route.query.tab === 'channels') {
    activeTab.value = 'channels';
  } else if (route.query.tab === 'history') {
    activeTab.value = 'history';
  }
  if (route.query.ig === 'connected') {
    pageSuccess.value = 'Бизнес-аккаунт Instagram подключён через быстрый вход';
  } else if (route.query.ig === 'error') {
    pageError.value =
      'Не удалось завершить авторизацию Instagram — повторите попытку или введите ключ вручную';
  } else {
    pageError.value = '';
  }
  initialLoading.value = true;
  try {
    if (!auth.initialized) {
      await auth.loadSession();
    }
    if (auth.user) {
      if (!showcase.loaded) {
        await showcase.loadMasterWorkspace();
      }
      if (showcase.profile) {
        await Promise.all([
          messaging.loadMasterAnnouncements(false),
          social.loadAccounts(),
          social.loadPosts(false),
          qrStore.loaded ? Promise.resolve() : qrStore.loadQrCodes(),
        ]);
      }
    }
  } catch (err) {
    pageError.value =
      err instanceof ApiClientError ? err.message : 'Не удалось загрузить анонсы и каналы';
  } finally {
    initialLoading.value = false;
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
  max-width: 62ch;
  text-wrap: balance;
}

.tabs-bar {
  display: inline-flex;
  flex-wrap: wrap;
  gap: 6px;
  padding: 4px;
  border-radius: var(--r-m);
  background: var(--surface);
  border: 1px solid var(--border);
  width: fit-content;
  max-width: 100%;
}

.tab-btn {
  display: inline-flex;
  align-items: center;
  justify-content: center;
  gap: 7px;
  min-height: 44px;
  padding: 0 14px;
  border-radius: var(--r-s);
  font-size: 13.5px;
  font-weight: 600;
  color: var(--ink-2);
  white-space: nowrap;
  transition: background var(--t-ui) var(--ease-out), color var(--t-ui) var(--ease-out);
}

@media (max-width: 479px) {
  .tabs-bar {
    display: grid;
    grid-template-columns: repeat(3, minmax(0, 1fr));
    width: 100%;
    gap: 4px;
  }

  .tab-btn {
    padding: 0 6px;
    gap: 4px;
    font-size: 12.5px;
  }
}

.tab-btn.is-active {
  background: var(--primary);
  color: var(--on-primary);
}

.tab-count {
  font-size: 12px;
  opacity: 0.85;
}

.card {
  background: var(--surface);
  border: 1px solid var(--border);
  border-radius: var(--r-l);
  padding: 18px;
  box-shadow: var(--shadow-card);
}

.calendar-card {
  display: flex;
  flex-direction: column;
  gap: 12px;
}

@media (max-width: 479px) {
  .calendar-card {
    padding: 14px 12px;
  }
}

.cal-head {
  display: flex;
  align-items: center;
  justify-content: space-between;
  gap: 10px;
}

.cal-title {
  font-size: 13px;
  font-weight: 600;
  color: var(--ink-2);
}

.cal-reset {
  font-size: 12.5px;
  font-weight: 600;
  color: var(--jade-ink);
  min-height: 44px;
  padding: 0 10px;
}

.cal-strip {
  display: grid;
  grid-template-columns: repeat(7, minmax(44px, 1fr));
  gap: 4px;
  max-width: 100%;
  overflow-x: auto;
}

@media (min-width: 480px) {
  .cal-strip {
    gap: 6px;
  }
}

@media (min-width: 1080px) {
  .cal-strip {
    grid-template-columns: repeat(14, minmax(44px, 1fr));
  }
}

.cal-day {
  display: flex;
  flex-direction: column;
  align-items: center;
  justify-content: center;
  gap: 2px;
  min-width: 44px;
  min-height: 58px;
  padding: 6px 2px;
  border-radius: var(--r-s);
  border: 1px solid var(--border);
  background: var(--surface-muted);
  color: var(--ink);
}

.cal-day.is-today {
  border-color: var(--jade);
}

.cal-day.is-selected {
  background: var(--primary);
  color: var(--on-primary);
  border-color: var(--primary);
}

.cal-wd {
  font-size: 11.5px;
  text-transform: uppercase;
  opacity: 0.78;
}

.cal-num {
  font-family: var(--font-display);
  font-size: 15px;
  font-weight: 700;
}

.cal-dot-row {
  height: 6px;
  display: flex;
  align-items: center;
}

.cal-dot {
  width: 6px;
  height: 6px;
  border-radius: 50%;
  background: var(--jade);
}

.cal-day.is-selected .cal-dot {
  background: var(--on-primary);
}

/* Лента публикаций в формате соцсети */
.social-feed-stream {
  display: flex;
  flex-direction: column;
  gap: 16px;
  max-width: 680px;
  width: 100%;
}

.social-feed-card {
  display: flex;
  flex-direction: column;
  gap: 14px;
  padding: 16px;
}

@media (min-width: 600px) {
  .social-feed-card {
    padding: 20px;
  }
}

.sf-head {
  display: flex;
  align-items: flex-start;
  justify-content: space-between;
  gap: 12px;
  flex-wrap: wrap;
}

.sf-author-wrap {
  display: flex;
  align-items: center;
  gap: 11px;
  min-width: 0;
  flex: 1 1 200px;
}

.sf-avatar {
  width: 38px;
  height: 38px;
  border-radius: 50%;
  background: var(--primary);
  color: var(--on-primary);
  font-family: var(--font-display);
  font-size: 13px;
  font-weight: 700;
  display: grid;
  place-items: center;
  flex-shrink: 0;
}

.sf-meta {
  display: flex;
  flex-direction: column;
  gap: 2px;
  min-width: 0;
}

.sf-author-row {
  display: flex;
  flex-wrap: wrap;
  align-items: center;
  gap: 8px;
}

.sf-author {
  font-family: var(--font-display);
  font-size: 15px;
  font-weight: 700;
  color: var(--ink);
  overflow-wrap: anywhere;
}

.sf-date {
  font-size: 12.5px;
  color: var(--ink-3);
}

/* Компактные круглые иконки соцсетей в шапке карточки (Postiz-стиль) */
.sf-channels-bar {
  display: inline-flex;
  align-items: center;
  flex-wrap: wrap;
  gap: 2px;
  flex-shrink: 0;
}

@media (max-width: 539px) {
  .sf-channels-bar {
    margin-inline-start: -5px;
  }
}

.ch-icon-btn {
  min-width: 44px;
  min-height: 44px;
  display: grid;
  place-items: center;
  border-radius: 50%;
  transition: transform var(--t-ui) var(--ease-out);
}

.ch-icon-circle {
  position: relative;
  width: 34px;
  height: 34px;
  border-radius: 50%;
  background: var(--surface-muted);
  border: 1px solid var(--border-strong);
  color: var(--ink);
  display: grid;
  place-items: center;
  transition:
    background var(--t-ui) var(--ease-out),
    border-color var(--t-ui) var(--ease-out),
    color var(--t-ui) var(--ease-out);
}

.ch-icon-btn:hover .ch-icon-circle {
  border-color: var(--ink-2);
}

.ch-icon-btn.is-active .ch-icon-circle {
  background: var(--primary);
  border-color: var(--primary);
  color: var(--on-primary);
}

.ch-icon-btn.is-err .ch-icon-circle {
  border-color: var(--danger);
  color: var(--danger);
}

.ch-status-dot {
  position: absolute;
  right: -2px;
  bottom: -2px;
  width: 12px;
  height: 12px;
  border-radius: 50%;
  border: 2px solid var(--surface);
}

.ch-status-dot.is-jade {
  background: var(--jade);
  border-radius: 50%;
}

.ch-status-dot.is-info {
  background: var(--info);
  border-radius: 3px;
}

.ch-status-dot.is-danger {
  background: var(--danger);
  border-radius: 2px;
  transform: rotate(45deg);
}

.ch-status-dot.is-neutral {
  background: var(--surface);
  border: 2px solid var(--surface);
  box-shadow: inset 0 0 0 2px var(--ink-3);
  border-radius: 50%;
}

/* Раскрытая строка статуса по клику на иконку площадки */
.sf-channel-detail {
  display: flex;
  flex-wrap: wrap;
  align-items: center;
  justify-content: space-between;
  gap: 10px;
  padding: 10px 12px;
  border-radius: var(--r-m);
  background: var(--surface-muted);
}

.sf-channel-detail :deep(.tone-neutral) {
  background: var(--surface);
  border: 1px solid var(--border-strong);
}

.scd-copy {
  display: flex;
  flex-direction: column;
  gap: 2px;
  min-width: 0;
}

.scd-name {
  font-size: 13.5px;
  font-weight: 600;
  color: var(--ink);
}

.scd-sub {
  font-size: 12px;
  color: var(--ink-3);
}

.scd-err {
  font-size: 12px;
  color: var(--danger);
}

.scd-right {
  display: inline-flex;
  align-items: center;
  gap: 10px;
}

.tp-link {
  display: inline-flex;
  align-items: center;
  gap: 4px;
  min-height: 44px;
  font-size: 12.5px;
  font-weight: 600;
  color: var(--jade-ink);
  text-decoration: underline;
}

/* Развёрнутое медиа-превью поста (фото / видео / карусель) без пустых боковых крыльев */
.sf-media-stage {
  position: relative;
  width: fit-content;
  max-width: 100%;
  align-self: center;
  border-radius: var(--r-m);
  overflow: hidden;
  background: var(--surface-muted);
  border: 1px solid var(--border);
  display: flex;
  align-items: center;
  justify-content: center;
}

.sf-media-img,
.sf-media-video {
  max-width: 100%;
  max-height: 540px;
  width: auto;
  height: auto;
  object-fit: contain;
  display: block;
}

.carousel-nav {
  position: absolute;
  top: 50%;
  transform: translateY(-50%);
  width: 44px;
  height: 44px;
  border-radius: 50%;
  background: var(--surface);
  border: 1px solid var(--border-strong);
  color: var(--ink);
  display: grid;
  place-items: center;
  box-shadow: var(--shadow-card);
}

.carousel-nav.is-prev {
  left: 10px;
}

.carousel-nav.is-next {
  right: 10px;
}

.carousel-counter {
  position: absolute;
  top: 10px;
  right: 10px;
  padding: 4px 10px;
  border-radius: var(--r-pill);
  background: var(--primary);
  color: var(--on-primary);
  font-size: 12px;
  font-weight: 600;
}

.sf-content {
  display: flex;
  flex-direction: column;
  gap: 6px;
}

.sf-title {
  font-family: var(--font-display);
  font-size: 17px;
  font-weight: 700;
  letter-spacing: -0.015em;
  overflow-wrap: anywhere;
}

.sf-text {
  font-size: 14.5px;
  line-height: 1.55;
  color: var(--ink-2);
  white-space: pre-wrap;
  overflow-wrap: anywhere;
}

.sf-text.is-clamped {
  display: -webkit-box;
  -webkit-line-clamp: 3;
  -webkit-box-orient: vertical;
  overflow: hidden;
}

.sf-foot {
  display: flex;
  flex-wrap: wrap;
  align-items: center;
  gap: 8px;
  padding-top: 10px;
  border-top: 1px solid var(--border);
}

.sf-foot.is-spaced {
  justify-content: space-between;
}

.history-card {
  display: flex;
  flex-direction: column;
  gap: 10px;
  padding: 16px;
}

.history-note {
  font-size: 12.5px;
  color: var(--ink-3);
}

.ann-metrics {
  display: flex;
  flex-wrap: wrap;
  gap: 16px;
  font-size: 13px;
  color: var(--ink-2);
}

.metric-inline strong {
  color: var(--ink);
}

.metric-inline strong.is-jade {
  color: var(--jade-ink);
}

/* Вкладка Каналы соцсетей */
.buffer-banner {
  display: flex;
  flex-wrap: wrap;
  align-items: center;
  justify-content: space-between;
  gap: 12px;
}

.bb-copy {
  display: flex;
  flex-direction: column;
  gap: 4px;
  max-width: 60ch;
}

.bb-title {
  font-family: var(--font-display);
  font-size: 15px;
  font-weight: 700;
}

.bb-desc {
  font-size: 13px;
  color: var(--ink-2);
  line-height: 1.45;
}

.channels-grid {
  display: grid;
  grid-template-columns: 1fr;
  gap: 12px;
}

@media (min-width: 720px) {
  .channels-grid {
    grid-template-columns: repeat(2, minmax(0, 1fr));
  }
}

.channel-card {
  display: flex;
  flex-direction: column;
  gap: 14px;
  justify-content: space-between;
}

.ch-head {
  display: flex;
  align-items: flex-start;
  justify-content: space-between;
  gap: 10px;
}

.ch-info-row {
  display: flex;
  align-items: flex-start;
  gap: 12px;
  min-width: 0;
}

.ch-card-avatar {
  width: 40px;
  height: 40px;
  border-radius: 50%;
  background: var(--surface-muted);
  border: 1px solid var(--border);
  color: var(--ink);
  display: grid;
  place-items: center;
  flex-shrink: 0;
}

.ch-info {
  display: flex;
  flex-direction: column;
  gap: 3px;
  min-width: 0;
}

.ch-platform {
  font-size: 12px;
  font-weight: 600;
  color: var(--ink-3);
}

.ch-name {
  font-family: var(--font-display);
  font-size: 17px;
  font-weight: 700;
  text-wrap: balance;
  overflow-wrap: anywhere;
}

.ch-ext {
  font-size: 12.5px;
  color: var(--ink-3);
  overflow-wrap: anywhere;
}

.ch-foot {
  display: flex;
  align-items: center;
  justify-content: space-between;
  gap: 10px;
  padding-top: 10px;
  border-top: 1px solid var(--border);
}

.ch-meta {
  font-size: 12.5px;
  color: var(--ink-2);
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
  line-height: 1.5;
  max-width: 50ch;
  margin: 0 auto;
  text-wrap: balance;
}

.primary-link {
  display: inline-flex;
  align-items: center;
  min-height: 44px;
  padding: 0 18px;
  border-radius: var(--r-m);
  background: var(--primary);
  color: var(--on-primary);
  font-size: 14px;
  font-weight: 600;
}

/* Редактор создания поста (Postiz-стиль) */
.form-grid {
  display: flex;
  flex-direction: column;
  gap: 14px;
}

.composer-channels {
  display: flex;
  flex-direction: column;
  gap: 10px;
  padding: 12px;
  border-radius: var(--r-m);
  background: var(--surface-muted);
}

.channel-picker-bar {
  display: flex;
  flex-wrap: wrap;
  gap: 8px;
}

.ch-toggle-chip {
  display: inline-flex;
  align-items: center;
  gap: 7px;
  min-height: 44px;
  padding: 0 13px;
  border-radius: var(--r-pill);
  border: 1px solid var(--border-strong);
  background: var(--surface);
  color: var(--ink-2);
  font-size: 13px;
  font-weight: 600;
  transition:
    background var(--t-ui) var(--ease-out),
    border-color var(--t-ui) var(--ease-out),
    color var(--t-ui) var(--ease-out);
}

.ch-toggle-chip.is-selected {
  background: var(--primary);
  border-color: var(--primary);
  color: var(--on-primary);
}

.ig-format-bar {
  display: flex;
  flex-wrap: wrap;
  align-items: center;
  gap: 8px;
}

.ig-format-lbl {
  font-size: 12.5px;
  font-weight: 600;
  color: var(--ink-2);
}

.field {
  display: flex;
  flex-direction: column;
  gap: 6px;
}

.field-label-row {
  display: flex;
  align-items: center;
  justify-content: space-between;
  gap: 8px;
}

.field-label {
  font-size: 13px;
  font-weight: 600;
  color: var(--ink-2);
}

.field-hint {
  font-size: 12.5px;
  color: var(--ink-3);
  line-height: 1.45;
}

.char-counter {
  font-size: 12px;
  color: var(--ink-3);
}

.char-counter.is-over {
  color: var(--danger);
  font-weight: 700;
}

.input {
  width: 100%;
  min-height: 44px;
  padding: 10px 12px;
  border-radius: var(--r-m);
  border: 1px solid var(--border-strong);
  background: var(--surface);
  color: var(--ink);
  font-size: 14.5px;
}

.select-wrap {
  position: relative;
  display: block;
}

.select-input {
  cursor: pointer;
  appearance: none;
  padding-right: 38px;
}

.select-chevron {
  position: absolute;
  right: 12px;
  top: 50%;
  transform: translateY(-50%) rotate(90deg);
  color: var(--ink-2);
  pointer-events: none;
}

.textarea {
  min-height: 96px;
  resize: vertical;
}

.media-box,
.schedule-box {
  display: flex;
  flex-direction: column;
  gap: 10px;
  padding: 12px;
  border-radius: var(--r-m);
  background: var(--surface-muted);
}

.media-box-head {
  display: flex;
  flex-direction: column;
  gap: 2px;
}

.media-hint {
  font-size: 12px;
  color: var(--ink-3);
}

.media-tools {
  display: flex;
  flex-wrap: wrap;
  gap: 8px;
}

.upload-pill,
.card-gen-btn {
  display: inline-flex;
  align-items: center;
  gap: 6px;
  min-height: 44px;
  padding: 0 12px;
  border-radius: var(--r-s);
  background: var(--surface);
  border: 1px solid var(--border-strong);
  color: var(--ink);
  font-size: 13px;
  font-weight: 600;
  cursor: pointer;
}

.card-gen-btn:disabled {
  opacity: 0.5;
  cursor: not-allowed;
}

.card-gen-opts {
  display: flex;
  flex-wrap: wrap;
  gap: 8px;
}

.pill-group {
  display: inline-flex;
  flex-wrap: wrap;
  gap: 6px;
}

.mini-pill {
  min-height: 44px;
  padding: 0 12px;
  border-radius: var(--r-pill);
  border: 1px solid var(--border-strong);
  background: var(--surface);
  color: var(--ink-2);
  font-size: 12.5px;
  font-weight: 600;
}

.mini-pill.is-active {
  background: var(--primary);
  color: var(--on-primary);
  border-color: var(--primary);
}

.composer-preview-grid {
  display: grid;
  grid-template-columns: repeat(auto-fill, minmax(150px, 1fr));
  gap: 10px;
}

.composer-preview-item {
  position: relative;
  border-radius: var(--r-m);
  overflow: hidden;
  border: 1px solid var(--border);
  background: var(--surface);
}

.cp-media {
  width: 100%;
  height: 190px;
  object-fit: contain;
  background: var(--surface-muted);
  display: block;
}

.cp-overlay {
  display: flex;
  align-items: center;
  justify-content: space-between;
  gap: 6px;
  padding: 4px 6px 4px 10px;
  border-top: 1px solid var(--border);
  background: var(--surface);
}

.cp-badge {
  font-size: 12px;
  color: var(--ink-2);
}

.remove-btn {
  min-width: 44px;
  min-height: 44px;
  display: grid;
  place-items: center;
  color: var(--ink-3);
}

.sr-only {
  position: absolute;
  width: 1px;
  height: 1px;
  padding: 0;
  margin: -1px;
  overflow: hidden;
  clip: rect(0, 0, 0, 0);
  white-space: nowrap;
  border: 0;
}

.sheet-actions {
  display: flex;
  flex-wrap: wrap;
  justify-content: flex-end;
  gap: 10px;
  padding-top: 4px;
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

/* Пошаговая инструкция подключения площадки */
.setup-guide {
  border-radius: var(--r-m);
  background: var(--surface-muted);
  overflow: hidden;
}

.sg-summary {
  list-style: none;
  display: flex;
  align-items: center;
  justify-content: space-between;
  gap: 10px;
  min-height: 44px;
  padding: 10px 14px;
  cursor: pointer;
  font-size: 13.5px;
  font-weight: 600;
  color: var(--ink);
}

.sg-summary::-webkit-details-marker {
  display: none;
}

.sg-summary-left {
  display: inline-flex;
  align-items: center;
  gap: 8px;
  min-width: 0;
}

.sg-chevron {
  flex-shrink: 0;
  color: var(--ink-3);
  transition: transform var(--t-ui) var(--ease-out);
}

.setup-guide[open] .sg-chevron {
  transform: rotate(90deg);
}

.sg-body {
  display: flex;
  flex-direction: column;
  gap: 10px;
  padding: 12px 14px 14px;
  border-top: 1px solid var(--border);
}

.sg-note {
  font-size: 12.5px;
  font-weight: 600;
  color: var(--info);
  background: var(--info-tint);
  border: 1px solid color-mix(in srgb, var(--info) 18%, transparent);
  padding: 8px 10px;
  border-radius: var(--r-s);
  line-height: 1.45;
}

.sg-steps {
  list-style: none;
  margin: 0;
  padding: 0;
  display: flex;
  flex-direction: column;
  gap: 10px;
}

.sg-step {
  display: flex;
  align-items: flex-start;
  gap: 10px;
}

.sg-num {
  width: 22px;
  height: 22px;
  border-radius: 50%;
  background: var(--surface);
  border: 1px solid var(--border-strong);
  color: var(--ink);
  font-size: 12px;
  font-weight: 700;
  display: grid;
  place-items: center;
  flex-shrink: 0;
  margin-top: 1px;
}

.sg-step-copy {
  display: flex;
  flex-direction: column;
  gap: 6px;
  min-width: 0;
  flex: 1;
}

.sg-step-text {
  font-size: 13px;
  line-height: 1.5;
  color: var(--ink-2);
  overflow-wrap: anywhere;
}

.sg-link {
  display: inline-flex;
  align-items: center;
  align-self: flex-start;
  gap: 5px;
  min-height: 44px;
  padding: 0;
  font-size: 13px;
  color: var(--info);
  font-weight: 600;
  text-decoration: underline;
  text-underline-offset: 2px;
}

.sg-code {
  display: block;
  max-width: 100%;
  padding: 8px 10px;
  border-radius: var(--r-s);
  background: var(--surface);
  color: var(--ink);
  font-family: ui-monospace, SFMono-Regular, Menlo, Monaco, Consolas, monospace;
  font-size: 11.5px;
  line-height: 1.5;
  white-space: normal;
  overflow-wrap: break-word;
  word-break: normal;
  user-select: all;
}

.oauth-box {
  display: flex;
  flex-direction: column;
  align-items: flex-start;
  gap: 8px;
  padding: 12px;
  border-radius: var(--r-m);
  background: var(--surface-muted);
}

.load-more-row {
  display: flex;
  justify-content: center;
  padding-top: 6px;
}
</style>
