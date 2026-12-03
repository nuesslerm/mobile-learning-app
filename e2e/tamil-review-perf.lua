local function show(id)
  device:assert_visible({id=id}, {timeout=30000})
end

local function enter()
  device:scroll_until_visible{element={id="TamilCourseReview"}, direction="DOWN"}
  device:tap_on({id="TamilCourseReview"})
  show("TamilReviewPrompt")
end

local function leave()
  device:tap_on({text="(?:Go )?Back"})
  show("TamilCourseReview")
  device:assert_not_visible({id="TamilReviewPrompt"})
end

if env.phase == "prepare" then
  device:open_link(env.base .. "/tamil/alphabet")
  local course, intro, menu = {id="TamilCourseHeroTitle"}, {text="This is the developer menu.*"}, {text="Reload"}
  device:extended_wait_until{condition=function()
    return device:get_element(course) or device:get_element(intro) or device:get_element(menu)
  end, timeout=60000, label="Tamil alphabet opens"}
  if device:get_element(intro) then
    device:tap_on({text="Continue"})
    device:extended_wait_until{condition=function()
      return device:get_element(menu) or device:get_element(course)
    end}
  end
  if device:get_element(menu) then
    if device.platform == "ios" then device:tap_on({text="Close"}) else device:back() end
  end
  show("TamilCourseHeroTitle")
  enter()
elseif env.phase == "scroll" then
  show("TamilReviewPrompt")
  for _ = 1, 3 do
    device:swipe("88%,75%", "88%,35%", {duration=650})
    device:swipe("88%,35%", "88%,75%", {duration=650})
  end
elseif env.phase == "exit" then
  leave()
elseif env.phase == "cycle" then
  enter()
  leave()
else
  error("Unknown Tamil Review benchmark phase: " .. tostring(env.phase))
end
