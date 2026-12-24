# Integración con Git

[Guía principal](../../agents-instructions.md) · [Elección del motor](../decisiones/0001-motor-git.md) · [Seguridad](seguridad.md)

El [adaptador de H1](../../../src-tauri/src/repository/mod.rs) implementa las consultas locales con el ejecutable de Git. Las reglas de conservación de datos se aplican con cualquier motor.

## Descubrimiento y consultas

Tras la comprobación de confianza, localizar la raíz, el directorio Git y el directorio común mediante [git rev-parse](https://git-scm.com/docs/git-rev-parse). No deducir la estructura buscando una carpeta `.git`. Puede ser un archivo que apunta a otra ubicación. Distinguir rama sin primer commit, HEAD separado y repositorio bare.

| Necesidad | Punto de partida en repositorios de confianza |
| --- | --- |
| Estado | `git --no-optional-locks status --porcelain=v2 --branch -z` |
| Diferencias pendientes | `git diff --no-ext-diff --no-textconv` |
| Diferencias preparadas | `git diff --cached --no-ext-diff --no-textconv` |
| Ramas y etiquetas | `git for-each-ref` con campos explícitos |
| Historial | Recorrido topológico por lotes con identificadores y padres completos, desde referencias resueltas |

Estos ejemplos muestran la semántica de cada consulta. El adaptador debe añadir las restricciones de ejecución, límites y selección de rutas de cada caso. Ver las referencias de [estado](https://git-scm.com/docs/git-status), [diff](https://git-scm.com/docs/git-diff), [referencias](https://git-scm.com/docs/git-for-each-ref) e [historial](https://git-scm.com/docs/git-log).

La inspección preliminar localiza los punteros a los metadatos para presentar el alcance. Git verifica las ubicaciones después de la confirmación. Las consultas posteriores fijan el directorio de trabajo y vuelven a verificar los punteros. El estado inspecciona el commit del submódulo sin recorrer sus cambios internos. Las páginas fijan los puntos de partida a objetos resueltos y validan el cursor contra las referencias actuales. Git vuelve a recorrer los commits previos al usar el desplazamiento de una página nueva.

## Interpretación del estado

- Leer bytes delimitados por NUL. En porcelain v2, distinguir cabeceras, entradas ordinarias (`1`), renombres o copias (`2`, con una ruta original adicional), conflictos (`u`), archivos sin seguimiento (`?`) e ignorados (`!` si se solicitaron). Respetar espacios y saltos de línea en los nombres.
- Para entradas ordinarias, el primer carácter de `XY` describe el índice frente a HEAD y el segundo el directorio de trabajo frente al índice. Un punto indica ausencia de cambio en ese lado. `MM` pertenece a los dos grupos.
- Diferenciar estado de submódulo, tipo de archivo, permisos y contenido. No recorrer submódulos automáticamente. Si se agrupan directorios sin seguimiento, etiquetar el recuento como entradas o enumerar sus rutas antes de dar un total de archivos.
- Conservar la representación nativa de la ruta en Rust. Si no es representable como texto sin pérdida, usar un identificador opaco y una etiqueta visual inequívoca. Rechazar acciones que el adaptador no pueda dirigir con exactitud.
- No interpretar mensajes humanos traducidos como protocolo estable. Conservar códigos de salida según cada comando y consultar el estado si el resultado es ambiguo.

## Reglas de escritura

| Operación | Qué puede cambiar | Verificación |
| --- | --- | --- |
| Preparar | Entradas elegidas del índice | El contenido en disco permanece intacto |
| Retirar | Índice frente a HEAD, o retirar del índice inicial sin borrar en disco | Los cambios quedan disponibles en pendientes |
| Confirmar | Historial local a partir del índice revisado | Comprobar el commit y los cambios pendientes. No añadir rutas ni usar preparación automática |
| Descartar pendientes | Rutas concretas del directorio de trabajo frente al índice | Mostrar lo que se perderá y preservar lo preparado |
| Cambiar de rama | HEAD, índice y archivos afectados | Respetar bloqueos, cambios locales y ocupación en otros worktrees |
| Integrar | Referencias, índice, archivos y posible estado de operación | Detectar conflictos y mostrar los pasos disponibles |
| Publicar | Referencia remota seleccionada y seguimiento solicitado | Comprobar el resultado remoto antes de declarar éxito |

El descarte puntual de cambios unstaged restaura un archivo rastreado desde el índice (`git restore --worktree -- <ruta>`). No modifica la versión preparada. Antes de ejecutarlo, comprobar estado, HEAD, índice y revisión de contenido; rechazar vistas obsoletas. No ampliar el descarte a otros archivos ni admitir rutas sin seguimiento, renombres o conflictos en este recorrido.

Durante merge, rebase, cherry-pick o revert, consultar la operación en curso y sus acciones válidas. No manipular a mano archivos internos, bloqueos ni secuencias de Git. Si hay un bloqueo, mantener el diagnóstico y permitir actualizar.

H4 desactiva auto-stash y vuelve a validar referencias, archivos y contenido para sus acciones tipadas. Merge y rebase exigen cambios rastreados guardados, inspeccionan ambos lados y rechazan colisiones de archivos locales. Los stashes se inspeccionan con sus árboles staged, unstaged y sin seguimiento; incluir los últimos requiere una opción explícita. Al aplicar se conserva el stash original y se restaura el índice con `--index` por defecto. Cherry-pick, revert y amend reciben la identidad configurada para GitKraft. Amend puede ignorar el índice (`--only`) al cambiar únicamente el mensaje.

H5 fija la ruta y el commit al consultar historial de archivo o blame. El historial usa `git log --follow` en páginas de 100; blame limita la respuesta a 2 000 líneas y 4 MiB. Un archivo añadido al índice no tiene autoría en HEAD y no habilita estas consultas.

El reflog se consulta por páginas acotadas y cada cursor se invalida cuando cambian HEAD o las ramas locales. Recuperar una entrada crea una rama nueva en el commit revisado; no mueve HEAD ni borra la entrada del reflog. Reset recibe un destino completo, rechaza operaciones interrumpidas, comprueba colisiones con archivos locales e informa del alcance por modo: soft conserva índice y archivos, mixed mueve el índice y conserva los archivos, y hard ajusta ambos al destino. Hard queda bloqueado si el estado local contiene cambios.

Los worktrees se enumeran desde Git y se vuelven a validar antes de abrir o retirar. Crear uno requiere un directorio padre elegido en el selector nativo, un nombre de rama libre y una confirmación con la ruta y el commit inicial. Retirar solo se ofrece para una copia enlazada y limpia; archivos sin seguimiento o ignorados impiden la operación. Git conserva commits y referencias compartidas al quitar la copia.

Para operaciones destructivas, aplicar la [política de confirmación](seguridad.md). Diferenciar archivos sin seguimiento de cambios rastreados. El descarte de un archivo rastreado nunca debe limpiar directorios completos. En un reset indicar por separado el efecto sobre referencia, índice y archivos. En una reescritura remota, si llega a admitirse, exigir la referencia y el valor remoto esperado revisado por el usuario. Ver [git push](https://git-scm.com/docs/git-push).

## Colaboración de H3

Las mutaciones de GitKraft en repositorios con metadatos comunes comparten una cola de escritura. El inventario versionado vincula la confirmación a HEAD, referencias, seguimiento y URLs efectivas. El envío normal fija un único identificador de origen y la referencia de destino. La obtención actualiza las referencias de seguimiento del remoto elegido. El avance directo usa el identificador revisado de la rama de seguimiento y deja que Git proteja el índice y los archivos.

Las operaciones remotas usan un perfil de proceso con límite de cinco minutos, salida acotada y avisos de transferencia y actualización en la interfaz. El perfil admite HTTPS, SSH y rutas absolutas seleccionadas, deshabilita las peticiones interactivas y mantiene la validación de la identidad del servidor. La fecha de la última obtención se conserva durante la sesión.

## Finalización y cancelación

Separar lecturas cancelables de escrituras con efectos parciales. Consumir salida y errores sin bloquear el subproceso, imponer límites y recoger su estado al terminar. Cerrar el panel de progreso no equivale a cancelar. Tras un fallo, interrupción o cancelación, comprobar de nuevo referencias, índice y operación activa antes de ofrecer continuar. No ejecutar una restauración automática para simular atomicidad.
