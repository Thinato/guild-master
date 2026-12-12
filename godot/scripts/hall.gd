extends Node3D
## The guild hall in 3D, built from the sim's room list: rooms on a grid (one cell = one
## meter), members walking to the room their activity uses, gravestones in the memorial hall,
## and a ghost box while placing a new room. Presentation only.

const ROOM_COLORS := {
	"barracks": Color(0.45, 0.38, 0.30), "dining_hall": Color(0.55, 0.42, 0.25),
	"workshop": Color(0.40, 0.40, 0.45), "temple": Color(0.75, 0.70, 0.50),
	"training_yard": Color(0.50, 0.55, 0.35), "common_room": Color(0.55, 0.35, 0.35),
	"infirmary": Color(0.70, 0.72, 0.75), "nursery": Color(0.65, 0.55, 0.65),
	"memorial_hall": Color(0.30, 0.30, 0.38), "storehouse": Color(0.42, 0.33, 0.25),
	"alchemy_lab": Color(0.35, 0.55, 0.45),
}

const CLASS_COLORS := {
	"warrior": Color(0.70, 0.45, 0.25), "mage": Color(0.35, 0.55, 0.95), "priest": Color(0.95, 0.95, 0.90),
	"rogue": Color(0.95, 0.85, 0.30), "hunter": Color(0.40, 0.75, 0.35), "shapeshifter": Color(0.95, 0.55, 0.20),
	"pact_caster": Color(0.60, 0.35, 0.80),
}

var grid := Vector2i(44, 32)
var rooms: Array = []  # RoomSnap dictionaries
var room_nodes: Array = []
var rooms_key := ""
var people := {}  # id -> {node, label, ring, target}
var graves := {}  # id -> Node3D
var selected_id := 0
var selected_room := 0
var ghost: MeshInstance3D
var ghost_size := Vector2i.ZERO


func _ready() -> void:
	_build_environment()
	ghost = MeshInstance3D.new()
	ghost.mesh = BoxMesh.new()
	ghost.material_override = _mat(Color(0.4, 0.8, 1.0, 0.35), true)
	ghost.visible = false
	add_child(ghost)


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
	plane.size = Vector2(80, 60)
	ground.mesh = plane
	ground.position = Vector3(0, -0.05, 0)
	ground.material_override = _mat(Color(0.28, 0.36, 0.24))
	add_child(ground)
	# Faint plot outline so the buildable area is visible.
	var plot := MeshInstance3D.new()
	var pm := PlaneMesh.new()
	pm.size = Vector2(grid.x, grid.y)
	plot.mesh = pm
	plot.position = Vector3(0, -0.04, 0)
	plot.material_override = _mat(Color(0.32, 0.40, 0.27))
	add_child(plot)


func _mat(c: Color, transparent := false) -> StandardMaterial3D:
	var m := StandardMaterial3D.new()
	m.albedo_color = c
	m.roughness = 0.9
	if transparent:
		m.transparency = BaseMaterial3D.TRANSPARENCY_ALPHA
	return m


## Grid cell -> world position of the cell's corner.
func cell_to_world(x: float, y: float) -> Vector3:
	return Vector3(x - grid.x / 2.0, 0, y - grid.y / 2.0)


func world_to_cell(p: Vector3) -> Vector2i:
	return Vector2i(int(floor(p.x + grid.x / 2.0)), int(floor(p.z + grid.y / 2.0)))


func _room_center(r: Dictionary) -> Vector3:
	return cell_to_world(r["x"] + r["w"] / 2.0, r["y"] + r["h"] / 2.0)


func _rebuild_rooms() -> void:
	for n in room_nodes:
		n.queue_free()
	room_nodes.clear()
	for r in rooms:
		var root := Node3D.new()
		var center := _room_center(r)
		var col: Color = ROOM_COLORS.get(r["kind"], Color(0.5, 0.5, 0.5)).lightened(0.12 * r["tier"])
		if int(r["id"]) == selected_room:
			col = col.lightened(0.25)
		var floor := MeshInstance3D.new()
		var box := BoxMesh.new()
		box.size = Vector3(r["w"], 0.2, r["h"])
		floor.mesh = box
		floor.position = center
		floor.material_override = _mat(col)
		root.add_child(floor)
		for side in [Vector3(0, 0, -1), Vector3(-1, 0, 0), Vector3(1, 0, 0)]:
			var wall := MeshInstance3D.new()
			var wb := BoxMesh.new()
			var h: float = 1.0 + 0.3 * r["tier"]
			wb.size = Vector3(r["w"], h, 0.25) if side.z != 0 else Vector3(0.25, h, r["h"])
			wall.mesh = wb
			wall.position = center + Vector3(side.x * r["w"] / 2.0, h / 2.0, side.z * r["h"] / 2.0)
			wall.material_override = _mat(col.darkened(0.35))
			root.add_child(wall)
		var label := Label3D.new()
		label.text = "%s\n%s" % [r["name"], r["tier_name"]] if r["tier_name"] != r["name"] else r["name"]
		label.font_size = 56
		label.pixel_size = 0.01
		label.outline_size = 12
		label.position = center + Vector3(0, 1.8, -r["h"] / 2.0)
		label.billboard = BaseMaterial3D.BILLBOARD_ENABLED
		root.add_child(label)
		add_child(root)
		room_nodes.append(root)


