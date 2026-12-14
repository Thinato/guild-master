extends Node3D
## The guild hall in 3D, built from the sim's snapshot: rooms with windows and furniture on a
## grid (one cell = one meter), the wilds around the plot (woods, pond, quarry, glade), and
## every member walking to where the sim says they are this hour and doing it there (asleep
## in a bed, seated at a table, kneeling at the altar, hammering at the anvil, fishing).
## Day and night follow the in-game clock. Presentation only: the sim decides everything.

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

const Models = preload("res://scripts/models.gd")
const KK := "res://assets/kaykit/"
const MD := "res://assets/models/"
const WOOD := Color(0.45, 0.30, 0.18)
const DARK_WOOD := Color(0.30, 0.20, 0.12)
const STONE := Color(0.55, 0.55, 0.58)

var grid := Vector2i(44, 32)
var door := 1.4  # doorway width in the middle of each wall (from the sim)
var rooms: Array = []  # RoomSnap dictionaries
var room_nodes: Array = []
var rooms_key := ""
var wild_nodes: Array = []
var wild_labels: Array = []
var wilds_built := false
var people := {}  # id -> {node, body, label, ring, bubble, from, to, facing, pose, name, text, walking}
var graves := {}  # id -> Node3D
var deer: Array = []  # {node, target}
var selected_id := 0
var selected_room := 0
var ghost: MeshInstance3D
var ghost_size := Vector2i.ZERO
var sun: DirectionalLight3D
var env: Environment
var clock := 0.0  # seconds, drives idle animations
var mats := {}


func _ready() -> void:
	_build_environment()
	ghost = MeshInstance3D.new()
	ghost.mesh = BoxMesh.new()
	ghost.material_override = _mat(Color(0.4, 0.8, 1.0, 0.35), true)
	ghost.visible = false
	add_child(ghost)


func _build_environment() -> void:
	var we := WorldEnvironment.new()
	env = Environment.new()
	env.background_mode = Environment.BG_COLOR
	env.background_color = Color(0.16, 0.18, 0.22)
	env.ambient_light_source = Environment.AMBIENT_SOURCE_COLOR
	env.ambient_light_color = Color(0.75, 0.75, 0.8)
	env.ambient_light_energy = 0.6
	we.environment = env
	add_child(we)
	sun = DirectionalLight3D.new()
	sun.rotation_degrees = Vector3(-55, -35, 0)
	sun.light_energy = 1.1
	sun.shadow_enabled = true
	add_child(sun)
	var ground := MeshInstance3D.new()
	var plane := PlaneMesh.new()
	plane.size = Vector2(110, 90)
	ground.mesh = plane
	ground.position = Vector3(0, -0.05, 0)
	ground.material_override = _mat(Color(0.26, 0.34, 0.22))
	add_child(ground)
	# Faint plot outline so the buildable area is visible.
	var plot := MeshInstance3D.new()
	var pm := PlaneMesh.new()
	pm.size = Vector2(grid.x, grid.y)
	plot.mesh = pm
	plot.position = Vector3(0, -0.04, 0)
	plot.material_override = _mat(Color(0.32, 0.40, 0.27))
	add_child(plot)


func _mat(c: Color, transparent := false, emission := 0.0) -> StandardMaterial3D:
	var key := "%s|%s|%s" % [c.to_html(), transparent, emission]
	if mats.has(key):
		return mats[key]
	var m := StandardMaterial3D.new()
	m.albedo_color = c
	m.roughness = 0.9
	if transparent:
		m.transparency = BaseMaterial3D.TRANSPARENCY_ALPHA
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
	mi.material_override = _mat(col, col.a < 1.0, emission)
	parent.add_child(mi)
	return mi


func _cyl(parent: Node3D, r_top: float, r_bot: float, h: float, pos: Vector3, col: Color, emission := 0.0) -> MeshInstance3D:
	var mi := MeshInstance3D.new()
	var c := CylinderMesh.new()
	c.top_radius = r_top
	c.bottom_radius = r_bot
	c.height = h
	c.radial_segments = 12
	mi.mesh = c
	mi.position = pos
	mi.material_override = _mat(col, false, emission)
	parent.add_child(mi)
	return mi


