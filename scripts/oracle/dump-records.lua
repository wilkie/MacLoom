-- Run by MAME as the recorder's autoboot script: as the machine stops, the
-- probe's records are copied out of the emulated Mac's RAM into the file
-- PROBE_OUT names. The probe tells of them in ApplScratch ($0A78): 'PRBE',
-- their address, their length (oracle/probes/probe.h). Without the tag,
-- nothing is written, and the recorder says the probe never started.
local out = os.getenv("PROBE_OUT")
-- Kept: a notifier lasts as long as its subscription does, and the
-- collector would take one dropped.
stop_notifier = emu.add_machine_stop_notifier(function()
  local mem = manager.machine.devices[":maincpu"].spaces["program"]
  -- STATE_OUT (for looking into a run by hand): the 68000's registers,
  -- one `NAME value` a line, in STATE_OUT, and its 4 MB of RAM in
  -- STATE_OUT.ram.
  local state_out = os.getenv("STATE_OUT")
  if state_out then
    local cpu = manager.machine.devices[":maincpu"]
    local f = assert(io.open(state_out, "w"))
    for name, entry in pairs(cpu.state) do
      f:write(string.format("%s %x\n", name, entry.value))
    end
    f:close()
    local bytes = {}
    for i = 0, 0x3FFFFF do
      bytes[#bytes + 1] = string.char(mem:read_u8(i))
    end
    local r = assert(io.open(state_out .. ".ram", "wb"))
    r:write(table.concat(bytes))
    r:close()
  end
  -- A program of the corpus, not a probe: its screen as it stands, from
  -- ScrnBase ($0824), 342 rows of 64 bytes.
  local screen_out = os.getenv("SCREEN_OUT")
  if screen_out then
    local base = mem:read_u32(0x0824) & 0x00FFFFFF
    local bytes = {}
    for i = 0, 342 * 64 - 1 do
      bytes[#bytes + 1] = string.char(mem:read_u8(base + i))
    end
    local f = assert(io.open(screen_out, "wb"))
    f:write(table.concat(bytes))
    f:close()
    -- The clock as the screen was taken (`Time`, seconds since 1904): the
    -- host's, which a program may show (the Alarm Clock does); and how
    -- many ticks before it last went on a second, its phase.
    local t = assert(io.open(screen_out .. ".time", "w"))
    -- And the ticks from the program's launch to the screen, where the
    -- launch was seen (`watch_launch`).
    local now_ticks = mem:read_u32(0x016A)
    local since = clock_changed and (now_ticks - clock_changed) or 0
    local from_launch = steps_launched and (now_ticks - steps_launched) or -1
    t:write(string.format("%d,%d,%d\n", mem:read_u32(0x020C), since, from_launch))
    t:close()
    if os.getenv("PROBE_DEBUG") then
      local name = {}
      for i = 1, mem:read_u8(0x0910) do
        name[#name + 1] = string.char(mem:read_u8(0x0910 + i))
      end
      local d = assert(io.open(screen_out .. ".debug", "w"))
      d:write(string.format("ScrnBase %06x Ticks %d CurApName %s launched %s step %s\n", base, mem:read_u32(0x016A),
        table.concat(name), tostring(steps_launched), tostring(steps_index)))
      d:close()
    end
    return
  end
  if mem:read_u32(0x0A78) == 0x50524249 then
    -- Stopped with a timeline playing: what became of it, for the recorder
    -- to tell.
    local t = mem:read_u32(0x0A7C) & 0x00FFFFFF
    local f = assert(io.open(out .. ".input", "w"))
    f:write(string.format("state %d start %d ticks %d count %d played %s\n",
      mem:read_u16(t + 2), mem:read_u32(t + 4), mem:read_u32(0x016A), mem:read_u16(t),
      tostring(input_calls)))
    f:close()
    return
  end
  if mem:read_u32(0x0A78) ~= 0x50524245 then
    if os.getenv("PROBE_DEBUG") then
      local f = assert(io.open(out .. ".debug", "w"))
      f:write(string.format("tag %08x ticks %d played %s error %s\n", mem:read_u32(0x0A78),
        mem:read_u32(0x016A), tostring(input_calls), tostring(input_error)))
      f:close()
    end
    return
  end
  local at = mem:read_u32(0x0A7C) & 0x00FFFFFF
  local length = mem:read_u32(0x0A80)
  local bytes = {}
  for i = 0, length - 1 do
    bytes[#bytes + 1] = string.char(mem:read_u8(at + i))
  end
  local f = assert(io.open(out, "wb"))
  f:write(table.concat(bytes))
  f:close()
end)

-- With LIST_PORTS naming a file, the machine's input ports and their
-- fields are listed into it: what the probes' input may drive. (The
-- autoboot script runs once the machine has started.)
local list = os.getenv("LIST_PORTS")
if list then
  do
    local f = assert(io.open(list, "w"))
    for tag, port in pairs(manager.machine.ioport.ports) do
      for name, field in pairs(port.fields) do
        f:write(string.format("%s | %s | mask %x | analog %s\n", tag, name, field.mask, tostring(field.is_analog)))
      end
    end
    f:close()
  end
end

-- A probe's input timeline played on the hardware (oracle/probes/probe.h):
-- while ApplScratch holds 'PRBI', each step at its tick after the start --
-- the mouse placed where the Mac keeps it, its button and keys pressed and
-- let go as a hand would.
local KEYS = {
  [1] = { ":kbd:usp:ROW8", "a  A" },
  [2] = { ":kbd:usp:ROW9", "q  Q" },
  [3] = { ":kbd:usp:ROW4", "Return" },
  [4] = { ":kbd:usp:P2", "Shift" },
  [5] = { ":kbd:usp:P2", "Command" },
  [6] = { ":kbd:usp:P2", "Option" },
  [7] = { ":kbd:usp:ROW8", "Space" },
  [8] = { ":kbd:usp:ROW9", "1  !" },
  [9] = { ":kbd:usp:ROW4", "Backspace" },
  [10] = { ":kbd:usp:ROW8", "Tab" },
  [11] = { ":kbd:usp:ROW7", "o  O" },
  [12] = { ":kbd:usp:ROW2", "n  N" },
  [13] = { ":kbd:usp:ROW9", "s  S" },
  [14] = { ":kbd:usp:ROW0", "w  W" },
}
local TICKS = 0x016A
local playing, next_step = nil, 1

local function press(port, name, value)
  local p = manager.machine.ioport.ports[port]
  local f = p and p.fields[name]
  if f then
    f:set_value(value)
  end
end

input_calls = 0
-- One step: the mouse moved, its button or a key pressed or let go.
function step(mem, kind, a, b)
  if kind == 1 then
    local where = (a << 16) | b
    for _, g in ipairs({ 0x0828, 0x082C, 0x0830 }) do
      mem:write_u32(g, where)
    end
    mem:write_u8(0x08CE, 0xFF) -- CrsrNew
  elseif kind == 2 or kind == 3 then
    press(":MOUSE0", "Mouse Button", kind == 2 and 1 or 0)
  elseif kind == 4 or kind == 5 then
    local key = KEYS[a]
    if key then
      press(key[1], key[2], kind == 4 and 1 or 0)
    end
  end
end

local function play()
  input_calls = input_calls + 1
  local mem = manager.machine.devices[":maincpu"].spaces["program"]
  if mem:read_u32(0x0A78) ~= 0x50524249 then
    playing = nil
    return
  end
  local t = mem:read_u32(0x0A7C) & 0x00FFFFFF
  local state = mem:read_u16(t + 2)
  if state == 0 then
    mem:write_u32(t + 4, mem:read_u32(TICKS))
    mem:write_u16(t + 2, 1)
    playing, next_step = t, 1
    return
  end
  if state ~= 1 or playing ~= t then
    return
  end
  local now = mem:read_u32(TICKS) - mem:read_u32(t + 4)
  local count = mem:read_u16(t)
  while next_step <= count do
    local at = t + 8 + (next_step - 1) * 8
    if mem:read_u16(at) > now then
      return
    end
    step(mem, mem:read_u16(at + 2), mem:read_u16(at + 4), mem:read_u16(at + 6))
    next_step = next_step + 1
  end
  mem:write_u16(t + 2, 2)
end

local function guarded()
  local ok, err = pcall(play)
  if not ok then
    input_error = err
  end
end

-- The program's launch, for a corpus program's screen (SCREEN_OUT): the
-- first tick `CurApName` ($0910) reads "Probe", the name the program has
-- on the oracle's disk -- from which a timeline's steps are played
-- (INPUT_STEPS), and MacLoom runs as long as the Mac ran it.
local function is_launched(mem)
  local name = {}
  for i = 1, 5 do
    name[i] = string.char(mem:read_u8(0x0910 + i))
  end
  return mem:read_u8(0x0910) == 5 and table.concat(name) == "Probe"
end

if os.getenv("SCREEN_OUT") then
  local function watch_launch()
    if steps_launched or manager.machine.time.seconds < 20 then
      return
    end
    local mem = manager.machine.devices[":maincpu"].spaces["program"]
    if is_launched(mem) then
      steps_launched = mem:read_u32(0x016A)
    end
  end
  if emu.add_machine_periodic_notifier then
    launch_notifier = emu.add_machine_periodic_notifier(watch_launch)
  else
    emu.register_periodic(watch_launch)
  end
end

-- LAUNCH_LOG (for looking into a run by hand): each write to
-- `CurrentA5` ($0904), which the Segment Loader makes as it launches a
-- program, a line `ticks value` in LAUNCH_LOG -- the launches of a program
-- that quits and is launched again, as the oracle's FinderName has it.
local launch_log = os.getenv("LAUNCH_LOG")
if launch_log then
  local mem = manager.machine.devices[":maincpu"].spaces["program"]
  local log = assert(io.open(launch_log, "w"))
  launch_tap = mem:install_write_tap(0x0904, 0x0907, "launch_log", function(offset, data, mask)
    log:write(string.format("%d %x %x %x\n", mem:read_u32(0x016A), offset, data, mask))
    log:flush()
  end)
end

-- TRAP_LOG (for looking into a run by hand): the traps the program calls,
-- once it is launched, as the ROM's dispatcher reads their addresses from
-- the trap tables (the OS's at $400, the Toolbox's at $C00), a line
-- `ticks trap return d0 D0 a0 A0` each in TRAP_LOG -- the return the
-- caller's, from the stack, for an OS trap; D0 and A0 as the dispatcher
-- has them, an OS trap's arguments; GetTrapAddress's reads among them.
local trap_log = os.getenv("TRAP_LOG")
if trap_log then
  local mem = manager.machine.devices[":maincpu"].spaces["program"]
  local cpu = manager.machine.devices[":maincpu"]
  local log = assert(io.open(trap_log, "w"))
  local lines = 0
  local function logged(base, trap_base)
    return function(offset, data, mask)
      if lines >= 200000 or offset % 4 ~= 0 or not is_launched(mem) then
        return
      end
      lines = lines + 1
      local sp = cpu.state["SP"].value & 0x00FFFFFF
      log:write(string.format("%d %04x %x d0 %x a0 %x\n", mem:read_u32(0x016A), trap_base + (offset - base) // 4,
        mem:read_u32(sp + 16) & 0x00FFFFFF, cpu.state["D0"].value, cpu.state["A0"].value))
      log:flush()
    end
  end
  local function install()
    if trap_taps or manager.machine.time.seconds < 10 then
      return
    end
    trap_taps = {
      mem:install_read_tap(0x400, 0x7FF, "trap_log_os", logged(0x400, 0xA000)),
      mem:install_read_tap(0xC00, 0x13FF, "trap_log_tb", logged(0xC00, 0xA800)),
    }
  end
  if emu.add_machine_periodic_notifier then
    trap_notifier = emu.add_machine_periodic_notifier(install)
  else
    emu.register_periodic(install)
  end
end

-- WRITE_LOG and WRITE_RANGE (for looking into a run by hand): each write
-- to the addresses WRITE_RANGE names (`start-end`, hex), a line `ticks pc
-- address data return` in WRITE_LOG -- the return address the one A6's
-- frame holds; at most 20000 lines. WRITE_PC (`start-end`, hex), where
-- given, keeps the writes of code there alone.
local write_log = os.getenv("WRITE_LOG")
local pc_first, pc_last = string.match(os.getenv("WRITE_PC") or "", "(%x+)-(%x+)")
pc_first = pc_first and tonumber(pc_first, 16)
pc_last = pc_last and tonumber(pc_last, 16)
if write_log then
  local mem = manager.machine.devices[":maincpu"].spaces["program"]
  local cpu = manager.machine.devices[":maincpu"]
  local first, last = string.match(os.getenv("WRITE_RANGE") or "", "(%x+)-(%x+)")
  local log = assert(io.open(write_log, "w"))
  local lines = 0
  -- Installed once the System is up: the boot's remapping of memory (the
  -- ROM's overlay) takes away a tap put in before.
  local function install()
    if write_tap or manager.machine.time.seconds < 10 then
      return
    end
    write_tap = mem:install_write_tap(tonumber(first, 16), tonumber(last, 16), "write_log", function(offset, data, mask)
      if lines >= 20000 then
        return
      end
      local pc = cpu.state["CURPC"].value & 0x00FFFFFF
      if pc_first and (pc < pc_first or pc > pc_last) then
        return
      end
      lines = lines + 1
      local ok, err = pcall(function()
        local a6 = cpu.state["A6"].value & 0x00FFFFFF
        log:write(string.format("%d %x %x %x %x\n", mem:read_u32(0x016A), cpu.state["CURPC"].value, offset, data,
          mem:read_u32(a6 + 4)))
      end)
      if not ok then
        log:write(tostring(err) .. "\n")
      end
      log:flush()
    end)
  end
  if emu.add_machine_periodic_notifier then
    write_notifier = emu.add_machine_periodic_notifier(install)
  else
    emu.register_periodic(install)
  end
end

-- The clock's phase: the tick (`Ticks`, $016A) at which `Time` ($020C)
-- last went on, for a corpus program's screen (SCREEN_OUT).
if os.getenv("SCREEN_OUT") then
  local last_time = nil
  local function watch_clock()
    local mem = manager.machine.devices[":maincpu"].spaces["program"]
    local now = mem:read_u32(0x020C)
    if last_time ~= nil and now ~= last_time then
      clock_changed = mem:read_u32(0x016A)
    end
    last_time = now
  end
  if emu.add_machine_periodic_notifier then
    clock_notifier = emu.add_machine_periodic_notifier(watch_clock)
  else
    emu.register_periodic(watch_clock)
  end
end

if emu.add_machine_periodic_notifier then
  input_notifier = emu.add_machine_periodic_notifier(guarded)
else
  emu.register_periodic(guarded)
end

-- With PARK_MOUSE ("v,h"), the mouse is kept there, every frame from 20
-- emulated seconds on: where a program's screen is recorded, the cursor is
-- somewhere known.
local park = os.getenv("PARK_MOUSE")
if park then
  local v, h = park:match("(%d+),(%d+)")
  local where = (tonumber(v) << 16) | tonumber(h)
  local function hold()
    -- Not before the System is up: the ROM tests RAM as it starts, and a
    -- write into the middle of that fails the test.
    if manager.machine.time.seconds < 20 then
      return
    end
    local mem = manager.machine.devices[":maincpu"].spaces["program"]
    if mem:read_u32(0x0830) ~= where then
      for _, g in ipairs({ 0x0828, 0x082C, 0x0830 }) do
        mem:write_u32(g, where)
      end
      mem:write_u8(0x08CE, 0xFF)
    end
  end
  if emu.add_machine_periodic_notifier then
    park_notifier = emu.add_machine_periodic_notifier(hold)
  else
    emu.register_periodic(hold)
  end
end

-- A corpus program's timeline (record.mjs --app with the manifest's
-- `input`): INPUT_STEPS, "tick,kind,a,b" steps joined by ";", each played at
-- its tick after the program is launched -- the first tick `CurApName`
-- ($0910) reads "Probe", the name the program has on the oracle's disk.
local steps_env = os.getenv("INPUT_STEPS")
if steps_env then
  local steps = {}
  for t, k, a, b in steps_env:gmatch("(%-?%d+),(%d+),(%-?%d+),(%-?%d+)") do
    steps[#steps + 1] = { tonumber(t), tonumber(k), tonumber(a), tonumber(b) }
  end
  local launched, index = nil, 1
  local function run_steps()
    if manager.machine.time.seconds < 20 or index > #steps then
      return
    end
    local mem = manager.machine.devices[":maincpu"].spaces["program"]
    local ticks = mem:read_u32(TICKS)
    if not launched then
      if is_launched(mem) then
        launched = ticks
        steps_launched = ticks
      end
      return
    end
    while index <= #steps and ticks - launched >= steps[index][1] do
      local s = steps[index]
      step(mem, s[2], s[3] & 0xFFFF, s[4] & 0xFFFF)
      index = index + 1
      steps_index = index
    end
  end
  if emu.add_machine_periodic_notifier then
    steps_notifier = emu.add_machine_periodic_notifier(run_steps)
  else
    emu.register_periodic(run_steps)
  end
end
