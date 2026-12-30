class_name CaudalLienzo
extends CanvasLayer
## Dibuja el 3D a otra resolución sin la pasada extra de Godot.
##
## En el renderer Compatibility, bajar `scaling_3d_scale` agrega una pasada de pantalla
## completa que lleva cada punto a color lineal y lo trae de vuelta. Acá el mismo mundo,
## con la misma cámara, se dibuja en un viewport del tamaño justo y después se copia
## agrandado: se ve igual y cuesta la mitad o menos.
##
##   var l := CaudalLienzo.new(); l.camara = camara; add_child(l); l.escala = 0.8

var camara: Camera3D
## Puntos por punto de pantalla, 0.25 .. 1.
var escala := 0.8:
	set(v):
		escala = clampf(v, 0.25, 1.0)
		_medir()
var vista3d: SubViewport
var _rect: TextureRect

func _init() -> void:
	layer = -100

func _ready() -> void:
	vista3d = SubViewport.new()
	vista3d.gui_disable_input = true
	vista3d.audio_listener_enable_3d = false
	vista3d.positional_shadow_atlas_size = 0
	vista3d.msaa_3d = get_viewport().msaa_3d
	vista3d.render_target_update_mode = SubViewport.UPDATE_ALWAYS
	add_child(vista3d)
	RenderingServer.viewport_attach_camera(vista3d.get_viewport_rid(), camara.get_camera_rid())
	_rect = TextureRect.new()
	_rect.set_anchors_and_offsets_preset(Control.PRESET_FULL_RECT)
	_rect.expand_mode = TextureRect.EXPAND_IGNORE_SIZE
	_rect.stretch_mode = TextureRect.STRETCH_SCALE
	_rect.mouse_filter = Control.MOUSE_FILTER_IGNORE
	_rect.texture_filter = CanvasItem.TEXTURE_FILTER_LINEAR
	_rect.texture = vista3d.get_texture()
	var m := ShaderMaterial.new()
	m.shader = Shader.new()
	m.shader.code = "shader_type canvas_item;\nrender_mode unshaded, blend_disabled;\nvoid fragment() { COLOR.a = 1.0; }"
	_rect.material = m
	add_child(_rect)
	get_viewport().disable_3d = true
	get_window().size_changed.connect(_medir)
	_medir()

func _exit_tree() -> void:
	get_viewport().disable_3d = false

func _medir() -> void:
	if vista3d:
		var t := Vector2(get_window().size) * escala
		vista3d.size = Vector2i(maxi(2, roundi(t.x)), maxi(2, roundi(t.y)))
