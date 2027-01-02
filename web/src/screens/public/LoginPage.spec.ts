import { describe, expect, it, vi } from 'vitest';
import { mount } from '@vue/test-utils';
import { createPinia, setActivePinia } from 'pinia';
import LoginPage from './LoginPage.vue';

vi.mock('vue-router', () => ({
  RouterLink: { template: '<a><slot /></a>' },
  useRoute: () => ({ query: {} }),
  useRouter: () => ({ push: vi.fn(), replace: vi.fn() }),
}));

describe('LoginPage (главная страница)', () => {
  it('renders unified login form, 152-FZ consents and OAuth providers', () => {
    setActivePinia(createPinia());
    vi.stubGlobal(
      'fetch',
      vi.fn().mockResolvedValue({
        ok: false,
        status: 401,
        json: async () => ({ error: { code: 'UNAUTHORIZED', message: 'no session' } }),
      })
    );

    const wrapper = mount(LoginPage);
    expect(wrapper.text()).toContain('Платформа мастеров');
    expect(wrapper.text()).toContain('Вход в единый аккаунт');
    expect(wrapper.text()).toContain('Получить одноразовый код');
    expect(wrapper.text()).toContain('152');
    expect(wrapper.text()).toContain('ВКонтакте ID');
    expect(wrapper.text()).toContain('Яндекс ID');
  });
});
