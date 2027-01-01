-- Shows the card when a battery is low, for a while. It comes once, and again only after the battery was charged.
local STAYS = 20000 -- milliseconds

function look()
	if not data.power.low then
		close("warning")
		return
	end
	open("warning")
	after(STAYS, function()
		close("warning")
	end)
end
