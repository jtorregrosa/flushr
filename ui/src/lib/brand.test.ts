import { describe, expect, it } from 'vitest';
import { brandMotion } from './brand';

describe('brandMotion', () => {
  it('indexes while a volume is indexed, then scans', () => {
    expect(brandMotion('scanning', { indexing: 'C:' })).toBe('index');
    expect(brandMotion('scanning', { indexing: null })).toBe('scan');
    expect(brandMotion('scanning', null)).toBe('scan');
  });

  it('flushes while a flush runs and settles once it is done', () => {
    expect(brandMotion('flushing', null)).toBe('flush');
    expect(brandMotion('done', null)).toBe('done');
  });

  it('rests otherwise, and before the view loads', () => {
    for (const state of ['idle', 'empty', 'ready', 'error'] as const) {
      expect(brandMotion(state, { indexing: 'C:' })).toBe('rest');
    }
    expect(brandMotion(undefined, undefined)).toBe('rest');
  });
});
