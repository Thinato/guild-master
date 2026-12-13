extends CanvasLayer
## Expedition planner: destination, roster, who gathers which resource, who interrupts,
## when to use cooldowns. Emits `start(json)` with a StartExpedition command.

signal start(json: String)
signal closed

var snap: Dictionary
var dungeon_pick: OptionButton
var dungeon_info: RichTextLabel
var roster_box: VBoxContainer
var checks := {}  # member id -> CheckBox
var gather_box: VBoxContainer
var gather_picks := {}  # node id -> OptionButton
var interrupt_pick: OptionButton
var leader_pick: OptionButton
var leader_note: Label
var leader_chosen := 0  # member id the player picked as leader (0 = default: highest level)
var cooldown_pick: OptionButton
var count_label: Label
var error_label: Label
var dungeons: Array = []

const COOLDOWNS := [[1.0, "On the pull"], [0.6, "Boss at 60%"], [0.3, "Boss at 30%"]]
const STYLES := {
	"Greedy": "searches every side passage for loot",
	"Cautious": "skips fights that aren't worth it, sneaks past what it can",
	"Reckless": "picks every fight, even for nothing",
	"Steady": "takes a detour when the loot is worth the risk",
}


func _ready() -> void:
	dungeons = snap["dungeons"]
	var dim := ColorRect.new()
	dim.color = Color(0, 0, 0, 0.55)
	dim.set_anchors_and_offsets_preset(Control.PRESET_FULL_RECT)
	add_child(dim)
	var panel := PanelContainer.new()
	panel.set_anchors_and_offsets_preset(Control.PRESET_CENTER)
	panel.custom_minimum_size = Vector2(1100, 720)
	panel.position = Vector2(-550, -360)
	var sb := StyleBoxFlat.new()
	sb.bg_color = Color(0.09, 0.09, 0.11, 0.97)
	sb.set_content_margin_all(14)
	panel.add_theme_stylebox_override("panel", sb)
	add_child(panel)
	var root := VBoxContainer.new()
	panel.add_child(root)
	var title := Label.new()
	title.text = "Plan an expedition"
	title.add_theme_font_size_override("font_size", 22)
	root.add_child(title)
	var cols := HBoxContainer.new()
	cols.size_flags_vertical = Control.SIZE_EXPAND_FILL
	cols.add_theme_constant_override("separation", 16)
	root.add_child(cols)

	# Left: destination + info
	var left := VBoxContainer.new()
	left.custom_minimum_size = Vector2(340, 0)
	cols.add_child(left)
	dungeon_pick = OptionButton.new()
	for d in dungeons:
		dungeon_pick.add_item("%s (%s, level %d)%s" % [d["name"], d["kind"], int(d["level"]), "  [locked]" if d["locked"] else ""])
	dungeon_pick.item_selected.connect(func(_i): _refresh())
	left.add_child(dungeon_pick)
	dungeon_info = RichTextLabel.new()
	dungeon_info.bbcode_enabled = true
	dungeon_info.size_flags_vertical = Control.SIZE_EXPAND_FILL
	left.add_child(dungeon_info)

	# Middle: roster
	var mid := VBoxContainer.new()
	mid.custom_minimum_size = Vector2(420, 0)
	cols.add_child(mid)
	var hb := HBoxContainer.new()
	mid.add_child(hb)
	count_label = Label.new()
	hb.add_child(count_label)
	var suggest := Button.new()
	suggest.text = "Suggest a party"
	suggest.pressed.connect(_suggest)
	hb.add_child(suggest)
	var scroll := ScrollContainer.new()
	scroll.size_flags_vertical = Control.SIZE_EXPAND_FILL
	mid.add_child(scroll)
	roster_box = VBoxContainer.new()
	scroll.add_child(roster_box)
	for m in snap["members"]:
		var cb := CheckBox.new()
		var unavailable: bool = m["laid_up"] or m["activity"] == "Sulking"
		var role: String = m["role"]
		cb.text = "%s  L%d %s — %s  (mood %d)%s" % [m["name"], int(m["level"]), m["class_name"], role, int(m["mood"]), "  [unavailable]" if unavailable else ""]
		cb.disabled = unavailable
		cb.toggled.connect(func(_on): _refresh())
		roster_box.add_child(cb)
		checks[int(m["id"])] = cb

	# Right: plan
	var right := VBoxContainer.new()
	right.custom_minimum_size = Vector2(300, 0)
	cols.add_child(right)
	var ll := Label.new()
	ll.text = "Leader (makes the calls on the way)"
	right.add_child(ll)
	leader_pick = OptionButton.new()
	leader_pick.item_selected.connect(func(i):
		leader_chosen = int(leader_pick.get_item_metadata(i))
		_leader_note())
	right.add_child(leader_pick)
	leader_note = Label.new()
	leader_note.autowrap_mode = TextServer.AUTOWRAP_WORD_SMART
	leader_note.custom_minimum_size = Vector2(290, 0)
	leader_note.modulate = Color(0.8, 0.85, 1.0)
	right.add_child(leader_note)
	var gl := Label.new()
	gl.text = "\nGatherers"
	right.add_child(gl)
	gather_box = VBoxContainer.new()
	right.add_child(gather_box)
	var il := Label.new()
	il.text = "\nInterrupts"
	right.add_child(il)
	interrupt_pick = OptionButton.new()
	right.add_child(interrupt_pick)
	var cl := Label.new()
	cl.text = "\nMajor cooldowns"
	right.add_child(cl)
	cooldown_pick = OptionButton.new()
	for c in COOLDOWNS:
		cooldown_pick.add_item(c[1])
	cooldown_pick.select(1)
	right.add_child(cooldown_pick)

	error_label = Label.new()
	error_label.modulate = Color(1, 0.5, 0.5)
	root.add_child(error_label)
	var buttons := HBoxContainer.new()
	root.add_child(buttons)
	var go := Button.new()
	go.text = "Set out"
	go.pressed.connect(_start)
	buttons.add_child(go)
	var cancel := Button.new()
	cancel.text = "Cancel"
	cancel.pressed.connect(func(): closed.emit())
	buttons.add_child(cancel)
	_suggest()


