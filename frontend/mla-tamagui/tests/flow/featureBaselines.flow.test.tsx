import { flowSkin, screen, userEvent, waitFor } from '@lib/flow-test-harness';
import { describe, expect, it } from 'vitest';

import { createFixturePorts as createCodingAgentPorts } from '@feature/coding-agent/testing';

import { app } from './app';

// The reviewed look of each feature under each skin: every test's last screen is a golden of its own per skin and theme
// (`wf flow run tests/flow/featureBaselines.flow.test.tsx --goldens --skin tamagui|orca`).
describe(`the features' screens under the ${flowSkin} skin`, () => {
  it.each([
    ['the library home', '/', 'LibraryHome'],
    ['a problem', '/leetcode/two-sum/problem', 'ProblemOpenEditor'],
    ['the editor', '/leetcode/two-sum', 'ConsoleBarRun'],
    ['the Tamil course', '/tamil/alphabet', 'TamilCourseScreen'],
    ['a Tamil letter to write', '/tamil/write/uyir-a', 'TamilWriteScreen'],
    ['the Tamil review', '/tamil/review', 'TamilReviewScreen'],
    ['Settings', '/settings', 'SettingsRow-About'],
    ['Appearance', '/settings/appearance', 'AppearanceSettingsScreen-DesignName'],
    ['the dashboards', '/dashboards', 'DashboardsRow-Infrastructure'],
    ['the infrastructure dashboard', '/dashboards/infra', 'InfraWindowSelectorControl'],
    ['the service report', '/service-report', 'ServiceReportScreen-RefreshButton'],
  ])('Given a build made for the skin, When %s opens, Then its screen is the baseline', async (_name, route, ready) => {
    await app.render(route);

    expect(await screen.findByTestId(ready)).toBeTruthy();
  });

  it('Given the editor, When the console opens, Then the sheet over it is the baseline', async () => {
    const session = await app.render('/leetcode/two-sum');
    await session.editor();

    await userEvent.click(screen.getByTestId('ConsoleBarOpen'));

    expect(await screen.findByTestId('ConsoleSheet')).toBeTruthy();
  });

  it('Given the library home, When the menu button is tapped, Then the open drawer is the baseline', async () => {
    const session = await app.render('/');
    await screen.findByTestId('LibraryHomeMenuButton');

    await session.tap('LibraryHomeMenuButton');

    expect(await screen.findByTestId('AppDrawer')).toBeTruthy();
  });

  it.each([
    ['its home', '/coding-agent'],
    ['a thread', '/coding-agent/fx-thread-fx-basic'],
  ])('Given a paired desktop with threads, When the coding agent opens %s, Then its screen is the baseline', async (_name, route) => {
    await app.render(route, { overrides: { 'coding-agent': createCodingAgentPorts() } });

    await waitFor(() => expect(document.querySelectorAll('[data-testid]').length).toBeGreaterThan(5));
  });
});
