# Comparación de cambios y resolución de conflictos

[Guía principal](../../agents-instructions.md) · [Flujos](../producto/flujos.md) · [Motor Git](../arquitectura/git.md)

## Qué se compara

| Vista | Base | Resultado | Acción contextual |
| --- | --- | --- | --- |
| Pendientes | Índice | Directorio de trabajo | Preparar archivo o fragmento |
| Preparados | HEAD o árbol vacío inicial | Índice | Retirar del índice |
| Sin seguimiento | Vacío | Archivo local | Revisar contenido permitido y preparar |
| Commit | Padre elegido o árbol vacío | Commit | Cambiar de padre si hay varios |
| Comparación | Revisión A | Revisión B | Invertir origen y destino |

Identificar los dos extremos encima del contenido. En un archivo parcialmente preparado mostrar accesos a las dos comparaciones. Un archivo sin seguimiento necesita una vista previa propia, pues la comparación habitual contra el índice puede omitirlo.

## Lectura del diff

- Ofrecer vista unificada y lado a lado. Sincronizar desplazamiento por bloques, alinear números de línea y permitir expandir contexto bajo demanda. Indicar cuando falta el salto de línea final.
- Usar signos + y −, fondos suaves y resaltado intralínea limitado a cambios visibles. Copiar texto sin números ni adornos. Conservar espacios y tabuladores.
- Identificar renombres, cambios de modo, enlaces simbólicos y referencias de submódulos. Evitar seguir enlaces al previsualizar. Para binarios, mostrar tipo y tamaño si se conocen. Para archivos grandes, resumir y ofrecer ampliar por tramos.
- Si se ocultan espacios o se usa otra transformación de lectura, indicar el filtro. Desactivar acciones por fragmento cuando el contenido visible no corresponda al parche aplicable.

H1 ofrece los modos unificado y lado a lado para parches de texto, numeración de líneas y archivos sin seguimiento. Los cambios combinados de un conflicto se muestran en orden lineal. La primera lectura se acota a 1 MiB o 5 000 líneas y se puede ampliar hasta cuatro bloques. La expansión de contexto y el resaltado intralínea siguen pendientes.

## Preparación parcial

1. Seleccionar el bloque en su comparación de origen y mostrar la consecuencia sobre el índice.
2. Enviar a Rust un identificador de bloque asociado a la versión revisada. Generar y verificar el parche desde los datos originales. Nunca reconstruirlo del HTML ni de líneas truncadas. H4 ofrece preparar y descartar desde unstaged y retirar desde staged para modificaciones de texto completas.
3. Si cambió la base, detener la acción y ofrecer volver a cargar. Tras aplicar, consultar ambos grupos y conservar el foco cerca de la selección anterior.
4. Si solo se admite la operación por archivo, indicarlo antes de actuar. Nunca ampliar silenciosamente una selección.

El adaptador mantiene el parche exacto y su revisión en Rust. Solo ofrece acciones si el archivo es rastreado, regular, no es renombre ni submódulo, el diff completo está disponible y sus líneas se representan sin pérdida. Las vistas grandes se leen por ventanas hasta un límite acumulado de 16 MiB; una ventana truncada no habilita acciones.

## Descartar cambios pendientes

La acción de descarte aparece en la comparación unstaged solo cuando Rust puede volver a validar un archivo rastreado y la vista previa no está truncada. La confirmación identifica la ruta y explica que el directorio de trabajo volverá al contenido del índice. Si había una versión preparada, permanece en el índice. Los cambios binarios se identifican como tales antes de confirmar; la acción sigue afectando a un único archivo.

## Editor de conflictos

Mostrar versión base cuando exista, ambas versiones identificadas por su procedencia y un resultado editable. En un rebase, nombrar el trabajo que se está reaplicando y la base de destino. Evitar «mío» y «suyo» sin contexto.

- Permitir elegir un lado completo o editar el resultado de texto. Distinguir guardar en disco de marcar como resuelto en el índice.
- Antes de sobrescribir, comprobar que el archivo no cambió externamente. Mostrar marcadores restantes como advertencia y consultar el índice para determinar si el conflicto sigue abierto.
- Para eliminación frente a modificación, ofrecer conservar o eliminar con vista previa. En binarios, elegir una versión completa. Si el conflicto no es compatible, facilitar resolución externa y actualización.
- Mostrar cuántos archivos quedan. Habilitar «Continuar» según la operación detectada y su estado. Revisar y confirmar «Abortar» por separado.
