# Licencias

El código, los shaders, el valle, las capturas y el video de Caudal van con licencia
MIT: ver `LICENSE`. No se copió código de otros proyectos de agua.

## Lo que llevan adentro las bibliotecas compiladas

Los archivos de `proyecto/addons/caudal/bin/` incluyen partes de otros proyectos. Si los
distribuís, solos o dentro de un juego, llevá también estos avisos.

| Proyecto | Licencia | Texto |
|---|---|---|
| [godot-rust (gdext) 0.5.6](https://github.com/godot-rust/gdext) | MPL-2.0 | `licencias/MPL-2.0.txt` |
| [glam 0.32.1](https://github.com/bitshifter/glam-rs) | MIT o Apache-2.0 | `licencias/glam-MIT.txt` |
| [libc 0.2.192](https://github.com/rust-lang/libc) | MIT o Apache-2.0 | `licencias/libc-MIT.txt` |
| [Biblioteca estándar de Rust](https://www.rust-lang.org) | MIT o Apache-2.0 | `licencias/rust-MIT.txt`, `licencias/Apache-2.0.txt` |
| [mingw-w64](https://www.mingw-w64.org), solo en la de Windows | ZPL-2.1 y otras permisivas | `licencias/mingw-w64.txt` |

godot-rust se usa sin cambios. Su código fuente, en la versión exacta que se compiló,
está en https://crates.io/crates/godot/0.5.6 y en el repositorio de la tabla. La MPL-2.0
alcanza a los archivos de godot-rust, no al resto de Caudal.

El motor, [Godot](https://godotengine.org/license), es MIT y no se incluye acá.

## Sonidos

No están en el repositorio y el video va sin audio. Los de la demo se generaron con
[Mirelo](https://mirelo.ai/terms), y sus términos no dejan claro que se puedan
redistribuir con una licencia como la MIT.

## Referencias

Se miraron como referencia, sin usar su código: AnyWater (MIT, Apekshik Panigrahi),
Waterways (MIT, Kasper Arnklit Frandsen) y Sierra Water (MIT).

Método numérico: G. Stelling y S. Duinmeijer, "A staggered conservative scheme for
every Froude number in rapidly varied shallow water flows", 2003.
