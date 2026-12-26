-- Luau, the language of Roblox. It sees data and my values, and nothing else of the computer.
my.hits = 0
my.wild = 0.5

function hit(event)
	my.hits += 1
	-- Harder hits, or a wilder widget, make it dizzy.
	if event.speed * my.wild > 600 then
		set("dizzy")
		after(900, function() clear("dizzy") end)
	end
end

function let_go()
	my.hits = 0
end
