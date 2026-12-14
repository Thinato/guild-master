extends RefCounted
## 3D models (KayKit, CC0, in res://assets/kaykit; custom ones in res://assets/models):
## animated characters per class, enemies by the sim's `look`, and props fitted to the sim's
## furniture footprints. Every function falls back to null so callers can draw primitives.

const KAYKIT_SCALE := 0.7  # KayKit units -> meters (characters ~1.6 m tall)
const CLASS_MODEL := {
	"warrior": "Knight", "shapeshifter": "Barbarian", "mage": "Mage", "priest": "Mage",
	"pact_caster": "Rogue_Hooded", "rogue": "Rogue", "hunter": "Rogue_Hooded",
}
## Loops for poses / actions (KayKit animation names).
const POSE_ANIM := {
	"Stand": "Idle", "Sit": "Sit_Chair_Idle", "Lie": "Lie_Idle", "Kneel": "Sit_Floor_Idle",
	"Work": "Interact", "Fight": "1H_Melee_Attack_Chop", "Gather": "PickUp", "Walk": "Walking_A", "Run": "Running_A",
	"Cast": "Spellcasting", "Shoot": "1H_Ranged_Shooting", "Downed": "Death_A_Pose", "Cheer": "Cheer",
}

static var _cache := {}


static func _scene(path: String) -> PackedScene:
	if not _cache.has(path):
		_cache[path] = load(path) if ResourceLoader.exists(path) else null
	return _cache[path]


static func _find_player(n: Node) -> AnimationPlayer:
	if n is AnimationPlayer:
		return n
	for c in n.get_children():
		var p := _find_player(c)
		if p != null:
			return p
	return null


static func _model_path(model: String) -> String:
	for dir in ["res://assets/models/", "res://assets/kaykit/characters/"]:
		if ResourceLoader.exists(dir + model + ".glb"):
			return dir + model + ".glb"
	return ""


## An animated figure: {"node": Node3D (faces -Z like the rest of the game), "anim": AnimationPlayer}.
## Returns {} if the model is missing.
static func figure(model: String, scale := 1.0, tint = null) -> Dictionary:
	var path := _model_path(model)
	if path == "":
		return {}
	var s := _scene(path)
	if s == null:
		return {}
	var inst: Node3D = s.instantiate()
	inst.scale = Vector3.ONE * KAYKIT_SCALE * scale
	inst.rotation.y = PI  # KayKit faces +Z
	if tint is Array and tint.size() >= 3:
		var overlay := StandardMaterial3D.new()
		overlay.albedo_color = Color(float(tint[0]), float(tint[1]), float(tint[2]), 0.45)
		overlay.transparency = BaseMaterial3D.TRANSPARENCY_ALPHA
		overlay.blend_mode = BaseMaterial3D.BLEND_MODE_MUL
		_overlay(inst, overlay)
	var holder := Node3D.new()
	holder.add_child(inst)
	var player := _find_player(inst)
	if player != null:
		for anim_name in player.get_animation_list():
			var a := player.get_animation(anim_name)
			if not anim_name.ends_with("_Pose") and not anim_name.begins_with("Death") and not anim_name.ends_with("_Down") and not anim_name.ends_with("StandUp"):
				a.loop_mode = Animation.LOOP_LINEAR
	return {"node": holder, "anim": player}


static func _overlay(n: Node, m: Material) -> void:
	if n is MeshInstance3D:
		(n as MeshInstance3D).material_overlay = m
	for c in n.get_children():
		_overlay(c, m)


static func character(cls: String, child := false) -> Dictionary:
	return figure(CLASS_MODEL.get(cls, "Knight"), 0.5 if child else 0.8)


## Play a pose/action loop (POSE_ANIM key or a raw animation name), cross-fading.
static func play(fig: Dictionary, pose: String, speed := 1.0) -> void:
	var p = fig.get("anim")
	if p == null:
		return
	var anim: String = POSE_ANIM.get(pose, pose)
	if not p.has_animation(anim):
		anim = "Idle"
	if p.current_animation != anim:
		p.play(anim, 0.25)
	p.speed_scale = speed


## A static prop scaled to fit a footprint (w x h meters on the ground); height scales with
## the KayKit scale. Returns null if missing.
static func prop(path: String, w := 0.0, h := 0.0, yaw := 0.0) -> Node3D:
	var s := _scene(path)
	if s == null:
		return null
	var inst: Node3D = s.instantiate()
	var holder := Node3D.new()
	holder.add_child(inst)
	inst.rotation.y = yaw
	inst.scale = Vector3.ONE * KAYKIT_SCALE
	if w > 0.0 and h > 0.0:
		var a := _aabb(inst, Transform3D.IDENTITY)
		var swap := absf(sin(yaw)) > 0.7
		var sx: float = a.size.z if swap else a.size.x
		var sz: float = a.size.x if swap else a.size.z
		if sx > 0.01 and sz > 0.01:
			var kx := w / (sx / KAYKIT_SCALE)
			var kz := h / (sz / KAYKIT_SCALE)
			inst.scale = Vector3(kz if swap else kx, KAYKIT_SCALE, kx if swap else kz)
	return holder


static func _aabb(n: Node, xf: Transform3D) -> AABB:
	var out := AABB()
	var first := true
	if n is Node3D:
		xf = xf * (n as Node3D).transform
	if n is MeshInstance3D:
		out = xf * (n as MeshInstance3D).get_aabb()
		first = false
	for c in n.get_children():
		var b := _aabb(c, xf)
		if b.size != Vector3.ZERO:
			out = b if first else out.merge(b)
			first = false
	return out
