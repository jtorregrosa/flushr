import { render, screen } from '@testing-library/svelte';
import { readFileSync } from 'node:fs';
import { resolve } from 'node:path';
import { tick } from 'svelte';
import { afterEach, describe, expect, it, vi } from 'vitest';
import BrandLockup from './BrandLockup.svelte';

type Box = [number, number, number, number];

const box = (node: Element): Box =>
  (['x', 'y', 'width', 'height'] as const).map((key) => Number(node.getAttribute(key))) as Box;

function lockup(): SVGSVGElement {
  return screen.getByRole('img', { name: 'flushr' }) as unknown as SVGSVGElement;
}

afterEach(() => {
  vi.useRealTimers();
  vi.unstubAllGlobals();
});

describe('BrandLockup', () => {
  it('draws the static top-bar file at rest, with the step as its own pixel', () => {
    // Tests run from ui/.
    const file = readFileSync(resolve('../docs/design/brand/lockup-topbar.svg'), 'utf8');
    const rects = [...file.matchAll(/<rect x="(\d+)" y="(\d+)" width="(\d+)" height="(\d+)"/g)].map(
      (match) => match.slice(1).map(Number),
    );
    // The file draws the middle bar and its step as one path; the component splits them.
    expect(file).toContain('<path d="M4,7 L21,7 L21,9 L23,9 L23,12 L4,12 Z"');
    rects.push([4, 7, 17, 5], [21, 9, 2, 3]);

    render(BrandLockup);
    const parts = [...lockup().querySelectorAll('.mark rect:not(.k)')].map(box);
    const key = (part: number[]): string => part.join(',');
    expect(parts.map(key).sort()).toEqual(rects.map(key).sort());
  });

  it('puts the name first and the mark after it, like the file', () => {
    const file = readFileSync(resolve('../docs/design/brand/lockup-topbar.svg'), 'utf8');
    expect(file).toContain('<g shape-rendering="crispEdges" transform="translate(51 0)">');
    expect(file).toContain('<g transform="translate(0 19) scale(0.026 -0.026)">');

    render(BrandLockup);
    expect(lockup().querySelector('.mark')).toHaveAttribute('transform', 'translate(51 0)');
    expect(lockup().querySelector('.name > g')).toHaveAttribute(
      'transform',
      'translate(0 19) scale(0.026 -0.026)',
    );
    expect(lockup()).toHaveAttribute('viewBox', file.match(/viewBox="([^"]+)"/)?.[1]);
  });

  it('splits the middle bar into flush blocks on whole pixels', () => {
    render(BrandLockup);
    const blocks = [...lockup().querySelectorAll('.k')].map(box);
    expect(blocks.every((block) => block.every(Number.isInteger))).toBe(true);
    // Sorted left to right, each block starts where the previous one ends: 4 → 21, no gap.
    const end = blocks
      .map(([x, , width]) => [x, x + width] as const)
      .sort((a, b) => a[0] - b[0])
      .reduce((at, [start, stop]) => (start === at ? stop : Number.NaN), 4);
    expect(end).toBe(21);
  });

  it('orders the four pixels: the step, then the three squares', () => {
    render(BrandLockup);
    const order = [...lockup().querySelectorAll('.s')].map((pixel) =>
      (pixel as SVGElement).style.getPropertyValue('--i'),
    );
    expect(order).toEqual(['0', '1', '2', '3']);
  });

  it('plays Boot first and holds the motion until it ends', async () => {
    vi.useFakeTimers();
    const view = render(BrandLockup, { props: { motion: 'scan' } });
    expect(lockup()).toHaveAttribute('data-motion', 'boot');

    await view.rerender({ motion: 'index' });
    expect(lockup()).toHaveAttribute('data-motion', 'boot');

    vi.advanceTimersByTime(1350);
    await tick();
    expect(lockup()).toHaveAttribute('data-motion', 'index');

    await view.rerender({ motion: 'flush' });
    expect(lockup()).toHaveAttribute('data-motion', 'flush');
    expect(lockup()).toHaveClass('m-flush');
  });

  it('skips Boot when the system asks for reduced motion', async () => {
    vi.stubGlobal('matchMedia', (query: string) => ({ matches: query.includes('reduce') }));
    render(BrandLockup, { props: { motion: 'scan' } });
    await tick();
    expect(lockup()).toHaveAttribute('data-motion', 'scan');
  });

  it('stays one colour and keeps one accessible name', () => {
    render(BrandLockup, { props: { motion: 'flush' } });
    expect(screen.getAllByRole('img')).toHaveLength(1);
    const fills = [lockup(), ...lockup().querySelectorAll('*')]
      .map((node) => node.getAttribute('fill'))
      .filter((fill) => fill !== null);
    expect(fills).toEqual(['currentColor']);
  });
});
