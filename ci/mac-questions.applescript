-- Without names: every question of macOS on the screen, as "program: text [buttons]".
-- With names: presses the first button that has one of these names. For ci/try-mac.sh.
on run names
	set found to ""
	tell application "System Events"
		repeat with p in {"UserNotificationCenter", "universalAccessAuthWarn", "SecurityAgent", "coreautha", "CoreServicesUIAgent"}
			set p to contents of p
			if exists process p then
				repeat with w in windows of process p
					set words_ to ""
					set buttons_ to ""
					repeat with e in (entire contents of w)
						try
							if class of e is static text then set words_ to words_ & (value of e as text) & " "
							if class of e is button then
								set n to name of e as text
								if names contains n then
									click e
									return p & ": " & n
								end if
								set buttons_ to buttons_ & n & ", "
							end if
						end try
					end repeat
					set found to found & p & ": " & words_ & "[" & buttons_ & "] "
				end repeat
			end if
		end repeat
	end tell
	if (count of names) > 0 then return "nothing"
	return found
end run