extends Node3D
## Dungeon view: the whole dungeon map (rooms joined by passages), the party walking it in a
## column behind their leader, enemies waiting in rooms, ore veins and caches, gatherers at
## work, and fights played out in the room where they happen (real time with pause).
## Orders during a fight: click an enemy to focus it, pull back, use cooldowns now.
## Plays the sim's fixed steps at the chosen speed; the sim decides everything.

var sim
var main
var snap := {}
var paused := false
var speed := 1
var step_accum := 0.0
var final_log: Array = []
var units := {}  # idx -> {node, bar, label, body, name}
var hazards: Array = []
var ui: CanvasLayer
var header: Label
var events_text: RichTextLabel
var frames_box: VBoxContainer
var pause_button: Button
var focus_idx := -1
var map_built := false
var rooms: Array = []  # per room: {floor, label, state}
var waiting := {}  # "room:slot" -> Node3D
var node_meshes := {}  # "room:k" -> {node, done}
var caches := {}  # room index -> Node3D
var walkers := {}  # char id -> {node, body}
var clock := 0.0
var mats := {}

const Models = preload("res://scripts/models.gd")
const KK := "res://assets/kaykit/dungeon/"
const SPEEDS := [1, 2, 4, 8]
const CLASS_COLORS := {
	"warrior": Color(0.70, 0.45, 0.25), "mage": Color(0.35, 0.55, 0.95), "priest": Color(0.95, 0.95, 0.90),
	"rogue": Color(0.95, 0.85, 0.30), "hunter": Color(0.40, 0.75, 0.35), "shapeshifter": Color(0.95, 0.55, 0.20),
	"pact_caster": Color(0.60, 0.35, 0.80),
}
const NODE_COLORS := {"mining": Color(0.85, 0.45, 0.2), "herbalism": Color(0.55, 0.85, 0.4)}
const STATE_COLORS := {
	"Unexplored": Color(0.16, 0.13, 0.12), "Cleared": Color(0.30, 0.25, 0.21),
	"Sneaked": Color(0.22, 0.22, 0.28), "Skipped": Color(0.20, 0.14, 0.14),
}


func _ready() -> void:
	_build_environment()
	_build_ui()


func _mat(c: Color, transparent := false, emission := 0.0) -> StandardMaterial3D:
	var key := "%s|%s|%s" % [c.to_html(), transparent, emission]
	if mats.has(key):
		return mats[key]
	var m := StandardMaterial3D.new()
	m.albedo_color = c
	m.roughness = 0.85
	if transparent:
		m.transparency = BaseMaterial3D.TRANSPARENCY_ALPHA
		m.shading_mode = BaseMaterial3D.SHADING_MODE_UNSHADED
	if emission > 0.0:
		m.emission_enabled = true
		m.emission = c
		m.emission_energy_multiplier = emission
	mats[key] = m
	return m


func _box(parent: Node3D, size: Vector3, pos: Vector3, col: Color, emission := 0.0) -> MeshInstance3D:
	var mi := MeshInstance3D.new()
	var b := BoxMesh.new()
	b.size = size
	mi.mesh = b
	mi.position = pos
	mi.material_override = _mat(col, false, emission)
	parent.add_child(mi)
	return mi


func _build_environment() -> void:
	var env := WorldEnvironment.new()
	var e := Environment.new()
	e.background_mode = Environment.BG_COLOR
	e.background_color = Color(0.03, 0.02, 0.02)
	e.ambient_light_source = Environment.AMBIENT_SOURCE_COLOR
	e.ambient_light_color = Color(0.9, 0.6, 0.5)
	e.ambient_light_energy = 0.45
	env.environment = e
	add_child(env)
	var light := DirectionalLight3D.new()
	light.rotation_degrees = Vector3(-60, 20, 0)
	light.light_color = Color(1.0, 0.75, 0.55)
	light.light_energy = 0.6
	light.shadow_enabled = true
	add_child(light)


