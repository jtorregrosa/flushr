import { expect, test } from '@playwright/test';

test('the Projects row opens its view; the receipt stays and Esc returns', async ({ page }) => {
  await page.goto('/');
  await expect(page.getByText('READY TO FLUSH', { exact: true })).toBeVisible();

  const row = page.getByRole('switch', { name: /^Projects:/ });
  await expect(row).toContainText('3 of 5 projects on');
  await row.getByText('Projects', { exact: true }).click();

  await expect(page.getByText(/^3 of 5 projects are idle for more than 30 days\./)).toBeVisible();
  await expect(page.getByRole('complementary')).toBeVisible();
  // Two ways back: Back in the top bar and ‹ Back at the start of the view's header.
  await expect(page.getByRole('banner').getByRole('button', { name: 'Back' })).toBeVisible();
  const back = page.getByRole('region', { name: 'Projects' }).getByRole('button', { name: 'Back' });
  await expect(back).toBeVisible();

  // Adding an active project raises the receipt total.
  const flush = page.getByRole('complementary').getByRole('button', { name: /Flush/ });
  const before = await flush.textContent();
  await page
    .getByRole('switch', { name: /^flushr:/ })
    .locator('.hit')
    .click();
  await expect(page.getByRole('switch', { name: /^flushr:/ })).toHaveAttribute(
    'aria-checked',
    'true',
  );
  await expect(flush).not.toHaveText(before ?? '');

  // A project opens to its folders; Esc closes it, the next Esc goes back.
  await page
    .getByRole('switch', { name: /^nutria:/ })
    .getByText('nutria')
    .click();
  await expect(page.getByRole('switch', { name: /^api\\\.venv,/ })).toBeVisible();
  await page.getByRole('switch', { name: /^nutria:/ }).focus();
  await page.keyboard.press('Escape');
  await expect(page.getByRole('switch', { name: /^api\\\.venv,/ })).toHaveCount(0);
  await page.keyboard.press('Escape');
  await expect(page.getByText('READY TO FLUSH', { exact: true })).toBeVisible();
  await expect(page.getByRole('switch', { name: /^Projects:/ })).toContainText(
    '4 of 5 projects on',
  );

  // The header's ‹ Back returns too.
  await page
    .getByRole('switch', { name: /^Projects:/ })
    .getByText('Projects', { exact: true })
    .click();
  await back.click();
  await expect(page.getByText('READY TO FLUSH', { exact: true })).toBeVisible();
});
