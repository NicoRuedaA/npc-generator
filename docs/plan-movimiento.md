# Mejora general: aspecto, movimiento y modelos para juegos

**Dónde:** rama `feat/mejoras-visuales-2`, creada desde `origin/main` (`bb758e1`). Hecho el 28-12-2026, sin commit.

## Qué se revisó y qué faltaba

| Faceta | Situación de partida | Resultado |
|---|---|---|
| Piel | Clara con aspecto de porcelana; oscura, gris y mate | Más cálidas y con relieve; mismo tono en cara y cuerpo |
| Ojos y dientes | Demasiado luminosos en piel oscura | Ajustados al tono de piel |
| Pelo y barba | Raya oscura como una grieta; barba como fieltro | Raya de piel con pelos cortos; barba con mechones |
| Ropa | Lisa en codos, rodillas y cintura | Arrugas donde se dobla |
| Esqueleto | 64 articulaciones, sin movimientos | 70 huesos con nombre en los modelos exportados |
| Animación | Solo posturas fijas | Ocho movimientos con carácter propio por persona |
| Cara | Solo expresiones fijas | Diez gestos regulables, con parpadeo y boca que se abre |
| Modelos | Dependían de una herramienta de otro proyecto | Orden `face-app export`, un GLB completo por persona |

## Decisiones

- El aspecto nuevo solo afecta a los códigos con rasgos continuos; `SF1` y `SF2` no cambian.
- `Rig` conserva sus articulaciones y su orden, porque lo usa Open City. Los huesos añadidos solo existen en el modelo exportado.
- La línea entre los labios se decide por distancia sobre la piel, no por altura: con la boca cerrada los labios se solapan.
- Los párpados se emparejan por posición horizontal. Alrededor del lagrimal queda hasta 1 mm sin cerrar, tapado por la piel.
- Lo que queda bajo la ropa no se exporta, y lo que asoma en los bordes se hunde hasta 18 mm.

## Límites conocidos

- Una falda puede atravesar el bajo de la camiseta en cuclillas profundas.
- La americana `tailored-blazer` presenta bordes irregulares en cuerpos anchos; ya ocurría en los retratos.
- Las puntas del pelo largo siguen algo pajizas.
- Un solo nivel de detalle por archivo; `--quality` elige cuál.
