-- Given the client paired to the disposable reference or its offline replay.
if device:get_element({text = "Back"}) then
  device:tap_on({text = "Back"})
end
device:tap_on({text = "Chats"})

-- When the fixture chat is opened.
device:tap_on({text = "Mimic fixture chat(, .*)?"})

-- Then the seeded message is available.
device:assert_visible({text = "(Agent: )?MIMIC_PAIRING_FIXTURE_MESSAGE"})
