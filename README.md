# Caudal

Agua en tiempo real para Godot 4.8: ríos, lagos, cascadas y mar con una sola simulación.

[![Video de Caudal: tocá para verlo completo](medios/caudal.webp)](medios/caudal.mp4)

**[Ver el video completo](medios/caudal.mp4)** (2:17, sin audio; también [en 1280×576, para descargar](medios/caudal_1280.mp4?raw=true)): el valle se llena desde seco, la
cascada de varios ángulos, el mar, un barco, bombas y un río desviado.

El agua corre por el terreno, rodea piedras, se desvía si cavás, erosiona, reacciona a
bombas y lleva barcos. La cascada no es una textura ni partículas: es la misma agua y la
misma malla que el río.

| | |
|---|---|
| ![Cascada de frente](medios/cascada_frente.jpg) | ![Cascada de costado](medios/cascada_costado.jpg) |
| ![Olas en la playa](medios/mar.jpg) | ![Barco con estela](medios/barco.jpg) |
| ![Bomba en la laguna](medios/bomba.jpg) | ![Río desviado](medios/rio_desviado.jpg) |

La simulación (aguas someras) y la malla están en Rust y corren en un hilo aparte. Solo
se calcula lo que se mueve. En Godot son tres nodos:

- **`CaudalWater`**: el agua, y todo lo que flota, cae o explota en ella.
- **`CaudalTerrain`** (opcional): terreno que se redibuja cuando el agua o el pincel lo cambian.
- **`CaudalSonido`** (opcional): sonido que sigue a la cascada, la corriente, el mar y los barcos. Los archivos de audio los ponés vos.

## Estado

Versión 1.0, para Android (arm64), Windows y Linux (x86_64), con el renderer Compatibility.

- **Medido en un celular real:** solo la primera versión, con río y lago. Dio 59,2 FPS de promedio en un Moto G60s, con el 1 % más lento en 38.
- **Sin medir:** los FPS de la 1.0 completa en un celular real, y nada en un Windows real. Se probó en Linux, en Wine y en un emulador de Android sin placa gráfica.

Los números y los límites conocidos están en [docs/PRUEBAS.md](docs/PRUEBAS.md).

## Probar el valle

Abrí `proyecto` con Godot 4.8 y dale a **Reproducir**: las bibliotecas ya vienen
compiladas. Tocá el terreno para abrir un manantial. Con las otras herramientas tirás
bombas y piedras, cavás, levantás tierra o ponés un barco.

## Carpetas

- `proyecto/addons/caudal/`: el plugin (extensión, shader y bibliotecas).
- `proyecto/demo/`: el valle sandbox, la cámara y los controles.
- `proyecto/pruebas/`: capturas, video y prueba de dedos simulados. No va en la APK.
- `rust/nucleo/`: simulación, malla, textura y valle, sin depender de Godot.
- `rust/gd/`: la unión con Godot (godot-rust 0.5.6).
- `herramientas/compilar.sh`: compila las bibliotecas.

## Usarlo en otro proyecto

1. Copiá `addons/caudal` a tu proyecto y activalo en Proyecto > Ajustes del proyecto > Plugins.
2. Renderer: Compatibility.
3. Código mínimo:

```gdscript
var agua := CaudalWater.new()
add_child(agua)
# alturas: PackedFloat32Array de n*n, una por celda; n múltiplo de 16
agua.setup(alturas, PackedFloat32Array(), PackedFloat32Array(), n, 0.5)
var m := ShaderMaterial.new()
m.shader = load("res://addons/caudal/shaders/agua.gdshader")
m.set_shader_parameter("trama", ImageTexture.create_from_image(CaudalWater.detail_image(512)))
agua.set_material(m)
agua.flow = 24.0                 # m³/s por manantial
agua.add_spring(36.0, 27.0, 2.4) # x, z, radio
```

`setup(alturas, suelo, luz, n, celda)`: `suelo` es el terreno visible cuando las
alturas ya incluyen piedras; `luz` es la luz horneada 0..1. Los dos pueden ir vacíos.

### Lo que se puede tocar

| Propiedad | Qué hace |
|---|---|
| `flow` | Caudal de cada manantial, m³/s |
| `current` | 0 a 1: agua mansa o rápida |
| `erosion` | 0 = el suelo no cambia; 1 = se gasta rápido |
| `sea`, `sea_level`, `sea_waves` | Mar que entra por el borde del mapa donde el fondo está debajo del nivel; altura de ola en m |
| `speed`, `paused` | Velocidad del tiempo del agua |
| `detail`, `mesh_hz` | Distancia de detalle y mallas por segundo |
| `terrain` | El `CaudalTerrain` que se redibuja al cambiar el suelo |

| Función | Qué hace |
|---|---|
| `add_spring(x, z, radio)`, `clear_springs()`, `reset()` | Abrir y cerrar manantiales, vaciar |
| `sculpt(x, z, radio, metros)` | Cavar (negativo) o levantar |
| `throw_bomb(id, desde, velocidad, tamaño)`, `explode(punto, tamaño)` | Bombas |
| `drop_rock(id, desde, velocidad, radio, achatado)`, `add_rocks(filas)` | Piedras que el agua rodea |
| `add_boat(id, x, z, giro, largo)`, `drive_boat(id, acelerador, timón)`, `clear_boats()` | Barcos |
| `bodies()` | Dónde están bombas, piedras y barcos en este cuadro, para dibujarlos |
| `pick(id, desde, dirección)` | Rayo contra el agua o el suelo; contesta con la señal `picked` |
| `set_hardness(valores)` | Dureza del suelo por celda: 1 = no se erosiona |
| `restore_ground(piedras)` | Suelo como al principio |
| `ground_height(x, z)`, `raycast(desde, dirección)`, `stats()` | Consultas |

Señales: `exploded`, `splashed`, `rock_landed`, `rock_destroyed`, `ground_changed`, `picked`, `body_lost`.

Para que el terreno se pueda cavar:

```gdscript
var suelo := CaudalTerrain.new()
add_child(suelo)
# colores: RGBA8 por celda (roca, pasto, arena, luz); n múltiplo de 64
suelo.setup(alturas, colores, n, 0.5, direccion_del_sol)
suelo.set_material(mi_material)
agua.terrain = suelo
```

Los barcos, las bombas y las piedras se simulan acá pero los dibujás vos: el valle
muestra cómo, en `demo/valle.gd` y `demo/efectos.gd`.

## Compilar

Hace falta Rust 1.97 o más nuevo.

```sh
(cd rust && cargo test --release -p caudal_nucleo)   # pruebas de la simulación y la malla
herramientas/compilar.sh linux
```

Para Android y Windows, desde Linux:

```sh
rustup target add aarch64-linux-android x86_64-pc-windows-gnu
export ANDROID_NDK_HOME=/ruta/al/ndk                 # NDK r27c
herramientas/compilar.sh android windows             # Windows pide el paquete mingw-w64
```

En Windows alcanza con `cargo build --release -p caudal` dentro de `rust`, y copiar
`caudal.dll` a `proyecto/addons/caudal/bin/caudal.windows.x86_64.dll`.

Para exportar, abrí `proyecto` en Godot 4.8 con las plantillas de exportación: ya están
los presets de Android y Windows.

## Licencia

[MIT](LICENSE). Las bibliotecas compiladas llevan partes de otros proyectos, entre ellos
godot-rust (MPL-2.0): los avisos están en [LICENCIAS.md](LICENCIAS.md).
