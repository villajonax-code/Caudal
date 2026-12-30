# Caudal 1.1 contra water-shader-lab, capa por capa

[water-shader-lab](https://github.com/dxu/water-shader-lab) es un laboratorio web de
capas de agua. Su código no declara licencia, así que acá no hay ni una línea copiada: se
estudió qué hace cada capa y se escribió de nuevo para Godot, para una superficie que
corre, cae y rompe, y para un teléfono.

| Capa del laboratorio | En Caudal 1.0 | En la 1.1 |
|---|---|---|
| Transparencia y color del fondo | Solo opacidad | Absorción por canal: el rojo se va primero |
| Reflejo | Un cielo calculado, sin la escena | La escena de verdad, desde una cámara espejada |
| Fresnel | Sí | Sí, ajustado para el reflejo real |
| Olas | Sí, simuladas | Igual: es el corazón del plugin |
| Refracción | No | Sí, sin leer la pantalla |
| Cáusticas | No | Sí, en el fondo, piedras y cascos |
| Ondas finas | No | Una segunda grilla con anillos y estelas |
| Menisco y orilla | Encaje blanco | Orilla mojada y línea de contacto |
| Brillo del sol | Chispas sueltas | Camino del sol con halo y chispas |
| Espuma | Fija por umbral | Nace donde se bate, se agujerea y se deshace |
| Salpicaduras | Columna lisa y gotas sin peso propio | Lenguas que se deshilachan y gotas que dejan anillos |
| Rayos de luz | No | Haces de sol en lo hondo |
| Postproceso (resplandor y desenfoque) | No | **Afuera**: ver abajo |

**Por qué no hay postproceso.** Una sola pasada de pantalla completa de Godot, casi
vacía, costó 5,9 ms de placa en el emulador del Moto G60s. El resplandor pide varias. El
camino del sol y el velo turquesa se dibujan en la misma pasada del agua.