## The map, once: passages under rooms, room floors with curbs, pillars and torches.
func _build_map(map: Array) -> void:
	map_built = true
	for i in map.size():
		var r: Dictionary = map[i]
		for j in r["links"]:
			var o: Dictionary = map[int(j)]
			var a := Vector3(r["x"], 0, r["z"])
			var b := Vector3(o["x"], 0, o["z"])
			var mid := (a + b) / 2.0
			var corridor := _box(self, Vector3(3.2, 0.1, a.distance_to(b)), mid + Vector3(0, -0.04, 0), Color(0.2, 0.16, 0.14))
			corridor.look_at_from_position(mid + Vector3(0, -0.04, 0), b + Vector3(0, -0.04, 0), Vector3.UP)
			var steps := int(a.distance_to(b) / 2.8)
			for k in steps + 1:
				var tile := Models.prop(KK + "floor_dirt_large.glb", 2.8, 2.8, corridor.rotation.y)
				if tile != null:
					tile.position = a.lerp(b, float(k) / maxf(steps, 1)) + Vector3(0, -0.02, 0)
					add_child(tile)
	for i in map.size():
		var r: Dictionary = map[i]
		var c := Vector3(r["x"], 0, r["z"])
		var w: float = r["w"]
		var h: float = r["h"]
		var floor := _box(self, Vector3(w, 0.2, h), c + Vector3(0, -0.1, 0), STATE_COLORS["Unexplored"])
		var nx := int(ceil(w / 2.8))
		var nz := int(ceil(h / 2.8))
		for ix in nx:
			for iz in nz:
				var tile := Models.prop(KK + "floor_tile_large.glb", w / nx, h / nz)
				if tile != null:
					tile.position = c + Vector3(-w / 2.0 + (ix + 0.5) * w / nx, 0.0, -h / 2.0 + (iz + 0.5) * h / nz)
					add_child(tile)
		# Back wall with mounted torches, for depth.
		var segs := int(w / 2.8)
		for k in segs:
			var wall := Models.prop(KK + "wall.glb")
			if wall != null:
				wall.position = c + Vector3(-w / 2.0 + (k + 0.5) * w / segs, 0, -h / 2.0 - 0.3)
				add_child(wall)
				if k % 3 == 1:
					var t := Models.prop(KK + "torch_mounted.glb")
					if t != null:
						t.position = wall.position + Vector3(0, 1.6, 0.45)
						add_child(t)
		var curb := Color(0.35, 0.3, 0.28)
		for side in [-1, 1]:
			_box(self, Vector3(w, 0.35, 0.4), c + Vector3(0, 0.17, side * h / 2.0), curb)
			_box(self, Vector3(0.4, 0.35, h), c + Vector3(side * w / 2.0, 0.17, 0), curb)
		for sx in [-1, 1]:
			for sz in [-1, 1]:
				var p := c + Vector3(sx * (w / 2.0 - 0.6), 0, sz * (h / 2.0 - 0.6))
				var model := Models.prop(KK + "pillar.glb")
				if model != null:
					model.position = p
					add_child(model)
					continue
				var pillar := MeshInstance3D.new()
				var cyl := CylinderMesh.new()
				cyl.top_radius = 0.45
				cyl.bottom_radius = 0.6
				cyl.height = 3.2
				pillar.mesh = cyl
				pillar.position = p + Vector3(0, 1.6, 0)
				pillar.material_override = _mat(Color(0.3, 0.26, 0.24))
				add_child(pillar)
		var torch := OmniLight3D.new()
		torch.light_color = Color(1.0, 0.55, 0.25)
		torch.omni_range = maxf(w, h) * 0.8
		torch.light_energy = 1.4
		torch.position = c + Vector3(0, 4.0, -h / 2.0 + 1.0)
		add_child(torch)
		if r["goal"]:
			_box(self, Vector3(6, 0.5, 3), c + Vector3(-w / 2.0 + 4.0, 0.25, -h / 2.0 + 2.5), Color(0.25, 0.22, 0.22))
			_box(self, Vector3(1.4, 0.4, 1.0), c + Vector3(-w / 2.0 + 4.0, 0.7, -h / 2.0 + 2.5), Color(1.0, 0.45, 0.1), 3.0)
		var label := Label3D.new()
		label.fixed_size = true
		label.pixel_size = 0.0006
		label.font_size = 30
		label.outline_size = 10
		label.no_depth_test = true
		label.billboard = BaseMaterial3D.BILLBOARD_ENABLED
		label.position = c + Vector3(0, 3.6, -h / 2.0)
		add_child(label)
		rooms.append({"floor": floor, "label": label, "state": ""})


