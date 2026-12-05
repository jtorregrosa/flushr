import { isTauri } from '@tauri-apps/api/core';
import { getCurrentWindow } from '@tauri-apps/api/window';

/** The caption buttons' view of the window. `null` outside the app (demo, tests). */
export interface WindowControls {
  minimize(): Promise<void>;
  toggleMaximize(): Promise<void>;
  close(): Promise<void>;
  isMaximized(): Promise<boolean>;
  /** Calls `listener` after every resize (maximize and restore included). */
  onResized(listener: () => void): Promise<() => void>;
}

export function windowControls(): WindowControls | null {
  if (!isTauri()) return null;
  const window = getCurrentWindow();
  return {
    minimize: () => window.minimize(),
    toggleMaximize: () => window.toggleMaximize(),
    close: () => window.close(),
    isMaximized: () => window.isMaximized(),
    onResized: (listener) => window.onResized(() => listener()),
  };
}
