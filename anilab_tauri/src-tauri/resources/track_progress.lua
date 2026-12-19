local out_path = mp.get_opt("anilab-out")
if not out_path or out_path == "" then
    return
end

local function write_progress()
    local pos = mp.get_property_number("time-pos")
    local dur = mp.get_property_number("duration")
    if pos and dur and pos > 0 and dur > 0 then
        local f = io.open(out_path, "w")
        if f then
            f:write(string.format('{"position":%.3f,"duration":%.3f}', pos, dur))
            f:close()
        end
    end
end

mp.add_periodic_timer(5, write_progress)
mp.register_event("end-file", write_progress)
mp.register_event("shutdown", write_progress)