func _update_map(map: Array) -> void:
	var seen_wait := {}
	var seen_nodes := {}
	for i in map.size():
		var r: Dictionary = map[i]
		var info: Dictionary = rooms[i]
		var state: String = r["state"]
		if info["state"] != state:
			info["state"] = state
			info["floor"].material_override = _mat(STATE_COLORS.get(state, STATE_COLORS["Unexplored"]))
		var tag := {"Unexplored": "", "Cleared": "  ✓", "Sneaked": "  (sneaked past)", "Skipped": "  (skipped)"}
		info["label"].text = str(r["name"]) + str(tag.get(state, ""))
		info["label"].modulate = Color(1, 1, 1, 0.9) if state != "Skipped" else Color(0.75, 0.6, 0.6, 0.8)
		for slot in r["enemies"].size():
			var en: Array = r["enemies"][slot]
			var key := "%d:%d" % [i, slot]
			seen_wait[key] = true
			if not waiting.has(key):
				var n := Node3D.new()
				var s := 3.0 if en[1] else 1.1
				var fig := _enemy_figure(en[4])
				if fig.is_empty():
					_box(n, Vector3(s, s * 1.2, s), Vector3(0, s * 0.6, 0), Color(0.85, 0.25, 0.2) if en[1] else Color(0.55, 0.28, 0.24))
				else:
					n.add_child(fig["node"])
					Models.play(fig, "Idle")
					s = 1.6 * float(en[4].get("scale", 1.0))
				var l := Label3D.new()
				l.text = en[0]
				l.font_size = 26
				l.pixel_size = 0.01
				l.outline_size = 8
				l.billboard = BaseMaterial3D.BILLBOARD_ENABLED
				l.position = Vector3(0, s * 1.2 + 0.6, 0)
				l.modulate = Color(1, 0.75, 0.7)
				n.add_child(l)
				n.position = Vector3(en[2], 0, en[3])
				add_child(n)
				waiting[key] = n
			# Facing the party's side of the room, swaying a little.
			waiting[key].rotation.y = -PI / 2.0 + sin(clock * 0.7 + slot) * 0.3
		for k in r["nodes"].size():
			var nd: Array = r["nodes"][k]
			var key := "%d:%d" % [i, k]
			seen_nodes[key] = true
			if not node_meshes.has(key):
				var n := Node3D.new()
				var col: Color = NODE_COLORS.get(str(nd[1]), Color(0.8, 0.8, 0.8))
				for q in 4:
					var off := Vector3((q % 2) * 0.6 - 0.3, 0, (q / 2) * 0.5 - 0.25)
					_box(n, Vector3(0.6, 0.5 + q * 0.15, 0.5), off + Vector3(0, 0.3, 0), Color(0.3, 0.27, 0.26))
				var glow := _box(n, Vector3(0.5, 0.3, 0.5), Vector3(0, 0.75, 0), col, 2.0)
				var l := Label3D.new()
				l.text = nd[0]
				l.font_size = 22
				l.pixel_size = 0.01
				l.outline_size = 6
				l.billboard = BaseMaterial3D.BILLBOARD_ENABLED
				l.position = Vector3(0, 1.5, 0)
				n.add_child(l)
				n.position = Vector3(nd[2], 0, nd[3])
				add_child(n)
				node_meshes[key] = {"node": n, "glow": glow}
			node_meshes[key]["glow"].visible = not nd[4]
		var has_cache: bool = r["cache"]
		if has_cache and not caches.has(i):
			var chest: Node3D = Models.prop(KK + "chest_gold.glb", 1.1, 0.95)
			if chest == null:
				chest = Node3D.new()
				_box(chest, Vector3(1.0, 0.6, 0.7), Vector3(0, 0.3, 0), Color(0.45, 0.3, 0.15))
				_box(chest, Vector3(1.05, 0.12, 0.75), Vector3(0, 0.62, 0), Color(0.85, 0.7, 0.25), 1.0)
			chest.position = Vector3(r["x"] + r["w"] / 2.0 - 2.0, 0, r["z"] + r["h"] / 2.0 - 2.0)
			add_child(chest)
			caches[i] = chest
		elif not has_cache and caches.has(i):
			caches[i].queue_free()
			caches.erase(i)
	for key in waiting.keys():
		if not seen_wait.has(key):
			waiting[key].queue_free()
			waiting.erase(key)


