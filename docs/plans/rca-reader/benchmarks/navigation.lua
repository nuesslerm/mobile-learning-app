--[[---
timeout: 55
---]]
-- Given an old entry, when navigating history, then preserve shared state and restore both clocks.
device:open_link(env.url..'/route-events.html')
device:extended_wait_until{visible={css='#checked'},timeout=14000}
device:take_screenshot(env.out..'/routes.png')
