import { expect, test, type Page } from '@playwright/test';

const ENTITIES = [
  'line_f64',
  'ramp_i32',
  'image_f32',
  'cube_u16',
  'big_i64',
  'big_u64',
  'scalar_f64',
  'strings_fixed',
  'strings_vlen',
  'compound',
  'enum_u8',
  'bool',
  'complex',
];

function collectErrors(page: Page): string[] {
  const errors: string[] = [];
  page.on('pageerror', (err) => errors.push(err.message));
  page.on('console', (msg) => msg.type() === 'error' && errors.push(msg.text()));
  return errors;
}

async function openSample(page: Page) {
  await page.goto('/');
  await page.getByRole('button', { name: 'Try a sample file' }).click();
  await expect(page.getByRole('treeitem', { name: 'line_f64' })).toBeVisible();
}

test('every sample dataset renders without errors', async ({ page }) => {
  const errors = collectErrors(page);
  await openSample(page);

  for (const name of ENTITIES) {
    await page.getByRole('treeitem', { name }).click();
    await expect(page.getByRole('treeitem', { name, selected: true })).toBeVisible();
    await expect(page.getByText(/error|not supported/i)).toHaveCount(0);
  }
  expect(errors).toEqual([]);
});

test('nested groups and NeXus default plot', async ({ page }) => {
  const errors = collectErrors(page);
  await openSample(page);

  await page.getByRole('treeitem', { name: 'nested' }).click();
  await page.getByRole('treeitem', { name: 'deeper' }).click();
  await page.getByRole('treeitem', { name: 'leaf' }).click();
  await page.getByRole('treeitem', { name: 'entry' }).click();
  await expect(page.getByRole('tab', { name: 'NX Line' })).toBeVisible();
  expect(errors).toEqual([]);
});

test('switching engines keeps the file open', async ({ page }) => {
  const errors = collectErrors(page);
  await openSample(page);

  const select = page.getByLabel('Engine');
  const other = await select.locator('option:not([disabled])').evaluateAll((opts) =>
    opts.map((o) => (o as HTMLOptionElement).value),
  );
  for (const channel of other.reverse()) {
    await select.selectOption(channel);
    await page.getByRole('treeitem', { name: 'cube_u16' }).click();
    await expect(page.getByText(/error/i)).toHaveCount(0);
  }
  expect(errors).toEqual([]);
});
