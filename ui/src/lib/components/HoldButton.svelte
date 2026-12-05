<script lang="ts">
  import { untrack } from 'svelte';
  import Button from './Button.svelte';
  import KeyHint from './KeyHint.svelte';

  let {
    total,
    mode = 'hold',
    duration = 1500,
    held = false,
    disabled = false,
    phrase = 'flush',
    onconfirm,
    onstate,
  }: {
    total: string;
    mode?: 'hold' | 'type';
    duration?: number;
    held?: boolean;
    disabled?: boolean;
    phrase?: string;
    onconfirm: () => void;
    onstate?: (active: boolean) => void;
  } = $props();

  let elapsed = $state(0);
  let holding = $state(false);
  let typing = $state(false);
  let typed = $state('');
  let timer: ReturnType<typeof setInterval> | undefined;
  let startedAt = 0;

  const reduced =
    typeof matchMedia === 'function' && matchMedia('(prefers-reduced-motion: reduce)').matches;

  const raw = $derived(Math.min(1, elapsed / duration));
  const progress = $derived(reduced ? Math.floor(raw * 4) / 4 : raw);
  const remaining = $derived((Math.max(0, duration - elapsed) / 1000).toFixed(1));
  const matches = $derived(typed.trim().toLowerCase() === phrase);

  function stop(): void {
    if (timer !== undefined) clearInterval(timer);
    timer = undefined;
    holding = false;
    elapsed = 0;
  }

  function begin(): void {
    if (disabled || holding || mode !== 'hold') return;
    holding = true;
    startedAt = performance.now();
    elapsed = 0;
    onstate?.(true);
    timer = setInterval(() => {
      elapsed = performance.now() - startedAt;
      if (elapsed >= duration) {
        stop();
        onstate?.(false);
        onconfirm();
      }
    }, 40);
  }

  function release(): void {
    if (!holding) return;
    stop();
    onstate?.(false);
  }

  function openTyping(): void {
    if (disabled) return;
    typing = true;
    typed = '';
    onstate?.(true);
  }

  function closeTyping(): void {
    typing = false;
    typed = '';
    onstate?.(false);
  }

  function confirmTyped(): void {
    if (!matches) return;
    closeTyping();
    onconfirm();
  }

  function onkeydown(event: KeyboardEvent): void {
    if (mode !== 'hold') return;
    if ((event.key === 'Enter' || event.key === ' ') && !event.repeat) {
      event.preventDefault();
      begin();
    }
  }

  function onkeyup(event: KeyboardEvent): void {
    if (mode === 'hold' && (event.key === 'Enter' || event.key === ' ')) release();
  }

  function oninput(event: KeyboardEvent): void {
    if (event.key === 'Enter') {
      event.preventDefault();
      confirmTyped();
    } else if (event.key === 'Escape') {
      event.preventDefault();
      event.stopPropagation();
      closeTyping();
    }
  }

  $effect(() => {
    const want = held;
    untrack(() => {
      if (want) begin();
      else release();
    });
  });

  $effect(() => () => {
    if (timer !== undefined) clearInterval(timer);
  });
</script>

{#if mode === 'type' && typing}
  <div class="typing">
    <label class="t-mono-s prompt">
      <span>Type “{phrase}” to confirm</span>
      <!-- svelte-ignore a11y_autofocus -->
      <input
        class="t-body"
        autofocus
        autocomplete="off"
        spellcheck="false"
        bind:value={typed}
        onkeydown={oninput}
        aria-label={`Type ${phrase} to confirm`}
      />
    </label>
    <Button kind="danger" disabled={!matches} onclick={confirmTyped}>
      <span>Flush {total}</span>
    </Button>
  </div>
{:else}
  <div
    class="hold"
    role="presentation"
    onpointerdown={begin}
    onpointerup={release}
    onpointerleave={release}
    onpointercancel={release}
    {onkeydown}
    {onkeyup}
  >
    {#if mode === 'hold'}
      <div class="bar" aria-hidden="true">
        <span class="fill" style:width={`${progress * 100}%`}></span>
      </div>
    {/if}
    <Button kind="danger" {disabled} onclick={mode === 'type' ? openTyping : () => undefined}>
      {#if holding}
        <span>Keep holding · {remaining} s</span>
      {:else if mode === 'type'}
        <span>Flush {total}…</span>
      {:else}
        <span>Hold to flush {total}</span>
      {/if}
      <span class="shortcut"><KeyHint label="Ctrl ⏎" inherit /></span>
    </Button>
  </div>
{/if}

<style>
  .hold,
  .typing {
    display: flex;
    flex-direction: column;
    gap: var(--space-8);
  }

  .hold {
    touch-action: none;
    user-select: none;
  }

  .bar {
    height: 4px;
    background: var(--bg-sunken);
  }

  .fill {
    display: block;
    height: 100%;
    background: var(--risk-danger);
  }

  .prompt {
    display: flex;
    flex-direction: column;
    gap: var(--space-4);
    color: var(--text-secondary);
  }

  input {
    padding: var(--space-8) var(--space-12);
    color: var(--text-primary);
    background: var(--bg-base);
    border: 1px solid var(--line-strong);
    border-radius: var(--radius-control);
  }

  input:focus-visible {
    outline: 2px solid var(--risk-danger);
    outline-offset: 1px;
  }

  .shortcut {
    display: inline-flex;
    margin-left: var(--space-4);
  }
</style>
