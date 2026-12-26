-- Every entry has an "id". By that Reshell knows a note again when it moves to another place.
local function put(text)
	local id = 1
	for _, note in my.notes do
		id = math.max(id, note.id + 1)
	end
	table.insert(my.notes, 1, { id = id, text = text })
end

-- Only the first time. After that the notes stay, also when you change this file.
if my.notes == nil then
	my.notes = {}
	put("Click a note and it drops out")
	put("Press Shuffle and they change places")
	put("Write one above and press Enter")
end

function add(event)
	if event.text ~= "" then
		put(event.text)
		my.line = ""
	end
end

function remove(event)
	for i, note in my.notes do
		if note.id == event.item.id then
			table.remove(my.notes, i)
			return
		end
	end
end

function shuffle()
	for i = #my.notes, 2, -1 do
		local j = math.random(i)
		my.notes[i], my.notes[j] = my.notes[j], my.notes[i]
	end
end
