import { expect, test } from '@playwright/test';

test('the Settings button and Ctrl+, open the page; Back and Esc return', async ({ page }) => {
  await page.goto('/');
  await expect(page.getByText('READY TO FLUSH', { exact: true })).toBeVisible();

  await page.getByRole('button', { name: 'Settings' }).click();
  await expect(page.getByText('Changes apply as you make them. Esc goes back.')).toBeVisible();
  await expect(page.getByRole('navigation', { name: 'Settings sections' })).toBeVisible();

  // Back in the top bar returns, and so does ‹ Back above the section index.
  await page.getByRole('banner').getByRole('button', { name: 'Back' }).click();
  await expect(page.getByText('READY TO FLUSH', { exact: true })).toBeVisible();

  await page.getByRole('button', { name: 'Settings' }).click();
  await page
    .getByRole('navigation', { name: 'Settings sections' })
    .getByRole('button', { name: 'Back' })
    .click();
  await expect(page.getByText('READY TO FLUSH', { exact: true })).toBeVisible();

  await page.keyboard.press('Control+,');
  await expect(page.getByText('Changes apply as you make them. Esc goes back.')).toBeVisible();
  await page.keyboard.press('Escape');
  await expect(page.getByText('READY TO FLUSH', { exact: true })).toBeVisible();
});

test('settings apply at once: theme, units and toggles', async ({ page }) => {
  await page.goto('/');
  await page.keyboard.press('Control+,');

  await page.getByRole('radio', { name: 'Ink' }).click();
  await expect(page.locator('html')).toHaveAttribute('data-theme', 'ink');

  await page.getByRole('radio', { name: 'SI' }).click();
  await page.keyboard.press('Escape');
  await expect(page.getByText(/\bGB\b|\bMB\b/).first()).toBeVisible();

  await page.keyboard.press('Control+,');
  const close = page.getByRole('switch', { name: /Close after flushing/ });
  await expect(close).toHaveAttribute('aria-checked', 'false');
  await close.click();
  await expect(close).toHaveAttribute('aria-checked', 'true');
  await expect(page.getByRole('switch', { name: /Expert mode/ })).toHaveCount(0);
});

test('cookies to keep: pick a site, reject a bad domain, remove a site', async ({ page }) => {
  await page.goto('/');
  await page.keyboard.press('Control+,');

  const sites = page.getByRole('list', { name: 'Sites to keep' });
  await expect(sites.getByText('github.com')).toBeVisible();

  await page.getByRole('button', { name: 'Add site' }).click();
  await page.getByRole('button', { name: 'Keep cookies for notion.so' }).click();
  await expect(sites.getByText('notion.so')).toBeVisible();

  await page.getByLabel('Domain to keep').fill('not a domain');
  await page.getByRole('button', { name: 'Add', exact: true }).click();
  await expect(page.getByRole('alert')).toBeVisible();

  await page.getByRole('button', { name: 'Done' }).click();
  await page.getByRole('button', { name: 'Stop keeping cookies for notion.so' }).click();
  await expect(sites.getByText('notion.so')).toHaveCount(0);
});

test('custom locations: add a folder with the picker and remove it', async ({ page }) => {
  await page.goto('/');
  await page.keyboard.press('Control+,');

  const locations = page.getByRole('list', { name: 'Custom locations' });
  await expect(locations.getByText('D:\\Builds\\obj')).toBeVisible();

  await page.getByRole('button', { name: 'Add folder' }).click();
  await expect(locations.getByText('D:\\Projects\\cache')).toBeVisible();

  await page.getByRole('button', { name: 'Remove D:\\Projects\\cache' }).click();
  await expect(locations.getByText('D:\\Projects\\cache')).toHaveCount(0);
});

test('Esc closes the site picker before leaving Settings', async ({ page }) => {
  await page.goto('/');
  await page.keyboard.press('Control+,');
  await page.getByRole('button', { name: 'Add site' }).click();
  await expect(page.getByRole('group', { name: 'Add a site' })).toBeVisible();

  await page.keyboard.press('Escape');
  await expect(page.getByRole('group', { name: 'Add a site' })).toHaveCount(0);
  await expect(page.getByText('Changes apply as you make them. Esc goes back.')).toBeVisible();
});
