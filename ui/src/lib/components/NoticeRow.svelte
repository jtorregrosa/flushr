<script lang="ts">
  import type { Notice_Serialize } from '../bindings';
  import RiskTag from './RiskTag.svelte';

  let {
    notice,
    onaction,
  }: { notice: Notice_Serialize; onaction?: (notice: Notice_Serialize) => void } = $props();

  const level = $derived(notice.kind === 'admin' ? 'caution' : 'caution');
</script>

<div class="notice" class:admin={notice.kind === 'admin'}>
  <RiskTag tag={notice.tag} {level} />
  <span class="t-body message">{notice.message}</span>
  <span class="spacer"></span>
  {#if notice.action}
    <button class="action t-label" type="button" onclick={() => onaction?.(notice)}>
      {notice.action}
    </button>
  {/if}
</div>

<style>
  .notice {
    display: flex;
    align-items: center;
    gap: var(--space-12);
    min-height: 44px;
    padding: var(--space-8) var(--space-16);
    background: var(--bg-sunken);
  }

  .message {
    color: var(--text-primary);
  }

  .spacer {
    flex: 1;
  }

  .action {
    flex: none;
    min-height: 28px;
    padding: 0 var(--space-8);
    border: 0;
    border-radius: var(--radius-control);
    background: transparent;
    color: var(--text-secondary);
    cursor: pointer;
  }

  .action:hover {
    background: var(--state-hover);
    color: var(--text-primary);
  }
</style>
