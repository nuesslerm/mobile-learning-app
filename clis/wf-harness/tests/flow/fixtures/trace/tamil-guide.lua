local step = {id = "TamilPracticeStrokeStep"}
local score = {id = "TamilPracticeStrokeScore"}

run_flow("Given a three-stroke guide, when the learner traces it, then each stroke advances and the last shows the score", function()
  device:open_link(env.base .. "/tamil/uyirmei-k")
  device:assert_visible({id = step.id, text = "Stroke 1 of 3"})
  for stroke = 1, 3 do
    device:draw_strokes_on({id = "TamilPracticeCanvasSurface"}, {source = "guide", human = true})
    local next_text = stroke == 3 and "All 3 strokes written" or ("Stroke " .. (stroke + 1) .. " of 3")
    local advanced = device:extended_wait_until{condition = function()
      local guide = device:get_element(step)
      return guide and guide.text == next_text
    end, timeout = 2000, optional = true}
    assert_true(advanced, "the guide did not advance after stroke " .. stroke)
    log("uyirmei-k letter 1 attempt " .. stroke .. ": drew=true, next guide: " .. next_text)
  end
  device:assert_visible(score)
  local badge = device:get_element(score)
  log("uyirmei-k/1\t" .. badge.text .. "\tok")
end)