func _build_ui() -> void:
	ui = CanvasLayer.new()
	add_child(ui)
	var top := PanelContainer.new()
	top.set_anchors_and_offsets_preset(Control.PRESET_TOP_WIDE)
	top.offset_bottom = 44
	ui.add_child(top)
	var h := HBoxContainer.new()
	h.add_theme_constant_override("separation", 10)
	top.add_child(h)
	header = Label.new()
	header.custom_minimum_size = Vector2(700, 0)
	h.add_child(header)
	pause_button = Button.new()
	pause_button.text = "Pause"
	pause_button.pressed.connect(toggle_pause)
	h.add_child(pause_button)
	for i in SPEEDS.size():
		var b := Button.new()
		b.text = "%dx" % SPEEDS[i]
		b.pressed.connect(func(): speed = i)
		h.add_child(b)
	var cd := Button.new()
	cd.text = "Use cooldowns!"
	cd.pressed.connect(func(): _order({"UseCooldowns": null}))
	h.add_child(cd)
	var back := Button.new()
	back.text = "Pull back"
	back.pressed.connect(func(): _order({"PullBack": null}))
	h.add_child(back)
	var hint := Label.new()
	hint.text = "Click an enemy to focus it. Space pauses."
	h.add_child(hint)
	var side := PanelContainer.new()
	side.set_anchors_and_offsets_preset(Control.PRESET_LEFT_WIDE)
	side.offset_top = 50
	side.offset_right = 260
	side.offset_bottom = -200
	ui.add_child(side)
	frames_box = VBoxContainer.new()
	side.add_child(frames_box)
	var bottom := PanelContainer.new()
	bottom.set_anchors_and_offsets_preset(Control.PRESET_BOTTOM_WIDE)
	bottom.offset_top = -194
	ui.add_child(bottom)
	events_text = RichTextLabel.new()
	events_text.bbcode_enabled = true
	events_text.scroll_following = true
	bottom.add_child(events_text)


func _order(order) -> void:
	# serde externally-tagged enums: unit variants are plain strings.
	var o = order
	if order is Dictionary and order.values()[0] == null:
		o = order.keys()[0]
	var err: String = sim.send_command(JSON.stringify({"type": "CombatOrder", "order": o}))
	if err != "":
		events_text.append_text("[color=#ff8080]%s[/color]\n" % err)


func toggle_pause() -> void:
	paused = not paused
	pause_button.text = "Resume" if paused else "Pause"


func tick(delta: float) -> void:
	clock += delta
	_animate(delta)
	if paused:
		return
	step_accum += delta * SPEEDS[speed] / float(sim.combat_dt())
	var steps := int(step_accum)
	if steps > 0:
		step_accum -= steps
		sim.step_expedition(steps)
		main.refresh()


func _unit_color(u: Dictionary) -> Color:
	if u["enemy"]:
		return Color(0.85, 0.25, 0.2) if u["boss"] else Color(0.6, 0.3, 0.25)
	for m in snap.get("members", []):
		if int(m["id"]) == int(u["char_id"]):
			return CLASS_COLORS.get(m["class"], Color.GRAY)
	return Color.GRAY


func _enemy_figure(look) -> Dictionary:
	if not (look is Dictionary):
		return {}
	return Models.figure(str(look["model"]), float(look.get("scale", 1.0)), look.get("tint"))


func _class_of(char_id) -> String:
	for m in snap.get("members", []):
		if int(m["id"]) == int(char_id):
			return m["class"]
	return ""