func _sphere(parent: Node3D, r: float, pos: Vector3, col: Color, emission := 0.0) -> MeshInstance3D:
	var mi := MeshInstance3D.new()
	var s := SphereMesh.new()
	s.radius = r
	s.height = r * 2.0
	s.radial_segments = 12
	s.rings = 6
	mi.mesh = s
	mi.position = pos
	mi.material_override = _mat(col, false, emission)
	parent.add_child(mi)
	return mi


func _light(parent: Node3D, pos: Vector3, col: Color, energy: float, rng: float) -> void:
	var l := OmniLight3D.new()
	l.position = pos
	l.light_color = col
	l.light_energy = energy
	l.omni_range = rng
	parent.add_child(l)


## A billboard label. `screen` keeps it the same size on screen at any zoom (room and site
## names); otherwise it is sized in the world (names over people).
func _label(parent: Node3D, text: String, pos: Vector3, size := 56, screen := false) -> Label3D:
	var label := Label3D.new()
	label.text = text
	label.font_size = size
	label.pixel_size = 0.01
	if screen:
		label.fixed_size = true
		label.pixel_size = 0.0006
		label.no_depth_test = true
		label.modulate = Color(1, 1, 1, 0.85)
	label.outline_size = 12
	label.position = pos
	label.billboard = BaseMaterial3D.BILLBOARD_ENABLED
	parent.add_child(label)
	return label


## Grid cell -> world position of the cell's corner.
func cell_to_world(x: float, y: float) -> Vector3:
	return Vector3(x - grid.x / 2.0, 0, y - grid.y / 2.0)


func world_to_cell(p: Vector3) -> Vector2i:
	return Vector2i(int(floor(p.x + grid.x / 2.0)), int(floor(p.z + grid.y / 2.0)))


func _room_center(r: Dictionary) -> Vector3:
	return cell_to_world(r["x"] + r["w"] / 2.0, r["y"] + r["h"] / 2.0)


# --- rooms -------------------------------------------------------------------------------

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
		_box(root, Vector3(r["w"], 0.2, r["h"]), center + Vector3(0, -0.05, 0), col)
		var wall_h: float = 1.6 + 0.3 * r["tier"]
		var wall_col := col.darkened(0.35)
		var w: float = r["w"]
		var d: float = r["h"]
		_door_wall(root, center + Vector3(0, 0, -d / 2.0), w, wall_h, wall_col, false)
		_door_wall(root, center + Vector3(-w / 2.0, 0, 0), d, wall_h, wall_col, true)
		_door_wall(root, center + Vector3(w / 2.0, 0, 0), d, wall_h, wall_col, true)
		for f in r.get("furniture", []):
			_furniture(root, str(f[0]), float(f[1]), float(f[2]), float(f[3]), float(f[4]))
		var label_text: String = "%s\n%s" % [r["name"], r["tier_name"]] if r["tier_name"] != r["name"] else r["name"]
		_label(root, label_text, center + Vector3(0, wall_h + 0.6, -d / 2.0), 30, true)
		add_child(root)
		room_nodes.append(root)


## A wall with a doorway in the middle (people walk through it), and a beam over the door.
func _door_wall(parent: Node3D, mid: Vector3, length: float, h: float, col: Color, along_z: bool) -> void:
	if door <= 0.0 or door >= length - 0.5:
		_wall(parent, mid, length, h, col, along_z)
		return
	var axis := Vector3(0, 0, 1) if along_z else Vector3(1, 0, 0)
	var seg := (length - door) / 2.0
	for side in [-1.0, 1.0]:
		_wall(parent, mid + axis * side * (door / 2.0 + seg / 2.0), seg, h, col, along_z)
	var thick := Vector3(0.25, 0, 0) if along_z else Vector3(0, 0, 0.25)
	_box(parent, axis * door + thick + Vector3(0, h - 1.25, 0), mid + Vector3(0, (h + 1.25) / 2.0 + 0.3, 0), col.darkened(0.2))


