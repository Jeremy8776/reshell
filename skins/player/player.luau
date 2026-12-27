-- Works out how far the song is, for the bar and the time below it.
my.done = 0
my.time = ""

local function clock(seconds)
	return string.format("%d:%02d", seconds // 60, seconds % 60)
end

-- Called each time the position changes, which is once a second while a song plays.
function tick()
	local song = data.song
	-- A radio has no length, and some players do not say how far they are.
	if song.position and song.length and song.length > 0 then
		my.done = song.position / song.length
		my.time = clock(song.position) .. " / " .. clock(song.length)
	else
		my.done = 0
		my.time = ""
	end
end

tick()
