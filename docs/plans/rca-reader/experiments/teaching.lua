-- Given a private HTTPS link, when a phone opens it, then matched answers and timings are readable.
device:open_link(env.url)
device:extended_wait_until{visible={css=".study-grid"},timeout=15000}
device:take_screenshot(env.out.."/frame.png")
device:scroll_until_visible{element={css=".sheet tbody tr:first-child a"},direction="DOWN",visibility_percentage=70,timeout=14000}
device:take_screenshot(env.out.."/table.png")
device:tap_on({css=".sheet tbody tr:first-child a"})
device:extended_wait_until{visible={css=".study-detail"},timeout=12000}
assert(device:get_element({css=".study-detail"}).text:find("CLI complete",1,true))
device:take_screenshot(env.out.."/details.png")
device:scroll_until_visible{element={css=".study-detail .actions a"},direction="DOWN",visibility_percentage=70,timeout=14000}
device:take_screenshot(env.out.."/watch.png")
device:scroll_until_visible{element={css=".back"},direction="UP",visibility_percentage=70,timeout=14000}
device:tap_on({css=".back"})
device:extended_wait_until{visible={css=".sheet tbody tr:first-child a"},timeout=12000}
assert(not device:get_element({css=".study-detail"}))