## A wall with windows: sill, glass panes between posts, lintel. `along_z` = west/east wall.
func _wall(parent: Node3D, mid: Vector3, length: float, h: float, col: Color, along_z: bool) -> void:
	var t := 0.25
	var sill := 0.6
	var top := 1.25
	var axis := Vector3(0, 0, 1) if along_z else Vector3(1, 0, 0)
	var thick := Vector3(t, 0, 0) if along_z else Vector3(0, 0, t)
	var sz := func(l: float, height: float) -> Vector3:
		return axis * l + thick + Vector3(0, height, 0)
	_box(parent, sz.call(length, sill), mid + Vector3(0, sill / 2.0, 0), col)
	_box(parent, sz.call(length, h - top), mid + Vector3(0, (top + h) / 2.0, 0), col)
	var n := maxi(1, int(length / 1.8))
	var step := length / n
	for i in n + 1:
		var off := -length / 2.0 + i * step
		_box(parent, sz.call(0.3, top - sill), mid + axis * off + Vector3(0, (sill + top) / 2.0, 0), col)
	_box(parent, axis * length + thick * 0.3 + Vector3(0, top - sill, 0), mid + Vector3(0, (sill + top) / 2.0, 0), Color(0.6, 0.8, 0.95, 0.35))


func _place(parent: Node3D, node: Node3D, pos: Vector3) -> bool:
	if node == null:
		return false
	node.position = pos
	parent.add_child(node)
	return true


