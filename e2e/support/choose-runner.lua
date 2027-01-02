-- A press on the selected segment is silent, so the other one goes first. A tap before the page hydrated is lost: repeated until the screen logs the choice.
return function(device, runner)
  local other = runner == "device" and "backend" or "device"
  for _ = 1, 10 do
    device:tap_on({id = "LeetcodeListRunner-" .. other})
    device:tap_on({id = "LeetcodeListRunner-" .. runner})
    if device:extended_wait_until{condition = function()
      for _, l in ipairs(device:get_logs{level = "info"}) do
        if l:find("leetcode%.list%.runner_tap.-" .. runner) then return true end
      end
    end, timeout = 2000, interval = 250, optional = true} then return end
  end
  error("the runner choice never reached the screen")
end
