# Contratos entre Vue y Rust

[Guía principal](../../agents-instructions.md) · [Arquitectura](estructura.md) · [Seguridad](seguridad.md)

En H1, la [capacidad main](../../../src-tauri/capabilities/main.json) autoriza únicamente diagnóstico y consultas de una sesión local. El [cliente TypeScript](../../../src/shared/ipc/repository.ts) valida los resultados. Rust recibe la ruta del selector nativo y solicita confirmación en un diálogo nativo. La WebView recibe etiquetas para presentación y el identificador de sesión.

## Contrato vigente

| Comando | Entrada | Éxito |
| --- | --- | --- |
| `check_git` | Sin argumentos | `version` de Git |
| `open_repository` | Sin argumentos | `null` al cancelar o `id`, `name` y `root` para la sesión nueva |
| `close_repository` | `repoId` | Libera la sesión si coincide con la activa |
| `get_status` | `repoId` | `version`, `head`, `branch`, `operation` y `files` con estado por lado |
| `list_commits` | `repoId`, `cursor`, `knownVersion` | `version`, `rows` y `cursor` opcional. Una actualización con la misma versión devuelve `rows` vacío y conserva el cursor |
| `get_commit` | `repoId`, `id` y `parent` opcional | Detalle, padres, base elegida, `version` y archivos |
| `get_diff` | `request` con `repoId`, `side`, `version`, `fileId`, `blocks` | `kind`, `text`, `truncated` y `canExpand` |

`side` admite `index`, `worktree`, `untracked`, `conflict` y `commit`. `fileId` se resuelve dentro de la instantánea correspondiente. `blocks` admite de uno a cuatro y vuelve a leer el prefijo con un límite mayor. Las sesiones se limitan a la ventana principal. Un cambio de repositorio cancela los procesos asociados a la sesión anterior. Los fallos de lectura devuelven un código sin salida del subproceso. El modo web usa datos sintéticos en memoria.

## Transporte

- Usar [comandos de Tauri e invoke](https://v2.tauri.app/develop/calling-rust/) para peticiones con resultado único. Nombres de comando en `snake_case`. Argumentos y datos JSON en `camelCase`, con conversión explícita desde Rust.
- Para progreso ordenado o resultados por bloques, usar [canales de Tauri](https://v2.tauri.app/develop/calling-frontend/). Limitar tamaño y frecuencia. Reservar eventos dirigidos a la ventana correspondiente para avisos breves de invalidación.
- Eliminar suscripciones al desmontar vistas. La resolución de la petición es la referencia para el resultado final. Un evento de progreso no prueba que la operación terminó.

## Escrituras candidatas para H2

| Comando | Entrada principal | Resultado mínimo |
| --- | --- | --- |
| `stage_files` / `unstage_files` | Sesión, versión esperada e identificadores de archivos | Resultado e invalidaciones |
| `create_commit` | Sesión, versión esperada del índice y HEAD, mensaje | Identificador resultante e invalidaciones |

## Ejemplo de intercambio propuesto para H2

Petición para preparar un archivo ya revisado. La clave `request` corresponde al parámetro del comando Rust.

```json
{
  "request": {
    "requestId": "req-17",
    "repoId": "repo-2",
    "expectedVersion": "state-41",
    "fileIds": ["file-7"]
  }
}
```

Si el archivo en disco cambió, rechazar la petición antes de modificar el índice. Ejemplo de error serializado como rama `Err` del resultado.

```json
{
  "requestId": "req-17",
  "code": "STATE_CHANGED",
  "operation": "stage_files",
  "recovery": "refresh",
  "effects": "none"
}
```

## Invariantes

- `requestId` correlaciona una llamada. `repoId` identifica una sesión autorizada para la ventana. `fileId` referencia una ruta original dentro de esa sesión. Ningún identificador sustituye una comprobación de permisos.
- Versionar las instantáneas relevantes. Antes de mutar, validar bajo la cola correspondiente los datos de los que depende la acción, incluidos los archivos seleccionados. Un contador de eventos del observador es insuficiente.
- Un cursor pertenece a la consulta y a la instantánea que lo originaron. Limitarlo en Rust, invalidarlo al cambiar filtros y rechazar valores desconocidos. Separar la versión del estado local de la del historial para no reiniciar el grafo en cada edición.
- El cliente ignora resultados de otra sesión o selección anterior. Tras una mutación cuya respuesta se perdió, consultar el estado antes de permitir un nuevo intento.
- Los identificadores de objetos Git son cadenas completas y opacas. Los identificadores abreviados, rutas visibles y textos traducidos sirven para presentación.

## Fallos y recuperación

| Código propuesto | Acción de la interfaz |
| --- | --- |
| `GIT_UNAVAILABLE` | Mostrar diagnóstico de instalación o compatibilidad |
| `REPOSITORY_UNAVAILABLE` | Permitir volver a abrir o elegir otra ubicación |
| `STATE_CHANGED` | Recargar y repetir la revisión |
| `INDEX_LOCKED` | Informar de otra operación y ofrecer reintento manual |
| `AUTH_REQUIRED` | Explicar cómo comprobar el mecanismo de credenciales |
| `CONFLICT` | Abrir el flujo de resolución solo si Git confirma un conflicto |
| `LIMIT_REACHED` | Mostrar resumen y ofrecer una lectura acotada |
| `CANCELLED` | Indicar hasta dónde llegó la operación |
| `GIT_FAILED` | Dar un diagnóstico depurado y una vía de inspección |

Para las futuras escrituras, el campo `effects` distingue `none`, `partial` y `unknown` en errores. Si hay efectos posibles, refrescar antes de sugerir acciones. Traducir por código en Vue. Evitar que la salida completa del proceso llegue al usuario o al registro de la aplicación. Probar ambos extremos con las mismas muestras JSON.
