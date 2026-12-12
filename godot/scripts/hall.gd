extends Node3D
## The guild hall in 3D: rooms laid out on a plain, members walking to the room their
## current activity belongs to, gravestones in the memorial hall. Presentation only.

const ROOMS := {
	"Barracks": {"pos": Vector3(-14, 0, -8), "size": Vector2(9, 7), "color": Color(0.45, 0.38, 0.30)},
	"Dining Hall": {"pos": Vector3(-3, 0, -8), "size": Vector2(9, 7), "color": Color(0.55, 0.42, 0.25)},
	"Workshop": {"pos": Vector3(8, 0, -8), "size": Vector2(9, 7), "color": Color(0.40, 0.40, 0.45)},
	"Temple": {"pos": Vector3(19, 0, -8), "size": Vector2(8, 7), "color": Color(0.75, 0.70, 0.50)},
	"Training Yard": {"pos": Vector3(-14, 0, 4), "size": Vector2(9, 9), "color": Color(0.50, 0.55, 0.35)},
	"Common Room": {"pos": Vector3(-3, 0, 4), "size": Vector2(9, 9), "color": Color(0.55, 0.35, 0.35)},
	"Infirmary": {"pos": Vector3(8, 0, 4), "size": Vector2(9, 7), "color": Color(0.70, 0.72, 0.75)},
	"Nursery": {"pos": Vector3(19, 0, 4), "size": Vector2(8, 7), "color": Color(0.65, 0.55, 0.65)},
	"Memorial Hall": {"pos": Vector3(3, 0, 15), "size": Vector2(14, 6), "color": Color(0.30, 0.30, 0.38)},
	"Gate": {"pos": Vector3(-14, 0, 15), "size": Vector2(7, 5), "color": Color(0.35, 0.30, 0.25)},
}

const ACTIVITY_ROOM := {
	"Sleep": "Barracks", "Eat": "Dining Hall", "Work": "Workshop", "Train": "Training Yard",
	"Socialize": "Common Room", "Pray": "Temple", "Leisure": "Common Room",
	"Recovering": "Infirmary", "Sulking": "Barracks", "Expedition": "Gate",
}

const CLASS_COLORS := {
	"warrior": Color(0.70, 0.45, 0.25), "mage": Color(0.35, 0.55, 0.95), "priest": Color(0.95, 0.95, 0.90),
	"rogue": Color(0.95, 0.85, 0.30), "hunter": Color(0.40, 0.75, 0.35), "shapeshifter": Color(0.95, 0.55, 0.20),
	"pact_caster": Color(0.60, 0.35, 0.80),
}

var people := {}  # id -> {node, target, label}
var graves := {}  # id -> Node3D
var selected_id := 0


func _ready() -> void:
	_build_environment()
	for room_name in ROOMS:
		_build_room(room_name, ROOMS[room_name])


func _build_environment() -> void:
	var env := WorldEnvironment.new()
	var e := Environment.new()
	e.background_mode = Environment.BG_COLOR
	e.background_color = Color(0.16, 0.18, 0.22)
	e.ambient_light_source = Environment.AMBIENT_SOURCE_COLOR
	e.ambient_light_color = Color(0.75, 0.75, 0.8)
	e.ambient_light_energy = 0.6
	env.environment = e
	add_child(env)
	var sun := DirectionalLight3D.new()
	sun.rotation_degrees = Vector3(-55, -35, 0)
	sun.light_energy = 1.1
	sun.shadow_enabled = true
	add_child(sun)
	var ground := MeshInstance3D.new()
	var plane := PlaneMesh.new()
	plane.size = Vector2(70, 50)
	ground.mesh = plane
	ground.position = Vector3(2, -0.05, 3)
	ground.material_override = _mat(Color(0.28, 0.36, 0.24))
	add_child(ground)


func _mat(c: Color) -> StandardMaterial3D:
	var m := StandardMaterial3D.new()
	m.albedo_color = c
	m.roughness = 0.9
	return m


func _build_room(room_name: String, r: Dictionary) -> void:
	var floor := MeshInstance3D.new()
	var box := BoxMesh.new()
	box.size = Vector3(r.size.x, 0.2, r.size.y)
	floor.mesh = box
	floor.position = r.pos
	floor.material_override = _mat(r.color)
	add_child(floor)
	# Low walls on three sides, open to the south.
	for side in [Vector3(0, 0, -1), Vector3(-1, 0, 0), Vector3(1, 0, 0)]:
		var wall := MeshInstance3D.new()
		var wb := BoxMesh.new()
		if side.z != 0:
			wb.size = Vector3(r.size.x, 1.2, 0.25)
		else:
			wb.size = Vector3(0.25, 1.2, r.size.y)
		wall.mesh = wb
		wall.position = r.pos + Vector3(side.x * r.size.x / 2, 0.6, side.z * r.size.y / 2)
		wall.material_override = _mat(r.color.darkened(0.35))
		add_child(wall)
	var label := Label3D.new()
	label.text = room_name
	label.font_size = 64
	label.pixel_size = 0.01
	label.outline_size = 12
	label.position = r.pos + Vector3(0, 1.6, -r.size.y / 2)
	label.billboard = BaseMaterial3D.BILLBOARD_ENABLED
	add_child(label)