func _dungeon() -> Dictionary:
	return dungeons[max(0, dungeon_pick.selected)]


func _member(id: int) -> Dictionary:
	for m in snap["members"]:
		if int(m["id"]) == id:
			return m
	return {}


func _party() -> Array:
	var out := []
	for id in checks:
		if checks[id].button_pressed:
			out.append(id)
	return out


func _skill(m: Dictionary, profession_name: String) -> int:
	for s in m["skills"]:
		if s["name"] == profession_name:
			return int(s["level"])
	return 1


## Tanks and healers first, then the strongest damage dealers; bring the best gatherer.
func _suggest() -> void:
	var d := _dungeon()
	var size: int = int(d["party_max"])
	var avail := []
	for m in snap["members"]:
		if not checks[int(m["id"])].disabled:
			avail.append(m)
	avail.sort_custom(func(a, b): return a["level"] > b["level"])
	var pick := []
	var want_tanks := 2 if size >= 8 else 1
	var want_heals := 2 if size >= 8 else 1
	for m in avail:
		if m["role"] == "Tank" and want_tanks > 0:
			pick.append(m)
			want_tanks -= 1
		elif m["role"] == "Healer" and want_heals > 0:
			pick.append(m)
			want_heals -= 1
	# The best gatherer for the rarest node comes along.
	var best_node: Array = []
	for n in d["nodes"]:
		if best_node.is_empty() or n[3] > best_node[3]:
			best_node = n
	if not best_node.is_empty():
		var gatherer = null
		for m in avail:
			if gatherer == null or _skill(m, best_node[2]) > _skill(gatherer, best_node[2]):
				gatherer = m
		if gatherer != null and not pick.has(gatherer):
			pick.append(gatherer)
	for m in avail:
		if pick.size() >= size:
			break
		if not pick.has(m):
			pick.append(m)
	for id in checks:
		checks[id].button_pressed = false
	for m in pick:
		checks[int(m["id"])].button_pressed = true
	_refresh()


