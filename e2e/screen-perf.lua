local screens = {
  home = {
    route = "/",
    ready = {id="LibraryHomeMenuButton"},
    relaunch_on_prepare = true,
    enter = function(show)
      device:tap_on({id="LibraryCategory-Algorithms"})
      show({id="AlgorithmsSearch"})
    end,
    leave = function(show)
      device:tap_on({text="(?:Go )?Back"})
      show({id="LibraryHomeMenuButton"})
    end,
  },
  ["leetcode-collection"] = {
    route = "/leetcode/library/collection",
    ready = {id="AlgorithmsSearch"},
    cycle_route = "/leetcode/settings",
    cycle_ready = {id="LeetcodeListSettingsScreen"},
  },
  ["leetcode-editor"] = {
    route = "/leetcode/two-sum",
    ready = {id="ConsoleBarRun"},
    cycle_route = "/leetcode/settings",
    cycle_ready = {id="LeetcodeListSettingsScreen"},
  },
  ["leetcode-settings"] = {
    route = "/leetcode/settings",
    ready = {id="LeetcodeListSettingsScreen"},
    cycle_route = "/leetcode/library/collection",
    cycle_ready = {id="AlgorithmsSearch"},
  },
  ["tamil-library"] = {
    route = "/tamil",
    ready = {id="TamilAllTopics"},
    cycle_route = "/tamil/handwriting",
    cycle_ready = {id="TamilHandwritingCatalog"},
  },
  ["tamil-write"] = {
    route = "/tamil/write/uyir-a",
    ready = {id="TamilWriteDone"},
    cycle_route = "/tamil/handwriting",
    cycle_ready = {id="TamilHandwritingCatalog"},
  },
  ["coding-agent"] = {
    route = "/coding-agent",
    ready = {id="HomeTab-feed"},
    cycle_route = "/settings",
    cycle_ready = {text="Appearance"},
  },
  dashboards = {
    route = "/dashboards",
    ready = {text="Infrastructure"},
    cycle_route = "/dashboards/infra",
    cycle_ready = {text="Infrastructure"},
  },
  settings = {
    route = "/settings",
    ready = {text="Appearance"},
    cycle_route = "/settings/appearance",
    cycle_ready = {id="AppearanceSettingsScreen-DesignLabel"},
  },
}

local spec = screens[env.journey]
if not spec then
  error("Unknown screen benchmark journey: " .. tostring(env.journey))
end

local function show(sel, timeout)
  device:assert_visible(sel, {timeout=timeout or 30000})
end

local function open(route, ready, relaunch)
  local url = route == "/" and (env.base:gsub("/%-%-$", "")) or (env.base .. route)
  device:open_link(url, {relaunch=relaunch or false})
  local intro, menu = {text="This is the developer menu.*"}, {text="Reload"}
  device:extended_wait_until{condition=function()
    return device:get_element(ready) or device:get_element(intro) or device:get_element(menu)
  end, timeout=60000, label="screen " .. route .. " opens"}
  if device:get_element(intro) then
    device:tap_on({text="Continue"})
    device:extended_wait_until{condition=function()
      return device:get_element(menu) or device:get_element(ready)
    end}
  end
  if device:get_element(menu) then
    if device.platform == "ios" then device:tap_on({text="Close"}) else device:back() end
  end
  show(ready, 30000)
end

if env.phase == "prepare" then
  if not (spec.relaunch_on_prepare and device:get_element(spec.ready)) then
    open(spec.route, spec.ready, spec.relaunch_on_prepare)
  end
elseif env.phase == "scroll" then
  show(spec.ready, 30000)
  for _ = 1, 3 do
    device:swipe("50%,75%", "50%,35%", {duration=650})
    device:swipe("50%,35%", "50%,75%", {duration=650})
  end
elseif env.phase == "cycle" then
  if spec.enter and spec.leave then
    spec.enter(show)
    spec.leave(show)
  else
    open(spec.cycle_route, spec.cycle_ready)
    open(spec.route, spec.ready)
  end
else
  error("Unknown screen benchmark phase: " .. tostring(env.phase))
end
