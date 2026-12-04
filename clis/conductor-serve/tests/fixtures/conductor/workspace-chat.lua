-- Given the fixture repository was imported and is visible.
device:assert_visible({text = "conductor-fixture"}, {timeout = 30000})
local selectedWorkspace = "a[data-testid='left-sidebar-workspace-item'][class~='bg-sidebar-accent']"
device:tap_on({text = "Home"})
device:assert_not_visible({css = selectedWorkspace})

-- When a workspace is created from the pinned target branch.
device:tap_on({css = "button[aria-label='Create workspace']"})
device:tap_on({css = "button[aria-label='Target branch']"})
device:tap_on({css = "[role='option'][data-value='fixture-target']"})
local create = {css = "[role='dialog'] button[aria-label='Create']"}
device:tap_on(create)
local tabs = "[role='tablist']:has([aria-label^='Close chat'])"
device:assert_visible({id = "composer-input"}, {timeout = 30000})
device:assert_not_visible(create)
if os.getenv("WF_CONDUCTOR_FIXTURE_ONE_CHAT") == "1" then return end
-- Then a new chat opens in the same workspace and its composer is ready.
device:tap_on({css = tabs .. " button[data-wf-chat-tap-ready]"})
local first = "div.contents:has(> button[role='tab'][aria-label^='Close chat'])"
device:assert_visible({css = tabs .. " " .. first .. " ~ div.contents > button[role='tab'][aria-label^='Close chat']"}, {timeout = 15000})
device:assert_visible({id = "composer-input"})
