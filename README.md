![Rumbix: la fiesta se mezcla sola](marca/png/portada-1280.png)

# Rumbix

App de escritorio para Linux, hecha en Rust, que analiza tu música, sugiere qué canción combina mejor
con la que está sonando, hace la mezcla sola y tiene un modo **hora loca**.

## Instalar en Fedora

    sudo dnf install https://raw.githubusercontent.com/softwarelab7/Rumbix/rpm/rumbix.rpm

Queda en el menú de aplicaciones con su ícono. El paquete agrega su propia fuente de
actualizaciones (`/etc/yum.repos.d/rumbix.repo`), así que las versiones nuevas llegan con
las del sistema. Cuando hay una, en la app aparece el botón **Actualizar**: Fedora pide la contraseña en una ventana,
y Rumbix se instala, se cierra y se vuelve a abrir.

Para quitarla: `sudo dnf remove rumbix`

## Compilarla

1. Instala lo necesario. Fedora:
   `sudo dnf install git gcc rust cargo pkgconf-pkg-config alsa-lib-devel webkit2gtk4.1-devel gtk3-devel librsvg2-devel openssl-devel`
2. Corre `cargo run --release -p ventana`

Con la tecla **F** aparece un medidor de fluidez. Si la ventana sale en blanco o va lenta, prueba
`WEBKIT_DISABLE_DMABUF_RENDERER=1 rumbix`. La ventana anterior, hecha con egui, se abre con `cargo run --release`.
`ventana/ui/index.html` también se abre en un navegador, con canciones inventadas y sin sonido.

### Publicar una versión

Sube el número en `ventana/Cargo.toml`, `ventana/tauri.conf.json` y `Cargo.toml`, y haz push a `main`.
GitHub corre las pruebas, arma el paquete y lo publica en la rama `rpm`.

**Firma.** Si existe el secreto `RUMBIX_FIRMA`, el paquete sale firmado y desde esa versión Fedora rechaza los que no lo estén.
La llave se crea una vez con `bash empaque/crear-firma.sh`. Quien controle la cuenta de GitHub también puede firmar,
así que la verificación en dos pasos de la cuenta sigue siendo indispensable.

## Usarla

- **Agregar carpeta** (o arrástrala a la ventana). Cada canción se analiza una sola vez.
  Lee MP3, FLAC, WAV, OGG (Vorbis) y M4A/AAC sin protección. No sirve con canciones de Spotify u otros servicios.
- **Empezar**, o doble clic en una canción.
- **Qué sigue** muestra las tres que mejor combinan, con puntaje de 0 a 100. Clic en una para elegirla.
- **Mezclar sola** pasa a la siguiente sin que toques nada. **Mezclar ya** adelanta la mezcla.
- La mezcla espera el comienzo de la próxima **frase** (bloque de unos 16 golpes) para que el cambio suene natural.
  Con «Mezclar ya» ves cuántos segundos faltan; tócalo otra vez para que entre de inmediato.
  Las rayitas bajo la onda marcan las frases: entre más alta, más cambia la canción ahí.
- **Apariencia** cambia la onda (Seda, Aurora o Perlas; la tecla O pasa de una a otra) y la letra.
- **¿Cómo sigue la fiesta?** Más suave, Igual o Más movida: cambia cuánto pesa la energía al escoger la siguiente.
- El **tono** sale en turquesa cuando pega con la canción que suena.
- **Hora loca en vivo**: efectos sobre la música (subida, repetir, eco, freno, sin bajos), sonidos y audios tuyos, con teclas 1 a 0.
  Con «Rumbix anima» los mete solo en los cambios de frase. Arrancarla o terminarla pide dos toques.
- **Control desde el teléfono**: botón Teléfono, se escanea el código y se maneja desde el navegador, en la misma red.
  Viene apagado. Solo entra quien tenga el código, y desde ahí no se puede borrar nada.
