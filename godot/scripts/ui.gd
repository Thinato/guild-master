extends CanvasLayer
## Hall UI: top bar (date, gold, speed), roster, character / guild / memorial tabs, guild
## log and letter toasts. Emits signals; main.gd turns them into sim commands.

signal speed_changed(speed: int)
signal member_selected(id: int)
signal command(json: String)
signal open_expedition

var info_label: Label
var tide_label: Label
var roster: ItemList
var roster_ids: Array = []
var detail: RichTextLabel
var spec_box: HBoxContainer
var guild_text: RichTextLabel
var forge_box: GridContainer
var forge_built := false
var memorial_box: VBoxContainer
var log_text: RichTextLabel
var toasts: VBoxContainer
var policy_button: OptionButton
var speed_buttons: Array = []
var selected_id := 0
var last_toast_seq := -1
var last_memorial_count := -1

const POLICIES := ["MasterLooter", "NeedGreed", "LootCouncil", "Dkp"]


func _ready() -> void:
	_build_top_bar()
	_build_roster()
	_build_tabs()
	_build_log()
	toasts = VBoxContainer.new()
	toasts.set_anchors_and_offsets_preset(Control.PRESET_CENTER_TOP)
	toasts.position = Vector2(-300, 60)
	toasts.custom_minimum_size = Vector2(600, 0)
	toasts.mouse_filter = Control.MOUSE_FILTER_IGNORE
	add_child(toasts)


func _panel(preset: int) -> PanelContainer:
	var p := PanelContainer.new()
	p.set_anchors_and_offsets_preset(preset)
	add_child(p)
	return p


func _build_top_bar() -> void:
	var p := _panel(Control.PRESET_TOP_WIDE)
	p.offset_bottom = 44
	var h := HBoxContainer.new()
	h.add_theme_constant_override("separation", 12)
	p.add_child(h)
	info_label = Label.new()
	info_label.custom_minimum_size = Vector2(560, 0)
	h.add_child(info_label)
	for i in 4:
		var b := Button.new()
		b.text = ["Pause", "1x", "2x", "3x"][i]
		b.toggle_mode = true
		b.pressed.connect(func(): speed_changed.emit(i))
		h.add_child(b)
		speed_buttons.append(b)
	var ex := Button.new()
	ex.text = "Plan expedition..."
	ex.pressed.connect(func(): open_expedition.emit())
	h.add_child(ex)
	policy_button = OptionButton.new()
	for pol in POLICIES:
		policy_button.add_item("Loot: " + pol)
	policy_button.item_selected.connect(func(i): command.emit(JSON.stringify({"type": "SetLootPolicy", "policy": POLICIES[i]})))
	h.add_child(policy_button)
	tide_label = Label.new()
	h.add_child(tide_label)


func _build_roster() -> void:
	var p := _panel(Control.PRESET_LEFT_WIDE)
	p.offset_top = 50
	p.offset_right = 330
	p.offset_bottom = -190
	var v := VBoxContainer.new()
	p.add_child(v)
	var title := Label.new()
	title.text = "Roster"
	v.add_child(title)
	roster = ItemList.new()
	roster.size_flags_vertical = Control.SIZE_EXPAND_FILL
	roster.item_selected.connect(func(i): member_selected.emit(int(roster_ids[i])))
	v.add_child(roster)


