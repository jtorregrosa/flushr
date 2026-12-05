import { fireEvent, render } from '@testing-library/svelte';
import { describe, expect, it, vi } from 'vitest';
import Toggle from './Toggle.svelte';

describe('Toggle', () => {
  it('draws the on and off tracks differently', () => {
    const off = render(Toggle, { props: { checked: false } });
    expect(off.container.querySelector('.track')).not.toHaveClass('on');
    off.unmount();

    const on = render(Toggle, { props: { checked: true } });
    expect(on.container.querySelector('.track')).toHaveClass('on');
  });

  // That the row behind it does not see the click is covered by the SourceList tests.
  it('calls its handler when clicked', async () => {
    const onclick = vi.fn();
    const { container } = render(Toggle, { props: { checked: false, onclick } });
    await fireEvent.click(container.querySelector('.hit') as Element);
    expect(onclick).toHaveBeenCalledOnce();
  });
});
