## Why

On a real run the owner found no way back from the Projects view except `Esc`. A *Back* button exists, but it replaces *Settings* at the far right of the top bar, where it reads as one more top-bar entry, not as navigation for the view on screen.

## What Changes

- A *‹ Back* button (chevron-left icon, ghost style) starts the header of each secondary view: before the `PROJECTS` eyebrow in Projects, above the `Settings` heading in the Settings index. It does what `Esc` does.
- The top-bar *Back* stays, so the top bar keeps its single action slot.
- New `chevron-left` icon and `BackButton` component.

## Capabilities

### New Capabilities

(none)

### Modified Capabilities

- `clean-view`: the Projects view header starts with *‹ Back*.
- `settings-view`: the Settings index starts with *‹ Back*.

## Impact

- `ui/src/lib/components/` (`BackButton.svelte`, `Icon.svelte`, `ProjectsPage.svelte`, `SettingsPage.svelte`) and their tests; DESIGN.md. Figma not updated here: the Figwright plugin was not connected (see design.md).