func _build_tabs() -> void:
	var p := _panel(Control.PRESET_RIGHT_WIDE)
	p.offset_top = 50
	p.offset_left = -440
	p.offset_bottom = -190
	var tabs := TabContainer.new()
	p.add_child(tabs)
	var char_tab := VBoxContainer.new()
	char_tab.name = "Character"
	tabs.add_child(char_tab)
	spec_box = HBoxContainer.new()
	char_tab.add_child(spec_box)
	detail = RichTextLabel.new()
	detail.bbcode_enabled = true
	detail.size_flags_vertical = Control.SIZE_EXPAND_FILL
	char_tab.add_child(detail)
	var guild_tab := VBoxContainer.new()
	guild_tab.name = "Guild"
	tabs.add_child(guild_tab)
	var forge_label := Label.new()
	forge_label.text = "Workshop orders (crafters with the skill pick these up during work hours):"
	forge_label.autowrap_mode = TextServer.AUTOWRAP_WORD
	guild_tab.add_child(forge_label)
	forge_box = GridContainer.new()
	forge_box.columns = 2
	guild_tab.add_child(forge_box)
	var tools := HBoxContainer.new()
	guild_tab.add_child(tools)
	var eq := Button.new()
	eq.text = "Equip vault gear"
	eq.tooltip_text = "Give unused gear in the vault to whoever it upgrades most."
	eq.pressed.connect(func(): command.emit(JSON.stringify({"type": "AutoEquipVault"})))
	tools.add_child(eq)
	var rep := Button.new()
	rep.text = "Pay for repairs"
	rep.pressed.connect(func(): command.emit(JSON.stringify({"type": "RepairGear"})))
	tools.add_child(rep)
	guild_text = RichTextLabel.new()
	guild_text.bbcode_enabled = true
	guild_text.size_flags_vertical = Control.SIZE_EXPAND_FILL
	guild_tab.add_child(guild_text)
	var mem := ScrollContainer.new()
	mem.name = "Memorial"
	tabs.add_child(mem)
	memorial_box = VBoxContainer.new()
	memorial_box.size_flags_horizontal = Control.SIZE_EXPAND_FILL
	mem.add_child(memorial_box)


func _build_log() -> void:
	var p := _panel(Control.PRESET_BOTTOM_WIDE)
	p.offset_top = -184
	log_text = RichTextLabel.new()
	log_text.bbcode_enabled = true
	log_text.scroll_following = true
	p.add_child(log_text)


func set_speed(speed: int) -> void:
	for i in speed_buttons.size():
		speed_buttons[i].button_pressed = i == speed


func mood_color(m: float) -> String:
	if m < 25:
		return "#ff6060"
	if m < 45:
		return "#f0d060"
	return "#90f090"


func update(snap: Dictionary) -> void:
	info_label.text = "%s  |  %s  |  %d gold  |  %s" % [snap["guild_name"], snap["date"], int(snap["gold"]), snap["storyteller"]]
	var tide = snap.get("tide")
	tide_label.text = "Tide: %s up, %s down" % [", ".join(tide["ascendant"]), ", ".join(tide["waning"])] if tide else "Tide: calm"
	policy_button.select(POLICIES.find(snap["loot_policy"]))
	# Roster
	var prev_scroll := roster.get_v_scroll_bar().value
	roster.clear()
	roster_ids.clear()
	for m in snap["members"]:
		var spec: String = m["spec_name"] if m["spec_name"] else "no spec"
		roster.add_item("%s  L%d %s (%s)  mood %d" % [m["name"], int(m["level"]), m["class_name"], spec, int(m["mood"])])
		roster.set_item_custom_fg_color(roster.item_count - 1, Color.html(mood_color(m["mood"])))
		roster_ids.append(int(m["id"]))
		if int(m["id"]) == selected_id:
			roster.select(roster.item_count - 1)
	roster.get_v_scroll_bar().value = prev_scroll
	_update_detail(snap)
	_update_guild(snap)
	_update_memorial(snap)
	_update_log(snap)


func _find_member(snap: Dictionary, id: int) -> Dictionary:
	for group in ["members", "children"]:
		for m in snap[group]:
			if int(m["id"]) == id:
				return m
	return {}


