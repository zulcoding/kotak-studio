-- LLM-style minigame script: berry collect, score, timer, typed annotations.
type Berry = { x: number, y: number, taken: boolean }
local berries: { Berry } = {}
for i = 1, 20 do
	berries[i] = { x = i * 3, y = i * 2, taken = false }
end
local score = 0
local target = 15
local time_left = 60
local player = { x = 0, y = 0 }
local function collect_nearby()
	for _, b in ipairs(berries) do
		if not b.taken and math.abs(b.x - player.x) <= 3 and math.abs(b.y - player.y) <= 3 then
			b.taken = true
			score += 1
		end
	end
end
for step = 1, 40 do
	player.x += 3
	player.y += 2
	time_left -= 1
	collect_nearby()
	if score >= target then break end
end
local msg = string.format("score=%d/%d time_left=%d won=%s", score, target, time_left, tostring(score >= target))
return msg