func _furniture(parent: Node3D, kind: String, x: float, y: float, w: float, h: float) -> void:
	var c := cell_to_world(x + w / 2.0, y + h / 2.0)
	# KayKit models where there's a good fit; primitives otherwise.
	match kind:
		"Bed":
			if _place(parent, Models.prop(KK + "furniture/bed_single_A.gltf", w * 0.95, h * 0.95, PI), c):
				return
		"Table":
			if _place(parent, Models.prop(KK + "furniture/table_medium_long.gltf", w, h), c):
				var corner := cell_to_world(x, y)
				for seat in [[0.5, -0.35, 0.0], [1.5, -0.35, 0.0], [0.5, 1.35, PI], [1.5, 1.35, PI]]:
					_place(parent, Models.prop(KK + "furniture/chair_A_wood.gltf", 0.0, 0.0, seat[2]), corner + Vector3(seat[0], 0, seat[1]))
				_place(parent, Models.prop(KK + "dungeon/plate_food_A.glb", 0.3, 0.3), c + Vector3(-0.4, 0.7, 0))
				return
		"Crate":
			if _place(parent, Models.prop(KK + "dungeon/box_large.glb", w * 0.85, h * 0.85), c):
				return
		"Shelf":
			if _place(parent, Models.prop(KK + "dungeon/shelves.glb", w, h), c):
				return
		"Workbench":
			if _place(parent, Models.prop(KK + "dungeon/table_medium.glb", w, h), c):
				_place(parent, Models.prop(KK + "furniture/book_set.gltf"), c + Vector3(0.4, 0.75, 0))
				return
		"Anvil", "Stove", "Cauldron":
			var file: String = {"Anvil": "Anvil", "Stove": "Stove", "Cauldron": "Cauldron"}[kind]
			if _place(parent, Models.prop(MD + file + ".glb", w * 0.9, h * 0.9), c):
				if kind != "Anvil":
					_light(parent, c + Vector3(0, 1.0, 0.6), Color(1.0, 0.55, 0.25) if kind == "Stove" else Color(0.4, 1.0, 0.5), 0.8, 3.5)
				return
		"Dummy":
			if _place(parent, Models.prop(MD + "TrainingDummy.glb", 0.9, 0.9), c):
				return
		"Hearth":
			if _place(parent, Models.prop(MD + "Hearth.glb", w, h), c):
				_light(parent, c + Vector3(0, 1.0, 0), Color(1.0, 0.6, 0.3), 1.6, 7.0)
				return
	match kind:
		"Bed":
			_box(parent, Vector3(w * 0.9, 0.35, h * 0.95), c + Vector3(0, 0.18, 0), DARK_WOOD)
			_box(parent, Vector3(w * 0.8, 0.1, h * 0.85), c + Vector3(0, 0.4, 0), Color(0.85, 0.82, 0.72))
			_box(parent, Vector3(w * 0.82, 0.12, h * 0.55), c + Vector3(0, 0.42, -h * 0.15), Color(0.45, 0.25, 0.25))
			_box(parent, Vector3(w * 0.6, 0.12, 0.3), c + Vector3(0, 0.48, h * 0.32), Color(0.95, 0.95, 0.92))
		"Table", "Workbench":
			var top := 0.75 if kind == "Table" else 0.9
			_box(parent, Vector3(w, 0.08, h), c + Vector3(0, top, 0), WOOD)
			for sx in [-1, 1]:
				for sz in [-1, 1]:
					_box(parent, Vector3(0.08, top, 0.08), c + Vector3(sx * (w / 2.0 - 0.1), top / 2.0, sz * (h / 2.0 - 0.1)), DARK_WOOD)
			if kind == "Workbench":
				_box(parent, Vector3(0.3, 0.1, 0.2), c + Vector3(-0.4, top + 0.09, 0), STONE)
				_box(parent, Vector3(0.5, 0.05, 0.3), c + Vector3(0.4, top + 0.07, 0), Color(0.7, 0.6, 0.4))
		"Bench":
			_box(parent, Vector3(w, 0.08, h), c + Vector3(0, 0.45, 0), WOOD)
			for sx in [-1, 1]:
				_box(parent, Vector3(0.08, 0.45, h * 0.8), c + Vector3(sx * (w / 2.0 - 0.15), 0.22, 0), DARK_WOOD)
		"Altar":
			_box(parent, Vector3(w, 1.0, h), c + Vector3(0, 0.5, 0), Color(0.85, 0.82, 0.75))
			_box(parent, Vector3(w * 1.05, 0.08, h * 1.05), c + Vector3(0, 1.02, 0), Color(0.75, 0.6, 0.3))
			for sx in [-0.7, 0.7]:
				_cyl(parent, 0.04, 0.04, 0.25, c + Vector3(sx, 1.18, 0), Color(1, 0.95, 0.8), 1.5)
			_light(parent, c + Vector3(0, 1.6, 0.5), Color(1.0, 0.85, 0.6), 0.8, 4.0)
		"Anvil":
			_cyl(parent, 0.3, 0.35, 0.45, c + Vector3(0, 0.22, 0), DARK_WOOD)
			_box(parent, Vector3(0.7, 0.25, 0.32), c + Vector3(0, 0.57, 0), Color(0.22, 0.22, 0.25))
			_box(parent, Vector3(0.25, 0.12, 0.2), c + Vector3(0.42, 0.62, 0), Color(0.22, 0.22, 0.25))
		"Stove":
			_box(parent, Vector3(w, 1.0, h), c + Vector3(0, 0.5, 0), Color(0.45, 0.25, 0.2))
			_box(parent, Vector3(w * 0.5, 0.3, 0.05), c + Vector3(0, 0.35, h / 2.0), Color(1.0, 0.5, 0.15), 3.0)
			_light(parent, c + Vector3(0, 0.6, h), Color(1.0, 0.55, 0.25), 0.9, 3.5)
		"Cauldron":
			_cyl(parent, 0.45, 0.35, 0.55, c + Vector3(0, 0.3, 0), Color(0.15, 0.15, 0.17))
			_cyl(parent, 0.4, 0.4, 0.02, c + Vector3(0, 0.58, 0), Color(0.3, 0.9, 0.4), 2.0)
			_light(parent, c + Vector3(0, 1.0, 0), Color(0.4, 1.0, 0.5), 0.5, 2.5)
		"Dummy":
			_cyl(parent, 0.06, 0.06, 1.5, c + Vector3(0, 0.75, 0), DARK_WOOD)
			_cyl(parent, 0.22, 0.22, 0.7, c + Vector3(0, 1.15, 0), Color(0.8, 0.7, 0.45))
			_sphere(parent, 0.18, c + Vector3(0, 1.65, 0), Color(0.8, 0.7, 0.45))
			_box(parent, Vector3(0.9, 0.08, 0.08), c + Vector3(0, 1.3, 0), DARK_WOOD)
		"Hearth":
			_cyl(parent, 0.9, 1.0, 0.35, c + Vector3(0, 0.17, 0), STONE)
			_sphere(parent, 0.35, c + Vector3(0, 0.45, 0), Color(1.0, 0.5, 0.1), 4.0)
			_light(parent, c + Vector3(0, 1.0, 0), Color(1.0, 0.6, 0.3), 1.6, 7.0)
		"Crib":
			_box(parent, Vector3(w * 0.9, 0.5, h * 0.9), c + Vector3(0, 0.25, 0), Color(0.75, 0.65, 0.5))
			_box(parent, Vector3(w * 0.75, 0.06, h * 0.75), c + Vector3(0, 0.5, 0), Color(0.75, 0.8, 0.95))
		"Crate":
			_box(parent, Vector3(w * 0.85, 0.85, h * 0.85), c + Vector3(0, 0.42, 0), Color(0.55, 0.42, 0.25))
		"Shelf":
			_box(parent, Vector3(w, 1.8, h), c + Vector3(0, 0.9, 0), DARK_WOOD)
			for i in 3:
				_box(parent, Vector3(w * 0.9, 0.15, h * 0.6), c + Vector3(0, 0.45 + i * 0.55, 0.05), Color(0.6, 0.5, 0.35).lightened(i * 0.1))
		_:
			_box(parent, Vector3(w, 0.5, h), c + Vector3(0, 0.25, 0), WOOD)


