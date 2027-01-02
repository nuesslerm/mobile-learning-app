-- Given a fresh Playground, verify the opening lines in the source pane.
assert(env.url:match("^https://www%.typescriptlang%.org/play/"))
local function source_line(pattern)
  local line = device:get_element{text=pattern}
  if line and line.bounds.cx > 60 and line.bounds.cx < 900 and line.bounds.cy > 160 and line.bounds.cy < 885 then
    return line
  end
end

run_flow("Open "..env.case, function()
  device:open_link(env.url)
  device:extended_wait_until{condition=function() return source_line(env.start) end, timeout=45000}
  assert(not source_line(env.finish), "Follow-up already in view")
  device:take_screenshot(env.out.."/"..env.case.."-initial.png")
end)

-- When the editor scrolls, wait for the viewport to change.
run_flow("Reveal additional requirements", function()
  for _ = 1, 18 do
    local last = source_line(env.finish)
    if last and last.bounds.bottom < 820 then break end
    device:swipe("960,825", "960,120", {duration=250})
  end
  -- Then the first line must leave the source pane and the new evidence must enter.
  device:extended_wait_until{timeout=10000, condition=function()
    local last = source_line(env.finish)
    return not source_line(env.start) and last and last.bounds.bottom < 825
  end}
  device:take_screenshot(env.out.."/"..env.case.."-follow-up.png")
end)
