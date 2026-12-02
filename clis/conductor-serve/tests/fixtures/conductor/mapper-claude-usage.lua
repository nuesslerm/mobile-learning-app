return function()
  local usage = {css = "button[aria-label='Context usage']"}
  device:tap_on(usage)
  device:assert_visible({text = "^Context$"})
  device:assert_visible({text = "^36[.]0k$"})
  device:assert_visible({css = "[aria-label='18% of the context window used']"})
  device:assert_visible({text = "^Limits$"})
  device:assert_visible({css = "[aria-label='No usage limits reported']"})
  device:tap_on(usage)
  device:assert_not_visible({text = "^Limits$"})
end
