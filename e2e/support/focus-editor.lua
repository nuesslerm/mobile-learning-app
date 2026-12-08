-- Focuses the web editor and waits for the rail the focus raises. A tap before the editor hydrated is lost (hosted runner,
-- 8 Dec two-sum part 2 and the console-run rail), so it is repeated; between tries the caret is blurred so the next tap is a fresh focus.
return function(device, selector, opts)
  opts = opts or {}
  local tries = opts.tries or 3
  device:extended_wait_until{condition=function() return device:get_element(selector) end, timeout=15000, interval=250, label='the editor lines are drawn'}
  for i = 1, tries do
    device:tap_on(selector)
    if device:extended_wait_until{visible={id='EditorHelperRails'}, timeout=opts.timeout or 4000, optional=true} then return end
    if i < tries then pcall(function() device:press_key('Escape') end) end
  end
  device:assert_visible({id='EditorHelperRails'}, {timeout=5000, label='the rail after ' .. tries .. ' taps'})
end