# --- the wilds ---------------------------------------------------------------------------

func _build_wilds(wilds: Array) -> void:
	wilds_built = true
	var rng := RandomNumberGenerator.new()
	rng.seed = 1234
	var root := Node3D.new()
	add_child(root)
	wild_nodes.append(root)
	var clearings: Array = []
	for w in wilds:
		clearings.append(Vector2(w["x"], w["y"]))
	var placed := 0
	var tries := 0
	while placed < 170 and tries < 3000:
		tries += 1
		var p := Vector2(rng.randf_range(-24, grid.x + 24), rng.randf_range(-18, grid.y + 18))
		if p.x > -2 and p.x < grid.x + 2 and p.y > -2 and p.y < grid.y + 4:
			continue  # keep the plot and the gate clear
		var near := false
		for cl in clearings:
			if p.distance_to(cl) < 4.5:
				near = true
		if near:
			continue
		var pos := cell_to_world(p.x, p.y)
		var s := rng.randf_range(0.8, 1.4)
		var tree := Models.prop(MD + "Pine.glb")
		if tree != null:
			tree.scale = Vector3.ONE * s
			tree.rotation.y = rng.randf() * TAU
			tree.position = pos
			root.add_child(tree)
		else:
			_cyl(root, 0.12 * s, 0.16 * s, 1.2 * s, pos + Vector3(0, 0.6 * s, 0), DARK_WOOD)
			var green := Color(0.18, 0.38, 0.2).lerp(Color(0.25, 0.45, 0.18), rng.randf())
			_cyl(root, 0.0, 0.9 * s, 2.2 * s, pos + Vector3(0, 2.1 * s, 0), green)
		placed += 1
	for w in wilds:
		var c := cell_to_world(w["x"], w["y"])
		match str(w["profession"]):
			"fishing":
				_cyl(root, 3.2, 3.2, 0.06, c + Vector3(0, -0.01, 0), Color(0.25, 0.45, 0.7))
				_box(root, Vector3(0.8, 0.1, 2.5), c + Vector3(-3.0, 0.08, 0), WOOD)  # little jetty
			"mining":
				for i in 7:
					var a := i * 0.9
					var rs := rng.randf_range(0.5, 1.2)
					var rock := Models.prop(MD + "Rock.glb")
					if rock != null:
						rock.scale = Vector3.ONE * rs * 1.4
						rock.rotation.y = rng.randf() * TAU
						rock.position = c + Vector3(cos(a) * 2.6, 0, sin(a) * 2.6)
						root.add_child(rock)
					else:
						_box(root, Vector3(rs, rs * 0.8, rs), c + Vector3(cos(a) * 2.6, rs * 0.4, sin(a) * 2.6), STONE.darkened(rng.randf() * 0.3))
				_box(root, Vector3(1.2, 0.5, 0.8), c + Vector3(1.0, 0.25, 1.4), WOOD)  # ore cart
			"herbalism":
				for i in 14:
					var off := Vector3(rng.randf_range(-2.5, 2.5), 0, rng.randf_range(-2.5, 2.5))
					_cyl(root, 0.03, 0.04, 0.2, c + off + Vector3(0, 0.1, 0), Color(0.9, 0.88, 0.8))
					_sphere(root, 0.1, c + off + Vector3(0, 0.22, 0), Color(0.75, 0.2, 0.15))
			"skinning":
				for i in 3:
					var dn := Node3D.new()
					var deer_model := Models.prop(MD + "Deer.glb")
					if deer_model != null:
						deer_model.rotation.y = PI  # faces -Z like everything we steer
						dn.add_child(deer_model)
					else:
						_box(dn, Vector3(0.35, 0.4, 0.9), Vector3(0, 0.65, 0), Color(0.55, 0.38, 0.22))
						_box(dn, Vector3(0.22, 0.3, 0.3), Vector3(0, 1.0, -0.5), Color(0.55, 0.38, 0.22))
					dn.position = c + Vector3(rng.randf_range(-3, 3), 0, rng.randf_range(-3, 3))
					root.add_child(dn)
					deer.append({"node": dn, "home": c, "target": dn.position, "wait": rng.randf_range(0, 4)})
		wild_labels.append(_label(root, w["name"], c + Vector3(0, 2.6, 0), 26, true))


