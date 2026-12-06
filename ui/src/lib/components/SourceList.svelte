<script lang="ts">
  import { tick } from 'svelte';
  import type { CleanView, OptionView, SourceView } from '../api';
  import type { CategoryView } from '../bindings';
  import Button from './Button.svelte';
  import GroupHeader from './GroupHeader.svelte';
  import OptionLine from './OptionLine.svelte';
  import SourceLine from './SourceLine.svelte';

  let {
    view,
    expanded,
    ontoggleSource,
    ontoggleOption,
    onexpand,
    ondrill = () => {},
    onrescan,
    locked = false,
  }: {
    view: CleanView;
    expanded: string | null;
    ontoggleSource: (source: string, on: boolean) => void;
    ontoggleOption: (source: string, option: string, on: boolean) => void;
    onexpand: (source: string) => void;
    /** Opens the view of a drill-down row (Projects). */
    ondrill?: (source: string) => void;
    onrescan: () => void;
    locked?: boolean;
  } = $props();

  interface Group {
    category: CategoryView;
    sources: SourceView[];
  }

  interface Row {
    key: string;
    domId: string;
    kind: 'source' | 'option';
    source: SourceView;
    option?: OptionView;
  }

  const groups = $derived<Group[]>(
    view.categories
      .map((category) => ({
        category,
        sources: view.sources.filter((source) => source.category === category.category),
      }))
      .filter((group) => group.sources.length > 0),
  );

  const rows = $derived.by(() => {
    const list: Row[] = [];
    for (const group of groups) {
      for (const source of group.sources) {
        list.push({
          key: `source:${source.id}`,
          domId: `row-source-${source.id}`,
          kind: 'source',
          source,
        });
        if (expanded === source.id && !source.drill) {
          for (const option of source.options) {
            list.push({
              key: `option:${source.id}:${option.id}`,
              domId: `row-option-${source.id}-${option.id}`,
              kind: 'option',
              source,
              option,
            });
          }
        }
      }
    }
    return list;
  });

  let active = $state<string | null>(null);
  const activeKey = $derived(
    rows.some((row) => row.key === active) ? active : (rows[0]?.key ?? null),
  );

  async function focusKey(key: string | undefined): Promise<void> {
    if (!key) return;
    active = key;
    await tick();
    const row = rows.find((candidate) => candidate.key === key);
    if (row) document.getElementById(row.domId)?.focus();
  }

  function choose(row: Row): void {
    if (row.kind === 'source') {
      ontoggleSource(row.source.id, !row.source.on);
    } else if (row.option?.supported) {
      ontoggleOption(row.source.id, row.option.id, !row.option.on);
    }
  }

  function onkeydown(event: KeyboardEvent): void {
    if (event.target !== event.currentTarget) return;
    if (event.defaultPrevented || event.ctrlKey || event.metaKey || event.altKey) return;
    if (rows.length === 0) return;

    const index = rows.findIndex((row) => row.key === activeKey);
    const current = rows[index];

    switch (event.key) {
      case 'ArrowDown':
        event.preventDefault();
        void focusKey(rows[Math.min(rows.length - 1, index + 1)]?.key);
        break;
      case 'ArrowUp':
        event.preventDefault();
        void focusKey(rows[Math.max(0, index - 1)]?.key);
        break;
      case 'Home':
        event.preventDefault();
        void focusKey(rows[0]?.key);
        break;
      case 'End':
        event.preventDefault();
        void focusKey(rows[rows.length - 1]?.key);
        break;
      case ' ':
      case 'Spacebar':
        event.preventDefault();
        if (current && !event.repeat) choose(current);
        break;
      case 'Enter':
        if (current?.kind === 'source') {
          event.preventDefault();
          if (current.source.drill) ondrill(current.source.id);
          else onexpand(current.source.id);
        }
        break;
      case 'Escape':
        if (expanded) {
          event.preventDefault();
          const owner = expanded;
          onexpand(owner);
          void focusKey(`source:${owner}`);
        }
        break;
    }
  }
</script>

<div
  class="list"
  class:locked
  inert={locked}
  aria-busy={view.state === 'scanning' || view.state === 'flushing'}
>
  {#if view.sources.length === 0}
    <div class="empty">
      <p class="t-body message">
        {view.state === 'scanning'
          ? 'Measuring what can go…'
          : view.state === 'idle'
            ? 'Looking for installed apps…'
            : 'Nothing was found to flush.'}
      </p>
      {#if view.state !== 'scanning' && view.state !== 'idle'}
        <Button kind="secondary" onclick={onrescan}>Scan again</Button>
      {/if}
    </div>
  {:else}
    {#each groups as group (group.category.category)}
      <GroupHeader category={group.category} />
      <div class="rows">
        {#each group.sources as source (source.id)}
          <SourceLine
            {source}
            reading={view.state === 'scanning' && view.progress?.source === source.id}
            expanded={expanded === source.id && !source.drill}
            tabIndex={activeKey === `source:${source.id}` ? 0 : -1}
            domId={`row-source-${source.id}`}
            {onkeydown}
            onactivate={() => {
              active = `source:${source.id}`;
            }}
            ontoggle={() => ontoggleSource(source.id, !source.on)}
            onexpand={() => (source.drill ? ondrill(source.id) : onexpand(source.id))}
          />
          {#if expanded === source.id && !source.drill}
            {#each source.options as option (option.id)}
              <OptionLine
                {option}
                tabIndex={activeKey === `option:${source.id}:${option.id}` ? 0 : -1}
                domId={`row-option-${source.id}-${option.id}`}
                {onkeydown}
                onactivate={() => {
                  active = `option:${source.id}:${option.id}`;
                }}
                ontoggle={() => ontoggleOption(source.id, option.id, !option.on)}
              />
            {/each}
          {/if}
        {/each}
      </div>
    {/each}
  {/if}
</div>

<style>
  .list {
    display: flex;
    flex-direction: column;
    padding: 0 var(--space-16) var(--space-16);
  }

  .list.locked {
    pointer-events: none;
    user-select: none;
  }

  .rows {
    display: flex;
    flex-direction: column;
  }

  .empty {
    display: flex;
    align-items: center;
    gap: var(--space-16);
    margin: var(--space-8) 0;
    padding: var(--space-24);
    border: 1px solid var(--line-hair);
    border-radius: var(--radius-control);
  }

  .message {
    margin: 0;
    color: var(--text-secondary);
  }
</style>
