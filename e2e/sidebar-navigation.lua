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

local function open_sidebar()
  device:open_link(base .. "/")
  device:tap_on(menu)
  device:assert_visible({id = "DrawerItemDashboards"})
end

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
  device:tap_on({id = "DrawerItemSettings"})
  device:tap_on({id = "SettingsRow-Appearance"})
  device:tap_on(back)
  device:assert_visible({id = "SettingsIndexScreenHeader"})
  device:tap_on(menu)
  device:assert_visible({id = "DrawerItemSettings"})
end)

run_flow("Settings opened from Account uses Back to return to the open sidebar", function()
  open_sidebar()
  device:tap_on({id = "AppDrawerAccount"})
  device:assert_visible({id = "SettingsIndexScreenHeader"})
  device:tap_on(back)
  device:assert_visible({id = "AppDrawerAccount"})
end)