func _update_wild_labels(wilds: Array) -> void:
	for i in mini(wilds.size(), wild_labels.size()):
		var w: Dictionary = wilds[i]
		wild_labels[i].text = "%s\n%s" % [w["name"], "%d harvests left today" % int(w["left"]) if int(w["left"]) > 0 else "picked clean today"]


# --- people ------------------------------------------------------------------------------

func _make_person(m: Dictionary, child: bool) -> Dictionary:
	var root := Node3D.new()
	var body := Node3D.new()
	root.add_child(body)
	var scale := 0.62 if child else 1.0
	var col: Color = CLASS_COLORS.get(m["class"], Color.GRAY)
	var fig := Models.character(m["class"], child)
	if fig.is_empty():
		var torso := MeshInstance3D.new()
		var cap := CapsuleMesh.new()
		cap.radius = 0.26 * scale
		cap.height = 1.15 * scale
		torso.mesh = cap
		torso.position = Vector3(0, cap.height / 2.0, 0)
		torso.material_override = _mat(col)
		body.add_child(torso)
		_sphere(body, 0.19 * scale, Vector3(0, cap.height + 0.17 * scale, 0), Color(0.93, 0.78, 0.65))
	else:
		body.add_child(fig["node"])
		# A class-colored disc underfoot, so classes sharing a model stay readable.
		var disc := MeshInstance3D.new()
		var cyl := CylinderMesh.new()
		cyl.top_radius = 0.32 * scale
		cyl.bottom_radius = 0.32 * scale
		cyl.height = 0.02
		disc.mesh = cyl
		disc.position = Vector3(0, 0.02, 0)
		disc.material_override = _mat(col)
		root.add_child(disc)
	var label := _label(root, m["name"], Vector3(0, 1.95 * scale, 0), 22)
	label.outline_size = 8
	var bubble := _label(root, "", Vector3(0, 2.35 * scale, 0), 40)
	# A sack in their arms while they carry a haul to the storehouse.
	var sack := MeshInstance3D.new()
	var sm := SphereMesh.new()
	sm.radius = 0.22 * scale
	sm.height = 0.36 * scale
	sack.mesh = sm
	sack.position = Vector3(0, 1.05 * scale, -0.32 * scale)
	sack.material_override = _mat(Color(0.62, 0.5, 0.32))
	sack.visible = false
	root.add_child(sack)
	var ring := MeshInstance3D.new()
	var torus := TorusMesh.new()
	torus.inner_radius = 0.42
	torus.outer_radius = 0.55
	ring.mesh = torus
	ring.position = Vector3(0, 0.05, 0)
	ring.material_override = _mat(Color(1, 0.9, 0.2))
	ring.visible = false
	root.add_child(ring)
	add_child(root)
	return {"node": root, "body": body, "label": label, "bubble": bubble, "ring": ring, "sack": sack, "from": root.position, "to": root.position,
		"facing": Vector3(0, 0, 1), "pose": "Stand", "name": m["name"], "text": "", "child": child, "walking": false,
		"fig": fig}


func _gate() -> Vector3:
	return cell_to_world(grid.x / 2.0, grid.y + 2.0)