- **No repite**: lo que ya sonó en la fiesta no vuelve a salir en Qué sigue, aunque cierres la app. Pasadas 8 horas empieza de cero.
- **Carpetas al día**: si copias, mueves o borras canciones, Rumbix se da cuenta solo.
- **Género y carátula**: salen del archivo o de la carpeta, sin internet. El género se puede corregir por artista.
- **La que suena a un lado y la que sigue al otro**, con la onda que va de la una a la otra: se ve venir la próxima y dónde se cruzan.
  La barra de abajo encoge o agranda las carátulas y la onda en proporción; doble clic la devuelve al tamaño normal.
- **Lo que viene después**: cada canción es un bloque con su carátula y la hora a la que entra; más alto, más movida.
  Se arrastra una canción al puesto que uno quiera; lo demás lo escoge Rumbix. Un clic en un bloque deja ponerlo ya o quitarlo.
- **La onda** se mueve con los datos reales de la canción: bajos, voz y brillos por separado. Hay tres: Seda (una cinta de hilos),
  Aurora (cortinas de luz) y Perlas (un manto de bolitas). Al mezclar, una se encoge mientras la otra crece. Sin tarjeta de video, dibuja barras sencillas.
- **El cierre**: en Fiesta se marca la hora de acabar. Los últimos 40 minutos bajan de a poquitos y termina con una canción completa,
  la que tú escojas o la que mejor pegue. «30 minutos más» lo corre, y «Una más» sigue después del final.
- **Retomar la noche**: si se va la luz o se cierra la app, al abrir ofrece seguir en la misma canción, por donde iba.
- **Pedidos**: los invitados escanean un código, buscan en tu música y piden. Tú aceptas, también desde tu teléfono,
  y Rumbix la mete donde mejor pegue. Ellos solo ven títulos y artistas: no controlan nada ni ven tus archivos.
- **Modo comida**: música suave y más bajita. Al salir, el volumen y la energía suben de a poquitos.
- **Pedidos y cola**: cada pedido se pone de siguiente («Que siga») o al final de la cola («A la cola»). La cola se ve en orden en Pedidos,
  se sube, se baja o se quita, y el invitado ve en su celular en qué puesto va y en cuántos minutos suena.
- **Tipos de fiesta**: guarda cada una con su música, su hora loca y qué tan movida arranca.
- **Grabar la noche** en mp3, con la lista de canciones y la hora de cada una.
- **Sin silencios**: si se pierden los parlantes, los vuelve a buscar y sigue donde iba. Avisa qué archivos están dañados
  o incompletos y no los propone. Mientras suena, el computador no se duerme.
- **Volumen parejo**: mide cada canción con la norma EBU R128.
- **Audífonos**: con una segunda tarjeta de sonido, escucha la que sigue sin que suene en la fiesta.
- **La que suena** (tecla S) lleva la lista hasta la canción que está sonando.
- **Prendió** (tecla P) y **Enfrió** (tecla E): dile a la app cómo respondió la gente a lo que suena.
  Lo recuerda de una fiesta a otra. Toca de nuevo el mismo botón para quitar el voto.
- **Hora loca** es la barra rosada encima de tu música; se despliega ahí mismo, en rojo: arma la lista (en la ventana nueva, con **Elegir canciones**; en la anterior, con **+ Loca**), pon la hora y marca «Empieza sola a las».
  También puedes elegir una **carpeta**: si ya está dentro de tu música, o tiene copias de canciones que ya agregaste, no se duplican.
  Las canciones que copies ahí después entran solas al abrir la app. Lo que está en esta lista no suena antes de la hora loca.
  Siempre entra con un cruce corto de 4 segundos, para que se sienta el golpe; las demás se mezclan normal.
  Se activa una sola vez; para otra fiesta, vuelve a marcarla.
- Clic en la onda para saltar. Barra espaciadora para pausar.
- Clic derecho en una canción: ponerla ya, corregir el BPM si salió al doble o a la mitad, o quitarla.

## Cómo decide

| Criterio | Peso | Qué mira |
|---|---|---|
| Ritmo | 50 | Diferencia de BPM; acepta el doble y la mitad |
| Tonalidad | 30 | Distancia en la rueda de Camelot |
| Energía | 20 (38 si pides más suave o más movida) | Calmar, mantener o subir |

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

Las grabaciones usan el codificador LAME (LGPL), por medio de `mp3lame-encoder`.
