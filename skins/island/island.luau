-- Shows the volume for a moment each time it changes.
local STAYS = 1500 -- milliseconds
local last = data.volume -- what it was before. Nothing yet when Windows has not said it
local turn = 0

function loud()
	-- The first reading is no change.
	local before = last
	last = data.volume
	if before == nil or last == nil then
		return
	end
	turn += 1
	local mine = turn
	set("loud")
	-- Only the last change may end it, or turning the volume for long would make it flicker.
	after(STAYS, function()
		if mine == turn then
			clear("loud")
		end
	end)
end
