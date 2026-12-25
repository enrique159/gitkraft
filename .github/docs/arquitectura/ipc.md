# Contratos entre Vue y Rust

[Guía principal](../../agents-instructions.md) · [Arquitectura](estructura.md) · [Seguridad](seguridad.md)

En H1, la [capacidad main](../../../src-tauri/capabilities/main.json) autoriza únicamente diagnóstico y consultas de una sesión local. El [cliente TypeScript](../../../src/shared/ipc/repository.ts) valida los resultados. Rust recibe la ruta del selector nativo y solicita confirmación en un diálogo nativo. La WebView recibe etiquetas para presentación y el identificador de sesión.

Cada comando Tauri debe estar declarado en la generación de permisos de `src-tauri/build.rs` y autorizado en `src-tauri/capabilities/main.json`. Al añadir comandos, actualizar ambos archivos para que la capacidad compilada permita solo las órdenes previstas.

## Contrato vigente

| Comando                                                  | Entrada                                                                | Éxito                                                                                                                    |
| -------------------------------------------------------- | ---------------------------------------------------------------------- | ------------------------------------------------------------------------------------------------------------------------ |
| `check_git`                                              | Sin argumentos                                                         | `version` de Git                                                                                                         |
| `open_repository`                                        | Sin argumentos                                                         | `null` al cancelar o `id`, `name` y `root` para la sesión nueva; solicita confianza solo si el alcance aún no está aprobado |
| `initialize_repository`                                  | `branchName`                                                           | `null` al cancelar o una sesión nueva después de elegir y confirmar la carpeta                                           |
| `get_app_settings`                                       | Sin argumentos                                                         | Identidad global de GitKraft, preferencia de recientes y hasta diez ubicaciones recordadas                               |
| `set_remember_repositories`                              | `remember`, `repoId` opcional                                          | Preferencia y lista resultantes; al desactivar se borra la lista                                                         |
| `set_global_identity`                                    | Nombre y correo                                                        | Identidad global de GitKraft y ajustes actualizados                                                                      |
| `set_shortcut` | Acción (`openRepository`, `searchHistory` o `createCommit`) y combinación canónica | Ajustes actualizados. Rust limita las teclas aceptadas y rechaza combinaciones duplicadas |
| `open_recent_repository`                                 | `id` de la lista vigente                                               | `null` al cancelar la confianza o sesión nueva tras revalidar el alcance; no repite una aprobación vigente               |
| `remove_recent_repository` / `clear_recent_repositories` | `id` o sin argumentos                                                  | Estado actualizado de la lista y sus aprobaciones de confianza                                                           |
| `close_repository`                                       | `repoId`                                                               | Libera la sesión si coincide con la activa                                                                               |
| `get_status`                                             | `repoId`                                                               | `version`, `indexVersion`, `head`, `branch`, `operation` y `files` con estado por lado                                   |
| `list_commits`                                           | `repoId`, `cursor`, `knownVersion` y `anchor` opcionales                                     | `version`, `rows` y `cursor` opcional. Una actualización con la misma versión devuelve `rows` vacío y conserva el cursor |
| `get_commit`                                             | `repoId`, `id` y `parent` opcional                                     | Detalle, padres, base elegida, `version` y archivos                                                                      |
| `get_diff`                                               | `request` con `repoId`, `side`, `version`, `fileId`, `blocks` y `offset` opcional | `kind`, texto, límites, revisión, siguiente offset y fragmentos exactos disponibles |
| `stage_files` / `unstage_files`                          | `repoId`, `expectedVersion`, IDs y revisión de los archivos pendientes | Estado local actualizado                                                                                                 |
| `discard_worktree_change`                                 | `repoId`, `expectedVersion`, `fileId`, revisión del diff unstaged      | Estado local actualizado tras restaurar un archivo desde el índice                                                       |
| `apply_hunk` | `repoId`, `hunkId`, `action` (`stage`, `unstage` o `discard`) | Estado actualizado después de revalidar y aplicar el parche original |
| `list_stashes` / `get_stash` | `repoId`; para detalle, versión de lista y posición | Hasta 100 stashes y sus diffs staged, unstaged y sin seguimiento |
| `review_operation` / `execute_operation` | Estado esperado, acción tipada y token de revisión | Vista previa acotada y estado actualizado tras confirmar |
| `get_conflict` | `repoId`, versión, ID de archivo | Base, ambos lados, resultado del directorio de trabajo y revisión |
| `save_resolution` / `choose_conflict_side` / `mark_resolved` | Versión y revisión esperadas, archivo y operación tipada | Guardado en disco, elección de un lado o actualización del índice |
| `create_commit`                                          | `repoId`, `expectedHead`, `expectedIndexVersion`, `message`            | ID completo del commit y estado local actualizado                                                                        |
| `clone_repository` | `source` opcional y canal `progress` | Sesión nueva o `null` al cancelar un selector o la confirmación |
| `collaboration_state` | `repoId` y `includeBranchTips` opcional | Versión y vista de HEAD, referencias, seguimiento, remotos y divergencia conocida. El selector rápido solicita además autor, fecha y asunto del commit de cada rama local |
| `update_collaboration` | `repoId`, `expectedVersion`, `action` tipada y canal `progress` | Inventario actualizado tras una operación de ramas, etiquetas, remotos o sincronización |
| `preview_exchange` | `request` con sesión, inventario esperado, remoto, referencias y `forPush` | Hasta veinte commits por lado según las referencias locales conocidas |
| `search_history` | `repoId`, `term`, `cursor` opcional | Página de coincidencias y cursor independiente del grafo. Puede devolver una página vacía con cursor |
| `compare_revisions` | `repoId`, `base` y `target` con identificadores completos | Revisión base, destino, versión y archivos de la comparación |
| `list_file_history` | `repoId`, contexto de archivo versionado (`status` o `commit`) y `cursor` opcional | Página de 100 commits que tocaron la ruta; `--follow` conserva el recorrido de renombres |
| `blame_file` | `repoId` y contexto de archivo versionado | Hasta 2 000 líneas con commit, autor y fecha; el resultado indica si llegó al límite |
| `list_reflog` | `repoId` y `cursor` opcional | Página de 100 entradas locales, vinculada a la instantánea de referencias |
| `list_worktrees` | `repoId` | Lista versionada de worktrees enlazados, con rama, estado limpio y disponibilidad |
| `create_worktree` | `repoId`, versión, nombre de carpeta y rama nueva | Lista actualizada o `null` al cancelar; Rust solicita ubicación y confirmación nativas |
| `open_worktree` | `repoId`, versión e ID de la entrada | Nueva sesión después de verificar que comparte los metadatos del repositorio |
| `remove_worktree` | `repoId`, versión e ID de la entrada | Lista actualizada después de volver a comprobar alcance, versión y limpieza |

