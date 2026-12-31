-- Makes the pages of the calendar: six weeks, with the ends of the months beside it, and a dot where something is on.
-- Days are written as "2027-01-03", as in every list of events and tasks. In that form a later one is a greater text.
-- The names of days and months are not here: the skin writes dates in the language of the person.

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
	-- The day a week begins with, as chosen in Windows: 1 is Monday, 0 is Sunday. For one of your own write it here instead.
	local before = (weekday_of_first(year, month) - data.week_first) % 7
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
			id = i,
			text = tostring(number),
			day = day,
			other = other,
			today = not other and day == now,
			busy = full[day] or false,
			chosen = day == my.day,
		}
	end
	my.first = all[1]
	my.days = days
	my.month = written(year, month, 1)
	-- The first row, for the names of the weekdays above it.
	local week = {}
	for i = 1, 7 do
		week[i] = { id = i, day = all[i] }
	end
	my.week = week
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

function choose(event)
	my.day = event.item.day
	page()
end

function today()
	year, month = data.year, data.month
	my.day = written(data.year, data.month, data.day)
	page()
end

today()
