<template>
  <div class="app-shell">
    <!-- Десктопная боковая рейка (>= 960px) -->
    <aside class="rail" aria-label="Навигация кабинета">
      <RouterLink to="/" class="rail-brand">
        <span class="brand-mark" aria-hidden="true">
          <AppIcon name="store" :size="18" />
        </span>
        <span class="brand-copy">
          <span class="brand-name">Платформа мастеров</span>
          <span class="brand-sub">{{ mode === 'master' ? 'Кабинет мастера' : 'Кабинет клиента' }}</span>
        </span>
      </RouterLink>

      <div class="role-switch" role="tablist" aria-label="Режим кабинета">
        <button
          type="button"
          role="tab"
          :aria-selected="mode === 'master'"
          class="role-tab"
          :class="{ 'is-active': mode === 'master' }"
          @click="switchMode('master')"
        >
          Мастер
        </button>
        <button
          type="button"
          role="tab"
          :aria-selected="mode === 'client'"
          class="role-tab"
          :class="{ 'is-active': mode === 'client' }"
          @click="switchMode('client')"
        >
          Клиент
        </button>
      </div>

      <nav class="rail-nav">
        <RouterLink
          v-for="item in navItems"
          :key="item.to"
          :to="item.to"
          class="rail-link"
          :class="{ 'is-active': route.path === item.to }"
        >
          <AppIcon :name="item.icon" :size="18" />
          <span>{{ item.label }}</span>
        </RouterLink>
      </nav>

      <div class="rail-footer">
        <button
          type="button"
          class="rail-theme-btn"
          :aria-label="theme === 'light' ? 'Включить тёмную тему' : 'Включить светлую тему'"
          @click="toggleTheme"
        >
          <AppIcon :name="theme === 'light' ? 'moon' : 'sun'" :size="16" />
          <span>{{ theme === 'light' ? 'Тёмная тема' : 'Светлая тема' }}</span>
        </button>

        <RouterLink
          to="/app/profile"
          class="rail-profile"
          :class="{ 'is-active': route.path === '/app/profile' }"
        >
          <span class="avatar-circle" aria-hidden="true">{{ initials }}</span>
          <span class="profile-meta">
            <span class="profile-name">{{ auth.user?.display_name ?? 'Профиль' }}</span>
            <span class="profile-sub">Профиль и настройки</span>
          </span>
        </RouterLink>
      </div>
    </aside>

    <!-- Мобильная липкая шапка (< 960px) -->
    <header class="mobile-header">
      <div class="mh-left">
        <span class="brand-mark-sm" aria-hidden="true">
          <AppIcon name="store" :size="15" />
        </span>
        <span class="mh-title">{{ mobileTitle || title }}</span>
      </div>
      <div class="mh-actions">
        <RouterLink
          v-if="mode === 'master'"
          to="/app/master/qr"
          class="icon-btn"
          aria-label="Активный QR-код"
        >
          <AppIcon name="qr" :size="18" />
        </RouterLink>
        <button
          type="button"
          class="icon-btn"
          :aria-label="theme === 'light' ? 'Включить тёмную тему' : 'Включить светлую тему'"
          @click="toggleTheme"
        >
          <AppIcon :name="theme === 'light' ? 'moon' : 'sun'" :size="18" />
        </button>
        <RouterLink
          to="/app/profile"
          class="avatar-btn"
          aria-label="Профиль и настройки"
        >
          {{ initials }}
        </RouterLink>
      </div>
    </header>

    <!-- Рабочая область -->
    <main class="workspace">
      <div class="workspace-inner">
        <slot />
      </div>
    </main>

    <!-- Мобильная парящая нижняя капсула (< 960px) -->
    <nav class="mobile-dock" :class="{ 'is-three': navItems.length === 3 }" aria-label="Разделы">
      <RouterLink
        v-for="item in navItems"
        :key="item.to"
        :to="item.to"
        class="dock-item"
        :class="{ 'is-active': route.path === item.to }"
      >
        <AppIcon :name="item.icon" :size="19" />
        <span class="dock-label">{{ item.mobileLabel }}</span>
      </RouterLink>
    </nav>
  </div>
</template>

<script setup lang="ts">
import { computed, onMounted } from 'vue';
import { RouterLink, useRoute, useRouter } from 'vue-router';
import { useAuthStore } from '../../stores/authStore';
import { useRealtimeStore } from '../../stores/realtimeStore';
import { useTheme } from '../theme';
import AppIcon from './AppIcon.vue';

const props = defineProps<{
  title: string;
  mobileTitle?: string;
  mode?: 'master' | 'client';
}>();

const route = useRoute();
const router = useRouter();
const auth = useAuthStore();
const realtime = useRealtimeStore();
const { theme, toggleTheme } = useTheme();

