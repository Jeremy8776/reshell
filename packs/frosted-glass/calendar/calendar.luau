-- Makes the pages of the calendar: six weeks, with the ends of the months beside it, and a dot where something is on.
-- Days are written as "2027-01-03", as in every list of events and tasks. In that form a later one is a greater text.
local FIRST = 1 -- the day a week begins with: 1 is Monday, 0 is Sunday
local NAMES = {
	"January", "February", "March", "April", "May", "June",
	"July", "August", "September", "October", "November", "December",
}

local WEEK = { "Sunday", "Monday", "Tuesday", "Wednesday", "Thursday", "Friday", "Saturday" }

local SIDE = 46 -- how far away a new page begins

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

local function written(y, m, d)
	return string.format("%04d-%02d-%02d", y, m, d)
end

-- Day `n` of the page's month. It can also be before its first or after its last day.
local function day_of(n)
	local y, m = year, month
	if n < 1 then
		y, m = if m == 1 then y - 1 else y, (m - 2) % 12 + 1
		n += length(y, m)
	elseif n > length(y, m) then
		n -= length(y, m)
		y, m = if m == 12 then y + 1 else y, m % 12 + 1
	end
	return written(y, m, n), n
end

-- The days on which something is, by their text.
local function busy(days)
	local found = {}
	for _, item in data.plans do
		for _, day in days do
			if item.day and day >= item.day and day <= (item.last or item.day) then
				found[day] = true
			end
		end
	end
	return found
end

function page()
	local before = (weekday_of_first(year, month) - FIRST) % 7
	local last = length(year, month)
	local all, days = {}, {}
	for i = 1, 42 do
		all[i] = day_of(i - before)
	end
	local full = busy(all)
	local now = written(data.year, data.month, data.day)
	for i, day in all do
		local n = i - before
		local other = n < 1 or n > last
		local _, number = day_of(n)
		days[i] = {
			-- Another page has other days, so they come in as new ones. The same page keeps its own.
			id = string.format("%d-%d", year * 12 + month, i),
			at = i,
			text = tostring(number),
			day = day,
			label = WEEK[(FIRST + i - 1) % 7 + 1] .. " " .. number .. (if full[day] then ", something is on" else ""),
			other = other,
			today = not other and day == now,
			busy = full[day] or false,
			chosen = day == my.day,
		}
	end
	my.first = all[1]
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
	my.from = if by < 0 then -SIDE else SIDE
	page()
end

function back()
	go(-1)
end

function next()
	go(1)
end

local function choose_day(day, weekday)
	my.day = day
	local m, d = tonumber(string.sub(day, 6, 7)), tonumber(string.sub(day, 9, 10))
	my.day_name = WEEK[weekday + 1] .. " " .. d .. " " .. NAMES[m]
end

function choose(event)
	choose_day(event.item.day, (FIRST + event.item.at - 1) % 7)
	page()
end

function today()
	local by = (data.year - year) * 12 + data.month - month
	my.from = if year == 0 or by == 0 then 0 elseif by < 0 then -SIDE else SIDE
	year, month = data.year, data.month
	choose_day(written(data.year, data.month, data.day), data.weekday)
	page()
end

today()
