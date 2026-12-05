<script lang="ts">
  import type { Status } from '../bindings';
  import Icon from './Icon.svelte';

  let {
    status = { kind: 'busy', message: 'Starting…' },
    units = 'iec',
    theme = 'system',
    oncycle = () => {},
  }: {
    status?: Status;
    units?: string;
    theme?: string;
    oncycle?: () => void;
  } = $props();

  const themeLabel = $derived(theme === 'paper' ? 'Paper' : theme === 'ink' ? 'Ink' : 'System');
</script>

<footer class="statusbar">
  <span class="dot {status.kind}" aria-hidden="true"></span>
  <span class="t-mono-s message" aria-live="polite">{status.message}</span>
  <span class="spacer"></span>
  <span class="t-mono-s units">{units === 'si' ? 'SI units' : 'IEC units'}</span>
  <button
    class="theme"
    type="button"
    aria-label={`Theme: ${themeLabel}. Switch theme`}
    title={`Theme: ${themeLabel}`}
    onclick={oncycle}
  >
    <Icon name="sun-moon" />
    <span class="t-mono-s label">{themeLabel}</span>
  </button>
</footer>

<style>
  .statusbar {
    display: flex;
    align-items: center;
    flex: none;
    gap: var(--space-16);
    height: 28px;
    padding: 0 var(--space-24);
    border-top: 1px solid var(--line-hair);
    background: var(--bg-base);
  }

  .dot {
    flex: none;
    width: 6px;
    height: 6px;
    border-radius: var(--radius-pill);
    background: var(--text-secondary);
  }

  .dot.ready {
    background: var(--state-ok);
  }

  .dot.busy {
    background: var(--risk-caution);
  }

  .dot.error {
    background: var(--risk-danger);
  }

  .message {
    overflow: hidden;
    color: var(--text-secondary);
    text-overflow: ellipsis;
    white-space: nowrap;
  }

  .spacer {
    flex: 1;
  }

  .units {
    flex: none;
    color: var(--text-secondary);
    white-space: nowrap;
  }

  .theme {
    display: inline-flex;
    align-items: center;
    gap: var(--space-8);
    flex: none;
    min-height: 24px;
    padding: 0 var(--space-4);
    border: 0;
    border-radius: var(--radius-control);
    background: transparent;
    color: var(--text-secondary);
    cursor: pointer;
  }

  .theme:hover {
    background: var(--state-hover);
    color: var(--text-primary);
  }

  .label {
    color: inherit;
    white-space: nowrap;
  }
</style>
