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
