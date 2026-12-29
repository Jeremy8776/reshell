-- The order of the files and the address bar. Names of files come in here, and the path of the folder that is shown.

-- Another folder is shown: the address bar follows, and what was looked for belongs to the one before.
function arrived()
	my.path = data.files.path or ""
	my.find = ""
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
