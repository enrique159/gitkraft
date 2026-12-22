# Interfaz de escritorio

[Guía principal](../../agents-instructions.md) · [Teclado y accesibilidad](accesibilidad.md)

## Composición propuesta

Una barra superior conserva el contexto de trabajo. La columna izquierda permite cambiar de vista, el panel central presenta la colección activa y el derecho permite inspeccionar la selección. Los paneles se pueden redimensionar y contraer. La selección permanece al cambiar la distribución.

```text
┌─ GitKraft  /  tienda  ·  feature/pagos ──── Obtener   Publicar ↑2 ─┐
│ Repositorio   │ Cambios                     │ src/pago.ts          │
│  Cambios   3  │ ▾ Preparados             1  │ Índice → Disco       │
│  Historial    │   M  src/pago.ts            │ @@ calcularTotal @@  │
│               │ ▾ Pendientes             3  │  18  − return base   │
│ ▾ Ramas       │   M  src/pago.ts            │  18  + return total  │
│  main         │   M  test/pago.ts           │                      │
│  feature/...  │   ?  notas.md               │  Preparar fragmento  │
│ ▸ Etiquetas   ├─────────────────────────────┤                      │
│ ▸ Remotos     │ Mensaje del commit          │                      │
│ ▸ Stash       │ Confirmar 1 archivo         │                      │
└───────────────┴─────────────────────────────┴──────────────────────┘
```

Ejemplo del alcance completo. Mostrar únicamente funciones implementadas. «Cambios 3» cuenta rutas únicas. El mismo archivo tiene una versión preparada y otra pendiente. Al elegir Historial, la lista pasa a ser el [grafo](grafo.md) y el inspector muestra el commit, sus padres y los archivos modificados.

## Jerarquía y acabado

- Reservar el contraste más alto para la selección, el código y la acción principal del panel. Evitar que una acción remota compita con «Confirmar» mientras se revisa el índice.
- Partir de superficies neutras, divisores finos, un color de acento y una escala de espaciado de 4, 8, 12, 16 y 24 px. Definir variables por función, por ejemplo `--surface-panel`, `--text-muted`, `--focus-ring` y `--diff-added-bg`. Ajustar por tema.
- Usar tipografía del sistema para controles y monoespaciada para código, identificadores y alineación numérica. Dar más espacio al nombre de archivo que a la ruta. Permitir consultar y copiar la ruta completa.
- Acompañar iconos con etiquetas en acciones frecuentes. Expresar adiciones, eliminaciones, renombres y conflictos mediante símbolos y texto además de color.
- Usar transiciones breves solo cuando aclaren un cambio de contexto. Suspenderlas al solicitar movimiento reducido. Evitar animaciones continuas en reposo.
- En ventanas pequeñas, contraer primero la navegación y pasar el inspector a una vista con «Volver». Conservar posición de desplazamiento y foco. En ventanas amplias permitir el [diff lado a lado](diff.md).

## Estados de cada panel

| Estado | Tratamiento |
| --- | --- |
| Inicial | Una acción principal para abrir un repositorio y recientes si están habilitados |
| Cargando | Reservar espacio y mostrar progreso local si hay demora. Evitar bloquear toda la ventana |
| Sin resultados | Distinguir un filtro sin coincidencias de un repositorio sin datos |
| Actualizando | Conservar el contenido anterior marcado como tal y proteger acciones dependientes |
| Error | Explicar qué falló, qué se conserva y cómo reintentar o cambiar de destino |
| Operación larga | Indicar repositorio, fase y progreso real. Ofrecer cancelación solo cuando sea segura |
| Éxito | Actualizar la vista de origen. Evitar diálogos de confirmación de éxito rutinarios |

## Redacción de acciones delicadas

Especificar el verbo, objeto y alcance. Ejemplo de título para un archivo con cambios parciales — «¿Descartar los cambios sin preparar de pago.ts?». El cuerpo aclara que se reemplazará la versión en disco por la del índice y que lo preparado se conserva. Usar «Cancelar» y «Descartar cambios sin preparar». Dar foco inicial a la opción segura.