func _update_detail(snap: Dictionary) -> void:
	for c in spec_box.get_children():
		c.queue_free()
	var m := _find_member(snap, selected_id)
	if m.is_empty():
		detail.text = "Click a member in the hall or the roster."
		return
	var t := "[b][font_size=20]%s[/font_size][/b]  (%s, age %d)\n" % [m["full_name"], m["status"], int(m["age"])]
	t += "Level %d %s — %s (%s)\n" % [int(m["level"]), m["class_name"], m["spec_name"] if m["spec_name"] else "no spec", m["role"]]
	t += "Mood [color=%s]%d[/color] — %s\n" % [mood_color(m["mood"]), int(m["mood"]), m["activity"]]
	t += "Faith: %s (favor %d)\n" % [m["god"] if m["god"] else "faithless", int(m["favor"])]
	t += "Traits: %s\n" % ", ".join(m["traits"])
	if m["vendetta"]:
		t += "[color=#ff9060]Vendetta: %s[/color]\n" % m["vendetta"]
	if m["injuries"].size() > 0:
		t += "[color=#ff8080]Injuries: %s[/color]\n" % ", ".join(m["injuries"])
	if m["effects"].size() > 0:
		t += "[color=#a0c0ff]Effects: %s[/color]\n" % ", ".join(m["effects"])
	t += "\n[b]Thoughts[/b]\n"
	for th in m["thoughts"]:
		var col := "#90f090" if th["mood"] >= 0 else "#ff8080"
		t += "  [color=%s]%+d[/color] %s\n" % [col, int(th["mood"]), th["label"]]
	t += "\n[b]Needs[/b]  "
	for n in m["needs"]:
		t += "%s %d%%  " % [n[0], int(n[1] * 100)]
	t += "\n\n[b]Relationships[/b]\n"
	for r in m["relations"]:
		var kinds := ", ".join(r["kinds"]).to_lower()
		t += "  %s %s(%+d)\n" % [r["name"], ("[" + kinds + "] ") if kinds != "" else "", int(r["opinion"])]
	t += "\n[b]Gear[/b]\n"
	for it in m["equipment"]:
		t += "  %s: %s%s (%d%%)\n" % [it["slot"], it["name"], " [heirloom]" if it["heirloom"] else "", int(it["durability"])]
	t += "\n[b]Professions[/b]\n"
	for s in m["skills"].slice(0, 5):
		t += "  %s %d (%s)\n" % [s["name"], int(s["level"]), s["passion"].to_lower()]
	detail.text = t
	if m["can_choose_spec"]:
		var lbl := Label.new()
		lbl.text = "Spec:"
		spec_box.add_child(lbl)
		for s in m["specs"]:
			var b := Button.new()
			var star := " *" if s["id"] == m["preferred_spec"] else ""
			b.text = s["name"] + star
			b.disabled = s["id"] == m["spec"]
			b.tooltip_text = "%s. * = their preferred spec. Respec costs gold." % s["role"]
			var who := int(m["id"])
			var spec_id: String = s["id"]
			b.pressed.connect(func(): command.emit(JSON.stringify({"type": "SetSpec", "who": who, "spec": spec_id})))
			spec_box.add_child(b)


func _update_guild(snap: Dictionary) -> void:
	if not forge_built:
		forge_built = true
		for r in snap["recipes"]:
			var b := Button.new()
			b.text = "%s (%s %d)" % [r[1], r[2], int(r[3])]
			var rid: String = r[0]
			b.pressed.connect(func(): command.emit(JSON.stringify({"type": "AddWorkOrder", "recipe": rid, "target": {"Count": 1}})))
			forge_box.add_child(b)
	var t := "[b]Stockpile[/b]\n"
	for s in snap["stockpile"]:
		t += "  %s: %d\n" % [s[1], int(s[2])]
	t += "\n[b]Work orders[/b]\n"
	for w in snap["work_orders"]:
		t += "  %s (%d)\n" % [w[1], int(w[2])]
	var tide = snap.get("tide")
	if tide:
		t += "\n[b]Current Divine Tide[/b]\n%s\n" % tide["notes"]
	var omen = snap.get("omen")
	if omen:
		t += "\n[b]Omens[/b]\n%s\n" % omen["notes"]
	t += "\n[b]Realm progress[/b]\n"
	for r in snap["rivals"]:
		t += "  %s — strength %.1f, %d members\n" % [r[0], r[1], int(r[2])]
	for rf in snap["realm_firsts"]:
		t += "  Realm first on %s: %s\n" % [rf[0], rf[1]]
	t += "\n[b]Children in the nursery[/b]: %d\n" % snap["children"].size()
	guild_text.text = t


