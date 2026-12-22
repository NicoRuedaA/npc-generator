# Plan: cuerpo completo unido a la cabeza

**Dónde:** rama `worktree-body-generator`. Hechos los pasos 0, 1 y 2, con la unión revisada y aprobada el 23-12-2026.

## Índice
1. Base elegida
2. Qué se aprovecha de los dos zip
3. Reglas
4. Pasos
5. Cómo sabremos que funciona
6. Riesgos
7. Decisiones tomadas
8. Fuentes

## 1. Base elegida
El cuerpo sale de **GNM Body 4.0 (preview)**, de Google, con licencia Apache-2.0. Es de la misma familia que la cabeza actual (GNM Head 3.0). Medido sobre `gnm_body.npz` y `gnm-official-head-render.glb`:

| Comprobación | Resultado |
|---|---|
| Vértices de la cabeza en ambos modelos | 17.821 y 17.821 |
| Triángulos de piel de la cabeza que coinciden | 24.820 de 24.820 |
| Escala entre ambos | 1,0000 |
| Diferencia de la cara media (y ≥ 0,24 m) | 0,000 mm |
| Diferencia en cuello y hombros (y < 0,24 m) | hasta 38,5 mm; se reparte en una franja de transición |
| Cuerpo completo | 37.105 vértices, 1,708 m, 64 huesos, dedos incluidos |
| Formas | 61 de esqueleto, 100 de cuerpo, 100 de cara y otras de manos, ojos y dientes |

El orden de los vértices es distinto: hace falta una tabla de equivalencias, ya obtenida en la prueba. Los coeficientes de identidad de la cabeza no sirven para el cuerpo (lo advierte Google), así que la cabeza sigue saliendo de nuestro generador y solo se ajusta el cuello.

## 2. Qué se aprovecha de los dos zip
Son 93 archivos (3,4 GB descomprimidos).

| Material | Uso | Motivo |
|---|---|---|
| 10 cuerpos adultos (`base_hombre_*`, `base_mujer_*`) | Referencia de complexión | Cada uno tiene una malla distinta y no se pueden mezclar entre sí. Sirven para saber qué valores de GNM dan delgado, estándar, gordo, musculoso y mayor |
| Animaciones (hasta 46 por cuerpo adulto) | Paso 7 | Todos comparten el mismo esqueleto de 24 huesos; hay que pasarlas al de 64 |
| 6 uniformes | Solo referencia visual | En la prueba salen con manchas negras; `uniforme_camarero` tiene invertido el 67,8 % de la superficie |
| Chándal, gorra, riñonera, zapatillas | No | El chándal lleva un escudo tipo PSG, y los originales se llaman PSG, Gucci y Jordan: son marcas de terceros |
| 8 peinados | No | El generador ya tiene 16, hechos pelo a pelo |
| Niños y adolescente | No | El generador empieza en 16 años |
| Personaje animal, ciudad, vehículos, mobiliario y vídeos | No | No tienen relación con el cuerpo |

## 3. Reglas
- Los retratos y los códigos SF1 a SF4 siguen idénticos. El cuerpo es una vista nueva, no un cambio del busto actual.
- Los códigos antiguos reciben un cuerpo deducido de su semilla. Elegirlo a mano se guarda en un código nuevo (SF5).
- El cuerpo sale siempre vestido.
- El código va en una pieza nueva, `body-core`, que usa `face-core`: quien solo quiera retratos no carga los datos del cuerpo.
- No se sube nada a GitHub sin que se pida.

## 4. Pasos, en este orden
0. **Imágenes de "antes"** con `reference/realism-codes.txt`, para comprobar que los retratos no cambian.
1. **Datos.** (Hecho) `tools/build_body.py` extrae de GNM Body la malla y la tabla de equivalencias, y comprueba el SHA-256 del original. Las formas se añaden en el paso 3 y los huesos en el 7, cuando se usen.
2. **Unión.** (Hecho) Cabeza actual sobre el cuerpo medio, con el cuello ajustado a cada cara y ropa provisional.
3. **Complexión.** Altura, peso, músculo, hombros, cintura y piernas, según sexo y edad, calibrados con los cuerpos de los zip.
4. **Ropa.** Generada sobre el cuerpo. Primero la deportiva (camiseta, pantalón, medias y botas), con los dos colores que ya guarda cada jugador; después la de calle.
5. **Piel.** Brazos, manos y piernas con el mismo tono que la cara, sin salto en el cuello.
6. **Programa.** Cámara de cuerpo entero (la actual está fija en la cara), controles en el editor, generación por lotes y `bevy_face`.
7. **Posturas.** De pie, relajado, y otras posturas fijas tomadas de las animaciones de los zip.
8. **Cierre.** Pruebas completas, README, licencias y créditos.

## 5. Cómo sabremos que funciona
- Las pruebas actuales de identidad, geometría e imagen pasan sin tocar sus referencias.
- Unión del cuello: ningún borde abierto y ninguna línea visible de frente, de perfil y de espaldas.
- Ningún cuerpo atraviesa la ropa en los extremos de cada control.
- Imágenes de cada paso y tiempo por imagen, comparado con el del retrato.

## 6. Riesgos
- **GNM Body es una versión preliminar**, publicada el 21-12-2026. Se fija la versión 4.0 por su SHA-256.
- **Sus formas no tienen nombre** (`body_000`...): asociarlas a peso o músculo depende de la calibración del paso 3.
- **Ropa y piel del cuerpo** son lo más incierto: no hay en los zip material utilizable directamente.
- **Tamaño:** entre 40 y 100 formas de cuerpo suman de 2,3 a 5,8 MB (19.284 vértices × 3 × 1 byte por forma), más huesos y pesos.

## 7. Decisiones tomadas (22-12-2026)
1. GNM Body es la base.
2. Los modelos de Meshy se hicieron con plan de pago: no obligan a citar a Meshy.
3. Ropa deportiva y también de calle.
4. Por ahora solo imágenes; el personaje animado para Bevy queda para más adelante. El paso 7 se limita a posturas fijas.

## 8. Fuentes
- GNM Body: <https://huggingface.co/google/gnm-v4> y <https://github.com/google/GNM>. SHA-256 de `gnm_body.npz`: `262c7a3ff1a3b28926b3b251324a58c465eace7a8d1950c9da28f41db3556353`
- Licencia de Meshy: <https://help.meshy.ai/en/articles/9992001-can-i-use-my-generated-assets-for-commercial-projects>
- Zip, en `scans-raw/open-city/`: `open city-20261222T221832Z-1-001.zip` y `-002.zip`
