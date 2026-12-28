-- Does the sum that is typed in the search field, such as 12*4, (3+4)/2, 2^10 or 15% of 80. After a ; it is no sum but a search
-- in what was copied, and after a / one for files. This only tells the skin so.
-- It reads the sum sign by sign. Nothing that is typed is ever run as a program.
local DEEP = 40 -- brackets in brackets

local text, at, depth = "", 1, 0
local sum -- the one that begins it all, named here because brackets need it

local function skip()
	at = string.find(text, "%S", at) or #text + 1
end

-- Whether this comes next. Then it is behind us.
local function eat(sign)
	skip()
	if string.sub(text, at, at + #sign - 1) == sign then
		at += #sign
		return true
	end
	return false
end

-- Each of these gives nothing when it is no sum.
local function number()
	skip()
	local from, to = string.find(text, "^%d*%.?%d*", at)
	local n = from and tonumber(string.sub(text, from, to))
	if n then
		at = to + 1
	end
	return n
end

local function single()
	if not eat("(") then
		return number()
	end
	depth += 1
	if depth > DEEP then
		return nil
	end
	local n = sum()
	depth -= 1
	return if n and eat(")") then n else nil
end

local function percent()
	local n = single()
	while n and eat("%") do
		n /= 100
	end
	return n
end

local signed

-- 2^3^2 is 2^(3^2), and 2^-1 is a half.
local function power()
	local n = percent()
	if n and eat("^") then
		local by = signed()
		return by and n ^ by
	end
	return n
end

-- -2^2 is -4, as on paper.
function signed()
	local minus = false
	while true do
		if eat("-") then
			minus = not minus
		elseif not eat("+") then
			break
		end
	end
	local n = power()
	return if n and minus then -n else n
end

local function product()
	local n = signed()
	while n do
		if eat("*") or eat("x") or eat("×") or eat("of ") then
			local by = signed()
			n = by and n * by
		elseif eat("/") or eat("÷") then
			local by = signed()
			n = by and n / by
		else
			break
		end
	end
	return n
end

function sum()
	local n = product()
	while n do
		if eat("+") then
			local more = product()
			n = more and n + more
		elseif eat("-") then
			local less = product()
			n = less and n - less
		else
			break
		end
	end
	return n
end

-- The answer as a text, or an empty one when this is no sum.
local function answer(typed)
	-- 1,200,000 is a number. Without a sign it is no sum, so "7" has no answer, and neither has "7-Zip".
	local plain, more = typed, 1
	while more > 0 do
		plain, more = string.gsub(plain, "(%d),(%d%d%d)", "%1%2")
	end
	text, at, depth = string.lower(plain), 1, 0
	if #text > 200 or not string.find(text, "%d") or not string.find(text, "[%+%-%*/x×÷%^%%]") then
		return ""
	end
	local n = sum()
	skip()
	-- Something is left over, or it has no end: divided by zero.
	if not n or at <= #text or n ~= n or math.abs(n) == math.huge then
		return ""
	end
	-- Twelve digits hide that a computer makes 0.30000000000000004 of 0.1+0.2.
	local out = string.format("%.12g", n)
	return if out == "-0" then "0" else out
end

function typed()
	local all = my.search or ""
	local sign, rest = string.sub(all, 1, 1), string.sub(all, 2)
	my.copies = sign == ";"
	my.wanted = if my.copies then rest else ""
	my.files = sign == "/"
	my.file = if my.files then rest else ""
	my.answer = if my.copies or my.files then "" else answer(all)
end

function take()
	my.search = my.answer
	my.answer = ""
end
