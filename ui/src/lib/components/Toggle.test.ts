import { render } from '@testing-library/svelte';
import { describe, expect, it } from 'vitest';
import Toggle from './Toggle.svelte';

describe('Toggle', () => {
  it('draws the on and off tracks differently', () => {
    const off = render(Toggle, { props: { checked: false } });
    expect(off.container.querySelector('.track')).not.toHaveClass('on');
    off.unmount();

    const on = render(Toggle, { props: { checked: true } });
    expect(on.container.querySelector('.track')).toHaveClass('on');
  });
});