const activeMode = computed<'master' | 'client'>(() => {
  if (props.mode) return props.mode;
  return route.path.startsWith('/app/client') ? 'client' : 'master';
});

const mode = activeMode;

// Канон DESIGN.md: ровно 5 разделов мастера (без каталога модулей) и 3 раздела клиента.
const MASTER_NAV = [
  { to: '/app/master/orders', label: 'Заказы', mobileLabel: 'Заказы', icon: 'orders' },
  { to: '/app/master/showcase', label: 'Витрина', mobileLabel: 'Витрина', icon: 'grid' },
  { to: '/app/master/clients', label: 'Клиенты', mobileLabel: 'Клиенты', icon: 'users' },
  { to: '/app/master/announcements', label: 'Анонсы', mobileLabel: 'Анонсы', icon: 'bell' },
  { to: '/app/master/qr', label: 'QR-коды', mobileLabel: 'QR', icon: 'qr' },
];

const CLIENT_NAV = [
  { to: '/app/client/masters', label: 'Мои мастера', mobileLabel: 'Мои мастера', icon: 'store' },
  { to: '/app/client/orders', label: 'Заказы', mobileLabel: 'Заказы', icon: 'orders' },
  { to: '/app/client/announcements', label: 'Анонсы', mobileLabel: 'Анонсы', icon: 'bell' },
];

const navItems = computed(() => (mode.value === 'master' ? MASTER_NAV : CLIENT_NAV));

const initials = computed(() => {
  const name = auth.user?.display_name?.trim() ?? 'М';
  const parts = name.split(/\s+/).filter(Boolean);
  if (parts.length >= 2) {
    return `${parts[0][0]}${parts[1][0]}`.toUpperCase();
  }
  return name.slice(0, 2).toUpperCase();
});

function switchMode(next: 'master' | 'client') {
  if (next === 'master') {
    router.push('/app/master/showcase');
  } else {
    router.push('/app/client/masters');
  }
}

onMounted(async () => {
  if (!auth.initialized) {
    const ok = await auth.loadSession();
    if (!ok) {
      await router.replace('/login');
      return;
    }
  } else if (!auth.user) {
    await router.replace('/login');
    return;
  }
  realtime.connect();
});
</script>

<style scoped>
.app-shell {
  min-height: 100vh;
  display: flex;
  flex-direction: column;
}

.rail {
  display: none;
}

.mobile-header {
  position: sticky;
  top: 0;
  z-index: 20;
  height: 60px;
  padding: 0 16px;
  background: var(--dock-bg);
  backdrop-filter: blur(18px);
  border-bottom: 1px solid var(--border);
  display: flex;
  align-items: center;
  justify-content: space-between;
  gap: 12px;
}

.mh-left {
  display: flex;
  align-items: center;
  gap: 10px;
  min-width: 0;
}

.brand-mark-sm {
  width: 30px;
  height: 30px;
  border-radius: 9px;
  background: var(--primary);
  color: var(--on-primary);
  display: grid;
  place-items: center;
  flex-shrink: 0;
}

.mh-title {
  font-family: var(--font-display);
  font-size: 17px;
  font-weight: 700;
  letter-spacing: -0.02em;
  white-space: nowrap;
  overflow: hidden;
  text-overflow: ellipsis;
}

.mh-actions {
  display: flex;
  align-items: center;
  gap: 8px;
  flex-shrink: 0;
}

.icon-btn {
  width: 44px;
  height: 44px;
  border-radius: var(--r-s);
  background: var(--surface);
  border: 1px solid var(--border);
  color: var(--ink-2);
  display: grid;
  place-items: center;
}

.avatar-btn {
  width: 44px;
  height: 44px;
  border-radius: var(--r-pill);
  background: var(--primary);
  color: var(--on-primary);
  font-family: var(--font-display);
  font-size: 13px;
  font-weight: 700;
  text-decoration: none;
  display: grid;
  place-items: center;
}

.workspace {
  flex: 1;
  padding: 16px 16px calc(104px + env(safe-area-inset-bottom, 0px));
}

.workspace-inner {
  max-width: 1120px;
  margin: 0 auto;
  display: flex;
  flex-direction: column;
  gap: 18px;
}

.mobile-dock {
  position: fixed;
  left: 12px;
  right: 12px;
  bottom: calc(12px + env(safe-area-inset-bottom, 0px));
  z-index: 30;
  background: var(--dock-bg);
  backdrop-filter: blur(18px);
  border: 1px solid var(--border);
  border-radius: var(--r-xl);
  padding: 6px;
  box-shadow: var(--shadow-dock);
  display: grid;
  grid-template-columns: repeat(5, 1fr);
  gap: 2px;
}

