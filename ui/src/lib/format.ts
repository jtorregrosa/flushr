/** Units used to print byte sizes; mirrors `flushr_core::Units`. */
export type Units = 'iec' | 'si';

const IEC = ['B', 'KiB', 'MiB', 'GiB', 'TiB', 'PiB', 'EiB'] as const;
const SI = ['B', 'kB', 'MB', 'GB', 'TB', 'PB', 'EB'] as const;

/**
 * Formats a byte count with three significant digits.
 *
 * Display helper only: sizes are computed in Rust, and this must stay in line with
 * `flushr_core::ByteSize`'s formatting.
 */
export function formatBytes(bytes: number, units: Units = 'iec'): string {
  const base = units === 'iec' ? 1024 : 1000;
  const labels = units === 'iec' ? IEC : SI;
  if (bytes < base) return `${bytes} B`;

  let value = bytes;
  let i = 0;
  while (value >= base && i < labels.length - 1) {
    value /= base;
    i++;
  }

  let digits = value >= 100 ? 0 : value >= 10 ? 1 : 2;
  let rounded = Number(value.toFixed(digits));
  if (rounded >= base && i < labels.length - 1) {
    rounded = 1;
    i++;
    digits = 2;
  }
  return `${rounded.toFixed(digits)} ${labels[i]}`;
}
