<script lang="ts">
  /**
   * The 28×16 receipt toggle. The row it sits in owns focus and the keyboard (`Space`), so the
   * toggle itself is never a tab stop. With `onclick` it takes the pointer: a click on it
   * switches, a click on the rest of the row does what the row does (expand a source row).
   * The 24 px hit area overflows the track without changing the layout.
   */
  let { checked, onclick }: { checked: boolean; onclick?: (event: MouseEvent) => void } = $props();

  function click(event: MouseEvent): void {
    if (!onclick) return;
    event.stopPropagation();
    onclick(event);
  }
</script>

<span class="hit" class:interactive={onclick !== undefined} aria-hidden="true" onclick={click}>
  <span class="track" class:on={checked}>
    <span class="knob"></span>
  </span>
</span>

<style>
  .hit {
    display: inline-flex;
    flex: none;
  }

  .hit.interactive {
    margin: -4px;
    padding: 4px;
    cursor: pointer;
  }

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

  /* border-box: 28×16 minus 1 px border and 2 px padding leaves a 22×10 slot. */
  .knob {
    display: block;
    width: 10px;
    height: 10px;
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