func _room_with(kind: String, activity: String) -> Dictionary:
	var best := {}
	for r in rooms:
		var ok: bool = (kind != "" and r["kind"] == kind) or (activity != "" and r["activities"].has(activity))
		if ok and (best.is_empty() or r["tier"] > best["tier"]):
			best = r
	return best


func _spot(r: Dictionary, id: int) -> Vector3:
	if r.is_empty():
		return cell_to_world(grid.x / 2.0, grid.y + 2.0)  # outside the gate
	var h := hash(id)
	var fx := float(h % 1000) / 1000.0
	var fz := float((h / 1000) % 1000) / 1000.0
	return cell_to_world(r["x"] + 0.8 + fx * (r["w"] - 1.6), r["y"] + 0.8 + fz * (r["h"] - 1.6)) + Vector3(0, 0.1, 0)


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
	var h: Dictionary = snap["hall"]
	grid = Vector2i(int(h["grid"][0]), int(h["grid"][1]))
	rooms = h["rooms"]
	var key := str(selected_room)
	for r in rooms:
		key += "|%d:%d:%d:%d" % [int(r["id"]), int(r["tier"]), int(r["x"]), int(r["y"])]
	if key != rooms_key:
		rooms_key = key
		_rebuild_rooms()
		for g in graves.values():
			g.queue_free()
		graves.clear()
	var seen := {}
	for group in ["members", "children"]:
		for m in snap.get(group, []):
			var id := int(m["id"])
			seen[id] = true
			var room := _room_with("nursery", "") if group == "children" else _room_with("", m["activity"])
			if room.is_empty() and m["activity"] in ["Leisure", "Sulking"]:
				room = _room_with("barracks", "")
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
	var memorial := _room_with("memorial_hall", "")
	var i := 0
	for f in snap.get("fallen", []):
		var fid := int(f["id"])
		if not graves.has(fid):
			graves[fid] = _make_grave(f, i, memorial)
		i += 1


func _make_grave(f: Dictionary, index: int, memorial: Dictionary) -> Node3D:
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
	var cols := 8
	if memorial.is_empty():
		root.position = cell_to_world(grid.x + 2 + index % 2 * 1.5, 2 + index / 2 * 1.5)
	else:
		cols = max(1, int(memorial["w"] / 1.6))
		root.position = cell_to_world(memorial["x"] + 1.0 + (index % cols) * 1.6, memorial["y"] + 1.5 + (index / cols) * 1.6)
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


## Where a screen point hits the ground, as a grid cell.
func ground_cell(camera: Camera3D, screen_pos: Vector2) -> Vector2i:
	var from := camera.project_ray_origin(screen_pos)
	var dir := camera.project_ray_normal(screen_pos)
	if abs(dir.y) < 0.0001:
		return Vector2i(-1, -1)
	var t := -from.y / dir.y
	return world_to_cell(from + dir * t)


func room_at(cell: Vector2i) -> int:
	for r in rooms:
		if cell.x >= r["x"] and cell.x < r["x"] + r["w"] and cell.y >= r["y"] and cell.y < r["y"] + r["h"]:
			return int(r["id"])
	return 0


func select_room(id: int) -> void:
	selected_room = id
	rooms_key = ""


func show_ghost(size: Vector2i, cell: Vector2i) -> void:
	ghost_size = size
	ghost.visible = true
	(ghost.mesh as BoxMesh).size = Vector3(size.x, 1.2, size.y)
	ghost.position = cell_to_world(cell.x + size.x / 2.0, cell.y + size.y / 2.0) + Vector3(0, 0.6, 0)


func hide_ghost() -> void:
	ghost.visible = false
