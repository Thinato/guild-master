extends Node3D
## Game controller: owns the GuildSim (Rust), paces time, routes UI commands, and swaps
## between the guild hall and the dungeon view. The sim is crossed once per frame at most.
##
## User args (after `--`): --seed N, --storyteller ID, --smoke (run headless checks and quit),
## --screenshot PATH (save a frame and quit), --frames N, --autoplay DUNGEON (plan and start
## an expedition at frame 10 with the suggested party), --fast (max dungeon speed),
## --hours N (advance the clock N hours first), --speed N (0-4, the time-speed button),
## --cam X,Z,DIST (camera target and distance),
## --quit-when-done (quit once the party is back, printing the report), --menu (show the
## start menu even with other args). Without test args the start menu opens first.

## Real seconds per in-game hour at 1x: a day takes about 14 minutes.
const HOUR_SECONDS := 35.0
const SPEEDS := [0.0, 1.0, 3.0, 10.0, 40.0]  # multiples of 1x

var sim
var snap := {}
var speed := 1
var minute_accum := 0.0  # fraction of the current in-game minute
var clock_minute := 0
var hall: Node3D
var ui: CanvasLayer
var camera: Camera3D
var cam_target := Vector3(3, 0, 6)
var cam_dist := 40.0
var args := {}
var frames := 0
var dungeon: Node3D
var planner: CanvasLayer
var placing := ""
var placing_size := Vector2i.ZERO
var menu: CanvasLayer
var last_autosave_day := -1
var testing := false


const SAVE_DIR := "user://saves"


## Folders whose subfolders are mods: the repo's mods/ and the user's mods folder.
static func mod_roots() -> PackedStringArray:
	return PackedStringArray([
		ProjectSettings.globalize_path("res://").path_join("../mods").simplify_path(),
		ProjectSettings.globalize_path("user://mods"),
	])


static func save_path(slot: String) -> String:
	return ProjectSettings.globalize_path(SAVE_DIR.path_join(slot + ".sav"))


func _ready() -> void:
	args = _parse_args()
	sim = GuildSim.new()
	testing = args.has("smoke") or args.has("autoplay") or args.has("screenshot") or args.has("planner") or args.has("menu-new")
	if testing and not args.has("menu"):
		var err: String = sim.new_game(int(args.get("seed", "7")), args.get("storyteller", "chronicler"), "The Lantern Company", false, PackedStringArray())
		if err != "":
			push_error(err)
		if args.has("hours"):
			sim.advance_hours(int(args["hours"]))
		_build_game()
		if args.has("speed"):
			_set_speed(int(args["speed"]))
		if args.has("cam"):  # x,z,dist
			var c: PackedStringArray = args["cam"].split(",")
			cam_target = Vector3(float(c[0]), 0, float(c[1]))
			cam_dist = float(c[2])
			_place_camera()
		if args.has("smoke"):
			_smoke_test()
	else:
		menu = load("res://scripts/menu.gd").new()
		menu.sim = sim
		add_child(menu)
		menu.new_game.connect(_on_menu_new)
		menu.continue_game.connect(_on_menu_continue)


func _on_menu_new(seed: int, storyteller: String, guild_name: String, commitment: bool) -> void:
	var err: String = sim.new_game(seed, storyteller, guild_name, commitment, mod_roots())
	if err != "":
		menu.show_error(err)
		return
	menu.queue_free()
	_build_game()
	_autosave()


func _on_menu_continue(path: String) -> void:
	var err: String = sim.load_game(path, mod_roots())
	if err != "":
		menu.show_error(err)
		return
	menu.queue_free()
	_build_game()


func _autosave() -> void:
	if testing:
		return  # test runs never touch the player's saves
	var slot := "commitment" if sim.is_commitment() else "autosave"
	var err: String = sim.save_game(save_path(slot))
	if err != "":
		ui.toast("Autosave failed: " + err)


func _manual_save() -> void:
	var err: String = sim.save_game(save_path("manual"))
	ui.toast("Saved." if err == "" else "Save failed: " + err)


func _manual_load() -> void:
	if not FileAccess.file_exists(save_path("manual")):
		ui.toast("No manual save yet.")
		return
	var err: String = sim.load_game(save_path("manual"), mod_roots())
	if err != "":
		ui.toast("Load failed: " + err)
		return
	hall.queue_free()
	hall = preload("res://scripts/hall.gd").new()
	add_child(hall)
	refresh()
	ui.toast("Loaded the manual save.")


func _build_game() -> void:
	hall = preload("res://scripts/hall.gd").new()
	add_child(hall)
	camera = Camera3D.new()
	camera.fov = 50
	add_child(camera)
	_place_camera()
	ui = preload("res://scripts/ui.gd").new()
	add_child(ui)
	ui.speed_changed.connect(_set_speed)
	ui.member_selected.connect(_select)
	ui.command.connect(_send)
	ui.open_expedition.connect(_open_planner)
	ui.build_requested.connect(func(kind: String, w: int, h: int):
		placing = kind
		placing_size = Vector2i(w, h))
	ui.save_requested.connect(_manual_save)
	ui.load_requested.connect(_manual_load)
	ui.set_commitment(sim.is_commitment())
	_set_speed(1)
	refresh()
	if snap.get("members", []).size() > 0:
		_select(int(snap["members"][0]["id"]))


