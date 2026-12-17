-- Shared spike workload: 200 entities, deterministic integer-ish math.
local entities = {}
local state = SEED or 42
local function rnd()
	state = (state * 1103515245 + 12345) % 2147483648
	return state
end
for i = 1, 200 do
	entities[i] = { x = rnd() % 1000, y = rnd() % 1000, vx = (rnd() % 7) - 3, vy = (rnd() % 7) - 3, hp = 100 }
end
local tick_count = 0
function tick()
	tick_count += 1
	local hash = 2166136261
	for i = 1, 200 do
		local e = entities[i]
		e.x = (e.x + e.vx) % 1000
		e.y = (e.y + e.vy) % 1000
		if e.x < 0 then e.x += 1000 end
		if e.y < 0 then e.y += 1000 end
		e.hp -= 1
		if e.hp <= 0 then e.hp = 100 end
		hash = (hash * 16777619 + e.x * 31 + e.y) % 4294967296
	end
	return hash
end
function ticks_done() return tick_count end
