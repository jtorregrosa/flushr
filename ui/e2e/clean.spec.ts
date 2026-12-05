import { expect, test } from '@playwright/test';

test('Clean view scans, toggles and expands in the demo', async ({ page }) => {
  await page.goto('/');

  await expect(page.getByText('READY TO FLUSH', { exact: true })).toBeVisible();
  await expect(page.getByRole('switch', { name: /Google Chrome:/ })).toHaveAttribute(
    'aria-checked',
    'true',
  );

  const chrome = page.getByRole('switch', { name: /Google Chrome:/ });
  // Only the toggle switches; a click on the rest of the row expands it.
  const toggle = chrome.locator('.hit');
  await toggle.click();
  await expect(chrome).toHaveAttribute('aria-checked', 'false');
  await toggle.click();
  await expect(chrome).toHaveAttribute('aria-checked', 'true');

  await chrome.getByText('Google Chrome', { exact: true }).click();
  await expect(page.getByRole('switch', { name: /Cookies/ })).toBeVisible();
  await expect(chrome).toHaveAttribute('aria-checked', 'true');
  await chrome.getByText('Google Chrome', { exact: true }).click();
  await expect(page.getByRole('switch', { name: /Cookies/ })).toHaveCount(0);

  await chrome.focus();
  await page.keyboard.press('Enter');
  await expect(page.getByRole('switch', { name: /Cookies/ })).toBeVisible();
  await expect(page.getByText('SIGNS OUT')).toBeVisible();
  await page.keyboard.press('Escape');
  await expect(page.getByRole('switch', { name: /Cookies/ })).toHaveCount(0);
});

test('the idle view waits for the owner to scan', async ({ page }) => {
  await page.goto('/?demo=idle');

  await expect(page.getByText('NOT SCANNED', { exact: true })).toBeVisible();
  await expect(page.getByText('Ready · not scanned')).toBeVisible();

  // Sources and their toggles are there before the first scan, so the owner picks first.
  const chrome = page.getByRole('switch', { name: /Google Chrome:/ });
  await expect(chrome).toHaveAttribute('aria-checked', 'true');
  await chrome.locator('.hit').click();
  await expect(chrome).toHaveAttribute('aria-checked', 'false');
  await page.getByRole('complementary').getByRole('button', { name: 'Scan', exact: true }).click();
  await expect(page.getByText('READY TO FLUSH', { exact: true })).toBeVisible();
});

test('the theme toggle goes System → Paper → Ink and saves', async ({ page }) => {
  await page.goto('/');

  const theme = page.getByRole('button', { name: /^Theme:/ });
  await theme.click();
  await expect(page.locator('html')).toHaveAttribute('data-theme', 'paper');
  await expect(page.getByText('Paper', { exact: true })).toBeVisible();

  await theme.click();
  await expect(page.locator('html')).toHaveAttribute('data-theme', 'ink');
  await expect(page.getByText('Ink', { exact: true })).toBeVisible();
});

test('the empty state disables flushing', async ({ page }) => {
  await page.goto('/?demo=empty');

  await expect(page.getByText('NOTHING TO FLUSH', { exact: true })).toBeVisible();
  await expect(page.getByRole('button', { name: /Flush/ })).toBeDisabled();
  await expect(page.getByText('Nothing to flush. Switch a source on to add it.')).toBeVisible();
});

test('the scanning state finishes into the ready view', async ({ page }) => {
  await page.goto('/?demo=scanning');

  await expect(page.getByText('SCANNING', { exact: true })).toBeVisible();
  await expect(page.getByRole('button', { name: /Flush/ })).toBeDisabled();
  // Progress is drawn as it arrives: where the scan is, and the counts so far.
  await expect(page.getByText(/^Reading .+ · .+ — [\d,]+ files? so far\.$/)).toBeVisible();
  await expect(page.getByText(/^Scanning · [1-9]\d* of \d+ options/)).toBeVisible();
  await expect(page.getByLabel('Scanning', { exact: true })).toHaveCount(1);
  await expect(page.getByText('READY TO FLUSH', { exact: true })).toBeVisible({ timeout: 15_000 });
  await expect(page.getByRole('button', { name: /Flush/ })).toBeEnabled();
});

test('reduced motion leaves no transitions behind', async ({ page }) => {
  await page.emulateMedia({ reducedMotion: 'reduce' });
  await page.goto('/');

  const durations = await page
    .locator('.track')
    .first()
    .evaluate((element) => {
      const style = getComputedStyle(element);
      return [style.transitionDuration, style.animationDuration];
    });

  for (const duration of durations) {
    expect(parseFloat(duration)).toBeLessThanOrEqual(0.01);
  }
});