func _person(col: Color, cls := "") -> Dictionary:
	var root := Node3D.new()
	var body := Node3D.new()
	root.add_child(body)
	var fig := Models.character(cls) if cls != "" else {}
	if not fig.is_empty():
		body.add_child(fig["node"])
		add_child(root)
		return {"node": root, "body": body, "fig": fig}
	var torso := MeshInstance3D.new()
	var cap := CapsuleMesh.new()
	cap.radius = 0.3
	cap.height = 1.25
	torso.mesh = cap
	torso.position = Vector3(0, 0.62, 0)
	torso.material_override = _mat(col)
	body.add_child(torso)
	var head := MeshInstance3D.new()
	var sph := SphereMesh.new()
	sph.radius = 0.2
	sph.height = 0.4
	head.mesh = sph
	head.position = Vector3(0, 1.45, 0)
	head.material_override = _mat(Color(0.93, 0.78, 0.65))
	body.add_child(head)
	add_child(root)
	return {"node": root, "body": body, "fig": {}}


func _make_unit(u: Dictionary) -> Dictionary:
	var root: Node3D
	var body: Node3D
	var size := 1.0
	var fig := {}
	if u["enemy"]:
		root = Node3D.new()
		size = 3.0 if u["boss"] else 1.2
		fig = _enemy_figure(u.get("look"))
		if fig.is_empty():
			body = _box(root, Vector3(size, size * 1.2, size), Vector3(0, size * 0.6, 0), _unit_color(u))
		else:
			body = Node3D.new()
			body.add_child(fig["node"])
			root.add_child(body)
			size = 1.2 * float(u["look"].get("scale", 1.0))
		add_child(root)
	else:
		var p := _person(_unit_color(u), _class_of(u["char_id"]))
		root = p["node"]
		body = p["body"]
		fig = p["fig"]
	var label := Label3D.new()
	label.font_size = 28
	label.pixel_size = 0.01
	label.outline_size = 8
	label.billboard = BaseMaterial3D.BILLBOARD_ENABLED
	label.position = Vector3(0, size * 1.2 + 1.0, 0)
	root.add_child(label)
	var bar_bg := _box(root, Vector3(1.6, 0.12, 0.12), Vector3(0, size * 1.2 + 0.55, 0), Color(0.1, 0.1, 0.1))
	var bar := _box(root, Vector3(1.6, 0.14, 0.14), bar_bg.position, Color(0.2, 0.85, 0.3) if not u["enemy"] else Color(0.9, 0.2, 0.2))
	root.position = Vector3(u["x"], 0, u["z"])
	return {"node": root, "label": label, "bar": bar, "body": body, "fig": fig}


## Walking column, gatherer at the node, idle huddle: positions from the party's spot.
func _update_walkers(e: Dictionary) -> void:
	var fighting: bool = e["phase"] == "Fighting"
	var seen := {}
	var pos := Vector3(e["party_x"], 0, e["party_z"])
	var heading := Vector3(e["heading_x"], 0, e["heading_z"])
	var side := Vector3(-heading.z, 0, heading.x)
	var gatherer = e["gatherer"]
	var k := 0
	for p in e["party"]:
		var id := int(p[0])
		seen[id] = true
		if not walkers.has(id):
			walkers[id] = _person(CLASS_COLORS.get(str(p[2]), Color.GRAY), str(p[2]))
			walkers[id]["node"].position = pos
			walkers[id]["target"] = pos
			walkers[id]["gathering"] = false
		var w: Dictionary = walkers[id]
		w["node"].visible = not fighting
		var target := pos - heading * (1.0 + (k / 2) * 1.4) + side * (0.7 if k % 2 == 0 else -0.7)
		if k == 0:
			target = pos + heading * 0.5  # the leader walks in front
		w["gathering"] = false
		if gatherer is Array and int(gatherer[0]) == id:
			target = Vector3(gatherer[1], 0, float(gatherer[2]) + 1.0)
			w["gathering"] = true
		w["target"] = target
		k += 1
	for id in walkers.keys():
		if not seen.has(id):
			walkers[id]["node"].queue_free()
			walkers.erase(id)


