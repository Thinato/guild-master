extends CanvasLayer
## Start menu: new game (guild name, storyteller, save mode, seed) or continue a save.
## Lists the mods that will be loaded.

signal new_game(seed: int, storyteller: String, guild_name: String, commitment: bool)
signal continue_game(path: String)

var sim
var name_edit: LineEdit
var teller: OptionButton
var mode: OptionButton
var seed_spin: SpinBox
var error_label: Label
var tellers: Array = []


func _ready() -> void:
	var bg := ColorRect.new()
	bg.color = Color(0.08, 0.08, 0.1)
	bg.set_anchors_and_offsets_preset(Control.PRESET_FULL_RECT)
	add_child(bg)
	var panel := PanelContainer.new()
	panel.set_anchors_and_offsets_preset(Control.PRESET_CENTER)
	panel.custom_minimum_size = Vector2(620, 520)
	panel.position = Vector2(-310, -260)
	var sb := StyleBoxFlat.new()
	sb.bg_color = Color(0.13, 0.13, 0.16)
	sb.set_content_margin_all(24)
	panel.add_theme_stylebox_override("panel", sb)
	add_child(panel)
	var v := VBoxContainer.new()
	v.add_theme_constant_override("separation", 10)
	panel.add_child(v)
	var title := Label.new()
	title.text = "Guild Master"
	title.add_theme_font_size_override("font_size", 40)
	v.add_child(title)
	name_edit = _row(v, "Guild name", LineEdit.new())
	name_edit.text = "The Lantern Company"
	teller = _row(v, "Storyteller", OptionButton.new())
	var parsed = JSON.parse_string(sim.storytellers_json())
	tellers = parsed if parsed is Array else []
	for t in tellers:
		teller.add_item(t[1])
		teller.set_item_tooltip(teller.item_count - 1, t[2])
	for i in tellers.size():
		if tellers[i][0] == "chronicler":
			teller.select(i)
	mode = _row(v, "Saves", OptionButton.new())
	mode.add_item("Reload anytime")
	mode.add_item("Commitment (one save; every death sticks)")
	seed_spin = _row(v, "World seed", SpinBox.new())
	seed_spin.max_value = 999999
	seed_spin.value = randi() % 100000
	var mods = JSON.parse_string(sim.mods_json(get_parent().mod_roots()))
	var ml := Label.new()
	ml.text = "Mods: " + (", ".join(mods) if mods is Array and mods.size() > 0 else "none")
	ml.autowrap_mode = TextServer.AUTOWRAP_WORD
	v.add_child(ml)
	var start := Button.new()
	start.text = "New game"
	start.pressed.connect(func():
		var tid: String = tellers[teller.selected][0] if tellers.size() > 0 else "chronicler"
		new_game.emit(int(seed_spin.value), tid, name_edit.text, mode.selected == 1))
	v.add_child(start)
	for slot in [["commitment", "Continue (commitment)"], ["autosave", "Continue (autosave)"], ["manual", "Load manual save"]]:
		var path: String = get_parent().save_path(slot[0])
		if FileAccess.file_exists(path):
			var b := Button.new()
			b.text = slot[1]
			b.pressed.connect(func(): continue_game.emit(path))
			v.add_child(b)
	error_label = Label.new()
	error_label.modulate = Color(1, 0.5, 0.5)
	error_label.autowrap_mode = TextServer.AUTOWRAP_WORD
	v.add_child(error_label)


func _row(parent: Container, label: String, control: Control) -> Control:
	var h := HBoxContainer.new()
	var l := Label.new()
	l.text = label
	l.custom_minimum_size = Vector2(140, 0)
	h.add_child(l)
	control.size_flags_horizontal = Control.SIZE_EXPAND_FILL
	h.add_child(control)
	parent.add_child(h)
	return control


func show_error(msg: String) -> void:
	error_label.text = msg
