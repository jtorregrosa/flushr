<script lang="ts">
  import { tick } from 'svelte';
  import type { ArtifactView, CleanView, ProjectsView, ProjectView } from '../api';
  import type { ViewStore } from '../view.svelte';
  import BackButton from './BackButton.svelte';
  import Button from './Button.svelte';
  import Icon from './Icon.svelte';
  import RiskTag from './RiskTag.svelte';
  import Select from './Select.svelte';
  import Toggle from './Toggle.svelte';

  let { store, projects, view }: { store: ViewStore; projects: ProjectsView; view: CleanView } =
    $props();

  const IDLE_DAYS = [7, 14, 30, 60, 90, 180, 365];
  const idleOptions = $derived(
    [...new Set([...IDLE_DAYS, projects.idleDays])]
      .sort((a, b) => a - b)
      .map((days) => ({ value: String(days), label: `${days} days` })),
  );

  const locked = $derived(
    view.state === 'flushing' || view.state === 'done' || view.state === 'error',
  );
  const busy = $derived(view.state === 'scanning' || view.state === 'flushing');
  const figure = $derived(view.state === 'scanning' ? { value: '—', unit: '' } : projects.total);
  const count = (n: number, noun: string) => `${n} ${noun}${n === 1 ? '' : 's'}`;

  interface Row {
    key: string;
    domId: string;
    project: ProjectView;
    artifact?: ArtifactView;
  }

  const rows = $derived.by(() => {
    const list: Row[] = [];
    for (const group of projects.groups) {
      for (const project of group.projects) {
        list.push({ key: `p:${project.path}`, domId: domId('p', project.path), project });
        if (store.openProject === project.path) {
          for (const artifact of project.artifacts) {
            list.push({
              key: `a:${artifact.path}`,
              domId: domId('a', artifact.path),
              project,
              artifact,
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

  function domId(prefix: string, path: string): string {
    return `row-${prefix}-${path.replace(/[^a-z0-9]+/gi, '-')}`;
  }

  async function focusKey(key: string | undefined): Promise<void> {
    if (!key) return;
    active = key;
    await tick();
    const row = rows.find((candidate) => candidate.key === key);
    if (row) document.getElementById(row.domId)?.focus();
  }

  function choose(row: Row): void {
    if (row.artifact) void store.setArtifact(row.artifact.path, !row.artifact.on);
    else void store.setProject(row.project.path, !row.project.on);
  }

  function onkeydown(event: KeyboardEvent): void {
    if (event.target !== event.currentTarget) return;
    if (event.defaultPrevented || event.ctrlKey || event.metaKey || event.altKey) return;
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
        if (current && !current.artifact) {
          event.preventDefault();
          store.toggleProject(current.project.path);
        }
        break;
      case 'Escape':
        // An open project closes first; the next Esc goes back to the Clean view.
        if (store.openProject) {
          event.preventDefault();
          event.stopPropagation();
          const owner = store.openProject;
          store.toggleProject(owner);
          void focusKey(`p:${owner}`);
        }
        break;
    }
  }
</script>

<section class="page" aria-label="Projects">
  <header class="hero">
    <div class="eyebrow">
      <BackButton onclick={() => void store.closeProjects()} />
      <span class="t-caption label">Projects</span>
      <span class="spacer"></span>
      <span class="t-mono-s meta">
        {projects.scanned ? `${count(projects.projectCount, 'project')} · ` : ''}Esc goes back
      </span>
    </div>
    <div class="figure" class:idle={!projects.scanned}>
      <span class="t-figure-xl value">{figure.value}</span>
      <span class="t-figure-m unit">{figure.unit}</span>
    </div>
    <p class="t-body sentence" aria-live="polite">
      {view.state === 'scanning' ? 'Looking for projects…' : projects.sentence}
    </p>
  </header>

  <div class="controls" inert={locked}>
    <span class="t-caption caption">Look in</span>
    {#if projects.roots.length === 0}
      <span class="t-mono root">{projects.rootsLabel}</span>
    {:else}
      <ul class="roots" aria-label="Folders to look in">
        {#each projects.roots as root (root)}
          <li class="root-item">
            <span class="t-mono root">{root}</span>
            <button
              type="button"
              class="remove"
              aria-label={`Stop looking in ${root}`}
              disabled={busy}
              onclick={() => void store.removeProjectRoot(root)}
            >
              <Icon name="x" />
            </button>
          </li>
        {/each}
      </ul>
    {/if}
    <Button kind="secondary" disabled={busy} onclick={() => void store.pickProjectRoot()}>
      Add folder
    </Button>
    <span class="spacer"></span>
    <span class="t-body caption-body">Idle for more than</span>
    <Select
      label="Idle for more than"
      value={String(projects.idleDays)}
      options={idleOptions}
      onchange={(value) => void store.setProjectIdleDays(Number(value))}
    />
  </div>

  <div class="kinds" role="group" aria-label="Artifact kinds" inert={locked}>
    {#each projects.kinds as kind (kind.id)}
      <button
        type="button"
        class="chip t-label"
        aria-pressed={kind.on}
        title={`${kind.title} · ${count(kind.count, 'folder')} · ${kind.size.text}`}
        onclick={() => void store.setProjectKind(kind.id, !kind.on)}
      >
        {kind.label}
        {#if kind.count > 0}
          <span class="t-mono-s chip-size">{kind.size.text}</span>
        {/if}
      </button>
    {/each}
  </div>

  <div class="list" class:locked inert={locked} aria-busy={busy}>
    {#if !projects.scanned || projects.projectCount === 0}
      <div class="empty">
        <p class="t-body message">
          {view.state === 'scanning' ? 'Looking for projects…' : projects.sentence}
        </p>
      </div>
    {:else}
      {#each projects.groups as group (group.label)}
        <div class="group">
          <span class="swatch" aria-hidden="true"></span>
          <span class="t-caption group-name">{group.label}</span>
          <span class="t-caption group-count">{count(group.projects.length, 'project')}</span>
          <span class="spacer"></span>
          <span class="t-mono-s group-size">
            {(group.selected.bytes ?? 0) > 0
              ? `${group.selected.text} / ${group.available.text}`
              : group.available.text}
          </span>
        </div>
        <div class="rows">
          {#each group.projects as project (project.path)}
            {@const open = store.openProject === project.path}
            <div
              id={domId('p', project.path)}
              class="row project"
              role="switch"
              aria-checked={project.on}
              aria-expanded={open}
              aria-label={`${project.name}: ${project.detail}, ${project.size.text}`}
              tabindex={activeKey === `p:${project.path}` ? 0 : -1}
              title={open ? `Collapse ${project.name}` : `Expand ${project.name}`}
              onclick={() => {
                active = `p:${project.path}`;
                store.toggleProject(project.path);
              }}
              {onkeydown}
              onfocus={() => (active = `p:${project.path}`)}
            >
              <Toggle
                checked={project.on}
                onclick={() => {
                  active = `p:${project.path}`;
                  void store.setProject(project.path, !project.on);
                }}
              />
              <span class="names">
                <span class="t-body name">{project.name}</span>
                <span class="t-body detail">{project.detail}</span>
              </span>
              <span class="leader" aria-hidden="true"></span>
              {#if project.risk}
                <RiskTag tag={project.risk.tag} level={project.risk.level} />
              {/if}
              <span class="t-mono size" class:off={!project.on}>{project.size.text}</span>
              <span class="chevron" aria-hidden="true">
                <Icon name={open ? 'chevron-down' : 'chevron-right'} />
              </span>
            </div>
            {#if open}
              {#each project.artifacts as artifact (artifact.path)}
                <div
                  id={domId('a', artifact.path)}
                  class="row artifact"
                  class:dim={!artifact.kindOn}
                  role="switch"
                  aria-checked={artifact.on}
                  aria-label={`${artifact.name}, ${artifact.size.text}`}
                  tabindex={activeKey === `a:${artifact.path}` ? 0 : -1}
                  title={artifact.kindOn
                    ? artifact.path
                    : `${artifact.path} · its kind is off above`}
                  onclick={() => {
                    active = `a:${artifact.path}`;
                    void store.setArtifact(artifact.path, !artifact.on);
                  }}
                  {onkeydown}
                  onfocus={() => (active = `a:${artifact.path}`)}
                >
                  <Toggle checked={artifact.on} />
                  <span class="t-mono name">{artifact.name}</span>
                  <span class="leader" aria-hidden="true"></span>
                  {#if artifact.risk}
                    <RiskTag tag={artifact.risk.tag} level={artifact.risk.level} />
                  {/if}
                  <span class="t-mono size" class:off={!artifact.on}>{artifact.size.text}</span>
                </div>
              {/each}
            {/if}
          {/each}
        </div>
      {/each}
    {/if}
  </div>
</section>

<style>
  .page {
    display: flex;
    flex-direction: column;
  }

  .hero {
    display: flex;
    flex-direction: column;
    gap: var(--space-12);
    padding: var(--space-24) var(--space-32) var(--space-16);
  }

  .eyebrow {
    display: flex;
    align-items: center;
    gap: var(--space-8);
    min-height: 16px;
  }

  .label {
    color: var(--text-primary);
  }

  .meta {
    color: var(--text-secondary);
    white-space: nowrap;
  }

  .spacer {
    flex: 1;
  }

  .figure {
    display: flex;
    align-items: baseline;
    gap: var(--space-8);
    min-height: 104px;
    white-space: nowrap;
  }

  .value {
    color: var(--text-primary);
  }

  .unit,
  .figure.idle .value {
    color: var(--text-secondary);
  }

  .sentence {
    margin: 0;
    color: var(--text-secondary);
  }

  .controls {
    display: flex;
    flex-wrap: wrap;
    align-items: center;
    gap: var(--space-12);
    padding: 0 var(--space-32) var(--space-12);
  }

  .caption {
    color: var(--text-secondary);
  }

  .caption-body {
    color: var(--text-secondary);
    white-space: nowrap;
  }

  .roots {
    display: flex;
    flex-wrap: wrap;
    gap: var(--space-8);
    margin: 0;
    padding: 0;
    list-style: none;
  }

  .root-item {
    display: inline-flex;
    align-items: center;
  }

  .root {
    color: var(--text-primary);
    overflow-wrap: anywhere;
  }

  .remove {
    display: inline-flex;
    align-items: center;
    justify-content: center;
    min-width: var(--target-min);
    min-height: var(--target-min);
    border: 0;
    border-radius: var(--radius-control);
    background: transparent;
    color: var(--text-secondary);
    cursor: pointer;
  }

  .remove:hover {
    background: var(--state-hover);
    color: var(--text-primary);
  }

  .kinds {
    display: flex;
    flex-wrap: wrap;
    gap: var(--space-8);
    padding: 0 var(--space-32) var(--space-12);
  }

  .chip {
    display: inline-flex;
    align-items: center;
    gap: var(--space-8);
    min-height: 32px;
    padding: 0 var(--space-12);
    border: 1px solid var(--line-hair);
    border-radius: var(--radius-control);
    background: var(--bg-sunken);
    color: var(--text-secondary);
    cursor: pointer;
    white-space: nowrap;
  }

  .chip[aria-pressed='true'] {
    background: var(--bg-raised);
    border-color: var(--line-strong);
    color: var(--text-primary);
  }

  .chip:not([aria-pressed='true']):hover {
    color: var(--text-primary);
  }

  .chip-size {
    color: var(--text-secondary);
  }

  .list {
    display: flex;
    flex-direction: column;
    padding: 0 var(--space-16) var(--space-16);
  }

  .list.locked {
    pointer-events: none;
    user-select: none;
  }

  .group {
    display: flex;
    align-items: center;
    gap: var(--space-8);
    height: 36px;
    padding: var(--space-12) var(--space-40) 0 var(--space-16);
  }

  .swatch {
    flex: none;
    width: 8px;
    height: 8px;
    background: var(--cat-dev);
  }

  .group-name {
    color: var(--text-primary);
    white-space: nowrap;
  }

  .group-count,
  .group-size {
    color: var(--text-secondary);
    white-space: nowrap;
  }

  .rows {
    display: flex;
    flex-direction: column;
  }

  .row {
    display: flex;
    align-items: center;
    gap: var(--space-12);
    border-radius: var(--radius-control);
    cursor: pointer;
    user-select: none;
  }

  .row.project {
    height: var(--row-standard);
    padding: 0 var(--space-12) 0 var(--space-16);
  }

  .row.project:hover {
    background: var(--state-hover);
  }

  .row.artifact {
    height: var(--row-compact);
    padding: 0 var(--space-40) 0 56px;
    background: var(--bg-raised);
  }

  .row.artifact:hover {
    background: color-mix(in srgb, var(--bg-raised) 88%, var(--text-primary));
  }

  .row.artifact.dim {
    opacity: 0.55;
  }

  .names {
    display: flex;
    align-items: baseline;
    gap: var(--space-8);
    min-width: 0;
    overflow: hidden;
  }

  .name {
    color: var(--text-primary);
    white-space: nowrap;
  }

  .detail {
    overflow: hidden;
    color: var(--text-secondary);
    text-overflow: ellipsis;
    white-space: nowrap;
  }

  .leader {
    flex: 1;
    min-width: var(--space-12);
    height: 10px;
    border-bottom: 1px solid var(--line-hair);
  }

  .size {
    flex: none;
    color: var(--text-primary);
    white-space: nowrap;
  }

  .size.off {
    color: var(--text-secondary);
  }

  .chevron {
    display: inline-flex;
    flex: none;
    width: 16px;
    height: 16px;
    color: var(--text-secondary);
  }

  .empty {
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
