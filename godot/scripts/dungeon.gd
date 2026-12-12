extends Node3D
## Dungeon view: the current fight in 3D (party, enemies, ground hazards, casts), real-time
## with pause. Orders: click an enemy to focus it, pull back, use cooldowns now.
## Plays the sim's fixed combat steps at the chosen speed; the sim decides everything.

var sim
var main
var snap := {}
var paused := false
var speed := 1
var step_accum := 0.0
var between_wait := 0.0
var final_log: Array = []
var units := {}  # idx -> {node, bar, bar_bg, label}
var hazards: Array = []
var ui: CanvasLayer
var header: Label
var events_text: RichTextLabel
var frames_box: VBoxContainer
var pause_button: Button
var focus_idx := -1

const SPEEDS := [1, 2, 4, 8]
const CLASS_COLORS := {
	"warrior": Color(0.70, 0.45, 0.25), "mage": Color(0.35, 0.55, 0.95), "priest": Color(0.95, 0.95, 0.90),
	"rogue": Color(0.95, 0.85, 0.30), "hunter": Color(0.40, 0.75, 0.35), "shapeshifter": Color(0.95, 0.55, 0.20),
	"pact_caster": Color(0.60, 0.35, 0.80),
}


func _ready() -> void:
	_build_arena()
	_build_ui()


func _mat(c: Color, transparent := false) -> StandardMaterial3D:
	var m := StandardMaterial3D.new()
	m.albedo_color = c
	m.roughness = 0.85
	if transparent:
		m.transparency = BaseMaterial3D.TRANSPARENCY_ALPHA
		m.shading_mode = BaseMaterial3D.SHADING_MODE_UNSHADED
	return m


func _build_arena() -> void:
	var env := WorldEnvironment.new()
	var e := Environment.new()
	e.background_mode = Environment.BG_COLOR
	e.background_color = Color(0.06, 0.04, 0.04)
	e.ambient_light_source = Environment.AMBIENT_SOURCE_COLOR
	e.ambient_light_color = Color(0.9, 0.6, 0.5)
	e.ambient_light_energy = 0.5
	env.environment = e
	add_child(env)
	var light := DirectionalLight3D.new()
	light.rotation_degrees = Vector3(-60, 20, 0)
	light.light_color = Color(1.0, 0.75, 0.55)
	light.shadow_enabled = true
	add_child(light)
	var floor := MeshInstance3D.new()
	var plane := PlaneMesh.new()
	plane.size = Vector2(44, 30)
	floor.mesh = plane
	floor.material_override = _mat(Color(0.22, 0.17, 0.15))
	add_child(floor)
	# Pillars and braziers for atmosphere.
	for x in [-16, -6, 6, 16]:
		for z in [-12, 12]:
			var p := MeshInstance3D.new()
			var cyl := CylinderMesh.new()
			cyl.top_radius = 0.6
			cyl.bottom_radius = 0.8
			cyl.height = 4.0
			p.mesh = cyl
			p.position = Vector3(x, 2, z)
			p.material_override = _mat(Color(0.3, 0.26, 0.24))
			add_child(p)
			var fire := OmniLight3D.new()
			fire.light_color = Color(1.0, 0.5, 0.2)
			fire.omni_range = 8
			fire.position = Vector3(x, 4.5, z)
			add_child(fire)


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
	header.custom_minimum_size = Vector2(620, 0)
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
	if paused:
		return
	var e = snap.get("expedition")
	if e is Dictionary and e["phase"] == "Between":
		# Short beat between encounters so the player can read the gathering report.
		between_wait += delta * SPEEDS[speed]
		if between_wait < 2.0:
			return
		between_wait = 0.0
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


func _make_unit(u: Dictionary) -> Dictionary:
	var root := Node3D.new()
	var body := MeshInstance3D.new()
	var size := 1.0
	if u["enemy"]:
		var box := BoxMesh.new()
		size = 3.0 if u["boss"] else 1.2
		box.size = Vector3(size, size * 1.2, size)
		body.mesh = box
		body.position = Vector3(0, size * 0.6, 0)
	else:
		var cap := CapsuleMesh.new()
		cap.radius = 0.35
		cap.height = 1.6
		body.mesh = cap
		body.position = Vector3(0, 0.8, 0)
	body.material_override = _mat(_unit_color(u))
	root.add_child(body)
	var label := Label3D.new()
	label.font_size = 30
	label.pixel_size = 0.01
	label.outline_size = 8
	label.billboard = BaseMaterial3D.BILLBOARD_ENABLED
	label.position = Vector3(0, size * 1.2 + 1.0, 0)
	root.add_child(label)
	var bar_bg := MeshInstance3D.new()
	var bb := BoxMesh.new()
	bb.size = Vector3(1.6, 0.12, 0.12)
	bar_bg.mesh = bb
	bar_bg.position = Vector3(0, size * 1.2 + 0.55, 0)
	bar_bg.material_override = _mat(Color(0.1, 0.1, 0.1))
	root.add_child(bar_bg)
	var bar := MeshInstance3D.new()
	var bm := BoxMesh.new()
	bm.size = Vector3(1.6, 0.14, 0.14)
	bar.mesh = bm
	bar.position = bar_bg.position
	bar.material_override = _mat(Color(0.2, 0.85, 0.3) if not u["enemy"] else Color(0.9, 0.2, 0.2))
	root.add_child(bar)
	add_child(root)
	root.position = Vector3(u["x"], 0, u["z"])
	return {"node": root, "label": label, "bar": bar, "body": body}


func sync(s: Dictionary) -> void:
	snap = s
	var e = s.get("expedition")
	if not (e is Dictionary):
		return
	final_log = e["log"]
	header.text = "%s — %s (%d/%d)  %.0fs  %s" % [e["dungeon_name"], e["encounter_name"], int(e["encounter"]) + 1, int(e["encounter_count"]), e["time"], "[PAUSED]" if paused else ""]
	if e["phase"] == "Between":
		header.text += "  — encounter cleared, moving on..."
	# A new encounter replaces the units.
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
		node.position = node.position.lerp(Vector3(u["x"], 0, u["z"]), 0.5)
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
		node.rotation_degrees.z = 90.0 if state in ["Downed", "Dead"] else 0.0
		node.visible = state != "Fled"
	for idx in units.keys():
		if not seen.has(idx):
			units[idx]["node"].queue_free()
			units.erase(idx)
	# Hazards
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
	# Party frames
	for c in frames_box.get_children():
		c.queue_free()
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
	var t := ""
	for line in e["log"].slice(max(0, e["log"].size() - 4)):
		t += "[color=#c0c0ff]%s[/color]\n" % line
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
