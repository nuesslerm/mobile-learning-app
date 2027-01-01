import { SkinRoot } from '@feature/shell';
import * as pickerLayout from '@feature/shell/multiLayout';
import * as pickerUi from '@feature/shell/multiUi';
import { act, createFlowApp, screen } from '@lib/flow-test-harness';
import * as orcaLayout from '@lib/orca-skin/layout';
import * as orcaUi from '@lib/orca-skin/ui';
import * as rnLayout from '@lib/rn-skin/layout';
import * as rnUi from '@lib/rn-skin/ui';
import * as shadcnLayout from '@lib/shadcn-skin/layout';
import * as shadcnUi from '@lib/shadcn-skin/ui';
import { ActiveSkinThemeProvider, AppearancePreferenceContextProvider, SkinThemeBoundary, resetSkinSelection, useSkinTheme, type Skin } from '@lib/skin';
import type { ComponentType, ReactNode } from 'react';
import { afterEach, describe, expect, it } from 'vitest';

type Build = {
  ui: Pick<Skin, 'HomeTabHeader' | 'ScreenHeader'> & Record<'RootProvider' | 'ThemeProvider', ComponentType<{ children: ReactNode }>>;
  layout: Pick<typeof pickerLayout, 'Row' | 'Stack' | 'Text'>;
};

const picker: Build = { ui: pickerUi, layout: pickerLayout };
const OWN: Record<'orca' | 'rn' | 'shadcn', Build> = {
  orca: { ui: orcaUi, layout: orcaLayout },
  rn: { ui: rnUi, layout: rnLayout },
  shadcn: { ui: shadcnUi, layout: shadcnLayout },
};

let build = picker;
let preference: 'dark' | 'light' = 'dark';

function Theme() {
  return <output data-testid="Theme">{JSON.stringify(useSkinTheme())}</output>;
}

function PageRoute() {
  const { ui, layout } = build;
  return (
    <ui.RootProvider>
      <AppearancePreferenceContextProvider value={{ preference, select: () => undefined }}>
        <SkinRoot>
          <ActiveSkinThemeProvider value={ui.ThemeProvider}>
            <SkinThemeBoundary>
              <layout.Stack fill surface="base" testID="Page">
                <ui.ScreenHeader title="Library" subtitle="Two courses" testID="Header" />
                <ui.HomeTabHeader title="Home" />
                <layout.Row surface="raised" radius="lg" bordered padding="md" gap="sm" testID="Row">
                  <layout.Text testID="Label">Course</layout.Text>
                </layout.Row>
                <layout.Stack surface="group" radius="md" distribute="between" testID="Group" />
                <Theme />
              </layout.Stack>
            </SkinThemeBoundary>
          </ActiveSkinThemeProvider>
        </SkinRoot>
      </AppearancePreferenceContextProvider>
    </ui.RootProvider>
  );
}

const app = createFlowApp({ routes: { './page.tsx': { default: PageRoute } }, routesRoot: './' });

const BOX_STYLES = ['backgroundColor', 'borderColor', 'borderWidth', 'padding', 'gap', 'flexDirection', 'flexGrow', 'flexShrink', 'flexBasis', 'justifyContent'] as const;

async function look(shown: Build) {
  build = shown;
  const session = await app.render('/page');
  const box = (testID: string) => {
    const { style } = screen.getByTestId(testID);
    // react-native-web writes a radius corner by corner, Tamagui as one value.
    const radius = style.borderRadius || style.borderTopLeftRadius;
    return { radius, ...Object.fromEntries(BOX_STYLES.map((name) => [name, style[name]])) };
  };
  const seen = {
    theme: JSON.parse(screen.getByTestId('Theme').textContent ?? '') as unknown,
    boxes: { page: box('Page'), row: box('Row'), group: box('Group') },
    header: screen.getByTestId('Header').outerHTML,
    homeHeader: screen.getByText('Home').parentElement?.outerHTML,
    label: screen.getByTestId('Label').outerHTML,
  };
  session.unmount();
  return seen;
}

afterEach(() => act(() => resetSkinSelection()));

describe.each(['orca', 'rn', 'shadcn'] as const)('The build with the skin picker, showing %s', (skin) => {
  it.each(['dark', 'light'] as const)('Given a %s page, when it renders, then its theme, boxes, headers and text are those of the build made for that skin', async (scheme) => {
    preference = scheme;
    resetSkinSelection(skin);
    const own = await look(OWN[skin]);
    resetSkinSelection(skin);

    expect(await look(picker)).toEqual(own);
  });
});
