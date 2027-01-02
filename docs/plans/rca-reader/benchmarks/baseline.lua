--[[---
timeout: 45
---]]
-- Given historical and study results, when opening both entries, then capture the pre-migration layouts.
device:open_link(env.url.."/trends.html#history")
device:extended_wait_until{visible={css="tbody tr td"},timeout=12000}
device:take_screenshot(env.out.."/history.png")
device:tap_on({text="Model experiments"})
device:extended_wait_until{visible={css=".change-card"},timeout=12000}
device:take_screenshot(env.out.."/experiments.png")
