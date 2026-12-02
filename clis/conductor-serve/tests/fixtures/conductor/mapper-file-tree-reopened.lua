run_flow("Given two file references and a dragged copy were sent, when reopening after restart, then each original tab keeps its own replies", function()
  device:assert_visible({text = "conductor-fixture"}, {timeout = 30000})
  device:tap_on({text = "Home"})
  local workspace = "a[data-testid='left-sidebar-workspace-item']"
  if not device:get_element({css = workspace}) then
    device:tap_on({text = "conductor-fixture"})
  end
  device:tap_on({css = workspace})
  local row = {text = "^File row preserved the README reference[.]$"}
  local menu = {text = "^File menu preserved the README reference[.]$"}
  local drag = {text = "^Dragged README matched[.]$"}
  device:assert_visible(row, {timeout = 30000})
  device:assert_not_visible(menu)
  device:assert_not_visible(drag)
  local second = {css = "div.contents:has(> button[role='tab'][aria-label^='Close chat']) ~ div.contents > button[role='tab'][aria-label^='Close chat']"}
  device:tap_on(second)
  device:assert_visible(menu)
  device:assert_visible(drag)
  device:assert_not_visible(row)
  local first = {css = "div.contents:has(> button[role='tab'][aria-label^='Close chat']):has(~ div.contents > button[role='tab']) > button[role='tab']"}
  device:tap_on(first)
  device:assert_visible(row)
end)
