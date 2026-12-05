import { expect, test } from '@playwright/test';

const palette = (page: import('@playwright/test').Page) =>
  page.getByRole('dialog', { name: 'Command palette' });

test('Ctrl+K opens the palette on the input; Esc closes it and returns focus', async ({ page }) => {
  await page.goto('/');
  await expect(page.getByText('READY TO FLUSH', { exact: true })).toBeVisible();

  const field = page.getByRole('button', { name: 'Search sources or actions' });
  await field.focus();
  await page.keyboard.press('Control+k');
  await expect(palette(page)).toBeVisible();
  await expect(page.getByRole('combobox')).toBeFocused();

  await page.keyboard.press('Tab');
  await expect(page.getByRole('combobox')).toBeFocused();

  await page.keyboard.press('Escape');
  await expect(palette(page)).toBeHidden();
  await expect(field).toBeFocused();
});

test('clicking the top-bar field opens it and a click on the scrim closes it', async ({ page }) => {
  await page.goto('/');
  await page.getByRole('button', { name: 'Search sources or actions' }).click();
  await expect(palette(page)).toBeVisible();
  await page.mouse.click(10, 10);
  await expect(palette(page)).toBeHidden();
});

test('typing finds a source and Enter reveals its row', async ({ page }) => {
  await page.goto('/');
  await page.keyboard.press('Control+k');
  await page.keyboard.type('recy');
  const result = page.getByRole('option', { name: /Recycle Bin/ });
  await expect(result).toBeVisible();
  await expect(result).toContainText('System');

  await page.keyboard.press('Enter');
  await expect(palette(page)).toBeHidden();
  const row = page.locator('#row-source-system');
  await expect(row).toBeFocused();
  await expect(row).toHaveAttribute('aria-expanded', 'true');
});

test('arrows move the highlight and an action runs: Dry run', async ({ page }) => {
  await page.goto('/');
  await page.keyboard.press('Control+k');
  await page.keyboard.type('dry run');
  const dry = page.getByRole('option', { name: /Dry run/ });
  await expect(dry).toBeVisible();
  for (let press = 0; press < 12; press += 1) {
    if ((await dry.getAttribute('aria-selected')) === 'true') break;
    await page.keyboard.press('ArrowDown');
  }
  await expect(dry).toHaveAttribute('aria-selected', 'true');
  await page.keyboard.press('Enter');
  await expect(page.getByText('Dry run complete', { exact: true })).toBeVisible({
    timeout: 15_000,
  });
});

test('Esc closes the palette without cancelling a running flush', async ({ page }) => {
  await page.goto('/');
  await page.keyboard.press('Control+Enter');
  await expect(page.getByText(/Flushing/).first()).toBeVisible();
  await page.keyboard.press('Control+k');
  await expect(palette(page)).toBeVisible();
  await expect(page.getByRole('option', { name: /Scan again/ })).toHaveCount(0);
  await page.keyboard.press('Escape');
  await expect(palette(page)).toBeHidden();
  await expect(page.getByText('Flushed', { exact: true })).toBeVisible({ timeout: 15_000 });
});

test('from Settings, a source result returns to the Clean view with it expanded', async ({
  page,
}) => {
  await page.goto('/');
  await page.keyboard.press('Control+,');
  await expect(page.getByText('Changes apply as you make them. Esc goes back.')).toBeVisible();

  await page.keyboard.press('Control+k');
  await expect(page.getByRole('option', { name: /Back to the Clean view/ })).toBeVisible();
  await page.keyboard.type('chrome');
  await page.keyboard.press('Enter');

  await expect(page.getByText('READY TO FLUSH', { exact: true })).toBeVisible();
  await expect(page.locator('#row-source-google_chrome')).toBeFocused();
});

test('a risky receipt cannot be flushed from the palette', async ({ page }) => {
  await page.goto('/');
  await page.keyboard.press('Control+k');
  await expect(page.getByRole('option', { name: /Flush selection/ })).toBeVisible();
  await page.keyboard.press('Escape');

  await page.getByRole('switch', { name: /^System:/ }).focus();
  await page.keyboard.press('Enter');
  await page.getByRole('switch', { name: /Recycle Bin/ }).click();
  await page.keyboard.press('Control+k');
  await expect(page.getByRole('option', { name: /Dry run/ })).toBeVisible();
  await expect(page.getByRole('option', { name: /Flush selection/ })).toHaveCount(0);
});
