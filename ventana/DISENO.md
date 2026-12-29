# Reglas de diseño de Rumbix

Una sola especificación para toda la ventana. Los valores viven como variables al comienzo de
`ui/estilo.css`; si algo nuevo necesita un número, se toma de aquí.

| Tema | Regla | De dónde sale |
|---|---|---|
| Espaciado | 4, 8, 12, 16, 24, 32 px (`--e1` a `--e6`). 2 px (`--e0`) solo para ajustes dentro de un control | Carbon; Fluent 2 y Atlassian comparten esos pasos |
| Letra | 13 auxiliar, 15 texto, 18 títulos y cifras, 22 marca (`--l1` a `--l4`). Los títulos de los decks crecen con la pantalla | Mínimos de Apple (10 pt en Mac, 11 pt en iPhone); la escala es propia |
| Controles | 36 px con ratón, 44 px los principales y todo lo que se toca con el dedo (`--c1`, `--c2`) | Apple y Fluent 2: 44 × 44 al tocar |
| Contraste | Texto normal 4,5 a 1 como mínimo, también en modo hora loca | WCAG AA, citada por Apple |
| Tono | La ficha es neutra; turquesa significa una sola cosa: pega con la que suena | Propia |
| Color | Nunca es la única señal: lo elegido dice «Sigue», los votos llevan icono y texto | Apple |
| Esquinas | 4 fichas, 8 controles y filas, 12 menús (`--r1` a `--r3`) | Propia |
| Movimiento | Botones y paneles por debajo de 300 ms; un solo momento grande, la hora loca. Con «reducir movimiento» no hay vuelos, papelillo ni telón | Apple y las guías de Emil Kowalski |

Lo que es propio y no se cambia por parecerse a otra plataforma: la onda que va de la carátula de la que suena a la de la que sigue, los bloques que suben con la energía,
que cada canción conserve su color entre «sigue» y «suena», el rosado de la hora loca y que al arrancar todo pase a amarillo,
y el logo en Anybody. Los colores base son berenjena `#1c1436`, amarillo `#ffb829`, turquesa `#19b8a6` y rosado `#ff3f7f`.
La letra de fábrica es Cartel (Big Shoulders e Instrument Sans); se cambia en Apariencia.
