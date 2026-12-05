<script lang="ts">
  /**
   * The 28×16 receipt toggle. It is visual only: the row it sits in is the switch,
   * so the whole row is one accessible control and the keyboard stays on the row.
   */
  let { checked }: { checked: boolean } = $props();
</script>

<span class="track" class:on={checked} aria-hidden="true">
  <span class="knob"></span>
</span>

<style>
  .track {
    position: relative;
    display: inline-block;
    flex: none;
    width: 28px;
    height: 16px;
    padding: 2px;
    border: 1px solid var(--line-hair);
    border-radius: var(--radius-pill);
    background: var(--bg-sunken);
    transition:
      background var(--motion-fast) var(--motion-ease),
      border-color var(--motion-fast) var(--motion-ease);
  }

  .knob {
    display: block;
    width: 12px;
    height: 12px;
    border-radius: var(--radius-pill);
    background: var(--text-secondary);
    transform: translateX(0);
    transition:
      transform var(--motion-fast) var(--motion-ease),
      background var(--motion-fast) var(--motion-ease);
  }

  .track.on {
    border-color: var(--line-strong);
    background: var(--line-strong);
  }

  .track.on .knob {
    background: var(--bg-base);
    transform: translateX(12px);
  }
</style>
