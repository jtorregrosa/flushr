import { test } from '@playwright/test';

const out = '../docs/design/screens';

async function theme(page: import('@playwright/test').Page, name: 'Paper' | 'Ink') {
  const button = page.getByRole('button', { name: /^Theme:/ });
  for (let i = 0; i < 3; i++) {
    const label = await button.textContent();
    if (label?.includes(name)) return;
    await button.click();
  }
}

for (const name of ['Paper', 'Ink'] as const) {
  const slug = name.toLowerCase();

  test(`flushing ${slug}`, async ({ page }) => {
    await page.setViewportSize({ width: 1280, height: 800 });
    await page.goto('/');
    await theme(page, name);
    await page.keyboard.press('Control+Enter');
    await page.getByText('Flushing…', { exact: true }).waitFor();
    await page.waitForTimeout(700);
    await page.screenshot({ path: `${out}/flushing-${slug}.png` });
  });

  test(`done ${slug}`, async ({ page }) => {
    await page.setViewportSize({ width: 1280, height: 800 });
    await page.goto('/');
    await theme(page, name);
    await page.keyboard.press('Control+Enter');
    await page.getByText('Flushed', { exact: true }).waitFor({ timeout: 15_000 });
    await page.screenshot({ path: `${out}/done-${slug}.png` });
  });

  test(`error ${slug}`, async ({ page }) => {
    await page.setViewportSize({ width: 1280, height: 800 });
    await page.goto('/?demo=error');
    await theme(page, name);
    await page.keyboard.press('Control+Enter');
    await page.getByText(/Flushed with/).waitFor({ timeout: 15_000 });
    await page.screenshot({ path: `${out}/error-${slug}.png` });
  });
}