func _animate(delta: float) -> void:
	var rate: float = SPEEDS[speed]
	for id in walkers:
		var w: Dictionary = walkers[id]
		var n: Node3D = w["node"]
		var to: Vector3 = w["target"] - n.position
		var dist := to.length()
		var body: Node3D = w["body"]
		var wfig: Dictionary = w["fig"]
		if not wfig.is_empty():
			Models.play(wfig, "Walk" if dist > 0.3 else ("Gather" if w["gathering"] else "Idle"), maxf(1.0, rate))
			if dist > 0.05:
				n.position += to / dist * minf(dist, 4.0 * rate * delta)
				n.rotation.y = lerp_angle(n.rotation.y, atan2(-to.x, -to.z), clampf(delta * 8.0, 0, 1))
			continue
		if dist > 0.05:
			n.position += to / dist * minf(dist, 4.0 * rate * delta)
			n.rotation.y = lerp_angle(n.rotation.y, atan2(-to.x, -to.z), clampf(delta * 8.0, 0, 1))
		if dist > 0.3:
			body.position.y = absf(sin(clock * 10.0)) * 0.08
			body.rotation.x = 0.0
		elif w["gathering"]:
			body.position.y = -0.2 + 0.08 * sin(clock * 6.0)
			body.rotation.x = -0.5
		else:
			body.position.y = 0.0
			body.rotation.x = 0.0
	# Camera follows the party.
	var e = snap.get("expedition")
	if e is Dictionary and main != null:
		var focus := Vector3(e["party_x"], 0, e["party_z"])
		if units.size() > 0:  # in a fight, frame the fighters
			focus = Vector3.ZERO
			for idx in units:
				focus += units[idx]["node"].position
			focus /= units.size()
		main.cam_target = main.cam_target.lerp(focus, clampf(delta * 2.0, 0, 1))
		main._place_camera()