func _parse_args() -> Dictionary:
	var out := {}
	var a := OS.get_cmdline_user_args()
	var i := 0
	while i < a.size():
		var k: String = a[i].trim_prefix("--")
		if i + 1 < a.size() and not a[i + 1].begins_with("--"):
			out[k] = a[i + 1]
			i += 2
		else:
			out[k] = "1"
			i += 1
	return out


func _place_camera() -> void:
	camera.position = cam_target + Vector3(0, cam_dist * 0.75, cam_dist * 0.66)
	camera.look_at(cam_target, Vector3.UP)


func _set_speed(s: int) -> void:
	speed = s
	ui.set_speed(s)


func _select(id: int) -> void:
	ui.selected_id = id
	hall.selected_id = id
	refresh()


func _send(json: String) -> void:
	var err: String = sim.send_command(json)
	ui.show_error(err)
	refresh()


func refresh() -> void:
	var parsed = JSON.parse_string(sim.snapshot_json(60))
	if parsed is Dictionary:
		snap = parsed
		hall.sync(snap)
		ui.update(snap)
		if dungeon:
			dungeon.sync(snap)


func _process(delta: float) -> void:
	frames += 1
	if args.has("menu-new") and menu != null and frames == 5:
		_on_menu_new(3, "hearth_keeper", "Test Company", true)
	if args.has("menu-new") and frames == 30:
		print("MENU %s: %d members, commitment=%s" % ["OK" if snap.get("members", []).size() >= 10 else "FAIL", snap.get("members", []).size(), sim.is_commitment()])
		get_tree().quit()
	if args.has("screenshot") and frames == int(args.get("frames", "90")):
		_screenshot(args["screenshot"])
	if ui == null:
		return
	if args.has("tab") and frames == 5:
		ui.select_tab(int(args["tab"]))
		if args.has("room"):
			hall.select_room(int(args["room"]))
			ui.selected_room = int(args["room"])
			refresh()
	if args.has("planner") and frames == 10:
		_open_planner()
		planner.select_dungeon(args["planner"])
	if args.has("autoplay") and frames == 10:
		_open_planner()
		planner.select_dungeon(args["autoplay"])
		planner._start()
	if sim.in_expedition():
		if dungeon == null:
			_enter_dungeon()
		dungeon.tick(delta)
	else:
		if dungeon != null:
			_leave_dungeon()
		minute_accum += delta * SPEEDS[speed] * 60.0 / HOUR_SECONDS
		var n := int(minute_accum)
		if n > 0:
			minute_accum -= n
			var hour_before := int(snap.get("tick", 0))
			sim.advance_minutes(n)
			var ps = JSON.parse_string(sim.people_json())
			if ps is Dictionary:
				if int(ps.get("tick", 0)) != hour_before:
					refresh()  # a new hour: the full picture (log, needs, letters)
				hall.move_people(ps)
				ui.update_doing(ps)
				clock_minute = int(ps.get("minute", 0))
				ui.set_minute(clock_minute)
			var day := int(snap.get("tick", 0)) / 24
			if day != last_autosave_day:
				last_autosave_day = day
				_autosave()
	hall.update_positions(delta, SPEEDS[speed], minute_accum)
	hall.set_time_of_day(float(int(snap.get("hour", 12))) + (clock_minute + minute_accum) / 60.0)
	if placing != "" and dungeon == null:
		var cell: Vector2i = hall.ground_cell(camera, get_viewport().get_mouse_position())
		hall.show_ghost(placing_size, cell)
	_camera_input(delta)


func _camera_input(delta: float) -> void:
	var move := Vector3.ZERO
	if Input.is_key_pressed(KEY_W) or Input.is_key_pressed(KEY_UP):
		move.z -= 1
	if Input.is_key_pressed(KEY_S) or Input.is_key_pressed(KEY_DOWN):
		move.z += 1
	if Input.is_key_pressed(KEY_A) or Input.is_key_pressed(KEY_LEFT):
		move.x -= 1
	if Input.is_key_pressed(KEY_D) or Input.is_key_pressed(KEY_RIGHT):
		move.x += 1
	if move != Vector3.ZERO:
		cam_target += move.normalized() * delta * cam_dist * 0.8
		_place_camera()


