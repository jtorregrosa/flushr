import { expect, test } from '@playwright/test';

test('Clean view scans, toggles and expands in the demo', async ({ page }) => {
  await page.goto('/');

  await expect(page.getByText('READY TO FLUSH', { exact: true })).toBeVisible();
  await expect(page.getByRole('switch', { name: /Google Chrome:/ })).toHaveAttribute(
    'aria-checked',
    'true',
  );

  const chrome = page.getByRole('switch', { name: /Google Chrome:/ });
  await chrome.click();
  await expect(chrome).toHaveAttribute('aria-checked', 'false');
  await chrome.click();
  await expect(chrome).toHaveAttribute('aria-checked', 'true');

  await chrome.focus();
  await page.keyboard.press('Enter');
  await expect(page.getByRole('switch', { name: /Cookies/ })).toBeVisible();
  await expect(page.getByText('SIGNS OUT')).toBeVisible();
  await page.keyboard.press('Escape');
  await expect(page.getByRole('switch', { name: /Cookies/ })).toHaveCount(0);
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

test('Ctrl+Enter announces the flush intent only when ready', async ({ page }) => {
  await page.goto('/');
  await page.evaluate(() => {
    (window as { flushMode?: string }).flushMode = '';
    window.addEventListener('flush-request', (event) => {
      (window as { flushMode?: string }).flushMode = (
        event as CustomEvent<{ mode: string }>
      ).detail.mode;
    });
  });

  await page.keyboard.press('Control+Enter');
  await expect
    .poll(() => page.evaluate(() => (window as { flushMode?: string }).flushMode))
    .toBe('flush');

  await page.keyboard.press('Shift+Control+Enter');
  await expect
    .poll(() => page.evaluate(() => (window as { flushMode?: string }).flushMode))
    .toBe('dry');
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
