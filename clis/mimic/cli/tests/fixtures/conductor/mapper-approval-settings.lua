local draft = {id = "composer-input", text = "^Keep the tool approval fixture draft[.]$"}

local function open_settings(page)
  device:tap_on({text = "GPT-5[.]6 Sol.*"})
  device:tap_on({text = "^Add models$"})
  device:tap_on({text = "^" .. page .. "$"})
end

local function back_to_draft()
  device:tap_on({css = "button", text = "^Back$"})
  device:assert_visible(draft)
end

return {draft = draft, open_settings = open_settings, back_to_draft = back_to_draft}