func _unhandled_input(event: InputEvent) -> void:
	if ui == null:
		return
	if event is InputEventMouseButton and event.pressed:
		if event.button_index == MOUSE_BUTTON_WHEEL_UP:
			cam_dist = max(8.0, cam_dist - 2.0)
			_place_camera()
		elif event.button_index == MOUSE_BUTTON_WHEEL_DOWN:
			cam_dist = min(70.0, cam_dist + 2.0)
			_place_camera()
		elif event.button_index == MOUSE_BUTTON_RIGHT and placing != "":
			placing = ""
			hall.hide_ghost()
		elif event.button_index == MOUSE_BUTTON_LEFT:
			if dungeon:
				dungeon.click(camera, event.position)
			elif placing != "":
				var cell: Vector2i = hall.ground_cell(camera, event.position)
				_send(JSON.stringify({"type": "BuildRoom", "kind": placing, "x": cell.x, "y": cell.y}))
				placing = ""
				hall.hide_ghost()
			else:
				var id: int = hall.pick(camera, event.position)
				if id != 0:
					_select(id)
				else:
					var room: int = hall.room_at(hall.ground_cell(camera, event.position))
					hall.select_room(room)
					ui.selected_room = room
					refresh()
	elif event is InputEventKey and event.pressed and event.keycode == KEY_SPACE:
		if dungeon:
			dungeon.toggle_pause()
		else:
			_set_speed(0 if speed != 0 else 1)


func _open_planner() -> void:
	if planner != null or sim.in_expedition():
		return
	planner = load("res://scripts/planner.gd").new()
	planner.snap = snap
	add_child(planner)
	planner.start.connect(func(json: String):
		var err: String = sim.send_command(json)
		if err != "":
			planner.show_error(err)
		else:
			planner.queue_free()
			planner = null
			refresh())
	planner.closed.connect(func():
		planner.queue_free()
		planner = null)


func _enter_dungeon() -> void:
	dungeon = load("res://scripts/dungeon.gd").new()
	dungeon.sim = sim
	dungeon.main = self
	if args.has("fast"):
		dungeon.speed = 3
	add_child(dungeon)
	hall.visible = false
	ui.visible = false
	cam_target = Vector3(-3, 0, 1)
	cam_dist = 22.0
	_place_camera()
	refresh()


func _leave_dungeon() -> void:
	dungeon.queue_free()
	dungeon = null
	hall.visible = true
	ui.visible = true
	cam_target = Vector3(3, 0, 6)
	cam_dist = 40.0
	_place_camera()
	refresh()
	# The report: the expedition log plus any letters it caused (deaths, grief, loot).
	var lines: Array = snap["last_expedition_log"].duplicate()
	for e in snap["log"].slice(max(0, snap["log"].size() - 25)):
		if e["letter"] and not lines.has(e["text"]):
			lines.append(e["text"].split("\n")[0])
	ui.show_report(lines)
	_autosave()
	if args.has("quit-when-done"):
		for l in lines:
			print("report: ", l)
		get_tree().quit()


func _screenshot(path: String) -> void:
	await RenderingServer.frame_post_draw
	var img := get_viewport().get_texture().get_image()
	img.save_png(path)
	print("screenshot saved: ", path)
	get_tree().quit()


## Headless self-check: run the game for a while and assert the bridge works end to end.
func _smoke_test() -> void:
	var ok := true
	var n_members: int = snap["members"].size()
	print("smoke: %d members, date %s" % [n_members, snap["date"]])
	ok = ok and n_members >= 10
	var berr: String = sim.send_command(JSON.stringify({"type": "BuildRoom", "kind": "alchemy_lab", "x": 36, "y": 21}))
	print("smoke: build alchemy lab -> '%s'" % berr)
	ok = ok and berr == ""
	sim.advance_hours(24 * 30)
	refresh()
	print("smoke: after 30 days: %s, %d log entries" % [snap["date"], snap["log"].size()])
	ok = ok and snap["log"].size() > 0
	# Pick a party and run an expedition to the end through the bridge.
	var party := []
	for m in snap["members"]:
		if not m["laid_up"] and m["activity"] != "Sulking" and party.size() < 5:
			party.append(int(m["id"]))
	var err: String = sim.send_command(JSON.stringify({"type": "StartExpedition", "spec": {"dungeon": "ember_mines", "party": party}}))
	print("smoke: start expedition -> '%s'" % err)
	ok = ok and err == ""
	var steps := 0
	while sim.in_expedition() and steps < 20000:
		sim.step_expedition(10)
		steps += 10
	refresh()
	print("smoke: expedition finished after %d steps; last log: %s" % [steps, snap["log"][-1]["text"]])
	ok = ok and not sim.in_expedition()
	var path := save_path("smoke_test")
	var serr: String = sim.save_game(path)
	var lerr: String = sim.load_game(path, PackedStringArray())
	refresh()
	print("smoke: save -> '%s', load -> '%s', %d members after load" % [serr, lerr, snap["members"].size()])
	ok = ok and serr == "" and lerr == "" and snap["members"].size() > 0
	DirAccess.remove_absolute(path)
	print("SMOKE %s" % ("PASS" if ok else "FAIL"))
	get_tree().quit(0 if ok else 1)
