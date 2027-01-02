<template>
  <AppShell title="Анонсы" mode="master">
    <header class="page-header">
      <div class="ph-copy">
        <h1 class="page-title">Анонсы и контент-план</h1>
        <p class="page-sub">
          Публикуйте новости клиентам мастерской и в соцсети из одного окна. Планируйте до&nbsp;14&nbsp;дней вперёд — временные файлы удаляются сразу после выхода поста.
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

    <div v-if="initialLoading" class="card">Загружаем контент-план и каналы...</div>

    <section v-else-if="!showcase.profile" class="card empty-card">
      <h2 class="empty-title">Сначала создайте витрину</h2>
      <p class="empty-desc">
        Анонсы и публикации в соцсети привязаны к вашей мастерской. Создайте профиль витрины, чтобы начать работу.
      </p>
      <RouterLink to="/app/master/showcase" class="primary-link">Создать витрину</RouterLink>
    </section>

    <template v-else>
      <!-- Сегментный переключатель: Лента и 14-дневный план | Каналы соцсетей -->
      <div class="tabs-bar" role="tablist" aria-label="Разделы анонсов">
        <button
          type="button"
          role="tab"
          :aria-selected="activeTab === 'plan'"
          class="tab-btn"
          :class="{ 'is-active': activeTab === 'plan' }"
          data-testid="tab-social-plan"
          @click="activeTab = 'plan'"
        >
          <AppIcon name="calendar" :size="15" />
          <span>Лента и план</span>
          <span class="tab-count num">{{ social.posts.length + messaging.masterAnnouncements.length }}</span>
        </button>
        <button
          type="button"
          role="tab"
          :aria-selected="activeTab === 'channels'"
          class="tab-btn"
          :class="{ 'is-active': activeTab === 'channels' }"
          data-testid="tab-social-channels"
          @click="activeTab = 'channels'"
        >
          <AppIcon name="sliders" :size="15" />
          <span>Каналы соцсетей</span>
          <span class="tab-count num">{{ social.accounts.length }}</span>
        </button>
      </div>

      <!-- ВКЛАДКА 1: 14-дневный контент-календарь + лента публикаций -->
      <template v-if="activeTab === 'plan'">
        <!-- Компактная 14-дневная полоска-календарь -->
        <section class="card calendar-card" aria-label="Календарь на 14 дней">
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
                'is-selected': selectedDayKey === day.key,
                'is-today': day.isToday,
                'has-posts': day.count > 0,
              }"
              :aria-label="`${day.weekday} ${day.dayNum}, публикаций: ${day.count}`"
              @click="selectedDayKey = selectedDayKey === day.key ? null : day.key"
            >
              <span class="cal-wd">{{ day.weekday }}</span>
              <span class="cal-num num">{{ day.dayNum }}</span>
              <span class="cal-dot-row" aria-hidden="true">
                <span v-if="day.count > 0" class="cal-dot"></span>
              </span>
            </button>
          </div>
        </section>

        <!-- Пустое состояние -->
        <section
          v-if="filteredPosts.length === 0 && (selectedDayKey !== null || messaging.masterAnnouncements.length === 0)"
          class="card empty-card"
        >
          <div class="empty-icon">
            <AppIcon name="bell" :size="24" />
          </div>
          <h2 class="empty-title">
            {{ selectedDayKey ? 'На этот день публикаций нет' : 'Публикаций пока нет' }}
          </h2>
          <p class="empty-desc">
            Напишите анонс для базы клиентов, подключите Telegram-канал, сообщество ВКонтакте или Instagram и публикуйте всё в один клик.
          </p>
          <BaseButton variant="primary" size="md" @click="openCreateSheet">
            <AppIcon name="send" :size="16" />
            Создать публикацию
          </BaseButton>
        </section>

        <!-- Карточки мультиканальных публикаций E10 -->
        <section v-if="filteredPosts.length > 0" class="ann-list">
          <article
            v-for="post in filteredPosts"
            :key="post.id"
            class="card ann-card"
            data-testid="social-post-card"
          >
            <div class="ann-head">
              <div class="ann-title-wrap">
                <div class="title-line">
                  <h2 class="ann-title">{{ post.title }}</h2>
                  <StatusBadge v-if="post.created_by_agent" tone="info" shape="dot">
                    ИИ-агент
                  </StatusBadge>
                </div>
                <span class="ann-date num">
                  {{
                    post.scheduled_at
                      ? `План: ${formatDate(post.scheduled_at)}`
                      : formatDate(post.created_at)
                  }}
                </span>
              </div>
              <StatusBadge :tone="postStatusTone(post.status)" :shape="postStatusShape(post.status)">
                {{ postStatusLabel(post.status) }}
              </StatusBadge>
            </div>

            <p v-if="post.body" class="ann-body">{{ post.body }}</p>

            <!-- Превью медиа или метка очищенного буфера -->
            <div v-if="post.media.length > 0" class="media-strip">
              <div
                v-for="m in post.media"
                :key="m.id"
                class="media-chip"
                :class="{ 'is-purged': Boolean(m.deleted_at) }"
              >
                <img
                  v-if="m.media_kind === 'image' && !m.deleted_at"
                  :src="m.public_url"
                  :alt="post.title"
                  class="media-thumb"
                />
                <span class="media-meta num">
                  {{ m.media_kind === 'video' ? 'Видео' : 'Фото' }}
                  · {{ formatBytes(m.size_bytes) }}
                  <template v-if="m.deleted_at"> · удалено из временного хранилища</template>
                </span>
              </div>
            </div>

            <!-- Статусы по каждой площадке -->
            <div class="targets-grid">
              <div v-if="post.publish_to_clients" class="target-pill">
                <span class="tp-name">Клиенты платформы</span>
                <StatusBadge
                  :tone="post.client_announcement_id ? 'jade' : 'neutral'"
                  :shape="post.client_announcement_id ? 'check' : 'dot'"
                >
                  {{ post.client_announcement_id ? 'Отправлено' : 'В очереди' }}
                </StatusBadge>
              </div>
              <div v-for="t in post.targets" :key="t.id" class="target-pill">
                <div class="tp-copy">
                  <span class="tp-name">
                    {{ platformLabel(t.platform) }} · {{ kindLabel(t.post_kind) }}
                  </span>
                  <span class="tp-sub">{{ t.account_display_name }}</span>
                  <span v-if="t.error_message" class="tp-err">{{ t.error_message }}</span>
                </div>
                <div class="tp-right">
                  <a
                    v-if="t.external_url && t.external_url.startsWith('https://')"
                    :href="t.external_url"
                    target="_blank"
                    rel="noopener noreferrer"
                    class="tp-link"
                  >
                    Открыть
                  </a>
                  <StatusBadge :tone="targetStatusTone(t.status)" :shape="targetStatusShape(t.status)">
                    {{ targetStatusLabel(t.status) }}
                  </StatusBadge>
                </div>
              </div>
            </div>

            <!-- Действия с публикацией -->
            <div class="card-actions">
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
                Повторить ошибки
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
            </div>
          </article>

          <div v-if="social.nextCursor" class="load-more-row">
            <BaseButton
              variant="secondary"
              size="sm"
              :disabled="social.loading"
              @click="social.loadPosts(true)"
            >
              {{ social.loading ? 'Загружаем...' : 'Показать ещё публикации' }}
            </BaseButton>
          </div>
        </section>

        <!-- Клиентские анонсы (прямые рассылки базы E07) -->
        <section
          v-if="!selectedDayKey && messaging.masterAnnouncements.length > 0"
          class="ann-list"
        >
          <h2 class="sub-heading">Рассылки по базе клиентов</h2>
          <article
            v-for="ann in messaging.masterAnnouncements"
            :key="ann.id"
            class="card ann-card"
          >
            <div class="ann-head">
              <div class="ann-title-wrap">
                <h3 class="ann-title">{{ ann.title }}</h3>
                <span class="ann-date num">{{ formatDate(ann.created_at) }}</span>
              </div>
              <StatusBadge
                :tone="ann.target_qr_label ? 'jade' : 'neutral'"
                :shape="ann.target_qr_label ? 'dot' : 'ring'"
              >
                {{ ann.target_qr_label ?? 'Вся база клиентов' }}
              </StatusBadge>
            </div>

            <p class="ann-body">{{ ann.body }}</p>

            <div class="ann-metrics">
              <div class="metric-cell">
                <span class="metric-lbl">Получатели с согласием</span>
                <span class="metric-val num">{{ ann.recipients_count }}</span>
              </div>
              <div class="metric-cell">
                <span class="metric-lbl">Доставлено</span>
                <span class="metric-val is-jade num">{{ ann.delivered_count }}</span>
              </div>
            </div>
          </article>
        </section>
      </template>

      <!-- ВКЛАДКА 2: Каналы соцсетей -->
      <template v-else>
        <section class="card buffer-banner">
          <div class="bb-copy">
            <span class="bb-title">Временное хранилище файлов (до 14 дней)</span>
            <p class="bb-desc">
              {{
                social.externalS3Configured
                  ? 'Внешнее хранилище подключено: фото и видео загружаются напрямую и удаляются сразу после выхода поста во всех каналах.'
                  : 'Работает встроенное хранилище сервера. Для публикации в Instagram администратор подключает внешнее хранилище.'
              }}
            </p>
          </div>
          <StatusBadge
            :tone="social.externalS3Configured ? 'jade' : 'warn'"
            :shape="social.externalS3Configured ? 'check' : 'dot'"
          >
            {{ social.externalS3Configured ? 'Внешнее активно' : 'Встроенное' }}
          </StatusBadge>
        </section>

        <section v-if="social.accounts.length === 0" class="card empty-card">
          <div class="empty-icon">
            <AppIcon name="link" :size="24" />
          </div>
          <h2 class="empty-title">Соцсети пока не подключены</h2>
          <p class="empty-desc">
            Подключите Telegram-канал, сообщество ВКонтакте, Instagram или Telegram Stories, чтобы публиковать новости в одном месте без копипаста.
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
              <div class="ch-info">
                <span class="ch-platform">{{ platformLabel(acc.platform) }}</span>
                <h2 class="ch-name">{{ acc.display_name }}</h2>
                <span class="ch-ext num">{{ acc.external_id }}</span>
              </div>
              <StatusBadge tone="jade" shape="check">Подключён</StatusBadge>
            </div>
            <div class="ch-foot">
              <span class="ch-meta">
                <template v-if="acc.platform === 'vk_group'">
                  {{ acc.has_secondary_token ? 'Посты + фото + видео (VK ID)' : 'Посты и фото (ключ сообщества)' }}
                </template>
                <template v-else-if="acc.platform === 'instagram'">
                  Посты, Истории и Reels
                </template>
                <template v-else-if="acc.platform === 'telegram_stories'">
                  Личные истории (Telegram Business)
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

    <!-- ШТОРКА 1: Создание мультиканальной публикации + генератор карточек-подложек -->
    <BottomSheet :open="createOpen" title="Новая публикация" @close="createOpen = false">
      <form class="form-grid" @submit.prevent="handlePublish">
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
          ></textarea>
        </label>

        <!-- Медиа и клиентский генератор текстовых карточек-подложек -->
        <div class="media-box">
          <div class="media-box-head">
            <span class="field-label">Медиа (фото ≤ 10 МБ, видео ≤ 50 МБ)</span>
            <span class="media-hint">Удаляются из буфера сразу после публикации</span>
          </div>

          <div class="media-tools">
            <label class="upload-pill">
              <input
                type="file"
                accept="image/jpeg,image/png,image/webp,video/mp4,video/quicktime"
                class="sr-only"
                :disabled="uploadingMedia"
                @change="handleFileSelect"
              />
              <AppIcon name="plus" :size="14" />
              <span>{{ uploadingMedia ? 'Загружаем...' : 'Прикрепить файл' }}</span>
            </label>

            <button
              type="button"
              class="card-gen-btn"
              :disabled="generatingCard || (!form.title && !form.body)"
              data-testid="generate-story-card-btn"
              @click="handleGenerateStoryCards"
            >
              <AppIcon name="sparkles" :size="14" />
              <span>{{ generatingCard ? 'Рисуем...' : 'Карточка-подложка из текста' }}</span>
            </button>
          </div>

          <!-- Настройки подложки -->
          <div class="card-gen-opts">
            <div class="pill-group" role="group" aria-label="Тема подложки">
              <button
                v-for="opt in cardThemes"
                :key="opt.id"
                type="button"
                class="mini-pill"
                :class="{ 'is-active': cardTheme === opt.id }"
                @click="cardTheme = opt.id"
              >
                {{ opt.label }}
              </button>
            </div>
            <div class="pill-group" role="group" aria-label="Формат карточки">
              <button
                type="button"
                class="mini-pill"
                :class="{ 'is-active': cardFormat === 'story' }"
                @click="cardFormat = 'story'"
              >
                9:16 История
              </button>
              <button
                type="button"
                class="mini-pill"
                :class="{ 'is-active': cardFormat === 'post' }"
                @click="cardFormat = 'post'"
              >
                4:5 Пост
              </button>
            </div>
          </div>

          <div v-if="attachedMedia.length > 0" class="attached-list">
            <div v-for="m in attachedMedia" :key="m.id" class="attached-item">
              <img
                v-if="m.media_kind === 'image'"
                :src="m.previewUrl || m.public_url"
                alt="Превью медиа"
                class="attached-thumb"
              />
              <span class="attached-info num">
                {{ m.media_kind === 'video' ? 'Видео' : 'Карточка / Фото' }} · {{ formatBytes(m.size_bytes) }}
              </span>
              <button
                type="button"
                class="remove-btn"
                aria-label="Удалить медиафайл"
                @click="removeAttachedMedia(m.id)"
              >
                <AppIcon name="close" :size="14" />
              </button>
            </div>
          </div>
        </div>

        <!-- Выбор площадок галочками -->
        <div class="channels-pick">
          <span class="field-label">Куда опубликовать</span>

          <label class="pick-row">
            <input
              v-model="form.publishToClients"
              type="checkbox"
              class="check-input"
              data-testid="pick-clients-checkbox"
            />
            <span class="pick-copy">
              <span class="pick-title">Клиенты мастерской на платформе</span>
              <span class="pick-sub">С активным согласием на рассылку и отпиской в 1 клик</span>
            </span>
          </label>

          <label v-if="form.publishToClients" class="field sub-field">
            <span class="field-label">Сегмент клиентов</span>
            <select
              v-model="form.targetQrId"
              data-testid="announcement-segment-select"
              class="input select-input"
            >
              <option value="">Все клиенты мастерской</option>
              <option v-for="qr in qrStore.qrCodes" :key="qr.id" :value="qr.id">
                Метка QR: {{ qr.label }}
              </option>
            </select>
          </label>

          <div
            v-for="acc in social.accounts"
            :key="acc.id"
            class="pick-social-block"
          >
            <label class="pick-row">
              <input
                v-model="selectedAccountIds"
                type="checkbox"
                :value="acc.id"
                class="check-input"
                :data-testid="`pick-social-${acc.platform}`"
              />
              <span class="pick-copy">
                <span class="pick-title">{{ platformLabel(acc.platform) }} · {{ acc.display_name }}</span>
                <span class="pick-sub num">{{ acc.external_id }}</span>
              </span>
            </label>

            <!-- Для Instagram выбор формата: Пост / История / Reels -->
            <div
              v-if="acc.platform === 'instagram' && selectedAccountIds.includes(acc.id)"
              class="ig-kind-row"
            >
              <button
                v-for="k in igKinds"
                :key="k.id"
                type="button"
                class="mini-pill"
                :class="{ 'is-active': (igKindsByAccount[acc.id] || 'post') === k.id }"
                :data-testid="`ig-kind-${k.id}`"
                @click="igKindsByAccount[acc.id] = k.id"
              >
                {{ k.label }}
              </button>
            </div>
          </div>
        </div>

        <!-- Режим запуска: Сейчас | По плану (до 14 дней) | Черновик -->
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
              Запланировать (до 14 дней)
            </button>
            <button
              type="button"
              class="mini-pill"
              :class="{ 'is-active': form.publishMode === 'draft' }"
              @click="form.publishMode = 'draft'"
            >
              В черновики
            </button>
          </div>
          <label v-if="form.publishMode === 'schedule'" class="field">
            <span class="field-label">Дата и время (не далее 14 дней)</span>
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
          <BaseButton variant="secondary" size="md" type="button" @click="createOpen = false">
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
        </label>

        <div v-if="connectForm.platform === 'instagram'" class="oauth-box">
          <BaseButton
            variant="secondary"
            size="sm"
            type="button"
            :disabled="connectingAccount"
            @click="handleInstagramOAuthStart"
          >
            <AppIcon name="link" :size="14" />
            Войти через Instagram
          </BaseButton>
          <span class="field-hint">
            Быстрая авторизация выдаст 60-дневный токен автоматически. Либо введите ID и токен вручную ниже.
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
        </label>

        <label v-if="connectForm.platform !== 'telegram_channel' && connectForm.platform !== 'telegram_stories'" class="field">
          <span class="field-label">
            {{
              connectForm.platform === 'vk_group'
                ? 'Ключ доступа сообщества (vk1.a...)'
                : 'Токен доступа Instagram Business'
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
        </label>

        <label v-else class="field">
          <span class="field-label">Токен своего бота (необязательно — можно использовать бота платформы)</span>
          <input
            v-model.trim="connectForm.accessToken"
            type="password"
            autocomplete="off"
            placeholder="Оставьте пустым для бота платформы"
            class="input num"
          />
        </label>

        <label v-if="connectForm.platform === 'vk_group'" class="field">
          <span class="field-label">Ключ VK ID для видео/Клипов (необязательно)</span>
          <input
            v-model.trim="connectForm.secondaryToken"
            type="password"
            autocomplete="off"
            placeholder="Для постов и фото достаточно ключа сообщества"
            class="input num"
          />
        </label>

        <p class="field-hint">{{ connectPlatformHint }}</p>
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
import { computed, onMounted, reactive, ref } from 'vue';
import { RouterLink, useRoute } from 'vue-router';
import { ApiClientError, startInstagramSocialOAuth } from '../../api/client';
import type {
  SocialMediaAssetDto,
  SocialPlatformType,
  SocialPostDto,
  SocialPostKindType,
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

const activeTab = ref<'plan' | 'channels'>('plan');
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

const cardTheme = ref<CardTheme>('light');
const cardFormat = ref<CardFormat>('story');
const cardThemes: { id: CardTheme; label: string }[] = [
  { id: 'light', label: 'Светлая' },
  { id: 'dark', label: 'Тёмная' },
  { id: 'jade', label: 'Нефрит' },
];
const igKinds: { id: SocialPostKindType; label: string }[] = [
  { id: 'post', label: 'Пост' },
  { id: 'story', label: 'История' },
  { id: 'reel', label: 'Reels' },
];

type AttachedMedia = SocialMediaAssetDto & { previewUrl?: string };
const attachedMedia = ref<AttachedMedia[]>([]);
const selectedAccountIds = ref<string[]>([]);
const igKindsByAccount = reactive<Record<string, SocialPostKindType>>({});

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
  dateStyle: 'medium',
  timeStyle: 'short',
});
const weekdayFormatter = new Intl.DateTimeFormat('ru-RU', { weekday: 'short' });

function toDayKey(d: Date): string {
  const y = d.getFullYear();
  const m = String(d.getMonth() + 1).padStart(2, '0');
  const day = String(d.getDate()).padStart(2, '0');
  return `${y}-${m}-${day}`;
}

function toLocalDatetimeInput(d: Date): string {
  const y = d.getFullYear();
  const m = String(d.getMonth() + 1).padStart(2, '0');
  const day = String(d.getDate()).padStart(2, '0');
  const h = String(d.getHours()).padStart(2, '0');
  const min = String(d.getMinutes()).padStart(2, '0');
  return `${y}-${m}-${day}T${h}:${min}`;
}

const minScheduleLocal = computed(() => toLocalDatetimeInput(new Date()));
const maxScheduleLocal = computed(() =>
  toLocalDatetimeInput(new Date(Date.now() + 14 * 24 * 3600 * 1000))
);

const calendarDays = computed(() => {
  const counts = new Map<string, number>();
  for (const p of social.posts) {
    if (p.status === 'cancelled') continue;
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

const filteredPosts = computed(() => {
  if (!selectedDayKey.value) return social.posts;
  return social.posts.filter((p) => toDayKey(new Date(p.scheduled_at || p.created_at)) === selectedDayKey.value);
});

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

const connectPlatformHint = computed(() => {
  switch (connectForm.platform) {
    case 'telegram_channel':
      return 'Добавьте бота платформы администратором в ваш Telegram-канал с правом публикации сообщений.';
    case 'telegram_stories':
      return 'Доступно для аккаунтов с Telegram Premium: подключите бота в «Telegram для бизнеса → Чат-боты».';
    case 'vk_group':
      return 'Для постов и фото достаточно бессрочного ключа сообщества из раздела «Работа с API». Ключ VK ID нужен только для загрузки видео.';
    case 'instagram':
      return 'Поддерживаются Посты, Истории и Reels. Для стабильной доставки видео в Instagram используется внешнее хранилище файлов.';
  }
});

function formatDate(iso: string): string {
  const d = new Date(iso);
  return Number.isNaN(d.getTime()) ? iso : dateFormatter.format(d);
}

function formatBytes(n: number): string {
  if (n >= 1024 * 1024) return `${(n / (1024 * 1024)).toFixed(1)} МБ`;
  return `${Math.max(1, Math.round(n / 1024))} КБ`;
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
      return 'Частично с ошибкой';
    case 'failed':
      return 'Ошибка';
    case 'cancelled':
      return 'Отменено';
    default:
      return s;
  }
}

function postStatusTone(s: string): 'jade' | 'warn' | 'danger' | 'info' | 'neutral' {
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

function targetStatusTone(s: string): 'jade' | 'warn' | 'danger' | 'info' | 'neutral' {
  if (s === 'published') return 'jade';
  if (s === 'failed') return 'danger';
  if (s === 'awaiting_container' || s === 'publishing' || s === 'scheduled') return 'info';
  return 'neutral';
}

function targetStatusShape(s: string): 'check' | 'dot' | 'ring' {
  if (s === 'published') return 'check';
  if (s === 'draft' || s === 'cancelled') return 'ring';
  return 'dot';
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
      previewUrl: file.type.startsWith('image/') ? URL.createObjectURL(file) : undefined,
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
        previewUrl: s.previewUrl,
      });
    }
  } catch (err) {
    formError.value =
      err instanceof Error ? err.message : 'Не удалось сгенерировать карточку-подложку';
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
    // Если выбраны только клиенты платформы прямо сейчас и нет медиа — используем быстрый путь клиентского анонса E07,
    // во всех остальных случаях (соцсети, расписание, черновик или медиа) создаём мультиканальную публикацию E10.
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
      createOpen.value = false;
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
    createOpen.value = false;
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
      'Авторизация через Instagram ещё не включена в настройках сервера. Введите ID и токен вручную ниже.';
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
    pageSuccess.value = 'Канал отключён, токены удалены';
  } catch (err) {
    pageError.value = err instanceof ApiClientError ? err.message : 'Не удалось отключить канал';
  }
}

