extends CanvasLayer
## Hall UI: top bar (date, gold, speed), roster, character / guild / memorial tabs, guild
## log and letter toasts. Emits signals; main.gd turns them into sim commands.

signal speed_changed(speed: int)
signal member_selected(id: int)
signal command(json: String)
signal open_expedition
signal build_requested(kind: String, w: int, h: int)
signal save_requested
signal load_requested

var info_label: Label
var tide_label: Label
var roster: ItemList
var roster_ids: Array = []
var detail: RichTextLabel
var tabs: TabContainer
var spec_box: HBoxContainer
var hall_room_text: RichTextLabel
var hall_room_buttons: HBoxContainer
var build_box: VBoxContainer
var wage_spin: SpinBox
var packing_box: GridContainer
var packing_spins := {}
var work_grid: GridContainer
var work_key := ""
var hall_key := ""
var selected_room := 0
var guild_text: RichTextLabel
var forge_box: GridContainer
var forge_built := false
var memorial_box: VBoxContainer
var log_text: RichTextLabel
var toasts: VBoxContainer
var policy_button: OptionButton
var speed_buttons: Array = []
var save_button: Button
var load_button: Button
var mode_label: Label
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
	for i in 5:
		var b := Button.new()
		b.text = ["Pause", "1x", "3x", "10x", "40x"][i]
		b.tooltip_text = ["Stop the clock (Space)", "A day takes about 14 minutes", "A day takes about 5 minutes", "A day takes under 1.5 minutes", "A day takes about 20 seconds"][i]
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
	save_button = Button.new()
	save_button.text = "Save"
	save_button.pressed.connect(func(): save_requested.emit())
	h.add_child(save_button)
	load_button = Button.new()
	load_button.text = "Load"
	load_button.pressed.connect(func(): load_requested.emit())
	h.add_child(load_button)
	mode_label = Label.new()
	h.add_child(mode_label)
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
	tabs = TabContainer.new()
	p.add_child(tabs)
	# The work grid needs room: widen the panel while it's open.
	tabs.tab_changed.connect(func(i): p.offset_left = -800 if tabs.get_tab_title(i) == "Work" else -440)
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
	_build_hall_tab(tabs)
	var work_scroll := ScrollContainer.new()
	work_scroll.name = "Work"
	tabs.add_child(work_scroll)
	work_grid = GridContainer.new()
	work_scroll.add_child(work_grid)
	var mem := ScrollContainer.new()
	mem.name = "Memorial"
	tabs.add_child(mem)
	memorial_box = VBoxContainer.new()
	memorial_box.size_flags_horizontal = Control.SIZE_EXPAND_FILL
	mem.add_child(memorial_box)


func _build_hall_tab(tabs: TabContainer) -> void:
	var scroll := ScrollContainer.new()
	scroll.name = "Hall"
	scroll.horizontal_scroll_mode = ScrollContainer.SCROLL_MODE_DISABLED
	tabs.add_child(scroll)
	var v := VBoxContainer.new()
	v.size_flags_horizontal = Control.SIZE_EXPAND_FILL
	scroll.add_child(v)
	hall_room_text = RichTextLabel.new()
	hall_room_text.bbcode_enabled = true
	hall_room_text.fit_content = true
	hall_room_text.custom_minimum_size = Vector2(420, 0)
	v.add_child(hall_room_text)
	hall_room_buttons = HBoxContainer.new()
	v.add_child(hall_room_buttons)
	var bl := Label.new()
	bl.text = "\nBuild (then click a spot in the hall; right-click cancels):"
	v.add_child(bl)
	build_box = VBoxContainer.new()
	v.add_child(build_box)
	var wl := HBoxContainer.new()
	v.add_child(wl)
	var wlab := Label.new()
	wlab.text = "\nWeekly wage per member:"
	wl.add_child(wlab)
	wage_spin = SpinBox.new()
	wage_spin.max_value = 500
	wage_spin.value_changed.connect(func(val): command.emit(JSON.stringify({"type": "SetWage", "gold": int(val)})))
	wl.add_child(wage_spin)
	var pl := Label.new()
	pl.text = "\nPacked per party member on expeditions (in stock):"
	v.add_child(pl)
	packing_box = GridContainer.new()
	packing_box.columns = 2
	v.add_child(packing_box)


