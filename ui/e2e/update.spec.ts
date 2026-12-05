import { expect, test } from '@playwright/test';

test('a found update shows a notice and installs on request only', async ({ page }) => {
  await page.goto('/?demo=update');
  await expect(page.getByText('flushr 0.2.0 is available.')).toBeVisible();
  await expect(page.getByText('UPDATE', { exact: true })).toBeVisible();

  await page.getByRole('button', { name: 'Install and restart' }).click();
  await expect(page.getByText('flushr 0.2.0 is available.')).toHaveCount(0);
});

test('without a newer version there is no update notice', async ({ page }) => {
  await page.goto('/');
  await expect(page.getByText('READY TO FLUSH', { exact: true })).toBeVisible();
  await expect(page.getByRole('button', { name: 'Install and restart' })).toHaveCount(0);
});