.mobile-dock.is-three {
  grid-template-columns: repeat(3, 1fr);
}

.dock-item {
  min-height: 48px;
  border-radius: 20px;
  display: flex;
  flex-direction: column;
  align-items: center;
  justify-content: center;
  gap: 3px;
  color: var(--ink-3);
  text-decoration: none;
  padding: 4px 2px;
  transition: background-color 140ms ease, color 140ms ease;
}

.dock-item.is-active {
  background: var(--jade-tint);
  color: var(--jade-ink);
}

.dock-label {
  font-size: 11.5px;
  font-weight: 600;
  line-height: 1.15;
  white-space: nowrap;
}

@media (min-width: 960px) {
  .app-shell {
    flex-direction: row;
  }

  .mobile-header,
  .mobile-dock {
    display: none;
  }

  .rail {
    position: sticky;
    top: 0;
    height: 100vh;
    width: 256px;
    flex-shrink: 0;
    background: var(--surface);
    border-right: 1px solid var(--border);
    padding: 20px 16px;
    display: flex;
    flex-direction: column;
    gap: 16px;
  }

  .rail-brand {
    display: flex;
    align-items: center;
    gap: 10px;
    text-decoration: none;
    color: var(--ink);
    padding: 2px 4px;
  }

  .brand-mark {
    width: 36px;
    height: 36px;
    border-radius: 11px;
    background: var(--primary);
    color: var(--on-primary);
    display: grid;
    place-items: center;
    flex-shrink: 0;
  }

  .brand-copy {
    display: flex;
    flex-direction: column;
    min-width: 0;
  }

  .brand-name {
    font-family: var(--font-display);
    font-size: 14.5px;
    font-weight: 700;
    letter-spacing: -0.02em;
    white-space: nowrap;
  }

  .brand-sub {
    font-size: 12px;
    color: var(--ink-3);
  }

  .role-switch {
    display: grid;
    grid-template-columns: 1fr 1fr;
    gap: 4px;
    padding: 4px;
    border-radius: var(--r-s);
    background: var(--surface-muted);
  }

  .role-tab {
    min-height: 44px;
    border-radius: 9px;
    font-size: 13px;
    font-weight: 600;
    color: var(--ink-2);
  }

  .role-tab.is-active {
    background: var(--surface);
    color: var(--ink);
    box-shadow: 0 1px 3px rgba(11, 17, 26, 0.08);
  }

  .rail-nav {
    display: flex;
    flex-direction: column;
    gap: 4px;
    flex: 1;
  }

  .rail-link {
    min-height: 44px;
    padding: 0 12px;
    border-radius: var(--r-s);
    display: flex;
    align-items: center;
    gap: 10px;
    text-decoration: none;
    color: var(--ink-2);
    font-size: 14px;
    font-weight: 600;
  }

  .rail-link:hover {
    background: var(--surface-muted);
    color: var(--ink);
  }

  .rail-link.is-active {
    background: var(--jade-tint);
    color: var(--jade-ink);
  }

  .rail-footer {
    display: flex;
    flex-direction: column;
    gap: 8px;
    padding-top: 12px;
    border-top: 1px solid var(--border);
  }

  .rail-theme-btn {
    min-height: 44px;
    padding: 0 12px;
    border-radius: var(--r-s);
    display: flex;
    align-items: center;
    gap: 10px;
    color: var(--ink-2);
    font-size: 13px;
    font-weight: 600;
  }

  .rail-theme-btn:hover {
    background: var(--surface-muted);
    color: var(--ink);
  }

  .rail-profile {
    min-height: 52px;
    padding: 8px 10px;
    border-radius: var(--r-s);
    display: flex;
    align-items: center;
    gap: 10px;
    text-decoration: none;
    color: var(--ink);
    background: var(--surface-muted);
  }

  .rail-profile.is-active {
    background: var(--jade-tint);
    color: var(--jade-ink);
  }

  .avatar-circle {
    width: 34px;
    height: 34px;
    border-radius: var(--r-pill);
    background: var(--primary);
    color: var(--on-primary);
    font-family: var(--font-display);
    font-size: 12px;
    font-weight: 700;
    display: grid;
    place-items: center;
    flex-shrink: 0;
  }

  .profile-meta {
    display: flex;
    flex-direction: column;
    min-width: 0;
  }

  .profile-name {
    font-size: 13.5px;
    font-weight: 600;
    white-space: nowrap;
    overflow: hidden;
    text-overflow: ellipsis;
  }

  .profile-sub {
    font-size: 12px;
    color: var(--ink-3);
  }

  .workspace {
    padding: 28px 32px 48px;
  }
}
</style>