func _update_hall(snap: Dictionary) -> void:
	var h: Dictionary = snap["hall"]
	var key := str(selected_room) + "|" + str(int(snap["gold"]))
	for r in h["rooms"]:
		key += "|%d:%d" % [int(r["id"]), int(r["tier"])]
	if key != hall_key:
		hall_key = key
		for c in hall_room_buttons.get_children():
			c.queue_free()
		var room := {}
		for r in h["rooms"]:
			if int(r["id"]) == selected_room:
				room = r
		if room.is_empty():
			hall_room_text.text = "[b]Rooms[/b]: %d. Click a room in the hall to inspect it.\nStorehouse holds %d of each material." % [h["rooms"].size(), int(h["capacity"])]
		else:
			var t := "[b]%s[/b] — %s (tier %d)\n" % [room["name"], room["tier_name"], int(room["tier"]) + 1]
			if room["activities"].size() > 0:
				t += "Used for: %s\n" % ", ".join(room["activities"])
			if room["stations"].size() > 0:
				t += "Stations: %s (best quality: %s)\n" % [", ".join(room["stations"]), room["quality_ceiling"]]
			hall_room_text.text = t
			var rid := int(room["id"])
			if room["upgrade"]:
				var up := Button.new()
				var u: Array = room["upgrade"]
				up.text = "Upgrade to %s (%d gold%s)" % [u[0], int(u[1]), (", " + u[2]) if u[2] != "" else ""]
				up.pressed.connect(func(): command.emit(JSON.stringify({"type": "UpgradeRoom", "room": rid})))
				hall_room_buttons.add_child(up)
			var dm := Button.new()
			dm.text = "Demolish"
			dm.pressed.connect(func(): command.emit(JSON.stringify({"type": "DemolishRoom", "room": rid})))
			hall_room_buttons.add_child(dm)
	if build_box.get_child_count() == 0:
		for k in h["catalog"]:
			var b := Button.new()
			b.text = "%s (%dx%d) — %d gold%s" % [k["name"], int(k["w"]), int(k["h"]), int(k["cost"]), (", " + k["materials"]) if k["materials"] != "" else ""]
			b.tooltip_text = k["desc"]
			var kid: String = k["id"]
			var kw := int(k["w"])
			var kh := int(k["h"])
			b.pressed.connect(func(): build_requested.emit(kid, kw, kh))
			build_box.add_child(b)
		for p in h["packing"]:
			var l := Label.new()
			packing_box.add_child(l)
			var s := SpinBox.new()
			s.max_value = 5
			var mid: String = p[0]
			s.value_changed.connect(func(val): command.emit(JSON.stringify({"type": "SetPacking", "material": mid, "per_member": int(val)})))
			packing_box.add_child(s)
			packing_spins[mid] = [l, s]
	wage_spin.set_value_no_signal(h["wage"])
	wage_spin.tooltip_text = "Members expect about %d at their level." % int(h["expected_wage"])
	for p in h["packing"]:
		var pair: Array = packing_spins.get(p[0], [])
		if pair.size() == 2:
			pair[0].text = "%s (%d)" % [p[1], int(p[3])]
			pair[1].set_value_no_signal(p[2])


