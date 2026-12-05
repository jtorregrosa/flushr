import { expect, test } from '@playwright/test';

test('a safe flush runs at once, seals the receipt and scans again', async ({ page }) => {
  await page.goto('/');
  await expect(page.getByText('READY TO FLUSH', { exact: true })).toBeVisible();

  await page.keyboard.press('Control+Enter');

  await expect(page.getByText('Flushing…', { exact: true })).toBeVisible();
  await expect(page.getByRole('button', { name: 'Cancel' })).toBeVisible();
  await expect(page.getByText("Esc to cancel · can't be undone")).toBeVisible();
  await expect(page.locator('.list')).toHaveAttribute('inert', '');

  await expect(page.getByText('Flushed', { exact: true })).toBeVisible({ timeout: 15_000 });
  await expect(page.getByRole('button', { name: 'Scan again' })).toBeVisible();
  await expect(page.getByText(/sealed/)).toBeVisible();

  await page.getByRole('button', { name: 'Scan again' }).click();
  await expect(page.getByText(/READY TO FLUSH|NOTHING TO FLUSH/)).toBeVisible({
    timeout: 15_000,
  });
});

test('Escape cancels a running flush and keeps what was done', async ({ page }) => {
  await page.goto('/');
  await page.keyboard.press('Control+Enter');
  await expect(page.getByText('Flushing…', { exact: true })).toBeVisible();

  await page.keyboard.press('Escape');

  await expect(page.getByText('Flush cancelled', { exact: true })).toBeVisible();
  await expect(page.getByRole('button', { name: 'Scan again' })).toBeVisible();
});

test('Shift+Ctrl+Enter rehearses without deleting', async ({ page }) => {
  await page.goto('/');
  await page.keyboard.press('Shift+Control+Enter');

  await expect(page.getByText('Dry run complete', { exact: true })).toBeVisible({
    timeout: 15_000,
  });
  await expect(page.getByText(/would be freed/).first()).toBeVisible();
});

test('a risky receipt needs a full hold and releasing early does nothing', async ({ page }) => {
  await page.goto('/');
  await page.getByRole('switch', { name: /^System:/ }).focus();
  await page.keyboard.press('Enter');
  await page.getByRole('switch', { name: /Recycle Bin/ }).click();

  const hold = page.getByRole('button', { name: /Hold to flush/ });
  await expect(hold).toBeVisible();

  const box = await hold.boundingBox();
  if (!box) throw new Error('hold button has no box');
  await page.mouse.move(box.x + box.width / 2, box.y + box.height / 2);
  await page.mouse.down();
  await expect(page.getByText('Confirming · release to cancel')).toBeVisible();
  await page.waitForTimeout(400);
  await page.mouse.up();
  await expect(page.getByText('Flushing…', { exact: true })).toHaveCount(0);
  await expect(page.getByText('READY TO FLUSH', { exact: true })).toBeVisible();

  await page.mouse.down();
  await expect(page.getByText('Flushing…', { exact: true })).toBeVisible({ timeout: 4_000 });
  await page.mouse.up();
});

test('type to confirm replaces the hold when the setting says so', async ({ page }) => {
  await page.goto('/?demo=type');
  await page.getByRole('switch', { name: /^System:/ }).focus();
  await page.keyboard.press('Enter');
  await page.getByRole('switch', { name: /Recycle Bin/ }).click();

  await page.getByRole('button', { name: /Flush .*…/ }).click();
  const input = page.getByLabel('Type flush to confirm');
  await expect(input).toBeVisible();
  await input.fill('flus');
  await expect(page.getByRole('button', { name: /^Flush [\d.]+ [KMG]iB$/ })).toBeDisabled();

  await input.fill('flush');
  await input.press('Enter');
  await expect(page.getByText('Flushing…', { exact: true })).toBeVisible();
});

test('a skipped source shows its reason and can be retried', async ({ page }) => {
  await page.goto('/?demo=error');
  await page.keyboard.press('Control+Enter');

  await expect(page.getByText(/Flushed with \d+ errors?/)).toBeVisible({ timeout: 15_000 });
  await expect(page.getByText('skipped').first()).toBeVisible();
  await expect(page.getByText(/Finished with \d+ errors?/)).toBeVisible();

  await page.getByRole('button', { name: /^Retry/ }).click();
  await expect(page.getByText('Flushed', { exact: true })).toBeVisible({ timeout: 15_000 });
});