async function handleApproveDraft(post: SocialPostDto) {
  busyPostId.value = post.id;
  pageError.value = '';
  try {
    await social.updatePost(post.id, { approve_and_schedule: true });
    pageSuccess.value = 'Черновик утверждён и поставлен в очередь публикации';
  } catch (err) {
    pageError.value = err instanceof ApiClientError ? err.message : 'Не удалось утвердить черновик';
  } finally {
    busyPostId.value = null;
  }
}

async function handleDuplicatePost(post: SocialPostDto) {
  busyPostId.value = post.id;
  pageError.value = '';
  try {
    await social.duplicatePost(post.id, true);
    pageSuccess.value = 'Копия публикации создана в черновиках';
  } catch (err) {
    pageError.value = err instanceof ApiClientError ? err.message : 'Не удалось дублировать пост';
  } finally {
    busyPostId.value = null;
  }
}

async function handleCancelPost(post: SocialPostDto) {
  busyPostId.value = post.id;
  pageError.value = '';
  try {
    await social.cancelPost(post.id);
    pageSuccess.value = 'Публикация отменена, буфер медиа очищен';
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

onMounted(async () => {
  if (route.query.tab === 'channels') {
    activeTab.value = 'channels';
  }
  if (route.query.ig === 'connected') {
    pageSuccess.value = 'Бизнес-аккаунт Instagram подключён через быстрый вход';
  } else if (route.query.ig === 'error') {
    pageError.value = 'Не удалось завершить авторизацию Instagram — повторите попытку или введите токен вручную';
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

.sub-heading {
  font-family: var(--font-display);
  font-size: 16px;
  font-weight: 700;
  color: var(--ink-2);
  margin-top: 6px;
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
}

.tab-btn {
  display: inline-flex;
  align-items: center;
  gap: 7px;
  min-height: 44px;
  padding: 0 14px;
  border-radius: var(--r-s);
  font-size: 13.5px;
  font-weight: 600;
  color: var(--ink-2);
  transition: background var(--t-ui) var(--ease-out), color var(--t-ui) var(--ease-out);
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

@media (min-width: 960px) {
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
  max-width: 54ch;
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

.ann-list {
  display: flex;
  flex-direction: column;
  gap: 14px;
}

.ann-card {
  display: flex;
  flex-direction: column;
  gap: 12px;
}

.ann-head {
  display: flex;
  flex-direction: column;
  align-items: flex-start;
  gap: 8px;
}

@media (min-width: 560px) {
  .ann-head {
    flex-direction: row;
    align-items: flex-start;
    justify-content: space-between;
    gap: 12px;
  }
}

.ann-title-wrap {
  display: flex;
  flex-direction: column;
  gap: 4px;
  min-width: 0;
}

.title-line {
  display: flex;
  flex-wrap: wrap;
  align-items: center;
  gap: 8px;
}

.ann-title {
  font-family: var(--font-display);
  font-size: 17px;
  font-weight: 700;
  line-height: 1.3;
  overflow-wrap: anywhere;
}

.ann-date {
  font-size: 12.5px;
  color: var(--ink-3);
}

.ann-body {
  font-size: 14.5px;
  color: var(--ink-2);
  line-height: 1.55;
  white-space: pre-wrap;
  overflow-wrap: anywhere;
}

.media-strip {
  display: flex;
  flex-wrap: wrap;
  gap: 8px;
}

.media-chip {
  display: inline-flex;
  align-items: center;
  gap: 8px;
  padding: 6px 10px;
  border-radius: var(--r-s);
  background: var(--surface-muted);
  border: 1px solid var(--border);
}

.media-chip.is-purged {
  opacity: 0.85;
}

.media-thumb {
  width: 36px;
  height: 45px;
  border-radius: 6px;
  border: 1px solid var(--border);
  object-fit: cover;
  object-position: top;
}

.media-meta {
  font-size: 12px;
  color: var(--ink-2);
}

.targets-grid {
  display: flex;
  flex-direction: column;
  gap: 8px;
}

.target-pill {
  display: flex;
  flex-wrap: wrap;
  align-items: center;
  justify-content: space-between;
  gap: 8px;
  padding: 10px 12px;
  border-radius: var(--r-m);
  background: var(--surface-muted);
}

.target-pill :deep(.tone-neutral) {
  background: var(--surface);
  border: 1px solid var(--border-strong);
}

.tp-copy {
  display: flex;
  flex-direction: column;
  gap: 2px;
  min-width: 0;
}

.tp-name {
  font-size: 13.5px;
  font-weight: 600;
  color: var(--ink);
}

.tp-sub {
  font-size: 12px;
  color: var(--ink-3);
}

.tp-err {
  font-size: 12px;
  color: var(--danger);
}

.tp-right {
  display: inline-flex;
  align-items: center;
  gap: 10px;
}

.tp-link {
  display: inline-flex;
  align-items: center;
  min-height: 44px;
  font-size: 12.5px;
  font-weight: 600;
  color: var(--jade-ink);
  text-decoration: underline;
}

.card-actions {
  display: flex;
  flex-wrap: wrap;
  gap: 8px;
  padding-top: 2px;
}

.ann-metrics {
  display: grid;
  grid-template-columns: repeat(2, minmax(0, 1fr));
  gap: 10px;
  padding: 10px 12px;
  border-radius: var(--r-m);
  background: var(--surface-muted);
}

.metric-cell {
  display: flex;
  flex-direction: column;
  justify-content: space-between;
  gap: 4px;
  min-width: 0;
}

.metric-lbl {
  font-size: 12px;
  color: var(--ink-3);
}

.metric-val {
  font-family: var(--font-display);
  font-size: 17px;
  font-weight: 700;
  color: var(--ink);
}

.metric-val.is-jade {
  color: var(--jade-ink);
}

.buffer-banner {
  display: flex;
  flex-direction: column;
  gap: 10px;
}

@media (min-width: 640px) {
  .buffer-banner {
    flex-direction: row;
    align-items: center;
    justify-content: space-between;
  }
}

.bb-copy {
  display: flex;
  flex-direction: column;
  gap: 4px;
}

.bb-title {
  font-size: 14px;
  font-weight: 700;
  color: var(--ink);
}

.bb-desc {
  font-size: 13px;
  color: var(--ink-2);
  line-height: 1.45;
  max-width: 60ch;
}

.channels-grid {
  display: grid;
  grid-template-columns: 1fr;
  gap: 14px;
}

@media (min-width: 720px) {
  .channels-grid {
    grid-template-columns: repeat(2, minmax(0, 1fr));
  }
}

.channel-card {
  display: flex;
  flex-direction: column;
  justify-content: space-between;
  gap: 14px;
}

.ch-head {
  display: flex;
  align-items: flex-start;
  justify-content: space-between;
  gap: 10px;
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

.form-grid {
  display: flex;
  flex-direction: column;
  gap: 14px;
}

.field {
  display: flex;
  flex-direction: column;
  gap: 6px;
}

.sub-field {
  padding-left: 30px;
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

.char-counter {
  font-size: 12px;
  color: var(--ink-3);
}

.char-counter.is-over {
  color: var(--danger);
  font-weight: 700;
}

.field-hint {
  font-size: 12px;
  color: var(--ink-3);
  line-height: 1.45;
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

.select-input {
  appearance: none;
  padding-right: 36px;
  background-image: url("data:image/svg+xml,%3Csvg xmlns='http://www.w3.org/2000/svg' width='16' height='16' viewBox='0 0 24 24' fill='none' stroke='%2364748b' stroke-width='2' stroke-linecap='round' stroke-linejoin='round'%3E%3Cpath d='m6 9 6 6 6-6'/%3E%3C/svg%3E");
  background-repeat: no-repeat;
  background-position: right 12px center;
}

.textarea {
  padding: 10px 14px;
  resize: vertical;
}

.media-box,
.channels-pick,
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

.attached-list {
  display: flex;
  flex-direction: column;
  gap: 6px;
}

.attached-item {
  display: flex;
  align-items: center;
  gap: 10px;
  padding: 6px 10px;
  border-radius: var(--r-s);
  background: var(--surface);
  border: 1px solid var(--border);
}

.attached-thumb {
  width: 38px;
  height: 38px;
  border-radius: 6px;
  object-fit: cover;
}

.attached-info {
  flex: 1;
  font-size: 12.5px;
  color: var(--ink-2);
}

.remove-btn {
  min-width: 44px;
  min-height: 44px;
  display: grid;
  place-items: center;
  color: var(--ink-3);
}

.pick-social-block {
  display: flex;
  flex-direction: column;
  gap: 6px;
}

.pick-row {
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
  flex-shrink: 0;
}

.pick-copy {
  display: flex;
  flex-direction: column;
  gap: 1px;
}

.pick-title {
  font-size: 13.5px;
  font-weight: 600;
  color: var(--ink);
}

.pick-sub {
  font-size: 12px;
  color: var(--ink-3);
}

.ig-kind-row {
  display: flex;
  flex-wrap: wrap;
  gap: 6px;
  padding-left: 30px;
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

.oauth-box {
  display: flex;
  flex-direction: column;
  align-items: flex-start;
  gap: 8px;
  padding: 12px;
  border-radius: var(--r-s);
  border: 1px solid var(--border);
  background: var(--surface-muted);
}

.load-more-row {
  display: flex;
  justify-content: center;
  padding-top: 6px;
}
</style>