func _update_work(snap: Dictionary) -> void:
	var h: Dictionary = snap["hall"]
	var key := ""
	for row in h["work_grid"]:
		key += str(row)
	if key == work_key:
		return
	work_key = key
	for c in work_grid.get_children():
		c.queue_free()
	var profs: Array = h["work_professions"]
	work_grid.columns = profs.size() + 1
	var corner := Label.new()
	corner.text = "level·priority"
	corner.tooltip_text = "Click to cycle priority: 1 = first, 4 = last, - = never."
	work_grid.add_child(corner)
	for p in profs:
		var l := Label.new()
		l.text = p[1].substr(0, 7)
		l.tooltip_text = p[1]
		work_grid.add_child(l)
	for row in h["work_grid"]:
		var n := Label.new()
		n.text = row["name"]
		work_grid.add_child(n)
		var who := int(row["id"])
		for cell in row["cells"]:
			var b := Button.new()
			var prio := int(cell[2])
			b.text = "%d·%s" % [int(cell[1]), str(prio) if prio > 0 else "-"]
			b.tooltip_text = "Level %d, %s. Click to change priority." % [int(cell[1]), cell[3].to_lower()]
			if cell[3] == "Burning":
				b.modulate = Color(1.0, 0.75, 0.4)
			elif cell[3] == "Interested":
				b.modulate = Color(1.0, 0.95, 0.7)
			elif cell[3] == "Averse":
				b.modulate = Color(0.7, 0.7, 0.9)
			var prof: String = cell[0]
			var nxt := (prio + 1) % 5
			b.pressed.connect(func(): command.emit(JSON.stringify({"type": "SetWorkPriority", "who": who, "profession": prof, "priority": nxt})))
			work_grid.add_child(b)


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


var info_snap := {}


## Top bar, with the clock to the minute (the date string carries the hour as HH:00).
func set_minute(minute: int) -> void:
	var snap := info_snap
	if snap.is_empty():
		return
	var date: String = snap["date"]
	if date.ends_with(":00"):
		date = date.substr(0, date.length() - 2) + "%02d" % minute
	info_label.text = "%s  |  %s  |  %d gold  |  %s" % [snap["guild_name"], date, int(snap["gold"]), snap["storyteller"]]


func update(snap: Dictionary) -> void:
	info_snap = snap
	set_minute(int(snap.get("minute", 0)))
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
	_update_hall(snap)
	_update_work(snap)
	_update_log(snap)


func _find_member(snap: Dictionary, id: int) -> Dictionary:
	for group in ["members", "children"]:
		for m in snap[group]:
			if int(m["id"]) == id:
				return m
	return {}


var detail_doing := ""


## Every in-game minute: keep "what they're doing" in the detail panel current.
func update_doing(ps: Dictionary) -> void:
	for entry in ps.get("people", []):
		if int(entry[0]) != selected_id:
			continue
		var now: String = entry[1]["text"]
		if detail_doing != "" and now != detail_doing:
			detail.text = detail.text.replace("— " + detail_doing + "\n", "— " + now + "\n")
			detail_doing = now
		return


func _update_detail(snap: Dictionary) -> void:
	for c in spec_box.get_children():
		c.queue_free()
	var m := _find_member(snap, selected_id)
	if m.is_empty():
		detail.text = "Click a member in the hall or the roster."
		return
	var t := "[b][font_size=20]%s[/font_size][/b]  (%s, age %d)\n" % [m["full_name"], m["status"], int(m["age"])]
	t += "Level %d %s — %s (%s)\n" % [int(m["level"]), m["class_name"], m["spec_name"] if m["spec_name"] else "no spec", m["role"]]
	var doing: String = m["doing"]["text"] if m.get("doing") is Dictionary else m["activity"]
	detail_doing = doing
	t += "Mood [color=%s]%d[/color] — %s\n" % [mood_color(m["mood"]), int(m["mood"]), doing]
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


func select_tab(i: int) -> void:
	tabs.current_tab = i


## Commitment mode: no manual saves or loads; the game autosaves into one slot.
func set_commitment(on: bool) -> void:
	save_button.visible = not on
	load_button.visible = not on
	mode_label.text = "Commitment" if on else ""
	mode_label.tooltip_text = "One save, kept up to date automatically. Every death sticks."