func _refresh() -> void:
	var d := _dungeon()
	var party := _party()
	count_label.text = "Party: %d (needs %d-%d)  " % [party.size(), int(d["party_min"]), int(d["party_max"])]
	var t := "[b]%s[/b]\n%s\n\n[b]Map[/b] (the way to the boss must be cleared; side passages are up to the leader)\n" % [d["name"], d["desc"]]
	for r in d["rooms"]:
		var foes: Array = r[1]
		var what: String = ", ".join(foes) if foes.size() > 0 else "no enemies"
		t += "  %s %s — %s\n" % ["•" if r[2] else "◦", r[0], what]
	t += "  [color=#a0a0a0](• on the way, ◦ side passage)[/color]\n"
	t += "\n[b]Resources[/b]\n"
	for n in d["nodes"]:
		t += "  • %s — %s %d%s\n" % [n[1], n[2], int(n[3]), "" if n[4] else " [destroyed until reset]"]
	if d["locked"]:
		t += "\n[color=#ff8080]Locked until the weekly reset.[/color]"
	dungeon_info.text = t
	# Gatherer pickers: one per distinct node type.
	for c in gather_box.get_children():
		c.queue_free()
	gather_picks.clear()
	var seen := {}
	for n in d["nodes"]:
		if seen.has(n[0]):
			continue
		seen[n[0]] = true
		var row := HBoxContainer.new()
		var l := Label.new()
		l.text = "%s (%s %d)" % [n[1], n[2], int(n[3])]
		l.custom_minimum_size = Vector2(150, 0)
		row.add_child(l)
		var opt := OptionButton.new()
		opt.add_item("nobody")
		opt.set_item_metadata(0, 0)
		var best_i := 0
		var best_lvl := 0
		for id in party:
			var m := _member(id)
			var lvl := _skill(m, n[2])
			opt.add_item("%s (%d)" % [m["name"], lvl])
			opt.set_item_metadata(opt.item_count - 1, id)
			if lvl > best_lvl:
				best_lvl = lvl
				best_i = opt.item_count - 1
		opt.select(best_i)
		row.add_child(opt)
		gather_box.add_child(row)
		gather_picks[n[0]] = opt
	var prev_leader := leader_chosen
	leader_pick.clear()
	var best_lead := -1
	var best_level := -1
	for id in party:
		var m := _member(id)
		leader_pick.add_item("%s (L%d, %s)" % [m["name"], int(m["level"]), m["leader_style"].to_lower()])
		leader_pick.set_item_metadata(leader_pick.item_count - 1, id)
		if id == prev_leader:
			best_lead = leader_pick.item_count - 1
			best_level = 1000
		elif int(m["level"]) > best_level:
			best_level = int(m["level"])
			best_lead = leader_pick.item_count - 1
	if best_lead >= 0:
		leader_pick.select(best_lead)
	_leader_note()
	interrupt_pick.clear()
	interrupt_pick.add_item("anyone")
	interrupt_pick.set_item_metadata(0, 0)
	for id in party:
		var m := _member(id)
		interrupt_pick.add_item("%s (%s)" % [m["name"], m["class_name"]])
		interrupt_pick.set_item_metadata(interrupt_pick.item_count - 1, id)


func _leader_note() -> void:
	if leader_pick.item_count == 0 or leader_pick.selected < 0:
		leader_note.text = ""
		return
	var m := _member(int(leader_pick.get_item_metadata(leader_pick.selected)))
	leader_note.text = "%s is %s: %s." % [m["name"], m["leader_style"].to_lower(), STYLES.get(m["leader_style"], "")]


func build_command() -> String:
	var d := _dungeon()
	var gatherers := {}
	for node_id in gather_picks:
		var opt: OptionButton = gather_picks[node_id]
		var who := int(opt.get_item_metadata(opt.selected))
		if who != 0:
			gatherers[node_id] = who
	var spec := {
		"dungeon": d["id"],
		"party": _party(),
		"gatherers": gatherers,
		"cooldowns_at": COOLDOWNS[cooldown_pick.selected][0],
	}
	if leader_pick.item_count > 0 and leader_pick.selected >= 0:
		spec["leader"] = int(leader_pick.get_item_metadata(leader_pick.selected))
	var interrupter := int(interrupt_pick.get_item_metadata(max(0, interrupt_pick.selected)))
	if interrupter != 0:
		spec["interrupter"] = interrupter
	return JSON.stringify({"type": "StartExpedition", "spec": spec})


func select_dungeon(id: String) -> void:
	for i in dungeons.size():
		if dungeons[i]["id"] == id:
			dungeon_pick.select(i)
	_suggest()


func _start() -> void:
	start.emit(build_command())


func show_error(msg: String) -> void:
	error_label.text = msg