## Bring the 3D hall in line with a snapshot.
func sync(snap: Dictionary) -> void:
	var h: Dictionary = snap["hall"]
	grid = Vector2i(int(h["grid"][0]), int(h["grid"][1]))
	door = float(h.get("door", 0.0))
	rooms = h["rooms"]
	if not wilds_built:
		_build_wilds(h.get("wilds", []))
	_update_wild_labels(h.get("wilds", []))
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
			if not people.has(id):
				people[id] = _make_person(m, group == "children")
				var start := _pos_of(m.get("doing"))
				people[id]["node"].position = start
				people[id]["from"] = start
				people[id]["to"] = start
			var p: Dictionary = people[id]
			var d = m.get("doing")
			var away: bool = m["activity"] == "Expedition" or not (d is Dictionary) or d["pos"] == null
			p["node"].visible = not away
			if d is Dictionary:
				_apply_doing(p, d)
			var mood: float = m["mood"]
			var mood_col := Color(0.9, 0.3, 0.3) if mood < 25 else (Color(0.95, 0.8, 0.3) if mood < 45 else Color(0.6, 0.95, 0.6))
			p["label"].text = m["name"] + ("\n" + p["text"] if id == selected_id and p["text"] != "" else "")
			p["label"].modulate = mood_col
			p["ring"].visible = id == selected_id
			_set_bubble(p)
	for id in people.keys():
		if not seen.has(id):
			people[id]["node"].queue_free()
			people.erase(id)
	var memorial := {}
	for r in rooms:
		if r["kind"] == "memorial_hall":
			memorial = r
	var i := 0
	for f in snap.get("fallen", []):
		var fid := int(f["id"])
		if not graves.has(fid):
			graves[fid] = _make_grave(f, i, memorial)
		i += 1


func _pos_of(d) -> Vector3:
	if d is Dictionary and d["pos"] != null:
		return cell_to_world(float(d["pos"][0]), float(d["pos"][1]))
	return _gate()


func _apply_doing(p: Dictionary, d: Dictionary) -> void:
	p["pose"] = str(d["pose"])
	p["facing"] = Vector3(float(d["facing"][0]), 0, float(d["facing"][1]))
	p["text"] = str(d["text"])
	p["walking"] = bool(d["moving"])
	p["sack"].visible = int(d.get("carrying", 0)) > 0


## A new minute from the sim: everyone glides from where they are drawn now to where the sim
## says they are, over the next minute (see `update_positions`).
func move_people(ps: Dictionary) -> void:
	for entry in ps.get("people", []):
		var id := int(entry[0])
		if not people.has(id):
			continue
		var p: Dictionary = people[id]
		var d: Dictionary = entry[1]
		if d["pos"] == null:
			continue
		p["from"] = p["node"].position
		p["to"] = cell_to_world(float(d["pos"][0]), float(d["pos"][1]))
		if not p["node"].visible:
			p["node"].visible = true
			p["node"].position = p["to"]
			p["from"] = p["to"]
		_apply_doing(p, d)
		_set_bubble(p)
		if id == selected_id:
			p["label"].text = p["name"] + ("\n" + p["text"] if p["text"] != "" else "")


func _set_bubble(p: Dictionary) -> void:
	var text: String = p["text"]
	var b: Label3D = p["bubble"]
	if text.begins_with("Chatting"):
		b.text = "..."
		b.modulate = Color(1, 1, 1)
	elif text.begins_with("Arguing"):
		b.text = "!!"
		b.modulate = Color(1, 0.35, 0.3)
	elif text.begins_with("Asleep") or text.begins_with("Sleeping"):
		b.text = "z"
		b.modulate = Color(0.7, 0.8, 1.0)
	elif text.begins_with("Sulking"):
		b.text = "~"
		b.modulate = Color(0.6, 0.6, 0.9)
	else:
		b.text = ""


func _make_grave(f: Dictionary, index: int, memorial: Dictionary) -> Node3D:
	var root := Node3D.new()
	_box(root, Vector3(0.8, 1.0, 0.25), Vector3(0, 0.5, 0), Color(0.6, 0.6, 0.62))
	_label(root, f["name"], Vector3(0, 1.4, 0), 32).outline_size = 8
	var cols := 8
	if memorial.is_empty():
		root.position = cell_to_world(grid.x + 2 + index % 2 * 1.5, 2 + index / 2 * 1.5)
	else:
		cols = max(1, int(memorial["w"] / 1.6))
		root.position = cell_to_world(memorial["x"] + 1.0 + (index % cols) * 1.6, memorial["y"] + 1.5 + (index / cols) * 1.6)
	add_child(root)
	return root