`side` admite `index`, `worktree`, `untracked`, `conflict`, `commit` y `comparison`. `fileId` se resuelve dentro de la instantánea correspondiente. `blocks` admite de uno a cuatro; `offset` permite solicitar otra ventana del flujo de diff. Los IDs de fragmento solo se devuelven con el parche completo y exacto. Las sesiones se limitan a la ventana principal. Un cambio de repositorio cancela las lecturas de la sesión anterior. Una transferencia explícita ya iniciada conserva la ubicación original y emite progreso asociado a esa operación. Los fallos de lectura devuelven un código sin salida del subproceso. El modo web usa datos sintéticos en memoria.

## Transporte

- Usar [comandos de Tauri e invoke](https://v2.tauri.app/develop/calling-rust/) para peticiones con resultado único. Nombres de comando en `snake_case`. Argumentos y datos JSON en `camelCase`, con conversión explícita desde Rust.
- Para progreso ordenado o resultados por bloques, usar [canales de Tauri](https://v2.tauri.app/develop/calling-frontend/). Limitar tamaño y frecuencia. Reservar eventos dirigidos a la ventana correspondiente para avisos breves de invalidación.
- Eliminar suscripciones al desmontar vistas. La resolución de la petición es la referencia para el resultado final. Un evento de progreso no prueba que la operación terminó.

## Escrituras de H2

| Comando                         | Entrada principal                                               | Resultado mínimo                          |
| ------------------------------- | --------------------------------------------------------------- | ----------------------------------------- |
| `stage_files` / `unstage_files` | Sesión, versión esperada, IDs y revisión de disco cuando afecta | Estado e invalidaciones                   |
| `create_commit`                 | Sesión, versiones esperadas de índice y HEAD, mensaje por stdin | Identificador resultante e invalidaciones |

## Ejemplo de intercambio propuesto para H2

Petición para preparar un archivo ya revisado. La clave `request` corresponde al parámetro del comando Rust. `revision` es el valor opaco que devolvió `get_diff` para la versión pendiente.

```json
{
  "request": {
    "repoId": "repo-2",
    "expectedVersion": "state-41",
    "files": [{ "fileId": 7, "revision": "<revisión devuelta por get_diff>" }]
  }
}
```

Si el archivo en disco cambió, rechazar la petición antes de modificar el índice. Tauri serializa el error de dominio como un código de texto.

```json
"STATE_CHANGED"
```

## Invariantes

- `repoId` identifica una sesión autorizada para la ventana. `fileId` referencia una ruta original dentro de esa sesión. Ningún identificador sustituye una comprobación de permisos.
- Versionar las instantáneas relevantes. Antes de mutar, validar bajo la cola correspondiente los datos de los que depende la acción, incluidos los archivos seleccionados. Un contador de eventos del observador es insuficiente.
- `discard_worktree_change` solo acepta archivos rastreados sin conflicto, renombre, submódulo ni operación activa. Compara el estado, HEAD, índice y revisión exacta del archivo antes de restaurar el directorio de trabajo desde el índice.
- `apply_hunk` usa una revisión guardada en Rust y vuelve a comparar el diff completo, HEAD, índice y contenido. Nunca aplica un bloque reconstruido por el cliente ni una vista incompleta.
- Las operaciones de H4 aceptan acciones enumeradas, no comandos ni argumentos Git libres. Requieren commit o stash de cambios rastreados antes de integrar; los stashes se vuelven a validar por ID y conservan su estado original al aplicar.
- La resolución de conflicto vuelve a comprobar el estado, la revisión de disco y la ruta. Guardar texto no marca el conflicto resuelto; esa acción actualiza el índice por separado.
- Un cursor pertenece a la consulta y a la instantánea que lo originaron. Limitarlo en Rust, invalidarlo al cambiar filtros y rechazar valores desconocidos. Separar la versión del estado local de la del historial para no reiniciar el grafo en cada edición.
- El historial por archivo y el reflog limitan cada página a 100 entradas. Blame acota la salida a 4 MiB y 2 000 líneas. Los cursores quedan vinculados al archivo y al estado de referencias revisados.
- Las acciones de worktree reciben IDs de una lista versionada, nunca rutas arbitrarias para abrir o retirar. Antes de retirar, Rust vuelve a inspeccionar el alcance y exige una copia limpia; los archivos sin seguimiento e ignorados cuentan como cambios.
- El cliente ignora resultados de otra sesión o selección anterior. Tras una mutación cuya respuesta se perdió, consultar el estado antes de permitir un nuevo intento.
- Los identificadores de objetos Git son cadenas completas y opacas. Los identificadores abreviados, rutas visibles y textos traducidos sirven para presentación.

## Fallos y recuperación

| Código propuesto                         | Acción de la interfaz                                            |
| ---------------------------------------- | ---------------------------------------------------------------- |
| `GIT_UNAVAILABLE`                        | Mostrar diagnóstico de instalación o compatibilidad              |
| `REPOSITORY_UNAVAILABLE`                 | Permitir volver a abrir o elegir otra ubicación                  |
| `ALREADY_REPOSITORY`                     | Abrir el repositorio existente o elegir otra carpeta             |
| `STATE_CHANGED`                          | Recargar y repetir la revisión                                   |
| `INDEX_LOCKED`                           | Informar de otra operación y ofrecer reintento manual            |
| `IDENTITY_REQUIRED` / `INVALID_IDENTITY` | Configurar un nombre y correo válidos solo para este repositorio |
| `NOTHING_TO_COMMIT`                      | Preparar al menos un archivo antes de crear el commit            |
| `INVALID_REQUEST`                        | Corregir la entrada o volver a abrir la vista vigente            |
| `AUTH_REQUIRED`                          | Explicar cómo comprobar el mecanismo de credenciales             |
| `INVALID_REMOTE` | Corregir nombre o destino efectivo del remoto |
| `REMOTE_FAILED` | Revisar conectividad, destino y confianza del servidor |
| `PUSH_REJECTED` | Obtener y comparar antes de reintentar |
| `DIVERGED` | Mostrar commits de ambos lados y bloquear el avance directo |
| `BRANCH_BLOCKED` | Revisar cambios locales, operación activa y otras copias de trabajo |
| `LOCAL_CHANGES` | Guardar los cambios rastreados en un commit o stash antes de integrar |
| `PAUSED` | Actualizar el estado y resolver los conflictos antes de continuar |
| `COLLISION` | Revisar la ruta local que el destino sobrescribiría |
| `NO_CHANGES` | Informar que la acción revisada no tendría efecto |
| `CLONE_DESTINATION_NOT_EMPTY` | Elegir una carpeta de destino vacía |
| `CONFLICT`                               | Abrir el flujo de resolución solo si Git confirma un conflicto   |
| `LIMIT_REACHED`                          | Mostrar resumen y ofrecer una lectura acotada                    |
| `CANCELLED`                              | Indicar hasta dónde llegó la operación                           |
| `GIT_FAILED`                             | Dar un diagnóstico depurado y una vía de inspección              |

Ante un error de escritura, refrescar el estado antes de sugerir un nuevo intento. Traducir por código en Vue. Evitar que la salida completa del proceso llegue al usuario o al registro de la aplicación. Las muestras de contrato deben mantenerse iguales en Rust y TypeScript cuando se añadan errores estructurados.
