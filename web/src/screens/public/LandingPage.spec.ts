import { describe, expect, it, vi } from 'vitest';
import { mount } from '@vue/test-utils';
import LandingPage from './LandingPage.vue';

describe('LandingPage', () => {
  it('renders title and zero-commission promise', () => {
    vi.stubGlobal(
      'fetch',
      vi.fn().mockResolvedValue({
        ok: true,
        json: async () => ({ status: 'ok', version: '0.1.0', database: 'ok' }),
      })
    );
    const wrapper = mount(LandingPage);
    expect(wrapper.text()).toContain('Платформа мастеров');
    expect(wrapper.text()).toContain('0 %');
  });
});