func _update_memorial(snap: Dictionary) -> void:
	var fallen: Array = snap["fallen"]
	var key := fallen.size() * 1000
	for f in fallen:
		key += 1 if f["funeral_held"] else 0
	if key == last_memorial_count:
		return
	last_memorial_count = key
	for c in memorial_box.get_children():
		c.queue_free()
	if fallen.is_empty():
		var l := Label.new()
		l.text = "No one has fallen. Yet."
		memorial_box.add_child(l)
	for f in fallen:
		var h := HBoxContainer.new()
		var l := Label.new()
		l.text = "%s — %s" % [f["name"], f["cause"]]
		l.autowrap_mode = TextServer.AUTOWRAP_WORD
		l.custom_minimum_size = Vector2(300, 0)
		h.add_child(l)
		if not f["funeral_held"]:
			var b := Button.new()
			b.text = "Hold funeral"
			var who := int(f["id"])
			b.pressed.connect(func(): command.emit(JSON.stringify({"type": "HoldFuneral", "who": who})))
			h.add_child(b)
		memorial_box.add_child(h)


func _update_log(snap: Dictionary) -> void:
	var t := ""
	for e in snap["log"]:
		var text: String = e["text"].split("\n")[0]
		if e["letter"]:
			t += "[color=#ffe08a]%s  %s[/color]\n" % [e["date"], text]
		else:
			t += "[color=#b0b0b0]%s  %s[/color]\n" % [e["date"], text]
		if e["letter"] and int(e["seq"]) > last_toast_seq:
			last_toast_seq = int(e["seq"])
			if last_toast_seq > 0:
				toast(text)
	log_text.text = t


func toast(text: String) -> void:
	var p := PanelContainer.new()
	var l := Label.new()
	l.text = "✉ " + text
	l.autowrap_mode = TextServer.AUTOWRAP_WORD
	l.custom_minimum_size = Vector2(580, 0)
	p.add_child(l)
	toasts.add_child(p)
	while toasts.get_child_count() > 4:
		toasts.get_child(0).queue_free()
		toasts.remove_child(toasts.get_child(0))
	get_tree().create_timer(6.0).timeout.connect(func(): if is_instance_valid(p): p.queue_free())


func show_error(msg: String) -> void:
	if msg != "":
		toast("Can't do that: " + msg)


func show_report(lines: Array) -> void:
	var p := PanelContainer.new()
	p.set_anchors_and_offsets_preset(Control.PRESET_CENTER)
	p.custom_minimum_size = Vector2(760, 460)
	p.position = Vector2(-380, -230)
	var sb := StyleBoxFlat.new()
	sb.bg_color = Color(0.09, 0.09, 0.11, 0.97)
	sb.set_content_margin_all(14)
	p.add_theme_stylebox_override("panel", sb)
	add_child(p)
	var v := VBoxContainer.new()
	p.add_child(v)
	var title := Label.new()
	title.text = "Expedition report"
	title.add_theme_font_size_override("font_size", 22)
	v.add_child(title)
	var t := RichTextLabel.new()
	t.bbcode_enabled = true
	t.size_flags_vertical = Control.SIZE_EXPAND_FILL
	var text := ""
	for l in lines:
		var col := "#ffe08a" if ("died" in l or "Mourned" in l or "wipe" in l) else "#e0e0e0"
		text += "[color=%s]• %s[/color]\n" % [col, l]
	t.text = text
	v.add_child(t)
	var b := Button.new()
	b.text = "Back to the hall"
	b.pressed.connect(func(): p.queue_free())
	v.add_child(b)
