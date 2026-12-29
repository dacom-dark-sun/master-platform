import { describe, expect, it, vi } from 'vitest';
import { mount } from '@vue/test-utils';
import LandingPage from './LandingPage.vue';

describe('LandingPage', () => {
  it('renders title, login entry and zero-commission promise', () => {
    vi.stubGlobal(
      'fetch',
      vi.fn().mockResolvedValue({
        ok: true,
        json: async () => ({ status: 'ok', version: '0.1.0', database: 'ok' }),
      })
    );
    const wrapper = mount(LandingPage, {
      global: {
        stubs: {
          RouterLink: { template: '<a><slot /></a>' },
        },
      },
    });
    expect(wrapper.text()).toContain('Платформа мастеров');
    expect(wrapper.text()).toContain('0 %');
    expect(wrapper.text()).toContain('Войти');
  });
});
