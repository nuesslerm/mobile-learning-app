--[[---
platform: browser
against: export
timeout: 900
units: skin=tamagui; skin=orca
focus: true
features: *
---]]
-- The skin gallery (issue #106): every entry of the skin contract with fixed props, drawn by each skin in light and dark. A golden per
-- section pins both looks, so a change to one skin shows up as that skin's diff and nothing else. The skin is chosen where a person
-- chooses it (Settings, Appearance, Design); the gallery route pins the scheme. Waits are on elements and on bounds that hold still.
-- wf test run skin-gallery   (wf browser test e2e/skin-gallery.lua --env base=http://127.0.0.1:8800/mla-tamagui)
local base = env.base or "http://127.0.0.1:8800/mla-tamagui"

local SECTIONS = {
  "settings", "home", "unpaired", "onboarding", "pairing", "chat", "suggestions", "workspaces", "source-control", "tab-controls", "layout", "controls", "chat-settings",
  "sheet-home-actions", "sheet-new-tab", "sheet-session-tabs", "sheet-composer-options",
  "sheet-workspace-actions", "sheet-workspace-options", "sheet-plain", "sheet-options", "image-viewer", "icons", "more-controls", "surfaces", "lists", "text-surfaces", "overlay-sheet", "overlay-page", "overlay-alert", "overlay-content", "chrome", "charts",
}
-- Not here: "more-charts". The Tamagui skin's stacked and time-series charts draw through Skia, which the web build loads only on the
-- screens that ask for it; a flow test draws that section under both skins, and its look is baselined on a device.
-- These focus a field, which raises the keyboard, and the browser frame keeps it up for every later page: they run last.
local WITH_KEYBOARD = { "search", "sheet-pairing-code", "overlay-prompt" }

-- A sheet slides in: the screen is ready when five points across it show the same colours three looks in a row.
local function settled()
  local screen = device:get_device_state("screen")
  local last, steady = nil, 0
  device:extended_wait_until{condition=function()
    local seen = {}
    for _, at in ipairs({{.5, .2}, {.5, .5}, {.2, .7}, {.8, .7}, {.5, .9}}) do
      local p = device:get_pixel(("%d,%d"):format(math.floor(screen.width * at[1]), math.floor(screen.height * at[2])))
      seen[#seen + 1] = ("%d.%d.%d"):format(p.r, p.g, p.b)
    end
    local now = table.concat(seen, " ")
    steady = now == last and steady + 1 or 0
    last = now
    return steady >= 2
  end, timeout=15000, interval=150, label='the screen holds still'}
end

local function choose_skin(skin)
  device:open_link(base .. "/settings/appearance")
  device:assert_visible({id='AppearanceSettingsScreen-DesignControl-' .. skin}, {timeout=60000})
  settled()
  device:tap_on({id='AppearanceSettingsScreen-DesignControl-' .. skin})
end

local function capture(skin, sections)
  run_flow("Given the " .. skin .. " skin is chosen in Settings", function() choose_skin(skin) end)
  for _, scheme in ipairs({"light", "dark"}) do
    for _, section in ipairs(sections) do
      run_flow(("When the %s section opens in %s, then the %s skin draws it as its golden"):format(section, scheme, skin), function()
        device:open_link(("%s/gallery?section=%s&scheme=%s"):format(base, section, scheme))
        device:assert_visible({id='SkinGallery-' .. section}, {timeout=60000})
        settled()
        -- recorded on macOS, replayed on the Linux runners: a screen of large text differs by a little over the default 5 % there
        device:assert_screenshot(("gallery-%s-%s-%s"):format(skin, scheme, section), {threshold_percentage=92})
      end)
    end
  end
end

-- The session header opens its file explorer itself: no prop shows it, so this one is reached the way a person reaches it.
local function capture_explorer(skin)
  for _, scheme in ipairs({"light", "dark"}) do
    run_flow(("When the session's file explorer opens in %s, then the %s skin draws it as its golden"):format(scheme, skin), function()
      device:open_link(("%s/gallery?section=chat&scheme=%s"):format(base, scheme))
      device:assert_visible({id='SkinGallery-chat'}, {timeout=60000})
      device:tap_on({css='[aria-label="More actions"]'})
      device:tap_on({css='[aria-label="File explorer"]'})
      device:assert_visible({text='package.json'}, {timeout=15000})
      settled()
      device:assert_screenshot(("gallery-%s-%s-sheet-session-files"):format(skin, scheme), {threshold_percentage=92})
    end)
  end
end

-- One unit per skin: the two together took 835 s of the 900 a run has on a hosted runner, and passed that once.
local skins = env.skin and {env.skin} or {"tamagui", "orca"}
for _, skin in ipairs(skins) do
  capture(skin, SECTIONS)
  capture_explorer(skin)
end
for _, skin in ipairs(skins) do capture(skin, WITH_KEYBOARD) end
