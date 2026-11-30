return function(device, base, relaunch)
  -- XCTest answers kAXErrorInvalidUIElement while Expo Go is relaunching, for the application element it found a moment before:
  -- that look finds nothing yet, and the next one sees the new process; any other error is a real one
  local function look(selector)
    local ok, found = pcall(function() return device:get_element(selector) end)
    if ok then return found end
    if tostring(found):find("kAXErrorInvalidUIElement", 1, true) then return nil end
    error(found, 0)
  end
  device:open_link((base:gsub("/%-%-$", "")), {relaunch=relaunch or false})
  local home = {id="LibraryHomeMenuButton"}
  local intro, menu = {text="This is the developer menu.*"}, {text="Reload"}
  local permission = {text="Open in [“\"]Expo Go[”\"]\\?"}
  local function started()
    return look(home) ~= nil or look(intro) ~= nil or look(menu) ~= nil
  end
  device:extended_wait_until{condition=function()
    return started() or (device.platform == "ios" and look(permission) ~= nil)
  end, timeout=90000, label="Expo Go starts the learner library"}
  if device.platform == "ios" and look(permission) then
    device:tap_on({text="Open"})
    device:extended_wait_until{condition=started, timeout=90000, label="The approved update opens"}
  end
  if look(intro) then
    device:tap_on({text="Continue"})
    device:extended_wait_until{condition=function()
      return look(menu) ~= nil or look(home) ~= nil
    end}
  end
  if look(menu) then
    if device.platform == "ios" then device:tap_on({text="Close"}) else device:back() end
  end
  device:assert_visible(home, {timeout=90000})
end
