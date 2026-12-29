-- Shows the volume for a moment each time it changes, keeps a notification open while the mouse is on it, and shows a new question
-- for a while.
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

-- A notification only opens when the mouse gets to it. It stays open for as long as the mouse is on the island, also when it
-- is no longer new. The mouse may slip off for a moment while the island changes its size.
local SLIPS = 350 -- milliseconds
local over = false

function come()
	over = true
	set("near")
end

function read()
	over = true
	set("near")
	set("reading")
end

function go()
	over = false
	after(SLIPS, function()
		if not over then
			clear("reading")
			clear("near")
		end
	end)
end

-- A question that has just come shows its buttons at once. After that it rests as one line, and the mouse opens it again.
local SHOWS = 15000 -- milliseconds
local waited = data.asks.count or 0
local asked = 0

function wonder()
	local before = waited
	waited = data.asks.count or 0
	if waited <= before then
		return
	end
	asked += 1
	local mine = asked
	set("asking")
	after(SHOWS, function()
		if mine == asked then
			clear("asking")
		end
	end)
end
