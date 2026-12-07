<script lang="ts">
  /** The few line icons the Clean view uses. Decorative: the label lives on the control. */
  type Name =
    | 'search'
    | 'chevron-down'
    | 'chevron-left'
    | 'chevron-right'
    | 'sun-moon'
    | 'x'
    | 'folder'
    | 'file';

  let { name, size = 16 }: { name: Name; size?: number } = $props();
</script>

<svg
  width={size}
  height={size}
  viewBox="0 0 16 16"
  fill="none"
  stroke="currentColor"
  stroke-width="1.5"
  stroke-linecap="round"
  stroke-linejoin="round"
  aria-hidden="true"
>
  {#if name === 'search'}
    <circle cx="7" cy="7" r="4.25" />
    <path d="m10.2 10.2 3.3 3.3" />
  {:else if name === 'chevron-down'}
    <path d="m4 6 4 4 4-4" />
  {:else if name === 'chevron-left'}
    <path d="m10 4-4 4 4 4" />
  {:else if name === 'chevron-right'}
    <path d="m6 4 4 4-4 4" />
  {:else if name === 'x'}
    <path d="m4 4 8 8M12 4l-8 8" />
  {:else if name === 'folder'}
    <path
      d="M2 4.5A1.5 1.5 0 0 1 3.5 3h2.6l1.4 1.5h5A1.5 1.5 0 0 1 14 6v5.5a1.5 1.5 0 0 1-1.5 1.5h-9A1.5 1.5 0 0 1 2 11.5z"
    />
  {:else if name === 'file'}
    <path d="M4 2h5l3 3v8.5a.5.5 0 0 1-.5.5h-7.5a.5.5 0 0 1-.5-.5v-11a.5.5 0 0 1 .5-.5zM9 2v3h3" />
  {:else}
    <circle cx="8" cy="8" r="3" />
    <path
      d="M8 1.5v1.25M8 13.25v1.25M1.5 8h1.25M13.25 8h1.25M3.4 3.4l.9.9M11.7 11.7l.9.9M12.6 3.4l-.9.9M4.3 11.7l-.9.9"
    />
  {/if}
</svg>
