import { describe, expect, it } from 'vitest';
import { formatBytes } from './format';

describe('formatBytes', () => {
  it('prints counts below one unit as bytes', () => {
    expect(formatBytes(0)).toBe('0 B');
    expect(formatBytes(1023)).toBe('1023 B');
  });

  it('uses three significant digits', () => {
    expect(formatBytes(1536)).toBe('1.50 KiB');
    expect(formatBytes(1_331_439_861)).toBe('1.24 GiB');
    expect(formatBytes(1_240_000_000, 'si')).toBe('1.24 GB');
  });

  it('carries rounding into the next unit', () => {
    expect(formatBytes(1024 * 1024 - 1)).toBe('1.00 MiB');
  });
});
