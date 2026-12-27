# Interfaz de escritorio

[Guía principal](../../agents-instructions.md) · [Teclado y accesibilidad](accesibilidad.md)

## Composición propuesta

Una barra superior conserva el contexto de trabajo. La columna izquierda permite cambiar de vista, el panel central presenta la colección activa y el derecho permite inspeccionar la selección. Los paneles se pueden redimensionar y contraer. La selección permanece al cambiar la distribución.

```text
┌─ GitKraft  /  tienda  ·  feature/pagos ──── Obtener   Publicar ↑2 ─┐
│ Repositorio   │ Cambios                     │ src/pago.ts          │
│  Cambios   3  │ ▾ Staged                 1  │ Index → Working tree │
│  Historial    │   M  src/pago.ts            │ @@ calcularTotal @@  │
│               │ ▾ Unstaged               3  │  18  − return base   │
│ ▾ Ramas       │   M  src/pago.ts            │  18  + return total  │
│  main         │   M  test/pago.ts           │                      │
│  feature/...  │   ?  notas.md               │  Preparar fragmento  │
│ ▸ Etiquetas   ├─────────────────────────────┤                      │
│ ▸ Remotos     │ Mensaje del commit          │                      │
│ ▸ Stash       │ Confirmar 1 archivo         │                      │
└───────────────┴─────────────────────────────┴──────────────────────┘
```

Ejemplo del alcance completo. Mostrar únicamente funciones implementadas. «Cambios 3» cuenta rutas únicas. El mismo archivo tiene una versión preparada y otra pendiente. Al elegir Historial, la lista pasa a ser el [grafo](grafo.md) y el inspector muestra el commit, sus padres y los archivos modificados.

En escritorio, el botón de la navegación lateral la contrae a una columna de iconos con nombres accesibles y tooltips. En Cambios, el divisor vertical entre la lista y las diferencias permite ajustar ambos anchos con el ratón o el teclado. Los ajustes se conservan al cambiar de vista dentro del repositorio abierto.

En la vista Cambios, Conflicts, Staged, Unstaged y Untracked comparten un único desplazamiento en el área de archivos. Las secciones mantienen su altura natural y sus listas no tienen scroll propio. El compositor del commit permanece anclado al borde inferior de la columna; mantenerlo compacto para reservar más espacio visible a los archivos.

El compositor ocupa el ancho de la columna hasta sus bordes. Su control lo contrae en una barra horizontal y vuelve a expandirlo sin perder el mensaje. La hora de actualización se muestra con bajo énfasis, alineada a la derecha junto al control de contraer. El campo indica su propósito dentro del propio cuadro.

En escritorio, la barra del repositorio muestra la rama actual junto al nombre del repositorio. El botón abre un selector con las ramas locales, un filtro por nombre y un resumen del último commit de cada rama. La rama actual aparece primero y el resto se ordena por fecha del commit. Las flechas recorren el listado, Intro selecciona y Esc devuelve el foco al botón.

## Vista de colaboración

Colaboración se abre desde la navegación del repositorio junto a Cambios e Historial. Ocupa el espacio de la colección y del inspector, con la navegación y la barra del repositorio visibles. La comparación y la revisión de operaciones se abren sobre la vista.

El título y las pestañas permanecen visibles al desplazar el contenido. Cada pestaña combina icono y texto. Una línea bajo la pestaña activa distingue la selección del contorno de foco. Las flechas izquierda y derecha cambian de pestaña, Inicio y Fin llevan a los extremos y Tab permite continuar al formulario. Cambiar de pestaña conserva los borradores sin volver a consultar Git.

En **Ramas**, separar la selección local, la creación o el cambio de nombre y el seguimiento remoto. En **Etiquetas**, agrupar la etiqueta seleccionada con su remoto de publicación y separar la creación de una etiqueta nueva. En **Remotos y sincronización**, distinguir configuración, sincronización y publicación. Usar columnas cuando haya espacio para los grupos de campos. En ventanas estrechas, apilar los campos y abreviar la última pestaña a «Remotos».

Consultar Git al entrar en Colaboración. Si falla la consulta, mostrar el error y «Reintentar» y retirar las acciones que dependen de esa información.

## Jerarquía y acabado

- Reservar el contraste más alto para la selección, el código y la acción principal del panel. Evitar que una acción remota compita con «Confirmar» mientras se revisa el índice.
- Partir de superficies neutras, divisores finos, un color de acento y una escala de espaciado de 4, 8, 12, 16 y 24 px. Definir variables por función, por ejemplo `--surface-panel`, `--text-muted`, `--focus-ring` y `--diff-added-bg`. Ajustar por tema.
- Usar tipografía del sistema para controles y monoespaciada para código, identificadores y alineación numérica. Dar más espacio al nombre de archivo que a la ruta. Permitir consultar y copiar la ruta completa.
- Usar la terminología de Git en inglés, como «Staged», «Unstaged», «Untracked», «stage», «unstage», «index» y «working tree». Mantener las explicaciones en español. Los botones de icono tienen nombre accesible y muestran su acción al pasar el puntero o recibir foco. Las teclas de atajo mantienen contraste legible en ambos temas. Expresar estados mediante símbolos y texto además de color.
- Usar transiciones breves solo cuando aclaren un cambio de contexto. Suspenderlas al solicitar movimiento reducido. Evitar animaciones continuas en reposo.
- En ventanas pequeñas, contraer primero la navegación y pasar el inspector a una vista con «Volver». Conservar posición de desplazamiento y foco. En ventanas amplias permitir el [diff lado a lado](diff.md).

## Estados de cada panel

La vista inicial centra la bienvenida y sus acciones en la columna izquierda. Cuando hay repositorios recientes, los muestra en una columna derecha con filas compactas: nombre y ubicación abreviada. En ventanas estrechas, las columnas se apilan. Cada fila abre el repositorio y conserva la acción para quitarlo de recientes; la cabecera permite borrar la lista completa.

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
