![Rumbix: la fiesta se mezcla sola](marca/png/portada-1280.png)

# Rumbix

App de escritorio para Linux, hecha en Rust, que analiza tu música, sugiere qué canción combina mejor
con la que está sonando, hace la mezcla sola y tiene un modo **hora loca**.

## Abrirla

1. Instala Rust 1.95 o más nuevo desde <https://rustup.rs>.
   - Fedora: `sudo dnf install gcc pkgconf-pkg-config alsa-lib-devel`
   - Debian/Ubuntu: `sudo apt install build-essential pkg-config libasound2-dev`
2. Abre una terminal en esta carpeta y corre:

       cargo run --release

La primera vez tarda unos minutos porque compila todo. Después abre de una.
El programa queda en `target/release/`.

## La ventana nueva (en prueba)

Hay una segunda ventana, hecha con Tauri, con el diseño nuevo y animaciones. Usa el mismo motor
y la misma biblioteca. No abras las dos a la vez.

1. Fedora: `sudo dnf install webkit2gtk4.1-devel gtk3-devel librsvg2-devel openssl-devel`
   Debian/Ubuntu: `sudo apt install libwebkit2gtk-4.1-dev librsvg2-dev`
2. Corre: `cargo run --release -p ventana`

Con la tecla **F** aparece un medidor de fluidez. Si la ventana sale en blanco o va lenta, prueba:
`WEBKIT_DISABLE_DMABUF_RENDERER=1 cargo run --release -p ventana`

`ventana/ui/index.html` también se abre en un navegador, con canciones inventadas y sin sonido.

## Usarla

- **Agregar carpeta** (o arrástrala a la ventana). Cada canción se analiza una sola vez.
  Lee MP3, FLAC, WAV, OGG (Vorbis) y M4A/AAC sin protección. No sirve con canciones de Spotify u otros servicios.
- **Empezar**, o doble clic en una canción.
- **Qué sigue** muestra las tres que mejor combinan, con puntaje de 0 a 100. Clic en una para elegirla.
- **Mezclar sola** pasa a la siguiente sin que toques nada. **Mezclar ya** adelanta la mezcla.
- La mezcla espera el comienzo de la próxima **frase** (bloque de unos 16 golpes) para que el cambio suene natural.
  Con «Mezclar ya» ves cuántos segundos faltan; tócalo otra vez para que entre de inmediato.
  Las rayitas bajo la onda marcan las frases: entre más alta, más cambia la canción ahí.
- **Prendió** (tecla P) y **Enfrió** (tecla E): dile a la app cómo respondió la gente a lo que suena.
  Lo recuerda de una fiesta a otra. Toca de nuevo el mismo botón para quitar el voto.
- **Hora loca**: arma la lista (en la ventana nueva, con **Elegir canciones**; en la anterior, con **+ Loca**), pon la hora y marca «Empieza sola a las».
  Siempre entra con un cruce corto de 4 segundos, para que se sienta el golpe; las demás se mezclan normal.
  Se activa una sola vez; para otra fiesta, vuelve a marcarla.
- Clic en la onda para saltar. Barra espaciadora para pausar.
- Clic derecho en una canción: ponerla ya, corregir el BPM si salió al doble o a la mitad, o quitarla.

## Cómo decide

| Criterio | Peso | Qué mira |
|---|---|---|
| Ritmo | 50 | Diferencia de BPM; acepta el doble y la mitad |
| Tonalidad | 30 | Distancia en la rueda de Camelot |
| Energía | 20 | Calmar, mantener o subir |

Lo que marques con **Prendió** y **Enfrió** suma o resta hasta 30 puntos (45 en la hora loca).
Con un solo voto cambia poco; se va afirmando con cada fiesta.

En la hora loca pesa más la energía (ritmo 40, tonalidad 15, energía 45).
Si dos canciones están a menos de 6 % de BPM, ajusta la velocidad y cuadra los golpes;
la mezcla dura 8, 16 o 32 golpes, lo más parecido al tiempo que escojas;
si no, hace un cruce corto de hasta 4 segundos.

## El código

| Archivo | Qué hace |
|---|---|
| `src/audio.rs` | Lee los archivos de música |
| `src/analisis.rs` | BPM, golpes, frases, tonalidad, energía |
| `src/sugerir.rs` | Puntaje y orden de las canciones |
| `src/motor.rs` | Dos decks, mezcla y salida de sonido |
| `src/dj.rs` | Decide qué sigue, hora loca, guarda los datos |
| `src/ui.rs` | La ventana actual (egui) |
| `ventana/` | La ventana nueva (Tauri): `src/main.rs` conecta el motor y `ui/` es la pantalla |
| `ventana/DISENO.md` | Las reglas de diseño de la ventana nueva |

`cargo test --release` corre las pruebas.
`cargo run --release -- analizar cancion.mp3` muestra el análisis de una canción.
`cargo run --release --example mezclar -- a.mp3 b.mp3 salida.wav` guarda en un WAV la mezcla de dos canciones.

## Límites conocidos

- Las frases se calculan por los cambios de instrumentos y acordes. En canciones muy parejas
  puede equivocarse por un compás.
- Al ajustar la velocidad cambia un poco el tono (como un vinilo), máximo un semitono.
- Sigue a las bandas que aceleran o frenan de a poco. Un cambio brusco de tempo todavía puede desfasarla.

## Marca

Logo, colores, letra y reglas de uso: [`marca/`](marca/README.md).
