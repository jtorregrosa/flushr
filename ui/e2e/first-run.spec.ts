import { expect, test } from '@playwright/test';

test('the first run shows three questions and goes away on Continue', async ({ page }) => {
  await page.goto('/?demo=firstrun');
  await expect(page.getByText('FIRST RUN', { exact: true })).toBeVisible();
  await expect(page.getByText('Which browser do you use most?')).toBeVisible();
  await expect(page.getByText('Keep you signed in?')).toBeVisible();
  await expect(page.getByText('Show expert options?')).toBeVisible();
  await expect(page.getByRole('region', { name: 'First run questions' })).toBeVisible();

  await page
    .getByRole('combobox', { name: 'Main browser' })
    .selectOption({ label: 'Microsoft Edge' });
  await page.getByRole('switch', { name: 'Show expert options?' }).click();
  await expect(page.getByRole('switch', { name: 'Show expert options?' })).toHaveAttribute(
    'aria-checked',
    'true',
  );

  await page.getByRole('button', { name: 'Continue' }).click();
  await expect(page.getByRole('region', { name: 'First run questions' })).toHaveCount(0);
  await expect(page.getByText('READY TO FLUSH', { exact: true })).toBeVisible();
  const rows = page.getByRole('switch');
  await expect(rows.filter({ hasText: 'Microsoft Edge' }).first()).toBeVisible();
});

test('answering Yes opens the cookie picker in Settings and Back returns to the questions', async ({
  page,
}) => {
  await page.goto('/?demo=firstrun');
  await page.getByRole('radio', { name: 'Yes' }).click();
  await expect(page.getByText('Changes apply as you make them. Esc goes back.')).toBeVisible();
  await expect(page.getByRole('textbox', { name: 'Domain to keep' })).toBeVisible();

  await page.keyboard.press('Escape');
  await page.keyboard.press('Escape');
  await expect(page.getByRole('region', { name: 'First run questions' })).toBeVisible();
});

test('without ?demo=firstrun the questions do not appear', async ({ page }) => {
  await page.goto('/');
  await expect(page.getByText('READY TO FLUSH', { exact: true })).toBeVisible();
  await expect(page.getByRole('region', { name: 'First run questions' })).toHaveCount(0);
});
