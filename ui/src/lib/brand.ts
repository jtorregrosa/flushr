import type { CleanView, Progress } from './api';

/**
 * What the top-bar lockup plays. `boot` is not chosen here: the lockup plays it once when it
 * mounts and holds the motion chosen here until it ends.
 */
export type BrandMotion = 'rest' | 'boot' | 'index' | 'scan' | 'flush' | 'done';

/** The motion for the app's activity: indexing, scanning, flushing, a finished flush, or rest. */
export function brandMotion(
  state: CleanView['state'] | undefined,
  progress: Pick<Progress, 'indexing'> | null | undefined,
): BrandMotion {
  switch (state) {
    case 'scanning':
      return progress?.indexing ? 'index' : 'scan';
    case 'flushing':
      return 'flush';
    case 'done':
      return 'done';
    default:
      return 'rest';
  }
}
