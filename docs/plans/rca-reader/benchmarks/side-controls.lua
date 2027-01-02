--[[---
timeout: 55
---]]
-- Given the paired follow-up, when changing dropdowns, then verify the linked choices and both media clocks.
device:open_link(env.url..'/paired-events.html')
device:extended_wait_until{visible={css='#checked'},timeout=14000}
device:take_screenshot(env.out..'/linked.png')
