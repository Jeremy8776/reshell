-- Makes the pages of the calendar: six weeks, with the ends of the months beside it.
local FIRST = 1 -- the day a week begins with: 1 is Monday, 0 is Sunday
local NAMES = {
	"January", "February", "March", "April", "May", "June",
	"July", "August", "September", "October", "November", "December",
}

local year, month = 0, 0 -- of the page that is open

local function length(y, m)
	if m == 2 then
		return if y % 4 == 0 and (y % 100 ~= 0 or y % 400 == 0) then 29 else 28
	end
	return if m == 4 or m == 6 or m == 9 or m == 11 then 30 else 31
end

-- 0 is Sunday. Counted from today, whose weekday is known.
local function weekday_of_first(y, m)
	local ay, am = data.year, data.month
	local days = data.weekday - (data.day - 1)
	while ay * 12 + am < y * 12 + m do
		days += length(ay, am)
		ay, am = if am == 12 then ay + 1 else ay, am % 12 + 1
	end
	while ay * 12 + am > y * 12 + m do
		ay, am = if am == 1 then ay - 1 else ay, (am - 2) % 12 + 1
		days -= length(ay, am)
	end
	return days % 7
end

local function page()
	local before = (weekday_of_first(year, month) - FIRST) % 7
	local last = length(year, month)
	local older = if month == 1 then length(year - 1, 12) else length(year, month - 1)
	local days = {}
	for i = 1, 42 do
		local n = i - before
		local other = n < 1 or n > last
		days[i] = {
			id = i,
			text = tostring(if n < 1 then older + n elseif n > last then n - last else n),
			other = other,
			today = not other and n == data.day and month == data.month and year == data.year,
		}
	end
	my.days = days
	my.month = NAMES[month] .. " " .. year
end

local function go(by)
	local at = year * 12 + month - 1 + by
	-- A hundred years either way is enough for anyone, and keeps the counting short.
	if math.abs(at // 12 - data.year) > 100 then
		return
	end
	year, month = at // 12, at % 12 + 1
	page()
end

function back()
	go(-1)
end

function next()
	go(1)
end

function today()
	year, month = data.year, data.month
	page()
end

today()
