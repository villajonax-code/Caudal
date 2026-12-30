# Cómo se ve el agua: `CaudalVista` (1.1)

La simulación es la de siempre: un solo cálculo para río, laguna, cascada y mar.
`CaudalVista` se ocupa de la imagen. Es opcional: un proyecto hecho con la 1.0 sigue
andando sin tocar nada.

```gdscript
var vista := CaudalVista.new()
add_child(vista)
vista.preparar(agua, camara, trama)       # la misma textura `trama` del material del agua
vista.sumar_agua(material_del_agua)       # shader addons/caudal/shaders/agua.gdshader
vista.sumar_suelo(terreno, mat_suelo)     # CaudalTerrain; el shader incluye fondo.gdshaderinc
vista.sumar_fondo(mat_piedras)            # piedras, barcos u otro suelo
vista.reflejar(arbol)                     # lo que tiene que verse en el reflejo
```

## Las capas

`vista.capa("causticas", false)` apaga una. Apagada no cuesta nada: su código no se compila.

| Capa | Qué hace |
|---|---|
| `reflejos` | La escena de verdad, dibujada desde una cámara espejada contra el agua |
| `fondo` | El agua se come primero el rojo; lo hondo vira a turquesa |
| `refraccion` | El fondo se ve más cerca y se corre con las olas |
| `causticas` | Red de luz que ondula sobre el fondo |
| `rayos` | La misma luz metida en lo hondo, estirada hacia el sol |
| `ondas` | Anillos y estelas finas de una segunda grilla de 24 × 24 m |
| `borde` | Orilla mojada y línea de contacto con piedras y barcos |
| `brillo` | Camino del sol y chispas |
| `espuma` | Nace donde el agua se bate, se abre en agujeros y se deshace |
| `gotas` | Gotas y bruma en cascadas, barcos y bombas; al caer hacen anillos |

## Reflejos

- La cámara espejada mira el plano del agua que más se ve. Lo que está bajo ese plano se
  aplasta contra él, así que no hace falta recortar con un plano aparte.
- En ríos en pendiente y olas altas el plano no alcanza: por vértice se avanza un poco
  sobre el mapa de alturas para saber a qué distancia está lo que se refleja.
- Con la cámara y la escena quietas se reusa el reflejo anterior. Si no hay agua a la
  vista no se dibuja.
- `vista.calidad`: puntos por lado respecto del 3D. Con 0,5 no se distingue del reflejo
  completo a la resolución de un Moto G60s; con 0,35 los bordes se ablandan.
- `vista.perfil("movil")` usa 0,5 y `vista.perfil("alto")` usa 1,0.
- `vista.cosas`: hasta 4 barcos o bombas como `Vector4(x, y, z, radio)`. Su reflejo se
  calcula con la distancia exacta y queda pegado al casco.
- `vista.agitado = true` mientras se mueva algo que se refleja.

## `CaudalLienzo`: el 3D a otra resolución, más barato

En Compatibility, bajar `scaling_3d_scale` agrega una pasada de pantalla completa. El
lienzo dibuja el mismo mundo en un viewport del tamaño justo y lo copia agrandado.

```gdscript
var lienzo := CaudalLienzo.new()
lienzo.camara = camara
lienzo.escala = 0.8
add_child(lienzo)
vista.lienzo = lienzo      # antes de vista.preparar()
```

## Agua honda

Donde hay más de 1,6 m, el agua ya tapa el fondo. `CaudalWater.opaque_depth` separa esos
cuadros en una malla opaca que se dibuja primero, así el suelo de abajo no se pinta.
`CaudalVista` lo activa sola; en 0 queda como en la 1.0.

## Para otros plugins

`CaudalWater` agrega, sin cambiar lo que había: `level_texture()`, `ripple_texture()`,
`ground_texture()`, `ripple_area()`, `reflection_level()`, `reflection_rect(vp, nivel)`,
`water_height(x, z)`, `add_ripple()`, `opaque_depth`, `save_state()` y `load_state()`.
