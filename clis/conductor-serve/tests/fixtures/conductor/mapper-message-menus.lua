return function()
  device:assert_visible({css = "body[data-wf-copy-only]"})
  device:tap_on({css = "[data-wf-first-reply-actions]"})
  device:assert_visible({css = "body[data-wf-message-menu='Fork to new tab|Fork to new workspace|Reset chat']"})
  device:tap_on({point = "59%,66%"}, {label = "Dismiss the earlier message menu"})
  device:assert_not_visible({text = "^Reset chat$"})
  device:tap_on({css = "[data-wf-latest-reply-actions]"})
  device:assert_visible({css = "body[data-wf-message-menu='Fork to new tab|Fork to new workspace']"})
end
