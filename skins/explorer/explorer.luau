-- The order of the files and the address bar. Names of files come in here, and the path of the folder that is shown.

-- Another folder is shown: the address bar follows, and what was looked for belongs to the one before.
local arrived_before = false

function arrived()
	-- The first folder can come late, when somebody has begun to type already.
	if arrived_before or my.path == "" then
		my.path = data.files.path or ""
	end
	arrived_before = true
	my.find = ""
	my.filter = ""
end

-- The first click on a column sorts by it, the next one turns it round.
local function by(what)
	my.sort = if my.sort == what then "-" .. what else what
end

function by_name()
	by("name")
end

function by_changed()
	by("changed")
end

function by_kind()
	by("kind")
end

function by_size()
	by("size")
end

-- How the files are shown. The names are those of my.views in the skin file.
function pick_view(event)
	my.view = event.item.text
end

local function view(n)
	my.view = my.views[n].text
end

function view_1() view(1) end
function view_2() view(2) end
function view_3() view(3) end
function view_4() view(4) end
function view_5() view(5) end
function view_6() view(6) end
function view_7() view(7) end

function flip_hidden()
	my.hidden = not my.hidden
end

function flip_endings()
	my.endings = not my.endings
end

function flip_deep()
	my.deep = not my.deep
end

local function pane(name)
	my.pane = if my.pane == name then "" else name
end

function flip_details()
	pane("details")
end

function flip_preview()
	pane("preview")
end

-- The menu for the order. What it shows, and what the skin calls that.
local ORDERS = { Name = "name", Changed = "changed", Type = "kind", Size = "size" }

function open_order()
	local by = string.gsub(my.sort, "^%-", "")
	my.turned = by ~= my.sort
	my.sorted, my.grouped = "Name", "Nothing"
	for shown, name in ORDERS do
		if name == by then
			my.sorted = shown
		end
		if name == my.group then
			my.grouped = shown
		end
	end
end

function pick_order(event)
	my.sort = (if my.turned then "-" else "") .. ORDERS[event.item.text]
	open_order()
end

function turn_order()
	my.sort = (if my.turned then "" else "-") .. ORDERS[my.sorted]
	open_order()
end

function pick_group(event)
	my.group = ORDERS[event.item.text] or ""
	open_order()
end

-- The filter. Each of these words is one that a folder can be asked for.
local SIFTS = {
	kinds = {
		{ "folders", "Folders" },
		{ "documents", "Documents" },
		{ "pictures", "Pictures" },
		{ "films", "Films" },
		{ "music", "Music" },
		{ "archives", "Archives" },
		{ "programs", "Programs" },
		{ "shortcuts", "Shortcuts" },
		{ "others", "Other files" },
	},
	times = {
		{ "today", "Today" },
		{ "yesterday", "Yesterday" },
		{ "week", "This week" },
		{ "month", "This month" },
		{ "year", "This year" },
		{ "older", "Longer ago" },
	},
	sizes = {
		{ "empty", "Empty" },
		{ "tiny", "Up to 16 KB" },
		{ "small", "Up to 1 MB" },
		{ "medium", "Up to 128 MB" },
		{ "large", "Up to 1 GB" },
		{ "huge", "Up to 4 GB" },
		{ "gigantic", "Larger" },
	},
}

local function has(word)
	return string.find(" " .. my.filter .. " ", " " .. word .. " ", 1, true) ~= nil
end

function open_sift()
	for column, all in SIFTS do
		local list = {}
		for _, one in all do
			table.insert(list, { id = one[1], name = one[2], on = has(one[1]) })
		end
		my[column] = list
	end
end

function flip_sift(event)
	local word, words = event.item.id, {}
	for one in string.gmatch(my.filter, "%S+") do
		if one ~= word then
			table.insert(words, one)
		end
	end
	if not has(word) then
		table.insert(words, word)
	end
	my.filter = table.concat(words, " ")
	open_sift()
end

function no_sift()
	my.filter = ""
	open_sift()
end

-- The pinned folders at the side. Each is known by its path.
local function pins_without(path)
	local all = {}
	for _, one in my.pins do
		if one.path ~= path then
			table.insert(all, one)
		end
	end
	return all
end

function pin(event)
	local all = pins_without(event.item.path)
	table.insert(all, { id = event.item.path, name = event.item.name, path = event.item.path })
	my.pins = all
end

function unpin(event)
	my.pins = pins_without(event.item.path)
end
