<script lang="ts">
  import type { CleanView } from '../api';
  import Button from './Button.svelte';
  import Segmented from './Segmented.svelte';
  import Select from './Select.svelte';
  import SettingRow from './SettingRow.svelte';

  type Choice = 'yes' | 'no';

  let {
    view,
    error = null,
    onbrowser,
    onsessions,
    onexpert,
    oncontinue,
  }: {
    view: CleanView;
    error?: string | null;
    onbrowser: (id: string) => void;
    onsessions: () => void;
    onexpert: (on: boolean) => void;
    oncontinue: () => void;
  } = $props();

  const first = $derived(view.firstRun);
  const detecting = $derived((first?.browsers.length ?? 0) === 0);
  const browsers = $derived([
    { value: '', label: detecting ? 'Detecting browsers…' : 'No preference' },
    ...(first?.browsers ?? []).map((browser) => ({ value: browser.id, label: browser.label })),
  ]);
  let sessions = $state<Choice>('no');
</script>

{#if first}
  <section class="first-run" aria-label="First run questions">
    {#if error}<p class="error t-body" role="alert">{error}</p>{/if}
    <SettingRow
      title="Which browser do you use most?"
      description="flushr lists it first in the Browsers group."
    >
      <Select
        label="Main browser"
        value={first.mainBrowser}
        options={browsers}
        onchange={onbrowser}
      />
    </SettingRow>
    <SettingRow
      title="Keep you signed in?"
      description="Pick sites whose cookies survive a flush. Opens the same list as Settings."
    >
      <Segmented
        label="Keep you signed in"
        value={sessions}
        options={[
          { value: 'yes', label: 'Yes' },
          { value: 'no', label: 'No' },
        ]}
        onchange={(value) => {
          sessions = value as Choice;
          if (value === 'yes') onsessions();
        }}
      />
    </SettingRow>
    <SettingRow
      title="Show expert options?"
      description="Adds the deep scan and the expert-only options. You can turn it off any time."
      checked={first.expert}
      onchange={onexpert}
    />
    <div class="actions">
      <Button kind="secondary" onclick={oncontinue}>Continue</Button>
    </div>
  </section>
{/if}

<style>
  .first-run {
    display: flex;
    flex-direction: column;
    padding: 0 var(--space-32) var(--space-16);
  }

  .actions {
    display: flex;
    padding-top: var(--space-16);
  }

  .error {
    margin: 0 0 var(--space-8);
    padding: var(--space-8) var(--space-12);
    border: 1px solid var(--risk-danger);
    border-radius: var(--radius-control);
    color: var(--risk-danger);
  }
</style>
