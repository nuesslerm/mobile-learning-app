--[[---
platform: browser
against: export
timeout: 90
focus: true
features: shell, dashboards
---]]
local base = env.base or "http://127.0.0.1:8800/mla-tamagui"
local menu = {text = "^(Open menu|Open app menu|Open drawer)$"}
local back = {text = "^(Go back|Back)$"}
local close = {text = "^Close drawer$"}

local function open_sidebar()
  device:open_link(base .. "/")
  device:tap_on(menu)
  device:assert_visible(close)
end

run_flow("Switching sidebar destinations keeps the menu available on each root", function()
  open_sidebar()
  for _, destination in ipairs({
    {row = "DrawerItemDashboards", screen = "DashboardsIndexScreenHeader"},
    {row = "DrawerItemShowcase", screen = "ShowcaseScreen"},
    {row = "DrawerItemDsGoldenTests", screen = "SkinGallery-index"},
    {row = "DrawerItemCodingAgent", screen = "OrcaHome"},
    {row = "DrawerItemTamil", screen = "TamilLibrary"},
    {row = "DrawerItemHome", screen = "LibraryHomeMenuButton"},
  }) do
    device:tap_on({id = destination.row})
    device:assert_visible({id = destination.screen})
    device:assert_visible(menu, {timeout = 3000})
    device:tap_on(menu)
    device:assert_visible(close)
  end
end)

run_flow("A direct link to DS golden tests can open the sidebar", function()
  device:open_link(base .. "/ds-golden-tests?skin=tamagui")
  device:assert_visible({id = "SkinGallery-index"})
  device:tap_on(menu)
  device:assert_visible(close)
end)

run_flow("A dashboard child returns to a root with a working sidebar menu", function()
  open_sidebar()
  device:tap_on({id = "DrawerItemDashboards"})
  device:tap_on({id = "DashboardsRow-Agents"})
  device:tap_on(back)
  device:assert_visible({id = "DashboardsIndexScreenHeader"})
  device:tap_on(menu)
  device:assert_visible({id = "DrawerItemDashboards"})
end)

run_flow("Settings opened from the sidebar can return to it after visiting Appearance", function()
  open_sidebar()
  device:tap_on({id = "DrawerItemDashboards"})
  device:assert_visible({id = "DashboardsIndexScreenHeader"})
  device:tap_on(menu)
  device:tap_on({id = "DrawerItemSettings"})
  device:tap_on({id = "SettingsRow-Appearance"})
  device:tap_on(back)
  device:assert_visible({id = "SettingsIndexScreenHeader"})
  device:tap_on(menu)
  device:assert_visible(close)
  device:tap_on({id = "DrawerItemDashboards"})
  device:assert_visible({id = "DashboardsIndexScreenHeader"})
end)

run_flow("Settings opened from Account uses Back to return to the open sidebar", function()
  open_sidebar()
  device:tap_on({id = "AppDrawerAccount"})
  device:assert_visible({id = "SettingsIndexScreenHeader"})
  device:tap_on(back)
  device:assert_visible({id = "AppDrawerAccount"})
end)
