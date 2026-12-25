# Flujos y casos límite

[Guía principal](../../agents-instructions.md) · [Interfaz](../diseno/interfaz.md) · [Seguridad](../arquitectura/seguridad.md)

## Abrir y actualizar

1. Elegir una carpeta. Verificar acceso y confianza antes de ejecutar Git sobre ella. Si el repositorio contenedor está por encima de la carpeta elegida, mostrar la raíz real y pedir que se valide el alcance.
2. Mostrar en cuanto estén disponibles el nombre, la rama y la operación en curso. Cargar estado e historial por separado. Una consulta fallida no debe ocultar la otra.
3. Al recuperar el foco, agrupar los cambios detectados y actualizar lo afectado. Ofrecer «Actualizar» en cualquier estado recuperable.
4. Al cambiar de repositorio, separar selecciones y borradores por directorio de trabajo. Si hay una escritura activa, mantener su progreso asociado al repositorio original.

| Situación               | Respuesta visible                                                             |
| ----------------------- | ----------------------------------------------------------------------------- |
| Carpeta sin Git         | Permitir elegir otra o iniciar el flujo explícito de inicialización           |
| Repositorio sin commits | Identificar la rama inicial y explicar cómo crear el primer commit            |
| Directorio limpio       | Mostrar «Sin cambios locales» y ofrecer el historial                          |
| HEAD separado           | Mostrar el identificador y ofrecer crear una rama para conservar el trabajo   |
| Estado sin actualizar   | Marcar la última lectura y desactivar acciones que dependan de datos vencidos |
| Operación interrumpida  | Identificar el tipo y ofrecer solo acciones compatibles con el estado real    |

## Inicializar y volver a abrir

- La acción de inicializar pide una rama inicial y una carpeta mediante el selector del sistema. Antes de escribir, muestra la ubicación y confirma que solo añadirá metadatos `.git`; conserva los archivos que ya existen.
- Rechazar una carpeta que ya pertenezca a otro repositorio o que esté dentro de uno. Git valida el nombre de rama antes de crear metadatos.
- Los recientes están activados al inicio. Recordar hasta diez raíces y las aprobaciones de confianza vinculadas a sus metadatos en los datos privados de la aplicación. Al abrir uno, comprobar que la raíz, el directorio Git y los metadatos compartidos siguen siendo los mismos; pedir confianza solo si el alcance no se había aprobado o cambió. Quitar una entrada, borrar la lista o desactivar el recuerdo desde Configuración elimina también las aprobaciones asociadas.
- Permitir quitar una entrada o borrar la lista. Una ruta desaparecida o con alcance cambiado se puede quitar desde la bienvenida.

## Preparar y confirmar

Supongamos que `notas.md` contiene «A» en el último commit, «B» en el índice y «C» en disco. La vista de preparados muestra A → B. La de pendientes muestra B → C. El archivo aparece en ambos grupos y el contador global de rutas únicas cuenta una.

1. Revisar por separado los dos cambios. «Preparar archivo» añade todo el cambio pendiente al índice. «Retirar de preparados» modifica el índice y conserva el archivo en disco.
2. Al confirmar lo ya preparado, mostrar el número de archivos del índice y la rama de destino. Para este ejemplo, el commit debe guardar B y dejar C en disco como cambio pendiente.
3. Si falta identidad, pedir que se configure nombre y correo en Configuración. La identidad de GitKraft se aplica a los commits de todos los repositorios sin modificar `.git/config` ni la configuración global de Git. Si el índice está vacío o hay conflictos sin resolver, explicar el bloqueo. Reservar los commits vacíos intencionales para una opción avanzada.
4. Enviar el mensaje por stdin y conservarlo si falla la firma o un hook. Leer de nuevo el estado porque el proceso pudo modificar archivos. Tras el éxito, mostrar el identificador resultante y actualizar historial e índice.

Las acciones de preparar y retirar verifican la versión del estado, HEAD y el índice. Preparar una ruta también verifica la revisión del contenido que se mostró. Ante un cambio externo, rechazar antes de escribir y actualizar. Si la misma ruta tiene cambios preparados y pendientes, mostrar ambos diffs y pedir una confirmación específica antes de sustituir la versión del índice.

Cada listado permite preparar o retirar los archivos disponibles en lotes de hasta cien. La acción de grupo deja fuera submódulos y archivos con cambios en ambos lados del índice, que requieren revisión individual. Si falla un lote, los anteriores pueden haberse aplicado y se actualiza el estado.

**Protección de versiones intermedias.** En este ejemplo, tanto preparar todo C como retirar B pueden hacer que B deje de estar accesible desde el índice. Si hay cambios en ambos lados, mostrar la versión que se sustituirá y permitir revisar los dos diffs antes de confirmar la sustitución. Conservar el archivo en disco por sí solo no garantiza que se conserve esa versión intermedia.

## Descartar un cambio pendiente

Desde la vista del diff unstaged, revisar la comparación entre el índice y el directorio de trabajo antes de abrir la confirmación. Mostrar la ruta y explicar que se sustituirá el contenido en disco por la versión del índice; cualquier cambio preparado se conserva. Confirmar el descarte para ese único archivo y actualizar el estado al terminar.

La primera versión solo permite archivos rastreados con diff de texto completo o binario. No ofrece descarte para archivos sin seguimiento, renombres, submódulos, conflictos ni durante otra operación de Git. Rust comprueba la sesión, la versión del estado, HEAD, índice, identidad del archivo y revisión del contenido. Si algo cambió desde la vista previa, rechaza la escritura y vuelve a consultar el repositorio.

