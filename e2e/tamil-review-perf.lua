local function show(id)
  device:assert_visible({id=id}, {timeout=30000})
end

-- the cycle phase can start scrolled away from the top, and scroll_until_visible swipes down only
local function to_top()
  for _ = 1, 8 do
    if device:get_element({id="TamilCourseHeroTitle"}) then return end
    device:swipe("50%,35%", "50%,80%", {duration=300})
  end
  device:take_screenshot(".agents/tmp/tamil-review-cycle-no-top.png")
  device:assert_visible({id="TamilCourseHeroTitle"}, {timeout=2000, label="the course top"})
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
  device:open_link(env.base .. "/tamil")
  local library, intro, menu = {id="TamilAllTopics"}, {text="This is the developer menu.*"}, {text="Reload"}
  device:extended_wait_until{condition=function()
    return device:get_element(library) or device:get_element(intro) or device:get_element(menu)
  end, timeout=60000, label="Tamil library opens"}
  if device:get_element(intro) then
    device:tap_on({text="Continue"})
    device:extended_wait_until{condition=function()
      return device:get_element(menu) or device:get_element(library)
    end}
  end
  if device:get_element(menu) then
    if device.platform == "ios" then device:tap_on({text="Close"}) else device:back() end
  end
  show("TamilAllTopics")
  device:open_link(env.base .. "/tamil/alphabet")
  show("TamilCourseHeroTitle")
elseif env.phase == "scroll" then
  show("TamilCourseHeroTitle")
  for _ = 1, 3 do
    device:swipe("50%,75%", "50%,35%", {duration=650})
    device:swipe("50%,35%", "50%,75%", {duration=650})
  end
elseif env.phase == "cycle" then
  to_top()
  device:take_screenshot(".agents/tmp/tamil-review-cycle-start.png")
  enter()
  leave()
else
  error("Unknown Tamil Review benchmark phase: " .. tostring(env.phase))
end