## Per frame: place people between their last two minutes (`frac` = how far into the current
## minute the clock is), then pose and animate them. `time_scale` is the clock speed (0 =
## paused: everything holds still).
func update_positions(delta: float, time_scale: float, frac: float) -> void:
	clock += delta * time_scale
	var t := clampf(frac, 0.0, 1.0)
	for id in people:
		var p: Dictionary = people[id]
		var node: Node3D = p["node"]
		var to: Vector3 = p["to"] - p["from"]
		to.y = 0
		node.position = p["from"].lerp(p["to"], t)
		var walking: bool = p["walking"] and to.length() > 0.01
		if walking:
			_face(node, to, delta * 10.0 * maxf(time_scale, 0.0))
		elif p["facing"].length() > 0.01:
			_face(node, p["facing"], delta * 6.0 * time_scale)
		_pose(p, walking, float(id % 97), time_scale)
	for d in deer:
		var n: Node3D = d["node"]
		var to: Vector3 = d["target"] - n.position
		if to.length() < 0.1:
			d["wait"] -= delta * time_scale
			if d["wait"] <= 0:
				d["target"] = d["home"] + Vector3(randf_range(-3.5, 3.5), 0, randf_range(-3.5, 3.5))
				d["wait"] = randf_range(2, 8)
		else:
			n.position += to.normalized() * minf(to.length(), 0.8 * time_scale * delta)
			_face(n, to, delta * 4.0 * time_scale)


func _face(node: Node3D, dir: Vector3, rate: float) -> void:
	if Vector2(dir.x, dir.z).length() < 0.001:
		return
	var want := atan2(-dir.x, -dir.z)  # Godot faces -Z
	node.rotation.y = lerp_angle(node.rotation.y, want, clampf(rate, 0.0, 1.0))


func _pose(p: Dictionary, walking: bool, phase: float, time_scale := 1.0) -> void:
	var body: Node3D = p["body"]
	var fig: Dictionary = p["fig"]
	if not fig.is_empty():
		# People cover a few metres per in-game minute: a brisk run at 1x. The cycle keeps
		# pace with the clock, and everything freezes when it's paused.
		var pose: String = "Run" if walking else p["pose"]
		Models.play(fig, pose, time_scale if walking else minf(time_scale, 1.5))
		var y := 0.0
		if pose == "Lie" and not str(p["text"]).begins_with("Sleeping on the floor"):
			y = 0.42  # on the mattress
		body.position = body.position.lerp(Vector3(0, y, 0), 0.25)
		return
	var t := clock + phase
	var s := 0.62 if p["child"] else 1.0
	var pos := Vector3.ZERO
	var rot := Vector3.ZERO
	if walking:
		pos.y = absf(sin(t * 9.0)) * 0.07
	else:
		match p["pose"]:
			"Sit":
				pos.y = -0.3 * s
			"Lie":
				rot.x = -PI / 2.0
				pos = Vector3(0, 0.45, 0.65 * s)
			"Kneel":
				pos.y = -0.38 * s
				rot.x = -0.15
			"Work":
				rot.x = -0.25 + 0.18 * sin(t * 5.0)
			"Fight":
				pos.z = -0.12 * sin(t * 7.0)
				rot.x = -0.1 + 0.15 * sin(t * 7.0)
			"Gather":
				pos.y = -0.25 * s + 0.08 * sin(t * 2.5)
				rot.x = -0.45
	body.position = body.position.lerp(pos, 0.25)
	body.rotation = Vector3(lerp_angle(body.rotation.x, rot.x, 0.25), 0, 0)


## Sun, sky and ambient light for an hour of the day (fractional).
func set_time_of_day(hour: float) -> void:
	var elev := sin((hour - 6.0) / 12.0 * PI)  # 1 at noon, <0 at night
	var day := clampf(elev * 1.6, 0.0, 1.0)
	var dusk := clampf(1.0 - absf(elev) * 3.0, 0.0, 1.0)
	sun.rotation_degrees = Vector3(-10.0 - 70.0 * maxf(elev, 0.0), -35.0 + (hour - 12.0) * 8.0, 0)
	sun.light_energy = 0.08 + 1.05 * day
	sun.light_color = Color(1, 1, 1).lerp(Color(1.0, 0.6, 0.35), dusk)
	env.background_color = Color(0.04, 0.05, 0.1).lerp(Color(0.45, 0.6, 0.8), day).lerp(Color(0.8, 0.5, 0.35), dusk * 0.5)
	env.ambient_light_color = Color(0.35, 0.4, 0.6).lerp(Color(0.8, 0.8, 0.82), day)
	env.ambient_light_energy = 0.3 + 0.35 * day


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