func sync(s: Dictionary) -> void:
	snap = s
	var e = s.get("expedition")
	if not (e is Dictionary):
		return
	if not map_built:
		_build_map(e["map"])
		main.cam_target = Vector3(e["party_x"], 0, e["party_z"])
	_update_map(e["map"])
	_update_walkers(e)
	final_log = e["log"]
	var doing := {"Walking": "on the move", "Pausing": "deciding...", "Fighting": "fighting %.0fs" % e["time"],
		"Gathering": "gathering", "Done": "done"}
	header.text = "%s — %s — %s   |   Leader: %s (%s)  %s" % [e["dungeon_name"], e["room_name"], doing.get(e["phase"], e["phase"]), e["leader"], str(e["leader_temper"]).to_lower(), "[PAUSED]" if paused else ""]
	# Fight units (absolute map positions).
	var seen := {}
	for u in e["units"]:
		var idx := int(u["idx"])
		seen[idx] = true
		if not units.has(idx) or units[idx].get("name", "") != u["name"]:
			if units.has(idx):
				units[idx]["node"].queue_free()
			units[idx] = _make_unit(u)
			units[idx]["name"] = u["name"]
		var v: Dictionary = units[idx]
		var node: Node3D = v["node"]
		var dest := Vector3(u["x"], 0, u["z"])
		var moving := node.position.distance_to(dest) > 0.05
		node.position = node.position.lerp(dest, 0.5)
		var ufig: Dictionary = v["fig"]
		if not ufig.is_empty():
			var st: String = u["state"]
			var act := "Fight"
			if st in ["Downed", "Dead"]:
				act = "Downed"
			elif moving:
				act = "Walk"
			elif u["casting"] or (not u["enemy"] and u["role"] in ["Healer", "Support"]):
				act = "Cast"
			Models.play(ufig, act, float(SPEEDS[speed]))
			# Face the target.
			var tgt = u.get("target")
			if tgt != null and units.has(int(tgt)):
				var to: Vector3 = units[int(tgt)]["node"].position - node.position
				if to.length() > 0.1:
					v["body"].rotation.y = atan2(-to.x, -to.z)
		var frac: float = clamp(u["hp"] / max(1.0, u["max_hp"]), 0.0, 1.0)
		v["bar"].scale = Vector3(max(frac, 0.001), 1, 1)
		v["bar"].position.x = -0.8 * (1.0 - frac)
		var state: String = u["state"]
		var txt: String = u["name"]
		if u["casting"]:
			txt += "\nCasting %s!" % u["casting"]
		if state != "Fighting":
			txt += " (%s)" % state.to_lower()
		if int(u["idx"]) == focus_idx:
			txt = "» " + txt + " «"
		v["label"].text = txt
		v["label"].modulate = Color(1, 0.4, 0.3) if u["casting"] else Color.WHITE
		if ufig.is_empty():
			node.rotation_degrees.z = 90.0 if state in ["Downed", "Dead"] else 0.0
		node.visible = state != "Fled"
	for idx in units.keys():
		if not seen.has(idx):
			units[idx]["node"].queue_free()
			units.erase(idx)
	for h in hazards:
		h.queue_free()
	hazards.clear()
	for hz in e["hazards"]:
		var disc := MeshInstance3D.new()
		var cyl := CylinderMesh.new()
		cyl.top_radius = hz["radius"]
		cyl.bottom_radius = hz["radius"]
		cyl.height = 0.05
		disc.mesh = cyl
		disc.position = Vector3(hz["x"], 0.04, hz["z"])
		disc.material_override = _mat(Color(1.0, 0.35, 0.05, 0.45), true)
		add_child(disc)
		hazards.append(disc)
	# Party frames: fight health, or who's along while exploring.
	for c in frames_box.get_children():
		c.queue_free()
	if e["units"].size() > 0:
		for u in e["units"]:
			if u["enemy"]:
				continue
			var l := Label.new()
			l.text = "%s  %d/%d %s" % [u["name"], int(u["hp"]), int(u["max_hp"]), "" if u["state"] == "Fighting" else u["state"].to_lower()]
			frames_box.add_child(l)
			var pb := ProgressBar.new()
			pb.max_value = u["max_hp"]
			pb.value = u["hp"]
			pb.show_percentage = false
			pb.custom_minimum_size = Vector2(240, 10)
			var fill := StyleBoxFlat.new()
			fill.bg_color = Color(0.25, 0.8, 0.3) if u["state"] == "Fighting" else Color(0.5, 0.2, 0.2)
			pb.add_theme_stylebox_override("fill", fill)
			frames_box.add_child(pb)
	else:
		for p in e["party"]:
			var l := Label.new()
			l.text = "%s%s" % [p[1], "  (leader)" if p[1] == e["leader"] else ""]
			frames_box.add_child(l)
		if e["haul"].size() > 0:
			var hl := Label.new()
			var parts := []
			for item in e["haul"]:
				parts.append("%d %s" % [int(item[1]), str(item[0]).to_lower()])
			hl.text = "\nHaul: " + ", ".join(parts)
			hl.autowrap_mode = TextServer.AUTOWRAP_WORD_SMART
			hl.custom_minimum_size = Vector2(240, 0)
			frames_box.add_child(hl)
	var t := ""
	var tail: int = 8 if e["phase"] != "Fighting" else 3
	for line in e["log"].slice(max(0, e["log"].size() - tail)):
		var col := "#c0c0ff"
		if "not worth" in line or "won't risk" in line or "passes" in line:
			col = "#a0a0a0"
		elif "insists" in line or "worth the detour" in line or "charges" in line:
			col = "#ffe08a"
		elif "sneak" in line or "creeps" in line or "spotted" in line:
			col = "#a0e0ff"
		t += "[color=%s]%s[/color]\n" % [col, line]
	if e["phase"] == "Fighting":
		for line in e["events"]:
			var col := "#e0e0e0"
			if "goes down" in line or "stands in" in line or "ate a" in line or "fumbles" in line:
				col = "#ff9080"
			elif "Victory" in line or "interrupts" in line:
				col = "#90ff90"
			t += "[color=%s]%s[/color]\n" % [col, line]
	events_text.text = t


func click(camera: Camera3D, pos: Vector2) -> void:
	var e = snap.get("expedition")
	if not (e is Dictionary):
		return
	var best := -1
	var best_d := 60.0
	for u in e["units"]:
		if not u["enemy"] or u["state"] != "Fighting":
			continue
		var sp := camera.unproject_position(Vector3(u["x"], 1.0, u["z"]))
		var d := sp.distance_to(pos)
		if d < best_d:
			best_d = d
			best = int(u["idx"])
	if best >= 0:
		focus_idx = best
		_order({"Focus": best})
