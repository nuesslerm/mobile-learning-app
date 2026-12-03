local editor = "[data-testid='composer-input'][data-wf-composer-ready] [contenteditable='true']"
device:assert_visible({css = editor}, {timeout = 30000})
device:press_key("Meta+L")
device:assert_visible({css = editor .. ":focus"})