## Cambiar de rama

El selector junto al nombre del repositorio permite elegir una rama local desde cualquier vista. Con cambios locales, pide confirmar la rama de destino. Tras la operación, actualiza el estado y el historial. Si Git rechaza el cambio, muestra el diagnóstico y permite revisar de nuevo la lista.

Mostrar rama actual, destino y cambios locales. Dejar que Git determine si el cambio es viable. Si hay archivos que serían sobrescritos, mantener la rama y ofrecer revisar, guardar temporalmente o confirmar. No ejecutar un stash automático. Si otra copia de trabajo tiene ocupada la rama, indicar dónde se usa y permitir abrirla.

## Ramas, etiquetas y remotos

En Colaboración, elegir la rama local antes de cambiarla, renombrarla, borrarla o editar su seguimiento. GitKraft confirma la rama y sus efectos antes de cambiar o borrar. Las etiquetas se crean sobre un commit elegido. Un mensaje convierte la etiqueta en anotada. Se puede publicar una sola etiqueta a la vez en un remoto elegido.

Para clonar, elegir una URL HTTPS o SSH o seleccionar un remoto local. Confirmar el origen efectivo y una carpeta vacía fuera de otro repositorio. Para HTTPS y SSH la aplicación usa las credenciales de Git y el agente SSH del equipo. Si falta acceso, muestra un diagnóstico y permite corregir la configuración antes de reintentar.

## Sincronizar

- **Obtener (fetch).** Identificar el remoto y actualizar referencias de seguimiento. Mostrar la fecha de la última consulta. La divergencia se calcula frente a los datos locales conocidos.
- **Integrar.** Mostrar origen, destino y estrategia. Si el destino puede avanzar directamente, ofrecer ese recorrido. En divergencia, deshabilitar el avance directo y permitir consultar los commits y diferencias de ambos lados. H4 añade revisión explícita de merge o rebase antes de integrar.
- **Publicar (push).** Mostrar remoto, referencia de destino y commits salientes. Si falta seguimiento, pedir un destino. Si se rechaza el envío, ofrecer obtener y comparar. Nunca reintentar automáticamente con fuerza.
- **Sin conexión.** Mantener la inspección local disponible. Si falta un objeto en un clon parcial, explicar que hace falta descargarlo antes de continuar.

## Resolver o abandonar una operación

Detectar el estado en Git al abrir y después de cada paso. Mostrar archivos pendientes, resultado de cada resolución y acción de continuación. Confirmar el alcance de abortar, especialmente si había cambios locales antes de empezar. Si Git no puede restaurar el estado, explicar qué queda y conservar el acceso al diff. Ver [resolución visual](../diseno/diff.md).

### Integración y recuperación de H4

- Antes de merge, rebase, cherry-pick o revert, exigir un árbol limpio para los archivos rastreados. Proponer guardar los cambios en un commit o stash. Los archivos sin seguimiento permanecen fuera de la integración; si una ruta de destino los sobrescribe, detenerse y mostrar la colisión.
- Revisar ramas, commits, archivos y cambios antes de escribir. Revalidar referencias, estado, rutas y contenido al confirmar. Desactivar el auto-stash de Git y mantener los datos existentes si Git rechaza la operación.
- Al guardar un stash, mostrar staged, unstaged y archivos sin seguimiento excluidos. La casilla para incluir estos últimos está desactivada por defecto. Inspeccionar el stash por sus tres partes. Al aplicar, usar `--index` por defecto para recuperar la separación staged/unstaged y conservar el stash original. Eliminarlo requiere revisión aparte.
- Para resolver texto, comparar base, rama actual y rama integrada, editar y guardar el resultado en disco, y marcarlo en el índice en una acción distinta. En conflictos binarios se elige un lado entero. Para una eliminación se confirma explícitamente eliminar y marcar resuelto.
- Al reanudar o abortar una operación, volver a leer el estado real. La vista previa de aborto identifica la rama, el commit original y el efecto visible antes de confirmar.
- Amend permite cambiar el mensaje, añadir staged o ambas acciones. Si solo cambia el mensaje, conserva los cambios staged actuales en el índice. Cherry-pick y revert muestran los cambios del commit antes de crear otro commit.

## Recuperar trabajo

Para revertir un commit compartido, explicar que se añadirá otro commit inverso. Para recuperar una referencia perdida, inspeccionar el reflog disponible y proponer una rama nueva en el commit elegido. El reflog puede caducar y no garantiza recuperar cambios sin confirmar. Comunicar los límites antes de descartar datos.

H5 muestra el commit, la referencia y el mensaje de cada entrada recuperable del reflog. La acción de rescate solo crea una rama nueva y mantiene HEAD, índice y archivos en su estado vigente. Reset presenta el modo y el commit antes de confirmar; soft mueve HEAD y conserva índice/archivos, mixed también mueve el índice, y hard ajusta ambos al destino si el árbol está limpio. Los archivos sin seguimiento quedan listados como conservados en soft y mixed.

Para crear un worktree, pedir una carpeta padre, el nombre de la subcarpeta y una rama nueva. Confirmar ruta y commit inicial en un diálogo nativo. Abrir otra copia cambia la sesión activa y vuelve a recordar su ubicación. Retirar requiere que no sea la copia activa, que no esté bloqueada y que no contenga archivos rastreados, sin seguimiento ni ignorados; sus commits y referencias compartidas permanecen en el repositorio común.

En Configuración se capturan los atajos para abrir, buscar y confirmar. Mod representa Cmd en macOS y Ctrl en las demás plataformas. Las combinaciones deben ser distintas y se guardan localmente.