func _spot(room_name: String, id: int) -> Vector3:
	var r: Dictionary = ROOMS[room_name]
	var h := hash(id)
	var fx := float(h % 1000) / 1000.0 - 0.5
	var fz := float((h / 1000) % 1000) / 1000.0 - 0.5
	return r.pos + Vector3(fx * (r.size.x - 1.5), 0.1, fz * (r.size.y - 1.5))


func _make_person(m: Dictionary, child: bool) -> Dictionary:
	var root := Node3D.new()
	var body := MeshInstance3D.new()
	var cap := CapsuleMesh.new()
	cap.radius = 0.32 if not child else 0.2
	cap.height = 1.5 if not child else 0.9
	body.mesh = cap
	body.position = Vector3(0, cap.height / 2, 0)
	body.material_override = _mat(CLASS_COLORS.get(m["class"], Color.GRAY))
	root.add_child(body)
	var label := Label3D.new()
	label.font_size = 28
	label.pixel_size = 0.01
	label.outline_size = 8
	label.billboard = BaseMaterial3D.BILLBOARD_ENABLED
	label.position = Vector3(0, cap.height + 0.4, 0)
	root.add_child(label)
	var ring := MeshInstance3D.new()
	var torus := TorusMesh.new()
	torus.inner_radius = 0.45
	torus.outer_radius = 0.6
	ring.mesh = torus
	ring.position = Vector3(0, 0.05, 0)
	ring.material_override = _mat(Color(1, 0.9, 0.2))
	ring.visible = false
	root.add_child(ring)
	add_child(root)
	return {"node": root, "label": label, "ring": ring, "target": root.position}


## Bring the 3D hall in line with a snapshot.
func sync(snap: Dictionary) -> void:
	var seen := {}
	for group in ["members", "children"]:
		for m in snap.get(group, []):
			var id := int(m["id"])
			seen[id] = true
			var room: String = "Nursery" if group == "children" else ACTIVITY_ROOM.get(m["activity"], "Common Room")
			if not people.has(id):
				people[id] = _make_person(m, group == "children")
				people[id]["node"].position = _spot(room, id)
			var p: Dictionary = people[id]
			p["target"] = _spot(room, id)
			p["node"].visible = m["activity"] != "Expedition"
			var mood: float = m["mood"]
			var mood_col := Color(0.9, 0.3, 0.3) if mood < 25 else (Color(0.95, 0.8, 0.3) if mood < 45 else Color(0.6, 0.95, 0.6))
			p["label"].text = m["name"]
			p["label"].modulate = mood_col
			p["ring"].visible = id == selected_id
	for id in people.keys():
		if not seen.has(id):
			people[id]["node"].queue_free()
			people.erase(id)
	var i := 0
	for f in snap.get("fallen", []):
		var fid := int(f["id"])
		if not graves.has(fid):
			graves[fid] = _make_grave(f, i)
		i += 1


func _make_grave(f: Dictionary, index: int) -> Node3D:
	var r: Dictionary = ROOMS["Memorial Hall"]
	var root := Node3D.new()
	var stone := MeshInstance3D.new()
	var box := BoxMesh.new()
	box.size = Vector3(0.8, 1.0, 0.25)
	stone.mesh = box
	stone.position = Vector3(0, 0.5, 0)
	stone.material_override = _mat(Color(0.6, 0.6, 0.62))
	root.add_child(stone)
	var label := Label3D.new()
	label.text = f["name"]
	label.font_size = 32
	label.pixel_size = 0.01
	label.outline_size = 8
	label.billboard = BaseMaterial3D.BILLBOARD_ENABLED
	label.position = Vector3(0, 1.4, 0)
	root.add_child(label)
	var col := index % 8
	var row := index / 8
	root.position = r.pos + Vector3(-r.size.x / 2 + 1.2 + col * 1.6, 0.1, -1.5 + row * 1.6)
	add_child(root)
	return root


func update_positions(delta: float) -> void:
	for id in people:
		var p: Dictionary = people[id]
		var node: Node3D = p["node"]
		var to: Vector3 = p["target"] - node.position
		var dist := to.length()
		if dist > 0.05:
			node.position += to / dist * min(dist, 4.0 * delta)
			if Vector2(to.x, to.z).length() > 0.01:
				node.look_at(node.position + Vector3(to.x, 0, to.z), Vector3.UP)


## Screen-space pick: the person nearest to a screen point (within 40 px), or 0.
func pick(camera: Camera3D, screen_pos: Vector2) -> int:
	var best := 0
	var best_d := 40.0
	for id in people:
		var node: Node3D = people[id]["node"]
		if not node.visible:
			continue
		var sp := camera.unproject_position(node.position + Vector3(0, 0.8, 0))
		var d := sp.distance_to(screen_pos)
		if d < best_d:
			best_d = d
			best = id
	return best
